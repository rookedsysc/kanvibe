use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::{
    AppContext, Context, EventEmitter, IntoElement, ParentElement, Render, Styled, Task, Window,
    div, px,
};
use kanvibe_ai::pane_chat::snapshot::{
    PaneChatAgentActivity, PaneChatPushEvent, PaneChatSnapshot, PaneChatSubscriptionDetail,
    PaneChatSubscriptionTarget,
};
use kanvibe_ai::pane_chat::timeline::PaneChatCursor;
use kanvibe_ai::types::{AgentCallGraph, AggregatedAiMessage};
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_runtime::DesktopRuntime;
use kanvibe_services::project::session_graph::SessionGraphBinding;
use kanvibe_terminal::pane_chat::subscription::{
    PaneChatPushSender, PaneChatSubscriberOwner, PaneChatSubscriptionRequest,
};

use crate::theme::ThemeTokens;

// Socket IDs start at one. Native consumers use the upper half of the owner namespace.
static NEXT_GRAPH_OWNER: AtomicU64 = AtomicU64::new(1 << 63);
const MESSAGE_LIMIT: usize = 3;
const MESSAGE_CHARS: usize = 180;
const SCREEN_CHARS: usize = 600;
const SCREEN_LINES: usize = 5;

#[derive(Default, Clone, PartialEq, Eq)]
struct Tail {
    rows: BTreeMap<u64, String>,
    screen: String,
    activity: Option<PaneChatAgentActivity>,
    last_activity: Option<i64>,
    launch: Option<String>,
    session: Option<String>,
    epoch: Option<String>,
    needs_snapshot: bool,
    topology_seq: u64,
}

pub(super) fn bounded_message(message: &AggregatedAiMessage) -> String {
    let role = message
        .tool_name
        .clone()
        .unwrap_or_else(|| format!("{:?}", message.role));
    format!(
        "{role} · {}",
        message.text.chars().take(MESSAGE_CHARS).collect::<String>()
    )
}

fn screen_tail(screen: &str) -> String {
    let chars: Vec<_> = screen.trim_end().chars().rev().take(SCREEN_CHARS).collect();
    let text: String = chars.into_iter().rev().collect();
    let lines = text.lines().rev().take(SCREEN_LINES).collect::<Vec<_>>();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}

impl Tail {
    fn snapshot(snapshot: PaneChatSnapshot) -> Self {
        let last_seq = snapshot.transcript.seq.unwrap_or(MESSAGE_LIMIT as u64);
        let rows = snapshot
            .transcript
            .messages
            .iter()
            .take(MESSAGE_LIMIT)
            .enumerate()
            .map(|(i, m)| (last_seq.saturating_sub(i as u64), bounded_message(m)))
            .collect();
        Self {
            rows,
            screen: screen_tail(&snapshot.screen),
            activity: Some(snapshot.agent_activity),
            last_activity: snapshot
                .transcript
                .messages
                .first()
                .and_then(|m| m.timestamp.as_deref())
                .and_then(crate::qa::options::parse_iso_utc_ms),
            launch: snapshot.target_token,
            session: snapshot.transcript.session_id,
            epoch: snapshot.transcript.epoch,
            needs_snapshot: false,
            topology_seq: 0,
        }
    }

    fn apply(
        &mut self,
        event: PaneChatPushEvent,
        provider: kanvibe_ai::providers::AiSessionProvider,
    ) {
        match event {
            PaneChatPushEvent::Replaced { .. } => {
                self.rows.clear();
                self.screen.clear();
                self.session = None;
                self.launch = None;
                self.activity = None;
                self.last_activity = None;
                self.topology_seq = 0;
                self.needs_snapshot = true;
            }
            PaneChatPushEvent::Rows { epoch, rows, .. } => {
                if self.epoch.as_ref() != Some(&epoch) {
                    self.rows.clear();
                    self.epoch = Some(epoch);
                }
                for row in rows {
                    if row.message.tool_name.as_deref().is_some_and(|name| {
                        matches!(
                            name.to_ascii_lowercase().as_str(),
                            "agent" | "task" | "spawn_agent" | "close_agent" | "wait_agent"
                        )
                    }) {
                        self.topology_seq = self.topology_seq.max(row.seq);
                    }
                    self.last_activity = self.last_activity.max(
                        row.message
                            .timestamp
                            .as_deref()
                            .and_then(crate::qa::options::parse_iso_utc_ms),
                    );
                    self.rows.insert(row.seq, bounded_message(&row.message));
                    if self.rows.len() > MESSAGE_LIMIT {
                        self.rows.pop_first();
                    }
                }
            }
            PaneChatPushEvent::State { state, .. } => {
                if let Some(launch) = state.target_token
                    && self.launch != launch
                {
                    self.launch = launch;
                    self.session = None;
                    self.rows.clear();
                    self.screen.clear();
                    self.last_activity = None;
                    self.topology_seq = 0;
                    self.needs_snapshot = true;
                }
                if let Some(activity) = state.agent_activity {
                    self.activity = Some(activity);
                }
                if let Some(screen) = state.screen {
                    self.screen = screen_tail(&screen);
                }
                if let Some(transcript) = state.transcript {
                    self.session = transcript.session_id;
                }
                if state
                    .provider
                    .is_some_and(|actual| actual != Some(provider))
                {
                    *self = Self {
                        needs_snapshot: true,
                        ..Default::default()
                    };
                }
            }
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct BranchUpdate {
    pub launch: Option<String>,
    pub graph: Option<AgentCallGraph>,
    pub last_activity: Option<i64>,
    pub activity: Option<PaneChatAgentActivity>,
}

#[derive(Clone)]
pub(super) enum PreviewSource {
    Desktop(Arc<DesktopRuntime>),
    #[cfg(feature = "session-graph-profile")]
    Fixture(Arc<super::profile::Feeds>),
}

impl PreviewSource {
    fn runtime(&self) -> Option<&Arc<DesktopRuntime>> {
        match self {
            Self::Desktop(runtime) => Some(runtime),
            #[cfg(feature = "session-graph-profile")]
            Self::Fixture(_) => None,
        }
    }
    fn subscribe(
        &self,
        owner: PaneChatSubscriberOwner,
        request: PaneChatSubscriptionRequest,
        listener: PaneChatPushSender,
    ) {
        match self {
            Self::Desktop(runtime) => {
                runtime
                    .pane_chat()
                    .set_pane_chat_subscriptions(owner, &[request], listener);
            }
            #[cfg(feature = "session-graph-profile")]
            Self::Fixture(feeds) => feeds.subscribe(owner, request.target.pane_id, listener),
        }
    }
    fn unsubscribe(&self, owner: PaneChatSubscriberOwner) {
        match self {
            Self::Desktop(runtime) => runtime.pane_chat().clear_pane_chat_subscriptions(owner),
            #[cfg(feature = "session-graph-profile")]
            Self::Fixture(feeds) => feeds.unsubscribe(owner),
        }
    }
}

pub(super) struct PanePreview {
    binding: SessionGraphBinding,
    locale: Locale,
    source: PreviewSource,
    owner: PaneChatSubscriberOwner,
    tail: Tail,
    zoom: f32,
    refreshing: bool,
    load: Task<()>,
    feed: Task<()>,
    children: Task<()>,
    graph: Option<AgentCallGraph>,
}

impl EventEmitter<BranchUpdate> for PanePreview {}

impl Drop for PanePreview {
    fn drop(&mut self) {
        self.source.unsubscribe(self.owner);
    }
}

impl PanePreview {
    pub fn new(
        binding: SessionGraphBinding,
        locale: Locale,
        source: PreviewSource,
        zoom: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            binding,
            locale,
            source,
            zoom,
            owner: PaneChatSubscriberOwner(NEXT_GRAPH_OWNER.fetch_add(1, Ordering::Relaxed)),
            tail: Tail::default(),
            refreshing: false,
            load: Task::ready(()),
            feed: Task::ready(()),
            children: Task::ready(()),
            graph: None,
        };
        match &this.source {
            PreviewSource::Desktop(_) => this.load_snapshot(cx),
            #[cfg(feature = "session-graph-profile")]
            PreviewSource::Fixture(feeds) => {
                let pane = this.binding.pane.pane_id.as_deref().expect("profile pane");
                let seq = feeds.sequence(pane);
                this.tail = Tail {
                    launch: Some(format!("launch-{pane}")),
                    epoch: Some(pane.to_string()),
                    activity: Some(PaneChatAgentActivity::Working),
                    screen: format!("command output {seq}"),
                    ..Default::default()
                };
                this.subscribe(
                    Some(PaneChatCursor {
                        epoch: pane.to_string(),
                        seq,
                    }),
                    cx,
                );
            }
        }
        this
    }
    pub fn zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if self.zoom != zoom {
            self.zoom = zoom;
            cx.notify();
        }
    }
    #[cfg(feature = "session-graph-profile")]
    pub fn retained_bytes(&self) -> usize {
        self.tail.screen.len() + self.tail.rows.values().map(String::len).sum::<usize>()
    }
    pub fn binding(&self) -> &SessionGraphBinding {
        &self.binding
    }
    pub fn last_activity(&self) -> Option<i64> {
        self.tail.last_activity
    }
    pub fn launch(&self) -> Option<&str> {
        self.tail.launch.as_deref()
    }

    fn load_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        self.refreshing = true;
        let Some(runtime) = self.source.runtime().cloned() else {
            return;
        };
        let binding = self.binding.clone();
        let read = cx.background_spawn(async move {
            let snap = runtime
                .pane_chat()
                .get_sequenced_pane_chat_snapshot(
                    &binding.task_id,
                    binding.pane.pane_id.as_deref(),
                    true,
                )
                .ok()?;
            (snap.pane_id == binding.pane.pane_id && snap.provider == Some(binding.pane.provider))
                .then_some(snap)
        });
        self.load = cx.spawn(async move |view, cx| {
            let snapshot = read.await;
            let _ = view.update(cx, |this, cx| {
                this.refreshing = false;
                let cursor = snapshot.as_ref().and_then(|s| {
                    Some(PaneChatCursor {
                        epoch: s.transcript.epoch.clone()?,
                        seq: s.transcript.seq?,
                    })
                });
                this.update_tail(snapshot.map(Tail::snapshot).unwrap_or_default(), cx);
                this.subscribe(cursor, cx);
            });
        });
    }

    fn subscribe(&mut self, cursor: Option<PaneChatCursor>, cx: &mut Context<Self>) {
        let Some(pane_id) = self.binding.pane.pane_id.clone() else {
            return;
        };
        let (sender, mut receive) = mpsc::channel::<()>(1);
        let mailbox = Arc::new(Mutex::new(self.tail.clone()));
        let output = mailbox.clone();
        let sender = Mutex::new(sender);
        let provider = self.binding.pane.provider;
        self.source.subscribe(
            self.owner,
            PaneChatSubscriptionRequest {
                target: PaneChatSubscriptionTarget {
                    task_id: self.binding.task_id.clone(),
                    pane_id,
                    detail: PaneChatSubscriptionDetail::Chat,
                    should_include_screen: true,
                },
                cursor,
            },
            Arc::new(move |event| {
                output.lock().expect("graph preview").apply(event, provider);
                let _ = sender.lock().expect("graph signal").try_send(());
            }),
        );
        self.feed = cx.spawn(async move |view, cx| {
            while receive.next().await.is_some() {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let tail = mailbox.lock().expect("graph preview").clone();
                if view
                    .update(cx, |this, cx| {
                        let reload = tail.needs_snapshot;
                        this.update_tail(tail, cx);
                        if reload {
                            this.load_snapshot(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    fn emit_branch(&self, cx: &mut Context<Self>) {
        cx.emit(BranchUpdate {
            launch: self.tail.launch.clone(),
            graph: self.graph.clone(),
            last_activity: self.tail.last_activity,
            activity: self.tail.activity,
        });
    }

    fn update_tail(&mut self, next: Tail, cx: &mut Context<Self>) {
        if self.tail == next {
            return;
        }
        let scope_changed = (self.tail.launch.as_ref(), self.tail.session.as_ref())
            != (next.launch.as_ref(), next.session.as_ref());
        let status_changed = self.tail.activity != next.activity;
        let topology_changed = self.tail.topology_seq != next.topology_seq;
        self.tail = next;
        if scope_changed {
            self.graph = None;
        }
        if scope_changed || status_changed {
            self.emit_branch(cx);
        }
        if scope_changed || topology_changed {
            self.children = Task::ready(());
            if self.tail.launch.is_some()
                && let Some(session) = self.tail.session.clone()
            {
                let Some(runtime) = self.source.runtime().cloned() else {
                    return;
                };
                let binding = self.binding.clone();
                let launch = self.tail.launch.clone();
                self.children = cx.spawn(async move |view, cx| {
                    if topology_changed {
                        cx.background_executor()
                            .timer(Duration::from_millis(300))
                            .await;
                    }
                    let graph = cx
                        .background_spawn(async move {
                            runtime
                                .project()
                                .get_task_agent_call_graph(
                                    &binding.task_id,
                                    binding.pane.provider,
                                    &session,
                                )
                                .ok()
                                .flatten()
                        })
                        .await;
                    let _ = view.update(cx, |this, cx| {
                        if this.tail.launch == launch {
                            this.graph = graph;
                            this.emit_branch(cx);
                        }
                    });
                });
            }
        }
        cx.notify();
    }
}

impl Render for PanePreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let labels = Translator::new(self.locale, "taskDetail");
        let status = match self.tail.activity {
            Some(PaneChatAgentActivity::Working) => labels.translate("liveSessions.running"),
            Some(PaneChatAgentActivity::Idle) => labels.translate("liveSessions.idle"),
            _ => labels.translate("liveSessions.unknown"),
        };
        let empty = labels.translate("liveSessions.noPreview");
        let z = self.zoom;
        let history = Translator::new(self.locale, "taskDetail");
        let rows = self.tail.rows.values().map(|line| {
            let (role, body) = line.split_once(" · ").unwrap_or(("", line));
            let generic = matches!(
                role,
                "User" | "Assistant" | "System" | "Developer" | "Tool" | "Reasoning" | "Unknown"
            );
            let label = if generic {
                history.translate(&format!("aiSessions.roles.{}", role.to_lowercase()))
            } else {
                role.to_string()
            };
            div()
                .flex()
                .flex_col()
                .gap(px(2. * z))
                .p(px(5. * z))
                .bg(if role == "User" {
                    theme.background.overlay
                } else {
                    theme.background.surface
                })
                .child(
                    div()
                        .text_size(px(10. * z))
                        .text_color(theme.text.muted)
                        .child(label),
                )
                .child(div().text_color(theme.text.primary).child(body.to_owned()))
        });
        div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .w_full()
            .text_size(px(11. * self.zoom))
            .text_color(theme.text.secondary)
            .gap(px(3. * z))
            .child(div().text_color(theme.text.brand).child(status))
            .children(rows)
            .child(
                div()
                    .mt(px(4. * self.zoom))
                    .bg(theme.background.page)
                    .rounded(px(4. * z))
                    .p(px(6. * z))
                    .border_1()
                    .border_color(theme.border.subtle)
                    .child(
                        div()
                            .text_size(px(10. * z))
                            .text_color(theme.text.muted)
                            .child(labels.translate("liveSessions.terminalOutput")),
                    )
                    .child(if self.tail.screen.is_empty() {
                        empty
                    } else {
                        self.tail.screen.clone()
                    }),
            )
    }
}
