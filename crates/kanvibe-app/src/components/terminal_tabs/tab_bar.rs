//! 터미널 탭 바(TS `TerminalTabBar`). tmux window·zellij tab·terminal 탭을 같은 모양으로 그리고,
//! 조작은 모두 `TabCommand`로 보낸다. 창 이름과 앞 다섯 개의 이동 단축키를 툴팁에 보인다.

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_domain::i18n::Translator;
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::ShortcutCommandId;
use kanvibe_domain::shortcuts::notation::format_shortcut_for_display;
use kanvibe_domain::terminal_tabs::TerminalTab;

use super::tab_panes::{PaneChips, TabPanePreview, pane_preview_tooltip, render_pane_chips};
use super::{
    TabCommand, TerminalTabsController, TerminalTabsEvent, TerminalTabsState, renamed_tab_name,
};
use crate::components::tooltip::text_tooltip;
use crate::components::{TailwindText, focus_ring};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::shortcuts::ShortcutState;
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

/// 단축키 표기를 붙이는 탭 수(`TERMINAL_TAB_SHORTCUT_INDEXES`)
const SHORTCUT_TAB_COUNT: usize = 5;

/// 끌고 있는 탭
#[derive(Debug, Clone)]
pub struct DraggedTab {
    pub tab_id: String,
    pub name: SharedString,
}

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<ThemeTokens>();
        div()
            .rounded(radius::MD)
            .px(spacing(3.0))
            .py(spacing(1.0))
            .text_scale(text_scale::XS)
            .css_weight(600)
            .bg(theme.task_tabs().selected)
            .text_color(theme.task_tabs().foreground)
            .child(self.name.clone())
    }
}

/// 이름 없는 창과 멀티플렉서가 붙인 순번을 작업 세션/셸로 표시한다.
pub(super) fn window_label(name: &str, index: usize, translator: &Translator) -> String {
    if !name.trim().is_empty() && name != index.to_string() && name != (index + 1).to_string() {
        return name.to_owned();
    }
    if index == 0 {
        translator.translate("taskSessionTab")
    } else {
        translator.translate_with("shellWindowTab", &[("index", &(index + 1).to_string())])
    }
}

/// 두 개 이상으로 나뉜 탭의 pane
fn split_panes<'a>(tabs: &'a TerminalTabsState, tab: &TerminalTab) -> Option<&'a [super::TabPane]> {
    tabs.panes_by_tab
        .get(&tab.id)
        .map(Vec::as_slice)
        .filter(|panes| panes.len() > 1)
}

/// 앞 5개 탭의 이동 단축키 표기
pub fn tab_shortcut_label(index: usize, state: &ShortcutState) -> Option<String> {
    if index >= SHORTCUT_TAB_COUNT {
        return None;
    }
    let command = ShortcutCommandId::terminal_tab(index as u8 + 1)?;
    Some(format_shortcut_for_display(
        state.bindings.shortcut(command),
        state.platform,
    ))
}

impl Render for TerminalTabsController {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let tabs = &self.state;
        // 탭만 가로로 굴리고 `+`는 그 밖에 둔다. 탭이 많아도 `+`가 보이고 오른쪽 세션 표시를 덮지 않는다
        let mut strip = div()
            .id("terminal-tab-strip")
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(3.0))
            .overflow_x_scroll();
        for (index, tab) in tabs.tabs.iter().enumerate() {
            strip = strip.child(self.render_tab(&theme, tabs, tab, index, cx));
        }
        div()
            .id("terminal-tab-bar")
            .tab_group()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(3.0))
            .child(strip.children(self.trailing_tabs.clone()))
            .child(render_new_tab_button(
                &theme,
                tabs,
                self.is_create_slow,
                &self.translator,
                cx,
            ))
            .children(render_tab_action_error(
                &theme,
                tabs,
                &self.translator,
                &self.common,
                cx,
            ))
    }
}

impl TerminalTabsController {
    fn render_tab(
        &self,
        theme: &ThemeTokens,
        tabs: &TerminalTabsState,
        tab: &TerminalTab,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_busy = tabs.pending.as_ref().and_then(TabCommand::tab_id) == Some(tab.id.as_str());
        let colors = theme.task_tabs();
        let label = window_label(&tab.name, index, &self.translator);
        let title = match tab_shortcut_label(index, cx.global::<ShortcutState>()) {
            Some(shortcut) => format!("{} ({shortcut})", tab.name),
            None => tab.name.clone(),
        };
        let tab_id = tab.id.clone();
        let is_tab_active = tab.is_active;
        let is_active = is_tab_active && !self.is_selection_elsewhere;
        let split = split_panes(tabs, tab);
        // 지금 보이는 탭의 pane은 탭 박스 안에 칩으로 펼쳐 바로 고르게 한다. 나뉘지 않은 탭은 고를 pane이 없다
        let chip_panes = split.filter(|_| is_active);
        // 채팅 탭이 보이는 동안에는 채팅 탭의 닫기가 보이는 탭을 닫으므로, 숨은 터미널 탭에는 닫기를 두지 않는다
        let has_group_close = is_active && tabs.tabs.len() > 1;
        let ring = focus_ring(theme);
        let mut element = div()
            .id(SharedString::from(format!("terminal-tab-{}", tab.id)))
            .group("terminal-tab")
            .tab_index(0)
            .role(gpui_kit::Role::Tab)
            .aria_selected(is_active)
            .aria_label(label.clone())
            .focus_visible(move |style| style.shadow(ring))
            .relative()
            .flex()
            .flex_none()
            .h(px(28.0))
            .min_w(px(44.0))
            .items_center()
            .gap(px(5.0))
            .rounded(px(5.0))
            .px(px(7.0))
            .text_scale(text_scale::XS)
            .css_weight(if is_active { 600 } else { 400 })
            .text_color(if is_active {
                colors.foreground
            } else {
                colors.secondary
            })
            .cursor_pointer();
        // 지금 탭은 brand 틴트 상자와 왼쪽 막대로 감싸, 안에 펼친 pane 칩까지 한 묶음으로 읽히게 한다
        element = match is_active {
            true => element
                .bg(theme.brand.subtle)
                .border_1()
                .border_color(theme.border.brand)
                .child(render_group_marker(theme)),
            false => {
                element.hover(move |style| style.bg(colors.selected).text_color(colors.foreground))
            }
        };
        // 칩을 품은 탭은 칩만큼 넓어지고, 이름은 `render_tab_name`이 따로 줄인다
        element = match chip_panes {
            Some(_) => element.pr(px(4.0)),
            None => element.max_w(px(220.0)),
        };
        if is_busy {
            element = element.opacity(0.6);
        }
        // 다른 나뉜 탭은 이름 대신 분할 미리보기를 띄운다. 칸을 눌러 그 pane으로 바로 간다.
        // 지금 탭은 칩이 이미 pane을 보여 주고, 미리보기가 뜨면 칩을 덮는다
        element = match split.filter(|_| !is_active) {
            Some(panes) => element.hoverable_tooltip(pane_preview_tooltip(TabPanePreview {
                controller: cx.entity().downgrade(),
                tab_id: tab.id.clone(),
                title,
                panes: panes.to_vec(),
                active_pane_id: self.active_pane_id.clone().filter(|_| is_tab_active),
            })),
            None => element.tooltip(text_tooltip(title)),
        };
        element
            .child(
                gpui_kit::svg()
                    .path(gpui_kit::assets::IconName::SquareTerminal.path())
                    .size(px(14.0))
                    .flex_none()
                    .text_color(if is_active {
                        colors.foreground
                    } else {
                        colors.secondary
                    }),
            )
            .child(self.render_tab_name(tab, label, chip_panes.is_some(), cx))
            .children(
                split
                    .filter(|_| !is_active)
                    .map(|panes| render_pane_count(theme, panes.len())),
            )
            .children(chip_panes.map(|panes| {
                let chips = PaneChips {
                    tab_id: &tab.id,
                    panes,
                    active_pane_id: self.active_pane_id.as_deref(),
                    closing_pane_id: self.closing_pane_id.as_deref(),
                    translator: &self.translator,
                };
                render_pane_chips(theme, chips, cx)
            }))
            .children(has_group_close.then(|| {
                let pane_count = split.map_or(1, <[_]>::len);
                render_group_close_button(tab, pane_count, &self.translator, theme, cx)
            }))
            .children(
                (!is_active && self.rename.as_ref().is_none_or(|(id, _)| id != &tab.id)).then(
                    || {
                        // 자리를 늘 비워 두고 마우스를 올릴 때만 보여, 이름과 이웃 탭 위치가 움직이지 않는다
                        render_hover_close_button(tab, &self.translator, theme, cx)
                    },
                ),
            )
            .child(qa_target_layer(QaTargetDescription {
                role: "tab",
                name: tab.name.clone().into(),
                text: tab.name.clone().into(),
            }))
            .on_click(
                cx.listener(move |tabs, event: &gpui_kit::ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        tabs.begin_rename(&tab_id, window, cx);
                        return;
                    }
                    if !is_tab_active {
                        tabs.run_command(TabCommand::Select(tab_id.clone()), cx);
                    }
                    if tabs.is_selection_elsewhere {
                        cx.emit(TerminalTabsEvent::TerminalReselected);
                    }
                }),
            )
            .on_drag(
                DraggedTab {
                    tab_id: tab.id.clone(),
                    name: tab.name.clone().into(),
                },
                |dragged, _, _, cx| cx.new(|_| dragged.clone()),
            )
            .on_drop(cx.listener(move |tabs, dragged: &DraggedTab, _, cx| {
                let is_same_tab = tabs
                    .state
                    .tabs
                    .get(index)
                    .is_some_and(|target| target.id == dragged.tab_id);
                if !is_same_tab {
                    tabs.run_command(TabCommand::Move(dragged.tab_id.clone(), index), cx);
                }
            }))
            .into_any_element()
    }

    fn render_tab_name(
        &self,
        tab: &TerminalTab,
        label: String,
        has_chips: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some((_, input)) = self.rename.as_ref().filter(|(id, _)| *id == tab.id) {
            let theme = *cx.global::<ThemeTokens>();
            // Esc는 이 입력란에서 받아 변경 요청 없이 이름 바꾸기를 그만둔다(TS `onKeyDown` Escape)
            return div()
                .w(px(128.0))
                .on_key_down(cx.listener(|tabs, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "escape" && tabs.cancel_rename(cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(Input::new(input))
                .text_color(theme.task_tabs().foreground)
                .into_any_element();
        }
        let name = div().min_w_0().truncate().child(label);
        // 칩을 품은 탭은 탭 폭을 막지 않으므로, 긴 이름이 칩을 밀어내지 않게 이름만 줄인다
        match has_chips {
            true => name.max_w(px(160.0)).into_any_element(),
            false => name.into_any_element(),
        }
    }

    fn begin_rename(&mut self, tab_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.state.tabs.iter().find(|tab| tab.id == tab_id) else {
            return;
        };
        let name = SharedString::from(tab.name.clone());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        let renaming_tab = tab_id.to_string();
        self._rename_events = Some(cx.subscribe(&input, move |tabs, input, event, cx| {
            tabs.handle_rename_event(&renaming_tab, &input, event, cx)
        }));
        self.rename = Some((tab_id.to_string(), input));
        cx.notify();
    }

    fn handle_rename_event(
        &mut self,
        tab_id: &str,
        input: &Entity<InputState>,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            return;
        }
        let draft = input.read(cx).value().to_string();
        self.rename = None;
        if let Some(name) = renamed_tab_name(&self.state.tabs, tab_id, &draft) {
            self.run_command(TabCommand::Rename(tab_id.to_string(), name), cx);
        }
        cx.emit(TerminalTabsEvent::RenameEnded);
        cx.notify();
    }

    /// 이름 바꾸기를 그만둔다(변경 요청을 보내지 않는다). 입력란이 열려 있지 않았으면 `false`
    pub fn cancel_rename(&mut self, cx: &mut Context<Self>) -> bool {
        if self.rename.take().is_none() {
            return false;
        }
        self._rename_events = None;
        cx.emit(TerminalTabsEvent::RenameEnded);
        cx.notify();
        true
    }
}

/// 지금 탭 상자 왼쪽의 brand 막대. 상자 배경이 옅어도 지금 탭이 어디서 시작하는지 보인다
fn render_group_marker(theme: &ThemeTokens) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(3.0))
        .rounded_l(px(5.0))
        .bg(theme.brand.primary)
}

/// 다른 나뉜 탭 이름 뒤의 pane 수. 탭을 고르지 않아도 몇 개로 나뉘었는지 보인다
fn render_pane_count(theme: &ThemeTokens, pane_count: usize) -> impl IntoElement {
    div()
        .flex_none()
        .min_w(px(16.0))
        .h(px(16.0))
        .px(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme.button_neutral.base)
        .text_size(px(10.0))
        .css_weight(600)
        .text_color(theme.text.secondary)
        .child(pane_count.to_string())
}

/// 탭 닫기 이름. 나뉜 탭은 pane이 함께 닫힌다는 것을 이름과 툴팁에 적는다
fn tab_close_label(translator: &Translator, tab_name: &str, pane_count: usize) -> String {
    match pane_count > 1 {
        true => translator.translate_with(
            "closeTerminalTabWithPanes",
            &[("name", tab_name), ("count", &pane_count.to_string())],
        ),
        false => translator.translate_with("closeTerminalTab", &[("name", tab_name)]),
    }
}

/// 지금 탭 상자 안 오른쪽 끝의 탭 닫기. 테두리 있는 버튼으로 칩 안의 pane 닫기와 구분한다
fn render_group_close_button(
    tab: &TerminalTab,
    pane_count: usize,
    translator: &Translator,
    theme: &ThemeTokens,
    cx: &mut Context<TerminalTabsController>,
) -> impl IntoElement {
    let label = tab_close_label(translator, &tab.name, pane_count);
    let danger = gpui_kit::Rgba {
        a: 0.22,
        ..theme.status.error
    };
    let danger_edge = gpui_kit::Rgba {
        a: 0.7,
        ..theme.status.error
    };
    let inverse = theme.text.inverse;
    let button = render_close_button(tab, label, theme, cx)
        .size(px(22.0))
        .border_1()
        .border_color(theme.border.strong)
        .bg(theme.background.surface)
        .text_color(theme.text.secondary)
        .hover(move |style| {
            style
                .bg(danger)
                .border_color(danger_edge)
                .text_color(inverse)
        });
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .child(div().w(px(1.0)).h(px(16.0)).bg(theme.border.strong))
        .child(button)
}

/// 다른 탭의 닫기. 이름 뒤 자리에 두고 마우스를 올릴 때만 보인다
fn render_hover_close_button(
    tab: &TerminalTab,
    translator: &Translator,
    theme: &ThemeTokens,
    cx: &mut Context<TerminalTabsController>,
) -> impl IntoElement {
    let colors = theme.task_tabs();
    let label = tab_close_label(translator, &tab.name, 1);
    let danger = gpui_kit::Rgba {
        a: 0.28,
        ..theme.status.error
    };
    let inverse = theme.text.inverse;
    render_close_button(tab, label, theme, cx)
        .size(px(16.0))
        .mr(px(-3.0))
        .text_color(colors.secondary)
        .opacity(0.0)
        .group_hover("terminal-tab", |style| style.opacity(1.0))
        .hover(move |style| style.bg(danger).text_color(inverse))
}

/// 대상 창의 프로세스를 확인하고 닫는다. 지금 탭과 다른 탭이 같은 동작을 쓰고, 크기와 색은 부르는 쪽이 정한다
fn render_close_button(
    tab: &TerminalTab,
    label: String,
    theme: &ThemeTokens,
    cx: &mut Context<TerminalTabsController>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let tab_id = tab.id.clone();
    let ring = focus_ring(theme);
    div()
        .id(SharedString::from(format!("terminal-tab-close-{}", tab.id)))
        .tab_index(0)
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .focus_visible(move |style| style.opacity(1.0).shadow(ring))
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .cursor_pointer()
        .text_size(px(13.0))
        .tooltip(text_tooltip(label.clone()))
        .child("×")
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.into(),
            text: "×".into(),
        }))
        .on_click(cx.listener(move |tabs, _, window, cx| {
            cx.stop_propagation();
            tabs.close_tab(&tab_id, window, cx);
        }))
}

/// `shrink-0 rounded-md px-2 py-1 text-xs text-terminal-text hover:bg-white/10`. 명령 처리 중에는 막는다
fn render_new_tab_button(
    theme: &ThemeTokens,
    tabs: &TerminalTabsState,
    is_create_slow: bool,
    translator: &Translator,
    cx: &mut Context<TerminalTabsController>,
) -> impl IntoElement {
    let label = translator.translate("newTerminalTab");
    let colors = theme.task_tabs();
    let is_disabled = tabs.pending.is_some();
    // 추가가 오래 걸릴 때만 `+` 대신 진행 표시를 보인다(TS `aria-busy`). 금방 끝나는 추가에서는 `+`가 깜빡이지 않는다
    let glyph = match tabs.pending {
        Some(TabCommand::Create) if is_create_slow => "…",
        _ => "+",
    };
    let mut button = div()
        .id("terminal-tab-new")
        .relative()
        .flex_none()
        .size(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .text_size(px(16.0))
        .text_color(colors.secondary)
        .tooltip(text_tooltip(label.clone()))
        .child(glyph)
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.into(),
            text: glyph.into(),
        }));
    if is_disabled {
        button = button.opacity(0.6);
    } else {
        button = button
            .cursor_pointer()
            .hover(move |style| style.bg(colors.selected))
            .on_click(cx.listener(|tabs, _, _, cx| tabs.run_command(TabCommand::Create, cx)));
    }
    button
}

fn render_tab_action_error(
    theme: &ThemeTokens,
    tabs: &TerminalTabsState,
    translator: &Translator,
    common: &Translator,
    cx: &mut Context<TerminalTabsController>,
) -> Option<AnyElement> {
    let reason = tabs.action_error.as_ref()?;
    let retry_label = common.translate("retry");
    Some(
        div()
            .ml(spacing(2.0))
            .flex()
            .flex_none()
            .items_center()
            .gap(spacing(1.5))
            .text_scale(text_scale::PX_11)
            .text_color(theme.status.error)
            .child(render_tab_action_message(translator.translate_with(
                "terminalTabActionFailed",
                &[("reason", reason)],
            )))
            .child(
                div()
                    .id("terminal-tab-retry")
                    .relative()
                    .rounded(radius::BASE)
                    .px(spacing(1.5))
                    .py(spacing(0.5))
                    .css_weight(500)
                    .text_color(theme.terminal.text)
                    .cursor_pointer()
                    .child(retry_label.clone())
                    .child(qa_target_layer(QaTargetDescription {
                        role: "button",
                        name: retry_label.clone().into(),
                        text: retry_label.into(),
                    }))
                    .on_click(cx.listener(|tabs, _, _, cx| tabs.retry_command(cx))),
            )
            .into_any_element(),
    )
}

/// `max-w-64 truncate` 실패 사유(TS `role="alert"`)
fn render_tab_action_message(message: String) -> impl IntoElement {
    div()
        .relative()
        .max_w(px(256.0))
        .truncate()
        .child(message.clone())
        .child(qa_target_layer(QaTargetDescription {
            role: "alert",
            name: message.clone().into(),
            text: message.into(),
        }))
}

/// 앱 컨텍스트가 필요 없는 확인 질문 문구(TS `terminalTabCloseConfirm`)
pub fn tab_close_confirm_message(
    translator: &Translator,
    process_names: Option<&[String]>,
    close_window_shortcut: &str,
    platform: ShortcutPlatform,
) -> String {
    let processes = match process_names.filter(|names| !names.is_empty()) {
        Some(names) => names.join(", "),
        None => translator.translate("terminalTabProcessesUnknown"),
    };
    translator.translate_with(
        "terminalTabCloseConfirm",
        &[
            ("processes", &processes),
            (
                "shortcut",
                &format_shortcut_for_display(close_window_shortcut, platform),
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_domain::i18n::Locale;
    use kanvibe_domain::shortcuts::bindings::ShortcutBindings;

    #[test]
    fn numeric_and_unnamed_windows_get_descriptive_labels_custom_names_are_preserved() {
        let tr = Translator::new(Locale::Ko, "taskDetail");
        assert_eq!(window_label("1", 0, &tr), "작업 세션");
        assert_eq!(window_label("", 1, &tr), "셸 2");
        assert_eq!(window_label("logs", 2, &tr), "logs");
        assert_eq!(window_label("2026", 0, &tr), "2026");
    }

    fn shortcut_state(platform: ShortcutPlatform) -> ShortcutState {
        ShortcutState {
            bindings: ShortcutBindings::defaults(),
            platform,
            capturing_windows: Default::default(),
        }
    }

    #[test]
    fn first_five_tabs_show_their_move_shortcut() {
        let state = shortcut_state(ShortcutPlatform::Linux);
        assert_eq!(tab_shortcut_label(0, &state).as_deref(), Some("Ctrl+1"));
        assert_eq!(tab_shortcut_label(4, &state).as_deref(), Some("Ctrl+5"));
    }

    #[test]
    fn sixth_tab_and_later_have_no_shortcut_hint() {
        let state = shortcut_state(ShortcutPlatform::Linux);
        assert_eq!(tab_shortcut_label(5, &state), None);
    }

    #[test]
    fn closing_a_split_tab_says_how_many_panes_close_with_it() {
        let translator = Translator::new(Locale::Ko, "taskDetail");
        assert_eq!(
            tab_close_label(&translator, "bash", 2),
            "bash 탭 닫기 (pane 2개 함께 닫힘)"
        );
        assert_eq!(tab_close_label(&translator, "bash", 1), "bash 탭 닫기");
        assert_eq!(tab_close_label(&translator, "bash", 0), "bash 탭 닫기");
    }

    #[test]
    fn close_confirmation_lists_processes_or_says_unknown() {
        let translator = Translator::new(Locale::Ko, "taskDetail");
        let names = vec!["vim".to_string(), "node".to_string()];
        let message = tab_close_confirm_message(
            &translator,
            Some(&names),
            "Mod+Shift+W",
            ShortcutPlatform::Linux,
        );
        assert!(message.contains("vim, node"), "{message}");
        let unknown =
            tab_close_confirm_message(&translator, None, "Mod+Shift+W", ShortcutPlatform::Linux);
        assert!(unknown.contains(&translator.translate("terminalTabProcessesUnknown")));
    }
}
