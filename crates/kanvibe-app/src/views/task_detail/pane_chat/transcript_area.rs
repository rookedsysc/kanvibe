//! 대화 영역만 따로 그리는 view. 입력창에 글을 칠 때마다 창이 다시 그려져도, 이 영역은 pane 채팅 화면이
//! 알릴 때만 다시 만들고 그 밖에는 앞서 그린 것을 그대로 쓴다.

use gpui_kit::{IntoElement, ParentElement, Render, Styled, WeakEntity, Window, div};

use super::view::PaneChatView;
use crate::theme::ThemeTokens;

pub(super) struct TranscriptArea {
    owner: WeakEntity<PaneChatView>,
}

impl TranscriptArea {
    pub(super) fn new(owner: WeakEntity<PaneChatView>) -> Self {
        Self { owner }
    }
}

impl Render for TranscriptArea {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let padding = PaneChatView::horizontal_padding(window);
        let area = self.owner.update(cx, |view, cx| {
            view.render_transcript_area(&theme, padding, window, cx)
        });
        div().size_full().children(area.ok())
    }
}
