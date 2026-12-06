use super::*;
use gpui_kit::{
    Action, AnyWindowHandle, AppContext, AsKeystroke, Context, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, Keystroke, OwnedMenuItem, Render,
    TestAppContext, VisualTestContext, WeakEntity, div, gpui,
};
use kanvibe_domain::shortcuts::bindings::{ShortcutBindings, ShortcutCommandId};

use crate::app_window::AppWindow;
use crate::qa::options::{DEFAULT_WINDOW_SIZE, LaunchOptions};
use crate::routes::{RouteResolution, resolve_route_path};
use crate::services::AppServices;
use crate::shortcuts::{
    OpenNewWindow, ShortcutState, TERMINAL_KEY_CONTEXT, install_shortcut_dispatch,
};
use crate::views::shortcut_settings::ShortcutSettingsView;
use crate::views::task_detail::TaskDetailView;
use crate::views::{ScreenContext, WindowNavigator};

fn menu_action(cx: &App, menu_name: &str, item_name: &str) -> Box<dyn Action> {
    cx.get_menus()
        .expect("installed menu bar")
        .into_iter()
        .find(|menu| menu.name.as_ref() == menu_name)
        .expect("menu")
        .items
        .into_iter()
        .find_map(|item| match item {
            OwnedMenuItem::Action { name, action, .. } if name == item_name => Some(action),
            _ => None,
        })
        .expect("menu action")
}

fn launch_options(data_dir: Option<std::path::PathBuf>) -> LaunchOptions {
    LaunchOptions {
        data_dir,
        initial_route: "/ko".into(),
        window_size: DEFAULT_WINDOW_SIZE,
        qa: None,
    }
}

fn init_with_macos_menu(data_dir: Option<std::path::PathBuf>, cx: &mut App) {
    crate::init_app(&launch_options(data_dir), cx).unwrap();
    if ShortcutPlatform::current() != ShortcutPlatform::Mac {
        install_macos_app_menu(cx);
    }
}

fn screen_context(path: &str) -> ScreenContext {
    let RouteResolution::Render(route) = resolve_route_path(path) else {
        panic!("expected an app screen for {path}");
    };
    ScreenContext {
        route,
        navigator: WindowNavigator::new(WeakEntity::new_invalid()),
    }
}

#[gpui::test]
fn macos_menu_and_keyboard_expose_the_same_actions(cx: &mut TestAppContext) {
    // Given
    cx.update(install_macos_app_menu);

    // When / Then
    cx.update(|cx| {
        for (menu, name, keys, action) in [
            ("KanVibe", "Quit KanVibe", "cmd-q", &Quit as &dyn Action),
            ("KanVibe", "Hide KanVibe", "cmd-h", &HideApp),
            ("KanVibe", "Hide Others", "cmd-alt-h", &HideOtherApps),
            ("Window", "Minimize", "cmd-m", &MinimizeWindow),
            ("Window", "Close Window", "cmd-shift-w", &CloseWindow),
        ] {
            assert!(cx.is_action_available(action), "{name} has no handler");
            assert!(
                menu_action(cx, menu, name).partial_eq(action),
                "{name} uses a different action"
            );
            assert!(
                cx.key_bindings()
                    .borrow()
                    .bindings_for_action(action)
                    .any(|binding| {
                        binding.keystrokes()[0].as_keystroke() == &Keystroke::parse(keys).unwrap()
                    }),
                "{name} has no {keys} key binding",
            );
        }
    });
}

#[gpui::test]
fn close_menu_follows_reassignment_and_yields_to_shortcut_recording(cx: &mut TestAppContext) {
    cx.update(|cx| init_with_macos_menu(None, cx));
    let board = cx.add_window(|window, cx| AppWindow::new("/ko", window, cx));
    let id = AnyWindowHandle::from(board).window_id();
    cx.update(|cx| {
        let shortcut = |cx: &App| {
            cx.key_bindings()
                .borrow()
                .bindings_for_action(&CloseWindow)
                .map(|binding| binding.keystrokes()[0].as_keystroke().clone())
                .collect::<Vec<_>>()
        };
        let reassigned = Keystroke::parse("cmd-alt-enter").unwrap();
        cx.global_mut::<ShortcutState>()
            .bindings
            .set_shortcut(ShortcutCommandId::TerminalWindowClose, "Mod+Alt+Enter");
        refresh_macos_menu(cx);
        assert_eq!(shortcut(cx).as_slice(), std::slice::from_ref(&reassigned));
        crate::shortcuts::begin_shortcut_capture(id, cx);
        assert!(shortcut(cx).is_empty());
        assert!(menu_action(cx, "Window", "Close Window").partial_eq(&CloseWindow));
        crate::shortcuts::end_shortcut_capture(id, cx);
        assert_eq!(shortcut(cx), [reassigned]);
        assert!(
            fixed_shortcut_action(&Keystroke::parse("cmd-q").unwrap(), cx)
                .is_some_and(|action| action.partial_eq(&Quit))
        );
    });
}

actions!(terminal_probe, [SendQuitKeyToShell]);

struct TerminalProbe {
    focus: FocusHandle,
    received_keys: Vec<String>,
    menu_actions: Vec<&'static str>,
    new_window_actions: usize,
}

impl Render for TerminalProbe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(TERMINAL_KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| {
                this.received_keys.push(event.keystroke.key.clone());
            }))
            .on_action(cx.listener(|this, _: &SendQuitKeyToShell, _, _| {
                this.received_keys.push("terminal cmd-q binding".into());
            }))
            .on_action(cx.listener(|this, _: &OpenNewWindow, _, _| this.new_window_actions += 1))
            .on_action(cx.listener(|this, _: &Quit, _, _| this.menu_actions.push("quit")))
            .on_action(cx.listener(|this, _: &HideApp, _, _| this.menu_actions.push("hide")))
            .on_action(
                cx.listener(|this, _: &MinimizeWindow, _, _| this.menu_actions.push("minimize")),
            )
    }
}

#[gpui::test]
fn fixed_macos_shortcuts_beat_stored_bindings_and_focused_terminal(cx: &mut TestAppContext) {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    let db = AppServices::open_database(data_dir.path()).unwrap();
    kanvibe_db::repositories::app_settings::save_app_setting(
        &db.connection(),
        "shortcut_bindings",
        r#"{"newWindow":"Mod+Q","createTask":"Mod+H","commandPalette":"Mod+M"}"#,
    )
    .unwrap();
    drop(db);
    cx.update(|cx| {
        init_with_macos_menu(Some(data_dir.path().into()), cx);
        cx.global_mut::<ShortcutState>().platform = ShortcutPlatform::Mac;
        cx.bind_keys([KeyBinding::new(
            "cmd-q",
            SendQuitKeyToShell,
            Some(TERMINAL_KEY_CONTEXT),
        )]);
    });
    let (terminal, cx) = cx.add_window_view(|window, cx| {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        TerminalProbe {
            focus,
            received_keys: Vec::new(),
            menu_actions: Vec::new(),
            new_window_actions: 0,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // When
    cx.simulate_keystrokes("cmd-q cmd-h cmd-m a");

    // Then
    terminal.read_with(cx, |terminal, _| {
        assert_eq!(
            terminal.new_window_actions, 0,
            "the saved Cmd+Q ran New Window"
        );
        assert_eq!(terminal.menu_actions, ["quit", "hide", "minimize"]);
        assert_eq!(
            terminal.received_keys,
            ["a"],
            "only normal shell input should reach the terminal"
        );
    });
}

#[gpui::test]
fn recording_does_not_save_a_fixed_macos_shortcut(cx: &mut TestAppContext) {
    // Given
    let data_dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        init_with_macos_menu(Some(data_dir.path().into()), cx);
        let mut services = cx.remove_global::<AppServices>();
        services.shortcut_platform = ShortcutPlatform::Mac;
        cx.set_global(services);
        cx.global_mut::<ShortcutState>().platform = ShortcutPlatform::Mac;
    });
    let (settings, cx) = cx.add_window_view(|_, cx| {
        ShortcutSettingsView::new(screen_context("/ko/settings/shortcuts"), cx)
    });
    cx.run_until_parked();
    settings.update_in(cx, |view, window, cx| {
        view.toggle_recording(ShortcutCommandId::NewWindow, window, cx);
        view.start_capture(window, cx);
    });

    // When
    cx.simulate_keystrokes("cmd-q");

    // Then
    assert_eq!(
        settings.read_with(cx, |view, _| view.model.recording),
        Some(ShortcutCommandId::NewWindow),
        "reserved keys must leave the recorder waiting for an assignable combination",
    );
    assert_eq!(
        settings.read_with(cx, |view, _| view.model.notice),
        Some(crate::views::shortcut_settings::model::ShortcutNotice::Reserved)
    );
    cx.simulate_keystrokes("cmd-shift-k");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        settings.read_with(cx, |view, _| view
            .model
            .bindings
            .shortcut(ShortcutCommandId::NewWindow)
            .to_owned()),
        "Mod+Shift+K",
        "the next assignable key can still be saved",
    );
}

#[gpui::test]
fn close_window_menu_closes_the_active_window_across_focus_paths(cx: &mut TestAppContext) {
    // Given
    cx.update(|cx| init_with_macos_menu(None, cx));
    let board = cx.add_window(|window, cx| AppWindow::new("/ko", window, cx));
    let detail =
        cx.add_window(|_, cx| TaskDetailView::new(screen_context("/ko/task/missing-task"), cx));
    detail
        .update(cx, |detail, window, cx| {
            let focus = detail.focus_handle(cx);
            focus.focus(window, cx);
            assert!(focus.is_focused(window), "task detail must own input focus");
        })
        .unwrap();
    let detail = AnyWindowHandle::from(detail);
    detail
        .update(cx, |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();

    // When / Then
    for active in [detail, board.into()] {
        active
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        cx.update(|cx| {
            assert_eq!(cx.active_window(), Some(active));
            cx.dispatch_action(menu_action(cx, "Window", "Close Window").as_ref());
        });
        cx.run_until_parked();
        assert!(
            active.update(cx, |_, _, _| ()).is_err(),
            "Window → Close Window must close the active window",
        );
    }
}

#[gpui::test]
fn close_shortcut_targets_the_about_window_without_a_terminal_context(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init_with_macos_menu(None, cx);
        cx.global_mut::<ShortcutState>().platform = ShortcutPlatform::Mac;
    });
    let board = cx.add_window(|window, cx| AppWindow::new("/ko", window, cx));
    for key in ["cmd-shift-w", "cmd-shift-ㅈ", "cmd-ㅉ"] {
        cx.update(open_about_window);
        cx.run_until_parked();
        let about = cx.update(|cx| {
            cx.windows()
                .into_iter()
                .find(|window| window.downcast::<AboutWindow>().is_some())
                .unwrap()
        });
        about
            .update(cx, |_, window, _| window.activate_window())
            .unwrap();
        VisualTestContext::from_window(about, cx).simulate_keystrokes(key);
        cx.run_until_parked();
        assert!(
            about.update(cx, |_, _, _| ()).is_err(),
            "{key} must close About"
        );
        assert!(board.read_with(cx, |_, _| ()).is_ok());
    }
}

#[gpui::test]
fn about_opens_without_a_document_window_and_can_be_reopened(cx: &mut TestAppContext) {
    // Given
    cx.update(|cx| {
        init_with_macos_menu(None, cx);
        assert!(cx.windows().is_empty());
    });

    // When
    cx.update(|cx| cx.dispatch_action(menu_action(cx, "KanVibe", "About KanVibe").as_ref()));
    cx.run_until_parked();

    // Then
    let about = cx.update(|cx| {
        let windows = cx.windows();
        assert_eq!(windows.len(), 1, "About must open with no document window");
        windows[0]
    });
    assert_eq!(
        VisualTestContext::from_window(about, cx)
            .window_title()
            .as_deref(),
        Some("About KanVibe"),
    );
    cx.update(|cx| cx.dispatch_action(menu_action(cx, "KanVibe", "About KanVibe").as_ref()));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows()),
        [about],
        "About should reuse the open window"
    );
    VisualTestContext::from_window(about, cx).deactivate_window();
    about
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    cx.update(|cx| cx.dispatch_action(menu_action(cx, "KanVibe", "About KanVibe").as_ref()));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.windows().len()),
        1,
        "About should reopen after it closes"
    );
}

#[cfg(target_os = "linux")]
mod linux_quit {
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit::{Empty, QuitMode, WindowOptions, platform};
    use kanvibe_domain::task::SessionType;
    use kanvibe_runtime::{AppClock, DesktopRuntime, RuntimeConfig};
    use kanvibe_terminal::terminal_registry::{ClientClosure, LocalAttachRequest, TerminalClient};

    use super::*;

    struct PtyClient;

    impl TerminalClient for PtyClient {
        fn is_open(&self) -> bool {
            true
        }
        fn send(&self, _: &str) {}
        fn buffered_amount(&self) -> usize {
            0
        }
        fn close(&self, _: Option<ClientClosure>) {}
    }

    fn assert_desktop_cleanup(trigger: impl FnOnce(&mut App) + 'static) {
        // Given
        let fixture = tempfile::tempdir().unwrap();
        let shell = fixture.path().join("shell");
        std::fs::write(&shell, "#!/bin/sh\nexec /bin/cat\n").unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o700)).unwrap();
        let runtime = Arc::new(
            DesktopRuntime::new(RuntimeConfig::new(
                fixture.path(),
                0,
                fixture.path().to_string_lossy(),
                [("SHELL".into(), shell.to_string_lossy().into_owned())].into(),
            ))
            .unwrap(),
        );
        let registry = runtime.terminal_registry().clone();
        let _attachment = registry
            .attach_local_session(
                LocalAttachRequest {
                    task_id: "quit-test".into(),
                    tab_id: None,
                    session_type: SessionType::Terminal,
                    session_name: "quit-test".into(),
                    working_directory: None,
                    columns: None,
                    rows: None,
                    pane_layout: None,
                },
                Arc::new(PtyClient),
            )
            .expect("spawn fixture PTY")
            .expect("attach fixture PTY");
        assert_eq!(
            registry.active_terminal_count(),
            1,
            "the fixture must have a live PTY"
        );

        // When
        let fallback_quit = Rc::new(Cell::new(false));
        platform::headless()
            .with_quit_mode(QuitMode::Explicit)
            .run({
                let fallback_quit = fallback_quit.clone();
                move |cx| {
                    cx.set_global(AppServices::new(
                        Some(runtime),
                        None,
                        AppClock::system(),
                        ShortcutPlatform::Mac,
                    ));
                    cx.set_global(ShortcutState {
                        bindings: ShortcutBindings::defaults(),
                        platform: ShortcutPlatform::Mac,
                        capturing_windows: Default::default(),
                    });
                    install_shortcut_dispatch(cx).detach();
                    install_macos_app_menu(cx);
                    crate::start_runtime_services(cx);

                    // The real Linux loop invokes GPUI shutdown. Bound a broken Quit handler.
                    let deadline = cx.background_executor().timer(Duration::from_secs(2));
                    cx.spawn(async move |cx| {
                        deadline.await;
                        fallback_quit.set(true);
                        cx.update(|cx| cx.quit());
                    })
                    .detach();
                    cx.spawn(async move |cx| {
                        cx.update(trigger);
                    })
                    .detach();
                }
            });

        // Then
        assert!(
            !fallback_quit.get(),
            "the Quit action did not stop the GPUI event loop"
        );
        assert_eq!(
            registry.active_terminal_count(),
            0,
            "desktop cleanup must remove the live PTY"
        );
    }

    #[test]
    fn quit_menu_action_runs_desktop_cleanup() {
        assert_desktop_cleanup(|cx| {
            cx.dispatch_action(menu_action(cx, "KanVibe", "Quit KanVibe").as_ref());
        });
    }

    #[test]
    fn cmd_q_runs_desktop_cleanup() {
        assert_desktop_cleanup(|cx| {
            let window = AnyWindowHandle::from(
                cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Empty))
                    .unwrap(),
            );
            window
                .update(cx, |_, window, cx| {
                    window.draw(cx).clear(cx);
                    window.dispatch_keystroke(Keystroke::parse("cmd-q").unwrap(), cx);
                })
                .unwrap();
        });
    }
}

#[cfg(target_os = "macos")]
#[test]
fn native_close_window_key_uses_appkit_return_character() {
    assert_eq!(native_menu_key("enter"), "\r");
    assert_eq!(native_menu_key("w"), "w");
    assert_eq!(native_menu_key("up"), "\u{f700}");
    assert_eq!(native_menu_key("f12"), "\u{f70f}");
}
