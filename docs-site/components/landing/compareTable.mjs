/**
 * 홈과 비교 페이지가 함께 쓰는 비교 표다.
 * KanVibe 칸은 저장소 코드로, 다른 도구 칸은 각 공식 사이트·문서·저장소 소스로 2026-12-09에 확인했다.
 * 확인 기준 버전: Paseo v0.20.2, Orca v1.4.300, cmux v0.65.2.2, Vibe Kanban v0.1.48. 출처는 비교 페이지(content/<locale>/compare.mdx)에 적는다.
 */

const COLUMNS = {
  ko: ['항목', 'KanVibe', 'Paseo', 'Orca', 'cmux', 'Vibe Kanban'],
  en: ['Item', 'KanVibe', 'Paseo', 'Orca', 'cmux', 'Vibe Kanban'],
  zh: ['项目', 'KanVibe', 'Paseo', 'Orca', 'cmux', 'Vibe Kanban']
}

/** isSummary가 true인 행만 홈에 보인다. 비교 페이지는 모든 행을 보인다. */
const ROWS = [
  {
    isSummary: true,
    label: { ko: '데스크톱 OS', en: 'Desktop OS', zh: '桌面系统' },
    cells: [
      { ko: 'macOS · Linux. Windows 없음', en: 'macOS · Linux. No Windows', zh: 'macOS · Linux。不支持 Windows' },
      { ko: 'macOS · Windows · Linux', en: 'macOS · Windows · Linux', zh: 'macOS · Windows · Linux' },
      { ko: 'macOS · Windows · Linux', en: 'macOS · Windows · Linux', zh: 'macOS · Windows · Linux' },
      { ko: 'macOS만', en: 'macOS only', zh: '仅 macOS' },
      { ko: 'macOS · Windows · Linux. `npx vibe-kanban`으로 띄워 브라우저에서 사용 (`--desktop` 앱도 있음)', en: 'macOS · Windows · Linux. Run with `npx vibe-kanban` and use it in the browser (a `--desktop` app also exists)', zh: 'macOS · Windows · Linux。用 `npx vibe-kanban` 启动并在浏览器中使用（也有 `--desktop` 应用）' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '모바일 앱', en: 'Mobile app', zh: '移动应用' },
    cells: [
      { ko: 'iOS · Android. 스토어 배포 준비 중, 지금은 소스 빌드', en: 'iOS · Android. Store release in preparation, build from source for now', zh: 'iOS · Android。上架准备中，目前需从源码构建' },
      { ko: 'App Store · Play Store', en: 'App Store · Play Store', zh: 'App Store · Play Store' },
      { ko: 'App Store · Google Play', en: 'App Store · Google Play', zh: 'App Store · Google Play' },
      { ko: 'iOS TestFlight 베타(유료 플랜), Android 없음', en: 'iOS TestFlight beta (paid plans), no Android', zh: 'iOS TestFlight 测试版（付费方案），无 Android' },
      { ko: '없음. 휴대폰 브라우저 접속은 자체 호스팅 서버와 relay가 필요', en: 'No. Phone browser access needs a self-hosted server and relay', zh: '无。手机浏览器访问需要自托管服务器和 relay' }
    ]
  },
  {
    isSummary: false,
    label: { ko: '웹 클라이언트', en: 'Web client', zh: '网页客户端' },
    cells: [
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '있음 (app.paseo.sh)', en: 'Yes (app.paseo.sh)', zh: '有（app.paseo.sh）' },
      { ko: '데스크톱이나 서버에 짝지은 웹 클라이언트', en: 'Web client paired with the desktop or a server', zh: '与桌面端或服务器配对的网页客户端' },
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '기본 실행 방식이 브라우저 웹 UI', en: 'The browser web UI is the default', zh: '默认就是浏览器网页界面' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '칸반 보드', en: 'Kanban board', zh: '看板' },
    cells: [
      { ko: '있음. 다섯 열, 직접 옮기거나 에이전트 hook이 옮김', en: 'Yes. Five columns, moved by you or by agent hooks', zh: '有。五列，可手动移动或由代理 hook 移动' },
      { ko: '없음. 사이드바가 에이전트 상태별로 자동으로 묶음', en: 'No. The sidebar groups workspaces by agent status automatically', zh: '无。侧边栏按代理状态自动分组' },
      { ko: '실험 기능 Agent Dashboard(새 사용자에게 미제공), GitHub·Linear 이슈 목록', en: 'Experimental Agent Dashboard (not offered to new users), GitHub and Linear issue lists', zh: '实验性 Agent Dashboard（不再向新用户提供），GitHub、Linear issue 列表' },
      { ko: '없음. 세로 탭 사이드바', en: 'No. Vertical tab sidebar', zh: '无。竖向标签侧边栏' },
      { ko: '있음. 다만 2026년 4월 호스팅 클라우드 종료 후 이슈 보드는 자체 호스팅 서버가 필요', en: 'Yes, but since the hosted cloud shut down in April 2026 the issue board needs a self-hosted server', zh: '有。但 2026 年 4 月托管云关闭后，issue 看板需要自托管服务器' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '작업별 git worktree', en: 'git worktree per task', zh: '每个任务一个 git worktree' },
    cells: [
      { ko: '있음. 브랜치 이름을 넣으면 생성', en: 'Yes. Created from the branch name', zh: '有。输入分支名即创建' },
      { ko: '선택 (새 worktree · 기존 worktree · 프로젝트 폴더)', en: 'Optional (new worktree, existing worktree, or project folder)', zh: '可选（新 worktree、已有 worktree 或项目目录）' },
      { ko: '있음. 작업공간 하나가 worktree 하나', en: 'Yes. One workspace is one worktree', zh: '有。一个工作区对应一个 worktree' },
      { ko: '기본 기능 아님. 사용자 명령으로 구성', en: 'Not built in. Set up with custom commands', zh: '非内置。通过自定义命令配置' },
      { ko: '있음. 작업공간마다 브랜치와 worktree 생성', en: 'Yes. Each workspace gets a branch and worktree', zh: '有。每个工作区创建分支和 worktree' }
    ]
  },
  {
    isSummary: true,
    label: { ko: 'tmux', en: 'tmux', zh: 'tmux' },
    cells: [
      { ko: '세션을 만들고 붙음. window와 탭을 양방향 동기화', en: 'Creates and attaches sessions. Windows and tabs sync both ways', zh: '创建并连接会话。window 与标签页双向同步' },
      { ko: '없음 (자체 PTY)', en: 'No (own PTY)', zh: '无（自带 PTY）' },
      { ko: '자체 터미널. 그 안에서 띄운 tmux의 에이전트 상태만 추적', en: 'Own terminal. Only tracks agent status inside tmux you start there', zh: '自带终端。仅跟踪在其中启动的 tmux 内的代理状态' },
      { ko: '세션을 만들고 붙음. 원격 tmux는 베타', en: 'Creates and attaches sessions. Remote tmux in beta', zh: '创建并连接会话。远程 tmux 为测试版' },
      { ko: '없음 (내장 터미널)', en: 'No (built-in terminal)', zh: '无（内置终端）' }
    ]
  },
  {
    isSummary: true,
    label: { ko: 'zellij', en: 'zellij', zh: 'zellij' },
    cells: [
      { ko: '세션을 만들고 붙음. 탭 동기화', en: 'Creates and attaches sessions. Tabs sync', zh: '创建并连接会话。标签页同步' },
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '세션을 만들고 붙음', en: 'Creates and attaches sessions', zh: '创建并连接会话' },
      { ko: '없음', en: 'No', zh: '无' }
    ]
  },
  {
    isSummary: true,
    label: { ko: 'Herdr', en: 'Herdr', zh: 'Herdr' },
    cells: [
      { ko: '기본 세션 종류. 작업마다 workspace', en: 'Default session type. One workspace per task', zh: '默认会话类型。每个任务一个 workspace' },
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '터미널 안의 Herdr에 다시 붙는 코드가 저장소에 있음 (릴리스 노트에는 없음)', en: 'Code to reattach to Herdr inside its terminal is in the repository (not in the release notes)', zh: '仓库中有重新连接终端内 Herdr 的代码（发布说明中未提及）' },
      { ko: '없음', en: 'No', zh: '无' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '채팅 화면', en: 'Chat view', zh: '聊天界面' },
    cells: [
      { ko: 'pane에서 실행 중인 CLI의 대화를 채팅으로(4종), 터미널 없는 new chat(Claude·Codex)', en: 'Chat over the CLI running in a pane (4 CLIs), plus terminal-free new chat (Claude, Codex)', zh: '把 pane 中运行的 CLI 对话显示为聊天（4 种），另有无需终端的 new chat（Claude、Codex）' },
      { ko: 'Paseo가 SDK·app-server·ACP로 에이전트를 직접 실행', en: 'Paseo runs agents itself through SDKs, app-server, and ACP', zh: 'Paseo 通过 SDK、app-server、ACP 直接运行代理' },
      { ko: '직접 통신 채팅(20종)과 터미널 에이전트 대화 보기', en: 'Structured chat (20 agents) and a transcript view over terminal agents', zh: '直接通信聊天（20 种）与终端代理对话视图' },
      { ko: '베타, 기본 꺼짐', en: 'Beta, off by default', zh: '测试版，默认关闭' },
      { ko: 'Vibe Kanban이 에이전트를 직접 실행하고 대화를 채팅으로', en: 'Vibe Kanban runs the agent itself and shows the conversation as chat', zh: 'Vibe Kanban 直接运行代理并以聊天形式显示对话' }
    ]
  },
  {
    isSummary: false,
    label: { ko: 'diff 리뷰', en: 'Diff review', zh: 'diff 审查' },
    cells: [
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음. 변경 줄에 메모를 달아 에이전트에게 보냄', en: 'Yes. Annotate changed lines and send them to the agent', zh: '有。可在修改行上批注并发给代理' },
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음. 줄 댓글을 모아 다음 메시지로 에이전트에 전달', en: 'Yes. Line comments are sent to the agent with the next message', zh: '有。行内评论随下一条消息发给代理' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '내장 브라우저', en: 'Built-in browser', zh: '内置浏览器' },
    cells: [
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음', en: 'Yes', zh: '有' },
      { ko: '있음 (데스크톱·모바일 크기, inspect, devtools)', en: 'Yes (desktop and mobile sizes, inspect, devtools)', zh: '有（桌面与移动尺寸、inspect、devtools）' }
    ]
  },
  {
    isSummary: false,
    label: { ko: '음성 입력', en: 'Voice input', zh: '语音输入' },
    cells: [
      { ko: '없음', en: 'No', zh: '无' },
      { ko: '받아쓰기 (기기 안 모델)', en: 'Dictation (on-device model)', zh: '听写（本地模型）' },
      { ko: '받아쓰기', en: 'Dictation', zh: '听写' },
      { ko: 'macOS 시스템 받아쓰기 입력, iOS 베타 받아쓰기', en: 'macOS system dictation input, dictation in the iOS beta', zh: '支持 macOS 系统听写输入，iOS 测试版有听写' },
      { ko: '없음', en: 'No', zh: '无' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '외부 트리거', en: 'External triggers', zh: '外部触发' },
    cells: [
      { ko: '없음. `.kanvibe/task.sh`로 스크립트에서 작업 생성', en: 'No. Create tasks from scripts with `.kanvibe/task.sh`', zh: '无。可用 `.kanvibe/task.sh` 从脚本创建任务' },
      { ko: 'Paseo Hub: GitHub · Linear · Slack · Discord · 스케줄 · 웹훅', en: 'Paseo Hub: GitHub, Linear, Slack, Discord, schedules, webhooks', zh: 'Paseo Hub：GitHub、Linear、Slack、Discord、定时、webhook' },
      { ko: 'Orca Bots: Slack · GitHub · Linear · 웹훅, 스케줄', en: 'Orca Bots: Slack, GitHub, Linear, webhooks, schedules', zh: 'Orca Bots：Slack、GitHub、Linear、webhook、定时' },
      { ko: '앱 내부 이벤트 규칙. 외부 서비스 트리거 없음', en: 'Rules on in-app events. No external service triggers', zh: '基于应用内事件的规则。无外部服务触发' },
      { ko: '없음. GitHub · Azure Repos는 PR 생성 연동', en: 'No. GitHub and Azure Repos integrations create pull requests', zh: '无。GitHub、Azure Repos 集成用于创建 PR' }
    ]
  },
  {
    isSummary: false,
    label: { ko: '에이전트', en: 'Agents', zh: '代理' },
    cells: [
      { ko: '터미널 CLI 모두. 상태 hook·pane 채팅 4종, 대화 기록 읽기 25종', en: 'Any terminal CLI. Status hooks and pane chat for 4, history for 25', zh: '任何终端 CLI。状态 hook 与 pane 聊天支持 4 种，读取历史支持 25 种' },
      { ko: '자체 지원 10종, ACP 카탈로그 41종', en: '10 built in, 41 in the ACP catalog', zh: '内置 10 种，ACP 目录 41 种' },
      { ko: 'README에 34종, 그 밖의 터미널 CLI', en: '34 listed in the README, plus other terminal CLIs', zh: 'README 列出 34 种，另可用其他终端 CLI' },
      { ko: '터미널 CLI 모두. 세션 복원 hook 13종', en: 'Any terminal CLI. Session restore hooks for 13', zh: '任何终端 CLI。会话恢复 hook 支持 13 种' },
      { ko: '자체 실행 10종', en: '10 run by the app', zh: '应用直接运行 10 种' }
    ]
  },
  {
    isSummary: false,
    label: { ko: '원격 머신', en: 'Remote machines', zh: '远程机器' },
    cells: [
      { ko: 'SSH 호스트의 프로젝트와 세션', en: 'Projects and sessions on SSH hosts', zh: 'SSH 主机上的项目与会话' },
      { ko: '원격 데몬 + SSH 터널 · 릴레이 · Tailscale', en: 'Remote daemon over SSH tunnel, relay, or Tailscale', zh: '远程守护进程 + SSH 隧道、中继、Tailscale' },
      { ko: 'SSH worktree, 원격 Orca 서버, 실험 Cloud VM', en: 'SSH worktrees, remote Orca server, experimental cloud VMs', zh: 'SSH worktree、远程 Orca 服务器、实验性云虚拟机' },
      { ko: '`cmux ssh`, 원격 tmux, 유료 Cloud VM', en: '`cmux ssh`, remote tmux, paid cloud VMs', zh: '`cmux ssh`、远程 tmux、付费云虚拟机' },
      { ko: '자체 호스팅 서버와 relay로 원격 접속', en: 'Remote access through a self-hosted server and relay', zh: '通过自托管服务器和 relay 远程访问' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '기술', en: 'Stack', zh: '技术' },
    cells: [
      { ko: 'Rust + GPUI', en: 'Rust + GPUI', zh: 'Rust + GPUI' },
      { ko: 'Electron + Expo', en: 'Electron + Expo', zh: 'Electron + Expo' },
      { ko: 'Electron', en: 'Electron', zh: 'Electron' },
      { ko: 'Swift + AppKit (libghostty)', en: 'Swift + AppKit (libghostty)', zh: 'Swift + AppKit（libghostty）' },
      { ko: 'Rust + React (브라우저, Tauri 데스크톱)', en: 'Rust + React (browser, Tauri desktop)', zh: 'Rust + React（浏览器、Tauri 桌面）' }
    ]
  },
  {
    isSummary: true,
    label: { ko: '라이선스 · 가격', en: 'License · price', zh: '许可证 · 价格' },
    cells: [
      { ko: 'AGPL-3.0, 무료', en: 'AGPL-3.0, free', zh: 'AGPL-3.0，免费' },
      { ko: 'Apache-2.0, 앱 무료 · Hub 유료 플랜', en: 'Apache-2.0, free app · paid Hub plan', zh: 'Apache-2.0，应用免费 · Hub 付费方案' },
      { ko: 'MIT, 무료', en: 'MIT, free', zh: 'MIT，免费' },
      { ko: 'GPL-3.0(앱) · BUSL-1.1(서버), 무료 + 유료 플랜', en: 'GPL-3.0 (app) · BUSL-1.1 (server), free + paid plans', zh: 'GPL-3.0（应用）· BUSL-1.1（服务端），免费 + 付费方案' },
      { ko: 'Apache-2.0, 무료. 개발사가 2026년 4월 회사 종료를 알렸고 커뮤니티가 유지', en: 'Apache-2.0, free. The company behind it announced its shutdown in April 2026; the community maintains it', zh: 'Apache-2.0，免费。开发公司于 2026 年 4 月宣布关闭，由社区维护' }
    ]
  }
]

const GAPS = {
  ko: [
    'Windows 미지원',
    '모바일 앱 스토어 미출시 (배포 준비 중)',
    '웹 클라이언트 · 내장 브라우저 · 음성 입력 없음',
    'Slack · Linear · GitHub · 스케줄 트리거 없음',
    'pane 채팅과 상태 hook은 Claude Code · Codex · Gemini CLI · OpenCode 4종만',
    'zellij pane 채팅 입력은 KanVibe가 그 pane의 CLI 프로세스를 정확히 찾았을 때만 켜짐'
  ],
  en: [
    'No Windows support',
    'Mobile apps not yet in the stores (release in preparation)',
    'No web client, built-in browser, or voice input',
    'No Slack, Linear, GitHub, or schedule triggers',
    'Pane chat and status hooks cover only Claude Code, Codex, Gemini CLI, and OpenCode',
    'zellij pane chat input turns on only when KanVibe finds the exact CLI process in that pane'
  ],
  zh: [
    '不支持 Windows',
    '移动应用尚未上架（准备中）',
    '没有网页客户端、内置浏览器和语音输入',
    '没有 Slack、Linear、GitHub、定时触发',
    'pane 聊天与状态 hook 仅支持 Claude Code、Codex、Gemini CLI、OpenCode',
    '仅当 KanVibe 准确找到 pane 中的 CLI 进程时，zellij pane 聊天输入才会启用'
  ]
}

const SOURCE_NOTES = {
  ko: '2026-12-09 기준. KanVibe는 저장소 코드, 다른 도구는 공식 사이트·문서·저장소 소스로 확인했습니다 (Paseo v0.20.2, Orca v1.4.300, cmux v0.65.2.2, Vibe Kanban v0.1.48).',
  en: 'As of 2026-12-09. KanVibe checked against its source code, the other tools against their official sites, docs, and source (Paseo v0.20.2, Orca v1.4.300, cmux v0.65.2.2, Vibe Kanban v0.1.48).',
  zh: '截至 2026-12-09。KanVibe 依据仓库代码，其他工具依据官方网站、文档与源码确认（Paseo v0.20.2、Orca v1.4.300、cmux v0.65.2.2、Vibe Kanban v0.1.48）。'
}

function pickLocale(localizedText, locale) {
  return localizedText[locale] ?? localizedText.ko
}

/** 표를 로케일 문구로 펼친다. isSummaryOnly가 true면 홈에 보일 행만 남긴다. */
export function getCompareTable(locale, { isSummaryOnly = true } = {}) {
  const visibleRows = isSummaryOnly ? ROWS.filter((row) => row.isSummary) : ROWS

  return {
    columns: pickLocale(COLUMNS, locale),
    rows: visibleRows.map((row) => [
      pickLocale(row.label, locale),
      ...row.cells.map((cell) => pickLocale(cell, locale))
    ]),
    gaps: pickLocale(GAPS, locale),
    sourceNote: pickLocale(SOURCE_NOTES, locale)
  }
}
