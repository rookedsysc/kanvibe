//! 단축키 디스패치(계획 AD-10). 명령 정의와 판정은 `kanvibe_domain::shortcuts`가 갖고, 여기서는 GPUI 키 입력을
//! 그 판정에 넣어 GPUI `Action`으로 바꾼다.
//!
//! TS 앱은 Electron `before-input-event`가 터미널보다 먼저 일부 명령을 가로챘다. GPUI에서는 키 바인딩·포커스된 터미널보다
//! 먼저 도는 `App::intercept_keystrokes`가 그 자리다. 그래서 dock·탭·사용량 단축키는 터미널 키 컨텍스트에
//! 같은 조합의 바인딩이 있어도 앞선다. 사용자가 바꾼 조합은 AppSettings `shortcut_bindings`에서 읽는다.

use std::collections::HashSet;

use gpui_kit::{
    Action, App, Global, KeyBinding, KeyContext, Keystroke, KeystrokeEvent, NoAction, Subscription,
    Window, WindowId, actions,
};
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::{
    ShortcutBindings, ShortcutCommandId, resolve_terminal_tab_command,
};
use kanvibe_domain::shortcuts::key_event::{
    ModifierState, ShortcutKeyEvent, is_blocked_shortcut_event, is_terminal_tab_input,
    match_shortcut_event,
};
use kanvibe_domain::terminal_tabs::TerminalTabShortcutCommand;

use crate::services::AppServices;

actions!(
    kanvibe,
    [
        /// 작업 상세 AI 사용량 패널 열기·닫기
        ToggleTaskDetailUsage,
        /// 작업 PR을 브라우저로 열기. 링크가 없으면 찾아서 연다
        OpenTaskPullRequest,
        /// 작업 폴더를 VS Code로 열기
        OpenTaskInVsCode,
        /// 작업 폴더를 IntelliJ IDEA로 열기
        OpenTaskInIdea,
        /// 작업 빠른 검색
        OpenTaskSearch,
        /// 알림 센터 열기·닫기
        ToggleNotificationCenter,
        ToggleTaskList,
        /// 프로젝트 필터 열기
        OpenProjectFilter,
        /// 보드 데스크톱 필터 열기
        OpenDesktopFilter,
        /// 커맨드 팔레트
        OpenCommandPalette,
        /// 보드 찾기 바
        OpenBoardPageFind,
        /// 작업 생성 모달
        OpenCreateTask,
        /// 지금 경로로 새 창 열기
        OpenNewWindow,
        /// 현재 앱 창 닫기
        CloseWindow,
        /// 현재 창의 경로 데이터를 다시 읽기
        RefreshPage,
        /// 뒤로
        NavigateBack,
        /// 앞으로
        NavigateForward,
        /// 현재 pane 터미널·채팅 전환
        ToggleTerminalChat,
        ToggleTerminalKeyboardFocus,
    ]
);

/// 작업 상세 dock n번 항목 열기(`Mod+Alt+{n}`)
#[derive(Debug, Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = kanvibe, no_json)]
pub struct OpenTaskDetailDockItem {
    pub position: u8,
}

/// 터미널보다 먼저 가로챈 탭·창 명령
#[derive(Debug, Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = kanvibe, no_json)]
pub struct RunTerminalTabCommand {
    pub command: TerminalTabShortcutCommand,
}

/// GPUI의 기본 포커스 이동보다 앞서 현재 터미널에 전달할 키.
#[derive(Debug, Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = kanvibe, no_json)]
pub(crate) struct SendTerminalTab {
    pub(crate) keystroke: Keystroke,
}

/// 채팅 입력란에서 누른 멀티플렉서 prefix. 터미널에 넘기고 키보드를 터미널로 옮긴다
#[derive(Debug, Clone, PartialEq, gpui_kit::Action)]
#[action(namespace = kanvibe, no_json)]
pub struct SendTerminalPrefix {
    pub keystroke: Keystroke,
}

/// 터미널 뷰가 거는 키 컨텍스트. 앱 단축키 가로채기가 이 컨텍스트보다 먼저 돈다
pub const TERMINAL_KEY_CONTEXT: &str = "Terminal";
/// 채팅을 열어 둔 상태에서 키보드 입력을 터미널에 넘긴 경로
pub const TERMINAL_CHAT_INPUT_KEY_CONTEXT: &str = "TerminalChatInput";
/// 채팅 입력란이 터미널로 넘길 멀티플렉서 prefix 키를 싣는 키 컨텍스트 항목. 값은 공백으로 나눈 단축키 표기다
const TERMINAL_PREFIXES_CONTEXT_KEY: &str = "terminal_prefixes";
/// 작업 상세 화면이 거는 키 컨텍스트. TS가 URL로 하던 "작업 상세인가" 판정을 포커스 경로의 컨텍스트로 한다
pub const TASK_DETAIL_KEY_CONTEXT: &str = "TaskDetail";
/// diff 화면 파일 편집기가 거는 키 컨텍스트
pub const DIFF_FILE_EDITOR_KEY_CONTEXT: &str = "DiffFileEditor";
/// diff 화면 찾기 상자가 거는 키 컨텍스트
pub const FIND_WIDGET_KEY_CONTEXT: &str = "FindWidget";
/// 보드 한 줄 입력란이 거는 키 컨텍스트
pub const BOARD_TEXT_FIELD_KEY_CONTEXT: &str = "BoardTextField";
/// gpui-component `InputState`가 거는 키 컨텍스트
const COMPONENT_INPUT_KEY_CONTEXT: &str = "Input";
/// 글을 입력받는 요소의 키 컨텍스트. TS `shouldIgnoreGlobalShortcut`이 거르던 input·textarea(xterm 입력 textarea 포함)에 해당한다
const TEXT_ENTRY_KEY_CONTEXTS: [&str; 5] = [
    COMPONENT_INPUT_KEY_CONTEXT,
    BOARD_TEXT_FIELD_KEY_CONTEXT,
    DIFF_FILE_EDITOR_KEY_CONTEXT,
    FIND_WIDGET_KEY_CONTEXT,
    TERMINAL_KEY_CONTEXT,
];
/// 릴리스 알림 대화상자가 거는 키 컨텍스트
pub const RELEASE_DIALOG_KEY_CONTEXT: &str = "ReleaseDialog";
/// 자기 `on_key_down`에서 Tab·Shift+Tab을 처리하는 키 컨텍스트(입력칸 사이 이동, 들여쓰기, 대화상자 안 순환).
/// gpui-base `Root`는 `tab`을 창 전체 포커스 순회 action으로 묶어 두고 GPUI는 키 바인딩 action을 `on_key_down`보다 먼저
/// 실행하므로, 이 컨텍스트 안에서는 그 바인딩을 꺼서 포커스된 대화상자·입력칸이 Tab을 받게 한다
const TAB_HANDLING_KEY_CONTEXTS: [&str; 4] = [
    BOARD_TEXT_FIELD_KEY_CONTEXT,
    DIFF_FILE_EDITOR_KEY_CONTEXT,
    FIND_WIDGET_KEY_CONTEXT,
    RELEASE_DIALOG_KEY_CONTEXT,
];

/// 앱 전역 단축키 상태(AppSettings가 원천). 모든 창이 이 한 벌을 읽으므로 재배정은 열린 창 전부에 함께 적용된다
pub struct ShortcutState {
    pub bindings: ShortcutBindings,
    pub platform: ShortcutPlatform,
    /// 단축키 설정 화면이 조합을 녹화하는 중인 창. 그 창의 입력은 명령으로 해석하지 않는다(TS는 webContents id 집합)
    pub capturing_windows: HashSet<WindowId>,
}

impl Global for ShortcutState {}

/// 단축키 설정 화면이 녹화를 시작할 때 부른다
pub fn begin_shortcut_capture(window_id: WindowId, cx: &mut App) {
    if cx.has_global::<ShortcutState>()
        && cx
            .global_mut::<ShortcutState>()
            .capturing_windows
            .insert(window_id)
    {
        crate::app_menu::refresh_macos_menu(cx);
    }
}

/// 녹화를 끝내거나, 녹화하던 창이 닫히거나 다른 경로로 바뀔 때 부른다.
/// 표시가 남으면 그 창은 앱 단축키 가로채기를 통째로 잃는다
pub fn end_shortcut_capture(window_id: WindowId, cx: &mut App) {
    if cx.has_global::<ShortcutState>()
        && cx
            .global_mut::<ShortcutState>()
            .capturing_windows
            .remove(&window_id)
    {
        crate::app_menu::refresh_macos_menu(cx);
    }
}

/// 단축키 설정을 저장한 뒤 부른다. AppSettings `shortcut_bindings`를 다시 읽어 전역 상태를 바꾸고 열린 창을 모두 다시 그린다
pub fn reload_shortcut_bindings(cx: &mut App) {
    let bindings = cx.global::<AppServices>().shortcut_bindings();
    if cx.has_global::<ShortcutState>() {
        cx.global_mut::<ShortcutState>().bindings = bindings;
        crate::app_menu::refresh_macos_menu(cx);
    }
    cx.refresh_windows();
}

/// 가로챈 입력을 어떻게 다룰지. TS `before-input-event` 분기를 그대로 옮겼다
#[derive(Debug)]
pub enum ShortcutRouting {
    /// 터미널·키 바인딩보다 먼저 이 동작을 실행하고 키를 삼킨다
    Intercept(Box<dyn Action>),
    /// 포커스 경로가 이 동작을 받을 때만 실행한다(렌더러 keydown 처리에 해당)
    WhenHandled(Box<dyn Action>),
    /// 앱이 관여하지 않는다
    PassThrough,
}

impl PartialEq for ShortcutRouting {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Intercept(left), Self::Intercept(right))
            | (Self::WhenHandled(left), Self::WhenHandled(right)) => {
                left.partial_eq(right.as_ref())
            }
            (Self::PassThrough, Self::PassThrough) => true,
            _ => false,
        }
    }
}

/// GPUI 키 입력을 도메인 판정이 읽는 브라우저 `KeyboardEvent.key` 모양으로 바꾼다
pub fn shortcut_event_from_keystroke(keystroke: &Keystroke) -> ShortcutKeyEvent {
    let key = match keystroke.key.as_str() {
        "escape" => "Escape",
        "enter" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "delete" => "Delete",
        "space" => " ",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "home" => "Home",
        "end" => "End",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        other => other,
    };
    ShortcutKeyEvent {
        key: key.to_string(),
        modifiers: ModifierState {
            has_meta: keystroke.modifiers.platform,
            has_ctrl: keystroke.modifiers.control,
            has_alt: keystroke.modifiers.alt,
            // GPUI consumes Shift when it reports the resulting brace as the key.
            has_shift: keystroke.modifiers.shift || matches!(key, "{" | "}"),
        },
    }
}

/// 명령과 화면으로 처리 방식을 정한다
pub fn route_shortcut_command(
    command: ShortcutCommandId,
    is_task_detail_route: bool,
) -> ShortcutRouting {
    use ShortcutCommandId as Id;
    let always: Option<Box<dyn Action>> = match command {
        Id::BoardNotification => Some(Box::new(ToggleNotificationCenter)),
        Id::CreateTask => Some(Box::new(OpenCreateTask)),
        Id::CommandPalette => Some(Box::new(OpenCommandPalette)),
        Id::RefreshPage => Some(Box::new(RefreshPage)),
        Id::NewWindow => Some(Box::new(OpenNewWindow)),
        Id::TerminalWindowClose => Some(Box::new(CloseWindow)),
        _ => None,
    };
    if let Some(action) = always {
        return ShortcutRouting::Intercept(action);
    }
    if let Some(action) = task_detail_only_action(command).filter(|_| is_task_detail_route) {
        return ShortcutRouting::Intercept(action);
    }
    if let Some(tab_command) = resolve_terminal_tab_command(Some(command), is_task_detail_route) {
        return ShortcutRouting::Intercept(Box::new(RunTerminalTabCommand {
            command: tab_command,
        }));
    }
    renderer_action(command)
        .map(ShortcutRouting::WhenHandled)
        .unwrap_or(ShortcutRouting::PassThrough)
}

/// 작업 상세 밖에서 글 입력 요소에 포커스가 있으면 뒤로/앞으로 단축키를 그 요소에 넘긴다(TS `BoardCommandProvider`).
/// 작업 상세는 TS 캡처 단계 처리처럼 입력 중에도 이동한다
fn should_leave_history_shortcut_to_text_entry(
    command: ShortcutCommandId,
    is_task_detail_route: bool,
    context_stack: &[KeyContext],
) -> bool {
    let is_history_command = matches!(
        command,
        ShortcutCommandId::PageBack | ShortcutCommandId::PageForward
    );
    let is_text_entry_focused = context_stack.iter().any(|context| {
        TEXT_ENTRY_KEY_CONTEXTS
            .iter()
            .any(|text_entry_context| context.contains(text_entry_context))
    });
    is_history_command && !is_task_detail_route && is_text_entry_focused
}

/// 작업 상세에서만 터미널보다 앞서는 명령. 다른 화면에서 숫자 키를 삼키지 않게 화면을 먼저 본다
fn task_detail_only_action(command: ShortcutCommandId) -> Option<Box<dyn Action>> {
    if let Some(position) = command.task_detail_dock_index() {
        return Some(Box::new(OpenTaskDetailDockItem { position }));
    }
    match command {
        ShortcutCommandId::TerminalToggleChat => Some(Box::new(ToggleTerminalChat)),
        ShortcutCommandId::TerminalKeyboardFocus => Some(Box::new(ToggleTerminalKeyboardFocus)),
        ShortcutCommandId::TaskDetailUsage => Some(Box::new(ToggleTaskDetailUsage)),
        ShortcutCommandId::OpenPr => Some(Box::new(OpenTaskPullRequest)),
        ShortcutCommandId::OpenVscode => Some(Box::new(OpenTaskInVsCode)),
        ShortcutCommandId::OpenIdea => Some(Box::new(OpenTaskInIdea)),
        _ => None,
    }
}

/// TS 렌더러 keydown 리스너가 처리하던 명령
fn renderer_action(command: ShortcutCommandId) -> Option<Box<dyn Action>> {
    use ShortcutCommandId as Id;
    let action: Box<dyn Action> = match command {
        Id::TaskSearch => Box::new(OpenTaskSearch),
        Id::BoardProjectFilter => Box::new(OpenProjectFilter),
        Id::ToggleTaskList => Box::new(ToggleTaskList),
        Id::BoardDesktopFilter => Box::new(OpenDesktopFilter),
        Id::BoardPageFind => Box::new(OpenBoardPageFind),
        Id::PageBack => Box::new(NavigateBack),
        Id::PageForward => Box::new(NavigateForward),
        _ => return None,
    };
    Some(action)
}

/// 채팅 입력란에 걸 키 컨텍스트. prefix가 없으면 걸지 않는다
pub fn terminal_prefixes_key_context(prefixes: &[String]) -> Option<KeyContext> {
    if prefixes.is_empty() {
        return None;
    }
    let mut context = KeyContext::default();
    context.set(TERMINAL_PREFIXES_CONTEXT_KEY, prefixes.join(" "));
    Some(context)
}

fn is_terminal_prefix_event(
    event: &KeystrokeEvent,
    key_event: &ShortcutKeyEvent,
    platform: ShortcutPlatform,
) -> bool {
    event
        .context_stack
        .iter()
        .filter_map(|context| context.get(TERMINAL_PREFIXES_CONTEXT_KEY))
        .flat_map(|prefixes| prefixes.split(' '))
        .any(|prefix| match_shortcut_event(key_event, prefix, platform))
}

/// 앱 전역 키 가로채기를 건다. 반환값을 앱 수명 동안 붙잡아 두어야 한다
pub fn install_shortcut_dispatch(cx: &mut App) -> Subscription {
    leave_tab_to_tab_handling_contexts(cx);
    cx.intercept_keystrokes(handle_intercepted_keystroke)
}

/// Tab을 직접 처리하는 컨텍스트에서 `Root`의 Tab 순회 바인딩을 끈다(GPUI `NoAction`은 더 얕은 컨텍스트의 같은 키 바인딩을 가린다)
fn leave_tab_to_tab_handling_contexts(cx: &mut App) {
    let bindings = TAB_HANDLING_KEY_CONTEXTS.iter().flat_map(|context| {
        ["tab", "shift-tab"].map(|key| KeyBinding::new(key, NoAction, Some(context)))
    });
    cx.bind_keys(bindings);
}

#[derive(Clone, Copy)]
pub(crate) enum TextFieldMovement {
    Left,
    Right,
    PreviousWord,
    NextWord,
    Start,
    End,
}

pub(crate) fn text_field_movement(
    event: &ShortcutKeyEvent,
    platform: ShortcutPlatform,
) -> Option<TextFieldMovement> {
    use TextFieldMovement::*;

    let (plain, word, edge, word_movement, edge_movement) = match event.key.as_str() {
        "ArrowLeft" => (
            "ArrowLeft",
            "Alt+ArrowLeft",
            "Mod+ArrowLeft",
            PreviousWord,
            Start,
        ),
        "ArrowRight" => (
            "ArrowRight",
            "Alt+ArrowRight",
            "Mod+ArrowRight",
            NextWord,
            End,
        ),
        "ArrowUp" => ("Home", "Alt+ArrowUp", "Mod+ArrowUp", Start, Start),
        "ArrowDown" => ("End", "Alt+ArrowDown", "Mod+ArrowDown", End, End),
        "Home" => ("Home", "", "Mod+Home", Start, Start),
        "End" => ("End", "", "Mod+End", End, End),
        _ => return None,
    };
    let mut unshifted = event.clone();
    unshifted.modifiers.has_shift = false;
    let matches = |notation| match_shortcut_event(&unshifted, notation, platform);

    match event.key.as_str() {
        "ArrowLeft" | "ArrowRight" => {
            let character = if plain == "ArrowLeft" { Left } else { Right };
            if matches(plain) {
                return Some(character);
            }
            if matches(edge) {
                return Some(if platform == ShortcutPlatform::Mac {
                    edge_movement
                } else {
                    word_movement
                });
            }
            (matches(word) && (platform == ShortcutPlatform::Mac || event.modifiers.has_shift))
                .then_some(word_movement)
        }
        "ArrowUp" | "ArrowDown" => (platform == ShortcutPlatform::Mac
            && (matches(word) || matches(edge)))
        .then_some(edge_movement),
        _ => (matches(plain) || (platform != ShortcutPlatform::Mac && matches(edge)))
            .then_some(edge_movement),
    }
}

fn match_macos_korean_shift_command(
    state: &ShortcutState,
    key_event: &ShortcutKeyEvent,
) -> Option<ShortcutCommandId> {
    let modifiers = key_event.modifiers;
    if state.platform != ShortcutPlatform::Mac
        || !modifiers.has_meta
        || modifiers.has_ctrl
        || modifiers.has_alt
    {
        return None;
    }
    // GPUI can deliver a doubled Korean consonant with the Shift bit consumed.
    let (key, expected_command) = match (key_event.key.as_str(), modifiers.has_shift) {
        ("ㅉ", _) | ("ㅈ", true) => ("w", ShortcutCommandId::TerminalWindowClose),
        ("ㄲ", _) | ("ㄱ", true) => ("r", ShortcutCommandId::RefreshPage),
        ("ㅓ", true) => ("j", ShortcutCommandId::TerminalToggleChat),
        _ => return None,
    };
    let latin_event = ShortcutKeyEvent {
        key: key.into(),
        modifiers: ModifierState {
            has_shift: true,
            ..modifiers
        },
    };
    state
        .bindings
        .find_command_for_event(&latin_event, state.platform)
        .filter(|&command| command == expected_command)
}

fn handle_intercepted_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let key_event = shortcut_event_from_keystroke(&event.keystroke);
    // Tab은 앱 단축키가 아니라 포커스를 가진 쪽의 입력이다. 터미널이 받을 수 있을 때만 터미널로 보내고,
    // 그 밖에는 막지 않아 `TAB_HANDLING_KEY_CONTEXTS`의 대화상자·입력칸이나 `Root`의 포커스 순회가 처리하게 한다
    if is_terminal_tab_input(&key_event) {
        let tab = SendTerminalTab {
            keystroke: event.keystroke.clone(),
        };
        if window.is_action_available(&tab, cx) {
            window.dispatch_action(Box::new(tab), cx);
            cx.stop_propagation();
        }
        return;
    }
    if cx.try_global::<ShortcutState>().is_some_and(|state| {
        state
            .capturing_windows
            .contains(&window.window_handle().window_id())
    }) {
        return;
    }
    // 설치된 macOS 메뉴의 고정 키는 사용자 배정과 포커스된 터미널보다 우선한다.
    if let Some(action) = crate::app_menu::fixed_shortcut_action(&event.keystroke, cx) {
        window.dispatch_action(action.boxed_clone(), cx);
        cx.stop_propagation();
        return;
    }
    // 채팅 입력란에서 누른 멀티플렉서 prefix는 앱 단축키보다 앞서 터미널로 간다
    let platform = cx
        .try_global::<ShortcutState>()
        .map_or_else(ShortcutPlatform::current, |state| state.platform);
    if is_terminal_prefix_event(event, &key_event, platform) {
        let prefix = SendTerminalPrefix {
            keystroke: event.keystroke.clone(),
        };
        if window.is_action_available(&prefix, cx) {
            window.dispatch_action(Box::new(prefix), cx);
            cx.stop_propagation();
            return;
        }
    }
    let Some(state) = cx.try_global::<ShortcutState>() else {
        return;
    };
    let is_terminal_chat_input = !key_event.modifiers.has_meta
        && event
            .context_stack
            .iter()
            .any(|ctx| ctx.contains(TERMINAL_CHAT_INPUT_KEY_CONTEXT));
    if !is_terminal_chat_input && is_blocked_shortcut_event(&key_event, state.platform) {
        cx.stop_propagation();
        return;
    }
    use kanvibe_domain::shortcuts::bindings::ShortcutScope;
    let is_task_detail_route = event
        .context_stack
        .iter()
        .any(|ctx| ctx.contains(TASK_DETAIL_KEY_CONTEXT));
    let scope = if is_task_detail_route {
        ShortcutScope::TaskDetail
    } else if event
        .context_stack
        .iter()
        .any(|ctx| ctx.contains("BoardRoute"))
    {
        ShortcutScope::Board
    } else {
        ShortcutScope::Global
    };
    let Some(command) = state
        .bindings
        .find_command_in_scope(&key_event, state.platform, scope)
        .or_else(|| match_macos_korean_shift_command(state, &key_event))
    else {
        return;
    };
    if is_terminal_chat_input && command != ShortcutCommandId::TerminalKeyboardFocus {
        return;
    }
    if event.context_stack.iter().any(|context| {
        [
            BOARD_TEXT_FIELD_KEY_CONTEXT,
            FIND_WIDGET_KEY_CONTEXT,
            COMPONENT_INPUT_KEY_CONTEXT,
        ]
        .iter()
        .any(|name| context.contains(name))
    }) && (match_shortcut_event(&key_event, "Mod+A", state.platform)
        || text_field_movement(&key_event, state.platform).is_some())
    {
        return;
    }
    if should_leave_history_shortcut_to_text_entry(
        command,
        is_task_detail_route,
        &event.context_stack,
    ) {
        return;
    }
    if dispatch_shortcut_command(command, is_task_detail_route, window, cx) {
        cx.stop_propagation();
    }
}

/// 단축키와 커맨드 팔레트가 함께 쓰는 명령 실행. 포커스 경로로 동작을 보낸다. 실행했으면 `true`
pub fn dispatch_shortcut_command(
    command: ShortcutCommandId,
    is_task_detail_route: bool,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    match route_shortcut_command(command, is_task_detail_route) {
        ShortcutRouting::Intercept(action) => {
            window.dispatch_action(action, cx);
            true
        }
        ShortcutRouting::WhenHandled(action) if window.is_action_available(action.as_ref(), cx) => {
            window.dispatch_action(action, cx);
            true
        }
        ShortcutRouting::WhenHandled(_) | ShortcutRouting::PassThrough => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_domain::shortcuts::{defaults, key_event::capture_shortcut_from_event};

    fn keystroke(text: &'static str) -> Keystroke {
        Keystroke::parse(text).unwrap()
    }

    #[test]
    fn gpui_keystrokes_become_browser_style_key_events() {
        let event = shortcut_event_from_keystroke(&keystroke("ctrl-shift-["));
        assert_eq!(event.key, "[");
        assert!(event.modifiers.has_ctrl && event.modifiers.has_shift && !event.modifiers.has_meta);
        assert_eq!(
            shortcut_event_from_keystroke(&keystroke("escape")).key,
            "Escape"
        );
    }

    #[test]
    fn brace_events_keep_shift_in_dispatch_and_recording() {
        use ShortcutCommandId::*;
        let mut bindings = ShortcutBindings::defaults();
        for (key, shifted, history, tabs, chord) in [
            (
                "cmd-[",
                "cmd-{",
                PageBack,
                TerminalTabPrevious,
                "Mod+Shift+[",
            ),
            (
                "cmd-]",
                "cmd-}",
                PageForward,
                TerminalTabNext,
                "Mod+Shift+]",
            ),
        ] {
            let plain = shortcut_event_from_keystroke(&keystroke(key));
            let brace = shortcut_event_from_keystroke(&keystroke(shifted));
            let platform = ShortcutPlatform::Mac;
            assert_eq!(
                bindings.find_command_for_event(&plain, platform),
                Some(history)
            );
            assert_eq!(
                bindings.find_command_for_event(&brace, platform),
                Some(tabs)
            );
            assert_eq!(
                capture_shortcut_from_event(&brace, platform).as_deref(),
                Some(chord)
            );
            bindings.set_shortcut(tabs, "Mod+Alt+K");
            assert_eq!(bindings.find_command_for_event(&brace, platform), None);
            bindings.set_shortcut(tabs, chord);
        }
    }

    #[test]
    fn gpui_korean_keystrokes_preserve_the_reported_key_and_shift() {
        let double_jamo = shortcut_event_from_keystroke(&keystroke("cmd-ㅉ"));
        assert_eq!(double_jamo.key, "ㅉ");
        assert!(!double_jamo.modifiers.has_shift);

        let unshifted = shortcut_event_from_keystroke(&keystroke("cmd-ㅈ"));
        assert_eq!(unshifted.key, "ㅈ");
        assert!(!unshifted.modifiers.has_shift);

        let typed = shortcut_event_from_keystroke(&keystroke("ㅉ"));
        assert_eq!(typed.key, "ㅉ");
        assert!(!typed.modifiers.has_shift);

        for (keys, binding) in [("cmd-shift-ㅈ", "Mod+Shift+ㅈ"), ("cmd-ㅉ", "Mod+ㅉ")] {
            let event = shortcut_event_from_keystroke(&keystroke(keys));
            assert_eq!(
                capture_shortcut_from_event(&event, ShortcutPlatform::Mac).as_deref(),
                Some(binding)
            );
        }
    }

    #[test]
    fn korean_window_close_fallback_requires_macos_and_the_configured_close_binding() {
        let mut state = ShortcutState {
            bindings: ShortcutBindings::defaults(),
            platform: ShortcutPlatform::Mac,
            capturing_windows: HashSet::new(),
        };
        for keys in ["cmd-ㅈ", "ctrl-shift-ㅈ", "cmd-ctrl-ㅉ", "cmd-alt-ㅉ", "ㅉ"] {
            let event = shortcut_event_from_keystroke(&keystroke(keys));
            assert_eq!(
                match_macos_korean_shift_command(&state, &event),
                None,
                "{keys}"
            );
        }

        let chat = shortcut_event_from_keystroke(&keystroke("cmd-shift-ㅓ"));
        assert_eq!(
            match_macos_korean_shift_command(&state, &chat),
            Some(ShortcutCommandId::TerminalToggleChat)
        );
        let unshifted = shortcut_event_from_keystroke(&keystroke("cmd-ㅓ"));
        assert_eq!(match_macos_korean_shift_command(&state, &unshifted), None);
        let event = shortcut_event_from_keystroke(&keystroke("cmd-ㅉ"));
        state.platform = ShortcutPlatform::Linux;
        assert_eq!(match_macos_korean_shift_command(&state, &event), None);

        state.platform = ShortcutPlatform::Mac;
        state
            .bindings
            .set_shortcut(ShortcutCommandId::TerminalWindowClose, "Mod+Shift+Q");
        assert_eq!(match_macos_korean_shift_command(&state, &event), None);

        state.bindings.set_shortcut(
            ShortcutCommandId::BoardNotification,
            defaults::TERMINAL_WINDOW_CLOSE,
        );
        assert_eq!(match_macos_korean_shift_command(&state, &event), None);
    }

    fn focus_path(contexts: &[&str]) -> Vec<KeyContext> {
        contexts
            .iter()
            .map(|context| KeyContext::parse(context).unwrap())
            .collect()
    }

    #[test]
    fn history_shortcuts_stay_with_the_diff_editor_outside_task_detail() {
        let diff_editor_focus = focus_path(&["KanvibeWindow", DIFF_FILE_EDITOR_KEY_CONTEXT]);

        for command in [ShortcutCommandId::PageBack, ShortcutCommandId::PageForward] {
            assert!(should_leave_history_shortcut_to_text_entry(
                command,
                false,
                &diff_editor_focus
            ));
        }
    }

    #[test]
    fn history_shortcuts_stay_with_text_inputs_outside_task_detail() {
        for text_entry_context in [
            COMPONENT_INPUT_KEY_CONTEXT,
            BOARD_TEXT_FIELD_KEY_CONTEXT,
            FIND_WIDGET_KEY_CONTEXT,
            TERMINAL_KEY_CONTEXT,
        ] {
            let focus = focus_path(&["KanvibeWindow", text_entry_context]);

            assert!(should_leave_history_shortcut_to_text_entry(
                ShortcutCommandId::PageBack,
                false,
                &focus
            ));
        }
    }

    #[test]
    fn history_shortcuts_navigate_when_no_text_entry_is_focused() {
        let board_focus = focus_path(&["KanvibeWindow", "BoardRoute"]);

        assert!(!should_leave_history_shortcut_to_text_entry(
            ShortcutCommandId::PageBack,
            false,
            &board_focus
        ));
    }

    #[test]
    fn task_detail_history_shortcuts_navigate_even_from_text_entry() {
        let task_detail_terminal_focus = focus_path(&[
            "KanvibeWindow",
            TASK_DETAIL_KEY_CONTEXT,
            TERMINAL_KEY_CONTEXT,
        ]);

        assert!(!should_leave_history_shortcut_to_text_entry(
            ShortcutCommandId::PageBack,
            true,
            &task_detail_terminal_focus
        ));
    }

    #[test]
    fn other_commands_ignore_text_entry_focus_here() {
        let input_focus = focus_path(&["KanvibeWindow", COMPONENT_INPUT_KEY_CONTEXT]);

        assert!(!should_leave_history_shortcut_to_text_entry(
            ShortcutCommandId::CommandPalette,
            false,
            &input_focus
        ));
    }

    #[test]
    fn dock_numbers_are_intercepted_only_on_task_detail() {
        let dock = ShortcutCommandId::TaskDetailDock3;
        assert_eq!(
            route_shortcut_command(dock, true),
            ShortcutRouting::Intercept(Box::new(OpenTaskDetailDockItem { position: 3 }))
        );
        assert_eq!(
            route_shortcut_command(dock, false),
            ShortcutRouting::PassThrough
        );
    }

    #[test]
    fn open_commands_run_only_on_task_detail_ahead_of_the_terminal() {
        let open_commands: [(ShortcutCommandId, Box<dyn Action>); 3] = [
            (ShortcutCommandId::OpenPr, Box::new(OpenTaskPullRequest)),
            (ShortcutCommandId::OpenVscode, Box::new(OpenTaskInVsCode)),
            (ShortcutCommandId::OpenIdea, Box::new(OpenTaskInIdea)),
        ];
        for (command, action) in open_commands {
            assert_eq!(
                route_shortcut_command(command, true),
                ShortcutRouting::Intercept(action)
            );
            assert_eq!(
                route_shortcut_command(command, false),
                ShortcutRouting::PassThrough
            );
        }
    }

    #[test]
    fn tab_commands_outside_task_detail_only_close_the_window() {
        assert_eq!(
            route_shortcut_command(ShortcutCommandId::TerminalTabClose, false),
            ShortcutRouting::Intercept(Box::new(RunTerminalTabCommand {
                command: TerminalTabShortcutCommand::CloseWindow
            }))
        );
        assert_eq!(
            route_shortcut_command(ShortcutCommandId::TerminalTabNew, false),
            ShortcutRouting::PassThrough
        );
        assert_eq!(
            route_shortcut_command(ShortcutCommandId::TerminalTabClose, true),
            ShortcutRouting::Intercept(Box::new(RunTerminalTabCommand {
                command: TerminalTabShortcutCommand::CloseTab
            }))
        );
    }

    #[test]
    fn notification_create_palette_and_new_window_are_always_intercepted() {
        for command in [
            ShortcutCommandId::BoardNotification,
            ShortcutCommandId::CreateTask,
            ShortcutCommandId::CommandPalette,
            ShortcutCommandId::NewWindow,
        ] {
            assert!(matches!(
                route_shortcut_command(command, false),
                ShortcutRouting::Intercept(_)
            ));
        }
        assert_eq!(
            route_shortcut_command(ShortcutCommandId::PageBack, false),
            ShortcutRouting::WhenHandled(Box::new(NavigateBack))
        );
    }
}
