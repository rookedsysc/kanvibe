<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../public/branding/kanvibe-logo-light.png">
  <img src="../public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

# KanVibe

**AI 编程任务一目了然，手机上继续工作。**

KanVibe 是面向 AI 编程代理、以键盘操作为中心的 macOS 看板工作区。将 Claude Code、Codex、Gemini CLI 和 OpenCode 的任务与分支、git worktree 和终端放在一起。在同一看板中掌握进度，再用手机或平板打开电脑上正在运行的终端，读取输出并输入下一条命令。

**[安装 Desktop](https://kanvibe.rookedsysc.com/zh/installation)** → [连接手机](https://kanvibe.rookedsysc.com/zh/mobile) · [文档](https://kanvibe.rookedsysc.com/zh)

[EN](../README.md) | [KO](./README.ko.md)

</div>

<table>
  <tr>
    <td width="77%" valign="top">
      <img src="./images/readme/kanvibe-main.png" alt="Desktop：集中查看任务与状态" width="100%">
      <br><strong>Desktop：集中查看任务与状态</strong>
    </td>
    <td width="23%" valign="top">
      <img src="../docs-site/public/screenshots/mobile-board.png" alt="Mobile：随身查看同一看板" width="100%">
      <br><strong>Mobile：随身查看同一看板</strong>
    </td>
  </tr>
</table>

<p align="center">
  <a href="https://www.youtube.com/watch?v=8JTrvd3T_Z0">
    <img src="https://img.youtube.com/vi/8JTrvd3T_Z0/maxresdefault.jpg" alt="在 YouTube 上观看 KanVibe Desktop 演示" width="640">
  </a>
  <br><strong>在 YouTube 上观看 Desktop 演示</strong>
</p>

## 开始使用

通过 KanVibe Homebrew tap 安装 macOS Desktop 应用：

```bash
brew install --cask rookedsysc/kanvibe/kanvibe
open -a KanVibe
```

**Mobile（iOS / Android）：** 从源码构建 Flutter 应用，然后在 **Desktop 设置 → 移动端连接** 中使用电脑地址、端口和一次性连接码进行配对。电脑上的 KanVibe 必须保持运行，手机须能通过局域网或 Tailscale 等网络访问该地址。Mobile 是早期预览版，目前界面为韩文。[连接、使用与通知指南](https://kanvibe.rookedsysc.com/zh/mobile)。

**移动端终端兼容性：**支持 `herdr`、`tmux`、`zellij` 和 `terminal` 会话。Herdr 会话保留原始网格，通过滚动查看。

### 以安装版应用的速度从源码运行

如需在使用已安装应用数据库副本的同时，以与安装版应用相同的优化级别从源码运行，请使用以下命令：

```bash
cargo run --profile release-dev -p kanvibe-app -- --data-source=application
```

`Cargo.toml` 中的 `release-dev` 配置继承 `release`，并且只为工作区 crate 开启 `debug-assertions`。因此应用仍按开发运行（`<appData>/kanvibe-dev`，hook 端口 `19736`）工作，并复制已安装应用的数据库。只使用 `--release` 时会作为手动 QA 运行，并忽略 `--data-source`。构建产物位于 `target/release-dev`。各运行方式的数据目录和端口见[英文 README 的 Development and QA databases](../README.md#development-and-qa-databases)。

## 从电脑开始，在手机上继续

1. **找到需要关注的任务。** 代理 hooks 将进行中、等待输入和待审查的状态更新到看板。
2. **保留工作上下文。** 在任务中打开分支、worktree、终端、聊天记录和 PR 操作，并使用快捷键切换任务。
3. **用 Mobile 继续。** 查看看板和正在运行的终端、发送后续命令，或切换到另一台已配对的电脑。

<p align="center">
  <img src="../docs-site/public/screenshots/mobile-terminal.png" alt="在同一任务终端中读取输出并输入命令" width="240">
  <br><strong>在同一任务终端中读取输出并输入命令</strong>
</p>

<details>
<summary>键盘工作流与截图</summary>

## 主要工作流

### 1. 快速任务搜索

从任何位置打开任务搜索，按项目或分支名筛选。在 Worktree 视图中选择结果会保留左右布局，选中并滚动到左侧对应任务，在右侧显示该任务的终端。在 Kanban 视图中则仍然打开任务详情。

<img src="./images/readme/kanvibe-search-shortcut.png" alt="快速任务搜索快捷键" width="100%">

### 2. 任务详情快捷键

在任务详情页面使用编号 dock 快捷键，在按键进入嵌入式终端之前打开任务元数据、hook 状态、AI 聊天和 PR 操作。

<img src="./images/readme/kanvibe-detail-shortcut.png" alt="任务详情快捷键面板" width="100%">

### 3. 项目筛选

将看板缩小到你关心的活动项目，并通过键盘导航在仓库之间快速切换。

<img src="./images/readme/kanvibe-project-search-shortcut.png" alt="项目筛选快捷键" width="100%">

### 4. 通知

打开通知面板，查看 AI 代理状态变化、后台同步结果和任务事件，然后跳转到相关任务。

<img src="./images/readme/kanvibe-notification-shortcut.png" alt="通知快捷键面板" width="100%">

### 5. 快速任务操作

直接从高亮的搜索结果创建后续分支 TODO，保留下一项工作所需的项目和分支上下文。

<img src="./images/readme/kanvibe-quick-action-shortcut.png" alt="快速任务操作快捷键" width="100%">

### 6. Vim 风格看板控制

在**设置 → 键盘**中启用 Vim 风格看板控制后，可以用 `h/j/k/l` 在任务卡片间移动，用 `/` 查找可见任务文本，用 `n` 打开新任务弹窗，用 `:move progress` 移动状态，并用 `dd` 删除当前聚焦任务。

<video src="./images/readme/kanvibe-vim-controls.mp4" poster="./images/readme/kanvibe-vim-controls.png" controls muted playsinline width="100%"></video>

[打开 Vim 控制演示视频](./images/readme/kanvibe-vim-controls.mp4)

</details>

## 前置要求

| 依赖 | 版本 | 必需 | 安装 |
|------|------|------|------|
| [git](https://git-scm.com/) | 最新 | Yes | `brew install git` |
| [tmux](https://github.com/tmux/tmux) | 最新 | 用于 Mobile 终端（或 Herdr、zellij） | `brew install tmux` |
| [gh](https://cli.github.com/) | 最新 | Yes | `brew install gh`（需要 `gh auth login`） |
| [zellij](https://github.com/zellij-org/zellij) | 最新 | 用于 Mobile 终端（或 Herdr、tmux） | `brew install zellij` |
| [Herdr](https://herdr.dev/tui/docs/) | 已验证 0.9.5 | 默认后端 | 应用内安装提示 |

### 更新或移除

```bash
brew update
brew upgrade --cask kanvibe
```

```bash
brew uninstall --cask kanvibe
brew untap rookedsysc/kanvibe
```

---

## 使用流程

### 1. 注册项目

在主看板顶部点击位于项目筛选和 **+ 新任务** 之间的**放大镜目录扫描按钮**，打开项目注册对话框。在对话框中选择本地或远程 git 仓库路径并点击 **扫描并注册** 后，KanVibe 会注册仓库、检测现有 worktree 分支，并安装支持的代理 hook。

如果要停止管理某个项目，请在注册对话框底部的已注册项目列表中删除它。此操作只会移除 SQLite 中的项目记录及关联的 KanVibe 任务记录；磁盘上的 git 分支、worktree 和文件都会保留。

### 2. 创建任务

在 Kanban 看板中添加 TODO 任务。使用分支名创建任务时，KanVibe 会自动：
- 为该分支创建 **git worktree**
- 为会话生成 **Herdr tab**、**tmux window** 或 **zellij tab**
- 将终端会话链接到任务

### 3. 在看板中工作

任务通过 5 个状态进行管理：**TODO** → **PROGRESS** → **PENDING** → **REVIEW** → **DONE**

通过拖放更改状态，或让 [AI 代理 Hooks](#ai-代理-hooks---自动状态追踪) 自动转换。任务移至 **DONE** 时会保留分支、worktree 和终端会话。删除任务时才清理资源，项目根分支受保护。

### 4. 选择面板布局

每个任务的终端页面支持多种面板布局：

| 布局 | 说明 |
|------|------|
| **Single** | 全屏单面板 |
| **Horizontal 2** | 左右两分 |
| **Vertical 2** | 上下两分 |
| **Left + Right TB** | 左侧面板 + 右侧上下分割 |
| **Left TB + Right** | 左侧上下分割 + 右侧面板 |
| **Quad** | 四等分 |

每个面板可以运行自定义命令（如 `vim`、`htop`、`lazygit`、测试运行器等）。布局可在设置对话框中全局配置，也可按项目配置。

---

## 功能

### 实时 Kanban 看板
- 5 状态任务管理（TODO / PROGRESS / PENDING / REVIEW / DONE）
- 带项目颜色、优先级标记、PR 徽章和会话标签的拖放任务排序
- 支持键盘搜索可见项目和任务文本的多项目筛选
- 面向长期项目的 Done 列分页
- 跨浏览器和桌面窗口的实时 WebSocket 更新

### Worktree 视图

- 左侧保留任务列表，右侧显示所选任务的终端
- 使用与 Kanban 卡片相同的项目图标、标题、描述和徽章，省略卡片外边框，分别显示选中状态与键盘焦点
- 快速搜索结果会在当前视图中选中，包括 DONE 任务以及被当前筛选条件隐藏的任务
- 在 macOS 上只按下再松开 `Cmd+Option`，Linux 上则使用 `Ctrl+Alt`，即可将焦点移到列表中的所选任务。用 `↑ / ↓` 按显示顺序切换任务，再按 `Enter` 将焦点移到对应终端

### 基于分支的任务工作区
- 创建会自动准备 git worktree 和终端会话的分支 TODO
- 使用看板工具栏上的放大镜扫描对话框注册仓库，并把现有 worktree 分支检测为 TODO 任务
- 将每个任务打开到专用终端工作区，并在侧边 dock 中使用任务元数据、hook 控制、聊天和 PR 操作
- 移至 DONE 时保留资源；删除任务时清理分支、worktree 和终端会话，项目根分支受保护
- 在目录扫描对话框中删除项目时，不会触碰现有 git 分支、worktree 或磁盘文件

### 终端会话（Herdr / tmux / zellij）
- 支持 **Herdr**、**tmux** 和 **zellij** 作为终端复用器
- 连接到任务会话的应用内原生终端（alacritty_terminal）
- 读取 `~/.ssh/config` 的 SSH 远程终端支持
- [性能基准测试](https://kanvibe.rookedsysc.com/zh/performance)：SSH 连续输入和粘贴的传输耗时以及 Pane 聊天连接延迟
- 非交互式远程 SSH 命令会复用 `~/.kanvibe` 下的应用专用 ControlMaster socket 池，并将每个 host 的并发数限制为可用 CPU 核心数的 4 倍
- 远程终端 attach 会通过 SSH 直接执行 Herdr/tmux/zellij；仅在本地 `DISPLAY`、远程 `X11Forwarding` 和 `xauth` 可用时请求 trusted X11 forwarding（`ssh -Y`）
- Nerd Font 渲染支持

- 未保存有效偏好时默认使用 Herdr，已有的 tmux、zellij、terminal 选择会保留。新的 Herdr 任务在每台主机上共享持久的 `kanvibe` 服务，每个任务的 workspace 都显示在 Spaces 中。首次创建时应用配置的 pane 布局和启动命令，再次打开时继续使用运行中的 shell。已有的独立命名会话会保留，直到明确替换。
- Herdr 标签页支持创建、切换、重命名、关闭，以及 workspace 内的拖动排序。Space 和标签页的选择仅影响对应的任务窗口。关闭 KanVibe 窗口会保留最后一个标签页；删除共享会话中的任务时，只关闭该任务的 workspace，其他任务继续运行。首次运行设置和个人配置由 Herdr 管理。
- 创建任务、创建分支或连接终端时选择 `herdr`，KanVibe 会检查本机或选定的 SSH 主机。若未安装，确认提示后会在该主机运行[官方安装程序](https://herdr.dev/tui/docs/install/)，安装到 `~/.local/bin`，不修改 shell 启动文件。取消后任务保持不变。安装失败时会显示错误；请检查网络连接和目录写入权限后重试。

#### 在外部终端中打开相同的 Herdr Spaces

在 KanVibe 中打开 Herdr 任务后，在同一主机的 Ghostty 或其他终端中新开一个终端并运行：

```sh
herdr session attach kanvibe
```

此命令连接到 KanVibe 共享的 Herdr 会话。在 **Spaces** 中选择任务的 workspace，即可继续使用运行中的 shell。Spaces 只显示当前连接会话中的 workspace：连接到独立的 `kanvibe-dev` 会话时，看不到 `kanvibe` 内的 workspace，即使其中一个 workspace 也叫 `kanvibe-dev`。

对于 SSH 任务，请先连接到该任务的 SSH 主机，再在那里运行命令。仍使用独立命名会话的旧任务，需要将 `kanvibe` 换成原来的会话名；可在该主机运行 `herdr session list` 查看。

### 键盘优先控制
- 从任何位置按分支名或项目名打开快速任务搜索
- 不离开看板即可筛选项目、检查通知并触发任务操作
- 在按键进入终端之前，使用编号详情快捷键切换任务信息、状态/hooks、AI 聊天、PR 和其他 dock 面板
- 使用配置的快捷键直接从快速任务搜索创建分支 TODO

### AI 用量与账号

- 通过任务详情 dock 或 `Cmd/Ctrl+0` 查看 Claude、Codex、Gemini 订阅的剩余用量
- 直接读取各 CLI 已保存在本地的登录信息，无需另外填写 API Key
- 将各 provider 不同的窗口结构（5 小时、7 天、按模型）归一为同样的进度条，并显示重置时间与订阅等级
- 分别查询每个 provider 下注册的所有账号，多个账号时以标签区分
- 先显示上次的结果再在上方刷新，重启后也不会出现空白界面
- 在**设置 → AI 账号**中完成各 provider 的账号添加、登录、重新登录与移除
- 添加账号时会创建账号目录，并指定该位置在应用内终端启动各 CLI 自带的登录命令
- 认证过期时委托对应的 CLI 刷新并重新读取结果，KanVibe 不会直接改写 CLI 保存的凭据
- 账号目录沿用主目录的同级目录惯例（如 `~/.claude-work`），在终端中只需切换一个环境变量即可使用同一账号
- 已登出的账号仍保留在列表中以便重新登录，移除时只删除 KanVibe 创建的账号目录

### 移动端（Flutter）

- 手机按状态纵向列出任务，宽度 768dp 及以上的平板显示看板列。支持项目筛选和切换已保存的电脑。
- 打开任务现有的 tmux、Zellij 或普通终端会话。手机和平板均在每个标签中显示一个面板；无需回到电脑即可添加 shell 标签。
- 读取输出并使用屏幕键盘输入，SSH 远程任务也可使用。支持创建任务、更改状态、查看任务信息和打开关联 PR。
- tmux 和普通终端会根据移动屏幕调整行列数，查看期间电脑上的同一终端尺寸也会变化，离开后恢复。Herdr 和 Zellij 使用滚动查看。
- 使用 5 分钟后过期的 6 位一次性连接码配对。可保存多台电脑并分别移除配对。
- 查看所选电脑的通知中心、同步已读状态并进入相关任务。前台 hook 更新通过 WebSocket 接收；后台推送需要 Firebase/APNs 配置和 Desktop 推送中继。
- 目前需从源码构建。Desktop 必须保持运行，且手机能通过局域网或 Tailscale 等网络访问该电脑地址。参见 [Mobile 指南](https://kanvibe.rookedsysc.com/zh/mobile)与[构建说明](../mobile/README.md)。

### 键盘快捷键

| 快捷键 | 范围 | 操作 |
|--------|------|------|
| `Cmd/Ctrl+F` 或启用 Vim 风格控制时的 `/` | 看板 | 在当前可见的项目/任务文本中打开页面查找；按 `Enter` 查找下一个，按 `Shift+Enter` 查找上一个 |
| `h / j / k / l` 或 `← / ↓ / ↑ / →` | 看板任务卡片 | 在可见任务卡片间向左/下/上/右移动焦点；没有任务聚焦时进入第一个可见任务 |
| `n` | 看板 | 立即打开新任务弹窗 |
| `:move todo\|progress\|pending\|review\|done` | 已聚焦的看板任务卡片 | 无需拖放，将当前聚焦任务移动到目标状态；在命令输入框按 `Tab` 可补全唯一的状态前缀 |
| `dd` | 已聚焦的看板任务卡片 | 确认后删除当前聚焦任务 |
| `Cmd/Ctrl+Shift+O` | 全局 | 按分支名或项目名打开快速任务搜索（默认值，可配置） |
| 只按下再松开 `Cmd+Option` (macOS)、`Ctrl+Alt` (Linux) | Worktree 视图 | 聚焦左侧列表中的所选任务；与其他按键组合时不执行 |
| `↑ / ↓` | 已聚焦的 Worktree 任务列表 | 选择上一个/下一个任务并切换右侧终端；到达首项/末项时停止 |
| `Enter` | 已聚焦的 Worktree 任务列表 | 将焦点移到所选任务的终端 |
| `Cmd/Ctrl+Shift+P` | 看板 | 打开项目筛选下拉框 |
| `Cmd/Ctrl+Shift+I` | 看板 | 打开通知下拉框 |
| `Cmd/Ctrl+Shift+D` | 看板 | 打开桌面筛选（默认，可配置） |
| `Cmd+[` / `Cmd+]` (macOS), `Alt+[` / `Alt+]` (Linux) | 全局 | 在应用历史中后退/前进；没有上一页时后退到看板首页 |
| `Cmd+Option+1/2/3/4` (macOS), `Ctrl+Alt+1/2/3/4` (Linux) | 任务详情 | 激活编号详情 dock 项：概览、Hook 状态、终端和对话记录。这些快捷键会先于终端输入被拦截 |
| `Cmd+Option+5` (macOS), `Ctrl+Alt+5` (Linux) | 任务详情 | 任务有 PR 时在浏览器中打开该 PR；否则该快捷键属于当前可见的第五个 dock 项 |
| `Cmd/Ctrl+N` | 快速任务搜索 | 基于当前高亮任务创建新的分支 TODO |
| `↑ / ↓ / Enter / Shift+Enter / Esc` | 快速任务搜索 | 移动选择、打开任务、在新窗口打开任务、关闭对话框 |
| `↑ / ↓ / Enter / Esc` | 项目筛选下拉框 | 移动选择、切换项目筛选、关闭下拉框 |
| `↑ / ↓ / Enter / Esc` | 通知下拉框 | 移动选择、打开通知目标、关闭下拉框 |

任务详情 dock 编号会排除返回看板按钮，并遵循可见 dock 项顺序。如果任务有 PR URL，PR 会占用第 4 个位置，后续 dock 项会顺延到 5+；如果没有 PR，下一个 dock 项会使用第 4 个位置。

Vim 风格看板控制（`h/j/k/l`、`/`、`n`、`dd`、`:move ...`）可在**设置 → 键盘**中启用或关闭。即使禁用 Vim 风格控制，方向键任务导航和 `Cmd/Ctrl+F` 页面查找仍然可用。

### AI 代理 Hooks - 自动状态追踪
KanVibe 与 **Claude Code Hooks**、**Gemini CLI Hooks**、**Codex CLI** 和 **OpenCode** 集成，自动追踪任务状态。任务通过 5 个状态进行管理：

| 状态 | 说明 |
|------|------|
| **TODO** | 任务创建时的初始状态 |
| **PROGRESS** | AI 正在主动处理任务 |
| **PENDING** | AI 提出后续问题，等待用户回复（仅 Claude Code 支持） |
| **REVIEW** | AI 已完成工作，等待审查 |
| **DONE** | 任务完成 — 删除任务前保留分支、worktree 和终端会话 |

#### Claude Code
```
用户发送提示词              → PROGRESS
AI 追问 (AskUser)          → PENDING
用户回答                    → PROGRESS
AI 完成响应                 → REVIEW
```

#### Gemini CLI
```
BeforeAgent（用户提示词）    → PROGRESS
AfterAgent（代理完成）       → REVIEW
```

> Gemini CLI 没有与 Claude Code 的 `AskUserQuestion` 对应的事件，因此不支持 PENDING 状态。

#### Codex CLI
```
UserPromptSubmit              → PROGRESS
PermissionRequest（仅 Bash）  → PENDING
PreToolUse（仅 Bash）         → PROGRESS
Stop                          → REVIEW
```

KanVibe 现在使用 Codex 当前的 lifecycle hooks 方案：`.codex/hooks.json` 加上 `.codex/config.toml` 中的 `[features].hooks = true`：

- https://developers.openai.com/codex/hooks
- https://developers.openai.com/codex/config-reference

Codex 只会在受信任的项目/worktree 路径中加载 project-local `.codex/` hooks。如果任务运行在生成的 worktree 中，需要先在 Codex 中信任该 worktree，local hook 文件才会触发。

> 当前 Codex 的 `PermissionRequest` 和 `PreToolUse` matcher 仍然限定在 Bash 场景，因此这里的 `PENDING` 表示等待审批，而不是所有类型的对话追问。

#### OpenCode
```
用户发送消息 (message.updated, role=user) → PROGRESS
AI 提问等待 (question.asked)              → PENDING
用户回答问题 (question.replied)           → PROGRESS
会话空闲 (session.idle)                   → REVIEW
```

OpenCode 使用自己的[插件系统](https://opencode.ai/docs/plugins/)，而非 shell 脚本 hooks。KanVibe 在 `.opencode/plugins/kanvibe-plugin.ts` 生成 TypeScript 插件，通过 `@opencode-ai/plugin` SDK 订阅 OpenCode 的原生事件 hooks（`message.updated`、`question.asked`、`question.replied` 和 `session.idle`）。状态更新在进程内处理，无需启动外部 shell 命令。

通过 KanVibe 目录扫描注册项目或创建带有 worktree 的任务时，所有代理 Hook 会**自动安装**。也可以在任务详情页面中单独安装。

| 代理 | Hook 目录 | 配置文件 |
|------|----------|---------|
| Claude Code | `.claude/hooks/` | `.claude/settings.json` |
| Gemini CLI | `.gemini/hooks/` | `.gemini/settings.json` |
| Codex CLI | `.codex/hooks/` | `.codex/config.toml`, `.codex/hooks.json` |
| OpenCode | `.opencode/plugins/` | 插件自动发现 |

#### 浏览器通知

AI 代理 Hooks 触发的任务状态变更会发送**浏览器通知**，显示项目名称、分支名称和新状态。**点击通知可直接跳转到对应任务详情页面**。

- **实时通知** — 任务状态变更时立即收到通知
- **后台模式** — KanVibe 不在焦点时也能收到通知
- **智能导航** — 点击通知 → 任务详情页面（保持当前语言）
- **可配置** — 按项目启用/禁用，并可按状态筛选（PROGRESS、PENDING、REVIEW、DONE）

设置：首次访问时请允许浏览器通知权限。在**项目设置** → **通知**中配置筛选条件。

#### Hook API 端点

| 端点 | 方法 | 说明 |
|------|------|------|
| `/api/hooks/status` | POST | 通过 `taskId` + `status` 更新任务状态；如果目标不存在，则只发送浏览器通知并返回 `404`，不会修改状态。需要 `.kanvibe/targets.json` 中的 `Authorization: Bearer <任务令牌>`，否则返回 `401` |

### GitHub 风格 Diff 视图

在浏览器中使用 GitHub 风格的 diff 查看器直接审查代码变更。点击任务详情页面上的 **Diff** 徽章，即可查看与 base 分支相比的所有修改文件。

- 显示变更文件数量的文件树侧边栏
- 支持查找/替换、折叠和语法高亮的内联 diff 查看器
- 可在浏览器中直接修改的编辑模式
- 复选框追踪已查看的文件

### 面板布局编辑器
- 6 种布局预设（Single、Horizontal 2、Vertical 2、Left+Right TB、Left TB+Right、Quad）
- 每个面板自定义命令配置
- 全局和按项目布局设置

### 国际化（i18n）
- 支持语言：韩语（ko）、英语（en）、中文（zh）
- 消息位于 `messages/{ko,en,zh}.json`，并打包进应用二进制

---

## 技术栈

| 类别 | 技术 |
|------|------|
| 桌面应用 | Rust workspace（`crates/`）+ GPUI（`gpui-kit`） |
| 数据库 | SQLite + rusqlite（`kanvibe-db`） |
| Hook / 移动端服务器 | hyper + rustls，在应用进程内运行（`kanvibe-server`） |
| 终端 | alacritty_terminal + portable-pty（`kanvibe-terminal`） |
| Markdown / Mermaid | 原生渲染器（`kanvibe-markdown`、`kanvibe-diagram`） |
| HTML 预览 | gpui-webview（macOS WKWebView，Linux WebKitGTK） |
| SSH | system ssh binary |
| 国际化 | `messages/*.json`（`kanvibe-domain` i18n） |
| 桌面打包 | `packaging/linux/build-linux.sh`（tarball、.deb）、`packaging/macos/build-macos.sh`（.app、DMG） |
| 移动端 | Flutter + xterm.dart |

---

## 许可证

本项目使用 **AGPL-3.0** 许可证。你可以自由地用于开源目的进行使用、修改和扩展。此许可证不允许商业 SaaS 分发。详情请参阅 [LICENSE](../LICENSE)。

---

## 贡献

请参阅 [CONTRIBUTING.zh.md](./CONTRIBUTING.zh.md)。

---

## Inspired By

- [workmux](https://github.com/raine/workmux) — tmux workspace manager
- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board

[Buy Me a Coffee](https://buymeacoffee.com/rookedsysc)
