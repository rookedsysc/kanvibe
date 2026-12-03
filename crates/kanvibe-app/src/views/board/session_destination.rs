use super::{BoardView, board_model};
use gpui_kit::{Context, IntoElement, Window};

impl BoardView {
    pub(super) fn render_agent_sessions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let visible = self.displayed_tasks();
        let allowed = kanvibe_domain::task::TASK_STATUS_ORDER
            .into_iter()
            .flat_map(|status| board_model::column(&visible, status))
            .map(|task| task.id.clone())
            .collect();
        self.session_graph(allowed, window, cx)
    }
}
