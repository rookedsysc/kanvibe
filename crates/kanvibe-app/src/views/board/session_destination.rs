use super::{BoardView, board_model};
use crate::theme::ThemeTokens;
use gpui_kit::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use kanvibe_domain::i18n::Translator;

impl BoardView {
    pub(super) fn render_agent_sessions(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.global::<ThemeTokens>();
        let visible = self.displayed_tasks();
        let rows: Vec<_> = kanvibe_domain::task::TASK_STATUS_ORDER
            .into_iter()
            .flat_map(|status| board_model::column(&visible, status))
            .filter_map(|task| {
                let badges = self.render_running_agents(&theme, task)?;
                let id = task.id.clone();
                Some(
                    div()
                        .id(gpui_kit::SharedString::from(format!("global-ai-task-{id}")))
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .p(px(8.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.activate_task_card(&id, false, window, cx)
                        }))
                        .child(task.title.clone())
                        .child(badges),
                )
            })
            .collect();
        let empty = rows
            .is_empty()
            .then(|| Translator::new(self.locale(), "board.shell").translate("emptySessions"));
        div()
            .id("board-agent-sessions")
            .size_full()
            .overflow_y_scroll()
            .p(px(12.))
            .children(rows)
            .children(empty)
    }
}
