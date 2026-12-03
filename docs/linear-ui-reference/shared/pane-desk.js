// A browser-local session model. Terminal tabs own panes; a chat view belongs to
// one detected CLI inside one pane. The workspace and task detail share this key.
(() => {
  const cache = new Map();
  const layouts = { single: 1, vertical: 2, horizontal: 2, left: 3, right: 3, quad: 4 };
  const providers = { claude: "Claude", codex: "Codex", gemini: "Gemini", opencode: "OpenCode" };
  const escape = (value) =>
    String(value ?? "").replace(
      /[&<>"']/g,
      (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]),
    );
  const serialKey = (id) => "kanvibe.preview.panes.v1." + document.body.dataset.preview + "." + id;
  function provider(command) {
    const name = String(command || "").trim().replace(/^(?:(?:exec|env)\s+|[\w]+=[^\s]+\s+)*/, "").split(
      /\s/,
    )[0].split("/").pop().toLowerCase();
    return Object.hasOwn(providers, name) ? providers[name] : "";
  }
  function save(desk) {
    try {
      localStorage.setItem(serialKey(desk.config.taskId), JSON.stringify(desk.state));
      desk.unsaved = false;
    } catch {
      desk.unsaved = true;
    }
  }
  function newTab(number) {
    return { number, active: 0, panes: [], zoom: false };
  }
  function storedState(id) {
    try {
      const state = JSON.parse(localStorage.getItem(serialKey(id)));
      if (
        state?.tabs?.length && state.tabs.every((tab) => tab && Array.isArray(tab.panes)) &&
        state.tabs.some((tab) => tab.number === state.tab)
      ) {
        if (tracksSessions()) {
          state.next = Math.max(state.next || 0, ...state.tabs.map((tab) => Number(tab.number) + 1));
          for (const tab of state.tabs) {
            if (!Number.isInteger(tab.active)) tab.active = 0;
            tab.panes.forEach((pane, i) => {
              if (!pane) return;
              pane.id ||= "tab-" + tab.number + "/pane-" + (i + 1);
              if (!Array.isArray(pane.logs)) pane.logs = [];
              if (!Array.isArray(pane.messages)) pane.messages = [];
              pane.drafts ||= { terminal: "", chat: "" };
              pane.mode ||= "terminal";
            });
          }
        }
        return state;
      }
    } catch {}
    return null;
  }
  function tabOf(desk) {
    return desk.state.tabs.find((t) => t.number === desk.state.tab);
  }
  function kindOf(desk, tab) {
    const { session, layout } = desk.config;
    return tab.number !== 1 || String(session).toLowerCase() === "terminal"
      ? "single"
      : Object.hasOwn(layouts, layout)
      ? layout
      : "vertical";
  }
  function commandAt(config, tab, i) {
    if (tab.number !== 1) return "shell";
    return config.commands?.[i]?.trim() ||
      (i === 0 && config.agent?.trim().split(/\s+/)[0].toLowerCase()) || "shell";
  }
  function runningPanes(config, includeDefault) {
    const state = storedState(config.taskId);
    if (!state && !includeDefault) return [];
    return (state?.tabs || [newTab(1)]).flatMap((tab) =>
      Array.from({ length: layouts[kindOf({ config }, tab)] }, (_, i) => {
        const command = commandAt(config, tab, i);
        const saved = tab.panes[i];
        const same = saved?.command === command;
        return {
          tab: tab.number,
          number: i + 1,
          agent: same ? saved.agent : provider(command),
          launch: same ? saved.launch || 0 : 0,
        };
      }).filter((pane) => pane.agent)
    );
  }
  function result(text, c) {
    switch (text.trim()) {
      case "pwd":
        return c.path || "~/" + (c.project || "workspace");
      case "git status":
        return "On branch " + (c.branch || "main");
      case "ls":
        return "README.md  src/  tests/";
      case "help":
        return "pwd · ls · git status · clear · help";
      case "clear":
      case "exit":
        return "";
      default:
        return provider(text)
          ? provider(text) + " CLI"
          : "미리보기에서 실행할 수 있는 명령은 help로 확인하세요.";
    }
  }
  const tracksSessions = () => document.body.dataset.preview === "linear";
  const pendingNotifications = new Set();
  function notifySessions(id) {
    if (!tracksSessions() || pendingNotifications.has(id)) return;
    pendingNotifications.add(id);
    queueMicrotask(() => {
      pendingNotifications.delete(id);
      window.dispatchEvent(new CustomEvent("pane-desk-sessions-changed", { detail: { taskId: String(id) } }));
    });
  }
  function epoch(value) {
    if (typeof value === "number") return Number.isFinite(value) ? value : null;
    if (typeof value !== "string" || !value.trim()) return null;
    const ms = Date.parse(value);
    return Number.isFinite(ms) ? ms : null;
  }
  function historyOf(desk, pane) {
    if (!pane.agent) return;
    return desk.config.chatSessions?.findLast((s) =>
      s.open && s.paneId === pane.id && s.agent === pane.agent &&
      !desk.state.sessionArchive?.some((row) => row.historySession === s.id)
    );
  }
  function recentMessages(entries) {
    return (entries || []).filter((m) => m && typeof m.text === "string").slice(-30).map((m) => ({
      who: String(m.who || m.role || ""),
      text: m.text.slice(-4096),
      ...(m.timestamp != null ? { timestamp: m.timestamp } : {}),
    }));
  }
  function recentLines(entries) {
    return (entries || []).filter((l) => typeof l === "string").slice(-80).map((l) => l.slice(-4096));
  }
  function snapshotRow(config, tab, index, pane, history) {
    const number = index + 1, id = pane.id || "tab-" + tab.number + "/pane-" + number;
    const launch = pane.launch || 0, taskId = String(config.taskId);
    const paneMessages = (pane.messages || []).slice(pane.messageOffset || 0);
    const historic = history && config.messages?.filter((m) => m.historySession === history.id);
    // A just-submitted message can reach the pane store before the task history store.
    const messages = recentMessages(historic?.length ? historic : paneMessages);
    const logs = recentLines((pane.logs || []).slice(pane.logOffset || 0));
    const lastActivityAt = Math.max(
      epoch(pane.lastActivityAt) || 0,
      epoch(history?.updatedAt) || 0,
      epoch(messages.at(-1)?.timestamp) || 0,
    ) || epoch(tab.openedAt) || epoch(config.updatedAt);
    const agent = pane.status === "shell" ? "" : (pane.agent || "");
    const stopped = ["stopped", "closed", "exited"].includes(pane.status);
    const mode = agent && pane.mode === "chat" ? "chat" : "terminal";
    const configuredAgent = provider(pane.command);
    const command = pane.runtimeCommand ||
      (agent !== configuredAgent ? agent.toLowerCase() || "shell" : pane.command) || "shell";
    return {
      key: taskId + "/" + id + "/launch-" + launch,
      taskId,
      id,
      tab: tab.number,
      number,
      launch,
      agent,
      command,
      mode,
      status: stopped ? "stopped" : agent && pane.status !== "idle" ? "running" : "idle",
      canOpen: !stopped,
      focused: false,
      lastActivityAt,
      logs,
      messages,
      lastOutputKind: pane.lastOutputKind || mode,
      preview: ((pane.lastOutputKind || mode) === "chat" ? messages.at(-1)?.text : logs.at(-1)) ||
        messages.at(-1)?.text || logs.at(-1) || "",
      ...(history?.id != null ? { historySession: history.id } : {}),
    };
  }
  function archivePane(desk, tab, index, when) {
    const pane = tab.panes[index];
    if (!pane) return;
    const row = snapshotRow(desk.config, tab, index, pane, historyOf(desk, pane));
    row.status = "stopped";
    row.canOpen = false;
    row.lastActivityAt = when ?? row.lastActivityAt;
    const history = desk.state.sessionArchive ||= [];
    if (!history.some((old) => old.key === row.key)) history.push(row);
  }
  function initialPane(c, tab, i, command, firstAgent) {
    const id = "tab-" + tab.number + "/pane-" + (i + 1);
    const initial = tab.number === 1 && i === (firstAgent < 0 ? 0 : firstAgent);
    const logs = initial ? (c.logs || []).filter((l) => typeof l === "string") : [];
    const agent = provider(command);
    const history = tracksSessions() &&
      c.chatSessions?.findLast((s) => s.open && s.paneId === id && s.agent === agent);
    const messages = (c.messages || []).filter((m) =>
      m && (!m.historySession || !tracksSessions() || m.historySession === history?.id) &&
      (m.paneId === id || (initial && !m.paneId))
    ).map((m) => ({
      who: String(m.who || c.agent || ""),
      text: String(m.text || ""),
      ...(m.timestamp != null ? { timestamp: m.timestamp } : {}),
    }));
    if (!logs.length) {
      if (agent) {
        logs.push("$ pwd", c.path || "~/" + (c.project || "workspace"), "$ " + command, agent + " CLI");
      } else if (command !== "shell") logs.push("$ " + command, result(command, c));
      else logs.push("$ pwd", c.path || "~/" + (c.project || "workspace"));
    }
    return { id, command, agent, mode: "terminal", logs, messages, drafts: { terminal: "", chat: "" } };
  }
  function prepare(desk, tab = tabOf(desk), when = Date.now()) {
    const c = desk.config, count = layouts[kindOf(desk, tab)];
    const commands = Array.from({ length: count }, (_, i) => commandAt(c, tab, i));
    const firstAgent = commands.findIndex((cmd) => !!provider(cmd));
    const tracked = tracksSessions();
    commands.forEach((command, i) => {
      let pane = tab.panes[i];
      if (!pane) {
        pane = tab.panes[i] = initialPane(c, tab, i, command, firstAgent);
        if (tracked) {
          desk.structureChanged = true;
          const previous = desk.state.sessionArchive?.findLast((s) => s.id === pane.id);
          pane.launch = previous ? previous.launch + 1 : 0;
          pane.lastActivityAt = previous ? when : epoch(tab.openedAt) || epoch(c.updatedAt) || when;
          if (!previous && tab.number === 1 && i === firstAgent && c.initialStatus === "idle") {
            pane.status = "idle";
          }
        }
      } else if (tracked && !pane.command) {
        pane.command = command;
        pane.agent ??= provider(command);
      } else if (pane.command !== command) {
        if (tracked) {
          desk.structureChanged = true;
          archivePane(desk, tab, i, when);
          pane.launch = (pane.launch || 0) + 1;
          pane.runtimeCommand = command;
          pane.lastActivityAt = when;
          pane.status = undefined;
          pane.logOffset = pane.logs.length;
          pane.messageOffset = pane.messages.length;
          pane.lastOutputKind = "terminal";
          if (command !== "shell") {
            pane.logs.push("$ " + command);
            const output = result(command, c);
            if (output) pane.logs.push(output);
          }
        } else if (c.onSessionsChanged) pane.launch = (pane.launch || 0) + 1;
        pane.command = command;
        pane.agent = provider(command);
        if (!pane.agent) pane.mode = "terminal";
      }
    });
    if (tracked && tab.panes.length > count) {
      desk.structureChanged = true;
      for (let i = count; i < tab.panes.length; i++) archivePane(desk, tab, i, when);
      tab.panes.length = count;
    }
    if (tab.active >= count) {
      tab.active = 0;
      tab.zoom = false;
    }
    return tab.panes.slice(0, count);
  }
  function terminalSnapshots(config, { includeDefault = false, liveOnly = false } = {}) {
    const taskId = String(config.taskId);
    // Only detached copies are reconciled. Opening the monitor never launches a terminal,
    // saves data, selects a tab, or invokes callbacks that create a chat session.
    const cached = cache.get(taskId);
    const state = (!cached?.unsaved && storedState(taskId)) ||
      (cached ? structuredClone(cached.state) : null);
    const view = { config, state: state || { tab: 1, tabs: includeDefault ? [newTab(1)] : [] } };
    const rows = view.state.tabs.flatMap((tab) =>
      (state && liveOnly ? tab.panes : prepare(view, tab, epoch(config.updatedAt))).flatMap((pane, index) => {
        if (!pane) return [];
        const row = snapshotRow(config, tab, index, pane, historyOf(view, pane));
        row.previewOnly = !state;
        row.focused = view.state.tab === tab.number && tab.active === index;
        return row;
      })
    );
    if (liveOnly) return rows.filter((row) => row.canOpen);
    rows.push(...(view.state.sessionArchive || []));
    const represented = new Set(rows.map((row) => row.historySession).filter(Boolean));
    for (const h of config.chatSessions || []) {
      if (represented.has(h.id) || (!state && h.open !== false)) continue;
      const parts = /^tab-(\d+)\/pane-(\d+)$/.exec(h.paneId || "");
      if (!parts) continue;
      // A legacy task record may outlive its pane (for example after a tab was closed).
      const messages = recentMessages(config.messages?.filter((m) => m.historySession === h.id));
      const logs = recentLines(h.logs);
      rows.push({
        key: taskId + "/" + h.paneId + "/history-" + h.id,
        taskId,
        id: h.paneId,
        tab: Number(parts[1]),
        number: Number(parts[2]),
        launch: null,
        agent: h.agent || "",
        command: h.command || "",
        mode: messages.length ? "chat" : "terminal",
        status: "stopped",
        canOpen: false,
        focused: false,
        lastActivityAt: epoch(h.updatedAt) || epoch(messages.at(-1)?.timestamp),
        logs,
        messages,
        preview: messages.at(-1)?.text || logs.at(-1) || "",
        historySession: h.id,
      });
    }
    return rows;
  }
  const svg = (path, size = 15) =>
    `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${path}</svg>`;
  const icons = {
    term: svg('<rect x="3" y="4" width="18" height="16" rx="3"/><path d="m7 9 3 3-3 3m6 0h4"/>'),
    chat: svg('<path d="M5 4h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H9l-6 4V6a2 2 0 0 1 2-2z"/>'),
    zoom: svg('<path d="M4 9V4h5m6 0h5v5m0 6v5h-5m-6 0H4v-5"/>'),
    restore: svg('<path d="M9 4v5H4m11-5v5h5m-5 11v-5h5m-11 5v-5H4"/>'),
    add: svg('<path d="M12 5v14M5 12h14"/>'),
    close: svg('<path d="m6 6 12 12M18 6 6 18"/>'),
    send: svg('<path d="M12 19V5m-6 6 6-6 6 6"/>'),
  };
  function control(action, label, graphic, extra = "") {
    return `<button type="button" class="pd-icon" data-pd-act="${action}" aria-label="${
      escape(label)
    }" title="${escape(label)}" ${extra}>${graphic}</button>`;
  }
  function transcriptHTML({ agent, title, summary, messages }) {
    if (!messages.length) {
      return `<div class="pd-thread pd-start"><div><span class="pd-agent-symbol" aria-hidden="true">${icons.chat}</span><h2>${
        escape(agent)
      }와 대화</h2><p>${escape(title)}</p>${
        summary ? '<p class="pd-context">' + escape(summary) + "</p>" : ""
      }</div></div>`;
    }
    return '<div class="pd-thread" role="log" aria-label="' + escape(agent) +
      ' 대화"><div class="pd-messages">' + messages.map((m) => {
        const mine = ["나", "user", "사용자", "You"].includes(m.who);
        return `<article class="pd-message ${mine ? "pd-mine" : "pd-reply"}"><header>${
          mine ? "" : icons.chat
        }<b>${escape(m.who)}</b></header>${PaneMessage.messageHTML(m.text)}</article>`;
      }).join("") + "</div></div>";
  }
  function paneHTML(desk, tab, pane, index, count) {
    const chat = pane.mode === "chat" && !!pane.agent, title = pane.agent || "셸";
    const pn = "Pane " + (index + 1);
    const label = pn + " · " + title;
    const composer = (chat && desk.config.chatComposer?.({
      agent: pane.agent,
      label,
      paneNumber: index + 1,
      draft: pane.drafts.chat || "",
    })) ||
      `<form class="pd-form"><span aria-hidden="true">${
        chat ? icons.chat : "❯"
      }</span><textarea rows="1" aria-label="${
        escape(label + (chat ? " 메시지" : " 명령 입력"))
      }" autocomplete="off" spellcheck="false" placeholder="${
        escape(chat ? pane.agent + "에게 메시지" : "명령 입력")
      }">${
        escape(pane.drafts[pane.mode] || "")
      }</textarea><button type="submit" class="pd-icon" aria-label="${pn} ${
        chat ? "메시지 보내기" : "명령 실행"
      }">${icons.send}</button></form>`;
    const body = chat
      ? (desk.config.chatTranscript || transcriptHTML)({
        agent: pane.agent,
        title: desk.config.title,
        summary: desk.config.summary,
        messages: desk.config.chatMessages?.({
          paneId: pane.id,
          agent: pane.agent,
          command: pane.runtimeCommand || pane.command,
        }) ?? pane.messages,
      }) + composer
      : '<div class="pd-console"><pre>' + escape(pane.logs.join("\n")) + "</pre>" + composer + "</div>";
    const modeLabel = chat ? "터미널로 전환" : "채팅으로 전환";
    return `<section class="pd-pane" data-pd-pane="${index}" data-active="${
      tab.active === index
    }" data-mode="${chat ? "chat" : "terminal"}" aria-label="${escape(label)}">
      <div class="pd-head"><button type="button" class="pd-target" data-pd-act="focus" aria-label="${
      escape(label + " 선택")
    }" aria-pressed="${tab.active === index}"><span class="pd-marker"></span><strong>${
      escape(title)
    }</strong><small>${pn}</small></button>
      <div class="pd-actions">${
      pane.agent
        ? `<button type="button" class="pd-mode" data-pd-act="mode" aria-label="${
          escape(pn + " " + modeLabel)
        }" title="${modeLabel}">${chat ? icons.term : icons.chat}${chat ? "터미널" : "채팅"}</button>`
        : ""
    }${
      count > 1
        ? control("zoom", pn + (tab.zoom ? " 분할 보기" : " 확대"), tab.zoom ? icons.restore : icons.zoom)
        : ""
    }</div></div>
      ${body}</section>`;
  }
  function markup(desk) {
    const c = desk.config, tab = tabOf(desk), panes = prepare(desk), layout = kindOf(desk, tab);
    const tabs = desk.state.tabs.map((t) =>
      `<button type="button" class="pd-tab" data-pd-act="tab" data-pd-tab="${t.number}" aria-pressed="${
        tab === t
      }">${icons.term} ${t.number === 1 ? "작업 세션" : "셸 " + t.number}</button>`
    ).join("");
    const picker = panes.length > 1
      ? `<div class="pd-mobile-panes" role="group" aria-label="Pane 선택">${
        panes.map((p, i) =>
          `<button type="button" data-pd-act="pick" data-pd-index="${i}" aria-pressed="${i === tab.active}">${
            i + 1
          } · ${escape(p.agent || "셸")}</button>`
        ).join("")
      }</div>`
      : "";
    return `<section class="pane-desk" data-pane-desk="${escape(c.taskId)}" aria-label="${
      escape(c.title + " 터미널")
    }">
      <div class="pd-bar"><div class="pd-tabs" aria-label="터미널 탭">${tabs}${
      control("add", "새 터미널 탭", icons.add)
    }${
      desk.state.tabs.length > 1 ? control("close", "현재 터미널 탭 닫기", icons.close) : ""
    }</div><div class="pd-session"><strong>${escape(c.session || "terminal")}</strong><span>${
      escape(c.branch || c.project)
    }</span></div></div>
      ${picker}<div class="pd-grid" data-layout="${layout}" data-zoom="${tab.zoom}">${
      panes.map((p, i) => paneHTML(desk, tab, p, i, panes.length)).join("")
    }</div></section>`;
  }
  function render(config) {
    const id = String(config.taskId);
    let desk = cache.get(id);
    if (!desk) {
      desk = { state: storedState(id) || { tab: 1, next: 2, tabs: [newTab(1)] } };
      cache.set(id, desk);
    } else if (config.onSessionsChanged && !desk.unsaved && !find(id)) {
      desk.state = storedState(id) || desk.state;
    }
    desk.config = config;
    const entering = !config.navigationKey || desk.navigationKey !== config.navigationKey || !find(id);
    if (config.targetPane && entering) {
      const { tab: number, number: pane } = config.targetPane;
      const tab = desk.state.tabs.find((t) => t.number === number);
      if (tab && pane > 0 && pane <= layouts[kindOf(desk, tab)]) {
        desk.state.tab = number;
        tab.active = pane - 1;
        const target = prepare(desk)[tab.active];
        if (config.mode === "chat" && target?.agent) target.mode = "chat";
      }
    }
    let panes = prepare(desk);
    if (config.mode === "chat" && !config.targetPane && (!desk.requestedChat || (config.navigationKey && entering))) {
      const previous = desk.state.tab;
      // A chat deep link may arrive while a separate shell tab is selected.
      const candidates = [
        previous,
        ...desk.state.tabs.map((tab) => tab.number).filter((n) => n !== previous),
      ];
      for (const number of candidates) {
        desk.state.tab = number;
        panes = prepare(desk);
        const tab = tabOf(desk);
        const ix = panes[tab.active]?.agent ? tab.active : panes.findIndex((p) => !!p.agent);
        if (ix >= 0) {
          tab.active = ix;
          panes[ix].mode = "chat";
          break;
        }
        desk.state.tab = previous;
      }
    }
    desk.requestedChat = config.mode === "chat";
    desk.navigationKey = config.navigationKey;
    const html = markup(desk);
    save(desk);
    if (desk.structureChanged) {
      desk.structureChanged = false;
      notifySessions(id);
    }
    return html;
  }
  function activate(root, tab, index) {
    if (!Number.isInteger(index) || index < 0 || !tab.panes[index]) return;
    tab.active = index;
    root.querySelectorAll("[data-pd-pane]").forEach((el, i) => {
      el.dataset.active = String(i === index);
      el.querySelector(".pd-target").setAttribute("aria-pressed", String(i === index));
    });
    root.querySelectorAll("[data-pd-index]").forEach((el, i) =>
      el.setAttribute("aria-pressed", String(i === index))
    );
  }
  function replace(root, desk, focusSelector) {
    root.outerHTML = markup(desk);
    const fresh = find(desk.config.taskId);
    fresh?.querySelector(focusSelector)?.focus({ preventScroll: true });
    fresh?.querySelectorAll(".pd-console,.pd-thread").forEach((el) => {
      el.scrollTop = el.scrollHeight;
    });
    save(desk);
  }
  function find(id) {
    return document.querySelector(`[data-pane-desk="${CSS.escape(String(id))}"]`);
  }
  function inputOf(root, index) {
    return root.querySelector(`[data-pd-pane="${index}"] textarea`);
  }
  function insert(taskId, text) {
    const root = find(taskId), desk = cache.get(String(taskId));
    if (!root || !desk) return;
    const input = inputOf(root, tabOf(desk).active);
    if (input) {
      input.focus();
      input.setRangeText(text, input.selectionStart, input.selectionEnd, "end");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
  }
  for (const name of ["focusin", "pointerdown"]) {
    document.addEventListener(name, (e) => {
      const el = e.target.closest?.("[data-pd-pane]");
      if (!el) return;
      const root = el.closest("[data-pane-desk]"),
        desk = cache.get(root.dataset.paneDesk),
        tab = tabOf(desk);
      if (tab.active !== Number(el.dataset.pdPane)) {
        activate(root, tab, Number(el.dataset.pdPane));
        save(desk);
        notifySessions(desk.config.taskId);
      }
    });
  }
  document.addEventListener("click", (e) => {
    const consoleBody = e.target.closest(".pd-console");
    if (consoleBody && !e.target.closest("form") && !String(window.getSelection())) {
      consoleBody.querySelector("textarea")?.focus({ preventScroll: true });
    }
  });
  document.addEventListener("input", (e) => {
    const root = e.target.closest(".pane-desk");
    if (!root || !e.target.matches(".pd-form textarea")) return;
    const desk = cache.get(root.dataset.paneDesk),
      pane = tabOf(desk).panes[Number(e.target.closest("[data-pd-pane]").dataset.pdPane)];
    pane.drafts[pane.mode] = e.target.value;
    save(desk);
  });
  document.addEventListener("keydown", (e) => {
    if (!e.target.matches(".pd-form textarea")) return;
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
      e.preventDefault();
      e.target.form.requestSubmit();
    }
    if (e.key !== "Tab") e.stopPropagation();
  }, true);
  document.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-pd-act]");
    if (!btn) return;
    e.preventDefault();
    e.stopPropagation();
    const root = btn.closest("[data-pane-desk]"),
      desk = cache.get(root.dataset.paneDesk),
      tab = tabOf(desk);
    const action = btn.dataset.pdAct,
      ix = Number(btn.closest("[data-pd-pane]")?.dataset.pdPane ?? tab.active);
    if (action === "add") {
      const next = newTab(desk.state.next++);
      if (tracksSessions()) next.openedAt = Date.now();
      desk.state.tabs.push(next);
      desk.state.tab = next.number;
    } else if (action === "close") {
      const old = desk.state.tabs.indexOf(tab);
      if (desk.state.tabs.length <= 1) return;
      if (tracksSessions()) tab.panes.forEach((_, index) => archivePane(desk, tab, index, Date.now()));
      desk.state.tabs.splice(old, 1);
      desk.state.tab = desk.state.tabs[Math.max(0, old - 1)].number;
    } else if (action === "tab") desk.state.tab = Number(btn.dataset.pdTab);
    else if (action === "pick") tab.active = Number(btn.dataset.pdIndex);
    else if (action === "mode") {
      const p = tab.panes[ix];
      p.mode = p.agent && p.mode === "terminal" ? "chat" : "terminal";
      tab.active = ix;
    } else if (action === "zoom") {
      tab.active = ix;
      tab.zoom = !tab.zoom;
    } else if (action === "focus") {
      activate(root, tab, ix);
      save(desk);
      inputOf(root, ix)?.focus();
      return;
    }
    replace(root, desk, '[data-active="true"] textarea');
    if (action === "close" || action === "add") desk.config.onSessionsChanged?.();
    if (["add", "close", "mode", "tab", "pick"].includes(action)) notifySessions(desk.config.taskId);
  }, true);
  document.addEventListener("submit", (e) => {
    if (!e.target.matches(".pd-form")) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const form = e.target,
      root = form.closest("[data-pane-desk]"),
      desk = cache.get(root.dataset.paneDesk),
      tab = tabOf(desk);
    const index = Number(form.closest("[data-pd-pane]").dataset.pdPane), p = tab.panes[index];
    const text = form.querySelector("textarea").value.trim();
    if (!text) return;
    tab.active = index;
    const mode = p.mode, output = mode === "terminal" ? result(text, desk.config) : "";
    const tracked = tracksSessions(), now = Date.now();
    const launched = mode === "terminal" ? provider(text) : "";
    const exited = mode === "terminal" && text === "exit";
    if (tracked && launched) {
      archivePane(desk, tab, index, now);
      p.logOffset = p.logs.length;
      p.messageOffset = p.messages.length;
    }
    if (mode === "terminal") {
      if (text === "clear") {
        p.logs = [];
        if (tracked) p.logOffset = 0;
      } else {
        p.logs.push("$ " + text);
        if (output) p.logs.push(output);
      }
      if (tracked && exited) {
        archivePane(desk, tab, index, now);
        p.logOffset = p.logs.length;
        p.messageOffset = p.messages.length;
      }
      if (exited) p.agent = "";
      else if (launched) p.agent = launched;
      if ((tracked || desk.config.onSessionsChanged) && (exited || launched)) {
        p.launch = (p.launch || 0) + 1;
        if (tracked) p.runtimeCommand = exited ? "shell" : text;
      }
    } else {p.messages.push({
        who: "나",
        text,
        ...(tracked ? { timestamp: new Date(now).toISOString() } : {}),
      });}
    if (tracked) {
      p.lastActivityAt = now;
      p.lastOutputKind = mode;
      p.status = p.agent ? "running" : "idle";
    }
    p.drafts[mode] = "";
    save(desk);
    desk.config.onSend?.({
      paneId: p.id,
      agent: p.agent,
      command: p.runtimeCommand || p.command,
      mode,
      text,
      output,
    });
    if (mode === "terminal" && (text === "exit" || provider(text))) desk.config.onSessionsChanged?.();
    if (root.isConnected) replace(root, desk, `[data-pd-pane="${index}"] textarea`);
    notifySessions(desk.config.taskId);
  }, true);
  window.addEventListener("storage", (event) => {
    if (!tracksSessions()) return;
    const prefix = serialKey("");
    if (!event.key?.startsWith(prefix)) return;
    const id = event.key.slice(prefix.length), desk = cache.get(id);
    // The monitor reads the latest storage directly. Refresh any editor which was
    // left open in this tab so its next keystroke uses the same pane generation.
    if (!desk || desk.unsaved) return;
    const state = storedState(id);
    if (!state) {
      cache.delete(id);
      return;
    }
    if (JSON.stringify(desk.state) === JSON.stringify(state)) return;
    desk.state = state;
    const root = find(id);
    if (!root) return;
    const input = document.activeElement;
    const hadInput = root.contains(input) && input.matches("textarea");
    const start = hadInput ? input.selectionStart : 0, end = hadInput ? input.selectionEnd : 0;
    root.outerHTML = markup(desk);
    if (hadInput) {
      const freshInput = find(id)?.querySelector('[data-active="true"] textarea');
      freshInput?.focus({ preventScroll: true });
      freshInput?.setSelectionRange(start, end);
    }
  });
  function snapshot(taskId) {
    const desk = cache.get(String(taskId));
    if (!desk) return [];
    return desk.state.tabs.flatMap((tab) =>
      tab.panes.slice(0, layouts[kindOf(desk, tab)]).map((pane, index) => ({
        id: pane.id,
        tab: tab.number,
        number: index + 1,
        agent: pane.agent,
        mode: pane.mode,
        focused: desk.state.tab === tab.number && tab.active === index,
        preview: pane.messages.at(-1)?.text || pane.logs.at(-1) || "",
      }))
    );
  }
  window.PaneDesk = {
    render,
    insert,
    snapshot,
    transcriptHTML,
    runningPanes,
    terminalSnapshots,
    providerForCommand: provider,
    messageHTML: PaneMessage.messageHTML,
  };
})();
