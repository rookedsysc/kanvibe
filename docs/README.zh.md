<!-- docs-site/scripts/generate-readme.mjs가 만든 파일입니다. 직접 고치지 말고 docs-site 홈 문구를 고친 뒤 다시 실행하세요. -->

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../public/branding/kanvibe-logo-light.png">
  <img src="../public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

<sub>TERMINAL-FIRST KANBAN FOR AI CODING AGENTS</sub>

# 终端照旧，<br>任务上看板。

KanVibe 在 tmux、zellij、Herdr 会话之上放一块看板。每个任务对应自己的分支、git worktree 和终端会话，Claude Code、Codex 等 CLI 仍在你熟悉的终端里运行。它是轻量的 Rust 原生应用，从看板到终端都能用键盘操作。

[安装](#安装) · [文档](https://kanvibe.rookedsysc.com/zh) · [参与贡献](#open-source)

<sub>Rust + GPUI 原生应用 · AGPL-3.0 开源 · macOS · Linux</sub>

[EN](../README.md) | [KO](./README.ko.md)

</div>

<img src="../docs-site/public/screenshots/board.png" alt="任务卡片分布在 Todo 到 Done 五列中的 KanVibe 看板" width="100%">

---

## 安装

```bash
# macOS
brew install --cask rookedsysc/kanvibe/kanvibe

# Linux (Debian·Ubuntu)：Releases 中的 .deb
sudo apt install ./kanvibe_<version>_amd64.deb
```

其他 Linux 发行版请解压 [Releases](https://github.com/rookedsysc/kanvibe/releases) 中的 `tar.gz` 并运行 `bin/kanvibe`。

---

<sub>01 · BOARD</sub>

## 一个任务，一张卡片，一个分支。

输入分支名创建卡片后，KanVibe 会创建 git worktree，并以所选会话类型打开终端。代理工作期间，卡片会根据代理 hook 自动在列之间移动。

| | |
| --- | --- |
| **列** | 待办 · 进行中 · 等待中 · 审核中 · 已完成 |
| **卡片** | 项目、分支、会话类型、运行中的代理、PR、优先级 |
| **状态** | Claude Code、Codex、Gemini CLI、OpenCode 的 hook 会把卡片移到 进行中、等待中、审核中 |
| **机器** | 本地项目与 SSH 主机上的项目在同一块看板上 |

---

<sub>02 · TASK LIST + TERMINAL</sub>

## 左边是任务列表，右边是终端。

无需回到看板即可切换到下一个任务。在左侧列表中选择任务，右侧终端就会切换到该任务的会话。

[![左侧为任务列表，右侧为所选任务终端的界面](../docs-site/public/videos/worktree-view-arrow-keys.jpg)](../docs-site/public/videos/worktree-view-arrow-keys.mp4)

<sub>点击图片播放视频</sub>

| | |
| --- | --- |
| **切换** | 用 ↑ ↓ 选择任务，Enter 聚焦到终端 |
| **搜索** | 快速搜索可找到包括已完成在内的任务并直接打开 |
| **详情** | 任务详情页的左侧边栏也有同样的列表 |

---

<sub>03 · NOTIFICATIONS</sub>

## 只看通知中心就够了。

在多个任务上运行代理，然后只看通知中心。等待回复或已完成的任务会以通知送达，打开通知就会在该任务的终端中直接打开发送通知的 pane。通知按钮和用量在看板和详情界面的顶部始终可见。

[![打开通知中心并按 Enter 跳转到发送通知的 Claude pane](../docs-site/public/videos/notification-open.jpg)](../docs-site/public/videos/notification-open.mp4)

<sub>点击图片播放视频</sub>

| | |
| --- | --- |
| **通知** | 项目和分支、机器（本机或 SSH 主机）、新状态、任务描述、代理的最后回复 |
| **跳转** | Enter 进入该任务的标签页和 pane，Shift+Enter 在新窗口打开。Space 只标记已读 |
| **徽章** | 未读数量显示在看板卡片和任务列表上 |
| **用量** | 顶部始终显示 Claude 和 Codex 的 5 小时用量，点击查看各账号详情 |

---

<sub>04 · TERMINAL FIRST</sub>

## 继续用你熟悉的终端复用器。

KanVibe 不另造一套终端。任务会话就是真实的 tmux、zellij 或 Herdr 会话，关闭应用后仍在运行。你也可以用平时的终端连接到同一个会话。

<table>
<tr>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-tmux.png" alt="把 tmux 会话分成两个 pane 的任务终端" width="100%"><h3>tmux</h3>

tmux window 与 KanVibe 标签页双向同步。在外部用 `tmux new-window` 打开的窗口也会出现在标签栏。

</td>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-zellij.png" alt="运行 zellij 会话的任务终端" width="100%"><h3>zellij</h3>

zellij 标签页就是 KanVibe 标签页，拆分的 pane 也原样显示。

</td>
<td width="33%" valign="top"><img src="../docs-site/public/screenshots/session-herdr.png" alt="显示 Herdr workspace 的任务终端" width="100%"><h3>Herdr</h3>

默认会话类型。每个任务创建一个 workspace，在其他终端运行 `herdr session attach kanvibe` 即可打开同一个 workspace。

</td>
</tr>
</table>

[![在 KanVibe 之外用 tmux new-window 创建的窗口出现在 KanVibe 标签栏中](../docs-site/public/videos/tmux-window-sync.jpg)](../docs-site/public/videos/tmux-window-sync.mp4)

<sub>点击图片播放视频</sub>

| | |
| --- | --- |
| **CLI** | 能在终端里运行的 CLI 都可以直接使用。Claude Code、Codex、Gemini CLI、OpenCode 会自动安装状态 hook |
| **plain** | 也可以选择不使用复用器、由 KanVibe 直接启动 shell 的 terminal 会话 |
| **SSH** | SSH 主机上的项目在该主机的会话中打开 |

---

<sub>05 · PANE CHAT</sub>

## 用聊天界面和终端里的 CLI 对话。

把 pane 中运行的 Claude Code、Codex、Gemini CLI、OpenCode 的对话显示为聊天界面，并向该 CLI 发送消息。终端保持原样，随时可以切回去。

[![在 pane 聊天中发送消息并收到回复的画面](../docs-site/public/videos/pane-chat-send.jpg)](../docs-site/public/videos/pane-chat-send.mp4)

<sub>点击图片播放视频</sub>

| | |
| --- | --- |
| **工具** | 命令执行与文件修改折叠为卡片，失败以红色标出 |
| **输入** | 附加图片和文件、选择模型、中断回复 |
| **new chat** | 无需终端即可打开 Claude、Codex 聊天标签页，并在卡片上批准写文件和执行命令 |

---

<sub>06 · KEYBOARD</sub>

## 一个快捷键，或命令面板里的一行。

快捷键能做的事都能在命令面板中找到，面板也会显示当前分配的按键。

<img src="../docs-site/public/screenshots/command-palette.png" alt="同时显示命令与已分配快捷键的命令面板" width="100%">

| | |
| --- | --- |
| <kbd>Mod</kbd> + <kbd>Alt</kbd> + <kbd>1…</kbd> | **任务 dock** 依次为概览、hook 状态、终端、聊天、变更。PR 用 open pr 打开。 |
| <kbd>Mod</kbd> + <kbd>1…</kbd> | **切换终端标签页** 标签页和 pane 的名称可用面板中的 rename 命令修改。 |
| <kbd>h</kbd> + <kbd>j</kbd> + <kbd>k</kbd> + <kbd>l</kbd> | **Vim 风格看板** 用 / 查找，用 :move progress 移动。 |

<sub>Mod 在 macOS 上是 Cmd，在 Linux 上是 Ctrl。</sub>

---

<sub>07 · MOBILE · IOS · ANDROID</sub>

## 离开座位，终端照样在手。

> App Store 与 Google Play 上架准备中

在手机上查看看板，并直接向电脑上运行的任务终端和聊天输入。仓库和进程都留在电脑上。上架之前，请从源码构建应用并配对。

<table>
<tr>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-board.png" alt="手机上的 KanVibe 任务看板"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-terminal.png" alt="在手机上打开的任务终端"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-chat.png" alt="在手机上打开的 pane 聊天"></td>
<td width="25%"><img src="../docs-site/public/screenshots/mobile-notifications.png" alt="手机上的 KanVibe 通知列表"></td>
</tr>
</table>

1. 在 `mobile/` 文件夹中构建 Flutter 应用。
2. 在桌面端设置的移动端连接中查看电脑地址、端口和一次性代码并输入。
3. 手机通过同一网络或 Tailscale 访问到电脑后即可连接。

[移动端构建与配对指南](https://kanvibe.rookedsysc.com/zh/mobile)

---

<sub>08 · ELECTRON → RUST</sub>

## 从 Electron 重写为 Rust。

桌面应用已从 Electron 与 TypeScript 迁移为 Rust + GPUI 原生应用。两个应用使用相同的数据、相同的窗口尺寸，在同一台机器上交替运行测量。

| | Electron | Rust | |
| --- | --- | --- | --- |
| 终端按键 → 屏幕回显 | 33.1 ms | 19.8 ms | **快 1.7 倍** |
| 运行时内存（全部进程 PSS） | 339.1 MiB | 222.5 MiB | **少 34%** |
| 空闲 60 秒的 CPU（单核） | 1.091% | 0.225% | **少 4.8 倍** |

也有变慢的项目。从启动到首次绘制看板由 751ms 变为 931ms，在看板按键到画面更新由 15.9ms 变为 19.8ms，这两项 Electron 更快。数据测于无 GPU 的 Linux 虚拟机。

[测量方法与完整结果](https://kanvibe.rookedsysc.com/zh/performance)

---

<sub>09 · COMPARE</sub>

## 与 Paseo、Orca、cmux、Vibe Kanban 并列对比。

把 KanVibe 能做和暂时做不到的放在同一张表里。如果想在终端里完成所有工作，KanVibe 更合适；如果需要内置浏览器或语音输入，其他工具可能更合适。

| 项目 | KanVibe | Paseo | Orca | cmux | Vibe Kanban |
| --- | --- | --- | --- | --- | --- |
| 桌面系统 | macOS · Linux。不支持 Windows | macOS · Windows · Linux | macOS · Windows · Linux | 仅 macOS | macOS · Windows · Linux。用 `npx vibe-kanban` 启动并在浏览器中使用（也有 `--desktop` 应用） |
| 移动应用 | iOS · Android。上架准备中，目前需从源码构建 | App Store · Play Store | App Store · Google Play | iOS TestFlight 测试版（付费方案），无 Android | 无。手机浏览器访问需要自托管服务器和 relay |
| 看板 | 有。五列，可手动移动或由代理 hook 移动 | 无。侧边栏按代理状态自动分组 | 实验性 Agent Dashboard（不再向新用户提供），GitHub、Linear issue 列表 | 无。竖向标签侧边栏 | 有。但 2026 年 4 月托管云关闭后，issue 看板需要自托管服务器 |
| 每个任务一个 git worktree | 有。输入分支名即创建 | 可选（新 worktree、已有 worktree 或项目目录） | 有。一个工作区对应一个 worktree | 非内置。通过自定义命令配置 | 有。每个工作区创建分支和 worktree |
| tmux | 创建并连接会话。window 与标签页双向同步 | 无（自带 PTY） | 自带终端。仅跟踪在其中启动的 tmux 内的代理状态 | 创建并连接会话。远程 tmux 为测试版 | 无（内置终端） |
| zellij | 创建并连接会话。标签页同步 | 无 | 无 | 创建并连接会话 | 无 |
| Herdr | 默认会话类型。每个任务一个 workspace | 无 | 无 | 仓库中有重新连接终端内 Herdr 的代码（发布说明中未提及） | 无 |
| 聊天界面 | 把 pane 中运行的 CLI 对话显示为聊天（4 种），另有无需终端的 new chat（Claude、Codex） | Paseo 通过 SDK、app-server、ACP 直接运行代理 | 直接通信聊天（20 种）与终端代理对话视图 | 测试版，默认关闭 | Vibe Kanban 直接运行代理并以聊天形式显示对话 |
| 内置浏览器 | 无 | 有 | 有 | 有 | 有（桌面与移动尺寸、inspect、devtools） |
| 外部触发 | 无。可用 `.kanvibe/task.sh` 从脚本创建任务 | Paseo Hub：GitHub、Linear、Slack、Discord、定时、webhook | Orca Bots：Slack、GitHub、Linear、webhook、定时 | 基于应用内事件的规则。无外部服务触发 | 无。GitHub、Azure Repos 集成用于创建 PR |
| 技术 | Rust + GPUI | Electron + Expo | Electron | Swift + AppKit（libghostty） | Rust + React（浏览器、Tauri 桌面） |
| 许可证 · 价格 | AGPL-3.0，免费 | Apache-2.0，应用免费 · Hub 付费方案 | MIT，免费 | GPL-3.0（应用）· BUSL-1.1（服务端），免费 + 付费方案 | Apache-2.0，免费。开发公司于 2026 年 4 月宣布关闭，由社区维护 |

**KanVibe 暂时做不到的**

- 不支持 Windows
- 移动应用尚未上架（准备中）
- 没有网页客户端、内置浏览器和语音输入
- 没有 Slack、Linear、GitHub、定时触发
- pane 聊天与状态 hook 仅支持 Claude Code、Codex、Gemini CLI、OpenCode
- 仅当 KanVibe 准确找到 pane 中的 CLI 进程时，zellij pane 聊天输入才会启用

[各项说明与出处](https://kanvibe.rookedsysc.com/zh/compare)

---

<a id="open-source"></a>

<sub>10 · OPEN SOURCE</sub>

## 欢迎参与贡献。

KanVibe 是 AGPL-3.0 开源项目。欢迎报告 bug、修改文档、翻译、提出功能建议和提交代码。第一次参与的话，挑一个 issue 并发起 pull request 即可。

1. fork 仓库，用 `cargo run -p kanvibe-app` 启动应用。
2. 修改后通过 `cargo fmt`、`cargo clippy`、`cargo nextest`。
3. 附上改动界面的截图发起 pull request。移动端界面有变化时，同时更新移动端。

[阅读贡献指南](./CONTRIBUTING.zh.md) · [查看未关闭的 issue](https://github.com/rookedsysc/kanvibe/issues)

**赞助**: 也可以请一杯咖啡来支持这个项目。 [Buy Me a Coffee](https://buymeacoffee.com/rookedsysc)

---

## 项目统计

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart-monthly.svg" alt="KanVibe 下载趋势（按月）" width="100%">

下载量，全部历史的按月趋势。每日统计 GitHub Release 文件的下载次数并更新。

<details>
<summary>最近 30 天</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart.svg" alt="KanVibe 下载趋势（最近 30 天）" width="100%">

</details>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart-monthly.svg" alt="KanVibe GitHub star 数量趋势（按月）" width="100%">

GitHub star 数量，全部历史的按月趋势。

<details>
<summary>最近 30 天</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart.svg" alt="KanVibe GitHub star 数量趋势（最近 30 天）" width="100%">

</details>

---

## 许可证

[AGPL-3.0](../LICENSE)

---

## Inspired By

- [workmux](https://github.com/raine/workmux) — tmux workspace manager
- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board
