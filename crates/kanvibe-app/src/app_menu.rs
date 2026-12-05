//! macOS 표준 앱 메뉴. 시스템 단축키는 앱의 사용자 지정 단축키와 별도로 등록한다.

use gpui_kit::{
    Action, App, AppContext, AsKeystroke, Context, Global, IntoElement, KeyBinding, Keystroke,
    Menu, MenuItem, ParentElement, Pixels, Render, Size, Styled, Window, WindowBounds,
    WindowOptions, actions, div, px, size,
};
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::{ShortcutBindings, ShortcutCommandId};
use kanvibe_domain::shortcuts::key_event::{is_blocked_shortcut_event, is_terminal_tab_input};
use kanvibe_domain::shortcuts::notation::{ShortcutModifier, ShortcutParts};

use crate::shortcuts::{CloseWindow, ShortcutState, shortcut_event_from_keystroke};

use crate::theme::{ThemeTokens, spacing, text_scale};

const WINDOW_MENU_TITLE: &str = "Window";
const CLOSE_WINDOW_TITLE: &str = "Close Window";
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
        ZoomWindow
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
    // Reinstalling the menu would append its actions to GPUI’s native action registry.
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
        Menu::new(WINDOW_MENU_TITLE).items([
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
            MenuItem::action(CLOSE_WINDOW_TITLE, CloseWindow),
        ]),
    ]);
    refresh_macos_menu(cx);
}

// Use the effective preference and release it while a shortcut is being recorded.
fn close_window_binding(cx: &App) -> Option<KeyBinding> {
    let state = cx.try_global::<ShortcutState>();
    if state.is_some_and(|state| !state.capturing_windows.is_empty()) {
        return None;
    }
    let defaults = ShortcutBindings::defaults();
    let bindings = state.map_or(&defaults, |state| &state.bindings);
    let command = ShortcutCommandId::TerminalWindowClose;
    let parts = ShortcutParts::parse(bindings.shortcut(command));
    let mut keys = parts
        .modifiers
        .iter()
        .map(|modifier| match modifier {
            ShortcutModifier::Mod | ShortcutModifier::Meta => "cmd",
            ShortcutModifier::Ctrl => "ctrl",
            ShortcutModifier::Alt => "alt",
            ShortcutModifier::Shift => "shift",
        })
        .collect::<Vec<_>>();
    let key = parts.key.to_lowercase();
    keys.push(match key.as_str() {
        "arrowup" => "up",
        "arrowdown" => "down",
        "arrowleft" => "left",
        "arrowright" => "right",
        "" => return None,
        key => key,
    });
    let chord = keys.join("-");
    let binding = KeyBinding::load(&chord, Box::new(CloseWindow), None, false, None, cx).ok()?;
    let [key] = binding.keystrokes() else {
        return None;
    };
    let stroke = key.as_keystroke();
    let event = shortcut_event_from_keystroke(stroke);
    if is_terminal_tab_input(&event)
        || fixed_shortcut_action(stroke, cx).is_some()
        || is_blocked_shortcut_event(&event, ShortcutPlatform::Mac)
        || bindings.find_command_for_event(&event, ShortcutPlatform::Mac) != Some(command)
    {
        return None;
    }
    Some(binding)
}

pub(super) fn refresh_macos_menu(cx: &mut App) {
    if !cx.has_global::<MacosMenuBindings>() {
        return;
    }
    let close = close_window_binding(cx);
    let keymap = cx.key_bindings();
    let current = keymap.borrow();
    let previous = current.bindings_for_action(&CloseWindow).next();
    if previous.map(KeyBinding::keystrokes) != close.as_ref().map(KeyBinding::keystrokes) {
        // GPUI exposes keymap replacement through clear/bind. Keep every unrelated
        // binding in its original order, including terminal and editor bindings.
        let kept: Vec<_> = current
            .bindings()
            .filter(|binding| !binding.action().partial_eq(&CloseWindow))
            .cloned()
            .collect();
        drop(current);
        cx.clear_key_bindings();
        cx.bind_keys(kept.into_iter().chain(close.iter().cloned()));
    } else {
        drop(current);
    }
    #[cfg(target_os = "macos")]
    update_native_close_window_key(close.as_ref());
}

#[cfg(target_os = "macos")]
fn update_native_close_window_key(binding: Option<&KeyBinding>) {
    use objc2::{MainThreadMarker, runtime::NSObjectProtocol, sel};
    use objc2_app_kit::{NSApplication, NSEventModifierFlags};
    use objc2_foundation::NSString;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(item) = NSApplication::sharedApplication(mtm)
        .windowsMenu()
        .and_then(|menu| menu.itemWithTitle(&NSString::from_str(CLOSE_WINDOW_TITLE)))
    else {
        return;
    };

    let mut flags = NSEventModifierFlags::empty();
    let key = binding.map_or_else(String::new, |binding| {
        let stroke = &binding.keystrokes()[0];
        let modifiers = stroke.modifiers();
        flags.set(NSEventModifierFlags::Command, modifiers.platform);
        flags.set(NSEventModifierFlags::Control, modifiers.control);
        flags.set(NSEventModifierFlags::Option, modifiers.alt);
        flags.set(NSEventModifierFlags::Shift, modifiers.shift);
        native_menu_key(stroke.key())
    });
    if item.respondsToSelector(sel!(setAllowsAutomaticKeyEquivalentLocalization:)) {
        item.setAllowsAutomaticKeyEquivalentLocalization(false);
    }
    item.setKeyEquivalent(&NSString::from_str(&key));
    item.setKeyEquivalentModifierMask(flags);
}

#[cfg(target_os = "macos")]
fn native_menu_key(key: &str) -> String {
    use objc2_app_kit::{
        NSDownArrowFunctionKey, NSEndFunctionKey, NSF1FunctionKey, NSHelpFunctionKey,
        NSHomeFunctionKey, NSLeftArrowFunctionKey, NSPageDownFunctionKey, NSPageUpFunctionKey,
        NSRightArrowFunctionKey, NSUpArrowFunctionKey,
    };

    // AppKit wants Unicode key equivalents for named GPUI keys.
    let code = match key {
        "enter" => 0x0d,
        "tab" => 0x09,
        "space" => 0x20,
        "backspace" => 0x08,
        "escape" => 0x1b,
        "delete" => 0x7f,
        "up" => NSUpArrowFunctionKey,
        "down" => NSDownArrowFunctionKey,
        "left" => NSLeftArrowFunctionKey,
        "right" => NSRightArrowFunctionKey,
        "pageup" => NSPageUpFunctionKey,
        "pagedown" => NSPageDownFunctionKey,
        "home" => NSHomeFunctionKey,
        "end" => NSEndFunctionKey,
        "insert" => NSHelpFunctionKey,
        key => {
            let function = key
                .strip_prefix('f')
                .and_then(|number| number.parse::<u32>().ok());
            match function {
                Some(number @ 1..=35) => NSF1FunctionKey + number - 1,
                _ => return key.to_owned(),
            }
        }
    };
    char::from_u32(code)
        .expect("AppKit key equivalent")
        .to_string()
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
