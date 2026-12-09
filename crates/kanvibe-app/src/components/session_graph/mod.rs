mod camera;
mod controls;
mod grid;
mod layout;
mod preview;
#[cfg(feature = "session-graph-profile")]
pub mod profile;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::components::session_sort_picker::SessionSortPicker;
use crate::polled_value::{PollingSubscription, start_polling};
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::services::AppServices;
use crate::theme::{ThemeTokens, project_name_color};
use crate::views::task_detail::chat_message::timeline_rows::timeline_action_button;
use crate::views::task_detail::pane_chat::graph_transcript::graph_transcript_rows;
use crate::views::task_detail::session_queries::load_sub_agent_messages;
use crate::views::task_detail::sub_agent_sheet::{SubAgentSheet, render_sub_agent_sheet};
use crate::views::task_detail::{ai_provider_icon::ai_provider_icon, project_icon::data_url_image};
use gpui_kit::StatefulInteractiveElement;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement,
    IntoElement, MouseButton, MouseMoveEvent, ParentElement, PathBuilder, Pixels, Point, Render,
    ScrollEvent, SharedString, Size, Styled, Subscription, Task, Window, canvas, div, img, px,
};
use kanvibe_ai::pane_chat::snapshot::PaneChatAgentActivity;
use kanvibe_ai::types::AggregatedAiMessage;
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_domain::session_sort::SessionSortKey;
use kanvibe_runtime::DesktopRuntime;
use kanvibe_services::project::session_graph::{SessionGraphBinding, SessionGraphSnapshot};
use layout::{Box2, Layout, Node, NodeId, SubAgentMessagesTarget};
use preview::{BranchUpdate, PanePreview, PreviewSource, RetainedPreview};

/// 글자와 provider 아이콘처럼 크기별 래스터가 캐시에 남는 요소의 줌 크기.
/// GPUI 글리프 아틀라스와 `ai_provider_icon` 이미지 캐시는 크기마다 항목을 만들고 지우지 않아서,
/// 연속 줌의 배율을 그대로 쓰면 새 배율마다 래스터가 쌓여 메모리가 계속 는다.
/// 0.5px 단위로 맞춰 줌 범위 안의 크기 종류를 유한하게 묶고, 0px 글자는 만들지 않는다.
pub(crate) fn zoomed_raster_size(base: f32, zoom: f32) -> f32 {
    ((base * zoom * 2.).round() / 2.).max(0.5)
}

#[derive(Clone)]
pub struct OpenSessionPane {
    pub task_id: String,
    pub window_id: String,
    pub pane_id: String,
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(crate) enum SessionScope {
    #[default]
    All,
    Tasks(HashSet<String>),
    Board {
        project_ids: Option<HashSet<String>>,
        /// An empty host name identifies the local desktop.
        hosts: HashSet<String>,
    },
}

impl SessionScope {
    fn includes(&self, binding: &SessionGraphBinding) -> bool {
        match self {
            Self::All => true,
            Self::Tasks(ids) => ids.contains(&binding.task_id),
            Self::Board { project_ids, hosts } => {
                project_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&binding.project_id))
                    && (hosts.is_empty()
                        || hosts.contains(binding.pane.ssh_host.as_deref().unwrap_or("")))
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum SessionFilter {
    All,
    Running,
    Waiting,
    Both,
}

impl SessionFilter {
    fn includes(self, status: Option<PaneChatAgentActivity>) -> bool {
        match self {
            Self::All => true,
            Self::Both => matches!(
                status,
                Some(PaneChatAgentActivity::Working | PaneChatAgentActivity::Idle)
            ),
            Self::Running => status == Some(PaneChatAgentActivity::Working),
            Self::Waiting => status == Some(PaneChatAgentActivity::Idle),
        }
    }

    fn toggled(self, option: Self) -> Self {
        use SessionFilter::*;
        match (self, option) {
            (_, All) | (Running, Running) | (Waiting, Waiting) => All,
            (Running, Waiting) | (Waiting, Running) => Both,
            (Both, Running) => Waiting,
            (Both, Waiting) => Running,
            (_, option) => option,
        }
    }

    fn selected(self, option: Self) -> bool {
        self == option || (self == Self::Both && option != Self::All)
    }
}

pub(crate) struct BoardSessionGraph {
    pub(crate) graph: Entity<SessionGraph>,
    pub(crate) toolbar: gpui_kit::Div,
}

impl gpui_kit::View for BoardSessionGraph {
    fn entity_id(&self) -> Option<gpui_kit::EntityId> {
        Some(self.graph.entity_id())
    }

    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.graph
            .update(cx, |graph, cx| graph.render_graph(Some(self.toolbar), cx))
    }
}

pub struct SessionGraph {
    locale: Locale,
    runtime: Option<Arc<DesktopRuntime>>,
    preview_source: Option<PreviewSource>,
    #[cfg(feature = "session-graph-profile")]
    profile_counts: (usize, usize),
    #[cfg(feature = "session-graph-profile")]
    measured_focus: Rc<Cell<Option<(f32, f32, u64)>>>,
    #[cfg(feature = "session-graph-profile")]
    profile_input: Rc<Cell<Option<std::time::Instant>>>,
    source: SessionGraphSnapshot,
    ready: bool,
    error: bool,
    scope: SessionScope,
    collapsed: HashSet<NodeId>,
    /// 사용자가 아래 모서리를 끌어 바꾼 에이전트 카드 높이
    card_heights: HashMap<NodeId, f32>,
    /// 높이를 끌고 있는 카드, 끌기 시작한 포인터 y, 그때의 카드 높이
    card_resize: Option<(NodeId, f32, f32)>,
    /// 사용자가 에이전트 카드 오른쪽 모서리를 끌어 바꾼 에이전트 열 폭. 열의 카드가 모두 같은 폭을 쓴다
    agent_column_width: Option<f32>,
    /// 열 폭을 끌기 시작한 포인터 x와 그때의 열 폭
    column_resize: Option<(f32, f32)>,
    filter: SessionFilter,
    sort_picker: Entity<SessionSortPicker>,
    sort_keys: Vec<SessionSortKey>,
    _sort_subscription: Subscription,
    counts: Option<[usize; 3]>,
    branches: HashMap<NodeId, BranchUpdate>,
    layout: Option<Rc<Layout>>,
    view_size: (f32, f32),
    origin: Rc<Cell<(f32, f32)>>,
    zoom: f32,
    offset: (f32, f32),
    drag: Option<(f32, f32)>,
    focus: FocusHandle,
    selection: camera::Selection,
    previews: HashMap<NodeId, (Entity<PanePreview>, Subscription)>,
    /// 하위 에이전트 노드의 "전체 보기"로 연 시트와 열 때의 창 크기
    sub_agent_sheet: Option<(SubAgentSheet, Size<Pixels>)>,
    _sub_agent_load: Option<Task<()>>,
    /// 화면 밖으로 내려간 카드의 마지막 미리보기. 다시 화면에 들어오면 빈 미리보기 대신 이것부터 보인다
    retired_previews: HashMap<NodeId, RetainedPreview>,
    _poll: Option<PollingSubscription<Result<SessionGraphSnapshot, String>>>,
    status_read: Option<Task<()>>,
    open: Task<()>,
}
impl EventEmitter<OpenSessionPane> for SessionGraph {}
impl SessionGraph {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let runtime = cx
            .try_global::<AppServices>()
            .and_then(|s| s.runtime().cloned());
        let poll = runtime.clone().map(|runtime| {
            start_polling(
                Duration::from_secs(5),
                move |cx| {
                    let runtime = runtime.clone();
                    cx.background_spawn(async move {
                        Ok::<_, ()>(runtime.project().session_graph().map_err(|e| e.message))
                    })
                },
                |this: &mut Self, result, cx| {
                    this.ready = true;
                    match result {
                        Ok(source) => {
                            let changed = this.source != source;
                            if changed {
                                let bindings: HashMap<_, _> = source
                                    .bindings
                                    .iter()
                                    .filter_map(|b| {
                                        Some((
                                            NodeId::Pane(
                                                b.task_id.clone(),
                                                b.pane.pane_id.clone()?,
                                            ),
                                            b,
                                        ))
                                    })
                                    .collect();
                                this.previews.retain(|id, (p, _)| {
                                    bindings.get(id).is_some_and(|b| *b == p.read(cx).binding())
                                });
                                this.retired_previews
                                    .retain(|id, _| bindings.contains_key(id));
                                let previous: HashMap<_, _> = this
                                    .source
                                    .bindings
                                    .iter()
                                    .filter_map(|b| {
                                        Some((
                                            NodeId::Pane(
                                                b.task_id.clone(),
                                                b.pane.pane_id.clone()?,
                                            ),
                                            b,
                                        ))
                                    })
                                    .collect();
                                this.branches
                                    .retain(|id, _| bindings.get(id) == previous.get(id));
                                this.status_read = None;
                                this.source = source;
                                this.counts = None;
                                this.layout = None;
                            }
                            let mut activity_changed = false;
                            for (id, (preview, _)) in &this.previews {
                                if let Some(branch) = this.branches.get_mut(id) {
                                    let time = preview.read(cx).last_activity();
                                    if branch.last_activity != time {
                                        branch.last_activity = time;
                                        activity_changed = true;
                                    }
                                }
                            }
                            if activity_changed {
                                this.layout = None;
                            }
                            if changed
                                || activity_changed
                                || this.error
                                || this.source.bindings.is_empty()
                            {
                                cx.notify();
                            }
                            this.error = false;
                            this.refresh_hidden_status(cx);
                        }
                        Err(_) => {
                            this.error = true;
                            cx.notify();
                        }
                    }
                },
                window,
                cx,
            )
        });
        let sort_picker = cx.new(|cx| SessionSortPicker::new(locale, cx));
        let sort_keys = sort_picker.read(cx).keys(cx).to_vec();
        let sort_subscription = cx.observe(&sort_picker, |this, picker, cx| {
            let keys = picker.read(cx).keys(cx);
            if this.sort_keys != keys {
                this.sort_keys = keys.to_vec();
                this.layout = None;
                cx.notify();
            }
        });
        Self {
            sort_picker,
            sort_keys,
            _sort_subscription: sort_subscription,
            counts: None,
            locale,
            preview_source: runtime.clone().map(PreviewSource::Desktop),
            #[cfg(feature = "session-graph-profile")]
            profile_counts: (0, 0),
            #[cfg(feature = "session-graph-profile")]
            measured_focus: Rc::default(),
            #[cfg(feature = "session-graph-profile")]
            profile_input: Rc::default(),
            runtime,
            source: Default::default(),
            ready: false,
            error: false,
            scope: SessionScope::All,
            collapsed: HashSet::new(),
            card_heights: HashMap::new(),
            card_resize: None,
            agent_column_width: None,
            column_resize: None,
            filter: SessionFilter::All,
            branches: HashMap::new(),
            layout: None,
            view_size: (0., 0.),
            origin: Rc::default(),
            zoom: 1.,
            offset: (0., 0.),
            drag: None,
            focus: cx.focus_handle().tab_stop(true),
            selection: Default::default(),
            previews: HashMap::new(),
            sub_agent_sheet: None,
            _sub_agent_load: None,
            retired_previews: HashMap::new(),
            _poll: poll,
            status_read: None,
            open: Task::ready(()),
        }
    }
    pub(crate) fn set_scope(&mut self, scope: SessionScope, cx: &mut Context<Self>) {
        if self.scope != scope {
            self.scope = scope;
            self.status_read = None;
            self.refresh_hidden_status(cx);
            self.counts = None;
            self.layout = None;
            cx.notify();
        }
    }
    // Offscreen status drives filters and sorting without retaining screen feeds.
    fn refresh_hidden_status(&mut self, cx: &mut Context<Self>) {
        let Some(runtime) = self.runtime.clone() else {
            return;
        };
        if self.status_read.is_some() {
            return;
        }
        let hidden: Vec<_> = self
            .source
            .bindings
            .iter()
            .filter_map(|binding| {
                let key = NodeId::Pane(binding.task_id.clone(), binding.pane.pane_id.clone()?);
                (!self.previews.contains_key(&key) && self.scope.includes(binding))
                    .then(|| (key, binding.clone()))
            })
            .collect();
        if hidden.is_empty() {
            return;
        }
        self.status_read = Some(cx.spawn(async move |view, cx| {
            // Bound each batch so a large graph can publish partial results.
            for chunk in hidden.chunks(8) {
                let bindings = chunk.to_vec();
                let runtime = runtime.clone();
                let states = cx
                    .background_spawn(async move {
                        bindings
                            .into_iter()
                            .filter_map(|(key, binding)| {
                                let snapshot = runtime
                                    .pane_chat()
                                    .get_sequenced_pane_chat_snapshot(
                                        &binding.task_id,
                                        binding.pane.pane_id.as_deref(),
                                        false,
                                    )
                                    .ok()?;
                                let matches = snapshot.pane_id == binding.pane.pane_id
                                    && snapshot.provider == Some(binding.pane.provider);
                                let (launch, session, activity, time) = if matches {
                                    (
                                        snapshot.target_token,
                                        snapshot.transcript.session_id,
                                        Some(snapshot.agent_activity),
                                        snapshot
                                            .transcript
                                            .messages
                                            .first()
                                            .and_then(|m| m.timestamp.as_deref())
                                            .and_then(crate::qa::options::parse_iso_utc_ms),
                                    )
                                } else {
                                    (None, None, None, None)
                                };
                                Some((key, launch, session, activity, time))
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                if view
                    .update(cx, |this, cx| {
                        let mut changed = false;
                        for (key, launch, session, activity, time) in states {
                            if this.previews.contains_key(&key) {
                                continue;
                            }
                            let branch = this.branches.entry(key).or_default();
                            let stale_graph = branch.graph.as_ref().is_some_and(|graph| {
                                branch.launch != launch
                                    || Some(&graph.session_id) != session.as_ref()
                            });
                            if stale_graph
                                || branch.launch != launch
                                || branch.activity != activity
                                || branch.last_activity != time
                            {
                                if stale_graph {
                                    branch.graph = None;
                                }
                                branch.launch = launch;
                                branch.activity = activity;
                                branch.last_activity = time;
                                changed = true;
                            }
                        }
                        if changed {
                            this.counts = None;
                            this.layout = None;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = view.update(cx, |this, _| this.status_read = None);
        }));
    }
    fn scene(&mut self) -> Rc<Layout> {
        self.layout
            .get_or_insert_with(|| {
                Rc::new(Layout::build(
                    &self.source,
                    &self.scope,
                    &self.branches,
                    &self.collapsed,
                    &self.card_heights,
                    self.agent_column_width,
                    self.filter,
                    &self.sort_keys,
                    self.view_size.0,
                ))
            })
            .clone()
    }
    fn preview(
        &mut self,
        key: NodeId,
        binding: &SessionGraphBinding,
        cx: &mut Context<Self>,
    ) -> Option<Entity<PanePreview>> {
        let source = self.preview_source.clone()?;
        let zoom = self.zoom;
        let retained = self.retired_previews.remove(&key);
        let offscreen = self.branches.get(&key);
        let (entity, _) = self.previews.entry(key.clone()).or_insert_with(|| {
            let preview = cx.new(|cx| {
                PanePreview::new(
                    binding.clone(),
                    self.locale,
                    source,
                    zoom,
                    retained,
                    offscreen,
                    cx,
                )
            });
            let sub = cx.subscribe(&preview, move |this, _, branch: &BranchUpdate, cx| {
                let previous = this.branches.get(&key);
                let previous_activity = previous.and_then(|b| b.activity);
                let children = branch
                    .graph
                    .as_ref()
                    .map(|g| g.roots.as_slice())
                    .unwrap_or_default();
                let old_children = previous
                    .and_then(|b| b.graph.as_ref())
                    .map(|g| g.roots.as_slice())
                    .unwrap_or_default();
                let status_changed = previous_activity != branch.activity;
                let sort_status = this
                    .sort_keys
                    .iter()
                    .any(|k| k.field == kanvibe_domain::session_sort::SessionSortField::Status);
                let layout_changed = old_children != children
                    || (previous.and_then(|b| b.launch.as_ref()) != branch.launch.as_ref()
                        && !children.is_empty())
                    || this.filter.includes(previous_activity)
                        != this.filter.includes(branch.activity)
                    || (status_changed && sort_status);
                if status_changed {
                    this.counts = None;
                }
                this.branches.insert(key.clone(), branch.clone());
                if layout_changed {
                    this.layout = None;
                }
                cx.notify();
            });
            (preview, sub)
        });
        entity.update(cx, |view, cx| view.zoom(zoom, cx));
        Some(entity.clone())
    }
    fn activate(&mut self, key: &NodeId, binding: SessionGraphBinding, cx: &mut Context<Self>) {
        let (Some(runtime), Some(pane_id)) = (self.runtime.clone(), binding.pane.pane_id.clone())
        else {
            return;
        };
        let Some(launch) = self
            .previews
            .get(key)
            .and_then(|(p, _)| p.read(cx).launch().map(str::to_owned))
        else {
            return;
        };
        let event = OpenSessionPane {
            task_id: binding.task_id.clone(),
            window_id: binding.pane.window_id.clone(),
            pane_id: pane_id.clone(),
        };
        let read = cx.background_spawn(async move {
            let chat = runtime.pane_chat();
            let snapshot = chat
                .get_sequenced_pane_chat_snapshot(&binding.task_id, Some(&pane_id), false)
                .ok()?;
            if snapshot.provider != Some(binding.pane.provider)
                || snapshot.pane_id.as_deref() != Some(&pane_id)
                || snapshot.target_token.as_ref() != Some(&launch)
            {
                return None;
            }
            // 화면 좌표를 구하는 레이아웃 조회는 Herdr 터미널이 화면에 붙기 전에는 빈 목록이라, pane이 든 탭만 묻는다
            let tab_id = chat
                .service()
                .get_pane_chat_tab(&binding.task_id, &pane_id)
                .ok()??;
            // pane 포커스는 태스크 화면의 pane 링크가 탭을 고른 뒤 맡는다. Herdr는 태스크 터미널이 붙기 전에는 포커스할 수 없다
            (tab_id == binding.pane.window_id).then_some(event)
        });
        self.open = cx.spawn(async move |this, cx| {
            let event = read.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(event) = event {
                    cx.emit(event)
                } else {
                    this.error = true;
                    cx.notify();
                }
            });
        });
    }
    fn toggle(&mut self, key: NodeId, cx: &mut Context<Self>) {
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        self.layout = None;
        cx.notify();
    }
    fn scale_at(&mut self, zoom: f32, anchor: (f32, f32)) {
        let scene = self.scene();
        let next = self.clamp_zoom(zoom, &scene);
        let ratio = next / self.zoom;
        self.offset = (
            anchor.0 - (anchor.0 - self.offset.0) * ratio,
            anchor.1 - (anchor.1 - self.offset.1) * ratio,
        );
        self.zoom = next;
    }
    fn wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.selection.centered = false;
        let d = event.delta.pixel_delta(px(18.));
        if event.modifiers.control || event.modifiers.platform {
            let (x, y) = self.origin.get();
            self.scale_at(
                self.zoom * (f32::from(d.y) * 0.005).exp(),
                (
                    f32::from(event.position.x) - x,
                    f32::from(event.position.y) - y,
                ),
            );
        } else {
            self.offset.0 += f32::from(d.x);
            self.offset.1 += f32::from(d.y);
        }
        cx.notify();
        cx.stop_propagation();
    }
    fn drag(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            self.card_resize = None;
            self.column_resize = None;
            return;
        }
        if let Some((start_x, start_width)) = self.column_resize {
            let moved = (f32::from(event.position.x) - start_x) / self.zoom;
            let width = (start_width + moved).clamp(MIN_AGENT_COLUMN_WIDTH, MAX_AGENT_COLUMN_WIDTH);
            self.agent_column_width = Some(width);
            self.layout = None;
            cx.notify();
            return;
        }
        if let Some((key, start_y, start_height)) = &self.card_resize {
            let moved = (f32::from(event.position.y) - start_y) / self.zoom;
            let height = (start_height + moved).clamp(MIN_CARD_HEIGHT, MAX_CARD_HEIGHT);
            self.card_heights.insert(key.clone(), height);
            self.layout = None;
            cx.notify();
            return;
        }
        let p = (f32::from(event.position.x), f32::from(event.position.y));
        if let Some(old) = self.drag.replace(p) {
            self.selection.centered = false;
            self.offset.0 += p.0 - old.0;
            self.offset.1 += p.1 - old.1;
            cx.notify();
        }
    }
    fn card(
        &mut self,
        node: &Node,
        index: usize,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let z = self.zoom;
        let b = node.bounds;
        let key = node.id.clone();
        let mut header = div().flex().items_center().gap(px(6. * z));
        let toggle = |header: gpui_kit::Div| {
            let key = node.id.clone();
            div()
                .id(("graph-heading", index))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(key.clone(), cx)))
                .child(header)
        };
        let disclosure = format!(
            "{} {}",
            if self.collapsed.contains(&key) {
                "▸"
            } else {
                "▾"
            },
            node.children.len()
        );
        let header = if let Some(binding) = &node.pane {
            let activity = self.branches.get(&key).and_then(|branch| branch.activity);
            let (status, badge) = match activity {
                Some(PaneChatAgentActivity::Working) => {
                    ("liveSessions.running", theme.status.success)
                }
                Some(PaneChatAgentActivity::Idle) => ("liveSessions.idle", theme.status.warning),
                Some(PaneChatAgentActivity::Unknown) | None => {
                    ("liveSessions.unknown", theme.text.muted)
                }
            };
            let labels = Translator::new(self.locale, "taskDetail");
            let task_title = node
                .parent
                .and_then(|parent| {
                    self.layout
                        .as_ref()
                        .and_then(|layout| layout.nodes.get(parent))
                })
                .map(|task| task.title.as_str())
                .unwrap_or(&binding.task_id);
            let summary = format!(
                "{} · {} · {}",
                task_title,
                binding.pane.provider.label(),
                labels.translate(status)
            );
            let binding = binding.clone();
            let row = header.relative().child(qa_target_layer(QaTargetDescription {
                role: "listitem", name: summary.clone().into(), text: summary.into(),
            })).w_full().min_h(px(30. * z))
                .child(ai_provider_icon(binding.pane.provider, zoomed_raster_size(15., z)))
                .child(div().font_weight(gpui_kit::FontWeight::SEMIBOLD).child(binding.pane.provider.label()))
                .child(div().rounded(px(4. * z)).bg(theme.background.page).px(px(5. * z)).py(px(2. * z)).text_size(px(zoomed_raster_size(10., z))).text_color(badge).child(labels.translate(status)))
                .child(div().flex_1())
                .child(gpui_kit::svg().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.65" stroke-linejoin="round" stroke-linecap="round"><path d="M13 4h7v7m0-7L9 15M10 5H4v15h15v-6"/></svg>"#).size(px(15. * z)).text_color(theme.text.secondary));
            let key = key.clone();
            div()
                .id(("graph-open", index))
                .role(gpui_kit::Role::Button)
                .aria_label(labels.translate("liveSessions.openPane"))
                .cursor_pointer()
                .on_click(
                    cx.listener(move |this, _, _, cx| this.activate(&key, binding.clone(), cx)),
                )
                .child(row)
                .into_any_element()
        } else {
            if let Some(icon) = node.icon.as_ref().and_then(|url| data_url_image(url)) {
                header = header.child(img(icon).size(px(16. * z)));
            }
            let title_color = node
                .project_color
                .as_deref()
                .map(|color| project_name_color(color, theme.background.surface));
            header = header.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when_some(title_color, |title, color| title.text_color(color))
                    .child(node.title.clone()),
            );
            if !node.children.is_empty() {
                header = header.child(disclosure.clone());
            }
            toggle(header).into_any_element()
        };
        let mut card = div()
            .id(("session-graph-node", index))
            .role(gpui_kit::Role::TreeItem)
            .aria_label(node.title.clone())
            .aria_selected(self.selection.lineage.first() == Some(&node.id))
            .absolute()
            .left(px(self.offset.0 + b.x * z))
            .top(px(self.offset.1 + b.y * z))
            .w(px(b.w * z))
            .h(px(b.h * z))
            .rounded(px(6. * z))
            .border_1()
            .border_color(if self.selection.lineage.first() == Some(&node.id) {
                theme.brand.primary
            } else {
                theme.border.default
            })
            .bg(theme.background.surface)
            .p(px(8. * z))
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_size(px(zoomed_raster_size(13., z)))
            .text_color(theme.text.primary)
            .child(header);
        if !node.children.is_empty() {
            card = card.aria_expanded(!self.collapsed.contains(&node.id));
        }
        if self.selection.lineage.first() == Some(&node.id) {
            card = card.aria_active_descendant();
        }
        #[cfg(feature = "session-graph-profile")]
        if self.selection.centered && self.selection.lineage.first() == Some(&node.id) {
            let input = self.profile_input.clone();
            let measured = self.measured_focus.clone();
            let origin = self.origin.clone();
            let (width, height) = self.view_size;
            card = card.child(
                canvas(
                    move |bounds, _, _| {
                        let center = bounds.center();
                        let (x, y) = origin.get();
                        (
                            (f32::from(center.x) - x - width / 2.).abs(),
                            (f32::from(center.y) - y - height / 2.).abs(),
                        )
                    },
                    move |_, (x, y), _, _| {
                        if let Some(start) = input.take() {
                            measured.set(Some((x, y, start.elapsed().as_micros() as u64)));
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        }
        if node.pane.is_some() && !node.children.is_empty() {
            card = card.child(toggle(
                div()
                    .text_size(px(zoomed_raster_size(11., z)))
                    .text_color(theme.text.muted)
                    .child(disclosure),
            ));
        }
        if let Some(subtitle) = &node.subtitle {
            card = card.child(
                div()
                    .text_size(px(zoomed_raster_size(11., z)))
                    .text_color(theme.text.muted)
                    .child(subtitle.clone()),
            );
        }
        if matches!(node.id, NodeId::Child(..)) {
            let labels = Translator::new(self.locale, "taskDetail");
            // 미리보기가 없는 108px 카드에는 틀의 여백까지 들어갈 자리가 없어, 문구만 틀 없이 둔다
            let preview = match node.preview.is_empty() {
                true => div()
                    .id(("graph-child-preview", index))
                    .flex_1()
                    .min_h_0()
                    .text_size(px(zoomed_raster_size(11., z)))
                    .text_color(theme.text.muted)
                    .child(labels.translate("liveSessions.noPreview")),
                false => {
                    let chronological: Vec<&AggregatedAiMessage> = node.preview.iter().collect();
                    let rows = div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .w_full()
                        .gap(px(4. * z))
                        .children(graph_transcript_rows(
                            theme,
                            &labels,
                            &chronological,
                            &format!("graph-child-{index}"),
                            false,
                            z,
                        ));
                    transcript_frame(theme, z, ("graph-child-preview", index), rows)
                }
            };
            card = card
                .child(preview)
                .children(node.sub_agent.clone().map(|target| {
                    self.open_sub_agent_button(
                        node.title.clone(),
                        target,
                        index,
                        theme,
                        &labels,
                        cx,
                    )
                }));
        }
        if let Some(binding) = &node.pane
            && let Some(preview) = self.preview(node.id.clone(), binding, cx)
        {
            // 카드는 미리보기가 그 pane의 대화를 확인한 뒤에야 pane을 연다. e2e 시나리오가 그때를 기다린다
            let is_pane_confirmed = self
                .previews
                .get(&node.id)
                .is_some_and(|(preview, _)| preview.read(cx).launch().is_some());
            card = card
                .child(transcript_frame(
                    theme,
                    z,
                    ("graph-pane-preview", index),
                    preview,
                ))
                .when(is_pane_confirmed, |card| {
                    card.child(qa_target_layer(QaTargetDescription {
                        role: "status",
                        name: format!("{} preview", binding.pane.provider.label()).into(),
                        text: "pane confirmed".into(),
                    }))
                });
        }
        if node.pane.is_some() {
            card = card
                .child(self.card_resize_handle(node.id.clone(), b.h, index, theme, cx))
                .child(self.column_resize_handle(b.w, index, cx));
        }
        card.into_any_element()
    }

    /// 에이전트 카드 아래 모서리의 손잡이. 끌면 카드 높이가 바뀌고, 캔버스 끌기(화면 이동)는 시작하지 않는다
    fn card_resize_handle(
        &self,
        key: NodeId,
        height: f32,
        index: usize,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let z = self.zoom;
        let labels = Translator::new(self.locale, "taskDetail");
        let label: SharedString = labels.translate("liveSessions.resizeCard").into();
        div()
            .id(("graph-card-resize", index))
            .absolute()
            .left_0()
            .bottom_0()
            .w_full()
            .h(px(10. * z))
            .flex()
            .items_center()
            .justify_center()
            .cursor_row_resize()
            .aria_label(label.clone())
            // e2e 시나리오가 손잡이 위치를 물어 끌고, 끈 뒤 다시 물어 높이가 바뀌었는지 본다
            .child(qa_target_layer(QaTargetDescription {
                role: "separator",
                name: label.clone(),
                text: label,
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui_kit::MouseDownEvent, _, cx| {
                    this.card_resize = Some((key.clone(), e.position.y.into(), height));
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .w(px(28. * z))
                    .h(px(3. * z))
                    .rounded(px(2. * z))
                    .bg(theme.border.default),
            )
            .into_any_element()
    }

    /// 에이전트 카드 오른쪽 모서리의 손잡이. 끌면 에이전트 열 전체의 폭이 바뀌고 오른쪽 하위 에이전트 열이 그만큼 밀린다
    fn column_resize_handle(&self, width: f32, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let z = self.zoom;
        let labels = Translator::new(self.locale, "taskDetail");
        let label: SharedString = labels.translate("liveSessions.resizeColumn").into();
        div()
            .id(("graph-column-resize", index))
            .absolute()
            .top_0()
            .right_0()
            .h_full()
            .w(px(8. * z))
            .cursor_col_resize()
            .aria_label(label.clone())
            // e2e 시나리오가 손잡이 위치를 물어 끌고, 끈 뒤 카드 폭이 바뀌었는지 본다
            .child(qa_target_layer(QaTargetDescription {
                role: "separator",
                name: label.clone(),
                text: label,
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui_kit::MouseDownEvent, _, cx| {
                    this.column_resize = Some((e.position.x.into(), width));
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }
}

/// 끌어서 줄이거나 늘릴 수 있는 에이전트 열 폭의 범위. 가장 좁은 기본 폭보다 좁아지지 않고, 넓은 화면 한쪽을 넘지 않는다
const MIN_AGENT_COLUMN_WIDTH: f32 = 244.;
const MAX_AGENT_COLUMN_WIDTH: f32 = 900.;

/// 끌어서 줄이거나 늘릴 수 있는 에이전트 카드 높이의 범위. 머리줄과 채팅 몇 줄은 늘 보이고, 한 화면을 넘지 않는다
const MIN_CARD_HEIGHT: f32 = 160.;
const MAX_CARD_HEIGHT: f32 = 1200.;

/// 카드 안의 작은 채팅 화면. 대화를 아래에 붙이고 넘친 위쪽을 잘라, 맨 아래까지 내린 채팅처럼 마지막 줄들이 보인다
fn transcript_frame(
    theme: &ThemeTokens,
    zoom: f32,
    id: (&'static str, usize),
    transcript: impl IntoElement,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .mt(px(4. * zoom))
        .overflow_hidden()
        .flex()
        .flex_col()
        .justify_end()
        .rounded(px(4. * zoom))
        .bg(theme.background.page)
        .p(px(6. * zoom))
        .child(transcript)
}

impl Render for SessionGraph {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_graph(None, cx)
    }
}

impl SessionGraph {
    fn render_graph(
        &mut self,
        board_tools: Option<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.global::<ThemeTokens>();
        let labels = Translator::new(self.locale, "taskDetail");
        let origin = self.origin.clone();
        let view = cx.entity().downgrade();
        let geometry_changed = self.layout.is_none();
        let layout = self.scene();
        if geometry_changed {
            self.restore_selection(&layout);
        }
        let z = self.zoom;
        let (dx, dy) = self.offset;
        let (w, h) = self.view_size;
        let seen = Box2 {
            x: (-dx - 60.) / z,
            y: (-dy - 60.) / z,
            w: (w + 120.) / z,
            h: (h + 120.) / z,
        };
        let mut mounted = HashSet::new();
        let mut cards = vec![];
        let mut wires = vec![];
        if !layout.visible.is_empty() && z >= camera::OVERVIEW_SCALE {
            let headings = [
                labels.translate("project"),
                labels.translate("liveSessions.taskColumn"),
                Translator::new(self.locale, "board.shell").translate("sessions"),
                labels.translate("liveSessions.childColumn"),
            ];
            let count = if layout.child_count > 0 { 4 } else { 3 };
            for (x, heading) in layout.column_origins.iter().zip(headings).take(count) {
                cards.push(
                    div()
                        .absolute()
                        .left(px(dx + x * z))
                        .top(px(dy + 8. * z))
                        .text_color(theme.text.muted)
                        .text_size(px(zoomed_raster_size(11., z)))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(heading)
                        .into_any_element(),
                );
            }
        }
        for index in layout.edges_in(seen) {
            let node = &layout.nodes[index];
            let b = node.bounds;
            if let Some(parent) = node.parent {
                let p = layout.nodes[parent].bounds;
                if (Box2 {
                    x: p.x + p.w,
                    y: p.y.min(b.y),
                    w: (b.x - p.x - p.w).max(1.),
                    h: (b.y - p.y).abs() + 25.,
                })
                .overlaps(seen)
                {
                    wires.push((
                        (p.x + p.w) * z + dx,
                        (p.y + 22.) * z + dy,
                        b.x * z + dx,
                        (b.y + 22.) * z + dy,
                    ));
                }
            }
        }
        for index in layout.cards_in(seen) {
            let node = &layout.nodes[index];
            if z < camera::OVERVIEW_SCALE && self.selection.lineage.first() != Some(&node.id) {
                let b = node.bounds;
                cards.push(
                    div()
                        .absolute()
                        .left(px(dx + b.x * z))
                        .top(px(dy + b.y * z))
                        .w(px(b.w * z))
                        .h(px(b.h * z))
                        .bg(theme.border.strong)
                        .into_any_element(),
                );
            } else {
                mounted.insert(node.id.clone());
                cards.push(self.card(node, index, &theme, cx));
            }
        }
        let unmounted: Vec<NodeId> = self
            .previews
            .keys()
            .filter(|key| !mounted.contains(*key))
            .cloned()
            .collect();
        for key in unmounted {
            if let Some((preview, _)) = self.previews.remove(&key) {
                self.retired_previews.insert(key, preview.read(cx).retain());
            }
        }
        #[cfg(feature = "session-graph-profile")]
        {
            self.profile_counts.0 = cards.len();
            self.profile_counts.1 += usize::from(geometry_changed);
        }
        let overlay = canvas(
            move |bounds, window, cx| {
                let size = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                origin.set((bounds.origin.x.into(), bounds.origin.y.into()));
                if size != (w, h) {
                    let view = view.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if this.view_size != size {
                                this.view_size = size;
                                this.layout = None;
                                cx.notify();
                            }
                        });
                    });
                }
            },
            move |bounds, _, window, cx| {
                grid::paint(
                    bounds,
                    (dx, dy),
                    z,
                    gpui_kit::Hsla::from(theme.text.muted).opacity(0.28),
                    window,
                    cx,
                );
                let at = |x, y| Point {
                    x: bounds.origin.x + px(x),
                    y: bounds.origin.y + px(y),
                };
                let mut path = PathBuilder::stroke(px(1.));
                for (a, b, c, d) in &wires {
                    let m = (a + c) / 2.;
                    path.move_to(at(*a, *b));
                    path.line_to(at(m, *b));
                    path.line_to(at(m, *d));
                    path.line_to(at(*c, *d));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, theme.border.strong);
                }
            },
        )
        .absolute()
        .size_full();
        let empty = if self.error {
            Some("liveSessions.unavailable")
        } else if !self.ready {
            Some("liveSessions.loading")
        } else if layout.visible.is_empty() {
            Some(if self.source.bindings.is_empty() {
                "liveSessions.disconnected"
            } else {
                "liveSessions.noMatches"
            })
        } else {
            None
        };
        let graph = div()
            .id("session-graph-canvas")
            .role(gpui_kit::Role::Tree)
            .aria_label(labels.translate("liveSessions.title"))
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::graph_key))
            .bg(theme.background.page)
            .on_scroll(cx.listener(Self::wheel))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &gpui_kit::MouseDownEvent, window, cx| {
                    this.focus.focus(window, cx);
                    this.drag = Some((e.position.x.into(), e.position.y.into()));
                }),
            )
            .child(overlay)
            .children(cards)
            .children(self.render_sub_agent_sheet(&theme, &labels, cx))
            .children(empty.map(|key| {
                let message = labels.translate(key);
                div()
                    .absolute()
                    .top(gpui_kit::relative(0.32))
                    .w_full()
                    .pt(px(35.))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(theme.text.muted)
                    .child(message.clone())
                    .child(qa_target_layer(QaTargetDescription {
                        role: "status",
                        name: message.clone().into(),
                        text: message.into(),
                    }))
            }));
        let counts = *self.counts.get_or_insert_with(|| {
            let mut counts = [0; 3];
            for binding in &self.source.bindings {
                if !self.scope.includes(binding) {
                    continue;
                }
                counts[0] += 1;
                let status = binding
                    .pane
                    .pane_id
                    .as_ref()
                    .and_then(|id| {
                        self.branches
                            .get(&NodeId::Pane(binding.task_id.clone(), id.clone()))
                    })
                    .and_then(|b| b.activity);
                match status {
                    Some(PaneChatAgentActivity::Working) => counts[1] += 1,
                    Some(PaneChatAgentActivity::Idle) => counts[2] += 1,
                    _ => {}
                }
            }
            counts
        });
        let show_summary = board_tools.is_some();
        let toolbar = self.session_toolbar(counts, board_tools, &theme, &labels, cx);
        let controls = self.camera_bar(!layout.visible.is_empty(), &theme, &labels, cx);
        let sessions = layout.session_count.to_string();
        let children = layout.child_count.to_string();
        let summary = labels.translate_with(
            "liveSessions.graphCounts",
            &[("sessions", &sessions), ("children", &children)],
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_color(theme.text.primary)
            .child(toolbar)
            .children(show_summary.then(|| {
                div()
                    .relative()
                    .flex_none()
                    .pb(px(7.))
                    .text_size(px(11.))
                    .text_color(theme.text.muted)
                    .child(summary.clone())
                    .child(qa_target_layer(QaTargetDescription {
                        role: "status",
                        name: summary.clone().into(),
                        text: summary.into(),
                    }))
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border.default)
                    .rounded(px(7.))
                    .child(graph)
                    .child(controls),
            )
    }
}

/// 하위 에이전트 노드의 "전체 보기"와 그 시트
impl SessionGraph {
    fn open_sub_agent_button(
        &self,
        title: String,
        target: SubAgentMessagesTarget,
        index: usize,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = labels.translate("aiSessions.timeline.openSubAgent");
        timeline_action_button(theme, format!("graph-open-sub-agent-{index}"), label, false)
            .text_size(px(zoomed_raster_size(11., self.zoom)))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_sub_agent_sheet(title.clone(), target.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn open_sub_agent_sheet(
        &mut self,
        title: String,
        target: SubAgentMessagesTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let load = load_sub_agent_messages(&target.task_id, target.request, cx);
        let sheet = SubAgentSheet::open(title, window, cx);
        self.sub_agent_sheet = Some((sheet, window.viewport_size()));
        let missing = Translator::new(self.locale, "taskDetail")
            .translate("aiSessions.timeline.subAgentUnavailable");
        self._sub_agent_load = Some(cx.spawn(async move |this, cx| {
            let result = match load.await {
                Ok(Some(messages)) => Ok(messages),
                Ok(None) => Err(missing),
                Err(failure) => Err(failure.reason),
            };
            let _ = this.update(cx, |graph, cx| {
                if let Some((sheet, _)) = graph.sub_agent_sheet.as_mut() {
                    sheet.finish_loading(result);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn close_sub_agent_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._sub_agent_load = None;
        if let Some((sheet, _)) = self.sub_agent_sheet.take() {
            sheet.close(window, cx);
        }
        cx.notify();
    }

    fn render_sub_agent_sheet(
        &self,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (sheet, viewport) = self.sub_agent_sheet.as_ref()?;
        Some(render_sub_agent_sheet(
            theme,
            labels,
            *viewport,
            sheet,
            Self::close_sub_agent_sheet,
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoomed_raster_sizes_stay_bounded_across_continuous_zoom() {
        // 휠·핀치 줌은 범위 안의 임의 배율을 만든다. 크기 종류가 배율 수만큼 늘면 래스터 캐시도 함께 는다
        let steps = 10_000;
        let mut sizes = HashSet::new();
        for step in 0..steps {
            let zoom = camera::OVERVIEW_SCALE
                * (2.5 / camera::OVERVIEW_SCALE).powf(step as f32 / (steps - 1) as f32);
            for base in [10., 11., 13., 15.] {
                sizes.insert(zoomed_raster_size(base, zoom).to_bits());
            }
        }
        assert!(sizes.len() <= 76, "{} distinct raster sizes", sizes.len());
    }

    #[test]
    fn zoomed_raster_sizes_keep_design_sizes_at_default_zoom() {
        for base in [10., 11., 13., 15.] {
            assert_eq!(zoomed_raster_size(base, 1.), base);
        }
    }
}
