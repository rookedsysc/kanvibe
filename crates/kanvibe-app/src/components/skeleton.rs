//! 내용을 받는 동안 그 자리에 두는 회색 줄(스켈레톤)과 그 위를 훑는 빛(시안 C1·D3).
//! 줄 모양만 그리고 글은 없으므로, 기다리는 중이라는 글은 접근성 이름(`status`)으로 함께 남긴다.
//! 한 묶음의 줄은 같은 시각을 읽어 빛이 함께 움직이고, QA 재생에서는 빛 없이 멈춘다.

use gpui_kit::{
    AnyElement, IntoElement, ParentElement, Pixels, Rgba, Styled, div, linear_color_stop,
    linear_gradient, px, relative,
};

use super::motion::repeating_frame_request;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::{ThemeTokens, radius, spacing};

/// 빛 띠가 한 번 지나가는 주기
const SWEEP_PERIOD_MS: u128 = 1400;
/// 빛 띠 폭(줄 폭에 대한 비율)
const SWEEP_WIDTH: f32 = 0.5;
const LINE_HEIGHT: f32 = 12.0;
/// 선택창 목록 줄 너비(시안 C1)
const LIST_LINE_WIDTHS: [f32; 4] = [0.72, 0.55, 0.64, 0.48];

/// 선택창이 목록을 받는 동안의 줄들. `label`은 접근성 이름("로딩 중...")이다
pub fn skeleton_list(theme: &ThemeTokens, label: String, is_animated: bool) -> AnyElement {
    let sweep = sweep_position(is_animated);
    let lines = LIST_LINE_WIDTHS.map(|width| {
        div()
            .py(spacing(2.0))
            .child(skeleton_bar(theme, relative(width), px(LINE_HEIGHT), sweep))
    });
    skeleton_frame(label, is_animated)
        .px(spacing(4.0))
        .py(spacing(3.0))
        .children(lines)
        .into_any_element()
}

/// 대화를 처음 받는 동안의 대화 모양: 오른쪽 사용자 말풍선, 도구 묶음 머리줄, 답변 줄
pub fn skeleton_conversation(theme: &ThemeTokens, label: String, is_animated: bool) -> AnyElement {
    let sweep = sweep_position(is_animated);
    let bar = |width: f32, height: f32| skeleton_bar(theme, relative(width), px(height), sweep);
    let user_bubble = div().flex().justify_end().child(bar(0.45, 36.0));
    let tool_header = bar(0.38, 28.0);
    let answer_lines = div()
        .flex()
        .flex_col()
        .gap(spacing(2.0))
        .child(bar(0.92, LINE_HEIGHT))
        .child(bar(0.84, LINE_HEIGHT))
        .child(bar(0.58, LINE_HEIGHT));
    skeleton_frame(label, is_animated)
        .w_full()
        .flex()
        .flex_col()
        .gap(spacing(5.0))
        .child(user_bubble)
        .child(tool_header)
        .child(answer_lines)
        .child(div().flex().justify_end().child(bar(0.32, 36.0)))
        .into_any_element()
}

/// 줄 묶음의 바깥. 움직이는 동안 다음 프레임을 부르고, 기다리는 중이라는 접근성 이름을 단다
fn skeleton_frame(label: String, is_animated: bool) -> gpui_kit::Div {
    div()
        .relative()
        .children(is_animated.then(repeating_frame_request))
        .child(qa_target_layer(QaTargetDescription {
            role: "status",
            name: label.clone().into(),
            text: label.into(),
        }))
}

/// 지금 빛 띠의 왼쪽 끝(줄 폭 비율). 띠가 줄 왼쪽 밖에서 들어와 오른쪽 밖으로 나간다
fn sweep_position(is_animated: bool) -> Option<f32> {
    is_animated.then(|| {
        let clock_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        sweep_position_at(clock_ms)
    })
}

fn sweep_position_at(clock_ms: u128) -> f32 {
    let phase = (clock_ms % SWEEP_PERIOD_MS) as f32 / SWEEP_PERIOD_MS as f32;
    phase * (1.0 + SWEEP_WIDTH) - SWEEP_WIDTH
}

fn skeleton_bar(
    theme: &ThemeTokens,
    width: gpui_kit::DefiniteLength,
    height: Pixels,
    sweep: Option<f32>,
) -> AnyElement {
    let band = sweep.map(|left| sweep_band(theme, left));
    div()
        .relative()
        .overflow_hidden()
        .w(width)
        .h(height)
        .rounded(radius::MD)
        .bg(theme.border.subtle)
        .children(band)
        .into_any_element()
}

/// 가운데가 가장 밝은 빛 띠. 두 색 그라디언트 두 쪽을 이어 붙인다
fn sweep_band(theme: &ThemeTokens, left: f32) -> AnyElement {
    let shine = theme.background.surface;
    let clear = Rgba { a: 0.0, ..shine };
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(left))
        .w(relative(SWEEP_WIDTH))
        .flex()
        .child(div().h_full().w_1_2().bg(linear_gradient(
            90.0,
            linear_color_stop(clear, 0.0),
            linear_color_stop(shine, 1.0),
        )))
        .child(div().h_full().w_1_2().bg(linear_gradient(
            90.0,
            linear_color_stop(shine, 0.0),
            linear_color_stop(clear, 1.0),
        )))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_band_enters_from_the_left_and_leaves_past_the_right() {
        assert_eq!(sweep_position_at(0), -SWEEP_WIDTH);
        let near_end = sweep_position_at(SWEEP_PERIOD_MS - 1);
        assert!(
            near_end > 0.99,
            "주기 끝에는 띠가 오른쪽 끝을 지난다: {near_end}"
        );
        assert_eq!(sweep_position(false), None);
    }
}
