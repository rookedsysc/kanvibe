//! 채팅 화면의 짧은 움직임: 펼침·접힘 높이, 아이콘 숨쉬기, 글 위를 훑는 빛.
//! 한 번 일어나는 전환은 실행기 시계(`background_executor().now()`)로 재서 시험이 시계를 앞당겨 끝 상태를 볼 수 있고,
//! 계속 도는 효과는 진행 중 고리처럼 실제 시각으로 위상을 정한다. QA 재생에서는 둘 다 끝 상태로 멈춘다([`is_spinner_animated`]).
//!
//! [`is_spinner_animated`]: super::spinner::is_spinner_animated

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, EntityId, HighlightStyle, IntoElement, ParentElement, Rgba, SharedString, Styled,
    StyledText, canvas, div, px,
};

/// 누른 묶음·생각 줄·도구 카드가 펼쳐지고 접히는 시간(시안 E1)
pub const DISCLOSURE_DURATION: Duration = Duration::from_millis(160);
/// 끝난 도구 묶음이 저절로 접히는 시간(시안 B3)
pub const RUN_COLLAPSE_DURATION: Duration = Duration::from_millis(220);
/// 숨쉬기와 빛이 한 번 오가는 주기
const BREATH_PERIOD_MS: u128 = 1600;
const SHIMMER_PERIOD_MS: u128 = 1800;
/// 계속 도는 효과를 다시 그리는 간격. 매 프레임 그리면 작업 중 줄이 떠 있는 내내 창 전체를 다시 그려
/// 변경 전(1초에 한 번)보다 CPU를 열 배 넘게 썼다(Xvfb 측정 21% → 256%)
const REPEATING_FRAME_INTERVAL: Duration = Duration::from_millis(100);
/// 숨쉬기의 가장 흐린 투명도
const BREATH_MIN_OPACITY: f32 = 0.45;
/// 빛 띠의 반폭(글자 수)
const SHIMMER_HALF_WIDTH: f32 = 4.0;

/// 0에서 1로 고르게 가는 진행값
pub fn linear_progress(elapsed: Duration, duration: Duration) -> f32 {
    if duration.is_zero() {
        return 1.0;
    }
    (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
}

/// 끝으로 갈수록 느려지는 곡선(cubic ease-out)
pub fn ease_out(progress: f32) -> f32 {
    1.0 - (1.0 - progress).powi(3)
}

/// 열림 정도(0 접힘 ~ 1 펼침)가 바뀌는 전환. 도중에 방향이 바뀌면 그 자리에서 이어 간다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpennessTransition {
    from: f32,
    is_open: bool,
    started_at: Option<Instant>,
    duration: Duration,
}

impl OpennessTransition {
    /// 움직임 없이 그 상태로 시작한다
    pub fn settled(is_open: bool) -> Self {
        Self {
            from: openness_of(is_open),
            is_open,
            started_at: None,
            duration: Duration::ZERO,
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// 목표가 바뀌었으면 지금 열림 정도에서 새 목표로 다시 출발한다
    pub fn retarget(&mut self, is_open: bool, now: Instant, duration: Duration) {
        if self.is_open == is_open {
            return;
        }
        self.from = self.openness_at(now);
        self.is_open = is_open;
        self.started_at = Some(now);
        self.duration = duration;
    }

    pub fn openness_at(&self, now: Instant) -> f32 {
        let target = openness_of(self.is_open);
        let Some(started_at) = self.started_at else {
            return target;
        };
        let progress = ease_out(linear_progress(
            now.saturating_duration_since(started_at),
            self.duration,
        ));
        self.from + (target - self.from) * progress
    }
}

/// 펼침 하나의 전환과 지난 프레임에 잰 내용 높이
#[derive(Debug, Clone)]
pub struct CollapseMotion {
    pub transition: OpennessTransition,
    pub content_height: Rc<Cell<f32>>,
}

impl CollapseMotion {
    pub fn settled(is_open: bool) -> Self {
        Self {
            transition: OpennessTransition::settled(is_open),
            content_height: Rc::default(),
        }
    }
}

fn openness_of(is_open: bool) -> f32 {
    if is_open { 1.0 } else { 0.0 }
}

/// 펼침 내용을 열림 정도만큼만 보인다. 다 펼쳐졌으면 높이를 묶지 않고, 움직이는 동안에는 지난 프레임에 잰 내용 높이에 곱한다
pub fn collapsible(
    content: impl IntoElement,
    openness: f32,
    content_height: Rc<Cell<f32>>,
) -> AnyElement {
    if openness >= 1.0 {
        return content.into_any_element();
    }
    let measured = content_height.clone();
    let measurer = canvas(
        move |bounds, _, _| measured.set(f32::from(bounds.size.height)),
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let inner = div()
        .relative()
        .flex_none()
        .w_full()
        .child(content)
        .child(measurer);
    div()
        .overflow_hidden()
        .flex_none()
        .h(px(content_height.get() * openness))
        .opacity(openness)
        .child(inner)
        .child(next_frame_request())
        .into_any_element()
}

/// 그려질 때마다 다음 프레임을 한 번 더 그리게 한다. 움직이는 요소 곁에 둔다
pub fn next_frame_request() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| window.request_animation_frame(),
    )
    .absolute()
    .size_0()
}

thread_local! {
    /// 계속 도는 효과의 다시 그리기를 기다리는 뷰. 다른 이유로 더 그려져도 한 뷰에 대기가 하나만 남게 한다
    static VIEWS_AWAITING_REPEAT: RefCell<HashSet<EntityId>> = RefCell::new(HashSet::new());
}

/// 그려질 때마다 [`REPEATING_FRAME_INTERVAL`] 뒤에 이 뷰를 한 번 더 그리게 한다. 숨쉬기·빛 훑기·스켈레톤처럼
/// 끝나지 않는 효과 곁에 둔다. 짧게 끝나는 전환은 매 프레임 그리는 [`next_frame_request`]를 쓴다
pub fn repeating_frame_request() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, cx| {
            let view = window.current_view();
            let is_first_wait = VIEWS_AWAITING_REPEAT.with(|views| views.borrow_mut().insert(view));
            if !is_first_wait {
                return;
            }
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor()
                        .timer(REPEATING_FRAME_INTERVAL)
                        .await;
                    VIEWS_AWAITING_REPEAT.with(|views| views.borrow_mut().remove(&view));
                    let _ = cx.update(|_, cx| cx.notify(view));
                })
                .detach();
        },
    )
    .absolute()
    .size_0()
}

/// 실제 시각 기준 경과(밀리초). 계속 도는 효과의 위상에만 쓴다
fn wall_clock_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

/// 숨쉬듯 흐려졌다 돌아오는 투명도. 멈춘 화면이면 늘 1이다
pub fn breathing_opacity(is_animated: bool) -> f32 {
    if !is_animated {
        return 1.0;
    }
    breathing_opacity_at(wall_clock_ms())
}

fn breathing_opacity_at(clock_ms: u128) -> f32 {
    let phase = (clock_ms % BREATH_PERIOD_MS) as f32 / BREATH_PERIOD_MS as f32;
    let wave = 0.5 + 0.5 * (phase * std::f32::consts::TAU).cos();
    BREATH_MIN_OPACITY + (1.0 - BREATH_MIN_OPACITY) * wave
}

/// 왼쪽에서 오른쪽으로 빛이 훑고 지나가는 글. 멈춘 화면이면 바탕색 글이다
pub fn shimmer_text(
    text: SharedString,
    base: Rgba,
    highlight: Rgba,
    is_animated: bool,
) -> StyledText {
    if !is_animated {
        return StyledText::new(text);
    }
    let character_count = text.chars().count();
    let center = shimmer_center(wall_clock_ms(), character_count);
    let highlights = shimmer_highlights(&text, center, base, highlight);
    StyledText::new(text).with_highlights(highlights)
}

/// 빛 띠 가운데(글자 자리). 띠가 글 앞에서 들어와 글 뒤로 빠져나간다
fn shimmer_center(clock_ms: u128, character_count: usize) -> f32 {
    let phase = (clock_ms % SHIMMER_PERIOD_MS) as f32 / SHIMMER_PERIOD_MS as f32;
    let travel = character_count as f32 + SHIMMER_HALF_WIDTH * 2.0;
    phase * travel - SHIMMER_HALF_WIDTH
}

/// 글자마다 띠 가운데에서 멀수록 바탕색에 가깝게 섞은 색
fn shimmer_highlights(
    text: &str,
    center: f32,
    base: Rgba,
    highlight: Rgba,
) -> Vec<(Range<usize>, HighlightStyle)> {
    text.char_indices()
        .enumerate()
        .map(|(position, (byte_index, character))| {
            let distance = (position as f32 - center).abs();
            let strength = (1.0 - distance / SHIMMER_HALF_WIDTH).max(0.0);
            let color = mix(base, highlight, strength);
            let range = byte_index..byte_index + character.len_utf8();
            (
                range,
                HighlightStyle {
                    color: Some(color.into()),
                    ..HighlightStyle::default()
                },
            )
        })
        .collect()
}

fn mix(from: Rgba, to: Rgba, amount: f32) -> Rgba {
    let lerp = |start: f32, end: f32| start + (end - start) * amount;
    Rgba {
        r: lerp(from.r, to.r),
        g: lerp(from.g, to.g),
        b: lerp(from.b, to.b),
        a: lerp(from.a, to.a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retargeted_transition_eases_from_where_it_was() {
        let start = Instant::now();
        let mut transition = OpennessTransition::settled(true);
        assert_eq!(transition.openness_at(start), 1.0);

        transition.retarget(false, start, DISCLOSURE_DURATION);
        assert_eq!(transition.openness_at(start), 1.0);
        let halfway = transition.openness_at(start + DISCLOSURE_DURATION / 2);
        assert!(
            (0.0..0.5).contains(&halfway),
            "감속 곡선은 절반 시점에 절반보다 더 접혀 있다: {halfway}"
        );
        assert_eq!(transition.openness_at(start + DISCLOSURE_DURATION), 0.0);

        // 접히는 도중에 다시 펼치면 그 자리에서 출발한다
        let midway = start + DISCLOSURE_DURATION / 2;
        transition.retarget(true, midway, DISCLOSURE_DURATION);
        assert_eq!(transition.openness_at(midway), halfway);
        assert_eq!(transition.openness_at(midway + DISCLOSURE_DURATION), 1.0);
    }

    #[test]
    fn breathing_stays_between_the_faint_and_full_opacity() {
        assert_eq!(breathing_opacity_at(0), 1.0);
        let faintest = breathing_opacity_at(BREATH_PERIOD_MS / 2);
        assert!((faintest - BREATH_MIN_OPACITY).abs() < 1e-4);
        assert_eq!(breathing_opacity(false), 1.0);
    }

    #[test]
    fn shimmer_lights_only_the_characters_near_the_band() {
        let base = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let highlight = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        };
        let highlights = shimmer_highlights("생각 중…", 0.0, base, highlight);
        assert_eq!(highlights.len(), 5);
        assert_eq!(highlights[0].0, 0..3);
        assert_eq!(highlights[0].1.color, Some(highlight.into()));
        assert_eq!(highlights[4].1.color, Some(base.into()));
    }
}
