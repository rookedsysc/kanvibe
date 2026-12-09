//! 도구 카드도 말풍선도 아닌 대화 줄(시안 "타임라인 항목"): 할 일 카드와 변화 줄, 압축 구분선, 알림·경고·오류·중단 줄,
//! 웹·하위 에이전트·계획 카드. pane 채팅·대화 기록·세션 그래프가 같은 함수를 쓰고, 그래프는 `RowScale::Compact`로 작게 그린다.
//! 누를 때 할 일(펼침, 전체 보기, 다시 보내기)은 부르는 화면이 머리줄과 단추에 붙인다.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, Pixels, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Transformation, div, px, radians,
};
use kanvibe_ai::tool_activity::TodoChange;
use kanvibe_ai::types::{
    AggregatedAiMessage, AiMessageRole, CompactionTrigger, NoticeLevel, SubAgentCall,
    TimelineNotice, TodoItem, TodoStatus, ToolActivity, ToolActivityDetail, ToolStatus,
};
use kanvibe_domain::i18n::Translator;

use super::super::message_content::render_message;
use super::super::pane_chat::icons::check_mark;
use crate::components::icon::{IconName, icon};
use crate::components::spinner::spinner_ring;
use crate::components::{TailwindText, focus_ring};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{TextScale, ThemeTokens, radius, spacing, text_scale};

/// 줄 크기. 세션 그래프 노드 안에서는 그래프 배율을 곱해 작게 그린다
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowScale {
    Regular,
    /// 세션 그래프 배율
    Compact(f32),
}

impl RowScale {
    fn text(self) -> TextScale {
        match self {
            Self::Regular => text_scale::SM,
            Self::Compact(zoom) => TextScale {
                font_size: px(11.0 * zoom),
                line_height: px(15.0 * zoom),
            },
        }
    }

    fn icon_size(self) -> Pixels {
        match self {
            Self::Regular => px(14.0),
            Self::Compact(zoom) => px(11.0 * zoom),
        }
    }

    fn row_height(self) -> Pixels {
        match self {
            Self::Regular => px(32.0),
            Self::Compact(zoom) => px(20.0 * zoom),
        }
    }

    fn gap(self) -> Pixels {
        match self {
            Self::Regular => spacing(2.0),
            Self::Compact(zoom) => px(4.0 * zoom),
        }
    }
}

fn timeline(translator: &Translator, key: &str) -> String {
    translator.translate(&format!("aiSessions.timeline.{key}"))
}

fn timeline_with(translator: &Translator, key: &str, values: &[(&str, &str)]) -> String {
    translator.translate_with(&format!("aiSessions.timeline.{key}"), values)
}

/// 토큰 수 표시. 1,000 미만은 그대로, 넘으면 반올림한 `k`
pub fn format_token_count(tokens: u64) -> String {
    match tokens < 1000 {
        true => tokens.to_string(),
        false => format!("{}k", (tokens + 500) / 1000),
    }
}

/// 압축 줄 글("자동 압축 · 303k → 35k"). 토큰 수가 없으면 압축 종류만
pub fn compaction_label(
    translator: &Translator,
    trigger: Option<CompactionTrigger>,
    pre_tokens: Option<u64>,
    post_tokens: Option<u64>,
) -> String {
    let label = timeline(
        translator,
        match trigger {
            Some(CompactionTrigger::Auto) => "compactionAuto",
            Some(CompactionTrigger::Manual) => "compactionManual",
            None => "compaction",
        },
    );
    match (pre_tokens, post_tokens) {
        (Some(before), Some(after)) => timeline_with(
            translator,
            "compactionTokens",
            &[
                ("label", &label),
                ("before", &format_token_count(before)),
                ("after", &format_token_count(after)),
            ],
        ),
        _ => label,
    }
}

/// 알림 줄의 읽는 이름("경고: …"). 중단 줄은 원문 대신 "사용자가 중단함"이다
pub fn notice_label(translator: &Translator, notice: &TimelineNotice, text: &str) -> String {
    match notice {
        TimelineNotice::Compaction {
            trigger,
            pre_tokens,
            post_tokens,
        } => compaction_label(translator, *trigger, *pre_tokens, *post_tokens),
        TimelineNotice::Message { level } => {
            format!("{}: {text}", notice_level_label(translator, *level))
        }
        TimelineNotice::Interrupted => timeline(translator, "interrupted"),
    }
}

fn notice_level_label(translator: &Translator, level: NoticeLevel) -> String {
    timeline(
        translator,
        match level {
            NoticeLevel::Info => "noticeLevel.info",
            NoticeLevel::Warning => "noticeLevel.warning",
            NoticeLevel::Error => "noticeLevel.error",
        },
    )
}

/// 압축 구분선, 알림·경고·오류 줄, 흐린 중단 줄. 색만으로 알리지 않고 아이콘과 단계 이름을 함께 둔다
pub fn notice_row(
    theme: &ThemeTokens,
    translator: &Translator,
    notice: &TimelineNotice,
    text: &str,
    scale: RowScale,
) -> AnyElement {
    let label = notice_label(translator, notice, text);
    match notice {
        TimelineNotice::Compaction { .. } => compaction_divider(theme, label, scale),
        TimelineNotice::Message { level } => {
            let (icon_name, color) = match level {
                NoticeLevel::Info => (IconName::Info, theme.status.info),
                NoticeLevel::Warning => (IconName::TriangleAlert, theme.status.warning),
                NoticeLevel::Error => (IconName::CircleAlert, theme.status.error),
            };
            let level_label = notice_level_label(translator, *level);
            notice_line(
                theme,
                icon_name,
                color,
                Some(level_label),
                text,
                label,
                scale,
            )
        }
        TimelineNotice::Interrupted => {
            let shown = label.clone();
            notice_line(
                theme,
                IconName::SquareStop,
                theme.text.secondary,
                None,
                &shown,
                label,
                scale,
            )
        }
    }
}

fn compaction_divider(theme: &ThemeTokens, label: String, scale: RowScale) -> AnyElement {
    let rule = || div().flex_1().h(px(1.0)).bg(theme.border.subtle);
    div()
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(scale.row_height())
        .text_scale(text_scale::XS)
        .text_color(theme.text.secondary)
        .child(rule())
        .child(icon(IconName::FoldVertical, scale.icon_size()).text_color(theme.text.secondary))
        .child(div().flex_none().child(label.clone()))
        .child(rule())
        .child(qa_target_layer(QaTargetDescription {
            role: "separator",
            name: label.clone().into(),
            text: label.into(),
        }))
        .into_any_element()
}

fn notice_line(
    theme: &ThemeTokens,
    icon_name: IconName,
    color: Rgba,
    level_label: Option<String>,
    text: &str,
    qa_name: String,
    scale: RowScale,
) -> AnyElement {
    div()
        .relative()
        .flex()
        .items_start()
        .gap(spacing(2.0))
        .min_h(scale.row_height())
        .py(spacing(1.0))
        .text_scale(scale.text())
        .text_color(theme.text.secondary)
        .child(
            div()
                .flex_none()
                .pt(px(3.0))
                .child(icon(icon_name, scale.icon_size()).text_color(color)),
        )
        .children(level_label.map(|label| div().flex_none().text_color(color).child(label)))
        .child(div().min_w_0().flex_1().child(text.to_string()))
        .child(qa_target_layer(QaTargetDescription {
            role: "note",
            name: qa_name.into(),
            text: text.to_string().into(),
        }))
        .into_any_element()
}

/// 할 일 목록 제목("할 일 1/3")
pub fn todo_title(translator: &Translator, items: &[TodoItem]) -> String {
    let done = items
        .iter()
        .filter(|item| item.status == TodoStatus::Completed)
        .count();
    timeline_with(
        translator,
        "todoTitle",
        &[
            ("done", &done.to_string()),
            ("total", &items.len().to_string()),
        ],
    )
}

/// 할 일 전체 카드. 진행 중인 일은 `activeForm` 글이 있으면 그 글로 보인다
pub fn todo_list_card(
    theme: &ThemeTokens,
    translator: &Translator,
    items: &[TodoItem],
    scale: RowScale,
) -> AnyElement {
    let title = todo_title(translator, items);
    let item_texts: Vec<&str> = items.iter().map(|item| item.text.as_str()).collect();
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(spacing(1.0))
        .p(spacing(3.0))
        .rounded(radius::LG)
        .border_1()
        .border_color(theme.border.subtle)
        .bg(theme.background.surface)
        .text_scale(scale.text())
        .child(
            div()
                .flex()
                .items_center()
                .gap(spacing(2.0))
                .text_color(theme.text.secondary)
                .child(
                    icon(IconName::ListChecks, scale.icon_size()).text_color(theme.text.secondary),
                )
                .child(title.clone()),
        )
        .children(items.iter().map(|item| todo_item_row(theme, item, scale)))
        .child(qa_target_layer(QaTargetDescription {
            role: "region",
            name: title.into(),
            text: item_texts.join("\n").into(),
        }))
        .into_any_element()
}

fn todo_item_row(theme: &ThemeTokens, item: &TodoItem, scale: RowScale) -> AnyElement {
    let size = scale.icon_size();
    let (marker, text_color, text) = match item.status {
        TodoStatus::Completed => (
            check_mark(theme.status.success, size),
            theme.text.secondary,
            item.text.clone(),
        ),
        TodoStatus::InProgress => (
            status_circle(theme.brand.primary, size, true),
            theme.text.primary,
            item.active_text
                .clone()
                .unwrap_or_else(|| item.text.clone()),
        ),
        TodoStatus::Pending => (
            status_circle(theme.text.secondary, size, false),
            theme.text.primary,
            item.text.clone(),
        ),
    };
    div()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .child(
            div()
                .flex_none()
                .size(size)
                .flex()
                .items_center()
                .justify_center()
                .child(marker),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .text_color(text_color)
                .when(item.status == TodoStatus::Completed, |text| {
                    text.line_through()
                })
                .child(text),
        )
        .into_any_element()
}

fn status_circle(color: Rgba, size: Pixels, is_filled: bool) -> AnyElement {
    let diameter = size * 0.7;
    div()
        .size(diameter)
        .rounded(radius::FULL)
        .border_1()
        .border_color(color)
        .flex()
        .items_center()
        .justify_center()
        .when(is_filled, |circle| {
            circle.child(div().size(diameter * 0.45).rounded(radius::FULL).bg(color))
        })
        .into_any_element()
}

/// 할 일 변화 줄 글("'수정' 끝남 · '테스트' 시작 · 할 일 3/4")
pub fn todo_change_label(
    translator: &Translator,
    change: &TodoChange,
    items: &[TodoItem],
) -> String {
    let named = |key: &str, texts: &[String]| -> Vec<String> {
        texts
            .iter()
            .map(|text| timeline_with(translator, key, &[("text", text)]))
            .collect()
    };
    let mut parts = named("todoCompleted", &change.completed);
    parts.extend(named("todoStarted", &change.started));
    parts.extend(named("todoAdded", &change.added));
    parts.push(todo_title(translator, items));
    parts.join(" · ")
}

/// 할 일 변화 한 줄. 누르면 그 시점 목록이 아래에 펼쳐진다
pub fn todo_change_header(
    theme: &ThemeTokens,
    key: &str,
    label: &str,
    toggle_label: &str,
    openness: f32,
    scale: RowScale,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover_text = theme.text.primary;
    div()
        .id(SharedString::from(format!("todo-change-{key}")))
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(scale.row_height())
        .px(spacing(3.0))
        .rounded(radius::FULL)
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .text_scale(scale.text())
        .text_color(theme.text.secondary)
        .cursor_pointer()
        .hover(move |style| style.text_color(hover_text))
        .child(icon(IconName::ListChecks, scale.icon_size()).text_color(theme.text.secondary))
        .child(div().min_w_0().flex_1().truncate().child(label.to_string()))
        .child(chevron(openness, scale.icon_size()).text_color(theme.text.secondary))
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: format!("{label} · {toggle_label}").into(),
            text: label.to_string().into(),
        }))
}

fn chevron(openness: f32, size: Pixels) -> gpui_kit::Svg {
    icon(IconName::ChevronRight, size).with_transformation(Transformation::rotate(radians(
        openness * std::f32::consts::FRAC_PI_2,
    )))
}

/// 웹·하위 에이전트·계획 카드의 머리줄 내용
pub struct TimelineCardHeading {
    pub icon: IconName,
    pub title: String,
    /// 제목 뒤에 흐리게 붙는 글(도메인 뒤 경로, 상태, 도구 수)
    pub details: Vec<String>,
    /// 읽는 이름. 보이는 글과 다를 때만 따로 정한다
    pub qa_name: String,
    pub is_running: bool,
    pub is_failed: bool,
}

/// 카드 머리줄의 내용. 화면에 따로 그릴 원문 값이 없는 도구면 `None`이다
pub fn timeline_card_heading(
    translator: &Translator,
    message: &AggregatedAiMessage,
    activity: &ToolActivity,
) -> Option<TimelineCardHeading> {
    let is_running = message.tool_status == Some(ToolStatus::Running);
    let is_failed = message.tool_status == Some(ToolStatus::Failed);
    let (icon, title, details) = match activity.detail.as_ref()? {
        ToolActivityDetail::Web { url, query, .. } => web_heading(translator, url, query),
        ToolActivityDetail::SubAgent(call) => {
            sub_agent_heading(translator, message, call, is_running)
        }
        ToolActivityDetail::Plan { .. } => {
            let waiting = is_running.then(|| timeline(translator, "planWaiting"));
            (
                IconName::Map,
                timeline(translator, "plan"),
                waiting.into_iter().collect(),
            )
        }
        ToolActivityDetail::Todo { .. } => return None,
    };
    let qa_name = std::iter::once(title.clone())
        .chain(details.iter().cloned())
        .collect::<Vec<_>>()
        .join(" · ");
    Some(TimelineCardHeading {
        icon,
        title,
        details,
        qa_name,
        is_running,
        is_failed,
    })
}

/// 웹 카드 머리줄: 도메인을 제목으로, 경로를 흐리게. 검색은 검색어
fn web_heading(
    translator: &Translator,
    url: &Option<String>,
    query: &Option<String>,
) -> (IconName, String, Vec<String>) {
    let web = timeline(translator, "web");
    if let Some(url) = url {
        let without_scheme = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
        let (domain, path) = without_scheme
            .split_once('/')
            .map_or((without_scheme, ""), |(domain, path)| (domain, path));
        let path = (!path.is_empty()).then(|| format!("/{path}"));
        return (
            IconName::Globe,
            format!("{web} {domain}"),
            path.into_iter().collect(),
        );
    }
    (IconName::Globe, web, query.clone().into_iter().collect())
}

/// 하위 에이전트 머리줄: 맡긴 일, 상태, 도구 수, 실행 중이면 마지막 도구
fn sub_agent_heading(
    translator: &Translator,
    message: &AggregatedAiMessage,
    call: &SubAgentCall,
    is_running: bool,
) -> (IconName, String, Vec<String>) {
    let title = call
        .description
        .clone()
        .or_else(|| call.agent_type.clone())
        .or_else(|| message.tool_name.clone())
        .unwrap_or_default();
    let Some(summary) = call.summary.as_ref() else {
        return (
            IconName::Bot,
            title,
            call.agent_type.clone().into_iter().collect(),
        );
    };
    let is_finished = summary.is_finished && !is_running;
    let status = timeline(
        translator,
        if is_finished {
            "subAgentFinished"
        } else {
            "subAgentRunning"
        },
    );
    let tools = timeline_with(
        translator,
        "subAgentTools",
        &[("count", &summary.tool_count.to_string())],
    );
    let last_tool = (!is_finished).then(|| summary.last_tool.clone()).flatten();
    let details = [Some(status), Some(tools), last_tool]
        .into_iter()
        .flatten()
        .collect();
    (IconName::Bot, title, details)
}

/// 카드 머리줄. 실행 중이면 고리, 실패면 경고 아이콘, 아니면 열림 정도만큼 돈 꺾쇠
pub fn timeline_card_header(
    theme: &ThemeTokens,
    key: &str,
    heading: &TimelineCardHeading,
    openness: f32,
    is_animated: bool,
    scale: RowScale,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let size = scale.icon_size();
    let status_icon = match (heading.is_running, heading.is_failed) {
        (true, _) => div()
            .flex_none()
            .size(size - px(2.0))
            .child(spinner_ring(theme.text.secondary, is_animated))
            .into_any_element(),
        (_, true) => icon(IconName::CircleAlert, size)
            .text_color(theme.status.error)
            .into_any_element(),
        _ => chevron(openness, size)
            .text_color(theme.text.secondary)
            .into_any_element(),
    };
    let hover_background = theme.background.page;
    div()
        .id(SharedString::from(format!("timeline-card-{key}")))
        .relative()
        .flex()
        .items_center()
        .gap(spacing(2.0))
        .min_h(scale.row_height())
        .px(spacing(3.0))
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .text_scale(scale.text())
        .cursor_pointer()
        .hover(move |style| style.bg(hover_background))
        .child(status_icon)
        .child(icon(heading.icon, size).text_color(theme.text.secondary))
        .child(
            div()
                .flex_none()
                .max_w(px(320.0))
                .truncate()
                .text_color(theme.text.primary)
                .child(heading.title.clone()),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_color(theme.text.secondary)
                .child(heading.details.join(" · ")),
        )
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: heading.qa_name.clone().into(),
            text: heading.title.clone().into(),
        }))
}

/// 카드 틀. 머리줄과 펼친 본문을 테두리 안에 둔다
pub fn timeline_card_frame(
    theme: &ThemeTokens,
    header: impl IntoElement,
    body: Option<AnyElement>,
) -> AnyElement {
    div()
        .min_w_0()
        .overflow_hidden()
        .rounded(radius::LG)
        .border_1()
        .border_color(theme.border.subtle)
        .bg(theme.background.surface)
        .child(header)
        .children(body)
        .into_any_element()
}

/// 펼친 카드 본문. 웹은 물은 것·결과·원본 주소, 계획은 마크다운, 하위 에이전트는 마지막 답(실행 중이면 마지막 도구)이다
pub fn timeline_card_body(
    theme: &ThemeTokens,
    translator: &Translator,
    message: &AggregatedAiMessage,
    activity: &ToolActivity,
    key: &str,
    scale: RowScale,
) -> Option<AnyElement> {
    let (qa_name, qa_text, content) = match activity.detail.as_ref()? {
        ToolActivityDetail::Plan { plan } => (
            timeline(translator, "plan"),
            plan.clone(),
            render_message(
                &format!("plan-{key}"),
                plan,
                AiMessageRole::Assistant,
                theme,
            ),
        ),
        ToolActivityDetail::SubAgent(call) => {
            let summary = call.summary.as_ref()?;
            let (label_key, text) = match (
                summary.is_finished,
                &summary.last_answer,
                &summary.last_tool,
            ) {
                (true, Some(answer), _) => ("subAgentLastAnswer", answer.clone()),
                (_, _, Some(tool)) => ("subAgentLastTool", tool.clone()),
                (_, Some(answer), None) => ("subAgentLastAnswer", answer.clone()),
                _ => return None,
            };
            let content = div()
                .flex()
                .flex_col()
                .gap(spacing(1.0))
                .child(
                    div()
                        .text_scale(text_scale::XS)
                        .text_color(theme.text.secondary)
                        .child(timeline(translator, label_key)),
                )
                .child(render_message(
                    &format!("sub-agent-{key}"),
                    &text,
                    AiMessageRole::Assistant,
                    theme,
                ))
                .into_any_element();
            let title = call.description.clone().unwrap_or_default();
            (title, text, content)
        }
        ToolActivityDetail::Web { url, prompt, .. } => {
            let result = activity
                .output_start
                .and_then(|start| super::message_text(message).get(start..))
                .map(str::trim)
                .unwrap_or_default()
                .to_string();
            let asked = prompt
                .clone()
                .map(|prompt| format!("{}: {prompt}", timeline(translator, "webAsked")));
            let lines: Vec<String> = [
                asked,
                Some(result).filter(|text| !text.is_empty()),
                url.clone(),
            ]
            .into_iter()
            .flatten()
            .collect();
            let text = lines.join("\n\n");
            let content = div()
                .flex()
                .flex_col()
                .gap(spacing(2.0))
                .text_color(theme.text.secondary)
                .children(lines.iter().map(|line| div().child(line.clone())))
                .children(
                    url.clone()
                        .map(|url| web_source_link(theme, translator, key, url)),
                )
                .into_any_element();
            (timeline(translator, "web"), text, content)
        }
        ToolActivityDetail::Todo { .. } => return None,
    };
    Some(
        div()
            .id(SharedString::from(format!("timeline-card-body-{key}")))
            .relative()
            .max_h(px(match scale {
                RowScale::Regular => 420.0,
                RowScale::Compact(zoom) => 160.0 * zoom,
            }))
            .overflow_y_scroll()
            .border_t_1()
            .border_color(theme.border.subtle)
            .bg(theme.background.page)
            .p(spacing(3.0))
            .text_scale(scale.text())
            .child(content)
            .child(qa_target_layer(QaTargetDescription {
                role: "region",
                name: qa_name.into(),
                text: qa_text.into(),
            }))
            .into_any_element(),
    )
}

fn web_source_link(
    theme: &ThemeTokens,
    translator: &Translator,
    key: &str,
    url: String,
) -> AnyElement {
    let label = timeline(translator, "webOpenSource");
    div()
        .id(SharedString::from(format!("web-source-{key}")))
        .relative()
        .text_color(theme.brand.primary)
        .cursor_pointer()
        .hover(|style| style.underline())
        .child(label.clone())
        .on_click(move |_, _, cx| cx.open_url(&url))
        .child(qa_target_layer(QaTargetDescription {
            role: "link",
            name: label.clone().into(),
            text: label.into(),
        }))
        .into_any_element()
}

/// 작은 단추(다시 보내기, 하위 대화 전체 보기). 누를 때 할 일은 부르는 화면이 붙인다
pub fn timeline_action_button(
    theme: &ThemeTokens,
    id: String,
    label: String,
    is_disabled: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover_background = theme.button_neutral.hover;
    div()
        .id(SharedString::from(id))
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .min_h(px(28.0))
        .px(spacing(3.0))
        .rounded(radius::MD)
        .bg(theme.button_neutral.base)
        .text_scale(text_scale::XS)
        .text_color(theme.text.primary)
        .tab_index(0)
        .focus_visible({
            let ring = focus_ring(theme);
            move |style| style.shadow(ring)
        })
        .when(is_disabled, |button| button.opacity(0.5))
        .when(!is_disabled, |button| {
            button
                .cursor_pointer()
                .hover(move |style| style.bg(hover_background))
        })
        .child(label.clone())
        .child(qa_target_layer(QaTargetDescription {
            role: "button",
            name: label.clone().into(),
            text: label.into(),
        }))
}

/// 세션 그래프 노드 안의 작은 줄. 알림·카드·할 일은 채팅과 같은 모양을 작게, 도구는 이름과 대상 한 줄,
/// 나머지 메시지는 역할 이름과 글이다
pub fn compact_message_row(
    theme: &ThemeTokens,
    translator: &Translator,
    message: &AggregatedAiMessage,
    key: &str,
    zoom: f32,
) -> AnyElement {
    let scale = RowScale::Compact(zoom);
    let text = super::message_text(message);
    if let Some(notice) = message.notice.as_ref() {
        return notice_row(theme, translator, notice, text, scale);
    }
    if let Some(activity) = message.tool_activity.as_ref() {
        if let Some(ToolActivityDetail::Todo { items }) = activity.detail.as_ref() {
            return compact_line(
                theme,
                IconName::ListChecks,
                todo_title(translator, items),
                scale,
            );
        }
        if let Some(heading) = timeline_card_heading(translator, message, activity) {
            let header = timeline_card_header(theme, key, &heading, 0.0, false, scale);
            return timeline_card_frame(theme, header, None);
        }
        let line = [message.tool_name.clone(), activity.subject.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        return compact_line(theme, IconName::ChevronRight, line, scale);
    }
    let label = message
        .tool_name
        .clone()
        .unwrap_or_else(|| super::role_label(translator, message.role));
    div()
        .flex()
        .flex_col()
        .gap(px(2.0 * zoom))
        .p(px(5.0 * zoom))
        .rounded(px(4.0 * zoom))
        .bg(match message.role {
            AiMessageRole::User => theme.background.overlay,
            _ => theme.background.surface,
        })
        .text_scale(scale.text())
        .child(
            div()
                .text_size(px(10.0 * zoom))
                .text_color(theme.text.muted)
                .child(label),
        )
        .child(div().text_color(theme.text.primary).child(text.to_string()))
        .into_any_element()
}

fn compact_line(
    theme: &ThemeTokens,
    icon_name: IconName,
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
        .child(icon(icon_name, scale.icon_size()).text_color(theme.text.secondary))
        .child(div().min_w_0().flex_1().truncate().child(text))
        .into_any_element()
}
