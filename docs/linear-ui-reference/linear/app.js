const app = document.querySelector("#app"),
  dialog = document.querySelector("#dialog");
let overlayOrigin = null;
const overlayTitle = (hash) =>
  ({ "#search": "빠른 검색", "#notifications": "알림 센터" })[hash];
function showRouteDialog(hash) {
  const search = hash === "#search";
  pop(
    overlayTitle(hash),
    search
      ? `<div class="dialogbody"><div class="searchbox">${icon("search")}<input id="routeSearch" aria-label="작업 검색" placeholder="작업 이름, 프로젝트 또는 브랜치" autocomplete="off"></div><div id="searchResults">${searchRows("")}</div></div>`
      : notificationsContent(),
  );
  if (search) dialog.querySelector("#routeSearch").focus();
}
function searchOverlayOpen() {
  return dialog.open && !!dialog.querySelector("#routeSearch");
}
function openRouteDialog(hash, trigger = document.activeElement) {
  if (overlayTitle(location.hash)) return;
  overlayOrigin = {
    hash: location.hash,
    trigger,
    scroll: window.scrollY,
    title: document.title,
  };
  if (hash !== "#search")
    history.pushState({ overlayBase: location.hash || "#board" }, "", hash);
  showRouteDialog(hash);
  document.title = overlayTitle(hash) + " · KanVibe";
}
function dismissRouteDialog() {
  if (searchOverlayOpen() && overlayOrigin && !overlayTitle(location.hash)) {
    const origin = overlayOrigin;
    overlayOrigin = null;
    closePop();
    document.title = origin.title;
    origin.trigger?.focus({ preventScroll: true });
    window.scrollTo(0, origin.scroll);
    return;
  }
  if (history.state?.overlayBase || history.state?.notificationBase)
    history.back();
  else location.replace("#board");
}
function activeNav(path, label, symbol, active, badge = "") {
  return `<a href="#${esc(path)}" title="${esc(label)}" class="navitem ${active ? "active" : ""}" ${active ? 'aria-current="page"' : ""}>${icon(symbol)}<span>${esc(label)}</span>${path === "sessions" ? `<small data-live-count>${esc(badge)}</small>` : ""}</a>`;
}
let sidebarProjectQuery = "";
let sidebarProjectMarkup = "";
function projectSelection() {
  return db.projects.map((p) => p.name).filter(
    (name) => pref.workProjects === null || pref.workProjects.includes(name),
  );
}
function setProjectSelection(names) {
  if (names === null) {
    pref.workProjects = null;
    return;
  }
  const selected = db.projects.map((p) => p.name).filter((name) => names.includes(name));
  pref.workProjects = selected.length > 0 && selected.length === db.projects.length ? null : selected;
}
function toggleProject(name) {
  if (!name) return setProjectSelection(null);
  const selected = projectSelection();
  setProjectSelection(selected.includes(name)
    ? selected.filter((project) => project !== name)
    : [...selected, name]);
}
function sessionProjectField(route) {
  if (viewModeFor(route) === "sessions") return "sessionBoard";
  if (route === "task" && pieces()[2] === "sessions") return "taskSessionBoard";
  return null;
}
function sidebarProjects(route) {
  const sessionField = sessionProjectField(route);
  const filtering = sessionField || ["workspace", "board", "project"].includes(route);
  const selection = sessionField ? pref[sessionField]?.projects : pref.workProjects;
  const allSelected = !Array.isArray(selection);
  const selectedNames = allSelected ? db.projects.map((p) => p.name) : selection;
  const query = sidebarProjectQuery.trim().toLocaleLowerCase();
  const projects = db.projects.filter((p) =>
    [p.name, p.path, p.desktop].some((value) => value?.toLocaleLowerCase().includes(query)),
  );
  const filterButton = (name, label, symbol) => {
    const active = name ? selectedNames.includes(name) : allSelected;
    return `<button type="button" class="navitem projectChoice" data-project-filter="${esc(name)}" aria-pressed="${active}">${symbol}<span>${esc(label)}</span><i class="projectCheck" aria-hidden="true">${active ? icon("check", 12) : ""}</i></button>`;
  };
  const rows = projects.map((p) => filtering
    ? filterButton(p.name, p.name, projIcon(p.name))
    : `<a class="navitem" href="#project/${esc(encodeURIComponent(p.name))}">${projIcon(p.name)}<span>${esc(p.name)}</span></a>`,
  ).join("");
  sidebarProjectMarkup = (filtering ? filterButton("", "전체 프로젝트", icon("columns", 15)) : "") +
    (rows || `<p class="noProjects" role="status">${query ? "검색 결과가 없습니다." : "등록된 프로젝트가 없습니다."}</p>`);
  return sidebarProjectMarkup;
}
function updateSessionProjectSidebar() {
  const route = pieces()[0];
  if (!sessionProjectField(route)) return;
  const rows = document.getElementById("sidebarProjects");
  if (!rows) return;
  const previous = sidebarProjectMarkup;
  const html = sidebarProjects(route);
  if (html === previous) return;
  const focused = rows.contains(document.activeElement) ? document.activeElement.dataset.projectFilter : undefined;
  rows.innerHTML = html;
  if (focused !== undefined) rows.querySelector(`[data-project-filter="${CSS.escape(focused)}"]`)?.focus({preventScroll:true});
}
function headerUsageValues(name, accounts) {
  const { value, description } = ProviderUsage.sessionSummary(accounts, name);
  return { value, label: name + " · " + description + " · 사용량 상세" };
}
function headerUsage() {
  const links = ["Claude", "Codex"].map(name => {
    const { value, label } = headerUsageValues(name, pref.accounts);
    return `<a href="#usage/${name.toLowerCase()}" data-header-usage="${name}" aria-label="${esc(label)}" title="${esc(label)}">${providerIcon(name, 16)}<span>${esc(value)}</span></a>`;
  });
  return `<div class="headerUsage" role="group" aria-label="5시간 사용량"><small aria-hidden="true">5시간 사용량</small>${links.join("")}</div>`;
}
window.addEventListener("storage", event => {
  if (event.key !== storeKey) return;
  // The session monitor restores the shared task and account state first.
  for (const link of app.querySelectorAll("[data-header-usage]")) {
    const { value, label } = headerUsageValues(link.dataset.headerUsage, pref.accounts);
    if (link.title === label) continue;
    link.title = label;
    link.setAttribute("aria-label", label);
    link.querySelector("span").textContent = value;
  }
});
function modeContext(project, task) {
  const name = task?.title || task?.branch;
  return (project ? `<span class="contextProject" title="${esc(project)}">${projIcon(project)}<span>${esc(project)}</span></span>` : "") +
    (name ? `<span class="contextTitle" title="${esc(name)}">${esc(name)}</span>` : "");
}
function setModeContext(project, task) {
  const context = app.querySelector(".modeContext");
  if (context) context.innerHTML = modeContext(project, task);
}
function modeHeader(mode, project, task, { board, workspace }) {
  const { label, icon: symbol } = viewModes[mode];
  if (workspace?.screen) {
    return workspace.screen === "detail"
      ? `<div class="modeCrumb mobileDetailCrumb"><a href="#workspace" class="modeLabel workListBack">${icon("back",15)}<span>목록으로</span></a><div class="modeContext">${modeContext(project, task)}</div></div>`
      : `<div class="modeCrumb"><h1 class="mobileListTitle">${icon(symbol,16)}${esc(label)}</h1></div>`;
  }
  const link = `<a href="#${mode}" class="modeLabel">${icon(symbol, 15)}<span>${esc(label)}</span></a>`;
  return `<div class="modeCrumb">${board ? `<h1>${link}</h1>` : link}${workspace ? worklistToggle() : ""}<div class="modeContext">${modeContext(project, task)}</div></div>`;
}
function boardHeaderActions() {
  const count = activeSessions.length;
  return `<div class="boardActions"><a href="#sessions" class="liveSummary" title="${viewModes.sessions.label} 열기" aria-label="${viewModes.sessions.label} ${count}개 열기">${icon("activity", 14)}<span>${viewModes.sessions.label}</span><b data-live-count>${count}</b>${wave(0)}</a><button type="button" class="btn primary" data-act="new" aria-label="작업 만들기" title="작업 만들기">${icon("plus")}<span>작업 만들기</span></button></div>`;
}
let focusedBoardTask;
function sidebar(r, headerControl) {
  return `<aside class="sidebar" id="sidebar"><div class="sidebarHead">${headerControl}</div><div class="navgroup viewNav" role="group" aria-label="화면 선택">${Object.entries(viewModes).map(([key, mode]) => activeNav(key, mode.label, mode.icon, viewModeFor(r) === key, key === "sessions" ? activeSessions.length : "")).join("")}</div><div class="navgroup projectNav"><div class="navcaption">프로젝트 ${actionIcon("프로젝트 등록", "projectnew", "plus")}</div><label class="projectSearch">${icon("search", 14)}<input type="search" name="sidebarProjectSearch" aria-label="프로젝트 검색" placeholder="프로젝트 검색" autocomplete="off" value="${esc(sidebarProjectQuery)}"></label><div id="sidebarProjects" role="group" aria-label="프로젝트 선택">${sidebarProjects(r)}</div>${activeNav("projects", "프로젝트 관리", "folder", r === "projects")}</div><div class="sidebottom">${activeNav("settings", "설정", "settings", r === "settings")}</div></aside>`;
}

const settingsChildren = new Set(["commands", "usage", "desktops", "connection", "login", "sync-review"]);
let settingsReturn = history.state?.settingsReturn || "#board";
let inSettings = pieces()[0] === "settings" || Boolean(history.state?.settingsReturn);
function trackSettingsReturn(event) {
  const [route] = pieces();
  const oldHash = new URL(event.oldURL).hash;
  const [previous] = pieces(oldHash);
  if (overlayTitle(location.hash)) return;
  const wasInSettings = inSettings;
  inSettings = route === "settings" || (settingsChildren.has(route) &&
    (wasInSettings || Boolean(history.state?.settingsReturn)));
  if (!inSettings) return;
  if (history.state?.settingsReturn) {
    settingsReturn = history.state.settingsReturn;
    return;
  }
  if (!wasInSettings && previous !== "settings") {
    settingsReturn = overlayTitle(oldHash) ? overlayOrigin?.hash || "#board" : oldHash || "#board";
  }
  history.replaceState({ ...history.state, settingsReturn }, "");
}
function render() {
  refreshActiveSessions();
  const focused = document.activeElement;
  const priorList = app.querySelector("#workspaceWorklist");
  const priorRows = priorList?.querySelector("#workRows");
  if (priorRows?.closest(".mobileWorkList")) rememberWorkList({ top: priorRows.scrollTop });
  const listScroll = priorList && { top: priorList.scrollTop, left: priorRows.scrollLeft };
  const focusAttr = [
    "data-act",
    "data-project-filter",
    "data-pref",
    "data-status",
    "data-layout",
  ].find((key) => focused?.hasAttribute(key));
  const focusValue = focusAttr && focused.getAttribute(focusAttr);
  const showOverlay = !!overlayTitle(location.hash);
  let [route = "board", sub, ...rest] = pieces(
    showOverlay
      ? history.state?.overlayBase ||
          history.state?.notificationBase ||
          "#board"
      : location.hash,
  );
  let paneMode;
  const taskRoute = route === "task" || route === "workspace";
  if (taskRoute && ["memo", "related"].includes(rest[0])) {
    rest[0] = "overview";
    history.replaceState(
      null,
      "",
      "#" + taskPath(sub, "overview", route),
    );
  }
  if (taskRoute && ["chat", "files"].includes(rest[0])) {
    paneMode = rest[0] === "chat" ? "chat" : undefined;
    rest[0] = paneMode ? "terminal" : "diff";
    if (!showOverlay)
      history.replaceState(
        null,
        "",
        "#" + taskPath(sub, rest[0], route),
      );
  }
  if (route === "companion") {
    route = "settings";
    sub = "device";
    history.replaceState(null, "", "#settings/device");
  }
  const unread = currentAlerts().filter(
    (a) => !pref.read.includes(a[0]),
  ).length;
  const mobile = matchMedia("(max-width:760px)").matches;
  const sidebarControl = mobile
    ? ""
    : `<div class="windowStrip"><span class="windowLights" aria-hidden="true"><i></i><i></i><i></i></span>${LinearShortcuts.sidebarButton(
        `data-act="navtoggle" aria-controls="sidebar" aria-expanded="${!pref.workspaceNavHidden}"`,
      )}</div>`;
  const sidebarHeaderControl =
    mobile && sideOpen
      ? actionIcon("메뉴 닫기", "menu", "x")
      : pref.workspaceNavHidden
        ? ""
        : sidebarControl;
  const projectExists = route === "project" && db.projects.some((p) => p.name === sub);
  if (projectExists) {
    const current = projectSelection();
    if (current.length !== 1 || current[0] !== sub) {
      setProjectSelection([sub]);
      save();
    }
  }
  const onBoard = route === "board" || projectExists;
  const task = getTask(sub);
  const workspace = route === "workspace" && (!sub || task) ? workspaceSelection(sub, rest) : null;
  document.documentElement.dataset.theme =
    pref.theme === "라이트" ||
    (pref.theme === "시스템" &&
      matchMedia("(prefers-color-scheme: light)").matches)
      ? "light"
      : "dark";
  document.body.classList.toggle("hideSidebar", !!pref.workspaceNavHidden);
  document.body.classList.toggle("navOpen", sideOpen);
  let body = onBoard
    ? boardPage(projectExists ? sub : "")
    : route === "task"
      ? taskPage(task, rest[0] || "terminal", paneMode, rest[0] === "history" ? rest.slice(1) : [])
      : route === "settings"
        ? settingsPage(sub || "general")
        : route === "workspace"
          ? workspace ? terminalWorkspace(workspace, paneMode) : notFound()
          : route === "attachment"
            ? attachmentPage(sub, rest[0])
            : route === "commands"
              ? commandsPage()
              : standalone(route, [sub, ...rest]);
  const mode = viewModeFor(route);
  const focusedTask = onBoard && selected === focusedBoardTask ? getTask(selected) : null;
  const boardTask = focusedTask && !hiddenGroups.has(focusedTask.status) ? focusedTask : null;
  const contextTask = route === "workspace" ? workspace?.task : route === "task" ? task : boardTask;
  const projects = onBoard ? projectSelection() : [];
  const contextProject = contextTask?.project || (projects.length === 1 ? projects[0] : "");
  const title = viewModes[mode]?.label ||
    {
      settings: "설정",
      commands: "명령 팔레트",
      attachment: "첨부 파일",
      notifications: "알림 센터",
      search: "빠른 검색",
      projects: "프로젝트 관리",
      connection: "데스크톱 연결",
      desktops: "데스크톱 관리",
      "sync-review": "동기화 검토",
      usage: "사용량",
      login: "프로필 연결",
    }[route] || "화면을 찾을 수 없습니다";
  document.title = (overlayTitle(location.hash) || title) + " · KanVibe";
  app.innerHTML = `<div class="frame">${sidebar(route, sidebarHeaderControl)}<button type="button" class="scrim" data-act="menu" aria-label="메뉴 닫기"></button><main id="main" tabindex="-1"><header class="topbar${onBoard ? " boardTopbar" : ""}">${pref.workspaceNavHidden ? sidebarControl : ""}<button class="mobileMenu iconbtn" aria-controls="sidebar" aria-expanded="${sideOpen}" aria-label="메뉴 열기" data-act="menu">${icon("menu")}</button>${mode ? modeHeader(mode, contextProject, contextTask, { board: onBoard, workspace }) : `<div class="crumb">${route === "settings" || (settingsChildren.has(route) && history.state?.settingsReturn) ? nav(settingsReturn.slice(1), "설정 나가기", "back", "settingsExit") : `${icon("cube", 16)}<span>워크스페이스</span>`}<i>/</i><b>${esc(title)}</b></div>`}<div class="topright">${actionIcon("빠른 검색", "search", "search")}<a href="#notifications" class="bellLink iconbtn" aria-label="알림 센터${unread ? ", 읽지 않은 알림 " + unread + "개" : ""}" title="알림 센터">${icon("bell")}${unread ? '<i class="unread" aria-hidden="true"></i>' : ""}</a>${headerUsage()}</div>${onBoard ? boardHeaderActions() : ""}</header>${body}</main></div><nav aria-label="모바일 주요 메뉴" class="bottomNav">${[
    ["board", viewModes.board.label, viewModes.board.icon],
    ["workspace", viewModes.workspace.label, viewModes.workspace.icon],
    ["sessions", "세션", viewModes.sessions.icon],
    ["notifications", "알림", "bell"],
    ["settings", "설정", "settings"],
  ]
    .map(([k, l, i]) => nav(k, l, i, k === (mode || route) ? "active" : ""))
    .join("")}</nav>`;
  if (app.querySelector("[data-pane-desk]")) updateSessionBadges();
  if (workspace?.screen === "list") {
    app.querySelector("#workRows").scrollTop = workListState.top || 0;
  } else if (workspace && !workspace.screen) {
    if (listScroll) {
      app.querySelector("#workspaceWorklist").scrollTop = listScroll.top;
      app.querySelector("#workRows").scrollLeft = listScroll.left;
    }
    revealHorizontalSelection("#workRows", ".worktask.active");
  }
  if (route === "settings") {
    app.querySelector(".settingsNav .active")?.setAttribute("aria-current", "page");
    revealHorizontalSelection(".settingsNav", ".active");
  }
  if (taskRoute)
    revealHorizontalSelection(".taskDock", "[aria-current]");
  if (sideOpen && mobile) {
    document.querySelector("#main").inert = true;
    document.querySelector(".bottomNav").inert = true;
  }
  if (focusAttr && focusValue !== null) {
    const matching = app.querySelectorAll(`[${focusAttr}="${CSS.escape(focusValue)}"]`);
    Array.from(matching).find(el => el.getClientRects().length)?.focus({ preventScroll: true });
  }
  LinearShortcuts.syncHints();
  if (showOverlay && !dialog.open) showRouteDialog(location.hash);
}
function pop(title, html) {
  if (dialog.open) dialog.close();
  dialog.innerHTML = `<div class="dialogHead"><h2 id="dialog-title">${esc(title)}</h2>${actionIcon("닫기", "close", "x")}</div>${html}`;
  dialog.showModal();
  const first = dialog.querySelector(
    'form input:not([type="checkbox"]),form select,textarea',
  );
  first?.focus();
}
function closePop() {
  if (dialog.open) dialog.close();
}
function form(type, body, submit, extra = "") {
  return `<form data-form="${esc(type)}" class="formstack">${body}<p class="formerror" role="alert"></p><div class="formActions">${extra}${button("취소", "close")}<button class="btn primary">${esc(submit)}</button></div></form>`;
}
function taskForm(t, status) {
  let p = pieces(),
    project = p[0] === "project" ? p[1] : db.projects[0]?.name;
  return form(
    t ? "edit" : "create",
    field(
      "작업 이름",
      input(
        "title",
        t?.title,
        'required maxlength="120" autocomplete="off" placeholder="작업 이름 입력"',
      ),
    ) +
      field(
        "프로젝트",
        select(
          "project",
          db.projects.map((x) => x.name),
          t?.project || project,
        ),
      ) +
      field(
        "브랜치 이름",
        input(
          "branch",
          t?.branch,
          'required maxlength="100" placeholder="feat/my-task"',
        ),
      ) +
      `<div class="formgrid">${field("상태", select("status", states, t?.status || status || "todo"))}${field("우선순위", select("priority", priorities, t?.priority || "보통"))}${field("세션 종류", select("session", sessions, t?.session || pref.session))}${field("베이스 브랜치", input("base", t?.base || "main", "required"))}</div>` +
      field(
        "설명",
        `<textarea name="desc" rows="3" maxlength="1800">${esc(t?.desc)}</textarea>`,
      ),
    t ? "변경 저장" : "작업 만들기",
    t ? button("작업 삭제", "delete", "danger") : "",
  );
}
let projectIndex = -1,
  cleanIds = [];
function perform(action) {
  let [key, arg] = action.split(":"),
    [route, sub] = pieces(),
    t = getTask(sub);
  switch (key) {
    case "worklisttoggle": {
      if (mobileWorkspace.matches) {
        if (pieces()[1]) backToWorkList();
        else app.querySelector("#workQuery")?.focus();
        return;
      }
      const panel = app.querySelector("#workspaceWorklist");
      const toggle = app.querySelector(".worklistToggle");
      if (!panel || !toggle) return;
      pref.worklistHidden = !pref.worklistHidden;
      panel.hidden = pref.worklistHidden;
      panel.parentElement.classList.toggle("worklistHidden", panel.hidden);
      const [label, symbol] = worklistAction();
      toggle.setAttribute("aria-expanded", String(!panel.hidden));
      toggle.setAttribute("aria-label", label);
      toggle.innerHTML = icon(symbol, 16);
      LinearShortcuts.syncHints();
      if (!panel.hidden) revealHorizontalSelection("#workRows", ".worktask.active");
      toggle.focus({ preventScroll: true });
      save();
      return;
    }
    case "navtoggle":
      pref.workspaceNavHidden = !pref.workspaceNavHidden;
      save();
      render();
      app
        .querySelector('[data-act="navtoggle"]')
        ?.focus({ preventScroll: true });
      return;
    case "sessionSort":
      sessionDisplay.openSort(arg);
      return;
    case "sort":
      pop("작업 정렬", form("sort", BoardSort.editor(pref.sortKeys), "적용"));
      return;
    case "menu":
      sideOpen = !sideOpen;
      render();
      (sideOpen
        ? app.querySelector(".sidebar a")
        : app.querySelector(".mobileMenu")
      )?.focus();
      return;
    case "close":
      if (searchOverlayOpen() || overlayTitle(location.hash)) {
        dismissRouteDialog();
        return;
      }
      closePop();
      return;
    case "search":
      openRouteDialog("#search");
      return;
    case "copyattachment":
      copyNote(getTask(pieces()[1]));
      return;
    case "palette":
      runCommand(arg);
      return;
    case "new":
      if (!db.projects.length) {
        perform("projectnew");
        return;
      }
      pop("작업 만들기", taskForm(null, arg));
      return;
    case "edit":
      if (t) pop("작업 편집", taskForm(t));
      return;
    case "delete":
      t = getTask(arg || sub);
      if (!t) return;
      pop(
        "작업을 삭제할까요?",
        form(
          "delete",
          `<input type="hidden" name="taskId" value="${esc(t.id)}"><p>${esc(t.title)}을 이 브라우저의 보드에서 삭제합니다.</p>`,
          "작업 삭제",
        ),
      );
      return;
    case "pick":
      selected = Number(arg);
      go("task/" + arg + "/terminal");
      return;
    case "scope":
      pref.boardStatuses = OrderedFilter.toggle(
        pref.boardStatuses || [],
        arg === "all" ? "" : arg,
      );
      save();
      render();
      return;
    case "group":
      if (hiddenGroups.has(arg)) hiddenGroups.delete(arg);
      else hiddenGroups.add(arg);
      render();
      return;
    case "projectnew":
      projectIndex = -1;
      pop("프로젝트 등록", registrationForm());
      return;
    case "projectedit": {
      projectIndex = Number(arg);
      let p = db.projects[projectIndex];
      pop(
        p ? "프로젝트 편집" : "프로젝트 등록",
        form(
          "project",
          field(
            "프로젝트 이름",
            input("name", p?.name, 'required maxlength="48"'),
          ) +
            field(
              "저장소 경로",
              input("path", p?.path, 'required placeholder="~/dev/project"'),
            ),
          p ? "저장" : "등록",
        ),
      );
      return;
    }
    case "unregister": {
      projectIndex = Number(arg);
      const name = db.projects[projectIndex]?.name;
      if (!name) return;
      const count = db.tasks.filter((t) => t.project === name).length;
      pop(
        "프로젝트 등록을 삭제할까요?",
        form(
          "unregister",
          `<p>${esc(name)} 프로젝트와 연결된 작업 ${count}개를 데모 보드에서 삭제합니다.</p>`,
          "등록 삭제",
        ),
      );
      return;
    }
    case "releases":
      pop(
        "KanVibe 1.6.0 릴리스 노트",
        `<div class="dialogbody"><h3>작업 상세</h3><ul><li>작업 경로에서 연결된 풀 리퀘스트를 찾습니다.</li><li>Pane 크기를 바꿔도 Codex 질의 카드와 대화 연결을 유지합니다.</li></ul><h3>상태 동기화</h3><p>상태 훅을 연결된 데스크톱으로 바로 전달합니다.</p></div>`,
      );
      return;
    case "file":
      detailFile = Number(arg);
      render();
      return;
    case "editfile": {
      let f = demoFiles[detailFile];
      pop(
        "파일 본문 편집",
        form(
          "file",
          field(
            f.path,
            `<textarea name="contents" rows="7">${esc(t.files?.[f.path] ?? f.next.join("\n"))}</textarea>`,
          ),
          "변경 저장",
        ),
      );
      return;
    }
    case "toggle":
      pref[arg] = !pref[arg];
      save();
      render();
      return;
    case "bulk":
      pop(
        "작업 세션 일괄 변경",
        form(
          "bulk",
          field("세션 종류", select("session", sessions, pref.session)) +
            `<p>현재 작업 ${db.tasks.length}개에 적용합니다.</p>`,
          "모두 변경",
        ),
      );
      return;
    case "sync":
      db.syncResult = new Date().toLocaleString("ko-KR");
      save();
      render();
      toast("워크트리 상태를 동기화했습니다.");
      return;
    case "paircode":
      if (!pref.code) {
        const v = new Uint32Array(1);
        crypto.getRandomValues(v);
        pref.code = String(v[0] % 1000000).padStart(6, "0");
        save();
      }
      pop(
        "모바일 연결 코드",
        `<div class="dialogbody"><code class="pairCode">${esc(pref.code)}</code><p>모바일 연결 화면에서 코드를 입력하세요. 이 시안에서는 같은 브라우저에 적용됩니다.</p>${nav("connection", "모바일 연결 화면", "device", "btn primary")}</div>`,
      );
      return;
    case "unpair":
      pref.pairs.splice(Number(arg), 1);
      break;
    case "login":
      if (!pref.accounts.includes(arg)) pref.accounts.push(arg);
      save();
      go("settings/accounts");
      return;
    case "logout":
      pref.accounts.splice(Number(arg), 1);
      break;
    case "dellayout":
      delete pref.layouts[layoutScope];
      draftLayout = null;
      break;
    case "readall":
      pref.read = currentAlerts().map((a) => a[0]);
      save();
      const bell = app.querySelector(".bellLink");
      bell?.querySelector(".unread")?.remove();
      bell?.setAttribute("aria-label", "알림 센터");
      dialog.querySelector(".noticeBody").outerHTML = notificationsContent();
      dialog.querySelector('[data-act="readall"]')?.focus();
      toast("모든 알림을 읽음으로 표시했습니다.");
      return;
    case "desktop":
      pref.desktop = pref.devices[Number(arg)];
      break;
    case "desktopnew":
      pop(
        "데모 데스크톱 추가",
        form(
          "desktop",
          field("데스크톱 이름", input("name", "", 'required maxlength="48"')),
          "추가",
        ),
      );
      return;
    default:
      return;
  }
  save();
  closePop();
  render();
}
document.addEventListener("click", (e) => {
  const projectFilter = e.target.closest("[data-project-filter]");
  if (projectFilter) {
    const [route = "board"] = pieces();
    const name = projectFilter.dataset.projectFilter;
    const field = sessionProjectField(route);
    if (field) {
      const state = pref[field] || {};
      const current = state.projects;
      const names = db.projects.map((project) => project.name);
      const selected = !name ? names : !Array.isArray(current) ? [name] :
        names.filter((item) => item === name ? !current.includes(item) : current.includes(item));
      pref[field] = { ...state, projects: selected.length === names.length ? null : selected };
      save();
      updateSessionProjectSidebar();
      sessionDisplay.redraw();
      return;
    }
    toggleProject(name);
    save();
    if (route === "project") go("board");
    else render();
    return;
  }
  const a = e.target.closest("[data-act]");
  if (a) {
    perform(a.dataset.act);
    return;
  }
  const link = e.target.closest('a[href^="#"]');
  if (link) {
    if (mobileWorkspace.matches && !e.ctrlKey && !e.metaKey && !e.shiftKey && !e.altKey) {
      if (link.matches(".mobileWorkList .worktask"))
        rememberWorkList({ id: link.dataset.workId, top: app.querySelector("#workRows").scrollTop });
      if (link.hash === "#workspace" && pieces()[0] === "workspace" && pieces()[1]) {
        e.preventDefault();
        backToWorkList();
        return;
      }
    }
    if (overlayTitle(link.hash) && !overlayTitle(location.hash)) {
      e.preventDefault();
      openRouteDialog(link.hash, link);
      return;
    }
    if (link.dataset.alert && !pref.read.includes(link.dataset.alert)) {
      pref.read.push(link.dataset.alert);
      save();
    }
    closePop();
    sideOpen = false;
    if (link.hash === location.hash) {
      render();
    }
  }
  if (e.target === dialog) {
    const r = dialog.getBoundingClientRect();
    if (
      e.clientX < r.left ||
      e.clientX > r.right ||
      e.clientY < r.top ||
      e.clientY > r.bottom
    )
      searchOverlayOpen() || overlayTitle(location.hash)
        ? dismissRouteDialog()
        : closePop();
  }
});
dialog.addEventListener("cancel", (event) => {
  if (searchOverlayOpen() || overlayTitle(location.hash)) {
    event.preventDefault();
    dismissRouteDialog();
  }
});
document.addEventListener("change", (e) => {
  let el = e.target,
    v = el.value;
  if (el.dataset.pref) {
    pref[el.dataset.pref] = v;
    save();
    render();
    toast("설정을 저장했습니다.");
  }
  if (el.dataset.status) {
    let t = getTask(el.dataset.status);
    if (t) {
      changeStatus(t, v);
      save();
      render();
      toast("작업 상태를 변경했습니다.");
    }
  }
  if (el.dataset.layout) {
    if (el.dataset.layout === "scope") {
      layoutScope = v;
      draftLayout = null;
    } else
      draftLayout = {
        kind: v,
        cmds: [...app.querySelectorAll('[name^="cmd"]')].map((x) => x.value),
      };
    render();
  }
});
document.addEventListener("input", (e) => {
  if (e.target.name === "sidebarProjectSearch") {
    sidebarProjectQuery = e.target.value;
    const [route = "board"] = pieces();
    document.querySelector("#sidebarProjects").innerHTML = sidebarProjects(route);
  }
  if (e.target.id === "routeSearch")
    document.querySelector("#searchResults").innerHTML = searchRows(
      e.target.value,
    );
});
document.addEventListener("submit", (event) => {
  let el = event.target;
  if (!el.dataset.form) return;
  event.preventDefault();
  let data = new FormData(el),
    v = Object.fromEntries(data),
    type = el.dataset.form,
    [route, sub] = pieces(),
    t = getTask(sub);
  let msg = "저장했습니다.",
    next = "";
  const err = (m) => {
    (
      el.querySelector(".formerror,#formerr") ||
      document.querySelector("#toast")
    ).textContent = m;
  };
  switch (type) {
    case "create":
    case "edit": {
      if (!v.title.trim() || !v.branch.trim()) {
        err("작업 이름과 브랜치 이름을 입력하세요.");
        return;
      }
      if (type === "create") {
        let id = db.nextTaskId++;
        const now = new Date().toISOString();
        db.tasks.unshift({
          ...v,
          id,
          createdAt: now,
          updatedAt: now,
          agent: "Codex",
          log: [],
          messages: [],
        });
        selected = id;
        pref.boardStatuses = [];
        hiddenGroups.delete(v.status);
        next = "task/" + id;
        msg = "작업을 만들었습니다.";
      } else {
        changeStatus(t, v.status);
        Object.assign(t, v);
        touchTask(t);
        t.log.push("작업 속성 편집");
      }
      break;
    }
    case "delete":
      t = getTask(v.taskId || sub);
      if (!t) { closePop(); return; }
      db.tasks = db.tasks.filter((x) => x.id !== t.id);
      next = route === "workspace" ? "workspace" : "board";
      msg = "작업을 삭제했습니다.";
      break;
    case "sessionSort":
      sessionDisplay.applySort(el);
      return;
    case "sort":
      pref.sortKeys = BoardSort.read(el);
      msg = "정렬을 적용했습니다.";
      break;
    case "unregister": {
      const [removed] = db.projects.splice(projectIndex, 1);
      if (removed) {
        if (pref.workProjects !== null) setProjectSelection(projectSelection());
        if (Array.isArray(pref.sessionBoard?.projects))
          pref.sessionBoard.projects = pref.sessionBoard.projects.filter(name => name !== removed.name);
        db.tasks = db.tasks.filter((t) => t.project !== removed.name);
        delete pref.layouts[removed.name];
      }
      next = "projects";
      msg = "프로젝트 등록을 삭제했습니다.";
      break;
    }
    case "project": {
      const name = v.name.trim(),
        path = v.path.trim();
      if (!name || !path) {
        err("이름과 경로를 입력하세요.");
        return;
      }
      if (db.projects.some((p, i) => p.name === name && i !== projectIndex)) {
        err("이미 등록된 이름입니다.");
        return;
      }
      const desktop =
        v.desktop || db.projects[projectIndex]?.desktop || pref.desktop;
      if (
        db.projects.some(
          (project, i) =>
            i !== projectIndex &&
            project.desktop === desktop &&
            project.path === path,
        )
      ) {
        err("이 데스크톱에 이미 등록된 저장소입니다.");
        return;
      }
      if (projectIndex < 0 && !hostFolders(desktop).includes(path)) {
        err("저장소 목록에서 폴더를 선택하세요.");
        return;
      }
      if (projectIndex < 0) db.projects.push({ name, path, desktop });
      else {
        let old = db.projects[projectIndex].name;
        db.projects[projectIndex] = { ...db.projects[projectIndex], name, path, desktop };
        if (pref.workProjects !== null)
          setProjectSelection(pref.workProjects.map((p) => p === old ? name : p));
        if (Array.isArray(pref.sessionBoard?.projects))
          pref.sessionBoard.projects = pref.sessionBoard.projects.map(p => p === old ? name : p);
        db.tasks
          .filter((t) => t.project === old)
          .forEach((t) => {
            if (t.project !== name) {
              t.project = name;
              touchTask(t);
            }
          });
        if (pref.layouts[old] && name !== old) {
          pref.layouts[name] = pref.layouts[old];
          delete pref.layouts[old];
        }
      }
      next = "projects";
      break;
    }
    case "memo":
      t.memo = v.memo;
      touchTask(t);
      msg = "메모를 저장했습니다.";
      break;
    case "file":
      t.files ??= {};
      t.files[demoFiles[detailFile].path] = v.contents;
      touchTask(t);
      break;
    case "bulk":
      db.tasks.forEach((t) => {
        if (t.session !== v.session) {
          t.session = v.session;
          touchTask(t);
        }
      });
      break;
    case "pair":
      if (!pref.code || v.code !== pref.code) {
        err("연결 코드가 일치하지 않습니다. 발급한 코드를 확인하세요.");
        return;
      }
      if (!pref.pairs.includes(v.device.trim()))
        pref.pairs.push(v.device.trim());
      delete pref.code;
      next = "settings/pairing";
      msg = "모바일 기기를 연결했습니다.";
      break;
    case "layout": {
      const d = draftLayout ||
        pref.layouts[layoutScope] || { kind: "vertical" };
      pref.layouts[layoutScope] = { kind: d.kind, cmds: Object.values(v) };
      draftLayout = null;
      break;
    }
    case "clean":
      cleanIds = data.getAll("ids").map(Number);
      if (!cleanIds.length) {
        toast("정리할 작업을 선택하세요.");
        return;
      }
      pop(
        "선택한 작업을 정리할까요?",
        form(
          "confirmclean",
          `<p>병합된 작업 ${cleanIds.length}개를 보드에서 삭제합니다.</p>`,
          "선택 항목 삭제",
        ),
      );
      return;
    case "confirmclean":
      db.tasks = db.tasks.filter((t) => !cleanIds.includes(t.id));
      cleanIds = [];
      break;
    case "desktop":
      if (!v.name.trim()) {
        err("이름을 입력하세요.");
        return;
      }
      if (!pref.devices.includes(v.name.trim()))
        pref.devices.push(v.name.trim());
      pref.desktop = v.name.trim();
      break;
    default:
      return;
  }
  save();
  closePop();
  if (next && location.hash !== "#" + next) go(next);
  else render();
  toast(msg);
});
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
  if (
    searchOverlayOpen() &&
    !e.isComposing &&
    ["ArrowDown", "ArrowUp", "Enter"].includes(e.key)
  ) {
    const links = [...dialog.querySelectorAll("#searchResults a")];
    if (!links.length) return;
    const index = links.indexOf(document.activeElement);
    if (e.key === "Enter" && e.target.id === "routeSearch") {
      e.preventDefault();
      links[0].click();
      return;
    }
    if (e.key !== "Enter") {
      e.preventDefault();
      const next =
        index < 0
          ? e.key === "ArrowUp"
            ? links.length - 1
            : 0
          : (index + (e.key === "ArrowDown" ? 1 : -1) + links.length) %
            links.length;
      links[next].focus();
    }
    return;
  }
  if (dialog.open) return;
  if (e.target.name === "sidebarProjectSearch" && !e.isComposing) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (sidebarProjectQuery) {
        e.target.value = "";
        e.target.dispatchEvent(new Event("input", { bubbles: true }));
      } else if (sideOpen) perform("menu");
      return;
    }
    if (e.key === "ArrowDown" || e.key === "Enter") {
      const match = sidebarProjectQuery.trim() ? '.navitem:not([data-project-filter=""])' : ".navitem";
      const result = document.querySelector("#sidebarProjects " + match);
      e.preventDefault();
      result?.focus();
      if (e.key === "Enter") result?.click();
      return;
    }
  }
  let k = e.key.toLowerCase(),
    route = pieces()[0] || "board";
  if (e.target.closest("input,select,textarea,[contenteditable]")) return;
  if (k === "escape" && sideOpen) {
    perform("menu");
    return;
  }
  if (
    !["board", "project"].includes(route) ||
    e.metaKey ||
    e.ctrlKey ||
    e.altKey
  )
    return;
  {
    const dir =
      {
        arrowup: "up",
        arrowdown: "down",
        arrowleft: "left",
        arrowright: "right",
      }[k] ||
      (pref.vim ? { j: "down", k: "up", h: "left", l: "right" }[k] : "");
    const card = e.target.closest('[data-act^="pick:"]');
    if (!card || !dir) return;
    const groups = [...app.querySelectorAll(".issueGroup")]
      .map((g) => [...g.querySelectorAll('[data-act^="pick:"]')])
      .filter((g) => g.length);
    const col = groups.findIndex((group) => group.includes(card));
    if (col < 0) return;
    const row = groups[col].indexOf(card);
    const next = ["up", "down"].includes(dir)
      ? groups[col][row + (dir === "down" ? 1 : -1)]
      : (() => {
          const target = groups[col + (dir === "right" ? 1 : -1)];
          return target?.[Math.min(row, target.length - 1)];
        })();
    e.preventDefault();
    next?.focus();
  }
});
document.addEventListener("focusin", (event) => {
  const card = event.target.closest('[data-act^="pick:"]');
  if (card) {
    selected = focusedBoardTask = Number(card.dataset.act.split(":")[1]);
    const task = getTask(selected);
    setModeContext(task?.project, task);
  }
});
window.addEventListener("hashchange", (event) => {
  trackWorkHistory(new URL(event.oldURL).hash);
  trackSettingsReturn(event);
  closePop();
  if (
    overlayTitle(new URL(event.oldURL).hash) &&
    overlayOrigin &&
    location.hash === overlayOrigin.hash
  ) {
    const origin = overlayOrigin;
    overlayOrigin = null;
    document.title = origin.title;
    const visible =
      origin.trigger?.isConnected && origin.trigger.getClientRects().length;
    (visible
      ? origin.trigger
      : app.querySelector(
          new URL(event.oldURL).hash === "#search" ? "[data-act=search]" : ".bellLink",
        )
    )?.focus({ preventScroll: true });
    window.scrollTo(0, origin.scroll);
    return;
  }
  overlayOrigin = null;
  sideOpen = false;
  render();
  if (overlayTitle(location.hash)) return;
  window.scrollTo(0, 0);
  const focus =
    {
      search: document.querySelector("#routeSearch"),
      commands: document.querySelector("#commandQuery"),
    }[pieces()[0]] || app.querySelector(".mobileWorkList .worktask.active") || document.querySelector("#main");
  focus?.focus({ preventScroll: true });
});
// Mobile keyboards can shrink the visual viewport while leaving CSS viewport units unchanged.
function sizeTerminalViewport() {
  const viewport = window.visualViewport;
  if (viewport?.scale === 1) {
    app.style.setProperty("--terminal-viewport-height", viewport.height + "px");
  } else {
    app.style.removeProperty("--terminal-viewport-height");
  }
}
window.visualViewport?.addEventListener("resize", sizeTerminalViewport);
sizeTerminalViewport();
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
  if (pref.theme === "시스템") render();
});
render();

matchMedia("(max-width:760px)").addEventListener("change", () => {
  sideOpen = false;
  render();
});
