const prefPages = [
  ["general", "일반", "settings"],
  ["notifications", "알림", "bell"],
  ["sync", "동기화", "sync"],
  ["pairing", "모바일 페어링", "device"],
  ["accounts", "AI 계정", "profile"],
  ["shortcuts", "키보드 단축키", "key"],
  ["layout", "Pane 레이아웃", "layout"],
  ["device", "기기 설정", "monitor"],
];
const paneKinds = [
  ["single", "단일 pane", 1],
  ["horizontal", "위아래 2개", 2],
  ["vertical", "좌우 2개", 2],
  ["left", "왼쪽 1개 · 오른쪽 2개", 3],
  ["right", "왼쪽 2개 · 오른쪽 1개", 3],
  ["quad", "4개 분할", 4],
];
let layoutScope = "전체 프로젝트",
  draftLayout = null;
const row = (title, hint, control) =>
  `<div class="settingRow"><div><b>${esc(title)}</b>${hint ? `<p>${esc(hint)}</p>` : ""}</div><div class="settingControl">${control}</div></div>`;
const tog = (key, label) =>
  `<button type="button" class="switch" role="switch" aria-label="${esc(label)}" aria-checked="${!!pref[key]}" data-act="toggle:${key}"><i></i></button>`;
const choice = (key, label, choices) =>
  select(
    key,
    choices,
    pref[key],
    `data-pref="${key}" aria-label="${esc(label)}"`,
  );
const section = (name, body) =>
  `<section class="settingsGroup"><h2>${esc(name)}</h2><div>${body}</div></section>`;
const seedAlerts = [
  ["review", "검토 요청", "설정 화면 내비게이션 개편", "task/126/pr"],
  [
    "sync",
    "워크트리 동기화 완료",
    "새 작업과 병합된 브랜치를 확인하세요.",
    "sync-review",
  ],
  [
    "system",
    "모바일 연결 설정",
    "기기 연결 코드를 발급할 수 있습니다.",
    "settings/pairing",
  ],
];
function currentAlerts() {
  return [
    ...(db.alerts || []).map(([id, label, desc, path]) => [
      id,
      label.replace(/^KV-\d+\s*·?\s*/, "작업 상태 · "),
      desc,
      path,
    ]),
    ...seedAlerts,
  ].filter(
    ([, , , path]) => !path.startsWith("task/") || getTask(path.split("/")[1]),
  );
}
function changeStatus(t, value) {
  if (t.status === value) return;
  t.status = value;
  touchTask(t);
  t.log.push("상태를 " + statuses[value] + "로 변경");
  if (pref.notify && pref["status_" + value]) {
    db.alerts ??= [];
    db.alerts.unshift([
      String(Date.now()),
      "작업 상태 · " + statuses[value],
      t.title,
      "task/" + t.id,
    ]);
  }
}
function settingsPage(page) {
  const entry = prefPages.find((x) => x[0] === page);
  if (!entry) return notFound();
  let text = "";
  switch (page) {
    case "general":
      text =
        section(
          "화면",
          row(
            "테마",
            "앱 전체에 적용할 색상을 선택합니다.",
            choice("theme", "테마", ["다크", "라이트", "시스템"]),
          ),
        ) +
        section(
          "작업 환경",
          row(
            "기본 세션",
            "새 작업을 만들 때 사용할 세션입니다.",
            choice("session", "기본 세션", sessions),
          ) +
            row(
              "작업 세션 일괄 변경",
              "현재 작업에 같은 세션 종류를 적용합니다.",
              button("세션 변경", "bulk"),
            ) +
            row(
              "Vim 이동",
              "칸반에서 J와 K로 카드 사이를 이동합니다.",
              tog("vim", "Vim 이동"),
            ),
        );
      text += section(
        "앱 정보",
        row("KanVibe 1.6.0", "", button("릴리스 노트", "releases", "", "file")),
      );
      break;
    case "notifications":
      text = section(
        "작업 알림",
        row(
          "상태 변경 알림",
          "선택한 상태가 되면 알림 센터에 표시합니다.",
          tog("notify", "상태 변경 알림"),
        ) +
          states
            .map(([v, l]) => row(l, "", tog("status_" + v, l + " 알림")))
            .join(""),
      );
      break;
    case "sync":
      text =
        section(
          "워크트리 동기화",
          row(
            "마지막 동기화",
            db.syncResult || "아직 실행되지 않았습니다.",
            button("지금 동기화", "sync", "", "sync"),
          ),
        ) +
        section(
          "동기화 결과",
          nav("sync-review", "워크트리 및 병합된 PR 검토", "git", "linkrow"),
        );
      break;
    case "pairing":
      text =
        section(
          "기기 연결",
          row(
            "모바일 연결 코드",
            "이 브라우저의 데모 기기에서 6자리 코드를 입력하세요.",
            button("코드 발급", "paircode", "", "key"),
          ) +
            row(
              "모바일에서 연결",
              "코드를 입력해 데스크톱과 모바일을 연결합니다.",
              nav("connection", "연결 화면", "device", "btn"),
            ),
        ) +
        section(
          "페어링된 기기",
          pref.pairs
            .map((d, i) => row(d, "연결됨", button("연결 해제", "unpair:" + i)))
            .join("") || empty("연결된 모바일 기기가 없습니다."),
        );
      break;
    case "accounts":
      text = ProviderUsage.render({
        accounts: pref.accounts,
        providerAction: (key, name) => {
          const index = pref.accounts.indexOf(name);
          return index >= 0
            ? button("연결 해제", "logout:" + index, "small")
            : nav("login/" + encodeURIComponent(name), "계정 연결", "plus", "btn small");
        },
      });
      break;
    case "shortcuts":
      text = LinearShortcuts.page();
      break;
    case "device":
      text = section(
        "이 기기",
        row(
          "연결된 데스크톱",
          "모바일 작업에 사용할 데스크톱입니다.",
          nav("desktops", pref.desktop, "monitor", "btn"),
        ),
      );
      break;
    case "layout": {
      let d = draftLayout ||
        pref.layouts[layoutScope] || { kind: "vertical", cmds: [] };
      let n = paneKinds.find((p) => p[0] === d.kind)?.[2] || 1;
      text = section(
        "터미널 배치",
        row(
          "적용 대상",
          "프로젝트별 배치는 기본 배치를 덮어씁니다.",
          select(
            "scope",
            ["전체 프로젝트", ...db.projects.map((p) => p.name)],
            layoutScope,
            'data-layout="scope" aria-label="적용 대상"',
          ),
        ) +
          row(
            "분할 배치",
            "",
            select(
              "kind",
              paneKinds.map((p) => p.slice(0, 2)),
              d.kind,
              'data-layout="kind" aria-label="분할 배치"',
            ),
          ) +
          `<div class="layoutPreview ${d.kind}">${Array.from({ length: n }, (_, i) => `<span>Pane 0${i + 1}</span>`).join("")}</div><form data-form="layout" class="formstack">${Array.from({ length: n }, (_, i) => field("Pane " + (i + 1) + " 시작 명령", input("cmd" + i, d.cmds[i] || "", 'placeholder="예: codex"'))).join("")}<div class="formActions">${pref.layouts[layoutScope] ? button("설정 삭제", "dellayout", "danger") : ""}<button class="btn primary">레이아웃 저장</button></div></form>`,
      );
      break;
    }
  }
  return `<div class="settingsLayout"><nav class="settingsNav" aria-label="설정 메뉴">${prefPages.map(([v, l, i]) => nav("settings/" + v, l, i, page === v ? "active" : "")).join("")}</nav><div class="settingContent"><div class="settingHeading"><span class="iconTile">${icon(entry[2], 22)}</span><h1>${entry[1]}</h1></div>${text}</div></div>`;
}
function notificationsContent() {
  return `<div class="dialogbody noticeBody">${
    `<div class="actionbar">${button("모두 읽음", "readall", "", "check")}${nav("settings/notifications", "알림 설정", "settings", "btn")}</div>` +
    currentAlerts()
      .map(
        ([v, l, text, path]) =>
          `<a href="#${esc(path)}" class="alertrow" data-alert="${esc(v)}">${icon(v === "sync" ? "sync" : "bell")}<span><b>${esc(l)}</b><small>${esc(text)}</small></span>${pref.read.includes(v) ? "" : '<i class="unread" aria-label="읽지 않음"></i>'}${icon("arrow")}</a>`,
      )
      .join("")
  }</div>`;
}
function standalone(route, args) {
  let title = "",
    body = "";
  switch (route) {
    case "sessions":
    case "graph":
      return sessionView({ scope: "global", expanded: route === "graph" });
    case "projects":
      title = "프로젝트 관리";
      body =
        section(
          "등록된 프로젝트",
          db.projects
            .map((p, i) =>
              row(
                p.name,
                [p.desktop, p.path].filter(Boolean).join(" · "),
                nav(
                  "project/" + encodeURIComponent(p.name),
                  viewModes.board.label + " 열기",
                  viewModes.board.icon,
                  "btn",
                ) + `<span class="projectActions">${button("편집", "projectedit:" + i)}${button("삭제", "unregister:" + i, "danger")}</span>`,
              ),
            )
            .join(""),
        ) + button("프로젝트 등록", "projectnew", "primary", "plus");
      break;
    case "sync-review": {
      title = "동기화 결과 검토";
      let done = db.tasks.filter((t) => t.status === "done");
      body =
        section(
          "등록된 워크트리",
          db.projects.map((p) => line(p.name, p.path, "git")).join(""),
        ) +
        section(
          "병합된 PR 작업",
          done.length
            ? `<form data-form="clean"><div>${done.map((t) => `<label class="checkrow"><input type="checkbox" name="ids" value="${t.id}"><b>${esc(t.title)}</b><code>${esc(t.branch)}</code></label>`).join("")}</div><div class="formActions"><button class="btn">선택 항목 정리</button></div></form>`
            : empty("정리할 작업이 없습니다."),
        );
      break;
    }
    case "connection":
      title = "데스크톱 연결";
      body = `<form class="card formstack" data-form="pair">${field("기기 이름", input("device", "내 모바일", 'required maxlength="48"'))}${field("6자리 연결 코드", input("code", "", 'required inputmode="numeric" pattern="[0-9]{6}" maxlength="6"'))}<p id="formerr" role="alert"></p><div class="formActions">${nav("settings/pairing", "코드 발급 화면", "key", "btn")}<button class="btn primary">기기 연결</button></div></form>`;
      break;
    case "desktops":
      title = "데스크톱 연결 관리";
      body =
        section(
          "등록된 데스크톱",
          pref.devices
            .map((d, i) =>
              row(
                d,
                pref.desktop === d ? "현재 사용 중" : "연결 가능",
                pref.desktop === d
                  ? icon("check")
                  : button("선택", "desktop:" + i),
              ),
            )
            .join(""),
        ) + button("데스크톱 추가", "desktopnew", "primary", "plus");
      break;
    case "usage":
      title = "AI 사용량";
      body = ProviderUsage.render({
        accounts: pref.accounts,
        provider: args[0],
      });
      break;
    case "login": {
      let agent = args[0];
      if (!["Codex", "Claude", "Gemini"].includes(agent)) return notFound();
      title = agent + " 프로필 연결";
      body = `<div class="card"><h2>데모 프로필</h2><p>로컬 예시 계정을 연결해 사용량 화면을 확인할 수 있습니다.</p>${button("프로필 연결", "login:" + agent, "primary", "profile")}</div>`;
      break;
    }
    default:
      return notFound();
  }
  return `${panelHead(title)}<div class="content narrow">${body}</div>`;
}
function searchRows(q) {
  q = q.trim().toLowerCase();
  return (
    db.tasks
      .filter((t) =>
        [t.title, t.branch, t.project].some((v) => v.toLowerCase().includes(q)),
      )
      .map((t) =>
        nav(
          "task/" + t.id + "/terminal",
          t.title + " · " + t.project,
          "board",
          "linkrow",
        ),
      )
      .join("") || empty("검색 결과가 없습니다.")
  );
}
