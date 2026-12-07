<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./public/branding/kanvibe-logo-light.png">
  <img src="./public/branding/kanvibe-logo.png" alt="KanVibe" width="320" height="87">
</picture>

# KanVibe

**Your AI coding work, on one board. Keep it moving from your phone.**

KanVibe is a keyboard-first macOS Kanban workspace for AI coding agents. Run Claude Code, Codex, Gemini CLI, and OpenCode in task workspaces that keep each branch, git worktree, and terminal together. See progress on one Kanban board, then open the same running terminal from your phone or tablet to read output and send the next command.

**[Install Desktop](https://kanvibe.rookedsysc.com/en/installation)** → [Pair your phone](https://kanvibe.rookedsysc.com/en/mobile) · [Documentation](https://kanvibe.rookedsysc.com/en)

[KO](./docs/README.ko.md) | [ZH](./docs/README.zh.md)

</div>

<table>
  <tr>
    <td width="77%" valign="top">
      <img src="./docs/images/readme/kanvibe-main.png" alt="Desktop: see every task and its status" width="100%">
      <br><strong>Desktop: see every task and its status</strong>
    </td>
    <td width="23%" valign="top">
      <img src="./docs-site/public/screenshots/mobile-board.png" alt="Mobile: keep the board with you" width="100%">
      <br><strong>Mobile: keep the board with you</strong>
    </td>
  </tr>
</table>

<p align="center">
  <a href="https://www.youtube.com/watch?v=8JTrvd3T_Z0">
    <img src="https://img.youtube.com/vi/8JTrvd3T_Z0/maxresdefault.jpg" alt="Watch the KanVibe Desktop demo on YouTube" width="640">
  </a>
  <br><strong>Watch the Desktop demo on YouTube</strong>
</p>

## Get Started

Install the macOS desktop app from the KanVibe Homebrew tap:

```bash
brew install --cask rookedsysc/kanvibe/kanvibe
open -a KanVibe
```

**Mobile (iOS / Android):** build the Flutter app from source, then pair it under **Desktop Settings → Mobile Connection** using the PC address, port, and one-time code. Keep KanVibe running on the PC. The phone must reach that address over your local network or a network such as Tailscale. Mobile is an early preview with Korean interface labels for now. [Connection, usage, and notification guide](https://kanvibe.rookedsysc.com/en/mobile).

**Mobile terminal compatibility:** `herdr`, `tmux`, `zellij`, and `terminal` sessions are all supported. Herdr sessions keep their original grid and are read by scrolling.

### Development and QA databases

Each runtime uses a separate SQLite database and a separate hook server port, so they can run at the same time. The mobile TLS port is always the hook port + 10.

| Run | Data directory | Lifetime | Hook / mobile TLS port |
| --- | --- | --- | --- |
| Installed KanVibe (packaged build) | `<appData>/KanVibe` | Persistent; production data stays in place | `9736` / `9746` |
| `cargo run -p kanvibe-app` (debug build) | `<appData>/kanvibe-dev` | Keeps development data across restarts and worktrees by default | `19736` / `19746` |
| `cargo run -p kanvibe-app -- --data-source=application` | `<appData>/kanvibe-dev` | Replaces development data with the installed application's DB on this launch | `19736` / `19746` |
| `cargo run --profile release-dev -p kanvibe-app -- --data-source=application` | `<appData>/kanvibe-dev` | Same as above, with release optimizations | `19736` / `19746` |
| `cargo run --release -p kanvibe-app` (release build from source) | `<appData>/kanvibe-qa` | Persistent across restarts, builds, and worktrees | `29736` / `29746` |
| Installed KanVibe with `--qa` | `<appData>/kanvibe-qa` | Same persistent manual QA database | `29736` / `29746` |
| Automated QA (`kanvibe --qa-harness --data-dir <dir> ...`) | The run's explicit `--data-dir` | Isolated per run | Only with `--kanvibe-hook-port=<port>` |
| Contract replay (`kanvibe-server-qa serve`) | The run's `--data-dir` | Isolated per run | The run's `--hook-port` |
| `cargo nextest run` | Separate temporary test directories | Isolated from application data | — |

Only the binary built by `packaging/linux/build-linux.sh` or `packaging/macos/build-macos.sh` counts as installed KanVibe: those scripts compile `kanvibe-app` with the `packaged` cargo feature. A release build without that feature, such as `cargo build --release`, runs as manual QA, so it never opens the installed app's database or port `9736`.

A launcher that must pick the port itself passes `--kanvibe-hook-port=<port>` to `kanvibe`. Automated QA starts the hook server only when that switch is given.

`<appData>` is `~/Library/Application Support` on macOS and `$XDG_CONFIG_HOME` (default `~/.config`) on Linux. The database filename is `kanvibe.db` in each directory. Development defaults to `--data-source=existing`: `cargo run -p kanvibe-app` keeps the existing development database without importing application data. A new development database starts empty; the schema and migrations are applied on startup. To import application data explicitly, run `cargo run -p kanvibe-app -- --data-source=application`. This replaces the development database with every table from `<appData>/KanVibe/kanvibe.db`, including projects, tasks, app settings, and committed WAL data from a running application. Development changes affect the copy. Subsequent launches without the option keep those changes. Close an existing development instance before restarting.

To try your real data at the speed of the installed app, run `cargo run --profile release-dev -p kanvibe-app -- --data-source=application`. The `release-dev` profile in `Cargo.toml` inherits `release` but turns on `debug-assertions` for workspace crates only, so the app still runs as a development build and copies the installed application's DB. `--release` alone runs as manual QA and ignores `--data-source`. The profile builds into `target/release-dev`.

For a different installation data directory, use `cargo run -p kanvibe-app -- --data-source=application --application-data-dir="/path/to/application-data"`. In application mode, an absent default application DB produces a warning and keeps the existing development DB; an invalid explicit source or corrupt source DB stops startup. Shared source/target paths or DB links stop startup in both modes. Copying uses SQLite's [Online Backup API](https://www.sqlite.org/backup.html). Repository/worktree paths still point to the same files on disk; this option copies the SQLite data, not repositories, running terminals, or OS credentials.

Manual QA reuses its own database and applies the existing schema migrations, so QA can test upgrades against previously created data. Rebuild with `cargo build --release -p kanvibe-app` before launching `target/release/kanvibe` when testing a new source version.

To test an installed build with the persistent QA database, run `open -na KanVibe --args --qa` on macOS or `kanvibe --qa` on Linux. Close an existing manual QA instance first so both do not use the same QA database concurrently.

`--data-dir <dir>` overrides the desktop data directory; use a distinct directory for each environment. Add `--data-source=application` explicitly to refresh that development directory from application data. Automated QA (`--qa-harness`) always keeps its fixture and never copies application data.

## From your desk to your phone

1. **See what needs attention.** Agent hooks update the board as work moves through progress, waiting, and review.
2. **Work in context.** Open a task’s terminal alongside its branch, worktree, chat history, and PR actions. Use shortcuts to move between tasks without hunting through terminal tabs.
3. **Keep work moving from Mobile.** Check the board, open the running terminal, enter a follow-up, or switch to another paired PC.

<p align="center">
  <img src="./docs-site/public/screenshots/mobile-terminal.png" alt="Read output and type into the same task terminal" width="240">
  <br><strong>Read output and type into the same task terminal</strong>
</p>

<details>
<summary>Keyboard workflows and screenshots</summary>

## Key Workflows

### 1. Quick Task Search

Open task search from anywhere and filter by project or branch name. In Worktree view, selecting a result keeps the split view open, selects and scrolls to the task on the left, and shows its terminal on the right. In Kanban view, selecting a result opens task detail as before.

<img src="./docs/images/readme/kanvibe-search-shortcut.png" alt="Quick task search shortcut" width="100%">

### 2. Task Detail Shortcuts

Use numbered dock shortcuts on a task detail page to open task metadata, hook status, AI chat history, and PR actions before the keystroke reaches the embedded terminal.

Use the terminal header chat icon or `Mod+Shift+J` (`Command` on macOS, `Control` elsewhere) to switch the focused pane between terminal and chat. The shortcut can be reassigned in Settings. Each pane retains its own mode and draft; other split panes and terminal tabs remain available. The existing AI chat dock icon opens history directly. AI chat controls the CLI in the focused desktop pane or selected mobile pane and provides a composer, interrupt, the CLI's native model picker, and confirmation controls. History opens separately and shares the message design. Claude/Codex transcripts are matched to the running process through hook session identity or an exact open file; unavailable mappings show the current CLI screen. Prompt delivery requires a verified empty CLI input line.

Claude and Codex chat composers support photos and files, including image-only messages. Choose attachments, paste an image, or drop files into the composer; review thumbnails and remove or retry individual uploads before sending. Mobile also provides photo/file selection and supported native image-paste/drop actions. Each message accepts up to 10 attachments of 10 MiB each. PNG, JPEG, GIF, and WebP are supported as images. Drafts and pending attachments stay with their pane, and failed sends preserve them.

Use the skill button to search installed skills, or type `$`, `/`, or `@` for skill, command, and worktree-file suggestions. Arrow keys and Enter/Tab select a suggestion; Escape closes the list. The inserted syntax matches the current CLI. Conversation history preserves image-only messages and loads images through the connected desktop, including after the CLI has stopped. Deleted or unavailable files show a retry state. Uploaded files remain on the CLI host for its use; removing an unsent attachment deletes only that staged upload.

The desktop implementation lives in `crates/kanvibe-app/src/views/task_detail/pane_chat/` (view and composer) and `crates/kanvibe-terminal/src/pane_chat/` (service), with wire types in `crates/kanvibe-domain/src/pane_chat.rs`. Mobile uses `features/pane_chat` and authenticated `/api/mobile/tasks/:taskId/pane-chat` endpoints. Local terminal, tmux, and Herdr input are supported. Zellij prompt controls stay disabled without an exact process identity; automatic desktop targeting of remote tmux sessions is not yet supported.

Close Herdr's own dialogs before switching to chat. Herdr pane placement uses the attached client's negotiated workspace size and tab bar configuration; an unrecognized configuration or stale size keeps the original terminal visible.

<img src="./docs/images/readme/kanvibe-detail-shortcut.png" alt="Task detail shortcut panel" width="100%">

### 3. Project Filter

Narrow the board to the active projects you care about, with keyboard navigation for switching between repositories quickly.

<img src="./docs/images/readme/kanvibe-project-search-shortcut.png" alt="Project filter shortcut" width="100%">

### 4. Notifications

Open the notification panel to review AI agent status changes, background sync results, and task events, then jump to the related task.

<img src="./docs/images/readme/kanvibe-notification-shortcut.png" alt="Notification shortcut panel" width="100%">

### 5. Quick Task Actions

Create follow-up branch TODOs directly from the highlighted search result, preserving project and branch context for the next piece of work.

<img src="./docs/images/readme/kanvibe-quick-action-shortcut.png" alt="Quick task action shortcut" width="100%">

### 6. Vim-Style Board Controls

Turn on Vim-style board controls in **Settings → Keyboard**, then move across task cards with `h/j/k/l`, find visible task text with `/`, open the new-task modal with `n`, move statuses with `:move progress`, and delete a focused task with `dd`.

<video src="./docs/images/readme/kanvibe-vim-controls.mp4" poster="./docs/images/readme/kanvibe-vim-controls.png" controls muted playsinline width="100%"></video>

[Open the Vim controls demo video](./docs/images/readme/kanvibe-vim-controls.mp4)

### 7. Live AI Session Tracking

See which AI agents are running on which task, and how many, straight from the board, then jump into the terminal that owns one. Focus or hover a card and hold for a moment to open the session panel; it lists each running session with what it is doing and the subtasks branching off it right now. Clicking a session switches to the tmux window or Herdr tab that session is attached to and moves input focus to the terminal.

<img src="./docs/images/readme/kanvibe-live-sessions-board.png" alt="Board card showing a running claude session with two subtasks" width="100%">

The same panel opens from the task detail dock, so you can keep watching subtasks while you work in the terminal.

<img src="./docs/images/readme/kanvibe-live-sessions-panel.png" alt="Task detail live session panel with running claude session" width="100%">

</details>

## Prerequisites

| Dependency | Version | Required | Install |
|------------|---------|----------|---------|
| [git](https://git-scm.com/) | latest | Yes | `brew install git` |
| [tmux](https://github.com/tmux/tmux) | latest | For Mobile terminals (or Herdr, zellij) | `brew install tmux` |
| [gh](https://cli.github.com/) | latest | Yes | `brew install gh` (requires `gh auth login`) |
| [zellij](https://github.com/zellij-org/zellij) | latest | For Mobile terminals (or Herdr, tmux) | `brew install zellij` |
| [Herdr](https://herdr.dev/tui/docs/) | 0.9.5 verified | Default backend | In-app install prompt |

### Update or Remove

```bash
brew update
brew upgrade --cask kanvibe
```

```bash
brew uninstall --cask kanvibe
brew untap rookedsysc/kanvibe
```

---

## Usage Flow

### 1. Register a Project

Click the **magnifying-glass directory scan button** on the main board toolbar — it sits between the project filter and **+ New Task** — to open the project registry dialog. In the dialog, choose a local or remote git repository path and click **Scan & Register**; KanVibe then registers the repository, detects existing worktree branches, and installs supported agent hooks.

To stop managing a project, delete it from the registered-project list in the registry dialog. This removes only the SQLite project record and associated KanVibe task records; git branches, worktrees, and files on disk are kept.

### 2. Create Tasks

Add a TODO task from the Kanban board. When creating a task with a branch name, KanVibe automatically:
- Creates a **git worktree** for the branch
- Spawns a **Herdr tab**, **tmux window**, or **zellij tab** for the session
- Links the terminal session to the task

### 3. Work with the Kanban Board

Tasks are managed through 5 statuses: **TODO** → **PROGRESS** → **PENDING** → **REVIEW** → **DONE**

Change statuses via drag & drop, or let [AI Agent Hooks](#ai-agent-hooks---automatic-status-tracking) transition them automatically. Moving a task to **DONE** preserves its branch, worktree, and terminal session. Deleting the task triggers resource cleanup; the project root branch is protected.

### 4. Select Pane Layouts

Each task's terminal page supports multiple pane layouts:

| Layout | Description |
|--------|-------------|
| **Single** | One full-screen pane |
| **Horizontal 2** | Two panes side by side |
| **Vertical 2** | Two panes stacked |
| **Left + Right TB** | Left pane + right top/bottom split |
| **Left TB + Right** | Left top/bottom split + right pane |
| **Quad** | Four equal panes |

Each pane can run a custom command (e.g., `vim`, `htop`, `lazygit`, test runner, etc.). Configure layouts globally or per-project from the settings dialog.

---

## Features

### Real-Time Kanban Board
- 5-status task management (TODO / PROGRESS / PENDING / REVIEW / DONE)
- Drag & drop task ordering with project colors, priority markers, PR badges, and session labels
- Multi-project filtering with keyboard search for visible project and task text
- Done column pagination for long-running projects
- Real-time WebSocket updates across browser and desktop windows

### Worktree View

- Keep the task list on the left and the selected task's terminal on the right
- Read the same project icon, title, description, and badges as Kanban cards, without the outer card border; selection and keyboard focus have separate indicators
- Select a quick-search result in place, including DONE tasks and tasks hidden by the current filters
- Press and release `Cmd+Option` on macOS or `Ctrl+Alt` on Linux, without another key, to focus the selected task in the list. Use `↑ / ↓` to switch tasks in displayed order and `Enter` to focus the selected task's terminal

### Branch-Based Task Workspace
- Create branch TODOs that automatically prepare a git worktree and terminal session
- Use the board toolbar magnifying-glass scan dialog to register repositories and detect existing worktree branches as TODO tasks
- Open each task into a dedicated terminal workspace with task metadata, hook controls, chat, and PR actions in the side dock
- Keep resources when a task moves to DONE; delete the task to clean up its branch, worktree, and terminal session, with the project root branch protected
- Delete a project from the scan dialog without touching existing git branches, worktrees, or files on disk

### Terminal Sessions (tmux / zellij / Herdr)
- **tmux**, **zellij**, and **Herdr** are supported as terminal multiplexers
- Native in-app terminal (alacritty_terminal) attached to the task session
- SSH remote terminal support that reads `~/.ssh/config`
- [Performance benchmark](https://kanvibe.rookedsysc.com/en/performance): SSH burst input and paste timings, and pane chat connection latency
- Non-interactive remote SSH commands reuse an app-local ControlMaster socket pool under `~/.kanvibe`, with per-host concurrency capped at 4x available CPU cores
- Remote terminal attach executes tmux/zellij/Herdr directly over SSH; trusted X11 forwarding (`ssh -Y`) is requested only when local `DISPLAY`, remote `X11Forwarding`, and `xauth` are available
- Nerd Font rendering support

- **Herdr** is the default when no valid session preference is saved. Existing tmux, zellij, and terminal preferences are preserved; choose `terminal` to work without a multiplexer. New Herdr tasks share a persistent `kanvibe` server on each host, with one workspace per task listed under Spaces. Each task keeps its configured pane layout and startup commands; reopening it reuses its running shells. Existing independent named sessions remain connected until explicitly replaced.
- Select `herdr` when creating, branching, or connecting a task. If it is missing, KanVibe offers to run the [official installer](https://herdr.dev/tui/docs/install/) on the selected local or SSH host; cancelling leaves the task unchanged. The installer uses `~/.local/bin` without changing shell startup files.
- Herdr tabs support creating, selecting, renaming, closing, and reordering by stable IDs. Reordering stays within each task workspace. Selecting a Space or tab in one task window preserves other task windows. The last tab stays alive when KanVibe closes; deleting a shared task closes only its workspace and keeps other tasks running. Workspace IDs are stored beside the Herdr session so renaming a Space preserves its task connection.
- Herdr 0.9.5 is the verified version. Its first-run setup and personal configuration remain managed by Herdr. Tab reordering uses its [local socket API](https://herdr.dev/tui/docs/socket-api/); SSH hosts do not need Python or netcat for this operation.

#### Open the same Herdr Spaces in an external terminal

After opening a Herdr task in KanVibe, run this in a new Ghostty or other terminal on the same host:

```sh
herdr session attach kanvibe
```

This connects to KanVibe's shared Herdr session. Select the task's workspace under **Spaces** to continue working in its running shells. Spaces lists workspaces in the connected session only: a separate session named `kanvibe-dev` does not show the workspaces inside `kanvibe`, even if one of those workspaces is also named `kanvibe-dev`.

For an SSH task, connect to that task's SSH host first, then run the command there. Older tasks that still use independent named sessions need their original session name instead of `kanvibe`; run `herdr session list` on that host to find it.

### Live AI Session Tracking
- Board cards show a per-agent icon and count next to the tmux badge, so you can tell at a glance which agents are running on which task and how many
- Focus or hover a card to open a session panel that shows what each running session is doing, taken from its most recent AI response, along with the subtasks it is driving as branches hanging off the session; sweeping past cards does not open it
- Running sessions carry a moving progress bar that conveys progress through motion rather than a ratio, and holds still when the environment asks for reduced motion
- Task detail exposes the same panel through the live sessions dock item (`Mod+Alt+6` without a PR, `Mod+Alt+7` with one)
- Clicking a session switches to its tmux window or Herdr tab and moves input focus to the terminal
- Running state combines two signals: an agent attached to a tmux or Herdr pane counts as running even while it waits for input, and a session whose transcript was just updated counts as running even when no pane is visible
- Subtask counts are available for Claude Code and Codex, depend on version for OpenCode, and are not available for Gemini CLI
- Sessions outside tmux (zellij, plain terminal) are judged by transcript activity alone, so one waiting for input may appear idle

### Keyboard-First Controls
- Open quick task search by branch or project name from anywhere
- Filter projects, inspect notifications, and trigger task actions without leaving the board
- Use numbered detail shortcuts to switch task info, status/hooks, AI chat, PR, and other dock panels before keystrokes reach the terminal
- Create a branch TODO directly from quick search with the configured shortcut

### AI Usage and Accounts

- Read remaining Claude, Codex, and Gemini subscription usage from the task detail dock or `Cmd/Ctrl+0`
- Uses the sign-in each CLI already stored locally, so no extra API key is required
- Normalizes each provider's different window shapes (5-hour, 7-day, per-model) into one bar with reset times and plan tier
- Queries every registered account per provider and labels them when more than one is signed in
- Shows the last saved result immediately and refreshes above it, so the panel never opens blank after a restart
- Manage accounts under **Settings → AI accounts**: add an account per provider, sign in, sign in again, or remove one
- Adding an account creates its home and launches that CLI's own sign-in command in an in-app terminal, pointed at it
- An expired sign-in is refreshed by asking that CLI to do it; KanVibe never rewrites the credentials a CLI stores
- Account homes follow the sibling-directory convention (`~/.claude-work` and so on), so the same account works from a terminal by switching one environment variable
- Signed-out accounts stay listed so there is still somewhere to sign in again, and removing one deletes only the account home KanVibe created

### Mobile Companion (Flutter)

- View tasks by status on phones; tablets at 768dp and wider show Kanban columns. Filter projects and switch between saved PCs.
- Select multiple local and SSH desktops together with projects. Selecting desktops narrows the project filter to those desktops' projects and clears project selections from other desktops. Each whole row in the desktop list toggles its desktop. Filters use neutral checkmarks without selected accent colors. The desktop control lives in `crates/kanvibe-app/src/views/board/header_popovers.rs`; mobile uses the board feature's snapshot and per-connection filter controllers.
- Sync cleans registrations for deleted repository directories and task worktrees. Connection or permission failures preserve records; files, branches, and running sessions stay intact.
- Open the task’s existing tmux, Zellij, or plain terminal session. Each tab shows one pane on both phones and tablets; add a shell tab without returning to the PC.
- Read terminal output and type with the on-screen keyboard, including in SSH remote tasks. Create tasks, change status, inspect task details, and open the linked PR.
- tmux and plain terminals adapt their rows and columns to the mobile viewport. The PC’s shared terminal size changes while you view it and restores after you leave; Herdr and Zellij use scrolling instead.
- Pair using a 6-digit, single-use code that expires after five minutes. Save multiple PCs and remove each pairing separately.
- Read the selected PC’s notification inbox, mark items read, and jump to the related task. Foreground hook updates work over WebSocket; background push requires Firebase/APNs configuration and a desktop push relay.
- Mobile currently builds from source. The desktop must stay running and reachable over LAN or a network such as Tailscale. See the [Mobile guide](https://kanvibe.rookedsysc.com/en/mobile) and [build instructions](./mobile/README.md).

### Keyboard Shortcuts

| Shortcut | Scope | Action |
|----------|-------|--------|
| `Cmd/Ctrl+F` or `/` with Vim-style controls enabled | Board | Open page find for visible project/task text; press `Enter` for next and `Shift+Enter` for previous |
| `h / j / k / l` or `← / ↓ / ↑ / →` | Board task cards | Move focus left/down/up/right across visible task cards; if no task is focused, enter the first visible task |
| `n` | Board | Open the new task modal immediately |
| `:move todo\|progress\|pending\|review\|done` | Focused board task card | Move the focused task to the target status without drag-and-drop; press `Tab` in the command input to autocomplete a unique status prefix |
| `dd` | Focused board task card | Delete the focused task after confirmation |
| `Cmd/Ctrl+Shift+O` | Global | Open quick task search by branch or project name (default, configurable) |
| `Cmd+Option` (macOS), `Ctrl+Alt` (Linux), press and release | Worktree view | Focus the selected task in the left list; does not run when combined with another key |
| `↑ / ↓` | Focused Worktree task list | Select the previous/next task and show its terminal; stop at the first/last task |
| `Enter` | Focused Worktree task list | Focus the selected task's terminal |
| `Cmd/Ctrl+Shift+P` | Board | Open the project filter dropdown |
| `Cmd/Ctrl+Shift+I` | Board | Open the notifications dropdown |
| `Cmd/Ctrl+Shift+D` | Board | Open the desktop filter (default, configurable) |
| `Cmd+[` / `Cmd+]` (macOS), `Alt+[` / `Alt+]` (Linux) | Global | Navigate back/forward through app history; back falls back to board home when there is no previous page |
| `Cmd+Option+1/2/3/4` (macOS), `Ctrl+Alt+1/2/3/4` (Linux) | Task detail | Activate the numbered detail dock items: overview, hook status, terminal, and chat history. These shortcuts are intercepted before terminal input |
| `Cmd+Option+5` (macOS), `Ctrl+Alt+5` (Linux) | Task detail | Open the task PR in the browser when a PR exists; otherwise the shortcut belongs to the fifth numbered dock item when present |
| `Cmd/Ctrl+0` | Task detail | Toggle the AI usage panel. It sits outside the numbered dock order, so dock numbering is unaffected |
| `Cmd/Ctrl+N` | Quick task search | Create a new branch TODO from the currently highlighted task |
| `↑ / ↓ / Enter / Shift+Enter / Esc` | Quick task search | Move selection, open task, open task in a new window, close dialog |
| `↑ / ↓ / Enter / Esc` | Project filter dropdown | Move selection, toggle project filter, close dropdown |
| `↑ / ↓ / Enter / Esc` | Notifications dropdown | Move selection, open notification target, close dropdown |

Task detail dock numbering excludes the back-to-board button and follows the visible dock item order. If a task has a PR URL, PR takes slot 4 and later dock items shift to 5+; without a PR, the next dock item uses slot 4.

Vim-style board controls (`h/j/k/l`, `/`, `n`, `dd`, and `:move ...`) can be turned on or off in **Settings → Keyboard**. Arrow-key task navigation and `Cmd/Ctrl+F` page find remain available even when Vim-style controls are disabled.

### AI Agent Hooks - Automatic Status Tracking
KanVibe integrates with **Claude Code Hooks**, **Gemini CLI Hooks**, **Codex CLI**, and **OpenCode** to automatically track task status. Tasks are managed through 5 statuses:

| Status | Description |
|--------|-------------|
| **TODO** | Initial state when a task is created |
| **PROGRESS** | AI is actively working on the task |
| **PENDING** | AI asked a follow-up question; waiting for user response (Claude Code only) |
| **REVIEW** | AI has finished; awaiting review |
| **DONE** | Task complete — branch, worktree, and terminal session are retained until the task is deleted |

#### Claude Code
```
User sends prompt          → PROGRESS
AI asks question (AskUser) → PENDING
User answers               → PROGRESS
AI finishes response       → REVIEW
```

#### Gemini CLI
```
BeforeAgent (user prompt)  → PROGRESS
AfterAgent (agent done)    → REVIEW
```

> Gemini CLI does not have an equivalent to Claude Code's `AskUserQuestion`, so the PENDING state is not available.

#### Codex CLI
```
UserPromptSubmit                → PROGRESS
PermissionRequest (Bash only)  → PENDING
PreToolUse (Bash only)         → PROGRESS
Stop                           → REVIEW
```

KanVibe now uses Codex's current lifecycle hooks model with `.codex/hooks.json` plus `[features].hooks = true` in `.codex/config.toml`:

- https://developers.openai.com/codex/hooks
- https://developers.openai.com/codex/config-reference

Codex loads project-local `.codex/` hooks only for trusted project/worktree paths. If a task runs in a generated worktree, trust that worktree in Codex before expecting the local hook file to fire.

> Codex's current `PermissionRequest` and `PreToolUse` matchers are Bash-scoped, so `PENDING` represents approval waits rather than every kind of conversational follow-up question.

#### OpenCode
```
User sends message (message.updated, role=user) → PROGRESS
AI asks a question (question.asked)             → PENDING
User answers question (question.replied)        → PROGRESS
Session idle (session.idle)                     → REVIEW
```

OpenCode uses its own [plugin system](https://opencode.ai/docs/plugins/) instead of shell-script hooks. KanVibe generates a TypeScript plugin at `.opencode/plugins/kanvibe-plugin.ts` that subscribes to OpenCode's native event hooks (`message.updated`, `question.asked`, `question.replied`, and `session.idle`) via the `@opencode-ai/plugin` SDK. This means status updates are handled in-process without spawning external shell commands.

All agent hooks are **auto-installed** when you register a project through KanVibe's directory scan or create a task with a worktree. You can also install them individually from the task detail page.

| Agent | Hook Directory | Config File |
|-------|---------------|-------------|
| Claude Code | `.claude/hooks/` | `.claude/settings.json` |
| Gemini CLI | `.gemini/hooks/` | `.gemini/settings.json` |
| Codex CLI | `.codex/hooks/` | `.codex/config.toml`, `.codex/hooks.json` |
| OpenCode | `.opencode/plugins/` | Plugin auto-discovery |

#### Browser Notifications

Task status changes via AI Agent Hooks trigger **browser notifications** with project, branch, and status. **Click to jump directly to the task detail page.**

- **Real-time alerts** — Instant notifications for task status changes
- **Background mode** — Notifications work even when KanVibe is not focused
- **Smart navigation** — Click notification → task detail page (with correct language)

- **Configurable** — Enable/disable per project and filter by status (PROGRESS, PENDING, REVIEW, DONE)

Setup: Browser will prompt for permission on first visit. Configure filters in **Project Settings** → **Notifications**.

Background sync runs once per desktop, even when automatic, desktop, and mobile requests overlap. The notification center shows worktree discovery, PR checks, pull progress, and completion; a detected-item button opens the review dialog. Deletion starts in the background and closes the dialog; the Cleaning up button reopens the same progress and results. Closing the dialog or changing screens does not stop cleanup. Sync results stay in the inbox even when OS notifications are disabled.

The service owns sync status (`crates/kanvibe-services/src/background_task_sync`); the notification center (`crates/kanvibe-app/src/components/notification_center.rs`) and the review dialog (`crates/kanvibe-app/src/views/locale_shell/sync_review.rs`) render the desktop notification flow. Mobile uses the notifications feature's shared `backgroundSyncProvider` and `BackgroundSyncCard`. Mobile status/start requests use `GET /api/mobile/sync/status` and `POST /api/mobile/sync/start`; both return a status snapshot immediately, and subsequent stages arrive over the existing event socket.

#### Hook API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/hooks/status` | POST | Update task status by `taskId` + `status`; if the target is missing, KanVibe still sends a browser notification and returns `404` without changing status. Requires `Authorization: Bearer <task token>` from `.kanvibe/targets.json`, otherwise `401` |

### GitHub-style Diff View

Review code changes directly in the browser with a GitHub-style diff viewer. Click the **Diff** badge on the task detail page to see all modified files compared to the base branch.

- File tree sidebar with changed file count
- Inline diff viewer with find/replace, folding, and syntax highlighting
- Edit mode for quick fixes directly in the browser
- Viewed file tracking with checkboxes

### Pane Layout Editor
- 6 layout presets (Single, Horizontal 2, Vertical 2, Left+Right TB, Left TB+Right, Quad)
- Per-pane custom command configuration
- Global and per-project layout settings

### Internationalization (i18n)
- Supported languages: Korean (ko), English (en), Chinese (zh)
- Messages live in `messages/{ko,en,zh}.json` and are bundled into the app binary

---

## Tech Stack

| Category | Technology |
|----------|------------|
| Desktop app | Rust workspace (`crates/`) + GPUI (`gpui-kit`) |
| Database | SQLite + rusqlite (`kanvibe-db`) |
| Hook / mobile server | hyper + rustls, in the app process (`kanvibe-server`) |
| Terminal | alacritty_terminal + portable-pty (`kanvibe-terminal`) |
| Markdown / Mermaid | Native renderers (`kanvibe-markdown`, `kanvibe-diagram`) |
| HTML preview | gpui-webview (WKWebView on macOS, WebKitGTK on Linux) |
| SSH | system ssh binary |
| i18n | `messages/*.json` (`kanvibe-domain` i18n) |
| Desktop Packaging | `packaging/linux/build-linux.sh` (tarball, .deb), `packaging/macos/build-macos.sh` (.app, DMG) |
| Mobile | Flutter + xterm.dart |

---

## License

This project is licensed under the **AGPL-3.0**. You are free to use, modify, and extend it for open-source purposes. Commercial SaaS distribution is not permitted under this license. See [LICENSE](./LICENSE) for details.

---

## Contributing

See [CONTRIBUTING.md](./CONTRIBUTING.md) for guidelines.

---

## Inspired By

- [workmux](https://github.com/raine/workmux) — tmux workspace manager
- [vibe-kanban](https://github.com/BloopAI/vibe-kanban) — AI-powered Kanban board

[Buy Me a Coffee](https://buymeacoffee.com/rookedsysc)
