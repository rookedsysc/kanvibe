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
use kanvibe_ai::types::{AgentCallGraph, AggregatedAiMessage, AiMessageRole, ToolActivityDetail};
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_runtime::DesktopRuntime;
use kanvibe_services::project::session_graph::SessionGraphBinding;
use kanvibe_terminal::pane_chat::subscription::{
    PaneChatPushSender, PaneChatSubscriberOwner, PaneChatSubscriptionRequest,
};

use crate::theme::ThemeTokens;
use crate::views::task_detail::pane_chat::graph_transcript::{
    answer_plain_text, graph_transcript_rows,
};

// Socket IDs start at one. Native consumers use the upper half of the owner namespace.
static NEXT_GRAPH_OWNER: AtomicU64 = AtomicU64::new(1 << 63);
/// 카드 높이를 채우고도 남을 만큼의 최근 메시지 수. 넘친 위쪽은 카드가 자른다
const MESSAGE_LIMIT: usize = 24;
/// 메시지 하나에 남기는 글자 수
const MESSAGE_CHARS: usize = 600;

#[derive(Default, Clone, PartialEq, Eq)]
struct Tail {
    rows: BTreeMap<u64, AggregatedAiMessage>,
    activity: Option<PaneChatAgentActivity>,
    last_activity: Option<i64>,
    launch: Option<String>,
    session: Option<String>,
    epoch: Option<String>,
    needs_snapshot: bool,
    topology_seq: u64,
}

/// 그래프 카드에 담을 만큼 글을 줄인 메시지. 카드는 대화의 끝을 보이므로 사용자 글과 답변은 끝부분을 남기고,
/// 답변과 계획은 Markdown 기호를 뺀 글로 바꾼다. 줄 모양을 정하는 도구 종류·알림과 생각의 첫 줄은 앞부분이다.
/// 사용자 글과 답변은 pane 채팅처럼 줄바꿈이 남은 원문(`full_text`)에서 읽는다
pub(super) fn bounded_message(message: &AggregatedAiMessage) -> AggregatedAiMessage {
    let original = match message.full_text.is_empty() {
        true => &message.text,
        false => &message.full_text,
    };
    let text = match (message.role, message.notice.is_some()) {
        (AiMessageRole::Assistant, false) => last_characters(&answer_plain_text(original)),
        (AiMessageRole::User, false) => last_characters(original),
        _ => message.text.chars().take(MESSAGE_CHARS).collect(),
    };
    let mut bounded = message.clone();
    bounded.full_text = text.clone();
    bounded.text = text;
    if let Some(ToolActivityDetail::Plan { plan }) = bounded
        .tool_activity
        .as_mut()
        .and_then(|activity| activity.detail.as_mut())
    {
        *plan = answer_plain_text(plan);
    }
    bounded
}

fn last_characters(text: &str) -> String {
    let skipped = text.chars().count().saturating_sub(MESSAGE_CHARS);
    text.chars().skip(skipped).collect()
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
                    self.last_activity = None;
                    self.topology_seq = 0;
                    self.needs_snapshot = true;
                }
                if let Some(activity) = state.agent_activity {
                    self.activity = Some(activity);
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

/// 화면 밖으로 내려간 미리보기가 마지막으로 보인 내용.
/// 정렬이 바뀌어 카드가 다시 화면에 들어오면 새로 읽기를 기다리지 않고 이것부터 보인다
pub(super) struct RetainedPreview {
    binding: SessionGraphBinding,
    tail: Tail,
    graph: Option<AgentCallGraph>,
}

impl RetainedPreview {
    /// 같은 pane일 때만 이어 쓴다. 화면 밖에 있는 동안 상태 읽기가 받은 활동 시각과 상태가 더 새로우므로 그 값을 따른다
    fn seed(
        self,
        binding: &SessionGraphBinding,
        offscreen: Option<&BranchUpdate>,
    ) -> Option<(Tail, Option<AgentCallGraph>)> {
        if &self.binding != binding {
            return None;
        }
        let mut tail = self.tail;
        if let Some(branch) = offscreen {
            tail.last_activity = branch.last_activity.or(tail.last_activity);
            tail.activity = branch.activity.or(tail.activity);
        }
        Some((tail, self.graph))
    }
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
        retained: Option<RetainedPreview>,
        offscreen: Option<&BranchUpdate>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tail, graph) = retained
            .and_then(|retained| retained.seed(&binding, offscreen))
            .unwrap_or_default();
        let mut this = Self {
            binding,
            locale,
            source,
            zoom,
            owner: PaneChatSubscriberOwner(NEXT_GRAPH_OWNER.fetch_add(1, Ordering::Relaxed)),
            tail,
            refreshing: false,
            load: Task::ready(()),
            feed: Task::ready(()),
            children: Task::ready(()),
            graph,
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
        self.tail
            .rows
            .values()
            .map(|message| message.text.len())
            .sum::<usize>()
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
    pub fn retain(&self) -> RetainedPreview {
        RetainedPreview {
            binding: self.binding.clone(),
            tail: self.tail.clone(),
            graph: self.graph.clone(),
        }
    }

    fn load_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        let Some(runtime) = self.source.runtime().cloned() else {
            return;
        };
        self.refreshing = true;
        let binding = self.binding.clone();
        let read = cx.background_spawn(async move {
            let snap = runtime
                .pane_chat()
                .get_sequenced_pane_chat_snapshot(
                    &binding.task_id,
                    binding.pane.pane_id.as_deref(),
                    false,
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
                    should_include_screen: false,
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
            self.refresh_graph(topology_changed, cx);
        }
        cx.notify();
    }
    fn refresh_graph(&mut self, topology_changed: bool, cx: &mut Context<Self>) {
        self.children = Task::ready(());
        let (Some(launch), Some(session)) = (self.tail.launch.clone(), self.tail.session.clone())
        else {
            return;
        };
        let Some(runtime) = self.source.runtime().cloned() else {
            return;
        };
        let binding = self.binding.clone();
        let requested_session = session.clone();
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
                            &requested_session,
                        )
                        .ok()
                        .flatten()
                })
                .await;
            let _ = view.update(cx, |this, cx| {
                if this.tail.launch.as_ref() == Some(&launch)
                    && this.tail.session.as_ref() == Some(&session)
                {
                    this.graph = graph;
                    this.emit_branch(cx);
                }
            });
        });
    }
}

impl Render for PanePreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        let labels = Translator::new(self.locale, "taskDetail");
        let z = self.zoom;
        let column = div().flex().flex_col().flex_none().w_full().gap(px(4. * z));
        if self.tail.rows.is_empty() {
            return column
                .text_size(px(super::zoomed_raster_size(11., z)))
                .text_color(theme.text.muted)
                .child(labels.translate("liveSessions.noPreview"));
        }
        let chronological: Vec<&AggregatedAiMessage> = self.tail.rows.values().collect();
        let is_agent_working = self.tail.activity == Some(PaneChatAgentActivity::Working);
        column.children(graph_transcript_rows(
            &theme,
            &labels,
            &chronological,
            "pane-preview",
            is_agent_working,
            z,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_ai::providers::AiSessionProvider;
    use kanvibe_ai::types::{AiMessageRole, RunningAgentPane};

    fn binding(pane_id: &str) -> SessionGraphBinding {
        SessionGraphBinding {
            task_id: "task".into(),
            project_id: "project".into(),
            pane: RunningAgentPane {
                pane_id: Some(pane_id.into()),
                ssh_host: Some("devbox".into()),
                provider: AiSessionProvider::Claude,
                worktree_path: "/work".into(),
                session_name: "work".into(),
                window_id: "@1".into(),
                window_name: "shell".into(),
            },
        }
    }

    fn shown_tail() -> Tail {
        Tail {
            rows: BTreeMap::from([(
                7,
                AggregatedAiMessage::plain(AiMessageRole::Assistant, None, "tick 7"),
            )]),
            last_activity: Some(1_000),
            launch: Some("launch".into()),
            session: Some("session".into()),
            ..Default::default()
        }
    }

    // 정렬이 바뀌어 화면 밖으로 나갔다 돌아온 카드는 새로 읽기 전에도 마지막으로 보인 내용을 그대로 보인다
    #[test]
    fn retained_preview_shows_its_last_rows_until_the_next_read() {
        let retained = RetainedPreview {
            binding: binding("%1"),
            tail: shown_tail(),
            graph: None,
        };

        let (tail, _) = retained.seed(&binding("%1"), None).expect("같은 pane");

        assert_eq!(tail.rows, shown_tail().rows);
    }

    // 화면 밖에 있는 동안 상태 읽기가 받은 더 새로운 활동 시각을 되돌리지 않는다. 되돌리면 정렬이 다시 흔들린다
    #[test]
    fn retained_preview_keeps_the_newer_activity_read_while_offscreen() {
        let retained = RetainedPreview {
            binding: binding("%1"),
            tail: shown_tail(),
            graph: None,
        };
        let offscreen = BranchUpdate {
            last_activity: Some(5_000),
            activity: Some(PaneChatAgentActivity::Working),
            ..Default::default()
        };

        let (tail, _) = retained.seed(&binding("%1"), Some(&offscreen)).unwrap();

        assert_eq!(tail.last_activity, Some(5_000));
        assert_eq!(tail.activity, Some(PaneChatAgentActivity::Working));
    }

    // 카드는 대화의 끝을 보이므로 긴 답변은 기호를 뺀 끝부분을, 도구 줄은 모양을 정하는 앞부분을 남긴다
    #[test]
    fn a_long_answer_keeps_its_ending_and_a_tool_row_keeps_its_beginning() {
        let long_answer = format!("**시작** {}끝 문장", "가".repeat(MESSAGE_CHARS));
        let answer = AggregatedAiMessage::plain(AiMessageRole::Assistant, None, &long_answer);
        let tool_text = format!("make test {}", "x".repeat(MESSAGE_CHARS));
        let tool = AggregatedAiMessage::plain(AiMessageRole::Tool, None, &tool_text);

        let bounded_answer = bounded_message(&answer);
        let bounded_tool = bounded_message(&tool);

        assert_eq!(bounded_answer.text.chars().count(), MESSAGE_CHARS);
        assert!(bounded_answer.text.ends_with("끝 문장"));
        assert!(!bounded_answer.text.contains("**"));
        assert!(bounded_tool.text.starts_with("make test"));
        assert_eq!(bounded_tool.full_text, bounded_tool.text);
    }

    // `text`는 줄바꿈을 접은 요약이라, pane 채팅처럼 원문(`full_text`)에서 줄을 살려야 목록이 줄마다 보인다
    #[test]
    fn an_answer_keeps_its_lines_from_the_original_text() {
        let mut answer = AggregatedAiMessage::plain(
            AiMessageRole::Assistant,
            None,
            "정리 필터를 옮겼습니다. - 쿼리를 읽습니다",
        );
        answer.full_text = "## 정리\n필터를 옮겼습니다.\n\n- 쿼리를 읽습니다".into();

        let bounded = bounded_message(&answer);

        assert_eq!(bounded.text, "정리\n필터를 옮겼습니다.\n• 쿼리를 읽습니다");
    }

    // 승인을 기다리는 계획은 카드 글자 크기로 보이도록 Markdown 기호를 뺀 글로 담는다
    #[test]
    fn a_plan_is_kept_as_plain_text() {
        let mut message = AggregatedAiMessage::plain(AiMessageRole::Tool, None, "ExitPlanMode");
        message.tool_activity = Some(kanvibe_ai::types::ToolActivity {
            kind: kanvibe_ai::types::ToolActivityKind::Plan,
            subject: None,
            commands: vec![],
            output_start: None,
            detail: Some(ToolActivityDetail::Plan {
                plan: "# 보드 필터 URL 저장\n\n- 필터 상태를 쿼리로 옮긴다".into(),
            }),
        });

        let bounded = bounded_message(&message);

        let plan = match bounded.tool_activity.and_then(|activity| activity.detail) {
            Some(ToolActivityDetail::Plan { plan }) => plan,
            other => panic!("계획이 남아야 한다: {other:?}"),
        };
        assert_eq!(plan, "보드 필터 URL 저장\n• 필터 상태를 쿼리로 옮긴다");
    }

    // 같은 자리에 다른 pane이 들어왔으면 이전 내용을 보이지 않는다
    #[test]
    fn retained_preview_is_dropped_for_another_pane() {
        let retained = RetainedPreview {
            binding: binding("%1"),
            tail: shown_tail(),
            graph: None,
        };

        assert!(retained.seed(&binding("%2"), None).is_none());
    }
}
