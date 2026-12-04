use super::{BoardView, board_model};
use crate::components::session_graph::{OpenSessionPane, SessionGraph};
use crate::windows::TaskNavigationRequest;
use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};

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
        let locale = self.locale();
        let (graph, _) = self.session_graph.get_or_insert_with(|| {
            let graph = cx.new(|cx| {
                let mut graph = SessionGraph::new(locale, window, cx);
                graph.show_summary();
                graph
            });
            let open = cx.subscribe_in(
                &graph,
                window,
                |this, _, event: &OpenSessionPane, window, cx| {
                    let event = event.clone();
                    let locale = this.locale();
                    let origin_window = Some(window.window_handle().window_id());
                    window.defer(cx, move |_, cx| {
                        crate::windows::navigate_to_task_pane(
                            &event.task_id,
                            locale,
                            TaskNavigationRequest {
                                origin_window,
                                should_open_new_window: false,
                            },
                            &event.window_id,
                            &event.pane_id,
                            cx,
                        );
                    });
                },
            );
            (graph, open)
        });
        graph.update(cx, |graph, cx| graph.set_scope(Some(allowed), cx));
        div()
            .id("board-agent-sessions")
            .size_full()
            .px(px(15.))
            .pb(px(25.))
            .child(graph.clone())
    }

    /// Release native feed subscriptions on leaving the global session destination.
    pub(super) fn close_session_graph(&mut self) {
        self.session_graph = None;
    }
}
