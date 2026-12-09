//! 세션 그래프 카드의 대화. pane 채팅과 같은 줄(사용자 말풍선, 답변, 생각, 도구 묶음, 할 일, 카드, 알림)을 같은 순서로,
//! 그래프 배율에 맞춰 작게 접힌 채로 그린다. 카드는 이 줄들을 아래쪽에 붙이고 넘친 위쪽을 잘라,
//! 맨 아래까지 내린 채팅처럼 보인다

use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled, div, px, relative};
use kanvibe_ai::tool_activity::{TranscriptSegment, describe_todo_change, group_tool_runs};
use kanvibe_ai::types::{AggregatedAiMessage, AiMessageRole, ToolActivityDetail, ToolStatus};
use kanvibe_domain::i18n::Translator;
use kanvibe_markdown::{Block, Inline};

use super::super::chat_message::message_text;
use super::super::chat_message::timeline_rows::{
    RowScale, notice_row, timeline_card_frame, timeline_card_header, timeline_card_heading,
    todo_change_header, todo_change_label, todo_list_card,
};
use super::body::{is_live_run, todo_items};
use super::icons::check_mark;
use super::message::thought_line_label;
use super::tool_cards::{tool_call_run_label, tool_title};
use crate::components::TailwindText;
use crate::components::icon::{IconName, icon};
use crate::components::spinner::spinner_ring;
use crate::theme::{ThemeTokens, radius};

/// 오래된 것부터 놓인 대화를 카드 줄로 만든다. 묶음과 할 일 덩어리는 pane 채팅과 같은 규칙(`group_tool_runs`)으로 나눈다
pub fn graph_transcript_rows(
    theme: &ThemeTokens,
    translator: &Translator,
    chronological: &[&AggregatedAiMessage],
    key_prefix: &str,
    is_agent_working: bool,
    zoom: f32,
) -> Vec<AnyElement> {
    let scale = RowScale::Compact(zoom);
    let segments = group_tool_runs(chronological);
    let last_position = segments.len().saturating_sub(1);
    segments
        .iter()
        .enumerate()
        .map(|(position, segment)| {
            let key = format!("{key_prefix}-{position}");
            match segment {
                TranscriptSegment::Message(index) => {
                    message_row(theme, translator, chronological[*index], &key, zoom)
                }
                TranscriptSegment::ToolCallRun(run) => {
                    let is_loading =
                        is_live_run(run.is_loading, position == last_position, is_agent_working);
                    let newest_call = run
                        .message_indices
                        .last()
                        .map(|index| chronological[*index]);
                    let label = match (is_loading, newest_call) {
                        (true, Some(message)) => tool_title(message),
                        _ => tool_call_run_label(translator, &run.summary),
                    };
                    tool_run_line(theme, label, is_loading, scale)
                }
                TranscriptSegment::TodoUpdate(update) => {
                    let items = update
                        .message_indices
                        .last()
                        .map(|index| todo_items(chronological[*index]))
                        .unwrap_or_default();
                    let Some(previous_items) = update.previous_items.as_deref() else {
                        return todo_list_card(theme, translator, &items, scale);
                    };
                    let change = describe_todo_change(previous_items, &items);
                    let label = todo_change_label(translator, &change, &items);
                    let toggle_label = translator.translate("aiSessions.expandTool");
                    todo_change_header(theme, &key, &label, &toggle_label, 0.0, scale)
                        .into_any_element()
                }
            }
        })
        .collect()
}

/// 메시지 한 줄. 승인을 기다리는 계획만 pane 채팅처럼 펼쳐 두고, 나머지 카드는 머리줄만 보인다.
/// 펼친 계획은 카드 글자 크기에 맞춰 기호를 뺀 줄글로 보인다(그래프에 담을 때 `answer_plain_text`로 바꿔 둔다)
fn message_row(
    theme: &ThemeTokens,
    translator: &Translator,
    message: &AggregatedAiMessage,
    key: &str,
    zoom: f32,
) -> AnyElement {
    let scale = RowScale::Compact(zoom);
    let text = message_text(message);
    if let Some(notice) = message.notice.as_ref() {
        return notice_row(theme, translator, notice, text, scale);
    }
    if let Some(activity) = message.tool_activity.as_ref() {
        let Some(heading) = timeline_card_heading(translator, message, activity) else {
            return tool_card_line(theme, message, scale);
        };
        let waiting_plan = match &activity.detail {
            Some(ToolActivityDetail::Plan { plan })
                if message.tool_status == Some(ToolStatus::Running) =>
            {
                Some(plan.clone())
            }
            _ => None,
        };
        let openness = if waiting_plan.is_some() { 1.0 } else { 0.0 };
        let header = timeline_card_header(theme, key, &heading, openness, false, scale);
        let body = waiting_plan.map(|plan| {
            div()
                .px(scale.gap())
                .pb(scale.gap())
                .text_scale(scale.text())
                .text_color(theme.text.primary)
                .child(plan)
                .into_any_element()
        });
        return timeline_card_frame(theme, header, body);
    }
    match message.role {
        AiMessageRole::Reasoning => {
            let label = thought_line_label(translator, text);
            let brain = icon(IconName::Brain, scale.icon_size()).text_color(theme.text.muted);
            row_line(theme, brain, label, scale)
        }
        AiMessageRole::User => user_bubble(theme, text, zoom),
        _ => div()
            .min_w_0()
            .w_full()
            .text_scale(scale.text())
            .text_color(theme.text.primary)
            .child(text.to_string())
            .into_any_element(),
    }
}

/// 이어진 도구 호출 묶음의 접힌 머리줄. 끝난 묶음은 초록 체크, 진행 중이면 돌지 않는 원과 지금 도구 이름이다
fn tool_run_line(
    theme: &ThemeTokens,
    label: String,
    is_loading: bool,
    scale: RowScale,
) -> AnyElement {
    let size = scale.icon_size();
    let status_icon = match is_loading {
        true => div()
            .flex_none()
            .size(size - px(2.0))
            .child(spinner_ring(theme.text.secondary, false))
            .into_any_element(),
        false => check_mark(theme.status.success, size),
    };
    row_line(theme, status_icon, label, scale)
}

/// 묶이지 않은 도구 하나의 접힌 카드(상태 아이콘, 도구 이름과 대상)
fn tool_card_line(
    theme: &ThemeTokens,
    message: &AggregatedAiMessage,
    scale: RowScale,
) -> AnyElement {
    let size = scale.icon_size();
    let status_icon = match message.tool_status {
        Some(ToolStatus::Running) => div()
            .flex_none()
            .size(size - px(2.0))
            .child(spinner_ring(theme.text.secondary, false))
            .into_any_element(),
        Some(ToolStatus::Failed) => icon(IconName::CircleAlert, size)
            .text_color(theme.status.error)
            .into_any_element(),
        _ => icon(IconName::ChevronRight, size)
            .text_color(theme.text.secondary)
            .into_any_element(),
    };
    div()
        .min_w_0()
        .overflow_hidden()
        .rounded(radius::LG)
        .border_1()
        .border_color(theme.border.subtle)
        .bg(theme.background.surface)
        .px(scale.gap())
        .child(row_line(theme, status_icon, tool_title(message), scale))
        .into_any_element()
}

/// 아이콘과 한 줄로 자른 글
fn row_line(
    theme: &ThemeTokens,
    leading: impl IntoElement,
    text: String,
    scale: RowScale,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(scale.gap())
        .min_h(scale.row_height())
        .text_scale(scale.text())
        .text_color(theme.text.secondary)
        .child(leading)
        .child(div().min_w_0().flex_1().truncate().child(text))
        .into_any_element()
}

/// pane 채팅의 오른쪽 말풍선을 그래프 배율로 줄인 것
fn user_bubble(theme: &ThemeTokens, text: &str, zoom: f32) -> AnyElement {
    let corner = px(10.0 * zoom);
    let bubble = div()
        .min_w_0()
        .max_w(relative(0.8))
        .rounded_tl(corner)
        .rounded_tr(corner)
        .rounded_bl(corner)
        .rounded_br(px(3.0 * zoom))
        .bg(theme.background.surface)
        .px(px(8.0 * zoom))
        .py(px(4.0 * zoom))
        .text_scale(RowScale::Compact(zoom).text())
        .text_color(theme.text.primary)
        .child(text.to_string());
    div()
        .flex()
        .min_w_0()
        .justify_end()
        .child(bubble)
        .into_any_element()
}

/// 답변 Markdown에서 글자만 남긴다. 그래프 카드는 작은 글자로 그리므로 Markdown 표시 대신 기호를 뺀 줄글을 보인다
pub fn answer_plain_text(markdown: &str) -> String {
    let mut lines = Vec::new();
    push_block_lines(&kanvibe_markdown::parse_markdown(markdown), &mut lines);
    lines.join("\n")
}

fn push_block_lines(blocks: &[Block], lines: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Paragraph(inlines)
            | Block::Inlines(inlines)
            | Block::Preformatted(inlines)
            | Block::Heading {
                content: inlines, ..
            } => lines.push(Inline::plain_text(inlines)),
            Block::CodeBlock(code) => lines.extend(code.code.lines().map(str::to_string)),
            Block::BlockQuote(inner) | Block::Aligned { blocks: inner, .. } => {
                push_block_lines(inner, lines)
            }
            Block::List(list) => {
                for item in &list.items {
                    let mut item_lines = Vec::new();
                    push_block_lines(&item.blocks, &mut item_lines);
                    lines.push(format!("• {}", item_lines.join(" ")));
                }
            }
            Block::Table(table) => {
                for row in &table.rows {
                    let cells: Vec<String> = row
                        .cells
                        .iter()
                        .map(|cell| {
                            let mut cell_lines = Vec::new();
                            push_block_lines(&cell.blocks, &mut cell_lines);
                            cell_lines.join(" ")
                        })
                        .collect();
                    lines.push(cells.join(" | "));
                }
            }
            Block::Disclosure(disclosure) => {
                if let Some(summary) = disclosure.summary.as_deref() {
                    push_block_lines(summary, lines);
                }
            }
            Block::ThematicBreak => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 카드 답변은 Markdown 기호 없이 제목·문단·목록·코드의 글자만 줄 단위로 남는다
    #[test]
    fn an_answer_keeps_its_words_without_markdown_marks() {
        let markdown = "## 결과\n\n**빌드**가 끝났습니다.\n\n- `cargo test` 통과\n- 경고 없음\n\n```sh\nmake\n```";

        let plain = answer_plain_text(markdown);

        assert_eq!(
            plain,
            "결과\n빌드가 끝났습니다.\n• cargo test 통과\n• 경고 없음\nmake"
        );
    }
}
