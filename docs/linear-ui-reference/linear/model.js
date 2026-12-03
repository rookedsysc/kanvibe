"use strict";
const shapes = {
  panelOpen: "M3 4h18v16H3zM8 4v16m5-11 3 3-3 3",
  panelClose: "M3 4h18v16H3zM8 4v16m8-11-3 3 3 3",
  layers: "m12 3 9 5-9 5-9-5zM3 12l9 5 9-5M3 16l9 5 9-5",
  board: "M3 4h18v16H3z M8 4v16 M13 8h5m-5 4h5m-5 4h3",
  search: "M21 21l-5-5 M18 10a8 8 0 1 1-16 0a8 8 0 1 1 16 0",
  plus: "M12 5v14M5 12h14",
  arrow: "m9 5 7 7-7 7",
  down: "m6 9 6 6 6-6",
  back: "m14 5-7 7 7 7",
  list: "M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1",
  columns: "M3 5h18v14H3zM9 5v14m6-14v14",
  filter: "M3 6h6m4 0h8M3 12h11m4 0h3M3 18h3m4 0h11M9 4v4m5 2v4m-7 2v4",
  folder: "M3 6h7l2 3h9v11H3z",
  bell: "M5 16h14l-2-3V9a5 5 0 0 0-10 0v4zM10 20h4",
  activity: "M2 13h5l3-8 4 14 3-8 2 2h3",
  git: "M6 7v10m1-3c6 0 10-1 10-7 M8 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M8 19a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M19 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  settings:
    "M9 3h6l1 3 3 1 2 4-2 2v3l-3 2-1 3H9l-1-3-3-1-2-4 2-2V8l3-2z M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
  terminal: "M3 4h18v16H3zM6 8l4 4-4 4m7 0h4",
  chat: "M3 4h18v13H9l-6 4z",
  file: "M5 2h9l5 5v15H5zM14 2v6h5",
  pull: "M6 7v10m12 0v-6a6 6 0 0 0-6-6m0 0 3-3m-3 3 3 3 M8 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M8 19a2 2 0 1 1-4 0 2 2 0 1 1 4 0 M20 19a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  diff: "M5 7h8m-4-4v8m3 6h8",
  external: "M13 4h7v7m0-7L9 15M10 5H4v15h15v-6",
  check: "m4 12 5 5L20 6",
  key: "M3 6h18v12H3zM6 9h1m2 0h1m2 0h1m2 0h1m1 0h1M7 14h10",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 6v6l4 2",
  device: "M7 2h10v20H7zM11 18h2",
  x: "m5 5 14 14M5 19 19 5",
  profile: "M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M3 21a9 9 0 0 1 18 0",
  sync: "M20 9a8 8 0 0 0-14-4L3 8m0-5v5h5 M4 15a8 8 0 0 0 14 4l3-3m0 5v-5h-5",
  cube: "m12 2 9 5v10l-9 5-9-5V7zM3 7l9 5 9-5m-9 5v10",
  menu: "M3 6h18M3 12h18M3 18h18",
  monitor: "M2 3h20v14H2zM8 21h8m-4-4v4",
  copy: "M8 8h12v13H8zM4 16H3V3h12v1",
  bars: "M4 18v-3m5 3v-6m5 6V9m5 9V5",
  dot: "M12 12h.01",
  eye: "M2 12c5-9 15-9 20 0-5 9-15 9-20 0zM14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
  inbox: "M2 15l4-10h12l4 10v5H2zM2 15h6l1 2h6l1-2h6",
  hex: "m12 2 9 5v10l-9 5-9-5V7z",
  flash: "m13 2-9 12h7l-1 8 10-13h-7z",
  globe:
    "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18m-9-9c-6 5-6 13 0 18 6-5 6-13 0-18",
  link: "M10 14l4-4m-6 1-3 3a4 4 0 0 0 6 6l3-3m-4-8 3-3a4 4 0 0 1 6 6l-3 3",
  edit: "m3 17 12-12 4 4L7 21H3zm12-12 2-2 4 4-2 2",
  info: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v6m0-11v1",
  layout: "M3 4h18v16H3zM12 4v16m0-8h9",
};
const icon = (name, size = 17) =>
  `<svg aria-hidden="true" width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round"><path d="${shapes[name] || shapes.hex}"/></svg>`;
const esc = (value) =>
  String(value ?? "").replace(
    /[&<>"']/g,
    (c) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        c
      ],
  );
const go = (path) => {
  location.hash = path;
};
const button = (label, action, style = "", symbol = "") =>
  `<button type="button" class="btn ${style}" data-act="${esc(action)}">${symbol ? icon(symbol) : ""}${esc(label)}</button>`;
const actionIcon = (label, action, symbol) =>
  `<button type="button" class="iconbtn" aria-label="${esc(label)}" title="${esc(label)}" data-act="${esc(action)}">${icon(symbol)}</button>`;
const nav = (route, label, symbol = "", cls = "") =>
  `<a href="#${esc(route)}" class="${cls}">${symbol ? icon(symbol) : ""}<span>${esc(label)}</span></a>`;
const states = [
  ["todo", "할 일"],
  ["progress", "진행 중"],
  ["pending", "대기 중"],
  ["review", "검토 중"],
  ["done", "완료"],
];
const statuses = Object.fromEntries(states);
const sessions = ["tmux", "zellij", "herdr", "terminal"];
const priorities = ["높음", "보통", "낮음"];
const projects0 = ["KanVibe Core", "Mobile", "Design System"];
const samples = [
  [
    128,
    "작업 보드 렌더링 성능 개선",
    "progress",
    0,
    "perf/board-render",
    "Codex",
    "높음",
  ],
  [
    127,
    "모바일 페어링 흐름 간소화",
    "progress",
    1,
    "feat/device-pairing",
    "Claude",
    "보통",
  ],
  [
    124,
    "터미널 세션 복구 로직 정리",
    "progress",
    0,
    "fix/session-restore",
    "Codex",
    "높음",
  ],
  [
    126,
    "설정 화면 내비게이션 개편",
    "review",
    2,
    "ui/settings-nav",
    "Claude",
    "보통",
  ],
  [
    123,
    "프로젝트 검색 키보드 탐색",
    "review",
    0,
    "feat/project-search",
    "Codex",
    "보통",
  ],
  [
    132,
    "단축키 충돌 안내 추가",
    "todo",
    0,
    "feat/shortcut-hints",
    "Codex",
    "보통",
  ],
  [
    131,
    "작업 카드 간격 토큰 조정",
    "todo",
    2,
    "design/card-spacing",
    "Claude",
    "낮음",
  ],
  [
    129,
    "알림 센터 읽음 상태 동기화",
    "todo",
    1,
    "feat/notification-read",
    "Codex",
    "보통",
  ],
  [
    122,
    "PR 변경 파일 미리보기",
    "pending",
    0,
    "feat/pr-files",
    "Claude",
    "높음",
  ],
  [121, "원격 PC 재연결 처리", "pending", 1, "fix/reconnect", "Codex", "보통"],
  [
    120,
    "다크 모드 아이콘 대비 수정",
    "done",
    2,
    "fix/dark-icons",
    "Claude",
    "낮음",
  ],
  [119, "세션별 사용량 표시", "done", 0, "feat/agent-usage", "Codex", "보통"],
];
const taskDescriptions = {
  128: "작업 상태가 바뀔 때 변경된 행만 다시 그립니다. 프로젝트 필터와 선택한 작업은 그대로 유지합니다.",
  127: "데스크톱이 발급한 연결 코드를 모바일에서 입력하고, 만료된 코드는 같은 화면에서 다시 발급합니다.",
  124: "앱을 다시 열면 마지막 터미널 탭과 연결했던 작업 브랜치를 복원합니다.",
  126: "설정을 화면·세션·기기 단위로 나누고, 선택한 항목을 주소에서 바로 열 수 있게 합니다.",
  123: "프로젝트 검색 결과를 방향키로 이동하고 Enter로 선택합니다. 닫으면 보드에 포커스를 돌려줍니다.",
  132: "이미 등록된 키를 입력하면 충돌하는 명령 이름을 단축키 입력칸 아래에 표시합니다.",
  131: "카드의 상태·우선순위·브랜치 간격을 맞추고 긴 작업 이름이 줄바꿈될 공간을 확보합니다.",
  129: "데스크톱에서 읽은 상태 변경 알림을 모바일 알림 센터에도 반영합니다.",
  122: "변경 파일 목록에서 파일을 고르면 같은 화면에 추가·삭제된 줄을 표시합니다.",
  121: "네트워크가 끊겼다가 복구되면 선택한 데스크톱과 작업 세션을 다시 연결합니다.",
  120: "어두운 배경에서 프로젝트와 상태 아이콘을 구별할 수 있도록 명도 차이를 조정합니다.",
  119: "AI 세션의 5시간·주간 사용량을 계정별로 확인할 수 있게 합니다.",
};
const initial = {
  tasks: samples.map(([id, title, status, p, branch, agent, priority]) => ({
    id,
    title,
    status,
    project: projects0[p],
    branch,
    agent,
    priority,
    session: "tmux",
    base: "main",
    desc: taskDescriptions[id],
    log: [],
    messages: [],
  })),
  projects: projects0.map((name, i) => ({
    name,
    iconKey: ["kanvibe", "mobile", "design"][i],
    path: ["~/dev/kanvibe", "~/dev/kanvibe-mobile", "~/dev/design-system"][i],
  })),
  prefs: {
    theme: "다크",
    session: "tmux",
    notify: true,
    vim: false,
    pairs: [],
    accounts: ["Codex"],
    shortcuts: { search: "k", create: "c" },
    layouts: {},
    read: [],
    devices: ["개발 데스크톱"],
    desktop: "개발 데스크톱",
  },
  syncResult: null,
};
const storeKey = "kanvibe-linear-preview-v2";
let db;
try {
  db = JSON.parse(localStorage.getItem(storeKey)) || structuredClone(initial);
} catch {
  db = structuredClone(initial);
}
function save() {
  try {
    localStorage.setItem(storeKey, JSON.stringify(db));
  } catch {
    toast("이 브라우저에서 저장 공간에 접근할 수 없습니다.");
  }
}
const pref = db.prefs;
function migrateBoardState() {
  let changed = false;
  if (Object.hasOwn(pref, "boardPriorities")) {
    delete pref.boardPriorities;
    changed = true;
  }
  if (!pref.projectMembershipVersion) {
    // Older previews used an empty array for all projects and stored click order.
    const previous = Array.isArray(pref.workProjects) ? pref.workProjects : [];
    const selected = db.projects.map((p) => p.name).filter((name) => previous.includes(name));
    pref.workProjects = !previous.length || selected.length === db.projects.length
      ? null : selected;
    pref.projectMembershipVersion = 1;
    changed = true;
  }
  if (!Array.isArray(pref.sortKeys)) {
    const old = pref.sortKeys ?? pref.boardSort ?? db.boardSort;
    pref.sortKeys =
      old === "latest"
        ? [{ field: "createdAt", direction: "desc" }]
        : old === "priority"
          ? [{ field: "priority", direction: "asc" }]
          : Array.isArray(old?.keys)
            ? BoardSort.normalize(old.keys)
            : [];
    changed = true;
  }
  if (!db.nextTaskId) {
    db.nextTaskId = Math.max(...db.tasks.map((t) => t.id), 132) + 1;
    changed = true;
  }
  if (!pref.desktopCatalogVersion) {
    if (!pref.devices.includes("빌드 데스크톱"))
      pref.devices.push("빌드 데스크톱");
    pref.desktopCatalogVersion = 1;
    changed = true;
  }
  for (const p of db.projects) {
    const seed = initial.projects.find(project => project.path === p.path);
    if (!p.iconKey && seed) {
      p.iconKey = seed.iconKey;
      changed = true;
    }
    if (!p.desktop) {
      p.desktop = "개발 데스크톱";
      changed = true;
    }
  }
  if (pref.workspaceNavHidden === undefined) {
    pref.workspaceNavHidden = false;
    changed = true;
  }
  for (const [index, task] of db.tasks.entries()) {
    if (
      task.desc === "작업 브랜치에서 변경 사항을 확인하고 검토를 진행합니다." &&
      samples.some(
        ([id, title, , , branch]) =>
          id === task.id && title === task.title && branch === task.branch,
      )
    ) {
      task.desc = taskDescriptions[task.id];
      changed = true;
    }
    if (!task.createdAt) {
      const sequence = Number.isFinite(Number(task.id))
        ? Number(task.id)
        : index;
      task.createdAt = new Date(
        Date.UTC(2025, 10, 1, 9) + sequence * 3600000,
      ).toISOString();
      changed = true;
    }
    if (!task.updatedAt) {
      // Reconstruct the original activity order within each status for legacy rows.
      const timestamp =
        Date.parse(task.createdAt) + (db.tasks.length - index) * 86400000;
      task.updatedAt = new Date(timestamp).toISOString();
      changed = true;
    }
  }
  if (changed) save();
}
migrateBoardState();
function orderedTasks(tasks) {
  return BoardSort.order(tasks, pref.sortKeys, (task, field) => {
    if (field === "priority") {
      const rank = priorities.indexOf(task.priority);
      return rank < 0 ? null : rank;
    }
    return task[field] ?? null;
  });
}
function touchTask(task) {
  task.updatedAt = new Date().toISOString();
}

let selected = 128,
  hiddenGroups = new Set(),
  sideOpen = false,
  detailFile = 0;
const pieces = (hash = location.hash) =>
  hash
    .slice(1)
    .split("/")
    .filter(Boolean)
    .map((x) => {
      try {
        return decodeURIComponent(x);
      } catch {
        return x;
      }
    });
const getTask = (id) => db.tasks.find((t) => String(t.id) === String(id));
const viewModes = {
  board: { label: "칸반", icon: "columns" },
  workspace: { label: "리스트", icon: "list" },
  sessions: { label: "에이전트 세션", icon: "activity" },
};
function viewModeFor(route) {
  if (route === "project" || route === "task") return "board";
  if (route === "graph") return "sessions";
  return Object.hasOwn(viewModes, route) ? route : null;
}
function taskPath(id, tab, route = pieces()[0]) {
  const base = (route === "workspace" ? "workspace/" : "task/") + encodeURIComponent(id);
  return tab ? base + "/" + tab : base;
}
const marker = (s) => `<i aria-hidden="true" class="statusmark ${esc(s)}"></i>`;
function projIcon(name) {
  const project = db.projects.find(item => item.name === name);
  const image = project?.iconDataUrl || project?.icon_data_url;
  let glyph;
  if (image && /^data:image\/(png|jpeg|webp|gif);base64,/i.test(image)) {
    glyph = `<img src="${esc(image)}" alt="">`;
  } else if (project?.iconKey === "kanvibe") {
    glyph = '<img src="favicon.ico" alt="">';
  } else if (project?.iconKey === "mobile" || project?.iconKey === "design") {
    glyph = icon(project.iconKey === "mobile" ? "device" : "layers", 14);
  } else {
    glyph = esc(Array.from(name || "?")[0].toLocaleUpperCase());
  }
  return `<i class="proj projectGlyph" data-glyph="${esc(project?.iconKey || "initial")}" aria-hidden="true">${glyph}</i>`;
}
const providerAssets = new Map([
  ["claude", "claude-color.svg"], ["codex", "codex-color.svg"],
  ["gemini", "gemini-color.svg"], ["opencode", "opencode.svg"],
]);
function providerIcon(name, size = 15) {
  const asset = providerAssets.get(String(name).toLowerCase());
  return asset
    ? `<img class="providerGlyph" src="../shared/providers/${asset}" width="${size}" height="${size}" alt="">`
    : icon("terminal", size);
}
const opts = (choices, value) =>
  choices
    .map((x) => {
      const [v, l] = Array.isArray(x) ? x : [x, x];
      return `<option value="${esc(v)}" ${String(v) === String(value) ? "selected" : ""}>${esc(l)}</option>`;
    })
    .join("");
const field = (label, control) =>
  `<label class="field"><span>${label}</span>${control}</label>`;
const input = (name, val = "", attr = "") =>
  `<input name="${name}" value="${esc(val)}" ${attr}>`;
const select = (name, choices, value, attr = "") =>
  `<select name="${esc(name)}" ${attr}>${opts(choices, value)}</select>`;
const statusSelect = (t) =>
  select(
    "status",
    states,
    t.status,
    `aria-label="작업 상태" data-status="${t.id}"`,
  );
function toast(msg) {
  let t = document.getElementById("toast");
  t.textContent = msg;
  t.classList.add("show");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => t.classList.remove("show"), 2600);
}
function panelHead(title, help = "", action = "") {
  return `<div class="pagehead"><div><h1>${esc(title)}</h1>${help ? `<p>${esc(help)}</p>` : ""}</div>${action}</div>`;
}
function empty(text) {
  return `<div class="empty">${icon("inbox", 24)}<p>${esc(text)}</p></div>`;
}
