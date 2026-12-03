//! 보드에서 한 번 읽은 실행 중 pane 목록으로 카드의 provider 배지를 그린다.

use super::BoardView;
use crate::assets::provider_icon_paths;
use crate::components::TailwindText;
use crate::components::session_graph::{OpenSessionPane, SessionGraph};
use crate::qa::targets::{QaTargetBehavior, QaTargetDescription, qa_target_layer_with};
use crate::theme::ThemeTokens;
use crate::windows::TaskNavigationRequest;
use gpui_kit::{AnyElement, IntoElement, ParentElement, Styled, div, img, px};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use kanvibe_ai::providers::AiSessionProvider;
use kanvibe_ai::running_agent_panes::{count_by_provider, filter_panes_by_worktree};
use kanvibe_ai::types::RunningAgentPane;
use kanvibe_domain::task::KanbanTask;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct LiveSessionState {
    graph: Option<(Entity<SessionGraph>, Subscription)>,
    pub running_panes: Vec<RunningAgentPane>,
}

/// TS `AiProviderIcon`: 그림이 있는 provider는 색 아이콘, 나머지는 이름 앞 두 글자
pub(super) fn provider_icon(provider: AiSessionProvider, size: f32) -> AnyElement {
    let path = match provider {
        AiSessionProvider::Claude => provider_icon_paths::CLAUDE,
        AiSessionProvider::Codex => provider_icon_paths::CODEX,
        AiSessionProvider::Gemini => provider_icon_paths::GEMINI,
        AiSessionProvider::Opencode => provider_icon_paths::OPENCODE,
        _ => {
            let initials: String = provider.label().chars().take(2).collect();
            return div()
                .size(px(size))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .css_weight(700)
                .child(initials.to_uppercase())
                .into_any_element();
        }
    };
    img(path).size(px(size)).flex_none().into_any_element()
}

/// 시험·재생 드라이버가 TS `data-testid`로 찾는 대상
fn test_id_layer(test_id: String, text: String) -> impl IntoElement {
    qa_target_layer_with(
        QaTargetDescription {
            role: "status",
            name: test_id.clone().into(),
            text: text.into(),
        },
        QaTargetBehavior {
            selector: Some(format!("[data-testid='{test_id}']").into()),
            ..QaTargetBehavior::default()
        },
    )
}

impl BoardView {
    /// The board shell passes its filtered task IDs whenever the global destination is visible.
    pub fn session_graph(
        &mut self,
        task_ids: HashSet<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<SessionGraph> {
        let locale = self.locale();
        let (graph, _) = self.live_sessions.graph.get_or_insert_with(|| {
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
        graph.update(cx, |graph, cx| graph.set_scope(Some(task_ids), cx));
        graph.clone()
    }

    /// Release native feed subscriptions on leaving the global session destination.
    pub fn close_session_graph(&mut self) {
        self.live_sessions.graph = None;
    }

    /// 같은 worktree에서 도는 에이전트를 provider별 개수로 보인다. 없으면 그리지 않는다
    pub(super) fn render_running_agents(
        &self,
        theme: &ThemeTokens,
        task: &KanbanTask,
    ) -> Option<AnyElement> {
        let task_panes = filter_panes_by_worktree(
            &self.live_sessions.running_panes,
            task.worktree_path.as_deref(),
        );
        if task_panes.is_empty() {
            return None;
        }
        let counts = count_by_provider(task_panes.iter().map(|pane| pane.provider));
        let providers = counts.into_iter().map(|(provider, count)| {
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(provider_icon(provider, 12.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .line_height(px(10.0))
                        .css_weight(600)
                        .text_color(theme.text.secondary)
                        .child(count.to_string()),
                )
                .child(test_id_layer(
                    format!("task-card-running-{}", provider.id()),
                    count.to_string(),
                ))
        });
        Some(
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(2.0))
                .children(providers)
                .child(test_id_layer(
                    "task-card-running-agents".to_string(),
                    String::new(),
                ))
                .into_any_element(),
        )
    }
}
