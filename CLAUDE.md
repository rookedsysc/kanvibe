# KanVibe Agent Conventions

## Runtime Environment Safety

- Avoid writing code that mutates generic process or server environment variables, because the desktop app process, the in-process hook server, shells, tmux, zellij, and spawned child processes can inherit those values.
- Do not set generic environment variables such as `PORT`, `NODE_ENV`, `HOST`, `PATH`, `HOME`, or similar process-wide defaults to express KanVibe runtime state.
- Treat `PORT`, `HOST`, `NODE_ENV`, `PATH`, `HOME`, and `KANVIBE_*` as examples, not the full boundary. Do not introduce behavior that can affect the overall process-wide, user-wide, shell-wide, tmux-wide, zellij-wide, or agent-wide environment.
- Avoid global environment side effects such as calling `std::env::set_var` for runtime wiring, writing shell startup files, exporting variables into interactive sessions, changing global package-manager or OS environment config, or forwarding server/runtime environments wholesale.
- Prefer explicit function arguments, typed configuration structs, or module-local state for runtime wiring such as server ports, hosts, feature flags, and mode selection. Read the process environment once at startup and pass the values down.
- If an environment variable is truly required, use a KanVibe-scoped name such as `KANVIBE_*`, document why it must be process-wide, and keep it out of user shell environments unless shell inheritance is the intended behavior.
- When constructing child process, PTY, shell, tmux, or zellij environments, start from the narrowest required environment and avoid blindly leaking server-only runtime values into interactive sessions.
- Route local child process and terminal environment creation through `create_local_shell_environment()` in `kanvibe-process` (`crates/kanvibe-process/src/shell_environment.rs`) so `PORT`, `HOST`, `NODE_ENV`, and KanVibe internal `KANVIBE_*` values are stripped before user-visible shells run.
- When changing terminal or child process environment handling, add focused tests that assert server/runtime variables do not appear in task terminal environments.

### Approved Exception: tmux `set-clipboard`

The rule above forbids tmux-wide side effects. tmux `set-clipboard` is an approved exception, because OSC 52 clipboard forwarding cannot be delivered without it and tmux offers no narrower scope.

- `set-clipboard` is a tmux **server** option. `-s`, `-g`, and `-t <session>` all land on the same server-wide value, so KanVibe cannot confine it to its own sessions. KanVibe also creates sessions on the default socket, so the effect reaches every session on that server.
- KanVibe may set `set-clipboard on` only while bootstrapping its own tmux session, and only when the user's tmux configuration does not already choose a value. An explicit user choice always wins and is never overwritten or restored later.
- Detection must follow tmux's own configuration search order, including the system config and `${XDG_CONFIG_HOME:-$HOME/.config}/tmux/tmux.conf`. Do not hardcode `$HOME/.config`. `source-file` indirection is out of scope.
- When detection cannot run, treat the result as unknown and leave the option alone. Never treat a failed check as permission to write.
- Keep this exception narrow. Any other server-wide, user-wide, shell-wide, tmux-wide, or zellij-wide side effect needs its own entry here, with the same three parts: why no narrower scope exists, what guard respects an explicit user choice, and what the failure default is. Do not add one silently.

### Approved Exception: Codex `/statusline thread-id` on User Request

The rule above forbids agent-wide side effects. Typing `/statusline thread-id` into a running Codex TUI is an approved exception, because a Codex 0.169 TUI attached to the shared app-server daemon exposes no other signal that ties a pane to its conversation.

- Why no narrower scope exists: the daemon's protocol has no method that maps a TUI connection or PID to the thread it shows, and hooks run under the daemon, which cannot prove pane ownership. The footer drawn by the TUI itself is the only exact signal. The command changes only that TUI session's status line and is not written to `~/.codex/config.toml`, but KanVibe cannot restore the previous status line items for the user.
- Guard that respects the user's choice: KanVibe types the command only when the user presses "대화 ID 표시" in the pane chat view, never while polling. It pastes the command once, only on the verified version allowlist, only when Codex's own dim empty-composer hint proves the input box is empty, inside the task mutation queue, and only after re-checking the same pane and CLI process before the paste and before Enter.
- Failure default: when any check fails or the pasted command does not echo back in the composer, KanVibe does not send Enter and leaves the conversation unconnected. It never falls back to typing characters one by one, guessing the newest conversation, or changing Codex configuration.

### Approved Exception: `codex` Wrapper on the Pane Shell `PATH`

The rule above forbids shell-wide side effects. Putting KanVibe's `codex` wrapper folder first on the `PATH` of pane shells that KanVibe starts is an approved exception, because a Codex 0.174 TUI attached to the shared app-server daemon gives KanVibe no other way to learn which conversation a pane shows without typing into it.

- Why no narrower scope exists: the wrapper must run in place of `codex` inside the user's own shell, before the TUI starts, so it can start the TUI with `--remote unix://<pane relay socket>`. The pane shell environment is the narrowest place that reaches that command. KanVibe adds the folder only to the child environment of a pane it creates: a new local terminal, a tmux session it bootstraps (tmux 3.2 or later: as session environment through `new-session -e`, and, because tmux gives a pane started from a command-line client that client's `PATH`, by respawning the session's first pane from a second tmux client that carries the `PATH` only after the session exists, so the server's global environment never gets it), or a zellij session it creates. It never calls `std::env::set_var`, never edits shell startup files, and never touches the tmux global environment, existing sessions, Herdr, or remote panes. The wrapper folder lives in the app data folder, and `create_local_shell_environment()` still strips `PORT`, `HOST`, `NODE_ENV`, and `KANVIBE_*`.
- Guard that respects the user's choice: the setting "Codex 대화 자동 연결" (`codex_shim_enabled`, on by default) creates or removes the `codex` link in that folder, and a pane gets the folder only while the link exists. The wrapper passes the user's arguments through unchanged when they choose a connection themselves (`--remote`, `--no-daemon`), run a non-interactive subcommand, ask for help or the version, or use a Codex build without these options. Permission arguments such as `-s`, `-a`, `-p`, `--yolo`, a permission `-c`, `--add-dir`, or `--worktree` run with `--no-daemon`, because remote mode drops or rejects them.
- Failure default: when the wrapper cannot find the real `codex`, it exits with 127 like the shell. When the daemon socket is missing or the relay cannot start, it runs `codex --no-daemon` with the same arguments, and when it cannot classify the arguments, it runs them unchanged. The relay only forwards bytes, removes only the WebSocket compression header from the upgrade request, writes the conversation ID into a 0700 runtime folder, and deletes that folder when the TUI exits. Pane chat falls back to the existing hook and "Show conversation ID" paths when the connection file is missing.

## App-Wide UI Settings

- Store app-wide UI preferences in the app settings layer (`AppSettingsService` in `kanvibe-db`, backed by the `app_settings` table), not in view state or per-route state.
- Treat `app_settings` as the source of truth for preferences that must survive app restarts, such as "don't show again" dismissals.
- Use view state and per-route state only for route-local render data. Do not persist global UI preferences there.
- If persisted per-route state contains a former global preference field, strip or ignore that field when reading it.
- Avoid per-window session state (window-scoped globals that vanish when the app quits) for app-wide preferences unless the requested behavior is explicitly window-session scoped.

### Sidebar Hint Dismissal

- The sidebar fold hint dismissal is app-wide.
- The dismissal should be written through `AppSettingsService::dismiss_sidebar_hint()` and persisted as `sidebar_hint_dismissed` in `app_settings`.
- The task detail view (`TaskDetailView`) may keep a local copy for rendering, but it must not store the dismissal in task-detail per-route state.

## Shortcut Handling

- Define shortcut commands in the shared shortcut module (`kanvibe_domain::shortcuts`, `ShortcutCommandId` and `shortcut_command_definitions()`) with semantic command names, then consume those definitions from GPUI views and the app-level dispatcher (`crates/kanvibe-app/src/shortcuts.rs`).
- Keep shortcut formatting, capture, and key-event matching behind the shared shortcut interface (`kanvibe_domain::shortcuts::notation` and `key_event`).
- Express cross-platform shortcuts with the `Mod` modifier. `Mod` means `Command` on macOS and `Control` on Linux or other non-macOS platforms.
- Resolve the active shortcut platform through the shared platform helper (`ShortcutPlatform::current()`) instead of checking `cfg!(target_os)`, `Keystroke` `platform`/`control` modifiers, or the OS name directly in feature code.
- View key handlers (`on_key_down`) and the app-wide keystroke interceptor (`App::intercept_keystrokes` in `install_shortcut_dispatch()`) must convert GPUI keystrokes with `shortcut_event_from_keystroke()` and use the same shared matcher (`match_shortcut_event()`) so macOS and Linux behavior stays consistent.
- Shortcut capture UIs must store normalized shortcut strings from the shared capture helper (`capture_shortcut_from_event()`), not hand-built modifier strings.
- When adding or changing a shortcut, cover the shared command definition, display formatting, key-event matching, the app-level dispatch through GPUI key contexts, and any user-configurable capture flow with focused tests.
- Task detail dock shortcuts must use the shared dock shortcut helper (`task_detail_dock_shortcut()`) and bind to `Mod+Alt+{number}` (`Cmd+Option` on macOS, `Ctrl+Alt` on Linux). The app-level keystroke interceptor must handle these before the focused terminal (`Terminal` key context) receives them.
- Terminal tab shortcuts use plain `Mod+{number}` (`terminal_tab_shortcut()`), so `Mod+Alt+{number}` stays with the task detail dock.
- Do not bind an app shortcut to `Cmd+Shift+{number}` on macOS. The system claims `Cmd+Shift+3/4/5` for screenshots and never delivers them to the app, so such a binding fails silently on some numbers only.
- Task detail dock numbering excludes the back-to-board button and must be derived from the dock item array order (`TASK_DETAIL_DOCK_ITEM_IDS`), not hard-coded per item. The order starts Overview, Hook Status, Terminal, Chat. Keep PR as the conditional slot after those four dock items: with PR it is slot 5 and later items shift to 6+, without PR the next dock item gets slot 5.

## Command Palette

Every shortcut and every palette command is managed through the same command definitions, so a user can always reach a command both ways and see its keys.

- Every user-assignable shortcut command in `shortcut_command_definitions()` must also appear in the command palette (`crates/kanvibe-app/src/views/locale_shell/command_palette.rs`). Build the palette rows from those definitions with `shortcut_palette_items()`. Do not keep a separate hand-written list. Only the command that opens the palette itself is excluded (`PALETTE_EXCLUDED_SHORTCUT_COMMANDS`).
- Show each shortcut command's palette row with its currently assigned keys, read from the shared `ShortcutState` bindings and formatted with `format_shortcut_for_display()`. A reassigned shortcut must show the new keys.
- Run a palette shortcut command through `dispatch_shortcut_command()` in `crates/kanvibe-app/src/shortcuts.rs`, the same routing the keystroke interceptor uses. Close the palette and restore the previous focus before dispatching, so the screen that would receive the keystroke receives the action.
- Filter palette shortcut commands by the active screen scope (`ShortcutCommandId::scope()`), so the palette never offers a command that does nothing on the current screen.
- When adding a shortcut command, add its palette row through the definitions above and cover both its shortcut and its palette entry with focused tests. When adding a palette-only command (for example `rename pane`, `rename tab`, `rename title`, `rename description`), give it a stable lowercase English command name so search finds it, and a translated description in `messages/*.json` under `commandPalette`.

## Task Navigation

- Route all task-detail transitions through `navigate_to_task_detail()` in `crates/kanvibe-app/src/windows.rs`.
- Before navigating the current window to a task detail route, focus an already-open window for the same task detail route when one exists.
- Keep explicit new-window actions on `navigate_to_task_detail()` with `TaskNavigationRequest { should_open_new_window: true, .. }`, or on `open_href()` for in-app links, so the window registry can reuse its existing-window focus policy.
- Do not hand-roll `AppWindow::navigate()` with a task detail href, or call `open_app_window()` for a task detail route, in feature views.

## UI Color Tokens

- Use `#0064FF` as the primary point color for PR buttons, primary actions, selected states, links, focus borders, and other important interactive highlights.
- Keep point-color usage behind the semantic theme tokens in `crates/kanvibe-app/src/theme.rs` instead of hard-coding hex values in views: `ThemeTokens.brand` (`primary`, `hover`, `active`, `subtle`; formerly the CSS tokens `--color-brand-primary`, `--color-brand-hover`, `--color-brand-active`, `--color-brand-subtle`) and `tag.pull_request` (formerly `--color-tag-pr-*`).
- Use `#202632` for neutral button-like surfaces that should read as actionable but not alerting, such as compact shortcut buttons, base/project badges, and non-notification controls.
- Keep neutral button usage behind semantic tokens: `ThemeTokens.button_neutral` (formerly `--color-button-neutral-*`), `tag.project` (formerly `--color-tag-project-*`), and `tag.base_branch` (formerly `--color-tag-base-*`).
- Do not use the primary point color for warning, error, success, or notification severity. Keep those on the existing `ThemeTokens.status` semantic tokens.

## Desktop and Mobile Parity

The Flutter app in `mobile/` is a client of the desktop app, so a desktop change that the mobile app does not follow leaves mobile users with a stale or broken screen.

- Whenever you change the desktop app, update the mobile app in the same branch and the same pull request. This covers new features, changed behavior, changed layouts and labels, and changed data that the mobile app shows. Do not leave the mobile side for a later task.
- Adapt the change to the mobile UX instead of copying the desktop layout. Phone screens, touch input, and the narrow task menu may need a different control or placement for the same feature.
- When mobile needs data or an action that the server bridge does not expose yet, add it end to end: the `FeatureCall` in `crates/kanvibe-server/src/bridge.rs`, the route in `crates/kanvibe-server/src/routes/mobile/feature.rs`, the dispatch in `crates/kanvibe-server/src/desktop/feature_calls.rs`, and the mobile repository and controller.
- Keep the mobile app working against an older desktop that lacks the new route or field. Fall back to the previous behavior instead of showing an error.
- Cover the mobile change with Flutter tests, update `mobile/README.md`, and include mobile screen evidence in the pull request QA.
- If a desktop change truly has no mobile counterpart, such as a desktop-only keyboard shortcut or an internal refactor with no visible effect, say so and why in the pull request description instead of skipping it silently.

## QA and Regression Tests

QA that runs once and is thrown away does not stop the same defect from coming back. Every QA must leave behind a test that anyone can run again, and all of these tests live in `tests/` so they can run together.

- When you check a behavior in the running app (the desktop app on a screen, or the mobile app on a device or emulator), add that check to `tests/` in the same branch. Put a desktop check in `tests/desktop/<area>/<scenario>.py` on top of `tests/desktop/harness.py`. Put a mobile check in a Maestro flow in `tests/mobile/flows/`, with its desktop fixture in `tests/fixtures/`. Register every scenario in `tests/suites.json`. Do not keep QA scripts only in a scratch folder, a run folder, or a pull request comment.
- A scenario must decide pass or fail by itself. Desktop scenarios assert through the QA control socket (`wait_for`, `bounds`, absent text) and Maestro flows assert with `assertVisible`, `assertNotVisible`, or a script. Screenshots are evidence for the pull request, not the pass condition. If the app gives a scenario nothing to assert on, add a QA target (`qa_target_layer`) to the element instead of comparing pixels.
- When you fix a defect, first write a test that fails without the fix, and run it to see the failure. Use a Rust unit or integration test when the crate can reach the defect, and an `tests/` scenario when only the running app shows it. Say in the pull request what failure you saw.
- When behavior depends on the session type, cover every type that supports it: tmux, zellij, Herdr, and the KanVibe terminal. If a type cannot be covered, say which one and why in the pull request.
- Before you open or update a pull request, run the scenarios for the areas you changed with `python3 tests/run.py <pattern>` and put the summary table in the QA comment. Run all of `tests/` when the change touches shared code such as the terminal, pane chat, or the server bridge.
- When a scenario fails because the app changed on purpose, update the scenario in the same pull request. Never delete a scenario, skip it, or weaken its assertion only to make it pass.
- Entries marked `manual` in `tests/suites.json` do not run automatically yet. When you add a fixture for one of them, replace the `manual` entry instead of adding a second entry.

## Docs Site and README

- The docs site (`docs-site/content/{ko,en,zh}/*.mdx`) is the user documentation. When a change affects user-facing behavior, update the matching docs page in all three languages in the same change.
- `README.md`, `docs/README.ko.md`, and `docs/README.zh.md` are generated from the docs-site home copy (`docs-site/components/landing/landingCopy.mjs`, `performanceFigures.mjs`, `compareTable.mjs`) by `node docs-site/scripts/generate-readme.mjs`. Do not edit the three README files by hand. Change the home copy, run the script, and commit the copy and the regenerated READMEs together.
- When a feature shown on the docs-site home changes (board, task list, notification center and usage, terminal sessions, pane chat, shortcuts, mobile, performance, comparison), update the home copy and regenerate the READMEs in the same change.
- Capture README and docs media (`docs-site/public/screenshots`, `docs-site/public/videos`) from a QA run with fixture data. Never publish real paths, host names, emails, or tokens, and do not reuse screenshots from an older app version.
- Developer reference (running from source and data directories, the agent hook API, the tech stack) lives in the Developer Reference section of `CONTRIBUTING.md`, `docs/CONTRIBUTING.ko.md`, and `docs/CONTRIBUTING.zh.md`, not in the README.
- The project stats charts come from the `track-stats` workflow on `main`, and the README links to the chart files on `main`. Do not copy the chart files into another branch.
