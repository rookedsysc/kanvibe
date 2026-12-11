# Contributing to KanVibe

[KO](./docs/CONTRIBUTING.ko.md) | [ZH](./docs/CONTRIBUTING.zh.md)

Thank you for your interest in contributing to KanVibe! This guide will help you get started.

---

## Development Setup

### Prerequisites

- Rust stable with `rustfmt` and `clippy` (edition 2024)
- [cargo-nextest](https://nexte.st/)
- Herdr, tmux, or zellij (for terminal features)
- Linux only: the GPUI and WebKitGTK development packages, for example on Ubuntu:
  `pkg-config libfontconfig-dev libfreetype-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libwebkit2gtk-4.1-dev`

### Getting Started

```bash
# Clone the repository
git clone https://github.com/rookedsysc/kanvibe.git
cd kanvibe

# Start the desktop app from source (debug build, development database)
cargo run -p kanvibe-app
```

A source build, debug or release, uses the development data directory and hook port `19736`. See [Running the desktop app](#running-the-desktop-app).

On macOS, `cargo run` starts a bare binary, so desktop notifications never appear. To see them from a debug build, run `packaging/macos/run-dev-bundle.sh` (pass app arguments after `--`). It wraps the debug binary in `target/debug/KanVibe-Dev.app` with the bundle identifier `com.kanvibe.desktop.dev` and opens it with the same development data directory.

### Release Build

```bash
# Linux: tarball and .deb in dist/ (--verify launches the unpacked bundle once;
# --allow-missing-agents skips remote-agent targets this machine cannot build)
packaging/linux/build-linux.sh --verify

# macOS: signed and notarized KanVibe.app and dist/KanVibe-${version}.dmg
packaging/macos/build-macos.sh
```

Both scripts build `kanvibe-app` with the `packaged` cargo feature. Only that binary uses the installed app's data directory and hook port `9736`; `cargo build --release` without it is a source build (`<appData>/kanvibe-dev`, port `19736`).

The version comes from `workspace.package.version` in the root `Cargo.toml`. `build-macos.sh` reads the signing credentials from the environment or from the keys listed in `.env.example`; `--unsigned` builds without them for local checks.

- macOS output: `dist/KanVibe-${version}.dmg`
- Homebrew cask: update `Casks/kanvibe.rb`

---

## Pull Request Guidelines

### Before Submitting

1. **All checks must pass:**
   ```bash
   cargo fmt --all --check                                  # Formatting
   cargo clippy --workspace --all-targets -- -D warnings    # Lints
   cargo nextest run --workspace                            # Tests
   cargo build --workspace --release                        # Release build
   ```

2. **Include a working screenshot or GIF** demonstrating your change. PRs without visual proof of functionality will not be merged.

3. **Follow the existing code style.** The project uses:
   - A Rust workspace under `crates/` (one crate per layer: `kanvibe-domain`, `kanvibe-db`, `kanvibe-services`, `kanvibe-app`, ...)
   - GPUI views with semantic theme tokens (`crates/kanvibe-app/src/theme.rs`)
   - `messages/*.json` for all user-facing strings
   - Embedded SQLite through `rusqlite` (`kanvibe-db`)

### PR Process

1. Fork the repository
2. Create a feature branch from `main`
3. Make your changes
4. Run all checks (see above)
5. Commit with [Conventional Commits](https://www.conventionalcommits.org/) format
6. Push and create a Pull Request
7. Attach a screenshot/GIF of the working feature

### Commit Message Format

```
feat(scope): add new feature
fix(scope): fix specific bug
docs: update documentation
refactor(scope): code restructuring
```

---

## Internationalization (i18n)

All user-facing strings must be translated. When adding or modifying UI text:

1. Add the key/value to `messages/ko.json`
2. Add translations to `messages/en.json` and `messages/zh.json`
3. Read the text in views through `kanvibe_domain::i18n` (`Translator::translate` or `translate`)

---

## Database Changes

KanVibe uses an embedded SQLite database (`crates/kanvibe-db`). When you change the table structure:

1. Add a migration to `MIGRATIONS` in `crates/kanvibe-db/src/migrations/mod.rs`
2. Update the idempotent schema repair in `crates/kanvibe-db/src/schema/` so older databases reach the same schema

---

## Documentation Updates

When making changes that affect user-facing behavior, update the corresponding documentation:

| Changed | Update |
|---------|--------|
| Features or UI | `docs-site/content/{en,ko,zh}/*.mdx`. If the docs-site home copy changes (`docs-site/components/landing/*.mjs`), run `node docs-site/scripts/generate-readme.mjs` to regenerate `README.md`, `docs/README.ko.md`, and `docs/README.zh.md`; never edit those three files by hand |
| Contributing process | `docs/CONTRIBUTING.md`, `docs/CONTRIBUTING.ko.md`, `docs/CONTRIBUTING.zh.md` |
| Environment variables | `.env.example` + the Developer Reference in every CONTRIBUTING file |
| Hook API | The AI Agent Hooks section in every CONTRIBUTING file |

All three language versions (EN, KO, ZH) must be updated together.

---

## Next Steps & Roadmap

### Gemini Hooks / Codex Hooks Support (In Development)

Currently, KanVibe supports **Claude Code Hooks** for automatic status tracking. Support for **Gemini Hooks** and **Codex Hooks** is planned and under development.

If you have ideas for a better approach or architecture for multi-agent hook support, please open a [Discussion](https://github.com/rookedsysc/kanvibe/discussions) first. We'd love to collaborate on finding the best direction before implementation begins.

### Token Usage Dashboard

The next major feature goal is a **token usage tracking dashboard** - monitoring AI agent token consumption across tasks and sessions.

### How to Propose New Features

For significant changes or new features:
1. Open a [Discussion](https://github.com/rookedsysc/kanvibe/discussions) to share your idea
2. Get feedback from the community and maintainers
3. Once the direction is agreed upon, create an Issue and submit a PR

---

## Developer Reference

These sections moved here from the README, which now introduces the product. Keep them in this guide when the behavior changes.

### Running the desktop app

Each kind of run has its own SQLite database (`kanvibe.db`) and hook port, so different kinds can run at the same time. The mobile TLS port is the hook port + 10.

| Run | Command | Data directory | Hook / mobile TLS port |
| --- | --- | --- | --- |
| Installed app | `open -a KanVibe` | `<appData>/KanVibe` | `9736` / `9746` |
| From source (debug or release) | `cargo run -p kanvibe-app` or `cargo run --release -p kanvibe-app` | `<appData>/kanvibe-dev` | `19736` / `19746` |
| Installed app, manual QA | `open -na KanVibe --args --qa` (Linux: `kanvibe --qa`) | `<appData>/kanvibe-qa` | `29736` / `29746` |
| Automated QA | `kanvibe --qa-harness --data-dir <dir> ...` | The run's `--data-dir` | Only with `--kanvibe-hook-port=<port>` |

`<appData>` is `~/Library/Application Support` on macOS and `$XDG_CONFIG_HOME` (default `~/.config`) on Linux. Contract replay (`kanvibe-server-qa serve`) and `cargo nextest run` use their own temporary directories.

| Option | Effect |
| --- | --- |
| `--import-app-data` | Before startup, replaces this run's database with a copy of the installed app's database. For example, `cargo run --release -p kanvibe-app -- --import-app-data` tests release performance with your real data. Later launches without the option keep the copy and your changes. Automated QA ignores it. |
| `--data-dir <dir>` | Uses another data directory. |
| `--kanvibe-hook-port=<port>` | Uses another hook port, for launchers that pick the port themselves. |

- Only the binary built by `packaging/macos/build-macos.sh` or `packaging/linux/build-linux.sh` is the installed app: those scripts enable the `packaged` cargo feature. `cargo build --release` is a source build and never opens the installed app's database or port `9736`. `--qa` is only for the installed app.
- One instance runs per data directory; a second launch stops at startup. Debug and release source builds share `kanvibe-dev`, so close one before starting the other.
- A new database starts empty. Schema migrations run on startup, so a kept database also tests upgrades.
- The import uses SQLite's [Online Backup API](https://www.sqlite.org/backup.html) and includes committed WAL data from a running installed app. It copies only the SQLite data: repository and worktree paths still point to the same files on disk, and running terminals and OS credentials are not copied. If the installed database does not exist, KanVibe prints a warning and keeps the current database. A corrupt source database or a data directory linked to the installed one stops startup.
- On macOS, banner notifications need an app bundle. `cargo run` shows notifications only in the in-app notification center; to see banners from a debug build, run `packaging/macos/run-dev-bundle.sh` (see above).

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

### Tech Stack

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

By contributing to KanVibe, you agree that your contributions will be licensed under the [AGPL-3.0 License](./LICENSE).
