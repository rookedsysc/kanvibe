const tabs = [
  ["overview", "개요", "board"],
  ["terminal", "터미널", "terminal"],
  ["history", "대화 기록", "clock"],
  ["pr", "풀 리퀘스트", "pull"],
  ["diff", "변경 사항", "diff"],
  ["sessions", viewModes.sessions.label, viewModes.sessions.icon],
  ["hooks", "훅 상태", "flash"],
  ["usage", "사용량", "bars"],
];
const demoFiles = [
  {
    path: "src/board/render.rs",
    add: 24,
    del: 8,
    old: "    board.render_all(cx);",
    next: [
      "    let changed = board.changed_rows();",
      "    board.render_rows(changed, cx);",
    ],
    head: "pub fn update(board: &mut Board, cx: &mut Context) {",
  },
  {
    path: "src/board/model.rs",
    add: 12,
    del: 3,
    old: "    self.rows.clone()",
    next: [
      "    self.rows.iter().filter(|row| row.changed)",
      "        .cloned().collect()",
    ],
    head: "fn changed_rows(&self) -> Vec<Row> {",
  },
  {
    path: "tests/board_render.rs",
    add: 6,
    del: 1,
    old: "    assert!(board.is_ready());",
    next: [
      "    board.update_row(2);",
      "    assert_eq!(board.changed_rows().len(), 1);",
    ],
    head: "fn updates_only_changed_rows() {",
  },
];
const waves = [
  [
    1, 2, 1, 2, 1, 4, 2, 3, 1, 1, 2, 4, 6, 2, 4, 9, 4, 2, 5, 3, 2, 4, 1, 2, 4,
    9, 13, 7, 15, 14, 4, 9, 4, 6, 11, 6, 1, 3, 2, 4, 2, 1,
  ],
  [
    2, 1, 2, 5, 2, 3, 2, 6, 8, 8, 4, 3, 1, 4, 3, 7, 4, 1, 2, 3, 2, 5, 11, 13, 6,
    6, 2, 3, 1, 2, 4, 8, 7, 9, 3, 2, 4, 2, 1, 2, 3, 1,
  ],
  [
    1, 1, 3, 2, 4, 2, 1, 4, 7, 3, 5, 9, 5, 2, 3, 2, 4, 2, 1, 2, 5, 4, 6, 9, 12,
    6, 5, 8, 18, 8, 5, 4, 3, 1, 4, 7, 3, 1, 2, 1, 1, 1,
  ],
];
function wave(n) {
  return `<svg class="wave" viewBox="0 0 126 25" preserveAspectRatio="none" aria-hidden="true">${waves[n % 3].map((v, i) => `<path d="M${i * 3 + 1} 23v-${v + 1}" stroke="currentColor" stroke-width="1.8"/>`).join("")}</svg>`;
}
function boardGroups() {
  if (pref.boardStatuses?.length) return pref.boardStatuses;
  return states.map(([v]) => v);
}
function taskRows(project) {
  const projects = project ? [project] : projectSelection();
  const groups = boardGroups();
  const sorted = orderedTasks(
    db.tasks.filter(t => projects.includes(t.project) && groups.includes(t.status)),
  );
  return groups.flatMap((status) => sorted.filter((t) => t.status === status));
}
function filterPicker(id, label, symbol, options) {
  const selected = pref[id] || [];
  return `<span class="filterPicker" data-active="${selected.length > 0}">
    <span class="filterSymbol" aria-hidden="true">${icon(symbol, 15)}</span>
    ${OrderedFilter.picker({id, label, allLabel: "모든 " + label, options, selected})}</span>`;
}
function statusFilters() {
  const filters = pref.boardStatuses || [];
  return [["all", "전체 작업"], ...states]
    .map(([value, label]) => {
      const all = value === "all",
        rank = filters.indexOf(value) + 1,
        pressed = all ? !filters.length : rank > 0;
      const badge = rank ? `<small class="filterRank" aria-hidden="true">${rank}</small>` : "";
      return `<button type="button" data-act="scope:${value}" class="scope ${pressed ? "active" : ""}" aria-label="${esc(label + (rank ? ", 선택 " + rank + "순위" : ""))}" aria-pressed="${pressed}">${label}${badge}</button>`;
    })
    .join("");
}
function boardPage(project) {
  const ts = taskRows(project);
  if (!ts.some((t) => t.id === selected)) {
    selected = ts[0]?.id;
    focusedBoardTask = undefined;
  }
  const tabsNav = statusFilters();
  const groups = boardGroups();
  const sortCount = pref.sortKeys.length;
  const sortButton = button(sortCount ? "정렬 " + sortCount : "정렬", "sort", sortCount ? "small marked" : "small", "list");
  const columns = groups.map(status => groupRows(status, ts.filter(t => t.status === status)));
  return `<div class="toolrow boardFilters"><div class="scopeTabs" role="group" aria-label="작업 상태">${tabsNav}</div><div class="toolBtns">${sortButton}</div></div>
  <div class="boardwork asKanban"><div class="issues" style="--column-count:${groups.length}">${columns.join("")}${ts.length ? "" : empty("조건에 맞는 작업이 없습니다.")}</div></div>`;
}
function kanbanCard(t) {
  const rank = priorities.indexOf(t.priority) + 1;
  const status = statuses[t.status],
    date = new Date(t.updatedAt);
  const linkedPr = currentAlerts().some(
    ([, , , target]) => target === "task/" + t.id + "/pr",
  );
  const related = db.tasks.filter((other) => other.parentId === t.id).length;
  const tags = [
    linkedPr ? `<span>${icon("pull", 13)}PR</span>` : "",
    related ? `<span>${icon("link", 13)}하위 작업 ${related}</span>` : "",
  ].join("");
  return `<button type="button" class="kanbanCard" data-act="pick:${t.id}" aria-label="${esc([t.title, t.project, t.agent, status, "터미널 열기"].filter(Boolean).join(", "))}">
    <strong>${esc(t.title)}</strong>${t.desc ? `<span class="cardDesc">${esc(t.desc)}</span>` : ""}
    <span class="cardStatusLine"><span class="cardMeta">${marker(t.status)}${esc(status)}</span><span class="cardPrio prio${rank}">P${rank} · ${esc(t.priority)}</span></span>
    <span class="cardProject">${projIcon(t.project)}${esc(t.project)}</span>
    <span class="cardBranch">${icon("git", 13)}<code>${esc(t.branch)}</code></span>
    <span class="cardAgent">${providerIcon(t.agent)}${esc(t.agent || "셸")} · <code>${esc(t.session)}</code></span>
    ${tags ? `<span class="cardRelations">${tags}</span>` : ""}
    <span class="cardDate">${icon("clock", 12)}수정 <time datetime="${esc(t.updatedAt)}">${esc(dateFormat.format(date))}</time></span>
  </button>`;
}
function groupRows(s, tasks) {
  const closed = hiddenGroups.has(s);
  return `<section class="issueGroup" data-status-group="${s}"><div class="grouptitle"><button data-act="group:${s}" aria-expanded="${!closed}">${marker(s)}<b>${statuses[s]}</b><small>${tasks.length}</small></button>${actionIcon(statuses[s] + " 작업 만들기", "new:" + s, "plus")}</div>${closed ? "" : tasks.map(kanbanCard).join("") + button("작업 추가", "new:" + s, "addcard", "plus")}</section>`;
}
const dateFormat = new Intl.DateTimeFormat("ko-KR", {
  dateStyle: "short",
  timeStyle: "short",
});
function props(t, showDates = false) {
  const dates = showDates
    ? [
        ["생성일", t.createdAt],
        ["수정일", t.updatedAt],
      ]
        .map(
          ([label, value]) =>
            `<dt>${icon("clock")}${label}</dt><dd><time datetime="${esc(value)}">${esc(dateFormat.format(new Date(value)))}</time></dd>`,
        )
        .join("")
    : "";
  return `<dl class="props"><dt>${icon("activity")}상태</dt><dd>${statusSelect(t)}</dd><dt>${icon("bars")}우선순위</dt><dd><span class="priority p${priorities.indexOf(t.priority)}"><i></i><i></i><i></i></span>${esc(t.priority)}</dd><dt>${icon("cube")}프로젝트</dt><dd>${projIcon(t.project)}${esc(t.project)}</dd><dt>${icon("terminal")}세션</dt><dd><code>${esc(t.session)}</code></dd>${dates}</dl>`;
}
function fileView(t) {
  let file = demoFiles[detailFile % 3],
    saved = t.files?.[file.path];
  const lines = [
    file.head,
    "− " + file.old,
    ...(saved !== undefined ? saved.split("\n") : file.next).map(
      (x) => "+ " + x,
    ),
    "}",
  ];
  return `<div class="editor"><div class="filelist"><h3>변경 파일 <small>3</small></h3>${demoFiles.map((f, i) => `<button class="filebtn ${i === detailFile ? "active" : ""}" data-act="file:${i}">${icon("file")}<code>${esc(f.path)}</code><em>M</em></button>`).join("")}</div><div class="codepane"><header><code>${esc(file.path)}</code><span class="diffActions"><span class="delta">+${file.add} <em>−${file.del}</em></span>${button("편집", "editfile", "small", "edit")}</span></header><div class="codebody">${lines.map((line, i) => `<div class="codeline ${line[0] === "+" ? "added" : line[0] === "−" ? "removed" : ""}"><i>${i + 1}</i><code>${esc(line)}</code></div>`).join("")}</div></div></div>`;
}
function taskPage(t, tab, paneMode, historyPath = [], route = "task") {
  if (!t || !tabs.some((x) => x[0] === tab)) return notFound();
  const base = taskPath(t.id, null, route) + "/";
  let content = "";
  switch (tab) {
    case "overview":
      content = `<div class="taskCols"><section><div class="overviewIdentity"><div><span class="inlineMeta">${projIcon(t.project)}${esc(t.project)} · ${marker(t.status)}${esc(statuses[t.status])}</span><h1>${esc(t.title)}</h1></div>${button("작업 편집", "edit", "small", "edit")}</div><h2>설명</h2><p>${esc(t.desc)}</p><form data-form="memo" class="formstack taskMemo">${field("작업 메모", `<textarea name="memo" rows="5" placeholder="이 작업에 남길 메모">${esc(t.memo || "")}</textarea>`)}<div class="formActions"><button class="btn primary">메모 저장</button></div></form><h2>최근 활동</h2><div class="timeline">${[...(t.log || []).slice().reverse(), "작업 브랜치 연결", "워크스페이스에 작업 등록"].map((x) => `<p>${esc(x)}</p>`).join("")}</div></section><details class="taskProperties card" open><summary>작업 속성</summary>${props(t, true)}<div class="branchbox">${icon("git")}<code>${esc(t.branch)}</code></div></details></div>`;
      break;
    case "terminal":
      content = terminalView(t, paneMode);
      break;
    case "history":
      content = LinearHistory.render(t, historyPath);
      break;
    case "diff":
      content = fileView(t);
      break;
    case "pr":
      content = `<div class="card"><div class="caseid">${icon("pull")} PULL REQUEST</div><h2>${esc(t.title)}</h2><p><code>${esc(t.branch)}</code> → <code>${esc(t.base)}</code></p><div class="rowline"><b>변경 파일 3개</b><span class="delta">+42 <em>−12</em></span></div>${nav(base + "diff", "변경 사항 검토", "diff", "btn")}</div>`;
      break;
    case "sessions":
      content = sessionView({ scope: "task", taskId: t.id });
      break;
    case "hooks":
      content = `<h2>세션 훅</h2>${["작업 상태 수신", "세션 시작 이벤트", "저장소 변경 감지"].map((x) => line(x, "활성", "check")).join("")}`;
      break;
    case "usage":
      content = ProviderUsage.render({ accounts: pref.accounts });
      break;
  }
  return `<nav class="docktabs taskDock" aria-label="작업 도구">${tabs.map(([k, label, symbol]) => `<a href="#${esc(base + k)}" ${k === tab ? 'class="on" aria-current="page"' : ""}>${icon(symbol)}<span>${esc(label)}</span></a>`).join("")}</nav><div class="content taskSurface ${tab === "terminal" ? "taskTerminal" : tab === "sessions" ? "taskSessions" : ""}">${content}</div>`;
}
function line(title, value, symbol) {
  return `<div class="rowline"><div>${icon(symbol)}<b>${esc(title)}</b></div><span>${esc(value)}</span></div>`;
}
function notFound() {
  return `<div class="missing"><code>404</code><h1>화면을 찾을 수 없습니다</h1><p>주소를 확인하거나 칸반으로 돌아가세요.</p>${nav("board", "칸반으로", "back", "btn primary")}</div>`;
}

function terminalView(t, mode) {
  const [route, , tab, number, pane, display] = pieces();
  const targetPane = ["workspace", "task"].includes(route) && tab === "terminal" && number && pane
    ? {tab: Number(number), number: Number(pane)} : undefined;
  return PaneDesk.render({
    ...terminalPreviewConfig(t),
    get chatSessions() { return t.chatSessions || []; },
    get messages() { return t.messages || []; },
    targetPane,
    navigationKey: location.hash,
    onSessionsChanged: updateSessionBadges,
    mode: targetPane && display === "chat" ? "chat" : mode,
    chatComposer: LinearChat.composer,
    chatTranscript: (context) => LinearChat.transcript(t, context),
    chatMessages: (source) => LinearHistory.liveMessages(t, source),
    onSend: (source) => {
      const { mode, text, output } = source;
      LinearHistory.record(t, source);
      const lines = Array.isArray(output)
        ? output
        : output
          ? [String(output)]
          : [];
      if (mode === "terminal") {
        if (text.trim() === "clear") t.terminal = [];
        else {
          t.terminal ??= [];
          t.terminal.push("$ " + text, ...lines);
        }
      }
      touchTask(t);
      save();
    },
  });
}
