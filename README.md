<!-- docs-site/scripts/generate-readme.mjs가 만든 파일입니다. 직접 고치지 말고 docs-site 홈 문구를 고친 뒤 다시 실행하세요. -->

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./public/branding/kanvibe-logo-light.png">
  <img src="./public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

<sub>TERMINAL-FIRST KANBAN FOR AI CODING AGENTS</sub>

# Keep your terminal.<br>Put the work on a board.

KanVibe puts a Kanban board on top of your tmux, zellij, or Herdr sessions. Each task gets its own branch, git worktree, and terminal session, and CLIs such as Claude Code and Codex keep running in the terminal you already use. It is a light native Rust app, and the keyboard takes you from the board to the terminal.

[Install](#install) · [Docs](https://kanvibe.rookedsysc.com/en) · [Contributing](#open-source)

<sub>Native Rust + GPUI app · AGPL-3.0 open source · macOS · Linux</sub>

[KO](./docs/README.ko.md) | [ZH](./docs/README.zh.md)

</div>

<img src="./docs-site/public/screenshots/board.png" alt="KanVibe Kanban board with task cards in five columns from Todo to Done" width="100%">

---

## Install

```bash
# macOS
brew install --cask rookedsysc/kanvibe/kanvibe

# Linux (Debian/Ubuntu): the .deb from Releases
sudo apt install ./kanvibe_<version>_amd64.deb
```

On other Linux distributions, extract the `tar.gz` from [Releases](https://github.com/rookedsysc/kanvibe/releases) and run `bin/kanvibe`.

---

<sub>01 · BOARD</sub>

## One task, one card, one branch.

Create a card with a branch name and KanVibe creates the git worktree and opens a terminal with the session type you chose. While an agent works, the card moves between columns on its own, driven by the agent hooks.

| | |
| --- | --- |
| **Columns** | Todo · Progress · Pending · Review · Done |
| **Card** | Project, branch, session type, running agents, PR, priority |
| **Status** | Hooks for Claude Code, Codex, Gemini CLI, and OpenCode move the card to Progress, Pending, and Review |
| **Machines** | Local projects and projects on SSH hosts on the same board |

---

<sub>02 · TASK LIST + TERMINAL</sub>

## Task list on the left, terminal on the right.

Move to the next task without going back to the board. Pick a task in the list on the left and the terminal on the right switches to that task session.

[![Task list on the left and the terminal of the selected task on the right](./docs-site/public/videos/worktree-view-arrow-keys.jpg)](./docs-site/public/videos/worktree-view-arrow-keys.mp4)

<sub>Click the image to play the video</sub>

| | |
| --- | --- |
| **Move** | ↑ ↓ picks a task, Enter focuses its terminal |
| **Search** | Quick search finds any task, including finished ones, and opens it |
| **Detail** | The task detail screen keeps the same list in its left sidebar |

---

<sub>03 · NOTIFICATIONS</sub>

## Just watch the notification center.

Run agents on several tasks and keep an eye on the notification center. Tasks that are waiting for you or done show up there, and opening one takes you straight to the pane that sent it, in that task's terminal. The notification button and usage sit at the top of both the board and the detail view.

[![Opening the notification center and pressing Enter to go to the Claude pane that sent the notification](./docs-site/public/videos/notification-open.jpg)](./docs-site/public/videos/notification-open.mp4)

<sub>Click the image to play the video</sub>

| | |
| --- | --- |
| **Notification** | Project and branch, machine (local or SSH host), new status, task description, and the agent's last answer |
| **Open** | Enter goes to that task's tab and pane, Shift+Enter opens a new window. Space only marks it read |
| **Badges** | Unread counts appear on Kanban cards and in the task list |
| **Usage** | Claude and Codex 5-hour usage is always at the top; click it for per-account details |

---

<sub>04 · TERMINAL FIRST</sub>

## Keep the multiplexer you already use.

KanVibe does not build a terminal world of its own. Task sessions are real tmux, zellij, or Herdr sessions, and they keep running after you close the app. You can attach to the same session from any terminal.

<table>
<tr>
<td width="33%" valign="top"><img src="./docs-site/public/screenshots/session-tmux.png" alt="Task terminal with a tmux session split into two panes" width="100%"><h3>tmux</h3>

tmux windows and KanVibe tabs stay in sync both ways. A window opened outside with `tmux new-window` shows up in the tab bar.

</td>
<td width="33%" valign="top"><img src="./docs-site/public/screenshots/session-zellij.png" alt="Task terminal running a zellij session" width="100%"><h3>zellij</h3>

zellij tabs become KanVibe tabs, and split panes show as they are.

</td>
<td width="33%" valign="top"><img src="./docs-site/public/screenshots/session-herdr.png" alt="Task terminal showing a Herdr workspace" width="100%"><h3>Herdr</h3>

The default session type. Each task gets a workspace, and `herdr session attach kanvibe` opens the same workspace from another terminal.

</td>
</tr>
</table>

[![A window created outside KanVibe with tmux new-window appearing in the KanVibe tab bar](./docs-site/public/videos/tmux-window-sync.jpg)](./docs-site/public/videos/tmux-window-sync.mp4)

<sub>Click the image to play the video</sub>

| | |
| --- | --- |
| **CLI** | Any CLI that runs in a terminal works as is. Status hooks install automatically for Claude Code, Codex, Gemini CLI, and OpenCode |
| **plain** | A terminal session, where KanVibe starts the shell itself without a multiplexer, is also available |
| **SSH** | Projects on an SSH host open in sessions on that host |

---

<sub>05 · PANE CHAT</sub>

## Chat with the CLI inside your terminal.

Read the conversation of a Claude Code, Codex, Gemini CLI, or OpenCode CLI running in a pane as a chat, and send it messages. The terminal stays where it is, so you can switch back at any time.

[![Sending a message in pane chat and receiving the reply](./docs-site/public/videos/pane-chat-send.jpg)](./docs-site/public/videos/pane-chat-send.mp4)

<sub>Click the image to play the video</sub>

| | |
| --- | --- |
| **Tools** | Commands and file edits fold into cards, and failures are marked in red |
| **Input** | Photo and file attachments, model selection, stop |
| **new chat** | Open a Claude or Codex chat tab without a terminal and approve file writes and commands on cards |

---

<sub>06 · KEYBOARD</sub>

## One shortcut, or one line in the palette.

Everything a shortcut does is also in the command palette, and the palette shows the keys assigned right now.

<img src="./docs-site/public/screenshots/command-palette.png" alt="Command palette listing commands with their assigned shortcuts" width="100%">

| | |
| --- | --- |
| <kbd>Mod</kbd> + <kbd>Alt</kbd> + <kbd>1…</kbd> | **Task dock** Overview, hook status, terminal, chat. PR is fifth when the task has one. |
| <kbd>Mod</kbd> + <kbd>1…</kbd> | **Terminal tabs** Rename tabs and panes with the rename commands in the palette. |
| <kbd>h</kbd> + <kbd>j</kbd> + <kbd>k</kbd> + <kbd>l</kbd> | **Vim-style board** Find with /, move with :move progress. |

<sub>Mod is Cmd on macOS and Ctrl on Linux.</sub>

---

<sub>07 · MOBILE · IOS · ANDROID</sub>

## Step away, keep the same terminal.

> App Store and Google Play release in preparation

See the board on your phone and type into the task terminals and chats that run on your computer. Repositories and processes stay on the computer. Until the store release, build the app from source and pair it.

<table>
<tr>
<td width="25%"><img src="./docs-site/public/screenshots/mobile-board.png" alt="KanVibe task board on a phone"></td>
<td width="25%"><img src="./docs-site/public/screenshots/mobile-terminal.png" alt="Task terminal opened on a phone"></td>
<td width="25%"><img src="./docs-site/public/screenshots/mobile-chat.png" alt="Pane chat opened on a phone"></td>
<td width="25%"><img src="./docs-site/public/screenshots/mobile-notifications.png" alt="KanVibe notifications on a phone"></td>
</tr>
</table>

1. Build the Flutter app in the `mobile/` folder.
2. Enter the computer address, port, and one-time code from Mobile connection in the desktop settings.
3. It connects once the phone reaches the computer on the same network or over Tailscale.

[Mobile build and pairing guide](https://kanvibe.rookedsysc.com/en/mobile)

---

<sub>08 · ELECTRON → RUST</sub>

## Rewritten from Electron to Rust.

We moved the desktop app from Electron and TypeScript to a native Rust and GPUI app. Both apps ran in turns with the same data, the same window size, and the same machine.

| | Electron | Rust | |
| --- | --- | --- | --- |
| Terminal key press → echo on screen | 33.1 ms | 19.8 ms | **1.7× faster** |
| Memory while running (PSS, all processes) | 339.1 MiB | 222.5 MiB | **34% less** |
| Idle CPU over 60 s (one core) | 1.091% | 0.225% | **4.8× less** |

Some things got slower. From launch to the first board paint went from 751 ms to 931 ms, and a key press on the board to the next paint from 15.9 ms to 19.8 ms; Electron was faster there. Measured on a Linux VM without a GPU.

[Method and full results](https://kanvibe.rookedsysc.com/en/performance)

---

<sub>09 · COMPARE</sub>

## Next to Paseo, Orca, cmux, and Vibe Kanban.

What KanVibe does and what it does not do yet, in one table. If you want to do all your work from the terminal, KanVibe fits. If you need a built-in browser or voice input, another tool may fit better.

| Item | KanVibe | Paseo | Orca | cmux | Vibe Kanban |
| --- | --- | --- | --- | --- | --- |
| Desktop OS | macOS · Linux. No Windows | macOS · Windows · Linux | macOS · Windows · Linux | macOS only | macOS · Windows · Linux. Run with `npx vibe-kanban` and use it in the browser (a `--desktop` app also exists) |
| Mobile app | iOS · Android. Store release in preparation, build from source for now | App Store · Play Store | App Store · Google Play | iOS TestFlight beta (paid plans), no Android | No. Phone browser access needs a self-hosted server and relay |
| Kanban board | Yes. Five columns, moved by you or by agent hooks | No. The sidebar groups workspaces by agent status automatically | Experimental Agent Dashboard (not offered to new users), GitHub and Linear issue lists | No. Vertical tab sidebar | Yes, but since the hosted cloud shut down in April 2026 the issue board needs a self-hosted server |
| git worktree per task | Yes. Created from the branch name | Optional (new worktree, existing worktree, or project folder) | Yes. One workspace is one worktree | Not built in. Set up with custom commands | Yes. Each workspace gets a branch and worktree |
| tmux | Creates and attaches sessions. Windows and tabs sync both ways | No (own PTY) | Own terminal. Only tracks agent status inside tmux you start there | Creates and attaches sessions. Remote tmux in beta | No (built-in terminal) |
| zellij | Creates and attaches sessions. Tabs sync | No | No | Creates and attaches sessions | No |
| Herdr | Default session type. One workspace per task | No | No | Code to reattach to Herdr inside its terminal is in the repository (not in the release notes) | No |
| Chat view | Chat over the CLI running in a pane (4 CLIs), plus terminal-free new chat (Claude, Codex) | Paseo runs agents itself through SDKs, app-server, and ACP | Structured chat (20 agents) and a transcript view over terminal agents | Beta, off by default | Vibe Kanban runs the agent itself and shows the conversation as chat |
| Built-in browser | No | Yes | Yes | Yes | Yes (desktop and mobile sizes, inspect, devtools) |
| External triggers | No. Create tasks from scripts with `.kanvibe/task.sh` | Paseo Hub: GitHub, Linear, Slack, Discord, schedules, webhooks | Orca Bots: Slack, GitHub, Linear, webhooks, schedules | Rules on in-app events. No external service triggers | No. GitHub and Azure Repos integrations create pull requests |
| Stack | Rust + GPUI | Electron + Expo | Electron | Swift + AppKit (libghostty) | Rust + React (browser, Tauri desktop) |
| License · price | AGPL-3.0, free | Apache-2.0, free app · paid Hub plan | MIT, free | GPL-3.0 (app) · BUSL-1.1 (server), free + paid plans | Apache-2.0, free. The company behind it announced its shutdown in April 2026; the community maintains it |

**What KanVibe does not do yet**

- No Windows support
- Mobile apps not yet in the stores (release in preparation)
- No web client, built-in browser, or voice input
- No Slack, Linear, GitHub, or schedule triggers
- Pane chat and status hooks cover only Claude Code, Codex, Gemini CLI, and OpenCode
- zellij pane chat input turns on only when KanVibe finds the exact CLI process in that pane

[Details and sources for each row](https://kanvibe.rookedsysc.com/en/compare)

---

<a id="open-source"></a>

<sub>10 · OPEN SOURCE</sub>

## Contributions welcome.

KanVibe is AGPL-3.0 open source. Bug reports, doc fixes, translations, feature ideas, and code are all welcome. If this is your first time, pick an issue and open a pull request.

1. Fork the repository and start the app with `cargo run -p kanvibe-app`.
2. After your change, pass `cargo fmt`, `cargo clippy`, and `cargo nextest`.
3. Open a pull request with screenshots of the changed screens. If a mobile screen changes, update the mobile app too.

[Read the contributing guide](./CONTRIBUTING.md) · [See open issues](https://github.com/rookedsysc/kanvibe/issues)

**Sponsor**: You can also back the project with a coffee instead of code. [Buy Me a Coffee](https://buymeacoffee.com/rookedsysc)

---

## Project stats

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart-monthly.svg" alt="KanVibe download trend (monthly)" width="100%">

Downloads, all-time monthly trend. Updated daily from GitHub Release asset download counts.

<details>
<summary>Last 30 days</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/downloads-chart.svg" alt="KanVibe download trend (last 30 days)" width="100%">

</details>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart-monthly.svg" alt="KanVibe GitHub star trend (monthly)" width="100%">

GitHub stars, all-time monthly trend.

<details>
<summary>Last 30 days</summary>

<img src="https://raw.githubusercontent.com/rookedsysc/kanvibe/main/docs/images/readme/star-history-chart.svg" alt="KanVibe GitHub star trend (last 30 days)" width="100%">

</details>

---

## License

[AGPL-3.0](./LICENSE)

---

## Inspired By

- [workmux](https://github.com/raine/workmux) — tmux workspace manager
- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board
