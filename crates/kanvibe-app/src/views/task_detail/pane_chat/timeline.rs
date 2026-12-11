//! pane 채팅이 공용 타임라인 줄(`chat_message::timeline_rows`)을 붙이는 곳. 펼침 상태는 채팅 화면의 펼침 기억을 쓰고,
//! 마지막 줄이 오류면 "다시 보내기"로 마지막 내 메시지를 입력창에 채운다(보내지는 않는다).

use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window,
    div,
};
use kanvibe_ai::tool_activity::describe_todo_change;
use kanvibe_ai::types::{
    AggregatedAiMessage, AiMessageRole, NoticeLevel, SubAgentCall, TimelineNotice, TodoItem,
    ToolActivity, ToolActivityDetail, ToolStatus,
};

use super::super::chat_message::message_text;
use super::super::chat_message::timeline_rows::{
    RowScale, notice_row, timeline_action_button, timeline_card_body, timeline_card_frame,
    timeline_card_header, timeline_card_heading, todo_change_header, todo_change_label,
    todo_list_card,
};
use super::super::sub_agent_sheet::{SubAgentSheet, render_sub_agent_sheet};
use super::view::PaneChatView;
use crate::components::motion::{DISCLOSURE_DURATION, collapsible};
use crate::components::spinner::is_spinner_animated;
use crate::theme::{ThemeTokens, spacing};

impl PaneChatView {
    /// 알림·압축·중단 줄. 대화의 마지막 줄인 오류 밑에만 "다시 보내기"를 둔다
    pub(super) fn render_notice_row(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        notice: &TimelineNotice,
        key: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = notice_row(
            theme,
            &self.translator,
            notice,
            message_text(message),
            RowScale::Regular,
        );
        let is_error = matches!(
            notice,
            TimelineNotice::Message {
                level: NoticeLevel::Error
            }
        );
        let retry_text = (is_error && self.is_newest_row(key, cx))
            .then(|| self.newest_user_text(cx))
            .flatten();
        let Some(retry_text) = retry_text else {
            return row;
        };
        let label = self.translator.translate("aiSessions.timeline.retry");
        let retry = timeline_action_button(theme, format!("retry-{key}"), label, false).on_click(
            cx.listener(move |view, _, window, cx| view.fill_retry(&retry_text, window, cx)),
        );
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(spacing(1.0))
            .child(row)
            .child(retry)
            .into_any_element()
    }

    fn is_newest_row(&self, key: &str, cx: &gpui_kit::App) -> bool {
        self.visible_transcript(cx)
            .newest_first
            .first()
            .is_some_and(|row| row.key == key)
    }

    fn newest_user_text(&self, cx: &gpui_kit::App) -> Option<String> {
        self.visible_transcript(cx)
            .newest_first
            .iter()
            .find(|row| row.message.role == AiMessageRole::User && row.message.notice.is_none())
            .map(|row| message_text(&row.message).to_string())
    }

    fn fill_retry(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_composer_text(text, text.len(), window, cx);
        if self.composer.can_take_focus(&self.session, self.is_visible) {
            self.composer.focus(window, cx);
        }
    }

    /// 웹·하위 에이전트·계획 카드. 화면이 따로 그릴 원문 값이 없는 도구면 `None`이라 보통 도구 카드로 그린다.
    /// 승인을 기다리는 계획은 처음부터 펼쳐 둔다
    pub(super) fn render_timeline_card(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        activity: &ToolActivity,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let heading = timeline_card_heading(&self.translator, message, activity)?;
        let is_waiting_plan = matches!(activity.detail, Some(ToolActivityDetail::Plan { .. }))
            && message.tool_status == Some(ToolStatus::Running);
        let is_open = self.is_disclosure_open(key, is_waiting_plan);
        let (openness, content_height) =
            self.disclosure_openness(key, is_open, DISCLOSURE_DURATION, cx);
        let toggle_key = key.to_string();
        let header = timeline_card_header(
            theme,
            key,
            &heading,
            openness,
            is_spinner_animated(cx),
            RowScale::Regular,
        )
        .on_click(
            cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
        );
        let body = (openness > 0.0)
            .then(|| {
                timeline_card_body(
                    theme,
                    &self.translator,
                    message,
                    activity,
                    key,
                    RowScale::Regular,
                )
            })
            .flatten()
            .map(|body| collapsible(body, openness, content_height).into_any_element());
        let card = timeline_card_frame(theme, header, body);
        let Some(ToolActivityDetail::SubAgent(call)) = activity.detail.as_ref() else {
            return Some(card);
        };
        let open_button = self.render_open_sub_agent_button(theme, call, key, cx);
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(spacing(1.0))
                .child(div().w_full().child(card))
                .child(open_button)
                .into_any_element(),
        )
    }

    /// "하위 대화 전체 보기". 하위 기록을 이을 열쇠가 없으면 누를 수 없다
    fn render_open_sub_agent_button(
        &self,
        theme: &ThemeTokens,
        call: &SubAgentCall,
        key: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = self
            .translator
            .translate("aiSessions.timeline.openSubAgent");
        let link_key = call.link_key.clone().filter(|_| call.summary.is_some());
        let button = timeline_action_button(
            theme,
            format!("open-sub-agent-{key}"),
            label,
            link_key.is_none(),
        );
        let Some(link_key) = link_key else {
            return button.into_any_element();
        };
        let title = call
            .description
            .clone()
            .or_else(|| call.agent_type.clone())
            .unwrap_or_default();
        button
            .on_click(cx.listener(move |view, _, window, cx| {
                view.open_sub_agent_sheet(title.clone(), &link_key, window, cx)
            }))
            .into_any_element()
    }

    fn open_sub_agent_sheet(
        &mut self,
        title: String,
        link_key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.session.snapshot() else {
            return;
        };
        let Some(token) = snapshot.target_token.clone() else {
            return;
        };
        let request = self
            .client
            .get_sub_agent_messages(&snapshot.task_id, &token, link_key, cx);
        self.sub_agent_sheet = Some(SubAgentSheet::open(title, window, cx));
        self._sub_agent_load = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await.map_err(|error| error.message);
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

    /// 할 일 덩어리. 처음 나온 목록은 전체 카드, 그 뒤는 변화 한 줄이고 누르면 그 시점 목록이 펼쳐진다
    pub(super) fn render_todo_update(
        &self,
        theme: &ThemeTokens,
        key: &str,
        items: &[TodoItem],
        previous_items: Option<&[TodoItem]>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(previous_items) = previous_items else {
            return todo_list_card(theme, &self.translator, items, RowScale::Regular);
        };
        let change = describe_todo_change(previous_items, items);
        let label = todo_change_label(&self.translator, &change, items);
        let is_open = self.is_disclosure_open(key, false);
        let (openness, content_height) =
            self.disclosure_openness(key, is_open, DISCLOSURE_DURATION, cx);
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
            openness,
            RowScale::Regular,
        )
        .on_click(
            cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
        );
        let list = (openness > 0.0).then(|| {
            collapsible(
                todo_list_card(theme, &self.translator, items, RowScale::Regular),
                openness,
                content_height,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(spacing(1.0))
            .child(header)
            .children(list)
            .into_any_element()
    }
}
