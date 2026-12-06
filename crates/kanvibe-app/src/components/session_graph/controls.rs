use super::{SessionFilter, SessionGraph};
use crate::components::tooltip::text_tooltip;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::theme::ThemeTokens;
use gpui_kit::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement,
    Styled, div, px, svg,
};
use kanvibe_domain::i18n::Translator;

impl SessionGraph {
    pub(super) fn session_toolbar(
        &self,
        counts: [usize; 3],
        board_tools: Option<Div>,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut options = div().flex().flex_wrap().items_center().gap(px(3.));
        for (index, (option, label)) in [
            (SessionFilter::All, "liveSessions.all"),
            (SessionFilter::Running, "liveSessions.running"),
            (SessionFilter::Waiting, "liveSessions.idle"),
        ]
        .into_iter()
        .enumerate()
        {
            let label = labels.translate(label);
            let count = counts[index].to_string();
            let name = format!("{label} {count}");
            let selected = self.filter.selected(option);
            let hover = theme.background.surface;
            let ring = crate::components::focus_ring(theme);
            let check = selected.then(|| {
                svg()
                    .path("icons/check.svg")
                    .size(px(12.))
                    .text_color(theme.text.primary)
            });
            let button = div()
                .id(("session-filter", index))
                .relative()
                .role(Role::Button)
                .aria_label(name.clone())
                .aria_toggled(selected.into())
                .tab_index(0)
                .focus_visible(move |style| style.shadow(ring))
                .min_h(px(29.))
                .px(px(7.))
                .rounded(px(5.))
                .border_1()
                .border_color(if selected {
                    theme.border.default
                } else {
                    gpui_kit::rgba(0)
                })
                .bg(if selected {
                    theme.background.surface
                } else {
                    gpui_kit::rgba(0)
                })
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(12.))
                .text_color(if selected {
                    theme.text.primary
                } else {
                    theme.text.secondary
                })
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.filter = this.filter.toggled(option);
                    this.layout = None;
                    cx.notify();
                }))
                .children(check)
                .child(label)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.text.muted)
                        .child(count),
                )
                .child(qa_target_layer(QaTargetDescription {
                    role: "button",
                    name: name.clone().into(),
                    text: name.into(),
                }));
            options = options.child(button);
        }
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap(px(6.))
            .pt(px(2.))
            .pb(px(6.))
            .child(options)
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(board_tools)
                    .child(self.sort_picker.clone()),
            )
    }

    pub(super) fn camera_bar(
        &self,
        has_nodes: bool,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut controls = div().flex().items_center().gap(px(2.));
        for (id, label, text) in [
            ("graph-zoom-out", "liveSessions.zoomOut", "−".to_owned()),
            (
                "graph-reset",
                "liveSessions.resetZoom",
                format!("{:.0}%", self.zoom * 100.),
            ),
            ("graph-zoom-in", "liveSessions.zoomIn", "+".to_owned()),
            (
                "graph-fit",
                "liveSessions.fit",
                labels.translate("liveSessions.fit"),
            ),
        ] {
            let label = labels.translate(label);
            let enabled = id != "graph-fit" || has_nodes;
            let is_text = matches!(id, "graph-reset" | "graph-fit");
            let mut action = div()
                .id(id)
                .relative()
                .role(Role::Button)
                .aria_label(label.clone())
                .min_w(px(if is_text { 47. } else { 29. }))
                .h(px(29.))
                .px(px(5.))
                .rounded(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.text.secondary)
                .text_size(px(if is_text { 11. } else { 16. }))
                .tooltip(text_tooltip(label.clone()))
                .child(text.clone())
                .child(qa_target_layer(QaTargetDescription {
                    role: "button",
                    name: label.into(),
                    text: text.into(),
                }));
            if enabled {
                let hover = theme.background.page;
                action = action
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selection.centered = false;
                        let (w, h) = this.view_size;
                        match id {
                            "graph-fit" => {
                                let scene = this.scene();
                                this.fit(&scene);
                            }
                            "graph-reset" => {
                                this.zoom = 1.;
                                this.offset = (0., 0.);
                            }
                            _ => this.scale_at(
                                this.zoom * if id == "graph-zoom-in" { 1.25 } else { 0.8 },
                                (w / 2., h / 2.),
                            ),
                        }
                        cx.notify();
                    }));
            } else {
                action = action.opacity(0.4);
            }
            controls = controls.child(action);
        }
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .border_t_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .pl(px(9.))
            .pr(px(5.))
            .py(px(3.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.text.muted)
                    .child(labels.translate("liveSessions.panHint")),
            )
            .child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::session_graph::SessionScope;
    use kanvibe_ai::{
        AiSessionProvider, pane_chat::snapshot::PaneChatAgentActivity, types::RunningAgentPane,
    };
    use kanvibe_services::project::session_graph::SessionGraphBinding;

    #[test]
    fn running_and_waiting_filters_can_be_combined_and_cleared() {
        let both = SessionFilter::All
            .toggled(SessionFilter::Running)
            .toggled(SessionFilter::Waiting);
        assert!(both.includes(Some(PaneChatAgentActivity::Working)));
        assert!(both.includes(Some(PaneChatAgentActivity::Idle)));
        assert!(!both.includes(None));
        let waiting = both.toggled(SessionFilter::Running);
        assert!(waiting.selected(SessionFilter::Waiting));
        assert!(!waiting.selected(SessionFilter::Running));
        assert!(waiting.toggled(SessionFilter::Waiting).includes(None));
    }

    #[test]
    fn global_session_scope_matches_projects_and_the_panes_actual_desktop() {
        let mut binding = SessionGraphBinding {
            task_id: "task".into(),
            project_id: "project".into(),
            pane: RunningAgentPane {
                pane_id: Some("%1".into()),
                ssh_host: None,
                provider: AiSessionProvider::Claude,
                worktree_path: "/work".into(),
                session_name: "work".into(),
                window_id: "@1".into(),
                window_name: "shell".into(),
            },
        };
        let scope = SessionScope::Board {
            project_ids: Some(["project".into()].into()),
            hosts: ["devbox".into()].into(),
        };
        assert!(!scope.includes(&binding));
        binding.pane.ssh_host = Some("devbox".into());
        assert!(scope.includes(&binding));
        binding.project_id = "other".into();
        assert!(!scope.includes(&binding));
    }
}
