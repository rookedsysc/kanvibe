use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_ai::types::{LiveAiSession, LiveAiSessionState, LiveSessionTerminalWindow};
use kanvibe_domain::{i18n::Translator, session_sort::compare_sessions};

use super::{BoardView, board_model};
use crate::components::session_sort_picker::{live_sort_id, live_sort_values};
use crate::polled_value::{PollingSubscription, start_polling};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};

pub(super) struct GlobalSessionPoll {
    tasks: Vec<String>,
    poll: PollingSubscription<BTreeMap<String, Vec<LiveAiSession>>>,
}

impl BoardView {
    fn sync_global_sessions(
        &mut self,
        tasks: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tasks.is_empty() {
            self.global_sessions = None;
            return;
        }
        if self
            .global_sessions
            .as_ref()
            .is_some_and(|current| current.tasks == tasks)
        {
            return;
        }
        let Some(services) = self.services.clone() else {
            return;
        };
        let query = tasks.clone();
        let poll = start_polling(
            Duration::from_secs(5),
            move |cx| {
                let tasks = query.clone();
                let services = services.clone();
                cx.spawn(async move |cx| {
                    let mut results = BTreeMap::new();
                    // Restrict history reads to active scopes and keep remote work bounded.
                    for chunk in tasks.chunks(4) {
                        let reads = cx.update(|cx| {
                            chunk
                                .iter()
                                .map(|id| services.load_task_live_sessions(id.clone(), cx))
                                .collect::<Vec<_>>()
                        });
                        for (id, result) in chunk.iter().zip(futures::future::join_all(reads).await)
                        {
                            results.insert(id.clone(), result?);
                        }
                    }
                    Ok::<_, super::services::BoardServiceFailure>(results)
                })
            },
            |_: &mut Self, _, cx| cx.notify(),
            window,
            cx,
        );
        self.global_sessions = Some(GlobalSessionPoll { tasks, poll });
    }

    pub(super) fn render_agent_sessions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let visible = self.displayed_tasks();
        let mut panes_by_path: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, pane) in self.live_sessions.running_panes.iter().enumerate() {
            panes_by_path
                .entry(pane.worktree_path.clone())
                .or_default()
                .push(index);
        }
        let mut active = BTreeMap::new();
        for status in kanvibe_domain::task::TASK_STATUS_ORDER {
            for task in board_model::column(&visible, status) {
                if let Some(indices) = task
                    .worktree_path
                    .as_ref()
                    .and_then(|path| panes_by_path.get(path))
                {
                    active.insert(task.id.clone(), (task, indices));
                }
            }
        }
        self.sync_global_sessions(active.keys().cloned().collect(), window, cx);
        let observed = self.global_sessions.as_ref().and_then(|p| p.poll.value(cx));
        let mut rows = Vec::new();
        for (task_id, (task, pane_indices)) in active {
            let project = task
                .project_id
                .as_ref()
                .and_then(|id| self.board.as_ref()?.catalog.names.get(id))
                .map(String::as_str)
                .unwrap_or("");
            let mut sessions = observed
                .and_then(|scopes| scopes.get(&task_id))
                .cloned()
                .unwrap_or_default();
            let mut windows: HashSet<_> = sessions
                .iter()
                .filter_map(|s| {
                    let w = s.terminal_window.as_ref()?;
                    Some((s.provider, w.session_name.clone(), w.window_id.clone()))
                })
                .collect();
            for &index in pane_indices {
                let pane = &self.live_sessions.running_panes[index];
                if windows.insert((
                    pane.provider,
                    pane.session_name.clone(),
                    pane.window_id.clone(),
                )) {
                    sessions.push(LiveAiSession {
                        provider: pane.provider,
                        session_id: None,
                        current_task: None,
                        state: LiveAiSessionState::Running,
                        last_active_at: None,
                        running_subtasks: vec![],
                        terminal_window: Some(LiveSessionTerminalWindow {
                            session_name: pane.session_name.clone(),
                            window_id: pane.window_id.clone(),
                            window_name: pane.window_name.clone(),
                        }),
                    });
                }
            }
            for session in sessions {
                rows.push((live_sort_id(&task_id, &session), task, project, session));
            }
        }
        let keys = self.session_sort.read(cx).keys(cx);
        rows.sort_by(|(a, at, ap, asess), (b, bt, bp, bsess)| {
            compare_sessions(
                &live_sort_values(a, &at.title, ap, asess),
                &live_sort_values(b, &bt.title, bp, bsess),
                keys,
            )
        });
        let empty = rows
            .is_empty()
            .then(|| Translator::new(self.locale(), "board.shell").translate("emptySessions"));
        let tr = Translator::new(self.locale(), "taskDetail");
        div()
            .id("board-agent-sessions")
            .size_full()
            .overflow_y_scroll()
            .p(px(12.))
            .child(self.session_sort.clone())
            .children(rows.into_iter().map(|(id, task, project, session)| {
                let task_id = task.id.clone();
                let label = tr.translate(match session.state {
                    LiveAiSessionState::Running => "liveSessions.running",
                    LiveAiSessionState::Idle => "liveSessions.idle",
                });
                let summary = format!("{} · {} · {label}", task.title, session.provider.label());
                div()
                    .id(SharedString::from(id))
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(8.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.activate_task_card(&task_id, false, window, cx)
                    }))
                    .child(task.title.clone())
                    .child(project.to_owned())
                    .child(session.provider.label())
                    .child(label)
                    .child(qa_target_layer(QaTargetDescription {
                        role: "listitem",
                        name: summary.clone().into(),
                        text: summary.into(),
                    }))
            }))
            .children(empty)
    }
}
