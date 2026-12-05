use super::{
    BoardView,
    header::HeaderLabels,
    task_filters::{build_project_filter_set, pick_available_desktops},
};
use crate::components::session_graph::{
    BoardSessionGraph, OpenSessionPane, SessionGraph, SessionScope,
};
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
        let board = self.board.as_ref().expect("rendered with a loaded board");
        let scope = SessionScope::Board {
            project_ids: build_project_filter_set(
                self.filters.selected_project_ids.as_deref(),
                &board.catalog.projects,
            ),
            hosts: pick_available_desktops(
                &self.filters.selected_desktops,
                &board.catalog.desktop_hosts(&board.ssh_hosts, &board.tasks),
            )
            .into_iter()
            .map(|key| key.strip_prefix("ssh:").unwrap_or("").to_owned())
            .collect(),
        };
        let locale = self.locale();
        let (graph, _) = self.session_graph.get_or_insert_with(|| {
            let graph = cx.new(|cx| SessionGraph::new(locale, window, cx));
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
        graph.update(cx, |graph, cx| graph.set_scope(scope, cx));
        let graph = graph.clone();
        let theme = *cx.global::<crate::theme::ThemeTokens>();
        let labels = HeaderLabels::new(locale);
        let dense = window.viewport_size().width < px(550.);
        let toolbar = self.render_search_filters(&theme, &labels, dense, cx);
        div()
            .id("board-agent-sessions")
            .relative()
            .size_full()
            .child(div().size_full().px(px(14.)).pt(px(8.)).pb(px(12.)).child(
                gpui_kit::ViewElement::new(BoardSessionGraph { graph, toolbar }),
            ))
            .children(self.render_board_dialogs(&theme, window, cx))
    }

    /// Release native feed subscriptions on leaving the global session destination.
    pub(super) fn close_session_graph(&mut self) {
        self.session_graph = None;
    }
}
