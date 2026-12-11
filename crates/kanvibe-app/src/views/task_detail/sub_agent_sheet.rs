//! "하위 대화 전체 보기" 시트(시안). 하위 에이전트가 주고받은 대화를 읽기 전용으로 창 가운데 모달에 보인다.
//! pane 채팅·대화 기록·세션 그래프가 같은 시트를 띄우고, 불러오기는 각 화면이 자기 서비스로 한다.
//! Esc·닫기 단추·바탕을 누르면 닫히고, 시트를 열 때 포커스가 있던 곳(누른 단추)으로 포커스를 돌려준다.

use gpui_kit::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Pixels, SharedString, Size, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_ai::types::{AggregatedAiMessage, AiMessageRole};
use kanvibe_domain::i18n::Translator;

use super::chat_message::message_text;
use super::chat_message::timeline_rows::{
    RowScale, notice_row, timeline_action_button, timeline_card_frame, timeline_card_header,
    timeline_card_heading,
};
use super::message_content::render_message;
use crate::components::dialog::modal_layer;
use crate::components::{TailwindText, box_shadows};
use crate::qa::targets::{QaTargetDescription, qa_target_layer, qa_text_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

const SHEET_MAX_WIDTH: f32 = 720.0;

/// 시트에 보일 대화 상태
pub enum SubAgentSheetLoad {
    Loading,
    /// 오래된 것부터
    Loaded(Vec<AggregatedAiMessage>),
    Failed(String),
}

/// 열린 시트 하나
pub struct SubAgentSheet {
    pub title: String,
    pub load: SubAgentSheetLoad,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
}

impl SubAgentSheet {
    /// 시트를 열고 포커스를 시트로 옮긴다. 지금 포커스(누른 단추)는 닫을 때 돌려준다
    pub fn open(title: String, window: &mut Window, cx: &mut App) -> Self {
        let focus = cx.focus_handle();
        let return_focus = window.focused(cx);
        window.focus(&focus, cx);
        Self {
            title,
            load: SubAgentSheetLoad::Loading,
            focus,
            return_focus,
        }
    }

    /// 서비스가 돌려준 최신순 메시지를 오래된 순서로 담는다
    pub fn finish_loading(&mut self, result: Result<Vec<AggregatedAiMessage>, String>) {
        self.load = match result {
            Ok(mut newest_first) => {
                newest_first.reverse();
                SubAgentSheetLoad::Loaded(newest_first)
            }
            Err(error) => SubAgentSheetLoad::Failed(error),
        };
    }

    /// 닫으며 포커스를 돌려준다
    pub fn close(self, window: &mut Window, cx: &mut App) {
        if let Some(handle) = self.return_focus {
            window.focus(&handle, cx);
        }
    }
}

/// 시트 그리기. `close`는 부르는 화면이 시트를 치우고 `SubAgentSheet::close`를 부르는 함수다
pub fn render_sub_agent_sheet<V: 'static>(
    theme: &ThemeTokens,
    translator: &Translator,
    viewport: Size<Pixels>,
    sheet: &SubAgentSheet,
    close: fn(&mut V, &mut Window, &mut Context<V>),
    cx: &mut Context<V>,
) -> AnyElement {
    let close_label = translator.translate("aiSessions.timeline.close");
    let close_button =
        timeline_action_button(theme, "sub-agent-sheet-close".into(), close_label, false)
            .on_click(cx.listener(move |view, _, window, cx| close(view, window, cx)));
    let header = div()
        .flex()
        .items_center()
        .gap(spacing(3.0))
        .px(spacing(5.0))
        .py(spacing(3.0))
        .border_b_1()
        .border_color(theme.border.subtle)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_scale(text_scale::BASE)
                .text_color(theme.text.primary)
                .child(sheet.title.clone()),
        )
        .child(close_button);
    let panel = div()
        .id("sub-agent-sheet")
        .relative()
        .occlude()
        .track_focus(&sheet.focus)
        .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                close(view, window, cx);
            }
        }))
        .w_full()
        .max_w(px(SHEET_MAX_WIDTH))
        .max_h(viewport.height * 0.85)
        .overflow_hidden()
        .flex()
        .flex_col()
        .rounded(radius::XL)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.page)
        .shadow(box_shadows(&theme.shadow.lg))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(header)
        .child(sheet_body(theme, translator, &sheet.load))
        .child(qa_target_layer(QaTargetDescription {
            role: "dialog",
            name: sheet.title.clone().into(),
            text: sheet.title.clone().into(),
        }));
    let backdrop = div()
        .id("sub-agent-sheet-backdrop")
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(spacing(6.0))
        .on_click(cx.listener(move |view, _, window, cx| close(view, window, cx)))
        .child(panel);
    modal_layer(theme, viewport, backdrop).into_any_element()
}

fn sheet_body(
    theme: &ThemeTokens,
    translator: &Translator,
    load: &SubAgentSheetLoad,
) -> AnyElement {
    let status_line = |text: String, color| {
        div()
            .relative()
            .p(spacing(5.0))
            .text_scale(text_scale::SM)
            .text_color(color)
            .child(text.clone())
            .child(qa_text_layer("status", &text))
            .into_any_element()
    };
    let timeline = |key: &str| translator.translate(&format!("aiSessions.timeline.{key}"));
    let messages = match load {
        SubAgentSheetLoad::Loading => {
            return status_line(timeline("subAgentLoading"), theme.text.secondary);
        }
        SubAgentSheetLoad::Failed(error) => {
            return status_line(error.clone(), theme.status.error);
        }
        SubAgentSheetLoad::Loaded(messages) if messages.is_empty() => {
            return status_line(timeline("subAgentEmpty"), theme.text.secondary);
        }
        SubAgentSheetLoad::Loaded(messages) => messages,
    };
    div()
        .id("sub-agent-sheet-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .p(spacing(5.0))
        .flex()
        .flex_col()
        .gap(spacing(3.0))
        .children(
            messages
                .iter()
                .enumerate()
                .map(|(index, message)| sheet_row(theme, translator, message, index)),
        )
        .into_any_element()
}

/// 시트의 한 줄. 읽기 전용이라 카드는 머리줄만 보이고, 도구는 이름과 대상 한 줄이다
fn sheet_row(
    theme: &ThemeTokens,
    translator: &Translator,
    message: &AggregatedAiMessage,
    index: usize,
) -> AnyElement {
    let key = format!("sub-agent-sheet-{index}");
    let text = message_text(message);
    if let Some(notice) = message.notice.as_ref() {
        return notice_row(theme, translator, notice, text, RowScale::Regular);
    }
    if let Some(activity) = message.tool_activity.as_ref() {
        if let Some(heading) = timeline_card_heading(translator, message, activity) {
            let header = timeline_card_header(theme, &key, &heading, 0.0, false, RowScale::Regular);
            return timeline_card_frame(theme, header, None);
        }
        let line = [message.tool_name.clone(), activity.subject.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        return dim_line(theme, line);
    }
    match message.role {
        AiMessageRole::User => div()
            .relative()
            .self_end()
            .max_w(px(SHEET_MAX_WIDTH * 0.8))
            .px(spacing(3.0))
            .py(spacing(2.0))
            .rounded(radius::LG)
            .bg(theme.background.surface)
            .text_scale(text_scale::SM)
            .child(render_message(&key, text, message.role, theme))
            .child(qa_text_layer("article", text))
            .into_any_element(),
        AiMessageRole::Reasoning => {
            dim_line(theme, text.lines().next().unwrap_or_default().to_string())
        }
        _ => div()
            .relative()
            .text_scale(text_scale::SM)
            .text_color(theme.text.primary)
            .child(render_message(&key, text, message.role, theme))
            .child(qa_text_layer("article", text))
            .into_any_element(),
    }
}

fn dim_line(theme: &ThemeTokens, text: String) -> AnyElement {
    div()
        .truncate()
        .text_scale(text_scale::XS)
        .text_color(theme.text.secondary)
        .child(SharedString::from(text))
        .into_any_element()
}
