//! 작업 상세의 터미널 창 오른쪽에 세션 종류와 브랜치를 표시한다.

use super::data::TaskDetailSnapshot;
use crate::components::TailwindText;
use crate::components::tooltip::text_tooltip;
use crate::theme::ThemeTokens;
use gpui_kit::{
    InteractiveElement, IntoElement, ParentElement, Rgba, StatefulInteractiveElement, Styled, div,
    px,
};

/// `#rrggbb`을 색으로. 형식이 다르면 검정
pub fn css_hex(color: &str) -> Rgba {
    let digits = color.trim().trim_start_matches('#');
    let value = match digits.len() {
        6 => u32::from_str_radix(digits, 16).ok(),
        _ => None,
    };
    gpui_kit::rgb(value.unwrap_or(0))
}

pub fn render_session_context(
    snapshot: &TaskDetailSnapshot,
    theme: &ThemeTokens,
) -> impl IntoElement {
    let branch = snapshot
        .task
        .branch_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .or_else(|| {
            snapshot
                .project
                .as_ref()
                .map(|project| project.name.as_str())
        });
    let colors = theme.task_tabs();
    div()
        .id("terminal-task-context")
        .role(gpui_kit::Role::Group)
        .aria_label(snapshot.task.title.clone())
        .relative()
        .child(crate::qa::targets::qa_target_layer(
            crate::qa::targets::QaTargetDescription {
                role: "group",
                name: snapshot.task.title.clone().into(),
                text: String::new().into(),
            },
        ))
        .flex()
        .items_center()
        .min_w_0()
        .gap(px(8.0))
        .text_size(px(11.0))
        .line_height(px(16.5))
        .tooltip(text_tooltip(snapshot.task.title.clone()))
        .children(snapshot.task.session_type.map(|kind| {
            div()
                .flex_none()
                .mono(700)
                .text_color(colors.foreground)
                .child(kind.as_str())
        }))
        .children(branch.map(|name| {
            div()
                .max_w(px(150.0))
                .min_w_0()
                .truncate()
                .text_color(colors.secondary)
                .child(name.to_owned())
        }))
}
