//! 채팅의 도구 묶음 머리줄과 도구 카드(Paseo `OverviewToolCallGroupView`·`ExpandableBadge`·`ShellDetailSection`).
//! 진행 중인 묶음은 펼친 채 최근 도구를 머리줄에 보이고, 끝나면 저절로 접혀 "명령 7개 실행, 다른 도구 2개 사용"과 체크가 남는다(시안 B3).
//! 펼치면 왼쪽 세로선 안쪽에 도구 카드가 보인다. 묶음과 카드는 누르면 높이를 움직여 펼치고 꺾쇠가 돈다(시안 E1).
//! 셸 카드는 `$ 명령`을 터미널처럼 칠하고 그 아래에 결과를 고정폭으로 보인다.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, Transformation, div, px, radians,
};
use kanvibe_ai::AiSessionProvider;
use kanvibe_ai::tool_activity::ToolCallRunSummary;
use kanvibe_ai::types::{AggregatedAiMessage, ToolActivity, ToolActivityKind, ToolStatus};
use kanvibe_domain::i18n::Translator;
use kanvibe_markdown::highlight::highlight_shell_command;

use super::super::chat_message::message_text;
use super::super::message_content::selectable_text::{RichTextSpans, SelectableRichText};
use super::super::message_content::{CODE_FONT_SIZE, keep_horizontal_wheel_in_frame, syntax_color};
use super::icons::check_mark;
use super::view::PaneChatView;
use super::visible_transcript::VisibleTranscriptRow;
use crate::components::icon::{IconName, icon};
use crate::components::motion::{
    DISCLOSURE_DURATION, RUN_COLLAPSE_DURATION, breathing_opacity, collapsible,
    repeating_frame_request,
};
use crate::components::spinner::{is_spinner_animated, spinner_ring};
use crate::components::{TailwindText, focus_ring};
use crate::fonts::mono_font;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

/// 펼친 묶음 본문의 최대 높이. 넘치면 묶음 안에서 스크롤한다(Paseo `TOOL_CALL_GROUP_MAX_HEIGHT`)
const RUN_BODY_MAX_HEIGHT: f32 = 400.0;
/// 세로선에서 카드까지 들여쓴 거리(Paseo `INDENT_RAIL_CONTENT_OFFSET`)
const RAIL_CONTENT_OFFSET: f32 = 21.0;
const RAIL_LEFT: f32 = 1.0;
const RAIL_WIDTH: f32 = 1.0;
/// 도구 카드 본문의 최대 높이. 긴 출력은 카드 안에서 스크롤한다
const TOOL_DETAIL_MAX_HEIGHT: f32 = 320.0;
const HEADER_ICON_SIZE: f32 = 14.0;
const CODE_LINE_HEIGHT: f32 = 18.0;
/// 테스트가 도구 출력 글의 위치(가로 스크롤 반영)를 찾는 키
const TOOL_OUTPUT_TEXT_SELECTOR: &str = "tool-card-output-text";

/// 묶음 하나를 그리는 데 필요한 값
pub(super) struct ToolCallRunView<'run> {
    pub key: &'run str,
    pub label: String,
    /// 진행 중 묶음(실행 중 도구가 있거나, 대화 맨 끝에서 에이전트가 이어 일하는 중)
    pub is_loading: bool,
    pub rows: &'run [VisibleTranscriptRow],
    pub provider: AiSessionProvider,
}

/// 펼친 묶음의 스크롤과 마지막으로 보여 준 줄. 새 호출이 붙을 때만 맨 아래로 내리고, 펼치기만 했을 때는 읽던 자리를 둔다
pub(super) struct ToolRunScroll {
    handle: ScrollHandle,
    revealed_row_key: String,
}

/// 묶음 열쇠별 스크롤. 그리기는 `&self`로 돌아 내부 가변성으로 둔다
pub(super) type ToolRunScrolls = RefCell<HashMap<String, ToolRunScroll>>;

impl PaneChatView {
    pub(super) fn render_tool_call_run(
        &self,
        theme: &ThemeTokens,
        run: ToolCallRunView<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.is_disclosure_open(run.key, run.is_loading);
        let duration = match self.disclosure_choices.contains_key(run.key) {
            true => DISCLOSURE_DURATION,
            false => RUN_COLLAPSE_DURATION,
        };
        let (openness, content_height) = self.disclosure_openness(run.key, is_open, duration, cx);
        let toggle_key = run.key.to_string();
        let header = run_header(theme, &self.translator, &run, is_open, openness, cx).on_click(
            cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
        );
        let body = (openness > 0.0).then(|| {
            collapsible(
                self.render_run_body(theme, &run, cx),
                openness,
                content_height,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(spacing(1.0))
            .child(header)
            .children(body)
            .into_any_element()
    }

    fn render_run_body(
        &self,
        theme: &ThemeTokens,
        run: &ToolCallRunView<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let latest_row_key = run.rows.last().map_or("", |row| row.key.as_str());
        let scroll_handle = self.follow_latest_tool_call(run.key, latest_row_key);
        let attachment_context = self.attachment_context();
        let rows: Vec<AnyElement> = run
            .rows
            .iter()
            .map(|row| {
                self.render_message_row(
                    theme,
                    &row.message,
                    &row.key,
                    run.provider,
                    attachment_context.clone(),
                    cx,
                )
            })
            .collect();
        div()
            .id(SharedString::from(format!("tool-run-body-{}", run.key)))
            .max_h(px(RUN_BODY_MAX_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&scroll_handle)
            .child(
                div()
                    .ml(px(RAIL_LEFT))
                    .border_l(px(RAIL_WIDTH))
                    .border_color(theme.border.subtle)
                    .pl(px(RAIL_CONTENT_OFFSET - RAIL_LEFT - RAIL_WIDTH))
                    .pt(spacing(1.0))
                    .flex()
                    .flex_col()
                    .gap(spacing(2.0))
                    .children(rows),
            )
            .into_any_element()
    }

    /// 묶음의 스크롤 핸들. 마지막 줄이 바뀌었으면(처음 펼침 포함) 다음 배치 때 맨 아래로 내린다
    fn follow_latest_tool_call(&self, run_key: &str, latest_row_key: &str) -> ScrollHandle {
        let mut scrolls = self.tool_run_scrolls.borrow_mut();
        let scroll = scrolls
            .entry(run_key.to_string())
            .or_insert_with(|| ToolRunScroll {
                handle: ScrollHandle::new(),
                revealed_row_key: String::new(),
            });
        if scroll.revealed_row_key != latest_row_key {
            scroll.revealed_row_key = latest_row_key.to_string();
            scroll.handle.scroll_to_bottom();
        }
        scroll.handle.clone()
    }

    /// 리더가 구조를 읽어 둔 도구 호출 한 줄(Paseo `ExpandableBadge`). 머리줄을 누르면 명령과 결과가 펼쳐진다
    pub(super) fn render_tool_card(
        &self,
        theme: &ThemeTokens,
        message: &AggregatedAiMessage,
        activity: &ToolActivity,
        key: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = self.is_disclosure_open(key, false);
        let (openness, content_height) =
            self.disclosure_openness(key, is_open, DISCLOSURE_DURATION, cx);
        let toggle_key = key.to_string();
        let header = tool_card_header(
            theme,
            &self.translator,
            message,
            activity,
            key,
            openness,
            cx,
        )
        .on_click(
            cx.listener(move |view, _, _, cx| view.toggle_disclosure(&toggle_key, is_open, cx)),
        );
        div()
            .min_w_0()
            .overflow_hidden()
            .rounded(radius::LG)
            .border_1()
            .border_color(theme.border.subtle)
            .bg(theme.background.surface)
            .child(header)
            .when(openness > 0.0, |card| {
                card.child(collapsible(
                    tool_card_detail(theme, message, activity, key),
                    openness,
                    content_height,
                ))
            })
            .into_any_element()
    }
}

/// 묶음 머리줄. 진행 중이면 고리와 최근 도구(숨쉬듯 흐려짐)와 호출 수를, 끝나면 과거형 요약과 체크를 보인다.
/// 끝난 묶음은 마우스를 올리거나 펼치면 체크 자리에 꺾쇠가 보인다(Paseo 아이콘 칸)
fn run_header(
    theme: &ThemeTokens,
    translator: &Translator,
    run: &ToolCallRunView<'_>,
    is_open: bool,
    openness: f32,
    cx: &Context<PaneChatView>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label = match run.is_loading {
        true => run
            .rows
            .last()
            .map_or_else(|| run.label.clone(), |row| tool_title(&row.message)),
        false => run.label.clone(),
    };
    let group_name = SharedString::from(format!("tool-run-{}", run.key));
    let active_text = theme.text.primary;
    let active_background = theme.background.surface;
    let icon_slot = if run.is_loading {
        loading_icon(theme, cx)
    } else {
        hover_swapped_icon(theme, group_name.clone(), openness)
    };
    let is_animated = is_spinner_animated(cx);
    let label_opacity = match run.is_loading {
        true => breathing_opacity(is_animated),
        false => 1.0,
    };
    let call_count = run.is_loading.then(|| {
        translator.translate_with(
            "paneChat.toolCallCount",
            &[("count", &run.rows.len().to_string())],
        )
    });
    let toggle_label = toggle_label(translator, is_open);
    div()
        .id(SharedString::from(format!("tool-run-{}", run.key)))
        .group(group_name)
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(px(32.0))
        .px(spacing(3.0))
        .rounded(radius::FULL)
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .text_scale(text_scale::SM)
        .text_color(if is_open || run.is_loading {
            active_text
        } else {
            theme.text.secondary
        })
        .cursor_pointer()
        .when(is_open, |header| header.bg(active_background))
        .hover(move |style| style.bg(active_background).text_color(active_text))
        .child(icon_slot)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .opacity(label_opacity)
                .child(label.clone()),
        )
        .children(call_count.map(|count| {
            div()
                .flex_none()
                .text_scale(text_scale::XS)
                .text_color(theme.text.secondary)
                .child(count)
        }))
        .children((run.is_loading && is_animated).then(repeating_frame_request))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: format!("{label} · {toggle_label}").into(),
            text: label.into(),
        }))
}

/// 쉴 때 체크, 호버하면 접힌 꺾쇠. 펼치는 동안과 펼친 뒤에는 열림 정도만큼 돈 꺾쇠다
fn hover_swapped_icon(theme: &ThemeTokens, group_name: SharedString, openness: f32) -> AnyElement {
    let size = px(HEADER_ICON_SIZE);
    if openness > 0.0 {
        return turning_chevron(openness, size)
            .text_color(theme.text.primary)
            .into_any_element();
    }
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(
            div()
                .absolute()
                .size(size)
                .group_hover(group_name.clone(), |style| style.opacity(0.0))
                .child(check_mark(theme.status.success, size)),
        )
        .child(
            icon(IconName::ChevronRight, size)
                .absolute()
                .text_color(theme.text.primary)
                .opacity(0.0)
                .group_hover(group_name, |style| style.opacity(1.0)),
        )
        .into_any_element()
}

/// 열림 정도만큼 아래로 돈 꺾쇠(0 오른쪽 ~ 1 아래)
pub(super) fn turning_chevron(openness: f32, size: gpui_kit::Pixels) -> gpui_kit::Svg {
    icon(IconName::ChevronRight, size).with_transformation(Transformation::rotate(radians(
        openness * std::f32::consts::FRAC_PI_2,
    )))
}

fn loading_icon(theme: &ThemeTokens, cx: &Context<PaneChatView>) -> AnyElement {
    div()
        .flex_none()
        .size(px(HEADER_ICON_SIZE - 2.0))
        .child(spinner_ring(theme.text.secondary, is_spinner_animated(cx)))
        .into_any_element()
}

fn toggle_label(translator: &Translator, is_open: bool) -> String {
    translator.translate(if is_open {
        "aiSessions.collapseTool"
    } else {
        "aiSessions.expandTool"
    })
}

/// 카드 머리줄: 상태 아이콘, 도구 이름, 대상(명령 첫 줄·경로). 실패는 색만으로 알리지 않고 아이콘과 "실패"를 함께 둔다
fn tool_card_header(
    theme: &ThemeTokens,
    translator: &Translator,
    message: &AggregatedAiMessage,
    activity: &ToolActivity,
    key: &str,
    openness: f32,
    cx: &Context<PaneChatView>,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let name = tool_display_name(activity.kind, message.tool_name.as_deref());
    let is_failed = message.tool_status == Some(ToolStatus::Failed);
    let status_icon = match message.tool_status {
        Some(ToolStatus::Running) => loading_icon(theme, cx),
        Some(ToolStatus::Failed) => icon(IconName::CircleAlert, px(HEADER_ICON_SIZE))
            .text_color(theme.status.error)
            .into_any_element(),
        _ => turning_chevron(openness, px(HEADER_ICON_SIZE))
            .text_color(theme.text.secondary)
            .into_any_element(),
    };
    let failed_label = is_failed.then(|| translator.translate("aiSessions.toolStatus.failed"));
    let hover_background = theme.background.page;
    div()
        .id(SharedString::from(format!("tool-card-{key}")))
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(px(32.0))
        .px(spacing(3.0))
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .text_scale(text_scale::SM)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background))
        .child(status_icon)
        .child(
            div()
                .flex_none()
                .text_color(theme.text.primary)
                .child(name.clone()),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_color(theme.text.secondary)
                .children(activity.subject.clone()),
        )
        .children(failed_label.clone().map(|label| {
            div()
                .flex_none()
                .text_scale(text_scale::XS)
                .text_color(theme.status.error)
                .child(label)
        }))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: [Some(name.clone()), activity.subject.clone(), failed_label]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
                .into(),
            text: name.into(),
        }))
}

/// 도구 카드 머리줄의 이름과 대상("Shell make"). 작업 중 미리보기와 진행 중 묶음 머리줄도 같은 글을 쓴다
pub(super) fn tool_title(message: &AggregatedAiMessage) -> String {
    let activity = message.tool_activity.as_ref();
    let name = match activity {
        Some(activity) => tool_display_name(activity.kind, message.tool_name.as_deref()),
        None => message
            .tool_name
            .clone()
            .unwrap_or_else(|| "Tool".to_string()),
    };
    let subject = activity.and_then(|activity| activity.subject.clone());
    std::iter::once(name)
        .chain(subject)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Paseo 표시 이름(`Shell`·`Read`·`Edit`). 그 밖의 도구는 기록된 이름 그대로다
fn tool_display_name(kind: ToolActivityKind, tool_name: Option<&str>) -> String {
    match kind {
        ToolActivityKind::Shell => "Shell".to_string(),
        ToolActivityKind::Edit => "Edit".to_string(),
        ToolActivityKind::Write => "Write".to_string(),
        ToolActivityKind::Read => "Read".to_string(),
        ToolActivityKind::Search => "Search".to_string(),
        ToolActivityKind::Web => "Web".to_string(),
        ToolActivityKind::SubAgent
        | ToolActivityKind::Plan
        | ToolActivityKind::Todo
        | ToolActivityKind::Other => tool_name.unwrap_or("Tool").to_string(),
    }
}

/// 펼친 카드 본문. 고정폭 글자, 줄바꿈 없이 가로 스크롤, 길면 세로 스크롤
fn tool_card_detail(
    theme: &ThemeTokens,
    message: &AggregatedAiMessage,
    activity: &ToolActivity,
    key: &str,
) -> AnyElement {
    let spans = tool_detail_spans(theme, message, activity);
    let qa_target = qa_target_layer(QaTargetDescription {
        role: "region",
        name: tool_display_name(activity.kind, message.tool_name.as_deref()).into(),
        text: spans.text.clone().into(),
    });
    div()
        .id(SharedString::from(format!("tool-card-detail-{key}")))
        .relative()
        .max_h(px(TOOL_DETAIL_MAX_HEIGHT))
        .overflow_y_scroll()
        .border_t_1()
        .border_color(theme.border.subtle)
        .bg(theme.background.page)
        .child(
            div()
                .id(SharedString::from(format!("tool-card-code-{key}")))
                .flex()
                .overflow_x_scroll()
                .on_scroll(keep_horizontal_wheel_in_frame)
                .p(spacing(3.0))
                .text_size(px(CODE_FONT_SIZE))
                .line_height(px(CODE_LINE_HEIGHT))
                .whitespace_nowrap()
                // 글이 틀 너비로 줄지 않고 가장 긴 줄만큼 넓어져야 넘친 부분이 가로 스크롤 범위가 된다
                .child(
                    div()
                        .flex_none()
                        .debug_selector(|| TOOL_OUTPUT_TEXT_SELECTOR.into())
                        .child(SelectableRichText::new(
                            SharedString::from(format!("tool-card-text-{key}")),
                            spans,
                            theme.brand.text_selection.into(),
                        )),
                ),
        )
        .child(qa_target)
        .into_any_element()
}

/// 셸이면 `$ 명령`(칠함)과 결과, 그 밖에는 기록된 글 그대로
fn tool_detail_spans(
    theme: &ThemeTokens,
    message: &AggregatedAiMessage,
    activity: &ToolActivity,
) -> RichTextSpans {
    let mut spans = RichTextSpans::default();
    let primary = code_run(theme.text.primary);
    if activity.commands.is_empty() {
        spans.push(message_text(message).trim_end_matches('\n'), &primary);
        return spans;
    }
    let prompt = code_run(theme.text.muted);
    for (index, command) in activity.commands.iter().enumerate() {
        if index > 0 {
            spans.push("\n", &primary);
        }
        spans.push("$ ", &prompt);
        for span in highlight_shell_command(command.trim_end_matches('\n')) {
            let color = span
                .class
                .and_then(|class| class.syntax_role())
                .map_or(theme.text.primary, |role| syntax_color(role, theme));
            spans.push(&span.text, &code_run(color));
        }
    }
    let output = tool_output(message, activity).trim_start_matches('\n');
    if !output.is_empty() {
        spans.push("\n\n", &primary);
        spans.push(output.trim_end_matches('\n'), &primary);
    }
    spans
}

/// 합쳐진 글에서 결과 부분. 결과 위치를 모르면 결과가 없는 것으로 본다
fn tool_output<'message>(
    message: &'message AggregatedAiMessage,
    activity: &ToolActivity,
) -> &'message str {
    activity
        .output_start
        .and_then(|start| message_text(message).get(start..))
        .unwrap_or_default()
}

fn code_run(color: gpui_kit::Rgba) -> gpui_kit::TextRun {
    gpui_kit::TextRun {
        len: 0,
        font: mono_font(400),
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// 묶음 요약 한 줄(Paseo `useOverviewSummaryLabel`). 0인 항목은 빼고, 도구가 하나도 없으면 "생각"이다
pub(super) fn tool_call_run_label(translator: &Translator, summary: &ToolCallRunSummary) -> String {
    let counted_parts = [
        (summary.edited_file_count, "editedFiles"),
        (summary.command_count, "commands"),
        (summary.read_file_count, "readFiles"),
        (summary.search_count, "searches"),
        (summary.web_count, "webs"),
        (summary.other_tool_count, "otherTools"),
    ];
    let parts: Vec<String> = counted_parts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, key)| {
            let plural = if count == 1 { "one" } else { "other" };
            translator.translate_with(
                &format!("aiSessions.toolCallGroup.{key}.{plural}"),
                &[("count", &count.to_string())],
            )
        })
        .collect();
    let joined = match parts.as_slice() {
        [] => return translator.translate("aiSessions.toolCallGroup.thought"),
        [only] => only.clone(),
        [first, second] => translator.translate_with(
            "aiSessions.toolCallGroup.joinTwo",
            &[("first", first), ("second", second)],
        ),
        [rest @ .., last] => {
            let separator = translator.translate("aiSessions.toolCallGroup.separator");
            translator.translate_with(
                "aiSessions.toolCallGroup.joinMany",
                &[("rest", &rest.join(&separator)), ("last", last)],
            )
        }
    };
    capitalize_first(&joined)
}

fn capitalize_first(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use kanvibe_domain::i18n::Locale;
    use kanvibe_markdown::highlight::SyntaxRole;

    use super::*;
    use crate::theme::ThemeMode;

    fn summary(edited: usize, commands: usize, other: usize) -> ToolCallRunSummary {
        ToolCallRunSummary {
            edited_file_count: edited,
            command_count: commands,
            other_tool_count: other,
            ..ToolCallRunSummary::default()
        }
    }

    #[test]
    fn shell_detail_colors_the_command_like_a_terminal_and_keeps_the_output_plain() {
        let theme = ThemeTokens::for_mode(ThemeMode::Dark);
        let mut message = AggregatedAiMessage::plain(
            kanvibe_ai::types::AiMessageRole::Tool,
            None,
            "git log -5\n\nabc123 fix",
        );
        let activity = ToolActivity {
            kind: ToolActivityKind::Shell,
            subject: None,
            commands: vec!["git log -5".into()],
            output_start: Some(12),
            detail: None,
        };
        message.tool_activity = Some(activity.clone());

        let spans = tool_detail_spans(&theme, &message, &activity);
        assert_eq!(spans.text, "$ git log -5\n\nabc123 fix");
        let run_colors: Vec<(String, gpui_kit::Hsla)> = spans
            .runs
            .iter()
            .scan(0, |start, run| {
                let text = spans.text[*start..*start + run.len].to_string();
                *start += run.len;
                Some((text, run.color))
            })
            .collect();
        let color_of = |text: &str| {
            run_colors
                .iter()
                .find(|(run_text, _)| run_text == text)
                .map(|(_, color)| *color)
        };
        assert_eq!(color_of("$ "), Some(theme.text.muted.into()));
        assert_eq!(
            color_of("git"),
            Some(syntax_color(SyntaxRole::Title, &theme).into())
        );
        assert_eq!(
            color_of("-5"),
            Some(syntax_color(SyntaxRole::Keyword, &theme).into())
        );
        assert_eq!(color_of("abc123 fix"), Some(theme.text.primary.into()));
    }

    /// 넓은 셸 결과를 펼친 카드를 대화처럼 세로로 스크롤하는 틀 안에 둔다
    struct ToolCardTranscriptTestView {
        message: AggregatedAiMessage,
        activity: ToolActivity,
        transcript_scroll: ScrollHandle,
    }

    impl gpui_kit::Render for ToolCardTranscriptTestView {
        fn render(
            &mut self,
            _window: &mut gpui_kit::Window,
            cx: &mut gpui_kit::Context<Self>,
        ) -> impl IntoElement {
            let theme = *cx.global::<ThemeTokens>();
            div()
                .id("transcript")
                .h(px(400.0))
                .w(px(600.0))
                .overflow_y_scroll()
                .track_scroll(&self.transcript_scroll)
                .child(tool_card_detail(
                    &theme,
                    &self.message,
                    &self.activity,
                    "card-1",
                ))
                .child(div().h(px(2000.0)))
        }
    }

    #[gpui_kit::test]
    fn sliding_a_wide_tool_output_sideways_leaves_the_transcript_where_it_was(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let launch = crate::qa::options::LaunchOptions {
            data_dir: None,
            initial_route: "/ko".into(),
            window_size: crate::qa::options::DEFAULT_WINDOW_SIZE,
            qa: None,
        };
        cx.update(|cx| crate::init_app(&launch, cx).expect("app init"));
        let wide_output = "TMP_ENV=/private/tmp/scratchpad/deactivate_run.env ".repeat(8);
        let mut message = AggregatedAiMessage::plain(
            kanvibe_ai::types::AiMessageRole::Tool,
            None,
            &format!("cat run.env\n\n{wide_output}"),
        );
        let activity = ToolActivity {
            kind: ToolActivityKind::Shell,
            subject: None,
            commands: vec!["cat run.env".into()],
            output_start: Some(13),
            detail: None,
        };
        message.tool_activity = Some(activity.clone());
        let transcript_scroll = ScrollHandle::new();
        let view_scroll = transcript_scroll.clone();
        let (_view, cx) = cx.add_window_view(move |_, _| ToolCardTranscriptTestView {
            message,
            activity,
            transcript_scroll: view_scroll,
        });
        cx.run_until_parked();
        let before = cx
            .debug_bounds(TOOL_OUTPUT_TEXT_SELECTOR)
            .expect("도구 출력 글");

        cx.simulate_event(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(100.0), px(20.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(-200.0), px(0.0))),
            touch_phase: gpui_kit::TouchPhase::Started,
            ..Default::default()
        });
        let after = cx
            .debug_bounds(TOOL_OUTPUT_TEXT_SELECTOR)
            .expect("도구 출력 글");
        assert_eq!(after.origin.x, before.origin.x - px(200.0));
        assert_eq!(transcript_scroll.offset().y, px(0.0));
    }

    #[test]
    fn run_labels_follow_paseo_wording_and_order() {
        let english = Translator::new(Locale::En, "taskDetail");
        let korean = Translator::new(Locale::Ko, "taskDetail");

        assert_eq!(
            tool_call_run_label(&english, &summary(0, 7, 2)),
            "Ran 7 commands and used 2 other tools"
        );
        assert_eq!(
            tool_call_run_label(&english, &summary(1, 1, 1)),
            "Edited 1 file, ran 1 command, and used 1 other tool"
        );
        assert_eq!(
            tool_call_run_label(&korean, &summary(2, 7, 2)),
            "파일 2개 수정, 명령 7개 실행, 다른 도구 2개 사용"
        );
        assert_eq!(
            tool_call_run_label(&korean, &ToolCallRunSummary::default()),
            "생각"
        );
    }
}
