//! 대화 안의 가로 스크롤 틀(표·코드·도구 결과·다이어그램)이 받은 휠 입력을 바깥 대화 스크롤과 나눈다.
//!
//! GPUI는 가로 틀이 스크롤을 처리한 뒤에도 같은 휠 이벤트를 바깥 틀에 넘긴다. 세로로만 스크롤하는 바깥 틀은
//! 세로 이동이 없으면 가로 이동을 세로로 바꿔 쓰므로, 표를 좌우로 밀면 대화 전체가 위아래로 움직였다.
//! 손짓이 가로 방향이면 이벤트를 가로 틀에서 멈추고, 세로 손짓은 지금처럼 대화를 스크롤하게 둔다.

use gpui_kit::{App, Global, OngoingScroll, ScrollEvent, Window};

/// 이어지는 휠 손짓의 주된 축. 포인터가 하나라서 손짓이 틀 사이를 지나가도 같은 손짓으로 본다
#[derive(Default)]
struct HorizontalWheelGesture(OngoingScroll);

impl Global for HorizontalWheelGesture {}

/// 가로 스크롤 틀의 `on_scroll`에 건다. 틀 자신의 스크롤은 이 리스너보다 먼저 처리된다
pub fn keep_horizontal_wheel_in_frame(event: &ScrollEvent, window: &mut Window, cx: &mut App) {
    let mut gesture_delta = event.delta.pixel_delta(window.line_height());
    cx.default_global::<HorizontalWheelGesture>()
        .0
        .filter(&mut gesture_delta, event.touch_phase);
    if gesture_delta.x.abs() > gesture_delta.y.abs() {
        cx.stop_propagation();
    }
}
