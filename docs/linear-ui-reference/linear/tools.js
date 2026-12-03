const mobileWorkspace = matchMedia("(max-width: 760px)");
const workListKey = storeKey + "/list";
let workListState = {};
try {
  workListState = JSON.parse(sessionStorage.getItem(workListKey)) || {};
} catch {}
const workFilter = { query: mobileWorkspace.matches ? workListState.query || "" : "" };
function rememberWorkList(patch) {
  Object.assign(workListState, patch, { query: workFilter.query });
  try { sessionStorage.setItem(workListKey, JSON.stringify(workListState)); } catch {}
}
let listDistance = history.state?.listDistance || 0;
// A fresh deep link has no list entry for the mobile browser's Back gesture.
if (mobileWorkspace.matches && pieces()[0] === "workspace" && getTask(pieces()[1]) &&
    history.state?.listDistance == null && !document.referrer &&
    performance.getEntriesByType("navigation")[0]?.type === "navigate") {
  const url = location.hash;
  history.replaceState(history.state, "", "#workspace");
  history.pushState({ ...history.state, listDistance: 1 }, "", url);
  listDistance = 1;
}
window.addEventListener("pagehide", () => {
  const rows = document.querySelector(".mobileWorkList #workRows");
  if (rows) rememberWorkList({ top: rows.scrollTop });
});
function trackWorkHistory(oldHash) {
  const [route, id] = pieces();
  const [oldRoute, oldId] = pieces(oldHash);
  if (!mobileWorkspace.matches || route !== "workspace" || !id) {
    listDistance = 0;
    return;
  }
  listDistance = history.state?.listDistance ??
    (oldRoute === "workspace" ? oldId ? (listDistance ? listDistance + 1 : 0) : 1 : 0);
  history.replaceState({ ...history.state, listDistance }, "");
}
function backToWorkList() {
  if (history.state?.listDistance > 0) history.go(-history.state.listDistance);
  else location.replace("#workspace");
}
function workTasks() {
  const projects = projectSelection();
  const statuses = pref.workStatuses || [];
  const query = workFilter.query.trim().toLowerCase();
  const sorted = orderedTasks(
    db.tasks.filter(
      (t) =>
        projects.includes(t.project) &&
        (!statuses.length || statuses.includes(t.status)) &&
        [t.title, t.branch, t.project].join(" ").toLowerCase().includes(query),
    ),
  );
  const groupOrder = statuses.length ? statuses : ["progress", "review", "todo", "pending", "done"];
  return sorted.sort(
    (a, b) =>
      groupOrder.indexOf(a.status) - groupOrder.indexOf(b.status),
  );
}
function workspaceSelection(id, path = []) {
  const list = workTasks();
  if (mobileWorkspace.matches) {
    if (id && String(workListState.id) !== String(id)) rememberWorkList({ id });
    return { list, task: id ? getTask(id) : null, path, screen: id ? "detail" : "list" };
  }
  const task = list.find((item) => String(item.id) === String(id)) || list[0];
  // A conversation or pane address belongs to just one task. Keep the tab on a task switch.
  if (task && String(task.id) !== String(id)) {
    path = path.slice(0, 1);
    if (pieces()[0] === "workspace")
      history.replaceState(history.state, "", "#" + taskPath(task.id, path[0], "workspace"));
  }
  return { list, task, path };
}
function workRows(list, id, tab, mobile = false) {
  const groups = new Map();
  for (const task of list) {
    if (!groups.has(task.status)) groups.set(task.status, []);
    groups.get(task.status).push(task);
  }
  return Array.from(groups, ([status, tasks]) => `
    <section class="workGroup" data-status="${esc(status)}" aria-label="${esc(statuses[status])}">
      <h3>${marker(status)}${esc(statuses[status])}<small>${tasks.length}</small></h3>
      <div class="workGroupRows">${tasks.map((t) =>
        `<a href="#${esc(taskPath(t.id, tab, "workspace"))}" data-work-id="${esc(t.id)}" class="worktask ${Number(id) === t.id ? "active" : ""}" ${Number(id) === t.id ? 'aria-current="true"' : ""}><span><b>${esc(t.title)}</b><code>${mobile ? esc(t.project) + " · " : ""}${esc(t.branch)}</code></span>${mobile ? icon("arrow", 14) : ""}</a>`
      ).join("")}</div>
    </section>`).join("") || empty("일치하는 작업이 없습니다.");
}
function terminalWorkspace({ list, task: t, path, screen }, paneMode) {
  const detail = () => `<section id="workDetail" aria-label="선택한 작업" data-task="${esc(t?.id || "")}">${workDetail(t, path, paneMode)}</section>`;
  if (screen === "detail") return `<div class="terminalSplit mobileWorkDetail">${detail()}</div>`;
  const statusPicker = filterPicker("workStatuses", "상태", "activity", states);
  const sort = button(
    pref.sortKeys.length ? "정렬 " + pref.sortKeys.length : "정렬",
    "sort",
    pref.sortKeys.length ? "small marked" : "small",
    "list",
  );
  const onlyList = screen === "list";
  const listPanel = `<aside id="workspaceWorklist" class="worklist" aria-label="작업 목록"${!onlyList && pref.worklistHidden ? " hidden" : ""}><div class="workfilters"><label for="workQuery">작업 검색</label>${input("workQuery", workFilter.query, 'id="workQuery" type="search" placeholder="이름, 브랜치 또는 프로젝트"')}<div class="workFilterActions">${statusPicker}${sort}</div></div><div id="workRows">${workRows(list, onlyList ? workListState.id : t?.id, path[0], onlyList)}</div></aside>`;
  return onlyList ? `<div class="mobileWorkList">${listPanel}</div>`
    : `<div class="terminalSplit${pref.worklistHidden ? " worklistHidden" : ""}">${listPanel}${detail()}</div>`;
}
function worklistAction() {
  return pref.worklistHidden ? ["작업 목록 펼치기", "panelOpen"] : ["작업 목록 접기", "panelClose"];
}
function worklistToggle() {
  const [label, symbol] = worklistAction();
  return `<button type="button" data-act="worklisttoggle" class="iconbtn worklistToggle" aria-label="${label}" aria-expanded="${!pref.worklistHidden}" aria-controls="workspaceWorklist">${icon(symbol, 16)}</button>`;
}
function workDetail(t, path, paneMode) {
  return t ? taskPage(t, path[0] || "terminal", paneMode, path.slice(1), "workspace") : empty("작업을 선택하세요.");
}
function revealHorizontalSelection(container, item) {
  const rows = document.querySelector(container);
  const active = rows?.querySelector(item);
  if (!active || rows.scrollWidth <= rows.clientWidth) return;
  const listRect = rows.getBoundingClientRect();
  const taskRect = active.getBoundingClientRect();
  if (taskRect.right > listRect.right)
    rows.scrollLeft += taskRect.right - listRect.right;
  else if (taskRect.left < listRect.left)
    rows.scrollLeft += taskRect.left - listRect.left;
}
function updateWorkList() {
  const [, id, ...routePath] = pieces();
  const { list, task, path } = workspaceSelection(id, routePath);
  if (mobileWorkspace.matches) {
    const rows = document.getElementById("workRows");
    if (rows) {
      rows.innerHTML = workRows(list, workListState.id, null, true);
      rows.scrollTop = 0;
      rememberWorkList({ top: 0 });
    }
    return;
  }
  const detail = document.getElementById("workDetail");
  const nextId = String(task?.id || "");
  document.getElementById("workRows").innerHTML = workRows(list, task?.id, path[0]);
  if (detail.dataset.task !== nextId || detail.querySelector(".taskDock a.on")?.hash !== "#" + taskPath(task?.id, path[0] || "terminal", "workspace")) {
    detail.dataset.task = nextId;
    detail.innerHTML = workDetail(task, path);
    setModeContext(task?.project, task);
    revealHorizontalSelection(".taskDock", "[aria-current]");
    LinearShortcuts.syncHints();
    if (detail.querySelector("[data-pane-desk]")) updateSessionBadges();
  }
  revealHorizontalSelection("#workRows", ".worktask.active");
}
const noteFor = (t) =>
  `# ${t.title}\n\n${t.desc}\n\n- 프로젝트: ${t.project}\n- 작업 브랜치: ${t.branch}\n- 베이스 브랜치: ${t.base}`;
function attachmentPage(id, mode, back = taskPath(id, "history"), base = "attachment/" + id) {
  let t = getTask(id);
  if (!t || (mode && !["source", "preview"].includes(mode))) return notFound();
  let source = mode === "source";
  return `${panelHead("작업 노트.md", "", nav(back, "대화 기록", "back", "btn"))}<div class="content narrow"><div class="attachmentbar"><div class="docktabs">${nav(base + "/preview", "미리보기", "eye", source ? "" : "on")}${nav(base + "/source", "원문", "file", source ? "on" : "")}</div>${button("원문 복사", "copyattachment", "small", "copy")}</div><article class="card note">${source ? `<pre>${esc(noteFor(t))}</pre>` : `<h2>${esc(t.title)}</h2><p>${esc(t.desc)}</p><ul><li>프로젝트 · ${esc(t.project)}</li><li>작업 브랜치 · <code>${esc(t.branch)}</code></li><li>베이스 브랜치 · <code>${esc(t.base)}</code></li></ul>`}</article></div>`;
}
async function copyNote(t) {
  if (!t) return;
  try {
    await navigator.clipboard.writeText(noteFor(t));
    toast("파일 원문을 복사했습니다.");
  } catch {
    let input = document.createElement("textarea");
    input.value = noteFor(t);
    document.body.append(input);
    input.select();
    const ok = document.execCommand("copy");
    input.remove();
    toast(
      ok
        ? "파일 원문을 복사했습니다."
        : "브라우저가 복사를 허용하지 않았습니다.",
    );
  }
}
function commands() {
  let t = getTask(selected);
  let list = [
    ["sync", "sync", "워크트리 동기화", "sync"],
    ["kanban", "view kanban", viewModes.board.label + " 열기", viewModes.board.icon],
    ["workspace", "view workspace", viewModes.workspace.label + " 열기", viewModes.workspace.icon],
    ["create", "create task", "작업 만들기", "plus"],
  ];
  if (t)
    list.push(
      ...states
        .filter((x) => x[0] !== t.status)
        .map(([v, l]) => [
          "move-" + v,
          "move " + v,
          t.title + " · " + l + "로 이동",
          "activity",
        ]),
    );
  return list;
}
function commandRows(q) {
  return (
    commands()
      .filter((a) => a.join(" ").toLowerCase().includes(q.toLowerCase()))
      .map(
        ([key, cmd, label, sym]) =>
          `<button class="commandRow" data-act="palette:${key}">${icon(sym)}<b>${esc(label)}</b><code>${cmd}</code></button>`,
      )
      .join("") || empty("일치하는 명령이 없습니다.")
  );
}
function commandsPage() {
  return `${panelHead("명령 팔레트")}<div class="content narrow"><div class="searchbox">${icon("search")}<input id="commandQuery" aria-label="명령 검색" placeholder="명령어 또는 작업 검색" autocomplete="off"><kbd>⌘ ⇧ P</kbd></div><div id="commandRows">${commandRows("")}</div></div>`;
}
function runCommand(key) {
  if (key === "sync") {
    perform("sync");
    go("sync-review");
  } else if (key === "workspace") go("workspace");
  else if (key === "kanban") go("board");
  else if (key === "create") perform("new");
  else if (key.startsWith("move-")) {
    let t = getTask(selected),
      status = key.slice(5);
    if (t && statuses[status]) {
      changeStatus(t, status);
      t.log.push("명령 팔레트에서 " + statuses[status] + "로 이동");
      save();
      go("task/" + t.id);
      toast("작업 상태를 변경했습니다.");
    }
  }
}
document.addEventListener("input", (e) => {
  if (e.target.name === "workQuery") {
    workFilter.query = e.target.value;
    updateWorkList();
  }
  if (e.target.id === "commandQuery")
    document.querySelector("#commandRows").innerHTML = commandRows(
      e.target.value,
    );
});
document.addEventListener("ordered-filter-change", (e) => {
  const { id, values } = e.detail;
  if (id !== "workStatuses") return;
  pref.workStatuses = values;
  save();
  render();
});
document.addEventListener("keydown", (e) => {
  if (
    pieces()[0] !== "commands" ||
    dialog.open ||
    !["ArrowDown", "ArrowUp", "Enter"].includes(e.key)
  )
    return;
  const rows = [...document.querySelectorAll(".commandRow")];
  if (!rows.length) return;
  const i = rows.indexOf(document.activeElement);
  if (e.key === "Enter") {
    if (e.target.id === "commandQuery") {
      e.preventDefault();
      rows[0].click();
    }
    return;
  }
  e.preventDefault();
  rows[
    (i + (e.key === "ArrowUp" ? -1 : 1) + rows.length) % rows.length
  ].focus();
});

function hostFolders(desktop) {
  const root =
    desktop === "개발 데스크톱"
      ? "~/dev"
      : desktop === "빌드 데스크톱"
        ? "/srv/build"
        : "/workspace";
  const names =
    desktop === "개발 데스크톱"
      ? [
          "kanvibe",
          "kanvibe-mobile",
          "design-system",
          "release-tools",
          "workspace-docs",
        ]
      : ["kanvibe-server", "ci-scripts", "build-cache", "release-tools"];
  const paths = db.projects
    .filter((p) => p.desktop === desktop)
    .map((p) => p.path);
  return [...new Set([...names.map((name) => root + "/" + name), ...paths])];
}
function folderRows(desktop, query) {
  const folders = hostFolders(desktop).filter((p) =>
    p.toLowerCase().includes(query.trim().toLowerCase()),
  );
  return (
    folders
      .map((path) => {
        const used = db.projects.some(
          (p) => p.desktop === desktop && p.path === path,
        );
        return `<button type="button" class="registryFolder" data-folder="${esc(path)}" ${used ? "disabled" : ""}>${icon("folder", 15)}<code>${esc(path)}</code>${used ? "<small>이미 등록됨</small>" : icon("plus", 14)}</button>`;
      })
      .join("") || empty("일치하는 폴더가 없습니다.")
  );
}
function registrationForm() {
  return form(
    "project",
    field(
      "데스크톱",
      select("desktop", pref.devices, pref.desktop, "data-registry-host"),
    ) +
      field(
        "저장소·폴더 검색",
        input(
          "folderQuery",
          "",
          'placeholder="폴더 이름 또는 경로" autocomplete="off"',
        ),
      ) +
      `<div class="folderResults" aria-label="데스크톱의 저장소와 폴더">${folderRows(pref.desktop, "")}</div>` +
      field(
        "선택한 저장소",
        input(
          "path",
          "",
          'readonly placeholder="위 목록에서 폴더를 선택하세요"',
        ),
      ) +
      field("프로젝트 이름", input("name", "", 'required maxlength="48"')),
    "프로젝트 등록",
  );
}
document.addEventListener("input", (event) => {
  if (event.target.name === "folderQuery") {
    const form = event.target.form;
    form.querySelector(".folderResults").innerHTML = folderRows(
      form.elements.desktop.value,
      event.target.value,
    );
  }
});
document.addEventListener("change", (event) => {
  if (event.target.hasAttribute("data-registry-host")) {
    const form = event.target.form;
    form.elements.path.value = "";
    form.elements.name.value = "";
    form.elements.folderQuery.value = "";
    form.querySelector(".folderResults").innerHTML = folderRows(
      event.target.value,
      "",
    );
  }
});
document.addEventListener("click", (event) => {
  const button = event.target.closest("[data-folder]");
  if (!button || button.disabled) return;
  const form = button.form;
  form.elements.path.value = button.dataset.folder;
  form.elements.name.value = button.dataset.folder.split("/").at(-1);
  for (const row of form.querySelectorAll("[data-folder]"))
    row.setAttribute("aria-pressed", String(row === button));
  form.elements.name.focus();
});
