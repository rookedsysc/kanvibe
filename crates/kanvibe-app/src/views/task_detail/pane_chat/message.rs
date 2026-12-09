//! 대화 한 줄(TS `AiChatTranscriptMessage`를 pane 채팅이 쓰는 모양). 도구·추론은 첫 줄만 보이게 접고,
//! 사용자 요청은 오른쪽 말풍선, 답변은 폭 전체 본문으로 그린다. 생각은 그 자리에 뇌 아이콘과 첫 줄만 흐리게 남기고 누르면 펼친다(시안 G2).
//! 채팅을 연 뒤 새로 도착한 답변은 글을 일정한 속도로 풀어 보인다(시안 F1). 판정·첨부·복사 버튼은 AI 대화 기록 화면과 같은 함수를 쓴다.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px,
};
use kanvibe_ai::AiSessionProvider;
use kanvibe_ai::types::{AggregatedAiMessage, AiMessageRole};

use super::super::chat_message::attachment::AttachmentContext;
use super::super::chat_message::{
    MessageShape, copy_message_button, disclosure_frame, disclosure_header, has_copy_action,
    message_attachments, message_shape, message_text, message_time, meta_name, render_user_bubble,
};
use super::super::message_content::render_message;
use super::tool_cards::turning_chevron;
use super::view::PaneChatView;
use crate::components::icon::{IconName, icon};
use crate::components::motion::{DISCLOSURE_DURATION, collapsible, next_frame_request};
use crate::components::spinner::is_spinner_animated;
use crate::components::{TailwindText, focus_ring};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

const THOUGHT_ICON_SIZE: f32 = 14.0;

impl PaneChatView {
    /// 첨부 내용을 읽을 대화. TS처럼 대화 id가 있을 때만 만든다
    pub(super) fn attachment_context(&self) -> Option<AttachmentContext> {
        let snapshot = self.session.snapshot()?;
        Some(AttachmentContext {
            task_id: self.session.task_id.clone(),
            provider: snapshot.provider?,
            session_id: snapshot.transcript.session_id.clone()?,
            source_ref: None,
        })
    }

    pub(super) fn render_message_row(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        key: &str,
        provider: AiSessionProvider,
        attachment_context: Option<AttachmentContext>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(notice) = message.notice.as_ref() {
            return self.render_notice_row(theme, message, notice, key, cx);
        }
        if let Some(activity) = message.tool_activity.as_ref() {
            if let Some(card) = self.render_timeline_card(theme, message, activity, key, cx) {
                return card;
            }
            return self.render_tool_card(theme, message, activity, key, cx);
        }
        if message.role == AiMessageRole::Reasoning {
            return self.render_thought_line(theme, message, key, cx);
        }
        let meta = self.render_meta(theme, message, key, provider, cx);
        let attachments =
            message_attachments(message, key, attachment_context, &self.translator, theme);
        match message_shape(&self.translator, message) {
            MessageShape::Disclosure {
                summary,
                first_line,
            } => {
                let open_body = self.is_disclosure_open(key, false).then(|| {
                    div()
                        .children(message_content(message, key, theme))
                        .children(attachments)
                        .children(meta)
                        .into_any_element()
                });
                self.render_disclosure(theme, key, summary, first_line, open_body, cx)
            }
            MessageShape::UserBubble => {
                let body = div()
                    .children(message_content(message, key, theme))
                    .children(attachments)
                    .into_any_element();
                render_user_bubble(theme, body, None, meta)
            }
            MessageShape::Body => div()
                .min_w_0()
                .w_full()
                .py(spacing(1.0))
                .text_scale(text_scale::SM)
                .line_height(px(28.0))
                .text_color(theme.text.primary)
                .children(self.revealed_message_content(message, key, theme, cx))
                .children(attachments)
                .children(meta)
                .into_any_element(),
        }
    }

    /// 답변 본문. 채팅을 연 뒤 새로 도착한 맨 끝 답변이면 지금까지 푼 글자까지만 보이고 다음 프레임에 더 푼다
    fn revealed_message_content(
        &self,
        message: &AggregatedAiMessage,
        key: &str,
        theme: &ThemeTokens,
        cx: &App,
    ) -> Option<AnyElement> {
        if message.role != AiMessageRole::Assistant || !is_spinner_animated(cx) {
            return message_content(message, key, theme);
        }
        let text = message_text(message);
        let total_characters = text.chars().count();
        let is_newest = self
            .visible_transcript(cx)
            .newest_first
            .first()
            .is_some_and(|row| row.key == key);
        let now = cx.background_executor().now();
        let shown_characters = self.text_reveals.borrow_mut().visible_characters(
            key,
            total_characters,
            is_newest,
            now,
        );
        if shown_characters >= total_characters {
            return message_content(message, key, theme);
        }
        let shown_end = text
            .char_indices()
            .nth(shown_characters)
            .map_or(text.len(), |(index, _)| index);
        let partial = render_message(
            &format!("pane-chat-{key}"),
            &text[..shown_end],
            message.role,
            theme,
        );
        Some(
            div()
                .relative()
                .child(partial)
                .child(next_frame_request())
                .into_any_element(),
        )
    }

    /// 생각 한 줄: 뇌 아이콘과 생각의 첫 줄을 흐리게 보이고, 누르면 그 생각만 펼친다
    fn render_thought_line(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        key: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.is_disclosure_open(key, false);
        let (openness, content_height) =
            self.disclosure_openness(key, is_open, DISCLOSURE_DURATION, cx);
        let label = thought_line_label(&self.translator, message_text(message));
        let toggle_key = key.to_string();
        let header = thought_line_header(theme, &self.translator, key, label, is_open, openness)
            .on_click(
                cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
            );
        let body = (openness > 0.0).then(|| {
            let thought = div()
                .pl(px(THOUGHT_ICON_SIZE))
                .ml(spacing(5.0))
                .pb(spacing(2.0))
                .text_scale(text_scale::SM)
                .line_height(px(24.0))
                .text_color(theme.text.secondary)
                .children(message_content(message, key, theme));
            collapsible(thought, openness, content_height)
        });
        div()
            .flex()
            .flex_col()
            .child(header)
            .children(body)
            .into_any_element()
    }

    fn render_meta(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        key: &str,
        provider: AiSessionProvider,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let parts: Vec<String> = [
            meta_name(&self.translator, message.role, provider),
            message_time(message.timestamp.as_deref()),
        ]
        .into_iter()
        .flatten()
        .collect();
        let copy =
            has_copy_action(message).then(|| self.render_copy_message(theme, message, key, cx));
        (!parts.is_empty() || copy.is_some()).then(|| {
            div()
                .mt(spacing(1.0))
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(spacing(2.0))
                .text_scale(text_scale::XS)
                .text_color(theme.text.secondary)
                .children((!parts.is_empty()).then(|| div().child(parts.join(" · "))))
                .children(copy)
                .into_any_element()
        })
    }

    fn render_copy_message(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        key: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_copied = self.copied_messages.contains(key);
        let text = message_text(message).to_string();
        let copied_key = key.to_string();
        copy_message_button(
            theme,
            &self.translator,
            &format!("pane-chat-{key}"),
            is_copied,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            view.copied_messages.insert(copied_key.clone());
            cx.notify();
        }))
    }

    /// 접힌 도구·추론 줄. `open_body`는 펼쳤을 때만 받는다
    fn render_disclosure(
        &self,
        theme: &ThemeTokens,
        key: &str,
        summary: String,
        first_line: String,
        open_body: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let toggle_key = key.to_string();
        let is_open = open_body.is_some();
        let header = disclosure_header(theme, &self.translator, key, summary, first_line, is_open)
            .on_click(
                cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
            );
        disclosure_frame(theme, header, open_body)
    }
}

/// 원문이 있을 때만 그리는 본문. 그림만 보낸 메시지에 빈 본문을 두지 않는다
fn message_content(
    message: &AggregatedAiMessage,
    key: &str,
    theme: &ThemeTokens,
) -> Option<AnyElement> {
    let text = message_text(message);
    (!text.is_empty())
        .then(|| render_message(&format!("pane-chat-{key}"), text, message.role, theme))
}

/// "생각 · 첫 줄". 첫 줄이 없으면 "생각"만 보인다
pub(super) fn thought_line_label(
    translator: &kanvibe_domain::i18n::Translator,
    text: &str,
) -> String {
    let thought = translator.translate("aiSessions.toolCallGroup.thought");
    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty());
    match first_line {
        Some(line) => format!("{thought} · {line}"),
        None => thought,
    }
}

fn thought_line_header(
    theme: &ThemeTokens,
    translator: &kanvibe_domain::i18n::Translator,
    key: &str,
    label: String,
    is_open: bool,
    openness: f32,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let toggle_label = translator.translate(if is_open {
        "aiSessions.collapseTool"
    } else {
        "aiSessions.expandTool"
    });
    let hover_background = theme.background.surface;
    let size = px(THOUGHT_ICON_SIZE);
    div()
        .id(SharedString::from(format!("thought-{key}")))
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(px(30.0))
        .px(spacing(3.0))
        .rounded(radius::FULL)
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .text_scale(text_scale::SM)
        .text_color(theme.text.muted)
        .cursor_pointer()
        .when(is_open, |header| header.bg(hover_background))
        .hover(move |style| style.bg(hover_background))
        .child(icon(IconName::Brain, size).text_color(theme.text.muted))
        .child(div().min_w_0().flex_1().truncate().child(label.clone()))
        .child(turning_chevron(openness, size).text_color(theme.text.muted))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: format!("{label} · {toggle_label}").into(),
            text: label.into(),
        }))
}
