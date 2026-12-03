// Linear preview bindings share their identifiers and native defaults with the Rust command table.
const LinearShortcuts = (() => {
  const apple = /Mac|iPhone|iPad/.test(navigator.platform);
  const globalGroup = "앱 탐색", boardGroup = viewModes.board.label, taskGroup = "작업 도구";
  const workGroup = viewModes.workspace.label, termGroup = "터미널 Pane";
  const isBoard = () => ["board", "project"].includes(pieces()[0] || "board");
  const desk = () => document.querySelector("[data-pane-desk]");
  const taskRoute = () => ["task", "workspace"].includes(pieces()[0]) && document.querySelector(".taskDock");
  const isWorkspace = () => pieces()[0] === "workspace";
  const primary = apple ? "⌘" : "Ctrl";
  const commands = [];
  const register = (id, label, group, binding, run, allowed = () => true) =>
    commands.push({ id, label, group, binding, run, allowed });
  const path = (tab) => taskPath(pieces()[1], tab);
  const changeTab = (tab) => go(path(tab));
  const workspaceList = () => {
    if (mobileWorkspace.matches && pieces()[1]) {
      backToWorkList();
      return;
    }
    if (pref.worklistHidden) perform("worklisttoggle");
    const active = document.querySelector(".worktask.active") || document.querySelector(".worktask");
    (active || document.querySelector('[name="workQuery"]'))?.focus();
  };
  const toggleSide = () => perform(matchMedia("(max-width:760px)").matches ? "menu" : "navtoggle");
  function selectProject() {
    if (matchMedia("(max-width:760px)").matches) {
      if (!sideOpen) perform("menu");
    } else if (pref.workspaceNavHidden) perform("navtoggle");
    document.querySelector('[name="sidebarProjectSearch"]')?.focus();
  }
  function selectDesktop() {
    const selected = projectSelection();
    const desktopOf = (project) => project.desktop || pref.desktop || "개발 데스크톱";
    const hosts = [...new Set(db.projects.map(desktopOf))];
    const choices = ["", ...hosts].map(host => {
      const names = db.projects.filter(p => desktopOf(p) === host).map(p => p.name);
      const active = host
        ? pref.workProjects !== null && selected.length === names.length && names.every(name => selected.includes(name))
        : pref.workProjects === null;
      return `<button class="btn" data-key-host="${esc(host)}" aria-pressed="${active}">${esc(host || "전체 프로젝트")}${active ? icon("check", 14) : ""}</button>`;
    }).join("");
    pop("데스크톱별 프로젝트", '<div class="dialogbody shortcutChoices">' + choices + "</div>");
    (dialog.querySelector('[data-key-host][aria-pressed="true"]') || dialog.querySelector("[data-key-host]"))?.focus();
  }
  function findRows(q) {
    const cards = [...document.querySelectorAll('.issueGroup [data-act^="pick:"]')];
    const needle = q.trim().toLocaleLowerCase();
    return cards.map((el) => getTask(el.dataset.act.split(":")[1])).filter((t) =>
      t &&
      [t.title, t.project, t.branch, t.desc].some((s) =>
        String(s || "").toLocaleLowerCase().includes(needle)
      )
    ).map((t) =>
      '<button class="linkrow" data-key-find="' + esc(t.id) + '">' + esc(t.title) + "<small>" +
      esc(t.project) + "</small></button>"
    ).join("") || empty("현재 칸반에서 일치하는 작업이 없습니다.");
  }
  function boardFind() {
    pop(
      "현재 칸반에서 찾기",
      '<div class="dialogbody"><label class="searchbox">' + icon("search") +
        '<input id="keyBoardQuery" type="search" aria-label="현재 칸반에서 찾기" placeholder="제목, 프로젝트 또는 브랜치"></label><div id="keyBoardRows">' +
        findRows("") + "</div></div>",
    );
    dialog.querySelector("#keyBoardQuery").focus();
  }
  function newWindow(url = location.href) {
    const win = window.open(url, "kanvibe-linear-" + Date.now());
    if (win) win.opener = null;
    else toast("새 창을 열려면 브라우저에서 팝업을 허용하세요.");
  }
  function closeWindow() {
    if (window.name.startsWith("kanvibe-linear-")) window.close();
    else toast("이 창은 브라우저의 탭 닫기로 닫을 수 있습니다.");
  }
  const clickPane = (act) => desk()?.querySelector('[data-pd-act="' + act + '"]')?.click();
  const tabButtons = () => [...(desk()?.querySelectorAll("[data-pd-tab]") || [])];
  function cycleTab(step) {
    const buttons = tabButtons(),
      active = buttons.findIndex((el) => el.getAttribute("aria-pressed") === "true");
    buttons[(active + step + buttons.length) % buttons.length]?.click();
  }
  register("taskSearch", "전체 작업 검색", globalGroup, "Mod+Shift+O", () => perform("search"));
  register("search", "빠른 검색", globalGroup, "Mod+K", () => perform("search"));
  register("commandPalette", "명령 팔레트", globalGroup, "Mod+Shift+P", () => go("commands"));
  register(
    "boardNotification",
    "알림 센터",
    globalGroup,
    "Mod+Shift+I",
    () => openRouteDialog("#notifications"),
  );
  register("createTask", "작업 만들기", globalGroup, "Mod+N", () => perform("new"));
  register("sidebar", "사이드바 열기 / 닫기", globalGroup, "Mod+B", toggleSide);
  register("pageBack", "이전 페이지", globalGroup, "Mod+[", () => history.back());
  register("pageForward", "다음 페이지", globalGroup, "Mod+]", () => history.forward());
  register("newWindow", "현재 화면을 새 창에서 열기", globalGroup, "Mod+Shift+N", () => newWindow());
  register("terminalWindowClose", "앱에서 연 창 닫기", globalGroup, "Mod+Shift+W", closeWindow);
  register("create", "칸반에서 작업 만들기", boardGroup, "C", () => perform("new"), isBoard);
  register("boardPageFind", "현재 칸반에서 찾기", boardGroup, "Mod+F", boardFind, isBoard);
  register(
    "boardProjectFilter",
    "프로젝트 필터 검색",
    boardGroup,
    "Mod+Shift+F",
    selectProject,
    () => isBoard() || isWorkspace() || Boolean(sessionProjectField(pieces()[0])),
  );
  register(
    "boardDesktopFilter",
    "데스크톱별 프로젝트 필터",
    boardGroup,
    "Mod+Shift+D",
    selectDesktop,
    () => isBoard() || isWorkspace(),
  );
  register(
    "worklistToggle",
    "작업 목록 열기 / 닫기",
    workGroup,
    "Mod+Shift+L",
    () => perform("worklisttoggle"),
    isWorkspace,
  );
  register("worklistFocus", "작업 목록에 포커스", workGroup, "Mod+Alt", workspaceList, isWorkspace);
  const docks = [
    ["작업 개요", "overview"],
    ["상태 및 훅", "hooks"],
    ["에이전트 채팅", "chat"],
    ["풀 리퀘스트", "pr"],
    [viewModes.sessions.label, "sessions"],
    ["코드 보기 · 변경 파일", "diff"],
  ];
  docks.forEach(([label, tab], i) =>
    register(
      "taskDetailDock" + (i + 1),
      label,
      taskGroup,
      "Mod+" + (i + 1),
      () => changeTab(tab),
      taskRoute,
    )
  );
  register(
    "taskDetailUsage",
    "작업 사용량 열기 / 닫기",
    taskGroup,
    "Mod+0",
    () => changeTab(pieces()[2] === "usage" ? "terminal" : "usage"),
    taskRoute,
  );
  register("taskTerminal", "터미널 탭 열기", taskGroup, "", () => changeTab("terminal"), taskRoute);
  register("taskHistory", "대화 기록", taskGroup, "", () => changeTab("history"), taskRoute);
  register("terminalTabNew", "새 터미널 탭", termGroup, "Mod+T", () => clickPane("add"), desk);
  register("terminalTabClose", "현재 터미널 탭 닫기", termGroup, "Mod+W", () => {
    if (tabButtons().length > 1) clickPane("close");
    else closeWindow();
  }, desk);
  register("terminalTabPrevious", "이전 터미널 탭", termGroup, "Mod+Shift+[", () => cycleTab(-1), desk);
  register("terminalTabNext", "다음 터미널 탭", termGroup, "Mod+Shift+]", () => cycleTab(1), desk);
  register("terminalToggleChat", "현재 Pane의 채팅 / 터미널 전환", termGroup, "Mod+Shift+J", () => {
    const mode = desk()?.querySelector('[data-active="true"] [data-pd-act="mode"]');
    if (mode) mode.click();
    else toast("에이전트가 연결된 Pane을 선택하세요.");
  }, desk);
  for (let i = 1; i <= 5; i++) {
    register("terminalTab" + i, "터미널 탭 " + i, termGroup, "Mod+Alt+" + i, () => {
      const target = tabButtons()[i - 1];
      if (target) target.click();
      else toast(i + "번째 탭이 없습니다.");
    }, desk);
  }
  const contextRows = [
    ["칸반 카드", "↑ ↓ ← →", "카드 포커스 이동"],
    ["칸반 카드", "Enter / Shift+Enter", "선택한 작업 열기 / 새 창에서 열기"],
    ["칸반 카드", "Shift+F10", "선택 작업의 동작 메뉴"],
    ["칸반 · Vim", "H J K L", "방향 이동"],
    ["칸반 · Vim", "N / DD", "작업 만들기 / 선택 작업 삭제 확인"],
    ["칸반 · Vim", "/ 또는 :", "칸반에서 찾기 / 명령 팔레트"],
    ["리스트", "↑ ↓ / Enter", "작업 이동 / 선택한 터미널에 포커스"],
    ["검색 · 명령 · 알림", "↑ ↓ / Enter", "결과 선택 / 열기"],
    ["작업 검색", "Shift+Enter", "선택 결과를 새 창에서 열기"],
    ["알림", "Space", "포커스된 알림 읽음 처리"],
    ["프로젝트 검색", "↓ / Enter / Esc", "결과로 이동 / 첫 결과 선택 / 검색 초기화"],
    ["선택 메뉴", "↑ ↓ / Home End / Enter / Esc", "항목 이동 / 처음·끝 / 선택 / 닫기"],
    ["대화상자", "Tab / Shift+Tab / Esc", "다음·이전 컨트롤 / 닫기"],
    ["채팅 · 터미널 입력", "Enter / Shift+Enter", "전송 / 줄바꿈"],
  ];
  const overrides = pref.shortcutBindings = Object.fromEntries(
    Object.entries(pref.shortcutBindings || {})
      .filter(([id, val]) => commands.some((c) => c.id === id) && typeof val === "string"),
  );
  if (pref.shortcuts && !pref.shortcutVersion) {
    for (const id of ["search", "create"]) {
      const key = pref.shortcuts[id];
      if (typeof key !== "string" || !/^[a-z0-9]$/i.test(key)) continue;
      const binding = (id === "search" ? "Mod+" : "") + key.toUpperCase();
      if (binding === commands.find((c) => c.id === id).binding) continue;
      const collision = commands.find((c) => c.id !== id && (overrides[c.id] ?? c.binding) === binding);
      if (collision) overrides[collision.id] = "";
      overrides[id] = binding;
    }
    pref.shortcutVersion = 1;
    save();
  }
  function binding(id) {
    return overrides[id] ?? commands.find((c) => c.id === id)?.binding ?? "";
  }
  function format(chord) {
    if (!chord) return "미지정";
    return chord.split("+").map(
      (k) => ({
        Mod: primary,
        Alt: apple ? "⌥" : "Alt",
        Shift: apple ? "⇧" : "Shift",
        Control: "Ctrl",
        Meta: "Meta",
        ArrowUp: "↑",
        ArrowDown: "↓",
        ArrowLeft: "←",
        ArrowRight: "→",
      }[k] || k),
    ).join(apple ? " " : "+");
  }
  function aria(chord) {
    return chord.replace("Mod", apple ? "Meta" : "Control");
  }
  let recording = null, query = "", pendingFocus = false, lastD = 0;
  const find = (id) => commands.find((c) => c.id === id);
  function rows() {
    const q = query.trim().toLocaleLowerCase();
    const match = (...parts) => parts.join(" ").toLocaleLowerCase().includes(q);
    const groups = [globalGroup, boardGroup, workGroup, taskGroup, termGroup];
    const sections = groups.map((group) => {
      const entries = commands.filter((c) =>
        c.group === group && match(c.label, c.group, format(binding(c.id)), c.id)
      );
      if (!entries.length) return "";
      return '<section class="keyGroup"><h2>' + esc(group) + "</h2>" + entries.map((c) =>
        '<div class="keyRow"><span>' + esc(c.label) +
        '</span><div class="keyActions"><button class="keyRecord" data-key-record="' + esc(c.id) +
        '" aria-haspopup="dialog" aria-label="' +
        esc(c.label + " 단축키 녹화, " + format(binding(c.id))) + '"><kbd>' +
        esc(format(binding(c.id))) + "</kbd>" + icon("edit", 13) + "</button>" +
        (Object.hasOwn(overrides, c.id)
          ? '<button class="keyUndo" data-key-reset="' + esc(c.id) +
            '" title="기본값 복원" aria-label="' + esc(c.label + " 기본값 복원") + '">' +
            icon("back", 14) + "</button>"
          : "") +
        "</div></div>"
      ).join("") + "</section>";
    }).join("");
    const contextual = contextRows.filter((row) => match(...row)).map(([group, keys, label]) =>
      '<div class="keyRow keyContext"><span><small>' + esc(group) + "</small>" + esc(label) +
      "</span><kbd>" + esc(keys) + "</kbd></div>"
    ).join("");
    return sections +
        (contextual
          ? '<section class="keyGroup"><h2>컨트롤 기본 조작</h2>' + contextual + "</section>"
          : "") || empty("일치하는 단축키가 없습니다.");
  }
  function page() {
    return '<div class="keySettings"><div class="keyTools"><label class="searchbox">' + icon("search") +
      '<input type="search" id="keyQuery" aria-label="단축키 검색" placeholder="명령 또는 키 조합 검색" value="' +
      esc(query) + '"></label><button class="btn small" data-key-reset-all>전체 기본값</button></div>' +
      '<p class="keyHelp">키 조합을 눌러 녹화하세요. 브라우저가 먼저 사용하는 조합은 다른 키로 변경할 수 있습니다.</p><div class="keyLinks">' +
      nav("commands", "명령 팔레트 열기", "key", "btn small") +
      button(pref.vim ? "칸반 Vim 조작 켜짐" : "칸반 Vim 조작 꺼짐", "toggle:vim", "small") +
      '</div><div id="keyRows">' + rows() + "</div></div>";
  }
  function refresh(id) {
    save();
    render();
    document.querySelector('[data-key-record="' + CSS.escape(id || "") + '"]')?.focus({
      preventScroll: true,
    });
    toast("단축키를 저장했습니다.");
  }
  function conflict(id, chord) {
    return chord && commands.find((c) => c.id !== id && binding(c.id) === chord);
  }
  function record(id) {
    recording = id;
    const cmd = find(id);
    pop(
      cmd.label + " 단축키 녹화",
      '<div class="dialogbody keyRecorder"><p>사용할 키를 함께 누르세요. Esc로 취소합니다.</p><output class="keyCaptured" aria-live="polite">' +
        esc(format(binding(id))) +
        '</output><p role="status" class="keyNotice"></p><details class="keyTouch"><summary>화면에서 조합 선택</summary><div class="touchModifiers">' +
        [[primary, "mod"], ["Alt", "alt"], ["Shift", "shift"]].map(([label, value]) =>
          '<label><input type="checkbox" name="keyModifier" value="' + value + '">' + esc(label) +
          "</label>"
        ).join("") +
        '</div><label class="touchKey">키<select name="touchKey" aria-label="조합의 키">' +
        [
          ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
          "[",
          "]",
          "/",
          ...Array.from({ length: 12 }, (_, i) => "F" + (i + 1)),
        ].map((k) => "<option>" + k + "</option>").join("") +
        '</select></label><button class="btn small" data-key-apply>조합 저장</button></details><button class="btn" data-key-cancel>취소</button></div>',
    );
    dialog.querySelector("[data-key-cancel]").focus();
  }
  function apply(id, chord) {
    if (chord === find(id).binding) delete overrides[id];
    else overrides[id] = chord;
    recording = null;
    closePop();
    refresh(id);
  }
  function keyOf(e) {
    if (
      ["Control", "Alt", "Shift", "Meta", "AltGraph", "Dead", "Process", "Unidentified", "CapsLock"]
        .includes(e.key)
    ) return "";
    const code = e.code || "";
    const key = /^(Key[A-Z]|Digit[0-9])$/.test(code) ? code.replace(/^(Key|Digit)/, "") : ({
      BracketLeft: "[",
      BracketRight: "]",
      Slash: "/",
      Comma: ",",
      Period: ".",
      Backquote: "`",
      Minus: "-",
      Equal: "=",
      Backslash: "\\",
      Semicolon: ";",
      Quote: "'",
      Space: "Space",
    }[code] || (e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key));
    return [
      ...((apple ? e.metaKey : e.ctrlKey) ? ["Mod"] : []),
      ...((apple ? e.ctrlKey : e.metaKey) ? [apple ? "Control" : "Meta"] : []),
      ...(e.altKey ? ["Alt"] : []),
      ...(e.shiftKey ? ["Shift"] : []),
      key,
    ].join("+");
  }
  function capture(e) {
    if (e.key === "Escape") {
      recording = null;
      closePop();
      return;
    }
    const chord = keyOf(e);
    if (!chord) return;
    const notice = dialog.querySelector(".keyNotice");
    dialog.querySelector(".keyCaptured").textContent = format(chord);
    const collision = conflict(recording, chord);
    if (collision) {
      notice.textContent = "이미 ‘" + collision.label + "’에서 사용합니다. 다른 조합을 누르세요.";
    } else if (
      ["Mod+R", "Mod+Shift+R", "F5", "Mod+L", "Shift+F10"].includes(chord) ||
      ["Tab", "Enter", "Space", "Backspace", "Delete", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"]
          .includes(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey ||
      e.key === "+" || e.key === "Escape"
    ) notice.textContent = "텍스트 입력과 기본 탐색에 사용되는 키입니다. 다른 조합을 누르세요.";
    else if (
      !e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey && !/^F\d+$/.test(e.key) &&
      !(recording === "create" && /^[A-Z0-9]$/.test(chord) &&
        !["H", "J", "K", "L", "N", "D"].includes(chord))
    ) {
      notice.textContent = primary + ", Alt, Shift 조합이나 기능 키를 누르세요.";
    } else apply(recording, chord);
  }
  const stop = (e) => {
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  const editTarget = (el) =>
    !!el.closest('input,textarea,select,[contenteditable]:not([contenteditable="false"])');
  function openCardWindow(anchor) {
    if (anchor) {
      newWindow(
        anchor.href ||
          new URL("#task/" + anchor.dataset.act.split(":")[1] + "/terminal", location.href).href,
      );
    }
  }
  function dialogKeys(e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    const items = [
      ...dialog.querySelectorAll("#searchResults a,.alertrow,[data-key-find],[data-key-host]"),
    ];
    if (!items.length) return false;
    const index = items.indexOf(e.target);
    if (e.shiftKey && e.key === "Enter" && searchOverlayOpen()) {
      openCardWindow(items[Math.max(index, 0)]);
      return true;
    }
    if (e.shiftKey) return false;
    if (e.key === " " && index !== -1 && e.target.dataset.alert) {
      if (!pref.read.includes(e.target.dataset.alert)) {
        pref.read.push(e.target.dataset.alert);
        save();
        e.target.querySelector(".unread")?.remove();
      }
      return true;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const next = index < 0
        ? (e.key === "ArrowDown" ? 0 : items.length - 1)
        : (index + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
      items[next].focus();
      return true;
    }
    if (e.key === "Enter" && ["routeSearch", "keyBoardQuery"].includes(e.target.id)) {
      items[0].click();
      return true;
    }
    return false;
  }
  function moveWork(e) {
    const card = e.target.closest(".worktask");
    if (!card) return false;
    if (mobileWorkspace.matches) {
      if (e.key === "Enter") return false;
      const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
      if (!step) return false;
      const rows = [...document.querySelectorAll(".worktask")];
      rows[Math.max(0, Math.min(rows.length - 1, rows.indexOf(card) + step))]?.focus();
      return true;
    }
    if (e.key === "Enter") {
      const id = pieces(card.hash)[1];
      history.replaceState(history.state, "", card.hash);
      updateWorkList();
      document.querySelector('[data-pane-desk="' + CSS.escape(id) + '"] [data-active="true"] textarea')
        ?.focus();
      return true;
    }
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step) return false;
    const cards = [...document.querySelectorAll(".worktask")],
      next = cards[Math.max(0, Math.min(cards.length - 1, cards.indexOf(card) + step))];
    history.replaceState(history.state, "", next.hash);
    updateWorkList();
    document.querySelector(".worktask.active")?.focus();
    return true;
  }
  function cardMenu(id) {
    const task = getTask(id);
    pop(
      task.title,
      '<div class="dialogbody shortcutChoices">' +
        nav("task/" + id + "/overview", "작업 개요", "board", "btn") +
        nav("task/" + id + "/terminal", "터미널 열기", "terminal", "btn") +
        '<button class="btn danger" data-act="delete:' + esc(id) + '">작업 삭제</button></div>',
    );
    dialog.querySelector(".shortcutChoices a")?.focus();
  }
  function boardKeys(e) {
    if (!isBoard() || e.ctrlKey || e.metaKey || e.altKey) return false;
    const card = e.target.closest('[data-act^="pick:"]');
    if (card && e.shiftKey && e.key === "F10") {
      cardMenu(card.dataset.act.split(":")[1]);
      return true;
    }
    if (card && e.shiftKey && e.key === "Enter") {
      openCardWindow(card);
      return true;
    }
    if (!pref.vim || editTarget(e.target) || e.target.closest(".sidebar,.topbar")) return false;
    if (e.key.toLowerCase() === "d" && card) {
      if (lastD && performance.now() - lastD < 1000) {
        lastD = 0;
        perform("delete:" + card.dataset.act.split(":")[1]);
      } else lastD = performance.now();
      return true;
    }
    lastD = 0;
    if (e.key === "n") {
      perform("new");
      return true;
    }
    if (e.key === "/") {
      boardFind();
      return true;
    }
    if (e.key === ":") {
      go("commands");
      return true;
    }
    return false;
  }
  window.addEventListener("keydown", (e) => {
    if (e.isComposing || e.keyCode === 229 || e.getModifierState?.("AltGraph")) {
      if (e.target.id === "commandQuery") e.stopPropagation();
      pendingFocus = false;
      return;
    }
    if (dialog.open && recording && dialog.querySelector(".keyRecorder")) {
      if (
        e.key === "Tab" || e.target.closest(".keyTouch") && e.key !== "Escape" ||
        e.key === "Enter" && e.target.matches("[data-key-cancel]") && !e.ctrlKey && !e.altKey &&
          !e.metaKey && !e.shiftKey
      ) return;
      stop(e);
      if (!e.repeat) capture(e);
      return;
    }
    if (dialog.open) {
      if (dialogKeys(e)) stop(e);
      return;
    }
    if (e.defaultPrevented) return;
    const mods = ["Alt", "Control", "Meta", "Shift"].includes(e.key);
    if (!mods) pendingFocus = false;
    if (
      mods && isWorkspace() && binding("worklistFocus") === "Mod+Alt" &&
      (e.key === "Alt" || e.key === (apple ? "Meta" : "Control")) && e.altKey &&
      (apple ? e.metaKey : e.ctrlKey) && !e.shiftKey
    ) pendingFocus = true;
    if (mods) return;
    const editable = editTarget(e.target);
    if (
      !editable && !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && isWorkspace() && moveWork(e)
    ) {
      stop(e);
      return;
    }
    if (!editable && boardKeys(e)) {
      stop(e);
      return;
    }
    const chord = keyOf(e);
    if (!chord) return;
    const cmd = commands.find((c) => binding(c.id) === chord && c.allowed());
    if (!cmd) return;
    if (editable) {
      // Editors keep all ordinary typing, IME and native text-editing commands.
      // A focused terminal can still switch its own tabs/modes using modifiers.
      if (
        !e.target.closest(".pd-form") || ![termGroup, taskGroup].includes(cmd.group) ||
        ![e.ctrlKey, e.metaKey, e.altKey].some(Boolean) || ["Enter", "Tab"].includes(e.key)
      ) return;
    }
    stop(e);
    if (!e.repeat) cmd.run();
  }, true);
  window.addEventListener("keyup", (e) => {
    if (!pendingFocus || !["Alt", apple ? "Meta" : "Control"].includes(e.key)) return;
    pendingFocus = false;
    if (isWorkspace() && !dialog.open && !e.isComposing) {
      stop(e);
      workspaceList();
    }
  }, true);
  window.addEventListener("blur", () => {
    pendingFocus = false;
    lastD = 0;
  });
  window.addEventListener("hashchange", () => {
    pendingFocus = false;
    recording = null;
    lastD = 0;
    query = "";
  });
  document.addEventListener("click", (e) => {
    const btn = e.target.closest(
      "[data-key-apply],[data-key-record],[data-key-reset],[data-key-reset-all],[data-key-confirm-reset],[data-key-cancel],[data-key-find],[data-key-host]",
    );
    if (!btn) return;
    if (btn.hasAttribute("data-key-apply")) {
      const mods = [...dialog.querySelectorAll('[name="keyModifier"]:checked')].map((el) => el.value);
      capture({
        key: dialog.querySelector('[name="touchKey"]').value,
        ctrlKey: !apple && mods.includes("mod"),
        metaKey: apple && mods.includes("mod"),
        altKey: mods.includes("alt"),
        shiftKey: mods.includes("shift"),
      });
    } else if (btn.hasAttribute("data-key-record")) record(btn.dataset.keyRecord);
    else if (btn.hasAttribute("data-key-cancel")) {
      recording = null;
      closePop();
    } else if (btn.hasAttribute("data-key-reset")) {
      const id = btn.dataset.keyReset, collision = conflict(id, find(id).binding);
      if (collision) toast("기본 조합을 ‘" + collision.label + "’에서 사용하고 있습니다.");
      else apply(id, find(id).binding);
    } else if (btn.hasAttribute("data-key-reset-all")) {
      pop(
        "모든 단축키를 기본값으로 되돌릴까요?",
        '<div class="dialogbody"><p>저장한 사용자 조합이 초기화됩니다.</p><div class="formActions"><button class="btn" data-key-cancel>취소</button><button class="btn primary" data-key-confirm-reset>기본값으로 복원</button></div></div>',
      );
    } else if (btn.hasAttribute("data-key-confirm-reset")) {
      Object.keys(overrides).forEach((k) => delete overrides[k]);
      closePop();
      refresh();
    } else if (btn.hasAttribute("data-key-find")) {
      closePop();
      document.querySelector('[data-act="pick:' + CSS.escape(btn.dataset.keyFind) + '"]')?.focus();
    } else if (btn.hasAttribute("data-key-host")) {
      const host = btn.dataset.keyHost;
      setProjectSelection(host
        ? db.projects.filter((p) => (p.desktop || pref.desktop || "개발 데스크톱") === host).map((p) =>
          p.name
        )
        : null);
      save();
      closePop();
      if (pieces()[0] === "project") go("board");
      else render();
    }
  });
  document.addEventListener("input", (e) => {
    if (e.target.id === "keyQuery") {
      query = e.target.value;
      document.querySelector("#keyRows").innerHTML = rows();
    }
    if (e.target.id === "keyBoardQuery") {
      document.querySelector("#keyBoardRows").innerHTML = findRows(e.target.value);
    }
  });
  function sidebarButton(attrs) {
    const label = attrs.includes('aria-expanded="true"') ? "사이드바 닫기" : "사이드바 열기";
    return '<button type="button" class="sidebar-control" ' + attrs + ' aria-label="' + label +
      '" aria-keyshortcuts="' + esc(aria(binding("sidebar"))) + '" title="' +
      esc(label + " · " + format(binding("sidebar"))) +
      '"><svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="3" y="4" width="18" height="16" rx="2.4"/><path d="M9 4v16"/></svg></button>';
  }
  const hints = [
    ["[data-act=search]", "search"],
    ['[data-act="navtoggle"],.mobileMenu', "sidebar"],
    ["[data-act=new]", "createTask"],
    [".bellLink", "boardNotification"],
    ["[data-act=worklisttoggle]", "worklistToggle"],
    ['[name="sidebarProjectSearch"]', "boardProjectFilter"],
    ['.taskDock a[href$="/overview"]', "taskDetailDock1"],
    ['.taskDock a[href$="/hooks"]', "taskDetailDock2"],
    ['.taskDock a[href$="/pr"]', "taskDetailDock4"],
    ['.taskDock a[href$="/sessions"]', "taskDetailDock5"],
    ['.taskDock a[href$="/diff"]', "taskDetailDock6"],
    ['.taskDock a[href$="/usage"]', "taskDetailUsage"],
    ['.taskDock a[href$="/terminal"]', "taskTerminal"],
    ['.taskDock a[href$="/history"]', "taskHistory"],
    ['[data-pd-act="mode"]', "terminalToggleChat"],
    ['[data-pd-act="add"]', "terminalTabNew"],
    ['[data-pd-act="close"]', "terminalTabClose"],
  ];
  function labelButton(el, id) {
    const keys = binding(id);
    const title = el.getAttribute("aria-label") || el.dataset.keyOriginalTitle ||
      el.getAttribute("title") || el.textContent.trim();
    el.dataset.keyOriginalTitle = title;
    if (keys) {
      el.setAttribute("aria-keyshortcuts", aria(keys));
      el.title = title + " · " + format(keys);
    } else {
      el.removeAttribute("aria-keyshortcuts");
      el.title = title;
    }
  }
  function syncHints() {
    for (const [sel, id] of hints) document.querySelectorAll(sel).forEach((el) => labelButton(el, id));
    tabButtons().slice(0, 5).forEach((el, i) => labelButton(el, "terminalTab" + (i + 1)));
    const kbd = document.querySelector("#commandQuery + kbd");
    if (kbd && kbd.textContent !== format(binding("commandPalette"))) {
      kbd.textContent = format(binding("commandPalette"));
    }
  }
  // PaneDesk and the workspace list replace their own nodes between route renders.
  new MutationObserver((records) => {
    if (records.some((r) => r.target.closest?.("[data-pane-desk],#workDetail") && r.addedNodes.length)) {
      syncHints();
    }
  }).observe(document.getElementById("app"), { childList: true, subtree: true });
  window.addEventListener("storage", (e) => {
    if (e.key !== storeKey || !e.newValue) return;
    let incoming;
    try {
      incoming = JSON.parse(e.newValue).prefs?.shortcutBindings;
    } catch {
      return;
    }
    if (!incoming || typeof incoming !== "object") return;
    for (const cmd of commands) {
      if (typeof incoming[cmd.id] === "string") overrides[cmd.id] = incoming[cmd.id];
      else delete overrides[cmd.id];
    }
    const list = document.querySelector("#keyRows");
    if (list) list.innerHTML = rows();
    syncHints();
  });
  return { page, binding, format, sidebarButton, syncHints };
})();
