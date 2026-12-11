//! 대화 기록 탭의 타임라인 줄. pane 채팅과 같은 공용 렌더러(`chat_message::timeline_rows`)로 그리고, 읽기 전용이라 "다시 보내기"는 없다.
//! 이어진 할 일 호출은 pane 채팅처럼 마지막 호출 자리에 한 줄로 합치고, 처음 나온 목록만 전체 카드로 보인다.

use std::collections::HashMap;

use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window,
    div,
};
use kanvibe_ai::sub_agents::SubAgentLocator;
use kanvibe_ai::tool_activity::{TranscriptSegment, describe_todo_change, group_tool_runs};
use kanvibe_ai::types::{AggregatedAiMessage, TodoItem, ToolActivityDetail};
use kanvibe_services::project::ports::SubAgentMessagesRequest;

use super::super::chat_history::TranscriptRow;
use super::super::chat_message::message_text;
use super::super::chat_message::timeline_rows::{
    RowScale, notice_row, timeline_action_button, timeline_card_body, timeline_card_frame,
    timeline_card_header, timeline_card_heading, todo_change_header, todo_change_label,
    todo_list_card,
};
use super::super::session_queries::load_sub_agent_messages;
use super::super::sub_agent_sheet::{SubAgentSheet, render_sub_agent_sheet};
use super::InlineAiChatView;
use crate::components::spinner::is_spinner_animated;
use crate::theme::{ThemeTokens, spacing};

/// 할 일 호출 줄을 어떻게 그릴지. 이어진 호출은 마지막 것만 그린다
pub(super) enum TodoRowShape {
    Hidden,
    Full(Vec<TodoItem>),
    Change {
        previous: Vec<TodoItem>,
        items: Vec<TodoItem>,
    },
}

/// 오래된 순서의 메시지에서 할 일 호출 자리마다 그릴 모양
pub(super) fn todo_row_shapes(
    chronological: &[&AggregatedAiMessage],
) -> HashMap<usize, TodoRowShape> {
    let mut shapes = HashMap::new();
    for segment in group_tool_runs(chronological) {
        let TranscriptSegment::TodoUpdate(update) = segment else {
            continue;
        };
        let Some((&last, earlier)) = update.message_indices.split_last() else {
            continue;
        };
        for index in earlier {
            shapes.insert(*index, TodoRowShape::Hidden);
        }
        let items = todo_items(chronological[last]);
        let shape = match update.previous_items {
            Some(previous) => TodoRowShape::Change { previous, items },
            None => TodoRowShape::Full(items),
        };
        shapes.insert(last, shape);
    }
    shapes
}

fn todo_items(message: &AggregatedAiMessage) -> Vec<TodoItem> {
    match message
        .tool_activity
        .as_ref()
        .and_then(|activity| activity.detail.as_ref())
    {
        Some(ToolActivityDetail::Todo { items }) => items.clone(),
        _ => Vec::new(),
    }
}

impl InlineAiChatView {
    /// 타임라인 줄로 그릴 메시지면 그 줄, 아니면 `None`(보통 줄로 그린다)
    pub(super) fn render_timeline_row(
        &self,
        theme: &ThemeTokens,
        row: &TranscriptRow<'_>,
        todo_shape: Option<&TodoRowShape>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let message = row.message;
        if let Some(shape) = todo_shape {
            return Some(self.render_todo_shape(theme, &row.key, shape, cx));
        }
        if let Some(notice) = message.notice.as_ref() {
            return Some(notice_row(
                theme,
                &self.translator,
                notice,
                message_text(message),
                RowScale::Regular,
            ));
        }
        let activity = message.tool_activity.as_ref()?;
        let heading = timeline_card_heading(&self.translator, message, activity)?;
        let is_open = self.open_disclosures.contains(&row.key);
        let toggle_key = row.key.clone();
        let header = timeline_card_header(
            theme,
            &row.key,
            &heading,
            if is_open { 1.0 } else { 0.0 },
            is_spinner_animated(cx),
            RowScale::Regular,
        )
        .on_click(cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, cx)));
        let body = is_open
            .then(|| {
                timeline_card_body(
                    theme,
                    &self.translator,
                    message,
                    activity,
                    &row.key,
                    RowScale::Regular,
                )
            })
            .flatten();
        let card = timeline_card_frame(theme, header, body);
        let Some(ToolActivityDetail::SubAgent(call)) = activity.detail.as_ref() else {
            return Some(card);
        };
        let label = self
            .translator
            .translate("aiSessions.timeline.openSubAgent");
        let button = timeline_action_button(
            theme,
            format!("open-sub-agent-{}", row.key),
            label,
            call.link_key.is_none(),
        );
        let button = match call.link_key.clone() {
            Some(link_key) => {
                let title = call.description.clone().unwrap_or_default();
                button
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.open_sub_agent_sheet(
                            title.clone(),
                            SubAgentLocator::LinkKey(link_key.clone()),
                            window,
                            cx,
                        )
                    }))
                    .into_any_element()
            }
            None => button.into_any_element(),
        };
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(spacing(1.0))
                .child(div().w_full().child(card))
                .child(button)
                .into_any_element(),
        )
    }

    fn render_todo_shape(
        &self,
        theme: &ThemeTokens,
        key: &str,
        shape: &TodoRowShape,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (previous, items) = match shape {
            TodoRowShape::Hidden => return div().into_any_element(),
            TodoRowShape::Full(items) => {
                return todo_list_card(theme, &self.translator, items, RowScale::Regular);
            }
            TodoRowShape::Change { previous, items } => (previous, items),
        };
        let change = describe_todo_change(previous, items);
        let label = todo_change_label(&self.translator, &change, items);
        let is_open = self.open_disclosures.contains(key);
        let toggle_label = self.translator.translate(if is_open {
            "aiSessions.collapseTool"
        } else {
            "aiSessions.expandTool"
        });
        let toggle_key = key.to_string();
        let header = todo_change_header(
            theme,
            key,
            &label,
            &toggle_label,
            if is_open { 1.0 } else { 0.0 },
            RowScale::Regular,
        )
        .on_click(cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, cx)));
        div()
            .flex()
            .flex_col()
            .gap(spacing(1.0))
            .child(header)
            .children(
                is_open.then(|| todo_list_card(theme, &self.translator, items, RowScale::Regular)),
            )
            .into_any_element()
    }

    /// 고른 대화의 하위 에이전트 대화 시트를 연다
    pub(super) fn open_sub_agent_sheet(
        &mut self,
        title: String,
        locator: SubAgentLocator,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.state.selected_session() else {
            return;
        };
        let request = SubAgentMessagesRequest {
            provider: session.provider,
            parent_session_id: session.id.clone(),
            parent_source_ref: session.source_ref.clone(),
            locator,
        };
        let load = load_sub_agent_messages(&self.task_id, request, cx);
        self.sub_agent_sheet = Some(SubAgentSheet::open(title, window, cx));
        let missing = self
            .translator
            .translate("aiSessions.timeline.subAgentUnavailable");
        self._sub_agent_load = Some(cx.spawn(async move |this, cx| {
            let result = match load.await {
                Ok(Some(messages)) => Ok(messages),
                Ok(None) => Err(missing),
                Err(failure) => Err(failure.reason),
            };
            let _ = this.update(cx, |view, cx| {
                if let Some(sheet) = view.sub_agent_sheet.as_mut() {
                    sheet.finish_loading(result);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn close_sub_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._sub_agent_load = None;
        if let Some(sheet) = self.sub_agent_sheet.take() {
            sheet.close(window, cx);
        }
        cx.notify();
    }

    pub(super) fn render_sub_agent_sheet(
        &self,
        theme: &ThemeTokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.sub_agent_sheet.as_ref()?;
        Some(render_sub_agent_sheet(
            theme,
            &self.translator,
            window.viewport_size(),
            sheet,
            Self::close_sub_agent_sheet,
            cx,
        ))
    }
}
