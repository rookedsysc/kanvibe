"use strict";

// Fixture output belongs to one specific first launch, just like the child agents below.
const initialSessionActivity = {
  128: {
    agent: "Codex",
    status: "running",
    title: "칸반 보드 변경 행 점검",
    messages: [
      { role: "user", text: "상태를 바꾸면 어느 열이 다시 그려져요?" },
      { role: "assistant", text: "변경 전후의 렌더링 기록을 비교하고 있어요." },
      {
        role: "tool",
        toolCall: {
          name: "Read",
          summary: "board-render.trace",
          status: "completed",
          output: "5개 열 중 2개 변경",
        },
      },
    ],
    logs: [
      "$ codex",
      "> board-render.trace",
      "todo → progress   changed: 2 / 5 columns",
      "Checking row invalidation…",
    ],
    children: [
      {
        id: "render",
        name: "렌더링 병목 분석",
        lastActiveAt: "2025-11-19T01:59:00Z",
        agent: "Codex",
        status: "running",
        messages: [
          {
            role: "tool",
            toolCall: {
              name: "Read",
              summary: "board_model.rs",
              status: "running",
            },
          },
        ],
      },
      {
        id: "checks",
        name: "변경 행 회귀 테스트",
        lastActiveAt: "2025-11-19T01:53:00Z",
        agent: "Codex",
        status: "idle",
        messages: [
          {
            role: "assistant",
            text: "변경된 두 열을 확인했습니다. 검토를 기다리고 있어요.",
          },
        ],
      },
    ],
  },
  127: {
    agent: "Claude",
    status: "running",
    title: "모바일 연결 코드 흐름 확인",
    messages: [
      {
        role: "assistant",
        text: "저장된 데스크톱 연결에서 만료된 코드를 다시 발급하는 흐름을 점검하고 있어요.",
      },
    ],
    logs: [
      "$ claude",
      "> connection_screen.dart",
      "Checking saved desktop connections…",
    ],
    children: [
      {
        id: "pairing",
        name: "만료된 코드 처리 확인",
        lastActiveAt: "2025-11-18T00:57:00Z",
        agent: "Claude",
        status: "running",
        messages: [
          {
            role: "assistant",
            text: "만료된 코드를 다시 발급하는 경로를 확인하고 있어요.",
          },
        ],
      },
    ],
  },
  124: {
    agent: "Codex",
    status: "running",
    title: "복구된 터미널 탭 검증",
    messages: [
      {
        role: "tool",
        toolCall: {
          name: "Test",
          summary: "작업 세션 복원",
          status: "completed",
          output: "활성 pane 복원 확인",
        },
      },
    ],
    logs: [
      "$ codex",
      "> restore workspace",
      "Verifying active pane after restore…",
    ],
    children: [],
  },
  126: {
    agent: "Claude",
    status: "idle",
    title: "설정 화면 탐색 검토",
    logs: [
      "$ claude",
      "> settings/navigation",
      "Navigation review complete. Waiting for input.",
    ],
    children: [],
  },
  119: {
    agent: "Codex",
    status: "stopped",
    title: "세션별 사용량 확인",
    logs: ["$ codex", "> usage snapshot", "3 providers checked", "$ exit"],
    children: [],
  },
};
const sessionStates = {
  running: ["실행 중", "activity"],
  idle: ["입력 대기", "clock"],
};
const sessionCollator = new Intl.Collator("ko", { numeric: true, sensitivity: "base" });
const sessionSort = BoardSort.define("linear-sessions", {
  fields: {
    lastActivityAt: ["최근 활동", "오래된 순", "최신순", "desc"],
    title: ["작업 이름", "가나다순", "역순"],
    project: ["프로젝트", "가나다순", "역순"],
    agent: ["에이전트", "가나다순", "역순"],
    status: ["세션 상태", "실행 우선", "대기 우선"],
  },
  fallback: { field: "lastActivityAt", direction: "desc" },
  defaultHint: "기본 순서는 최근 활동순입니다.",
  compareText: sessionCollator.compare,
  compareTies: (a, b) =>
    sessionCollator.compare(a.task.project, b.task.project) ||
    sessionCollator.compare(a.task.title, b.task.title) ||
    a.pane.tab - b.pane.tab || a.pane.number - b.pane.number ||
    sessionCollator.compare(a.pane.key, b.pane.key),
});
function sessionSortKeys(state) {
  if (Array.isArray(state.sortKeys)) return sessionSort.normalize(state.sortKeys);
  if (state.sort === "recent" || state.sort === "oldest") {
    return [{ field: "lastActivityAt", direction: state.sort === "recent" ? "desc" : "asc" }];
  }
  return sessionSort.normalize([{ field: state.sort, direction: "asc" }]);
}
function migrateSessionSorts() {
  let changed = false;
  for (const scope of ["sessionBoard", "taskSessionBoard"]) {
    const state = pref[scope];
    if (state && Object.hasOwn(state, "sort")) {
      state.sortKeys = sessionSortKeys(state);
      delete state.sort;
      changed = true;
    }
  }
  if (changed) save();
}
migrateSessionSorts();
let activeSessions = [];
function liveStatuses(statuses) {
  return Array.isArray(statuses)
    ? [...new Set(statuses.filter((s) => Object.hasOwn(sessionStates, s)))]
    : [];
}
for (const scope of ["sessionBoard", "taskSessionBoard"]) {
  const stored = pref[scope];
  if (
    stored?.statuses &&
    JSON.stringify(stored.statuses) !==
      JSON.stringify(liveStatuses(stored.statuses))
  ) {
    stored.statuses = liveStatuses(stored.statuses);
    save();
  }
}
function taskPaneLayout(task) {
  return (
    pref.layouts[task.project] ||
    pref.layouts["전체 프로젝트"] || { kind: "vertical", cmds: [] }
  );
}
function terminalPreviewConfig(task) {
  const layout = taskPaneLayout(task),
    fixture = initialSessionActivity[task.id];
  const defaultAgent = PaneDesk.providerForCommand(
    layout.cmds?.[0] || task.agent,
  );
  const seed = fixture?.agent === defaultAgent ? fixture : null;
  const recorded = task.chatSessions || [];
  const chatSessions =
    fixture?.status === "stopped"
      ? [
          ...recorded,
          {
            id: "demo-finished",
            paneId: "tab-1/pane-1",
            agent: fixture.agent,
            command: fixture.agent.toLowerCase(),
            title: fixture.title,
            updatedAt: task.createdAt,
            logs: fixture.logs,
            open: false,
          },
        ]
      : recorded;
  return {
    taskId: String(task.id),
    title: task.title,
    project: task.project,
    branch: task.branch,
    agent: task.agent,
    session: task.session,
    summary: task.desc,
    path: db.projects.find((p) => p.name === task.project)?.path,
    layout: layout.kind,
    commands: layout.cmds,
    updatedAt: task.updatedAt,
    chatSessions,
    messages: task.messages || [],
    logs: task.terminal ?? (seed && seed.status !== "stopped" ? seed.logs : []),
    initialStatus: seed?.status === "idle" ? "idle" : undefined,
  };
}
function relatedSession(task, pane) {
  const candidates = task.chatSessions?.filter(
    (s) =>
      s.open !== false && (!s.paneId || s.paneId === pane.id) &&
      (s.launch == null || pane.launch == null || s.launch === pane.launch),
  );
  if (!candidates?.length) return;
  const byHistory =
    pane.historySession != null &&
    candidates.find((s) => s.id === pane.historySession);
  return (
    byHistory ||
    candidates.find(
      (s) =>
        pane.launch != null &&
        s.launch === pane.launch &&
        s.paneId === pane.id &&
        (!s.agent || s.agent === pane.agent),
    )
  );
}
function liveState(state) {
  if (
    ["running", "working", "executing", "active", "streaming"].includes(state)
  )
    return "running";
  if (["idle", "ready", "waiting", "waiting_for_input"].includes(state))
    return "idle";
  return null;
}
function terminalLines(logs) {
  if (!Array.isArray(logs)) return [];
  // Snapshots contain printable PTY lines. Drop display controls, retaining visible link text and spacing.
  const lines = logs.slice(-80).filter((line) => typeof line === "string").flatMap((line) =>
    line.replace(/\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g, "")
      .replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, "")
      .replace(/\r\n/g, "\n").split("\n")
      .map((part) => part.replace(/\r$/, "").split("\r").pop().replace(/[\x00-\x08\x0b-\x1f\x7f]/g, "")),
  ).slice(-80);
  return lines.some((line) => line.trim()) ? lines : [];
}
function sessionFeed(messages, logs, lastOutputKind) {
  const events = (Array.isArray(messages) ? messages : []).filter(
    (m) => m && (typeof m.text === "string" || m.toolCall),
  ).slice(-3);
  const lines = terminalLines(logs);
  if (!lines.length) return events;
  const terminal = { role: "output", lines };
  return lastOutputKind === "chat" ? [terminal, ...events] : [...events, terminal];
}
function sessionChildren(record, fixture, pane) {
  const children =
    record?.children ?? record?.runningSubtasks ?? fixture?.children ?? [];
  if (!Array.isArray(children)) return [];
  return children.flatMap((child, i) => {
    if (!child || child.open === false || child.connected === false) return [];
    const agent = PaneDesk.providerForCommand(
      child.agent ?? child.provider ?? pane.agent,
    );
    const status = liveState(
      child.status ||
        child.state ||
        (record?.runningSubtasks === children ? "running" : undefined),
    );
    if (!agent || !status) return [];
    const last = child.preview || child.lastOutput;
    return [
      {
        id: child.id ?? i,
        name: child.name || child.title || "서브에이전트",
        agent,
        status,
        children: sessionChildren(child, null, { agent }),
        feed: sessionFeed(
          child.messages,
          child.logs?.length ? child.logs : typeof last === "string" ? [last] : [],
          child.lastOutputKind,
        ),
        lastActiveAt:
          child.lastActiveAt || child.lastActivityAt || child.updatedAt,
      },
    ];
  });
}
function refreshActiveSessions() {
  activeSessions = db.tasks.flatMap((task) => {
    const sample = initialSessionActivity[task.id];
    const panes = PaneDesk.terminalSnapshots(terminalPreviewConfig(task), {
      includeDefault: !!sample && sample.status !== "stopped",
      liveOnly: true,
    });
    return panes.flatMap((pane) => {
      const status = liveState(pane.status);
      const agent = PaneDesk.providerForCommand(pane.agent);
      if (!pane.canOpen || !status || !agent) return [];
      const fixture =
        sample?.agent === agent &&
        pane.tab === 1 &&
        pane.number === 1 &&
        pane.launch === 0 &&
        sample.status !== "stopped"
          ? sample
          : null;
      if (pane.previewOnly && !fixture) return [];
      const record = relatedSession(task, pane);
      // The task history retains structured tool calls; the PTY snapshot also covers older panes.
      const history = (task.messages || []).filter((m) =>
        record
          ? m.historySession === record.id
          : !m.historySession &&
            pane.launch === 0 &&
            (m.paneId === pane.id ||
              (!m.paneId && pane.tab === 1 && pane.number === 1)),
      );
      const hasFixtureOutput = fixture?.logs?.length && fixture.logs.every((line, i) => pane.logs[i] === line);
      const messages = history.length ? history : pane.messages.length ? pane.messages : hasFixtureOutput ? fixture.messages : [];
      return [
        {
          task,
          pane,
          status,
          title: record?.currentTask || record?.title || "",
          feed: sessionFeed(messages, pane.logs, pane.lastOutputKind),
          children: sessionChildren(record, fixture, pane),
        },
      ];
    });
  });
}
const sessionDisplay = (() => {
  const expanded = new Map();
  const stateKeys = Object.keys(sessionStates);
  const clock = new Intl.DateTimeFormat("ko", {
    month: "numeric",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
  const key = (value) => `data-sb-key="${esc(value)}"`;
  function logo(agent) {
    return providerIcon(agent || "shell");
  }
  function viewState(scope) {
    const field = scope === "task" ? "taskSessionBoard" : "sessionBoard";
    return pref[field] || {};
  }
  function updateState(root, patch) {
    const field =
      root.dataset.scope === "task" ? "taskSessionBoard" : "sessionBoard";
    pref[field] = { ...viewState(root.dataset.scope), ...patch };
    save();
    redraw();
  }
  function statusBadge(status) {
    const [label, symbol] = sessionStates[status] || ["상태 미기록", "dot"];
    return `<span class="sbBadge" data-kind="${status}">${icon(symbol, 12)}${label}</span>`;
  }
  function timeText(ms) {
    const stamp = new Date(ms);
    return ms && Number.isFinite(stamp.getTime())
      ? `<time datetime="${stamp.toISOString()}">${esc(clock.format(stamp))}</time>`
      : "";
  }
  function countsOf(rows) {
    return Object.fromEntries(
      stateKeys.map((s) => [s, rows.filter((row) => row.status === s).length]),
    );
  }
  function filters(rows, scope, state) {
    const selected = liveStatuses(state.statuses),
      counts = countsOf(rows);
    return `<div class="sbToolbar" ${key("toolbar")}><div class="sbStatusSet" role="group" aria-label="에이전트 세션 상태 필터">${[
      "all",
      ...stateKeys,
    ]
      .map((s) => {
        const all = s === "all",
          on = all ? !selected.length : selected.includes(s),
          n = all ? rows.length : counts[s];
        return `<button type="button" data-sb-status="${s}" aria-pressed="${on}" ${key("filter/" + s)}>${on ? icon("check", 12) : ""}${all ? "전체" : sessionStates[s][0]}<small>${n}</small></button>`;
      })
      .join(
        "",
      )}</div><div class="sbControls">${sortButton(scope, sessionSortKeys(state))}</div></div>`;
  }
  function sortButton(scope, rules) {
    const count = rules.length;
    return `<button type="button" class="btn small sbSort${count ? " marked" : ""}" data-act="sessionSort:${scope}" data-sb-sort ${key("sort")} aria-label="세션 정렬, ${count}개 기준" aria-haspopup="dialog">${icon("list", 14)}정렬${count ? " " + count : ""}</button>`;
  }
  function openSort(scope) {
    pop("세션 정렬", form("sessionSort", sessionSort.editor(sessionSortKeys(viewState(scope))), "적용"));
    dialog.querySelector("form").dataset.scope = scope;
  }
  function applySort(formElement) {
    const scope = formElement.dataset.scope === "task" ? "task" : "global";
    const field = scope === "task" ? "taskSessionBoard" : "sessionBoard";
    const state = { ...viewState(scope) };
    delete state.sort;
    pref[field] = { ...state, sortKeys: sessionSort.normalize(sessionSort.read(formElement)) };
    save();
    closePop();
    redraw();
    document.querySelector(`.sessionBoard[data-scope="${scope}"] [data-sb-sort]`)?.focus({ preventScroll: true });
    toast("정렬을 적용했습니다.");
  }
  function sortValue(row, field) {
    switch (field) {
      case "lastActivityAt": return row.pane.lastActivityAt;
      case "title": return row.task.title;
      case "project": return row.task.project;
      case "agent": return row.pane.agent || "셸";
      case "status": return stateKeys.indexOf(row.status);
    }
  }
  const roleLabels = {
    user: "사용자",
    assistant: "답변",
    system: "시스템",
    developer: "개발자",
    reasoning: "추론",
    unknown: "메시지",
  };
  const toolStates = {
    running: "실행 중",
    executing: "실행 중",
    completed: "완료",
    failed: "실패",
    canceled: "취소",
  };
  function printable(value) {
    if (value == null) return "";
    const text =
      typeof value === "string" ? value : JSON.stringify(value, null, 2) || "";
    return text.length > 900 ? text.slice(0, 900) + "…" : text;
  }
  function terminalPreview(lines) {
    const turns = [];
    for (const line of lines) {
      if (line.startsWith("$ ")) turns.push({ command: line.slice(2), output: [] });
      else {
        if (!turns.length) turns.push({ command: "", output: [] });
        turns.at(-1).output.push(line);
      }
    }
    const content = turns.map(({ command, output }) => `<div class="sbTerminalTurn">${command ? `<code class="sbCommand"><span aria-hidden="true">$</span> ${esc(command)}</code>` : ""}${output.length ? `<pre>${esc(output.join("\n"))}</pre>` : ""}</div>`).join("");
    return `<section class="sbTerminalPreview" data-activity="output" ${key("terminal-preview")}><div class="sbTerminalLabel">${icon("terminal", 12)}터미널 출력</div><div class="sbTerminalScroll" role="region" aria-label="터미널 출력 미리보기" tabindex="0"><div class="sbTerminalTurns">${content}</div></div></section>`;
  }
  function feedHTML(entries) {
    const activity = entries
      .map((m) => {
        if (m.role === "output" && Array.isArray(m.lines)) return terminalPreview(m.lines);
        const role = LinearHistory.messageRole(m);
        if (role === "tool") {
          const call = m.toolCall || {};
          const details = [
            ["입력", call.args],
            ["결과", call.output ?? m.text],
          ]
            .filter(([, value]) => value != null && value !== "")
            .map(
              ([label, value]) =>
                `<div class="sbToolResult"><small>${label}</small><pre>${esc(printable(value))}</pre></div>`,
            )
            .join("");
          const summary = `<span class="sbToolName">${icon("terminal", 12)}<b>${esc(call.name || "도구")}</b></span>${call.summary ? `<span class="sbToolSummary">${esc(printable(call.summary))}</span>` : ""}
          <span class="sbToolState" data-tool-state="${esc(call.status || "")}">${esc(toolStates[call.status] || "기록")}</span>`;
          const callKey =
            call.id || [call.name, call.summary, m.timestamp].join("/");
          return details
            ? `<details class="sbToolEvent" data-activity="tool" ${key("tool/" + callKey)}><summary>${summary}${icon("down", 10)}</summary>${details}</details>`
            : `<div class="sbToolEvent" data-activity="tool">${summary}</div>`;
        }
        const label = roleLabels[role] || "메시지";
        return `<div class="sbMessageEvent" data-activity="${esc(role)}"><small>${esc(label)}</small>
        ${m.text ? `<p>${esc(printable(m.text))}</p>` : ""}</div>`;
      })
      .join("");
    return `<div class="sbFeed" data-camera-no-pan aria-label="최근 활동">${activity || '<p class="sbWaiting">새 활동을 기다리는 중</p>'}</div>`;
  }
  function branchControl(scope, path) {
    const name = scope + "/" + path;
    const id = "sb-group-" + encodeURIComponent(name);
    const open = expanded.get(name) ?? true;
    return {
      button: `type="button" data-sb-toggle="${esc(name)}" aria-expanded="${open}" aria-controls="${esc(id)}"`,
      group: `id="${esc(id)}" role="group"${open ? "" : " hidden"}`,
    };
  }
  function countChildren(nodes) {
    return nodes.reduce((count, child) => count + 1 + countChildren(child.children), 0);
  }
  function childBranches(children, scope, path) {
    if (!children.length) return { toggle: "", group: "" };
    const control = branchControl(scope, path);
    const nodes = children.map(child => {
      const childPath = path + "/" + encodeURIComponent(child.id);
      const nested = childBranches(child.children, scope, childPath);
      return `<div class="sbBranch sbChildBranch" ${key(childPath)}>
        <article class="sbChild" data-pane-status="${child.status}"><div class="sbChildHead">${logo(child.agent)}<b>${esc(child.name)}</b>${statusBadge(child.status)}</div>
        ${feedHTML(child.feed)}<div class="sbPaneMeta"><span>${esc(child.agent)}</span>${timeText(child.lastActiveAt)}</div>${nested.toggle}</article>${nested.group}</div>`;
    });
    return {
      toggle: `<button class="sbChildToggle" ${control.button}>${icon("git", 13)}하위 세션 ${children.length}개${icon("down", 12)}</button>`,
      group: `<div class="sbBranchList sbChildGrid" ${control.group} aria-label="하위 세션">${nodes.join("")}</div>`,
    };
  }
  function paneCard(row, scope) {
    const { pane: p, task, status, children, title, feed } = row;
    const target =
      "#" + taskPath(task.id, `terminal/${p.tab}/${p.number}/chat`);
    const address = "탭 " + p.tab + " · Pane " + p.number;
    const description = [task.title, p.agent, address, "채팅 열기"].join(" · ");
    const nested = childBranches(children, scope, "children/" + p.key);
    return `<div class="sbBranch sbPaneBranch" ${key("branch/" + p.key)}>
      <article class="sbPane" ${key(p.key)} data-pane-status="${status}" aria-label="${esc(p.agent + " " + address)}">
        <div class="sbPaneHead"><a href="${target}" class="sbOpen" aria-label="${esc(description)}" title="이 pane의 채팅 열기">${logo(p.agent)}<b>${esc(p.agent)}</b>${statusBadge(status)}${icon("external", 15)}</a></div>
        ${title ? `<div class="sbActivity">${esc(title)}</div>` : ""}${feedHTML(feed)}
        <div class="sbPaneMeta"><span>${esc(task.session)} · ${esc(address)}</span>${timeText(p.lastActivityAt)}</div>${nested.toggle}
      </article>${nested.group}</div>`;
  }
  function taskBranch(items, scope) {
    const task = items[0].task;
    const path = "task/" + task.id;
    const control = branchControl(scope, path);
    return `<div class="sbBranch sbTask" ${key(path)}>
      <button class="sbNode sbTaskHead" ${control.button}><b>${esc(task.title)}</b>${icon("down", 12)}
        <code>${esc(task.branch)}</code><small>세션 ${items.length}개</small></button>
      <div class="sbBranchList sbPanes" ${control.group} aria-label="${esc(task.title)} 세션">${items.map(row => paneCard(row, scope)).join("")}</div></div>`;
  }
  function tree(rows, scope) {
    const projects = new Map();
    for (const row of rows) {
      if (!projects.has(row.task.project)) projects.set(row.task.project, new Map());
      const tasks = projects.get(row.task.project);
      if (!tasks.has(row.task.id)) tasks.set(row.task.id, []);
      tasks.get(row.task.id).push(row);
    }
    const groups = Array.from(projects, ([name, tasks]) => {
      const path = "project/" + name;
      const control = branchControl(scope, path);
      return `<div class="sbBranch sbProjectGroup" ${key(path)}>
        <button class="sbNode sbProjectHead" ${control.button}>${projIcon(name)}<b>${esc(name)}</b>${icon("down", 12)}<small>작업 ${tasks.size}개</small></button>
        <div class="sbBranchList sbTasks" ${control.group} aria-label="${esc(name)} 작업">${Array.from(tasks.values(), items => taskBranch(items, scope)).join("")}</div></div>`;
    });
    const hasChildren = rows.some(row => row.children.length);
    return `<div class="sbTree" ${key("tree")}><div class="sbColumns" aria-hidden="true"><span>프로젝트</span><span>작업</span><span>${viewModes.sessions.label}</span>${hasChildren ? "<span>하위 세션</span>" : ""}</div>
      ${groups.join("")}</div>`;
  }
  function render({ scope = "global", taskId = "" } = {}) {
    const state = viewState(scope);
    const all =
      scope === "task"
        ? activeSessions.filter(
            (r) => String(r.task.id) === String(taskId),
          )
        : activeSessions;
    const filterProjects = scope === "global" || pieces()[0] === "task";
    const projects = filterProjects && Array.isArray(state.projects)
      ? all.filter((row) => state.projects.includes(row.task.project))
      : all;
    const statuses = liveStatuses(state.statuses);
    const visible = sessionSort.order(
      projects.filter((row) => !statuses.length || statuses.includes(row.status)),
      sessionSortKeys(state),
      sortValue,
    );
    const labels = scope === "task" ? "작업의 에이전트 세션" : viewModes.sessions.label;
    return `<section class="sessionBoard" data-scope="${esc(scope)}" data-task-id="${esc(taskId)}" aria-label="${labels}">${filters(projects, scope, state)}
    <div class="sbResults" ${key("count")} role="status">${viewModes.sessions.label} ${visible.length}개 <span>· 서브에이전트 ${visible.reduce((n, r) => n + countChildren(r.children), 0)}개</span></div>
    ${SessionCanvas.render(scope + "/" + taskId, visible.length ? tree(visible, scope + "/" + taskId) : "", all.length ? "조건에 맞는 에이전트 세션이 없습니다." : "연결된 에이전트 세션이 없습니다.")}</section>`;
  }
  // Keep keyboard focus, expanded tool calls, and unchanged terminal output in place on a live update.
  function patch(old, node) {
    if (old.isEqualNode(node)) return;
    if (old.nodeType === Node.TEXT_NODE) {
      old.nodeValue = node.nodeValue;
      return;
    }
    for (const attr of old.getAttributeNames()) {
      if (old.tagName === "DETAILS" && attr === "open") continue;
      if (!node.hasAttribute(attr)) old.removeAttribute(attr);
    }
    for (const attr of node.attributes) {
      if (old.tagName === "DETAILS" && attr.name === "open") continue;
      if (old.getAttribute(attr.name) !== attr.value)
        old.setAttribute(attr.name, attr.value);
    }
    const before = [...old.childNodes];
    const keyed = new Map(
      before.filter((n) => n.dataset?.sbKey).map((n) => [n.dataset.sbKey, n]),
    );
    const kept = new Set();
    let cursor = old.firstChild;
    for (const fresh of [...node.childNodes]) {
      const key = fresh.dataset?.sbKey;
      const match = key
        ? keyed.get(key)
        : cursor && !cursor.dataset?.sbKey && cursor.nodeName === fresh.nodeName
          ? cursor
          : null;
      if (match && match.nodeName === fresh.nodeName) {
        if (match !== cursor) {
          if (old.moveBefore && old.isConnected) old.moveBefore(match, cursor);
          else old.insertBefore(match, cursor);
        }
        patch(match, fresh);
        kept.add(match);
        cursor = match.nextSibling;
      } else {
        old.insertBefore(fresh, cursor);
        kept.add(fresh);
      }
    }
    for (const n of before) if (!kept.has(n)) n.remove();
  }
  function redraw() {
    for (const root of document.querySelectorAll(".sessionBoard")) {
      const fresh = document.createElement("template");
      fresh.innerHTML = render({
        scope: root.dataset.scope,
        taskId: root.dataset.taskId,
      });
      const focus = root.contains(document.activeElement)
        ? document.activeElement
        : null;
      const taskKey = focus?.closest(".sbTask")?.dataset.sbKey;
      patch(root, fresh.content.firstElementChild);
      if (focus && document.activeElement !== focus) {
        const next = focus.isConnected
          ? focus
          : (taskKey &&
              root.querySelector(
                `[data-sb-key="${CSS.escape(taskKey)}"] > .sbTaskHead`,
              )) ||
            root.querySelector('[data-sb-status="all"]');
        next?.focus({ preventScroll: true });
      }
    }
  }
  function rootOf(e) {
    return e.target.closest?.(".sessionBoard");
  }
  document.addEventListener("click", (e) => {
    const root = rootOf(e);
    if (!root) return;
    const toggle = e.target.closest("[data-sb-toggle]");
    if (toggle) {
      expanded.set(toggle.dataset.sbToggle, toggle.getAttribute("aria-expanded") !== "true");
      redraw();
      return;
    }
    const control = e.target.closest("[data-sb-status]");
    if (control) {
      const current = liveStatuses(viewState(root.dataset.scope).statuses);
      const status = control.dataset.sbStatus;
      updateState(root, {
        statuses:
          status === "all"
            ? []
            : current.includes(status)
              ? current.filter((s) => s !== status)
              : [...current, status],
      });
    }
  });
  return { render, redraw, openSort, applySort };
})();
function sessionView(options = {}) {
  return sessionDisplay.render(options);
}
function updateSessionBadges() {
  refreshActiveSessions();
  for (const count of document.querySelectorAll("[data-live-count]"))
    count.textContent = activeSessions.length;
  document
    .querySelector(".liveSummary")
    ?.setAttribute(
      "aria-label",
      viewModes.sessions.label + " " + activeSessions.length + "개 열기",
    );
  sessionDisplay.redraw();
}
let sessionRefresh;
function scheduleSessionRefresh() {
  clearTimeout(sessionRefresh);
  sessionRefresh = setTimeout(updateSessionBadges, 35);
}
window.addEventListener("pane-desk-sessions-changed", scheduleSessionRefresh);
window.addEventListener("storage", (event) => {
  if (event.key === storeKey && event.newValue) {
    try {
      const next = JSON.parse(event.newValue);
      if (next.tasks && next.prefs) {
        // Pane callbacks can still hold the task object while a monitor in another tab changes its filters.
        const current = new Map(db.tasks.map((task) => [task.id, task]));
        const tasks = next.tasks.map((task) =>
          Object.assign(current.get(task.id) || {}, task),
        );
        Object.assign(pref, next.prefs);
        Object.assign(db, next, { prefs: pref, tasks });
        updateSessionProjectSidebar();
      }
    } catch {
      return;
    }
  } else if (!event.key?.startsWith("kanvibe.preview.panes.v1.linear.")) return;
  scheduleSessionRefresh();
});
