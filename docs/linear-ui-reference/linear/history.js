"use strict";

const LinearHistory = (() => {
  const providerNames = ["Claude", "Codex", "OpenCode", "Gemini"];
  const logoFiles = {
    Claude: "claude-color.svg",
    Codex: "codex-color.svg",
    OpenCode: "opencode.svg",
    Gemini: "gemini-color.svg",
  };
  const roles = {
    user: "사용자",
    assistant: "어시스턴트",
    system: "시스템",
    developer: "개발자",
    reasoning: "추론",
    tool: "도구",
    unknown: "기타",
  };
  const filters = new Map();

  const provider = PaneDesk.providerForCommand;
  function messageRole(message) {
    if (message.toolCall) return "tool";
    if (Object.hasOwn(roles, message.role)) return message.role;
    const who = String(message.who || "").toLowerCase();
    if (["나", "you", "사용자", "user"].includes(who)) return "user";
    if (provider(who) || who === "assistant") return "assistant";
    return Object.hasOwn(roles, who)
      ? who
      : Object.entries(roles).find(([, label]) => label === who)?.[0] ||
          "unknown";
  }
  function createSession(task, paneId, agent, command, at, open = true) {
    const previous = task.chatSessions.find(
      (s) => s.paneId === paneId && s.open,
    );
    if (open && previous) previous.open = false;
    const session = {
      id: "s" + (task.chatSessions.length + 1),
      paneId,
      agent,
      command,
      updatedAt: at,
      open,
    };
    task.chatSessions.push(session);
    return session;
  }
  function existingPanes(task) {
    // Import the persisted v1 pane transcripts once. Closed tabs may only be present in task.messages.
    try {
      const key = "kanvibe.preview.panes.v1.linear." + task.id;
      return (
        JSON.parse(localStorage.getItem(key))
          ?.tabs?.flatMap((tab) => tab.panes || [])
          .filter(Boolean) || []
      );
    } catch {
      return [];
    }
  }
  function addExampleSession(task) {
    if (task.id !== 128 || task.historyExampleVersion === 1) return;
    const start = Date.parse(task.createdAt) || Date.UTC(2025, 10, 12, 2);
    const session = createSession(
      task,
      "tab-1/pane-2",
      "Claude",
      "claude",
      new Date(start + 120000).toISOString(),
      false,
    );
    session.title = "보드 상태 변경의 렌더링 범위 확인";
    const entries = [
      [
        "user",
        "나",
        "작업 하나의 상태를 바꿀 때 어떤 열이 다시 그려지는지 확인해 주세요.",
      ],
      [
        "assistant",
        "Claude",
        "상태 변경 직전과 직후의 렌더링 기록을 비교할게요. 이동한 카드의 원래 열과 대상 열을 먼저 확인하겠습니다.",
      ],
      [
        "tool",
        "도구",
        "`board-render.trace`\n\n| 열 | 변경된 카드 |\n| --- | ---: |\n| 할 일 | 1 |\n| 진행 중 | 1 |\n| 검토 중 | 0 |",
      ],
      [
        "assistant",
        "Claude",
        "이동한 카드는 **할 일**과 **진행 중** 두 열에만 영향을 줍니다. 나머지 열의 행을 그대로 유지하는 경우를 회귀 테스트에 추가하면 됩니다.",
      ],
    ];
    entries.forEach(([role, who, text], i) =>
      task.messages.push({
        role,
        who,
        text,
        historySession: session.id,
        paneId: session.paneId,
        timestamp: new Date(start + i * 40000).toISOString(),
      }),
    );
    task.historyExampleVersion = 1;
    save();
  }
  function initialize(task) {
    if (Array.isArray(task.chatSessions)) {
      addExampleSession(task);
      if (LinearChat.seedExamples(task)) save();
      return;
    }

    const panes = existingPanes(task);
    const commands =
      (pref.layouts[task.project] || pref.layouts["전체 프로젝트"])?.cmds || [];
    const first = commands.findIndex((cmd, i) =>
      provider(cmd || (i === 0 ? task.agent : "")),
    );
    const primary = "tab-1/pane-" + (first < 0 ? 1 : first + 1);
    task.chatSessions = [];
    task.messages = (task.messages || [])
      .filter(
        (m) =>
          m &&
          (typeof m.text === "string" ||
            (typeof m.toolCall === "object" && m.toolCall)),
      )
      .map((m) =>
        typeof m.text === "string"
          ? m
          : {
              ...m,
              text: String(
                m.toolCall.summary || m.toolCall.name || "도구 실행",
              ),
            },
      );
    const stamp = task.updatedAt || task.createdAt;
    // Previous task history displayed this note and attachment for the built-in examples.
    if (samples.some(([id]) => id === task.id)) {
      task.messages.unshift({
        who: task.agent,
        text:
          "브랜치 `" +
          task.branch.replaceAll("`", "") +
          "`의 변경 사항을 확인했습니다.",
        attachment: "note",
        paneId: primary,
      });
    }
    for (const pane of panes) {
      const counts = new Map();
      const keyOf = (m) => JSON.stringify([m.who, m.text]);
      for (const m of task.messages.filter(
        (m) => (m.paneId || primary) === pane.id,
      )) {
        const key = keyOf(m);
        counts.set(key, (counts.get(key) || 0) + 1);
      }
      for (const m of pane.messages || []) {
        if (!m || typeof m.text !== "string") continue;
        const key = keyOf(m);
        if (counts.get(key)) counts.set(key, counts.get(key) - 1);
        else task.messages.push({ ...m, paneId: pane.id });
      }
    }
    for (const message of task.messages) {
      const paneId = message.paneId || primary;
      const pane = panes.find((p) => p.id === paneId);
      const agent =
        provider(message.who) ||
        pane?.agent ||
        provider(pane?.command) ||
        (paneId === primary ? task.agent : "미확인");
      const current = task.chatSessions.find(
        (s) => s.paneId === paneId && s.open,
      );
      const session =
        current?.agent === agent
          ? current
          : createSession(task, paneId, agent, pane?.command || "", stamp);
      message.historySession = session.id;
      message.paneId = paneId;
      if (message.timestamp) session.updatedAt = message.timestamp;
    }
    addExampleSession(task);
    LinearChat.seedExamples(task);
    save();
  }
  function activeSession(task, source) {
    initialize(task);
    const current = task.chatSessions.find(
      (s) => s.paneId === source.paneId && s.open,
    );
    if (
      current &&
      current.agent === source.agent &&
      (!current.command || current.command === source.command)
    ) {
      if (!current.command && source.command) {
        current.command = source.command;
        save();
      }
      return current;
    }
    const session = createSession(
      task,
      source.paneId,
      source.agent,
      source.command,
      new Date().toISOString(),
    );
    save();
    return session;
  }
  function transcript(task, session) {
    return task.messages.filter((m) => m.historySession === session.id);
  }
  function liveMessages(task, source) {
    return transcript(task, activeSession(task, source));
  }
  function record(task, source) {
    initialize(task);
    const { mode, paneId, text, agent, command, output } = source;
    const now = new Date().toISOString();
    if (mode === "chat") {
      const current = activeSession(task, source);
      task.messages.push({
        who: "나",
        role: "user",
        text,
        paneId,
        historySession: current.id,
        timestamp: now,
      });
      if (output)
        task.messages.push({
          who: agent,
          role: "assistant",
          text: String(output),
          paneId,
          historySession: current.id,
          timestamp: now,
        });
      current.updatedAt = now;
    } else if (text.trim() === "exit") {
      const current = task.chatSessions.find(
        (s) => s.paneId === paneId && s.open,
      );
      if (current) current.open = false;
    } else if (agent && provider(text) === agent) {
      createSession(task, paneId, agent, command, now);
    }
  }

  function stateFor(task, session) {
    const key = String(task.id) + "/" + (session?.id || "");
    if (!filters.has(key))
      filters.set(key, {
        query: "",
        active: new Set(),
        pageSize: session ? 40 : 20,
        page: 1,
      });
    return filters.get(key);
  }
  function paneLabel(session) {
    const match = /^tab-(\d+)\/pane-(\d+)$/.exec(session.paneId);
    return match
      ? (match[1] === "1" ? "작업 세션" : "셸 " + match[1]) +
          " · Pane " +
          match[2]
      : "이전 세션";
  }
  function sessionTitle(task, session) {
    return (
      session.title ||
      transcript(task, session)
        .find((m) => messageRole(m) === "user")
        ?.text.split("\n")[0]
        .trim() ||
      task.title
    );
  }
  function logo(agent) {
    return Object.hasOwn(logoFiles, agent)
      ? `<img src="../shared/providers/${logoFiles[agent]}" width="18" height="18" alt="">`
      : icon("chat", 17);
  }
  function clockText(stamp) {
    const date = new Date(stamp);
    return Number.isFinite(date.getTime())
      ? `<time datetime="${esc(date.toISOString())}">${esc(dateFormat.format(date))}</time>`
      : "";
  }
  function historyPath(task, session) {
    return (
      "#" + taskPath(task.id, "history") +
      (session ? "/" + encodeURIComponent(session.id) : "")
    );
  }
  function chips(options, state, filterName) {
    return `<div class="historyChips" role="group" aria-label="${filterName}">${[["", "전체"], ...options].map(([key, label, count]) => `<button type="button" data-hist-chip="${esc(key)}" aria-pressed="${key ? state.active.has(key) : !state.active.size}"><span class="historyFilterCheck" aria-hidden="true">${icon("check", 13)}</span>${esc(label)}${count === undefined ? "" : `<small>${count}</small>`}</button>`).join("")}</div>`;
  }
  function sessionRows(task, state) {
    const query = state.query.trim().toLocaleLowerCase();
    const matches = task.chatSessions
      .filter(
        (s) =>
          (!state.active.size || state.active.has(s.agent)) &&
          (!query ||
            [
              sessionTitle(task, s),
              s.agent,
              paneLabel(s),
              ...transcript(task, s).map(LinearChat.searchText),
            ].some((text) => String(text).toLocaleLowerCase().includes(query))),
      )
      .sort(
        (a, b) =>
          (Date.parse(b.updatedAt) || 0) - (Date.parse(a.updatedAt) || 0) ||
          Number(b.id.slice(1)) - Number(a.id.slice(1)),
      );
    return (
      `<p class="historyCount">${matches.length}${matches.length !== task.chatSessions.length ? " / " + task.chatSessions.length : ""}개 세션</p>` +
      (matches
        .slice(0, state.page * state.pageSize)
        .map((s) => {
          const rows = transcript(task, s),
            title = sessionTitle(task, s),
            prompt = rows.find((m) => messageRole(m) === "user")?.text.trim();
          return `<a class="historyRow" data-hist-session="${esc(s.id)}" href="${historyPath(task, s)}"><span class="historyLogo">${logo(s.agent)}</span><span class="historyRowText"><b>${esc(title)}</b>${prompt && prompt !== title.trim() ? `<span class="historyPreview">${esc(prompt)}</span>` : ""}<small>${esc(s.agent)} · ${esc(paneLabel(s))} · 메시지 ${rows.length}개</small></span>${clockText(s.updatedAt)}${icon("arrow", 14)}</a>`;
        })
        .join("") ||
        `<p class="historyEmpty">${task.chatSessions.length ? "조건에 맞는 세션이 없습니다." : "이 작업에 기록된 대화가 없습니다."}</p>`) +
      (matches.length > state.page * state.pageSize
        ? moreButton("세션 더 보기")
        : "")
    );
  }
  function moreButton(label) {
    return `<button class="btn small historyMore" type="button" data-hist-more>${esc(label)}</button>`;
  }
  function conversation(task, session, state) {
    const query = state.query.trim().toLocaleLowerCase();
    const source = transcript(task, session);
    const rows = source.filter(
      (m) =>
        (!state.active.size || state.active.has(messageRole(m))) &&
        (!query ||
          LinearChat.searchText(m).toLocaleLowerCase().includes(query)),
    );
    const visible = rows.slice(-state.page * state.pageSize);
    const thread =
      rows.length || (!source.length && !query && !state.active.size)
        ? LinearChat.transcript(task, {
            agent: session.agent,
            title: task.title,
            summary: task.desc,
            messages: visible,
          })
        : '<p class="historyEmpty">조건에 맞는 메시지가 없습니다.</p>';
    return `<p class="historyCount">메시지 ${rows.length}개</p>${rows.length > visible.length ? moreButton("이전 메시지 보기") : ""}<div class="pane-desk historyTranscript">${thread}</div>${visible.some((m) => m.attachment === "note") ? `<div class="historyAttachment">${nav(taskPath(task.id, "history/" + encodeURIComponent(session.id) + "/note"), "작업 노트.md", "file", "btn small")}</div>` : ""}`;
  }
  function render(task, path = []) {
    initialize(task);
    const session = task.chatSessions.find((s) => s.id === path[0]);
    if (session && path[1] === "note" && path.length <= 3) {
      const back = taskPath(task.id, "history/" + encodeURIComponent(session.id));
      return attachmentPage(task.id, path[2], back, back + "/note");
    }
    if (path.length && (!session || path.length !== 1))
      return `<section class="linearHistory"><h2>대화 세션을 찾을 수 없습니다</h2>${nav(taskPath(task.id, "history"), "세션 목록", "back", "btn")}</section>`;
    const state = stateFor(task, session);
    const providers = [
      ...new Set([...providerNames, ...task.chatSessions.map((s) => s.agent)]),
    ];
    const options = session
      ? Object.entries(roles)
      : providers.map((name) => [
          name,
          name,
          task.chatSessions.filter((s) => s.agent === name).length,
        ]);
    const search = session ? "메시지 검색" : "세션 검색";
    const title = session
      ? `<a class="historyBack" href="${historyPath(task)}">${icon("back", 14)}세션 목록</a><div class="historyTitle">${logo(session.agent)}<h2>${esc(sessionTitle(task, session))}</h2></div><p class="historyMeta">${esc(session.agent)} · ${esc(paneLabel(session))} · ${clockText(session.updatedAt)}</p>`
      : "<h2>대화 세션</h2>";
    return `<section class="linearHistory" data-hist-task="${esc(task.id)}" data-hist-id="${esc(session?.id || "")}">${title}<div class="historyControls"><label class="historySearch">${icon("search", 16)}<input type="search" data-hist-query aria-label="${search}" placeholder="${search}" value="${esc(state.query)}"></label>${chips(options, state, session ? "메시지 역할" : "제공자")}</div><div data-hist-results>${session ? conversation(task, session, state) : sessionRows(task, state)}</div></section>`;
  }
  function change(root, update) {
    const task = getTask(root.dataset.histTask);
    if (!task) return;
    const session = task.chatSessions.find((s) => s.id === root.dataset.histId);
    const state = stateFor(task, session);
    update(state);
    root
      .querySelectorAll("[data-hist-chip]")
      .forEach((chip) =>
        chip.setAttribute(
          "aria-pressed",
          chip.dataset.histChip
            ? state.active.has(chip.dataset.histChip)
            : !state.active.size,
        ),
      );
    root.querySelector("[data-hist-results]").innerHTML = session
      ? conversation(task, session, state)
      : sessionRows(task, state);
  }
  document.addEventListener("input", (event) => {
    if (event.target.matches("[data-hist-query]"))
      change(event.target.closest(".linearHistory"), (state) => {
        state.query = event.target.value;
        state.page = 1;
      });
  });
  document.addEventListener("click", (event) => {
    const more = event.target.closest("[data-hist-more]");
    if (more) {
      const root = more.closest(".linearHistory");
      change(root, (state) => state.page++);
      (
        root.querySelector("[data-hist-more]") ||
        root.querySelector("[data-hist-query]")
      )?.focus({ preventScroll: true });
      return;
    }
    const chip = event.target.closest("[data-hist-chip]");
    if (chip)
      change(chip.closest(".linearHistory"), (state) => {
        state.page = 1;
        const key = chip.dataset.histChip;
        if (!key) state.active.clear();
        else if (state.active.has(key)) state.active.delete(key);
        else state.active.add(key);
      });
  });
  window.addEventListener("hashchange", (event) => {
    const before = pieces(new URL(event.oldURL).hash),
      after = pieces();
    if (
      ["workspace", "task"].includes(before[0]) &&
      before[2] === "history" &&
      before[3] &&
      after[0] === before[0] &&
      after[1] === before[1] &&
      after[2] === "history" &&
      !after[3]
    )
      requestAnimationFrame(() =>
        document
          .querySelector(`[data-hist-session="${CSS.escape(before[3])}"]`)
          ?.focus({ preventScroll: true }),
      );
  });
  return { render, liveMessages, record, messageRole };
})();
