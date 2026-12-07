//! AI 대화 기록의 에이전트 필터. 보드의 데스크톱 필터처럼 버튼을 누르면 체크 메뉴가 열리고, 여러 에이전트를 함께 고른다.
//! 메뉴는 고른 뒤에도 열려 있고, 바깥을 누르거나 Esc를 누르면 닫히며 포커스는 메뉴를 열기 전 자리로 돌아간다.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window,
    anchored, deferred, div, px, svg,
};
use kanvibe_ai::providers::AiSessionProvider;

use super::InlineAiChatView;
use crate::components::TailwindText;
use crate::components::popover::{POPOVER_LAYER_PRIORITY, PopoverTriggerBounds};
use crate::qa::targets::{QaTargetDescription, qa_button_layer, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};
use crate::views::board::{chevron, desktop_checkbox, popover_shell, tool_icon, toolbar_button};
use crate::views::task_detail::ai_provider_icon::{ai_provider_icon, has_provider_logo};

/// 메뉴 폭. 기록 목록(288px)에서 좌우 들임을 뺀 폭이다
const MENU_WIDTH: f32 = 264.0;
/// 필터 버튼과 로고가 없는 에이전트 행에 쓰는 아이콘
const AGENT_ICON_PATH: &str = "icons/bot.svg";
const ROW_ICON_SIZE: f32 = 16.0;

/// 메뉴 한 줄. `None`은 맨 위 "전체 에이전트"다
type AgentMenuRow = Option<(AiSessionProvider, usize)>;

pub(super) struct AgentFilterMenu {
    is_open: bool,
    /// 키보드로 옮겨 간 행 순번(0은 "전체 에이전트")
    highlight: usize,
    is_keyboard_navigated: bool,
    focus_handle: FocusHandle,
    return_focus: Option<FocusHandle>,
    trigger_bounds: PopoverTriggerBounds,
}

impl AgentFilterMenu {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            is_open: false,
            highlight: 0,
            is_keyboard_navigated: false,
            focus_handle: cx.focus_handle(),
            return_focus: None,
            trigger_bounds: PopoverTriggerBounds::default(),
        }
    }
}

impl InlineAiChatView {
    pub(super) fn render_agent_filter(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = self.agent_filter_label();
        let aria_label = self.translator.translate("aiSessions.agentFilter");
        let is_open = self.agent_menu.is_open;
        let trigger = toolbar_button("ai-chat-agent-filter", &label, theme)
            .aria_label(aria_label.clone())
            .aria_expanded(is_open)
            .w_full()
            .min_w_0()
            .when(is_open, |el| {
                el.border_color(theme.brand.primary)
                    .child(self.agent_menu.trigger_bounds.layer())
            })
            .when(!self.state.active_providers.is_empty(), |el| {
                el.text_color(theme.brand.accent_text)
            })
            .child(tool_icon(AGENT_ICON_PATH, theme.text.secondary))
            .child(div().min_w_0().truncate().child(label.clone()))
            .child(chevron(theme))
            .child(qa_button_layer(&aria_label, &label))
            .on_click(cx.listener(|view, _, window, cx| view.toggle_agent_menu(window, cx)));
        div()
            .relative()
            .flex_none()
            .px(spacing(3.0))
            .pb(spacing(2.0))
            .child(trigger)
            .children(is_open.then(|| {
                div().absolute().top_full().left(spacing(3.0)).child(
                    deferred(
                        anchored()
                            .snap_to_window()
                            .child(self.render_agent_menu(theme, cx)),
                    )
                    .with_priority(POPOVER_LAYER_PRIORITY),
                )
            }))
            .into_any_element()
    }

    /// 버튼 글자. 고른 에이전트가 없으면 전체, 하나면 그 이름, 여럿이면 개수
    fn agent_filter_label(&self) -> String {
        match self.state.active_providers.as_slice() {
            [] => self.translator.translate("aiSessions.allAgents"),
            [single] => single.label().to_string(),
            many => self.translator.translate_with(
                "aiSessions.selectedAgents",
                &[("count", &many.len().to_string())],
            ),
        }
    }

    fn agent_menu_rows(&self) -> Vec<AgentMenuRow> {
        std::iter::once(None)
            .chain(self.state.provider_filters().into_iter().map(Some))
            .collect()
    }

    fn render_agent_menu(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = self
            .agent_menu_rows()
            .into_iter()
            .enumerate()
            .map(|(index, row)| self.render_agent_menu_row(theme, index, row, cx))
            .collect();
        let menu_label = self.translator.translate("aiSessions.agentFilter");
        popover_shell(theme)
            .id("ai-chat-agent-filter-panel")
            .track_focus(&self.agent_menu.focus_handle)
            .on_key_down(cx.listener(Self::handle_agent_menu_key))
            .on_mouse_down_out(cx.listener(Self::close_agent_menu_on_outside_press))
            .relative()
            .mt(px(4.0))
            .w(px(MENU_WIDTH))
            .max_h(spacing(64.0))
            .overflow_y_scroll()
            .p(spacing(1.0))
            .children(rows)
            .child(qa_target_layer(QaTargetDescription {
                role: "dialog",
                name: menu_label.into(),
                text: "".into(),
            }))
            .into_any_element()
    }

    /// 데스크톱 필터 행과 같은 모양에 에이전트 아이콘과 대화 수를 더한다
    fn render_agent_menu_row(
        &self,
        theme: &ThemeTokens,
        index: usize,
        row: AgentMenuRow,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let provider = row.map(|(provider, _)| provider);
        let (label, is_checked, icon) = match provider {
            None => (
                self.translator.translate("aiSessions.allAgents"),
                self.state.active_providers.is_empty(),
                bot_icon(theme),
            ),
            Some(provider) => (
                provider.label().to_string(),
                self.state.active_providers.contains(&provider),
                agent_icon(theme, provider),
            ),
        };
        let hover_background = theme.background.page;
        let element = div()
            .id(SharedString::from(format!("ai-chat-agent-option-{index}")))
            .relative()
            .flex()
            .min_h(spacing(9.0))
            .w_full()
            .items_center()
            .gap(spacing(3.0))
            .rounded(radius::BASE)
            .px(spacing(2.0))
            .py(px(6.0))
            .text_scale(text_scale::SM)
            .text_color(theme.text.primary)
            .cursor_pointer()
            .hover(move |style| style.bg(hover_background))
            .on_click(cx.listener(move |view, _, _, cx| view.choose_agent_menu_row(provider, cx)))
            .child(desktop_checkbox(theme, is_checked))
            .child(icon)
            .child(div().min_w_0().flex_1().truncate().child(label.clone()))
            .children(row.map(|(_, session_count)| {
                div()
                    .flex_none()
                    .text_scale(text_scale::XS)
                    .text_color(theme.text.muted)
                    .child(session_count.to_string())
            }))
            .child(qa_target_layer(QaTargetDescription {
                role: "checkbox",
                name: label.clone().into(),
                text: label.into(),
            }));
        // 키보드로 옮겨 온 행에만 테두리를 그린다(데스크톱 필터와 같다)
        let is_keyboard_highlight =
            self.agent_menu.is_keyboard_navigated && index == self.agent_menu.highlight;
        match is_keyboard_highlight {
            true => element.border_2().border_color(theme.border.strong),
            false => element,
        }
        .into_any_element()
    }

    fn toggle_agent_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_menu.is_open {
            self.close_agent_menu(window, cx);
            return;
        }
        self.agent_menu.return_focus = window.focused(cx);
        self.agent_menu.is_open = true;
        self.agent_menu.highlight = 0;
        self.agent_menu.is_keyboard_navigated = false;
        self.agent_menu.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn close_agent_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.agent_menu.is_open = false;
        self.agent_menu
            .return_focus
            .take()
            .unwrap_or_else(|| self.focus_handle.clone())
            .focus(window, cx);
        cx.notify();
    }

    fn close_agent_menu_on_outside_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.agent_menu.trigger_bounds.contains(event.position) {
            self.close_agent_menu(window, cx);
        }
    }

    /// "전체 에이전트"는 고른 에이전트를 모두 풀고, 에이전트 행은 그 에이전트를 켜고 끈다. 메뉴는 열린 채 남는다
    fn choose_agent_menu_row(
        &mut self,
        provider: Option<AiSessionProvider>,
        cx: &mut Context<Self>,
    ) {
        match provider {
            None => {
                self.state.show_all_providers();
                cx.notify();
            }
            Some(provider) => self.toggle_provider(provider, cx),
        }
    }

    fn handle_agent_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.agent_menu_rows();
        let row_count = rows.len();
        // 빈 에이전트를 풀면 행이 줄어드므로, 남은 행 안으로 순번을 되돌린다
        let highlight = self.agent_menu.highlight.min(row_count - 1);
        match event.keystroke.key.as_str() {
            "down" => self.agent_menu.highlight = (highlight + 1) % row_count,
            "up" => self.agent_menu.highlight = (highlight + row_count - 1) % row_count,
            "enter" | "space" => {
                let provider = rows[highlight].map(|(provider, _)| provider);
                self.choose_agent_menu_row(provider, cx);
            }
            "escape" => self.close_agent_menu(window, cx),
            _ => return,
        }
        self.agent_menu.is_keyboard_navigated = true;
        cx.stop_propagation();
        cx.notify();
    }
}

/// 로고가 있는 에이전트는 로고를, 없는 에이전트는 봇 아이콘을 쓴다. 옆에 전체 이름이 있어 두 글자 약어는 쓰지 않는다
fn agent_icon(theme: &ThemeTokens, provider: AiSessionProvider) -> AnyElement {
    match has_provider_logo(provider) {
        true => ai_provider_icon(provider, ROW_ICON_SIZE),
        false => bot_icon(theme),
    }
}

fn bot_icon(theme: &ThemeTokens) -> AnyElement {
    svg()
        .path(AGENT_ICON_PATH)
        .size(px(ROW_ICON_SIZE))
        .flex_none()
        .text_color(theme.text.secondary)
        .into_any_element()
}
