/**
 * 홈 화면 문구다. 화면 구조는 landing.jsx 하나가 그리고, 로케일마다 문구만 다르다.
 * 성능 수치는 performanceFigures.mjs, 비교 표는 compareTable.mjs가 따로 가진다.
 */

const ko = {
  hero: {
    eyebrow: 'terminal-first kanban for ai coding agents',
    titleLead: '터미널은 그대로,',
    titleEmphasis: '작업은 칸반으로.',
    lead: 'KanVibe는 tmux, zellij, Herdr 세션 위에 칸반 보드를 얹습니다. 작업마다 브랜치와 git worktree, 터미널 세션을 하나씩 묶고, Claude Code나 Codex 같은 CLI는 쓰던 터미널에서 그대로 실행합니다. 가벼운 Rust 네이티브 앱이고, 보드부터 터미널까지 키보드로 오갑니다.',
    copyLabel: '설치 명령 복사',
    copy: '복사',
    copied: '복사됨',
    install: 'macOS에 설치',
    docs: '문서 읽기',
    fact: 'Rust + GPUI 네이티브 앱 · AGPL-3.0 오픈소스 · macOS · Linux',
    shotTitle: 'kanvibe — 보드',
    shotAlt: '할 일부터 완료까지 다섯 열로 작업 카드가 놓인 KanVibe 칸반 보드'
  },
  board: {
    eyebrow: '01 · board',
    title: '작업 하나에 카드 하나, 브랜치 하나.',
    lead: '브랜치 이름을 넣어 카드를 만들면 KanVibe가 git worktree를 만들고, 고른 세션 종류로 터미널을 엽니다. 에이전트가 일하는 동안 카드는 에이전트 hook을 따라 스스로 열을 옮깁니다.',
    rows: [
      ['열', '할 일 · 진행 중 · 대기 중 · 검토 중 · 완료'],
      ['카드', '프로젝트, 브랜치, 세션 종류, 실행 중인 에이전트, PR, 우선순위'],
      ['상태', 'Claude Code, Codex, Gemini CLI, OpenCode의 hook이 카드를 진행 중, 대기 중, 검토 중으로 옮깁니다'],
      ['머신', '로컬 프로젝트와 SSH 호스트의 프로젝트를 같은 보드에']
    ],
    shotTitle: 'kanvibe — 보드',
    shotAlt: '프로젝트와 브랜치, 세션 배지가 보이는 작업 카드들'
  },
  workspace: {
    eyebrow: '02 · task list + terminal',
    title: '작업 목록은 왼쪽에, 터미널은 오른쪽에.',
    lead: '보드로 돌아가지 않고 다음 작업으로 넘어갑니다. 왼쪽 목록에서 작업을 고르면 오른쪽 터미널이 그 작업의 세션으로 바뀝니다.',
    rows: [
      ['이동', '↑ ↓로 작업을 고르고 Enter로 터미널에 포커스'],
      ['검색', '빠른 검색으로 완료된 작업까지 찾아 바로 열기'],
      ['상세', '작업 상세 화면에서도 왼쪽 사이드바에 같은 목록']
    ],
    shotTitle: 'kanvibe — worktree 뷰',
    shotAlt: '왼쪽 작업 목록과 오른쪽에 선택한 작업의 터미널이 열린 화면'
  },
  notifications: {
    eyebrow: '03 · notifications',
    title: '알림 센터만 보고 있으면 됩니다.',
    lead: '에이전트를 여러 작업에 돌려 두고 알림 센터를 봅니다. 답을 기다리거나 일을 끝낸 작업이 알림으로 오고, 알림을 열면 그 작업의 터미널에서 알림을 보낸 pane이 바로 열립니다. 알림 버튼과 사용량은 보드와 상세 화면 어디서나 상단에 있습니다.',
    rows: [
      ['알림', '프로젝트와 브랜치, 머신(로컬이나 SSH 호스트), 바뀐 상태, 작업 설명, 에이전트의 마지막 답변'],
      ['이동', 'Enter로 그 작업의 탭과 pane으로, Shift+Enter로 새 창에서. Space는 읽음만 표시'],
      ['배지', '읽지 않은 알림 수가 칸반 카드와 작업 목록에 붙습니다'],
      ['사용량', '상단에 Claude와 Codex의 5시간 사용량이 늘 보이고, 누르면 계정별 상세로']
    ],
    shotTitle: '알림 센터',
    videoLabel: '알림 센터를 열고 Enter로 알림을 보낸 Claude pane으로 이동하는 화면'
  },
  terminal: {
    eyebrow: '04 · terminal first',
    title: '쓰던 멀티플렉서를 그대로 씁니다.',
    syncLabel: 'KanVibe 밖에서 tmux new-window로 만든 창이 KanVibe 탭 바에 나타나는 화면',
    lead: 'KanVibe는 자체 터미널 세계를 만들지 않습니다. 작업 세션은 tmux, zellij, Herdr의 진짜 세션이고, 앱을 닫아도 계속 돌아갑니다. 같은 세션에 평소 쓰는 터미널로 붙어도 됩니다.',
    cards: [
      {
        name: 'tmux',
        text: 'tmux window와 KanVibe 탭이 양쪽으로 맞춰집니다. 밖에서 `tmux new-window`로 연 창도 탭 바에 나타납니다.',
        shotAlt: 'tmux 세션을 pane 두 개로 나눈 작업 터미널'
      },
      {
        name: 'zellij',
        text: 'zellij 탭이 KanVibe 탭이 됩니다. 분할한 pane도 그대로 보입니다.',
        shotAlt: 'zellij 세션을 연 작업 터미널'
      },
      {
        name: 'Herdr',
        text: '기본 세션 종류입니다. 작업마다 workspace를 만들고, `herdr session attach kanvibe`로 다른 터미널에서 같은 workspace를 엽니다.',
        shotAlt: 'Herdr workspace를 연 작업 터미널'
      }
    ],
    rows: [
      ['CLI', '터미널에서 실행되는 CLI는 모두 그대로 씁니다. 상태 hook은 Claude Code, Codex, Gemini CLI, OpenCode에 자동 설치'],
      ['plain', '멀티플렉서 없이 KanVibe가 셸을 직접 띄우는 terminal 세션도 고를 수 있습니다'],
      ['SSH', 'SSH 호스트의 프로젝트도 그 호스트의 세션으로 엽니다']
    ]
  },
  chat: {
    eyebrow: '05 · pane chat',
    title: '터미널 속 CLI와 채팅 화면으로.',
    lead: 'pane에서 실행 중인 Claude Code, Codex, Gemini CLI, OpenCode의 대화를 채팅 화면으로 읽고, 그 CLI에 메시지를 보냅니다. 터미널은 그대로 남아 있어 언제든 돌아갈 수 있습니다.',
    rows: [
      ['도구', '명령 실행과 파일 수정은 접히는 카드로, 실패는 빨간 표시로'],
      ['입력', '사진·파일 첨부, 모델 선택, 응답 중단'],
      ['new chat', '터미널 없이 Claude·Codex 대화 탭을 열고, 파일 쓰기와 명령 실행을 카드에서 승인']
    ],
    shotTitle: 'pane 채팅',
    videoLabel: 'pane 채팅에서 메시지를 보내고 답을 받는 화면'
  },
  keyboard: {
    eyebrow: '06 · keyboard',
    title: '단축키 하나, 또는 팔레트 한 줄.',
    lead: '단축키로 하는 일은 모두 커맨드 팔레트에도 있고, 팔레트는 지금 지정된 키를 함께 보여 줍니다.',
    shotTitle: '커맨드 팔레트',
    shotAlt: '명령과 지정된 단축키가 함께 보이는 커맨드 팔레트',
    keys: [
      { keys: ['Mod', 'Alt', '1…'], title: '작업 dock 이동', text: '개요, hook 상태, 터미널, 채팅, 변경 사항 순서. PR은 open pr로 연다.' },
      { keys: ['Mod', '1…'], title: '터미널 탭 전환', text: '탭과 pane 이름은 팔레트의 rename 명령으로 바꿉니다.' },
      { keys: ['h', 'j', 'k', 'l'], title: 'Vim 방식 보드', text: '/ 로 찾고, :move progress 로 옮깁니다.' }
    ],
    modNote: 'Mod는 macOS에서 Cmd, Linux에서 Ctrl입니다.'
  },
  mobile: {
    eyebrow: '07 · mobile · iOS · android',
    title: '자리를 비워도 같은 터미널.',
    badge: '앱스토어 · 플레이스토어 배포 준비 중',
    lead: '휴대폰에서 보드를 보고, PC에서 돌던 작업 터미널과 채팅에 그대로 입력합니다. 저장소와 프로세스는 PC에 남습니다. 스토어 배포 전까지는 소스에서 빌드해 연결합니다.',
    steps: [
      ['`mobile/` 폴더에서 Flutter 앱을 빌드합니다.'],
      ['Desktop 설정의 모바일 연결에서 PC 주소, 포트, 일회용 코드를 확인해 입력합니다.'],
      ['같은 네트워크나 Tailscale로 PC에 닿으면 연결됩니다.']
    ],
    guide: '모바일 빌드·연결 가이드',
    shots: [
      ['mobile-board', '휴대폰에서 본 KanVibe 작업 보드'],
      ['mobile-terminal', '휴대폰에서 연 작업 터미널'],
      ['mobile-chat', '휴대폰에서 연 pane 채팅'],
      ['mobile-notifications', '휴대폰의 KanVibe 알림 목록']
    ]
  },
  performance: {
    eyebrow: '08 · electron → rust',
    title: 'Electron에서 Rust로 다시 썼습니다.',
    lead: '데스크톱 앱을 Electron·TypeScript에서 Rust와 GPUI 네이티브 앱으로 옮겼습니다. 두 앱을 같은 데이터, 같은 화면 크기, 같은 머신에서 번갈아 실행해 쟀습니다.',
    before: 'Electron',
    after: 'Rust',
    more: '측정 방법과 전체 결과'
  },
  compare: {
    eyebrow: '09 · compare',
    title: 'Paseo, Orca, cmux, Vibe Kanban과 나란히.',
    lead: 'KanVibe가 하는 것과 아직 못 하는 것을 같은 표에 둡니다. 터미널에서 모든 작업을 처리하고 싶다면 KanVibe가 맞고, 내장 브라우저나 음성 입력이 필요하면 다른 도구가 맞을 수 있습니다.',
    tableLabel: '도구 비교 표',
    gapsTitle: 'KanVibe가 아직 못 하는 것',
    more: '항목별 설명과 출처'
  },
  openSource: {
    eyebrow: '10 · open source',
    title: '기여를 환영합니다.',
    lead: 'KanVibe는 AGPL-3.0 오픈소스입니다. 버그 제보, 문서 수정, 번역, 기능 제안, 코드 모두 받습니다. 처음이라면 이슈를 하나 고르고 PR을 열어 주세요.',
    steps: [
      ['저장소를 fork하고 `cargo run -p kanvibe-app`으로 앱을 띄웁니다.'],
      ['고친 뒤 `cargo fmt`, `cargo clippy`, `cargo nextest`를 통과시킵니다.'],
      ['바뀐 화면의 스크린샷과 함께 PR을 엽니다. 모바일 화면이 바뀌면 모바일도 같이 맞춥니다.']
    ],
    guide: '기여 가이드 읽기',
    issues: '열린 이슈 보기',
    coffeeTitle: '후원',
    coffeeText: '코드 대신 커피 한 잔으로 응원할 수도 있습니다.',
    coffee: 'Buy Me a Coffee'
  }
}

const en = {
  hero: {
    eyebrow: 'terminal-first kanban for ai coding agents',
    titleLead: 'Keep your terminal.',
    titleEmphasis: 'Put the work on a board.',
    lead: 'KanVibe puts a Kanban board on top of your tmux, zellij, or Herdr sessions. Each task gets its own branch, git worktree, and terminal session, and CLIs such as Claude Code and Codex keep running in the terminal you already use. It is a light native Rust app, and the keyboard takes you from the board to the terminal.',
    copyLabel: 'Copy the install command',
    copy: 'Copy',
    copied: 'Copied',
    install: 'Install on macOS',
    docs: 'Read the docs',
    fact: 'Native Rust + GPUI app · AGPL-3.0 open source · macOS · Linux',
    shotTitle: 'kanvibe — board',
    shotAlt: 'KanVibe Kanban board with task cards in five columns from Todo to Done'
  },
  board: {
    eyebrow: '01 · board',
    title: 'One task, one card, one branch.',
    lead: 'Create a card with a branch name and KanVibe creates the git worktree and opens a terminal with the session type you chose. While an agent works, the card moves between columns on its own, driven by the agent hooks.',
    rows: [
      ['Columns', 'Todo · Progress · Pending · Review · Done'],
      ['Card', 'Project, branch, session type, running agents, PR, priority'],
      ['Status', 'Hooks for Claude Code, Codex, Gemini CLI, and OpenCode move the card to Progress, Pending, and Review'],
      ['Machines', 'Local projects and projects on SSH hosts on the same board']
    ],
    shotTitle: 'kanvibe — board',
    shotAlt: 'Task cards showing project, branch, and session badges'
  },
  workspace: {
    eyebrow: '02 · task list + terminal',
    title: 'Task list on the left, terminal on the right.',
    lead: 'Move to the next task without going back to the board. Pick a task in the list on the left and the terminal on the right switches to that task session.',
    rows: [
      ['Move', '↑ ↓ picks a task, Enter focuses its terminal'],
      ['Search', 'Quick search finds any task, including finished ones, and opens it'],
      ['Detail', 'The task detail screen keeps the same list in its left sidebar']
    ],
    shotTitle: 'kanvibe — worktree view',
    shotAlt: 'Task list on the left and the terminal of the selected task on the right'
  },
  notifications: {
    eyebrow: '03 · notifications',
    title: 'Just watch the notification center.',
    lead: 'Run agents on several tasks and keep an eye on the notification center. Tasks that are waiting for you or done show up there, and opening one takes you straight to the pane that sent it, in that task\'s terminal. The notification button and usage sit at the top of both the board and the detail view.',
    rows: [
      ['Notification', 'Project and branch, machine (local or SSH host), new status, task description, and the agent\'s last answer'],
      ['Open', 'Enter goes to that task\'s tab and pane, Shift+Enter opens a new window. Space only marks it read'],
      ['Badges', 'Unread counts appear on Kanban cards and in the task list'],
      ['Usage', 'Claude and Codex 5-hour usage is always at the top; click it for per-account details']
    ],
    shotTitle: 'notification center',
    videoLabel: 'Opening the notification center and pressing Enter to go to the Claude pane that sent the notification'
  },
  terminal: {
    eyebrow: '04 · terminal first',
    title: 'Keep the multiplexer you already use.',
    syncLabel: 'A window created outside KanVibe with tmux new-window appearing in the KanVibe tab bar',
    lead: 'KanVibe does not build a terminal world of its own. Task sessions are real tmux, zellij, or Herdr sessions, and they keep running after you close the app. You can attach to the same session from any terminal.',
    cards: [
      {
        name: 'tmux',
        text: 'tmux windows and KanVibe tabs stay in sync both ways. A window opened outside with `tmux new-window` shows up in the tab bar.',
        shotAlt: 'Task terminal with a tmux session split into two panes'
      },
      {
        name: 'zellij',
        text: 'zellij tabs become KanVibe tabs, and split panes show as they are.',
        shotAlt: 'Task terminal running a zellij session'
      },
      {
        name: 'Herdr',
        text: 'The default session type. Each task gets a workspace, and `herdr session attach kanvibe` opens the same workspace from another terminal.',
        shotAlt: 'Task terminal showing a Herdr workspace'
      }
    ],
    rows: [
      ['CLI', 'Any CLI that runs in a terminal works as is. Status hooks install automatically for Claude Code, Codex, Gemini CLI, and OpenCode'],
      ['plain', 'A terminal session, where KanVibe starts the shell itself without a multiplexer, is also available'],
      ['SSH', 'Projects on an SSH host open in sessions on that host']
    ]
  },
  chat: {
    eyebrow: '05 · pane chat',
    title: 'Chat with the CLI inside your terminal.',
    lead: 'Read the conversation of a Claude Code, Codex, Gemini CLI, or OpenCode CLI running in a pane as a chat, and send it messages. The terminal stays where it is, so you can switch back at any time.',
    rows: [
      ['Tools', 'Commands and file edits fold into cards, and failures are marked in red'],
      ['Input', 'Photo and file attachments, model selection, stop'],
      ['new chat', 'Open a Claude or Codex chat tab without a terminal and approve file writes and commands on cards']
    ],
    shotTitle: 'pane chat',
    videoLabel: 'Sending a message in pane chat and receiving the reply'
  },
  keyboard: {
    eyebrow: '06 · keyboard',
    title: 'One shortcut, or one line in the palette.',
    lead: 'Everything a shortcut does is also in the command palette, and the palette shows the keys assigned right now.',
    shotTitle: 'command palette',
    shotAlt: 'Command palette listing commands with their assigned shortcuts',
    keys: [
      { keys: ['Mod', 'Alt', '1…'], title: 'Task dock', text: 'Overview, hook status, terminal, chat, changes. Open the PR with open pr.' },
      { keys: ['Mod', '1…'], title: 'Terminal tabs', text: 'Rename tabs and panes with the rename commands in the palette.' },
      { keys: ['h', 'j', 'k', 'l'], title: 'Vim-style board', text: 'Find with /, move with :move progress.' }
    ],
    modNote: 'Mod is Cmd on macOS and Ctrl on Linux.'
  },
  mobile: {
    eyebrow: '07 · mobile · iOS · android',
    title: 'Step away, keep the same terminal.',
    badge: 'App Store and Google Play release in preparation',
    lead: 'See the board on your phone and type into the task terminals and chats that run on your computer. Repositories and processes stay on the computer. Until the store release, build the app from source and pair it.',
    steps: [
      ['Build the Flutter app in the `mobile/` folder.'],
      ['Enter the computer address, port, and one-time code from Mobile connection in the desktop settings.'],
      ['It connects once the phone reaches the computer on the same network or over Tailscale.']
    ],
    guide: 'Mobile build and pairing guide',
    shots: [
      ['mobile-board', 'KanVibe task board on a phone'],
      ['mobile-terminal', 'Task terminal opened on a phone'],
      ['mobile-chat', 'Pane chat opened on a phone'],
      ['mobile-notifications', 'KanVibe notifications on a phone']
    ]
  },
  performance: {
    eyebrow: '08 · electron → rust',
    title: 'Rewritten from Electron to Rust.',
    lead: 'We moved the desktop app from Electron and TypeScript to a native Rust and GPUI app. Both apps ran in turns with the same data, the same window size, and the same machine.',
    before: 'Electron',
    after: 'Rust',
    more: 'Method and full results'
  },
  compare: {
    eyebrow: '09 · compare',
    title: 'Next to Paseo, Orca, cmux, and Vibe Kanban.',
    lead: 'What KanVibe does and what it does not do yet, in one table. If you want to do all your work from the terminal, KanVibe fits. If you need a built-in browser or voice input, another tool may fit better.',
    tableLabel: 'Tool comparison table',
    gapsTitle: 'What KanVibe does not do yet',
    more: 'Details and sources for each row'
  },
  openSource: {
    eyebrow: '10 · open source',
    title: 'Contributions welcome.',
    lead: 'KanVibe is AGPL-3.0 open source. Bug reports, doc fixes, translations, feature ideas, and code are all welcome. If this is your first time, pick an issue and open a pull request.',
    steps: [
      ['Fork the repository and start the app with `cargo run -p kanvibe-app`.'],
      ['After your change, pass `cargo fmt`, `cargo clippy`, and `cargo nextest`.'],
      ['Open a pull request with screenshots of the changed screens. If a mobile screen changes, update the mobile app too.']
    ],
    guide: 'Read the contributing guide',
    issues: 'See open issues',
    coffeeTitle: 'Sponsor',
    coffeeText: 'You can also back the project with a coffee instead of code.',
    coffee: 'Buy Me a Coffee'
  }
}

const zh = {
  hero: {
    eyebrow: 'terminal-first kanban for ai coding agents',
    titleLead: '终端照旧，',
    titleEmphasis: '任务上看板。',
    lead: 'KanVibe 在 tmux、zellij、Herdr 会话之上放一块看板。每个任务对应自己的分支、git worktree 和终端会话，Claude Code、Codex 等 CLI 仍在你熟悉的终端里运行。它是轻量的 Rust 原生应用，从看板到终端都能用键盘操作。',
    copyLabel: '复制安装命令',
    copy: '复制',
    copied: '已复制',
    install: '在 macOS 上安装',
    docs: '阅读文档',
    fact: 'Rust + GPUI 原生应用 · AGPL-3.0 开源 · macOS · Linux',
    shotTitle: 'kanvibe — 看板',
    shotAlt: '任务卡片分布在 Todo 到 Done 五列中的 KanVibe 看板'
  },
  board: {
    eyebrow: '01 · board',
    title: '一个任务，一张卡片，一个分支。',
    lead: '输入分支名创建卡片后，KanVibe 会创建 git worktree，并以所选会话类型打开终端。代理工作期间，卡片会根据代理 hook 自动在列之间移动。',
    rows: [
      ['列', '待办 · 进行中 · 等待中 · 审核中 · 已完成'],
      ['卡片', '项目、分支、会话类型、运行中的代理、PR、优先级'],
      ['状态', 'Claude Code、Codex、Gemini CLI、OpenCode 的 hook 会把卡片移到 进行中、等待中、审核中'],
      ['机器', '本地项目与 SSH 主机上的项目在同一块看板上']
    ],
    shotTitle: 'kanvibe — 看板',
    shotAlt: '显示项目、分支和会话徽章的任务卡片'
  },
  workspace: {
    eyebrow: '02 · task list + terminal',
    title: '左边是任务列表，右边是终端。',
    lead: '无需回到看板即可切换到下一个任务。在左侧列表中选择任务，右侧终端就会切换到该任务的会话。',
    rows: [
      ['切换', '用 ↑ ↓ 选择任务，Enter 聚焦到终端'],
      ['搜索', '快速搜索可找到包括已完成在内的任务并直接打开'],
      ['详情', '任务详情页的左侧边栏也有同样的列表']
    ],
    shotTitle: 'kanvibe — worktree 视图',
    shotAlt: '左侧为任务列表，右侧为所选任务终端的界面'
  },
  notifications: {
    eyebrow: '03 · notifications',
    title: '只看通知中心就够了。',
    lead: '在多个任务上运行代理，然后只看通知中心。等待回复或已完成的任务会以通知送达，打开通知就会在该任务的终端中直接打开发送通知的 pane。通知按钮和用量在看板和详情界面的顶部始终可见。',
    rows: [
      ['通知', '项目和分支、机器（本机或 SSH 主机）、新状态、任务描述、代理的最后回复'],
      ['跳转', 'Enter 进入该任务的标签页和 pane，Shift+Enter 在新窗口打开。Space 只标记已读'],
      ['徽章', '未读数量显示在看板卡片和任务列表上'],
      ['用量', '顶部始终显示 Claude 和 Codex 的 5 小时用量，点击查看各账号详情']
    ],
    shotTitle: '通知中心',
    videoLabel: '打开通知中心并按 Enter 跳转到发送通知的 Claude pane'
  },
  terminal: {
    eyebrow: '04 · terminal first',
    title: '继续用你熟悉的终端复用器。',
    syncLabel: '在 KanVibe 之外用 tmux new-window 创建的窗口出现在 KanVibe 标签栏中',
    lead: 'KanVibe 不另造一套终端。任务会话就是真实的 tmux、zellij 或 Herdr 会话，关闭应用后仍在运行。你也可以用平时的终端连接到同一个会话。',
    cards: [
      {
        name: 'tmux',
        text: 'tmux window 与 KanVibe 标签页双向同步。在外部用 `tmux new-window` 打开的窗口也会出现在标签栏。',
        shotAlt: '把 tmux 会话分成两个 pane 的任务终端'
      },
      {
        name: 'zellij',
        text: 'zellij 标签页就是 KanVibe 标签页，拆分的 pane 也原样显示。',
        shotAlt: '运行 zellij 会话的任务终端'
      },
      {
        name: 'Herdr',
        text: '默认会话类型。每个任务创建一个 workspace，在其他终端运行 `herdr session attach kanvibe` 即可打开同一个 workspace。',
        shotAlt: '显示 Herdr workspace 的任务终端'
      }
    ],
    rows: [
      ['CLI', '能在终端里运行的 CLI 都可以直接使用。Claude Code、Codex、Gemini CLI、OpenCode 会自动安装状态 hook'],
      ['plain', '也可以选择不使用复用器、由 KanVibe 直接启动 shell 的 terminal 会话'],
      ['SSH', 'SSH 主机上的项目在该主机的会话中打开']
    ]
  },
  chat: {
    eyebrow: '05 · pane chat',
    title: '用聊天界面和终端里的 CLI 对话。',
    lead: '把 pane 中运行的 Claude Code、Codex、Gemini CLI、OpenCode 的对话显示为聊天界面，并向该 CLI 发送消息。终端保持原样，随时可以切回去。',
    rows: [
      ['工具', '命令执行与文件修改折叠为卡片，失败以红色标出'],
      ['输入', '附加图片和文件、选择模型、中断回复'],
      ['new chat', '无需终端即可打开 Claude、Codex 聊天标签页，并在卡片上批准写文件和执行命令']
    ],
    shotTitle: 'pane 聊天',
    videoLabel: '在 pane 聊天中发送消息并收到回复的画面'
  },
  keyboard: {
    eyebrow: '06 · keyboard',
    title: '一个快捷键，或命令面板里的一行。',
    lead: '快捷键能做的事都能在命令面板中找到，面板也会显示当前分配的按键。',
    shotTitle: '命令面板',
    shotAlt: '同时显示命令与已分配快捷键的命令面板',
    keys: [
      { keys: ['Mod', 'Alt', '1…'], title: '任务 dock', text: '依次为概览、hook 状态、终端、聊天、变更。PR 用 open pr 打开。' },
      { keys: ['Mod', '1…'], title: '切换终端标签页', text: '标签页和 pane 的名称可用面板中的 rename 命令修改。' },
      { keys: ['h', 'j', 'k', 'l'], title: 'Vim 风格看板', text: '用 / 查找，用 :move progress 移动。' }
    ],
    modNote: 'Mod 在 macOS 上是 Cmd，在 Linux 上是 Ctrl。'
  },
  mobile: {
    eyebrow: '07 · mobile · iOS · android',
    title: '离开座位，终端照样在手。',
    badge: 'App Store 与 Google Play 上架准备中',
    lead: '在手机上查看看板，并直接向电脑上运行的任务终端和聊天输入。仓库和进程都留在电脑上。上架之前，请从源码构建应用并配对。',
    steps: [
      ['在 `mobile/` 文件夹中构建 Flutter 应用。'],
      ['在桌面端设置的移动端连接中查看电脑地址、端口和一次性代码并输入。'],
      ['手机通过同一网络或 Tailscale 访问到电脑后即可连接。']
    ],
    guide: '移动端构建与配对指南',
    shots: [
      ['mobile-board', '手机上的 KanVibe 任务看板'],
      ['mobile-terminal', '在手机上打开的任务终端'],
      ['mobile-chat', '在手机上打开的 pane 聊天'],
      ['mobile-notifications', '手机上的 KanVibe 通知列表']
    ]
  },
  performance: {
    eyebrow: '08 · electron → rust',
    title: '从 Electron 重写为 Rust。',
    lead: '桌面应用已从 Electron 与 TypeScript 迁移为 Rust + GPUI 原生应用。两个应用使用相同的数据、相同的窗口尺寸，在同一台机器上交替运行测量。',
    before: 'Electron',
    after: 'Rust',
    more: '测量方法与完整结果'
  },
  compare: {
    eyebrow: '09 · compare',
    title: '与 Paseo、Orca、cmux、Vibe Kanban 并列对比。',
    lead: '把 KanVibe 能做和暂时做不到的放在同一张表里。如果想在终端里完成所有工作，KanVibe 更合适；如果需要内置浏览器或语音输入，其他工具可能更合适。',
    tableLabel: '工具对比表',
    gapsTitle: 'KanVibe 暂时做不到的',
    more: '各项说明与出处'
  },
  openSource: {
    eyebrow: '10 · open source',
    title: '欢迎参与贡献。',
    lead: 'KanVibe 是 AGPL-3.0 开源项目。欢迎报告 bug、修改文档、翻译、提出功能建议和提交代码。第一次参与的话，挑一个 issue 并发起 pull request 即可。',
    steps: [
      ['fork 仓库，用 `cargo run -p kanvibe-app` 启动应用。'],
      ['修改后通过 `cargo fmt`、`cargo clippy`、`cargo nextest`。'],
      ['附上改动界面的截图发起 pull request。移动端界面有变化时，同时更新移动端。']
    ],
    guide: '阅读贡献指南',
    issues: '查看未关闭的 issue',
    coffeeTitle: '赞助',
    coffeeText: '也可以请一杯咖啡来支持这个项目。',
    coffee: 'Buy Me a Coffee'
  }
}

const landingCopies = { ko, en, zh }

export function getLandingCopy(locale) {
  return landingCopies[locale] ?? landingCopies.ko
}
