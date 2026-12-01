//! macOS 표준 앱 메뉴. 시스템 단축키는 앱의 사용자 지정 단축키와 별도로 등록한다.

use gpui_kit::{
    Action, App, AppContext, Context, Global, IntoElement, KeyBinding, Keystroke, Menu, MenuItem,
    ParentElement, Pixels, Render, Size, Styled, Window, WindowBounds, WindowOptions, actions, div,
    px, size,
};
use kanvibe_domain::platform::ShortcutPlatform;

use crate::theme::{ThemeTokens, spacing, text_scale};

const ABOUT_TITLE: &str = "About KanVibe";
const ABOUT_WINDOW_SIZE: Size<Pixels> = size(px(320.0), px(144.0));

actions!(
    macos_menu,
    [
        About,
        Quit,
        HideApp,
        HideOtherApps,
        ShowAllApps,
        MinimizeWindow,
        ZoomWindow,
        CloseWindow
    ]
);

struct MacosMenuBindings([KeyBinding; 4]);

impl Global for MacosMenuBindings {}

pub(super) fn fixed_shortcut_action<'a>(
    keystroke: &Keystroke,
    cx: &'a App,
) -> Option<&'a dyn Action> {
    cx.try_global::<MacosMenuBindings>()?
        .0
        .iter()
        .find(|binding| binding.match_keystrokes(std::slice::from_ref(keystroke)) == Some(false))
        .map(KeyBinding::action)
}

pub(super) fn install_app_menu(cx: &mut App) {
    if ShortcutPlatform::current() == ShortcutPlatform::Mac {
        install_macos_app_menu(cx);
    }
}

fn install_macos_app_menu(cx: &mut App) {
    cx.on_action(|_: &About, cx| cx.defer(open_about_window));
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOtherApps, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());
    cx.on_action(|_: &MinimizeWindow, cx| {
        with_active_window(cx, |window, _| window.minimize_window());
    });
    cx.on_action(|_: &ZoomWindow, cx| {
        with_active_window(cx, |window, _| window.zoom_window());
    });
    cx.on_action(|_: &CloseWindow, cx| {
        with_active_window(cx, |window, _| window.remove_window());
    });

    let bindings = [
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOtherApps, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
    ];
    cx.bind_keys(bindings.iter().cloned());
    cx.set_global(MacosMenuBindings(bindings));
    cx.set_menus([
        Menu::new("KanVibe").items([
            MenuItem::action(ABOUT_TITLE, About),
            MenuItem::separator(),
            MenuItem::action("Hide KanVibe", HideApp),
            MenuItem::action("Hide Others", HideOtherApps),
            MenuItem::action("Show All", ShowAllApps),
            MenuItem::separator(),
            MenuItem::action("Quit KanVibe", Quit),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
    ]);
}

fn open_about_window(cx: &mut App) {
    if let Some(about) = cx
        .windows()
        .iter()
        .find_map(|window| window.downcast::<AboutWindow>())
        && about
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, ABOUT_WINDOW_SIZE, cx)),
        is_resizable: false,
        ..WindowOptions::default()
    };
    if let Err(error) = cx.open_window(options, |window, cx| {
        window.set_window_title(ABOUT_TITLE);
        cx.new(|_| AboutWindow)
    }) {
        eprintln!("Could not open About KanVibe ({error})");
    }
}

struct AboutWindow;

impl Render for AboutWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<ThemeTokens>();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(spacing(2.0))
            .bg(theme.background.surface)
            .text_color(theme.text.primary)
            .child(div().text_size(text_scale::XXL.font_size).child("KanVibe"))
            .child(
                div()
                    .text_size(text_scale::BODY.font_size)
                    .text_color(theme.text.secondary)
                    .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
            )
    }
}

fn with_active_window(cx: &mut App, action: impl FnOnce(&mut Window, &mut App) + 'static) {
    if let Some(window) = cx.active_window() {
        // 액션을 전달 중인 창을 다시 빌리기 전에 디스패치가 끝나야 한다
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| action(window, cx));
        });
    }
}

#[cfg(test)]
mod tests;
