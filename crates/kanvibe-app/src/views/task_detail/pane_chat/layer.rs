//! 터미널 위 pane 채팅 층(TS `TerminalPaneChatLayer`). 터미널의 pane 배치를 1초마다 읽어, 채팅으로 바꾼 pane만 그 칸 위에
//! 채팅 화면으로 덮고 나머지 pane과 터미널은 그대로 둔다. 모드는 pane마다 저장해 화면을 다시 열면 복원한다.
//!
//! 저장된 채팅 모드나 기본 채팅 모드로 자동으로 여는 pane은, 그 pane의 CLI와 대화를 연결할 수 있는 것이 확인된 뒤에만 연다.
//! 확인 전에는 연결 화면 없이 터미널을 그대로 보인다. 전환 버튼과 단축키는 에이전트 CLI가 있는 pane에만 채팅을 연다.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Render, Styled, Subscription, Task, Window,
    div, px,
};
use kanvibe_ai::pane_chat::snapshot::{PaneChatLayout, PaneChatLayoutPane, PaneChatSnapshot};
use kanvibe_ai::providers::AiSessionProvider;
use kanvibe_domain::i18n::Translator;

use super::client::{PaneChatClient, PaneChatResult};
use super::preferences::PaneChatPreferences;
use super::toggle::{PaneHeader, render_pane_header};
use super::view::{PERF_SCREEN, PaneChatView, PaneChatViewEvent, PaneChatViewProps};
use super::widgets::view_button;
use crate::components::TailwindText;
use crate::components::skeleton::skeleton_conversation;
use crate::components::spinner::is_spinner_animated;
use crate::components::terminal_view::paint::{PaneHeaders, pane_header_height};
use crate::qa::perf_markers::mark_screen_phase;
use crate::theme::{ThemeTokens, radius, spacing, text_scale};
use crate::views::task_detail::show_alert;

const LAYOUT_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1_000);
/// 실행 명령을 알려 주지 않는 PTY는 활성 pane만 점검한다. 연결 신호와 직접 전환은 이 간격을 기다리지 않는다.
const ACTIVE_PROVIDER_INTERVAL: Duration = Duration::from_secs(5);
/// Codex가 "대화 ID 표시"를 기다리는 상태. 채팅에서 버튼을 눌러야 연결되므로 연다
const CODEX_UNCONFIRMED_REASON: &str = "codex-thread-unconfirmed";

/// 터미널 칸 영역. 칸 단위 pane 좌표를 화면 좌표로 바꿀 때 쓴다
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalChatGrid {
    pub header_height: Pixels,
    pub columns: usize,
    pub rows: usize,
    pub width: Pixels,
    pub height: Pixels,
}

/// pane이 차지하는 자리. 분할 없는 PTY는 층 전체다
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaneArea {
    Full,
    Cells {
        left: Pixels,
        top: Pixels,
        width: Pixels,
        height: Pixels,
    },
}

/// pane의 화면 자리. 칸 영역을 모르거나 좌표가 칸 영역을 벗어나면 그리지 않는다
pub fn pane_area(
    pane: Option<&PaneChatLayoutPane>,
    grid: Option<TerminalChatGrid>,
) -> Option<PaneArea> {
    let pane = pane?;
    let Some(bounds) = pane.bounds else {
        return Some(PaneArea::Full);
    };
    let grid = grid.filter(|grid| grid.columns > 0 && grid.rows > 0)?;
    let (columns, rows) = (grid.columns as i64, grid.rows as i64);
    let is_inside = bounds.left >= 0
        && bounds.top >= 0
        && bounds.width > 0
        && bounds.height > 0
        && bounds.left + bounds.width <= columns
        && bounds.top + bounds.height <= rows;
    if !is_inside {
        return None;
    }
    let cell_width = f32::from(grid.width) / columns as f32;
    let cell_height = f32::from(grid.height) / rows as f32;
    Some(PaneArea::Cells {
        left: px(bounds.left as f32 * cell_width),
        top: px(bounds.top as f32 * cell_height),
        width: px(bounds.width as f32 * cell_width),
        height: px(bounds.height as f32 * cell_height),
    })
}

/// 부모(작업 상세)에 알리는 요청
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneChatLayerEvent {
    PaneHeadersChanged,
    /// 채팅을 닫고 터미널로 돌아왔다. 터미널에 입력 포커스를 준다
    ReturnToTerminal,
    /// 채팅의 "히스토리"
    OpenHistory,
    /// 활성 pane이 바뀌었거나 prefix 뒤 키 하나를 보낸 뒤 배치를 새로 읽었다. 키보드가 활성 pane을 따라가게 한다
    ActivePaneChanged,
    /// 최신 배치 읽기를 마쳤다. 배치를 기다리며 멈춰 둔 터미널 화면을 놓는다
    LayoutRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModesStatus {
    Loading,
    Loaded,
    Failed,
}

#[derive(PartialEq)]
enum TerminalPrefixesStatus {
    Loading,
    Loaded,
    Failed,
}

pub struct PaneChatLayerProps {
    pub client: PaneChatClient,
    pub task_id: String,
    pub terminal_tab_id: Option<String>,
    pub task_title: Option<String>,
    pub translator: Translator,
    pub focus_scope: Option<FocusHandle>,
}

enum ToggleTarget {
    Active { pane_at_shortcut: Option<String> },
    Pane(String),
    StillActive(String),
}

struct ActivePaneProvider {
    pane_id: String,
    provider: Option<AiSessionProvider>,
    checked_at: Option<Instant>,
}

pub struct PaneChatLayer {
    pub(super) pane_headers: PaneHeaders,
    client: PaneChatClient,
    task_id: String,
    terminal_tab_id: Option<String>,
    task_title: Option<String>,
    /// 지금 터미널 탭이 탭 바에 보이는 이름. 활성 pane 헤더에 `탭 › pane`으로 적는다
    active_tab_label: Option<String>,
    translator: Translator,
    preferences: Entity<PaneChatPreferences>,
    is_visible: bool,
    grid: Option<TerminalChatGrid>,
    layout: Option<PaneChatLayout>,
    is_layout_failed: bool,
    failed_terminal_pane: Option<String>,
    /// 지금 채팅으로 보이는 pane
    chat_panes: BTreeSet<String>,
    /// 한 번이라도 연 채팅 화면. 터미널로 돌려도 초안이 남도록 화면을 지우지 않는다
    views: Vec<(String, Entity<PaneChatView>)>,
    modes_status: ModesStatus,
    /// 모드가 정해진 pane. 저장소에서 복원했거나 이 화면에서 사용자나 기본 채팅 모드가 정했다
    decided_modes: HashMap<String, bool>,
    /// 저장된 모드는 채팅이지만 그 pane의 CLI를 아직 확인하지 못해 터미널로 보이는 pane
    saved_chat_panes_awaiting_agent: HashSet<String>,
    /// 저장된 모드가 채팅인데 첫 확인이 끝나지 않은 pane. 터미널을 잠깐 보였다가 채팅으로 바꾸지 않도록 로딩 화면으로 덮는다
    saved_chat_panes_loading: HashSet<String>,
    probing_panes: HashSet<String>,
    active_provider: Option<ActivePaneProvider>,
    /// 확인하는 중에 연결 신호를 받은 pane. 그 확인이 연결하지 못하고 끝나면 한 번 더 확인한다
    reprobe_panes: HashSet<String>,
    focused_pane: Option<String>,
    focus_scope: Option<FocusHandle>,
    /// pane 좌표가 화면에 맞을 때까지, 포커스가 그대로일 때만 채팅으로 옮긴다.
    focus_before_pane_is_visible: Option<FocusHandle>,
    is_chat_focused: bool,
    /// 보이기가 바뀔 때마다 올린다. 그 전에 시작한 응답은 버린다
    generation: u64,
    is_toggle_pending: bool,
    /// 배치를 새로 읽은 뒤 열 pane(직접 고른 pane 또는 활성 pane)
    pending_toggle: Option<ToggleTarget>,
    terminal_pointer_generation: u64,
    should_restore_focus: bool,
    /// 다음 배치를 읽으면 활성 pane이 그대로여도 키보드가 그 pane을 따라가게 한다
    should_follow_active_pane: bool,
    /// 채팅 입력란에서 터미널로 넘길 멀티플렉서 prefix 키. 작업마다 한 번 읽는다
    terminal_prefixes: Vec<String>,
    /// 읽기에 실패했으면 세션이 보이는 다음 배치에서 다시 읽는다
    terminal_prefixes_status: TerminalPrefixesStatus,
    is_reading: bool,
    needs_fresh_read: bool,
    /// 확인이 끝난 pane을 열 때 쓰는 창. 작업 상세가 처음 그릴 때 정해진다
    window_handle: Option<gpui_kit::AnyWindowHandle>,
    _read: Option<Task<()>>,
    _poll_timer: Option<Task<()>>,
    /// 배치를 바꿀 수 있는 키나 탭 전환 뒤에 곧 다시 읽는 예약. 키를 잇달아 치면 마지막 키 뒤에 한 번만 읽는다
    _layout_refresh: Option<Task<()>>,
    _switch: Option<Task<()>>,
    _rename: Option<Task<()>>,
    _modes: Option<Task<()>>,
    _terminal_prefixes: Option<Task<()>>,
    _connection_signals: Option<Task<()>>,
    _window_activation: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PaneChatLayerEvent> for PaneChatLayer {}

impl PaneChatLayer {
    pub fn new(props: PaneChatLayerProps, cx: &mut Context<Self>) -> Self {
        let client = props.client.clone();
        let preferences = cx.new(|cx| PaneChatPreferences::new(client, cx));
        let observe_preferences = cx.observe(&preferences, |layer, _, cx| {
            layer.probe_agent_panes(cx);
            cx.notify();
        });
        let mut layer = Self {
            pane_headers: Default::default(),
            client: props.client,
            task_id: props.task_id,
            terminal_tab_id: props.terminal_tab_id,
            task_title: props.task_title,
            active_tab_label: None,
            translator: props.translator,
            preferences,
            is_visible: false,
            grid: None,
            layout: None,
            is_layout_failed: false,
            failed_terminal_pane: None,
            chat_panes: BTreeSet::new(),
            views: Vec::new(),
            modes_status: ModesStatus::Loading,
            decided_modes: HashMap::new(),
            saved_chat_panes_awaiting_agent: HashSet::new(),
            saved_chat_panes_loading: HashSet::new(),
            probing_panes: HashSet::new(),
            active_provider: None,
            reprobe_panes: HashSet::new(),
            focused_pane: None,
            focus_scope: props.focus_scope,
            focus_before_pane_is_visible: None,
            is_chat_focused: false,
            generation: 0,
            is_toggle_pending: false,
            pending_toggle: None,
            terminal_pointer_generation: 0,
            should_restore_focus: false,
            should_follow_active_pane: false,
            terminal_prefixes: Vec::new(),
            terminal_prefixes_status: TerminalPrefixesStatus::Loading,
            is_reading: false,
            needs_fresh_read: false,
            window_handle: None,
            _read: None,
            _poll_timer: None,
            _layout_refresh: None,
            _switch: None,
            _rename: None,
            _modes: None,
            _terminal_prefixes: None,
            _connection_signals: None,
            _window_activation: None,
            _subscriptions: vec![observe_preferences],
        };
        layer.load_modes(cx);
        layer.load_terminal_prefixes(cx);
        layer.listen_for_connection_signals(cx);
        layer
    }

    /// CLI가 새 대화 ID를 알리면(hook, 세션 기록 파일) 다음 배치 조회를 기다리지 않고 자동으로 열 pane을 신호마다 한 번 확인한다
    fn listen_for_connection_signals(&mut self, cx: &mut Context<Self>) {
        let Some(mut signals) = self.client.watch_connection(&self.task_id) else {
            return;
        };
        self._connection_signals = Some(cx.spawn(async move |this, cx| {
            while signals.next_signal().await.is_some() {
                let handled = this.update(cx, |layer, cx| layer.handle_connection_signal(cx));
                if handled.is_err() {
                    break;
                }
            }
        }));
    }

    fn handle_connection_signal(&mut self, cx: &mut Context<Self>) {
        if !self.is_visible {
            return;
        }
        if let Some(observation) = &mut self.active_provider {
            observation.checked_at = None;
        }
        let probing: Vec<String> = self.probing_panes.iter().cloned().collect();
        self.reprobe_panes.extend(probing);
        self.probe_agent_panes(cx);
    }

    pub fn task_id(&self) -> &str {
        &self.task_id
    }

    pub fn terminal_prefixes(&self) -> &[String] {
        &self.terminal_prefixes
    }

    pub fn terminal_tab_id(&self) -> Option<&str> {
        self.terminal_tab_id.as_deref()
    }

    /// 입력이 채팅 화면에 있는지. 터미널은 이때 포커스를 가져가지 않는다
    pub fn is_chat_focused(&self) -> bool {
        self.is_chat_focused
    }

    /// 탭 바가 지금 탭 이름을 바꿨을 때만 다시 그린다
    pub fn set_active_tab_label(&mut self, label: Option<String>, cx: &mut Context<Self>) {
        if self.active_tab_label != label {
            self.active_tab_label = label;
            cx.notify();
        }
    }

    pub fn layout(&self) -> Option<&PaneChatLayout> {
        self.layout.as_ref()
    }

    /// 채팅으로 보이는 pane의 화면. 숨겨진 채팅 화면은 `None`이다
    pub fn visible_chat(&self, pane_id: &str) -> Option<Entity<PaneChatView>> {
        self.chat_view(pane_id)
            .filter(|_| self.is_pane_chat_visible(pane_id))
    }

    /// 한 번이라도 연 채팅 화면(숨겨졌어도)
    pub fn chat_view(&self, pane_id: &str) -> Option<Entity<PaneChatView>> {
        self.views
            .iter()
            .find(|(id, _)| id == pane_id)
            .map(|(_, view)| view.clone())
    }

    pub fn is_pane_chat_visible(&self, pane_id: &str) -> bool {
        self.is_visible && self.chat_panes.contains(pane_id) && self.area_of(pane_id).is_some()
    }

    pub(super) fn active_chat_pane(&self) -> Option<&str> {
        let active_pane = self.layout.as_ref()?.active_pane_id.as_deref()?;
        self.is_pane_chat_visible(active_pane)
            .then_some(active_pane)
    }

    /// 채팅 pane(또는 채팅으로 열 pane)의 자리를 아직 잡지 못한 동안 터미널 대신 보이는 연결 화면.
    /// 배치를 다시 읽는 동안과, 터미널 크기가 바뀐 뒤 배치를 다시 읽기 전까지가 그렇다
    pub fn is_loading_shown(&self) -> bool {
        if !self.is_visible || self.is_layout_failed {
            return false;
        }
        let mut waiting_panes = self.chat_panes.iter().chain(&self.saved_chat_panes_loading);
        let Some(layout) = self.layout.as_ref() else {
            return waiting_panes.next().is_some();
        };
        waiting_panes.any(|pane_id| {
            let is_in_layout = layout.panes.iter().any(|pane| &pane.id == pane_id);
            is_in_layout && self.area_of(pane_id).is_none()
        })
    }

    /// 채팅으로 저장된 pane이 첫 확인을 기다리는 동안 터미널 대신 보이는 로딩 화면
    pub fn is_pane_loading_shown(&self, pane_id: &str) -> bool {
        self.is_visible
            && self.layout.is_some()
            && self.saved_chat_panes_loading.contains(pane_id)
            && !self.chat_panes.contains(pane_id)
    }

    /// 아래쪽 안내(배치를 읽지 못함·터미널로 돌아가지 못함)
    pub fn alert_message_key(&self) -> Option<&'static str> {
        if !self.is_visible {
            return None;
        }
        if self.failed_terminal_pane.is_some() {
            return Some("returnError");
        }
        self.is_layout_failed.then_some("readError")
    }

    /// 전환 버튼이 붙은 pane(활성 pane이 채팅이 아닐 때)
    pub fn toggle_pane(&self) -> Option<&str> {
        let layout = self.layout.as_ref().filter(|_| self.is_visible)?;
        let active = layout.active_pane_id.as_deref()?;
        let is_placed = self.area_of(active).is_some();
        (is_placed && !self.chat_panes.contains(active)).then_some(active)
    }

    pub fn area_of(&self, pane_id: &str) -> Option<PaneArea> {
        let pane = self
            .layout
            .as_ref()
            .and_then(|layout| layout.panes.iter().find(|pane| pane.id == pane_id));
        pane_area(pane, self.projected_grid())
    }

    fn projected_grid(&self) -> Option<TerminalChatGrid> {
        let mut grid = self.grid?;
        let row_height =
            self.pane_headers
                .projected_row_height(grid.height, grid.rows, grid.header_height);
        grid.height = row_height * grid.rows as f32;
        Some(grid)
    }

    /// 작업 상세가 그릴 때마다 터미널이 보이는지와 칸 영역을 알린다
    pub fn set_visibility(
        &mut self,
        is_visible: bool,
        grid: Option<TerminalChatGrid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.window_handle = Some(window.window_handle());
        if self._window_activation.is_none() {
            self._window_activation =
                Some(cx.observe_window_activation(window, |layer, window, cx| {
                    if layer.is_visible && window.is_window_active() {
                        layer.load_layout(true, window, cx);
                    } else {
                        layer._poll_timer = None;
                    }
                }));
        }
        if self.grid != grid {
            let cells =
                |grid: &Option<TerminalChatGrid>| grid.map(|grid| (grid.columns, grid.rows));
            let is_resized = cells(&self.grid) != cells(&grid);
            self.grid = grid;
            self.sync_children(window, cx);
            // 칸 수가 바뀌면 tmux도 pane을 다시 나누므로, 다음 주기를 기다리지 않고 새 배치를 읽는다
            if is_resized && self.is_visible && is_visible {
                self.load_layout(true, window, cx);
            }
        }
        if self.is_visible != is_visible {
            self.is_visible = is_visible;
            self.restart(window, cx);
        }
    }

    /// 보이기가 바뀌면 진행 중인 읽기와 전환을 버리고 새 세대로 시작한다
    fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generation += 1;
        self.active_provider = None;
        self.failed_terminal_pane = None;
        self._read = None;
        self._poll_timer = None;
        self._layout_refresh = None;
        self.is_reading = false;
        self.needs_fresh_read = false;
        self.pending_toggle = None;
        self.is_toggle_pending = false;
        self.should_follow_active_pane = false;
        self.focus_before_pane_is_visible = None;
        self.should_restore_focus = self.is_visible && window.is_window_active();
        let has_focused_chat = self
            .focused_pane
            .as_ref()
            .is_some_and(|pane| self.chat_panes.contains(pane));
        if self.is_visible {
            self.is_chat_focused = self.is_chat_focused || has_focused_chat;
            self.load_layout(false, window, cx);
        } else {
            // 마지막 배치는 남겨 두어, 다시 보일 때 연결 화면 없이 채팅을 바로 보이고 뒤에서 새 배치로 맞춘다
            self.is_chat_focused = false;
        }
        self.sync_children(window, cx);
        cx.notify();
    }

    fn load_modes(&mut self, cx: &mut Context<Self>) {
        let request = self.client.get_modes(&self.task_id, cx);
        self._modes = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |layer, cx| {
                match result {
                    Ok(saved) => layer.restore_modes(saved),
                    Err(_) => layer.modes_status = ModesStatus::Failed,
                }
                layer.probe_agent_panes(cx);
                cx.notify();
            });
        }));
    }

    /// 읽지 못하면 prefix 없이 둔다. 채팅 입력란의 키는 모두 채팅에 남는다
    fn load_terminal_prefixes(&mut self, cx: &mut Context<Self>) {
        self.terminal_prefixes_status = TerminalPrefixesStatus::Loading;
        let request = self.client.get_terminal_prefixes(&self.task_id, cx);
        self._terminal_prefixes = Some(cx.spawn(async move |this, cx| {
            let Ok(prefixes) = request.await else {
                let _ = this.update(cx, |layer, _| {
                    layer.terminal_prefixes_status = TerminalPrefixesStatus::Failed;
                });
                return;
            };
            let _ = this.update(cx, |layer, cx| {
                layer.terminal_prefixes_status = TerminalPrefixesStatus::Loaded;
                for (_, view) in &layer.views {
                    view.update(cx, |view, cx| {
                        view.set_terminal_prefixes(prefixes.clone(), cx)
                    });
                }
                layer.terminal_prefixes = prefixes;
            });
        }));
    }

    /// 조회가 끝나기 전에 사용자가 먼저 바꾼 pane은 저장된 값으로 덮지 않는다
    fn restore_modes(&mut self, saved: std::collections::BTreeMap<String, bool>) {
        for (pane_id, is_chat) in saved {
            if self.decided_modes.contains_key(&pane_id) {
                continue;
            }
            self.decided_modes.insert(pane_id.clone(), is_chat);
            if is_chat {
                self.saved_chat_panes_loading.insert(pane_id.clone());
                self.saved_chat_panes_awaiting_agent.insert(pane_id);
            }
        }
        self.modes_status = ModesStatus::Loaded;
    }

    /// 저장 실패는 화면 동작을 막지 않는다. 지금 화면에는 반영되고 다음에 열 때만 복원되지 않는다
    fn save_mode(&mut self, pane_id: &str, is_chat: bool, cx: &mut Context<Self>) {
        self.decided_modes.insert(pane_id.to_string(), is_chat);
        self.client
            .set_mode(&self.task_id, pane_id, is_chat, cx)
            .detach();
    }

    /// pane 배치를 읽는다. 이미 읽는 중이면 그 뒤에 한 번 더 읽어(`is_fresh`) 방금 바뀐 포커스를 놓치지 않는다
    fn load_layout(&mut self, is_fresh: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_reading {
            self.needs_fresh_read |= is_fresh;
            return;
        }
        self._poll_timer = None;
        self.is_reading = true;
        mark_screen_phase(PERF_SCREEN, "layout_start");
        let generation = self.generation;
        let request = self
            .client
            .get_layout(&self.task_id, self.terminal_tab_id.as_deref(), cx);
        self._read = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |layer, window, cx| {
                layer.finish_layout(generation, result.ok(), window, cx)
            });
        }));
    }

    fn finish_layout(
        &mut self,
        generation: u64,
        layout: Option<PaneChatLayout>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation || !self.is_visible {
            return;
        }
        let shown_before = self.layout_shown_fields();
        self.is_reading = false;
        mark_screen_phase(PERF_SCREEN, "layout_done");
        match layout {
            Some(layout) => self.apply_layout(layout, window, cx),
            // 이전 좌표로 다른 pane을 덮지 않도록 조회 실패 시 원래 터미널을 보여 준다
            None => {
                if self.pending_toggle.is_some() {
                    self.is_toggle_pending = false;
                    if let Some(ToggleTarget::Active { pane_at_shortcut }) =
                        &mut self.pending_toggle
                    {
                        self.pending_toggle = pane_at_shortcut.take().map(ToggleTarget::Pane);
                    }
                }
                self.layout = None;
                self.is_layout_failed = true;
                self.is_chat_focused = false;
            }
        }
        if self.layout != shown_before.0 {
            let spans = self
                .layout
                .iter()
                .flat_map(|layout| &layout.panes)
                .filter_map(|pane| match pane.bounds {
                    None => Some((0..usize::MAX, 0..usize::MAX)),
                    Some(b) if b.top >= 0 && b.left >= 0 && b.width > 0 && b.height > 0 => Some((
                        b.top as usize..b.top.saturating_add(b.height) as usize,
                        b.left as usize..b.left.saturating_add(b.width) as usize,
                    )),
                    _ => None,
                })
                .collect();
            let headers = PaneHeaders::new(spans);
            if self.pane_headers != headers {
                self.pane_headers = headers;
                cx.emit(PaneChatLayerEvent::PaneHeadersChanged);
            }
        }
        if std::mem::take(&mut self.needs_fresh_read) {
            self.load_layout(false, window, cx);
        } else {
            self.complete_pending_toggle(window, cx);
            self.schedule_layout_poll(window, cx);
            cx.emit(PaneChatLayerEvent::LayoutRead);
        }
        self.sync_children(window, cx);
        self.probe_agent_panes(cx);
        // 배치가 그대로인 주기 조회까지 알리면 작업 상세와 창 전체가 1초마다 다시 그려진다. 포커스 복원, 전환 완료,
        // 확인 결과, 자식 화면은 각자 알린다
        if self.layout_shown_fields() != shown_before {
            cx.notify();
        }
    }

    /// 배치 조회가 끝날 때 바뀌어 화면에 드러날 수 있는 값(덮개 위치·전환 버튼, 안내, 포커스)
    fn layout_shown_fields(&self) -> (Option<PaneChatLayout>, bool, bool, Option<String>) {
        (
            self.layout.clone(),
            self.is_layout_failed,
            self.is_chat_focused,
            self.focused_pane.clone(),
        )
    }

    fn apply_layout(
        &mut self,
        layout: PaneChatLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_layout_failed = false;
        self.saved_chat_panes_loading
            .retain(|loading| layout.panes.iter().any(|pane| &pane.id == loading));
        // 배치를 읽었으면 세션이 있으므로, 세션이 생기기 전에 실패한 prefix 읽기를 다시 한다
        if self.terminal_prefixes_status == TerminalPrefixesStatus::Failed {
            self.load_terminal_prefixes(cx);
        }
        if self
            .failed_terminal_pane
            .as_ref()
            .is_some_and(|failed| !layout.panes.iter().any(|pane| &pane.id == failed))
        {
            self.failed_terminal_pane = None;
        }
        let has_focused_pane = self
            .focused_pane
            .as_ref()
            .is_none_or(|focused| layout.panes.iter().any(|pane| &pane.id == focused));
        // 사라지는 채팅이 실제로 키보드를 쥐고 있었을 때만 다른 pane에 포커스를 준다.
        let lost_chat_focus = !has_focused_pane && self.is_keyboard_in_focused_chat(window, cx);
        let previous_active_pane = self
            .layout
            .as_ref()
            .map(|shown| shown.active_pane_id.clone());
        let has_active_pane_changed =
            previous_active_pane.is_some_and(|previous| previous != layout.active_pane_id);
        if !has_focused_pane {
            self.focused_pane = None;
            self.focus_before_pane_is_visible = None;
            self.is_chat_focused = false;
        }
        let should_restore_focus =
            std::mem::take(&mut self.should_restore_focus) || lost_chat_focus;
        let restore = should_restore_focus
            .then(|| {
                self.focused_pane
                    .clone()
                    .or_else(|| layout.active_pane_id.clone())
            })
            .flatten()
            .filter(|pane| {
                self.chat_panes.contains(pane) && layout.panes.iter().any(|entry| &entry.id == pane)
            });
        self.layout = Some(layout);
        if let Some(pane) = restore {
            self.sync_children(window, cx);
            self.restore_pane_focus(&pane, window, cx);
        } else if lost_chat_focus {
            cx.emit(PaneChatLayerEvent::ReturnToTerminal);
        }
        if std::mem::take(&mut self.should_follow_active_pane) || has_active_pane_changed {
            cx.emit(PaneChatLayerEvent::ActivePaneChanged);
        }
    }

    fn is_keyboard_in_focused_chat(&self, window: &Window, cx: &App) -> bool {
        self.focused_pane
            .as_deref()
            .and_then(|pane| self.chat_view(pane))
            .is_some_and(|view| {
                let view = view.read(cx);
                view.focus_handle.is_focused(window)
                    || view.focus_handle.contains_focused(window, cx)
                    || view.is_input_focused(window, cx)
            })
    }

    /// 키보드가 터미널이나 채팅에 있을 때만 활성 pane을 따라간다. 채팅 pane이면 그 입력란으로, 아니면 터미널로 간다
    pub fn follow_active_pane(
        &mut self,
        is_terminal_focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_chat_focused = self.is_keyboard_in_focused_chat(window, cx);
        if !is_terminal_focused && !is_chat_focused {
            return;
        }
        if let Some(pane) = self.active_chat_pane().map(str::to_owned) {
            self.focus_pane(&pane, window, cx);
            return;
        }
        self.focused_pane = None;
        self.focus_before_pane_is_visible = None;
        self.is_chat_focused = false;
        if is_chat_focused {
            cx.emit(PaneChatLayerEvent::ReturnToTerminal);
        }
        cx.notify();
    }

    /// 채팅에서 넘긴 prefix 뒤의 키 하나가 터미널로 갔다. 배치를 새로 읽어 활성 pane이 채팅이면 입력란으로 돌아온다
    pub fn follow_active_pane_after_prefix(&mut self, cx: &mut Context<Self>) {
        let Some(window_handle) = self.window_handle.filter(|_| self.is_visible) else {
            return;
        };
        self.should_follow_active_pane = true;
        cx.spawn(async move |this, cx| {
            let _ = cx.update_window(window_handle, |_, window, cx| {
                this.update(cx, |layer, cx| layer.load_layout(true, window, cx))
            });
        })
        .detach();
    }

    /// 터미널에서 배치를 바꿀 수 있는 키를 쳤거나 탭을 옮겼다. 1초 주기를 기다리지 않고 `delay` 뒤에 배치를 다시 읽는다.
    /// 늦게 받은 배치는 pane 머리줄 수를 바꿔 터미널 크기를 한 번 더 바꾸므로, 화면이 두 번 흔들리지 않게 바로 맞춘다
    pub fn refresh_layout_soon(&mut self, delay: std::time::Duration, cx: &mut Context<Self>) {
        let Some(window_handle) = self.window_handle.filter(|_| self.is_visible) else {
            return;
        };
        self._layout_refresh = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = cx.update_window(window_handle, |_, window, cx| {
                this.update(cx, |layer, cx| layer.load_layout(true, window, cx))
            });
        }));
    }

    fn schedule_layout_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_visible || !window.is_window_active() {
            return;
        }
        let generation = self.generation;
        self._poll_timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LAYOUT_POLL_INTERVAL).await;
            let _ = this.update_in(cx, |layer, window, cx| {
                if layer.generation == generation {
                    layer.load_layout(false, window, cx);
                }
            });
        }));
    }

    /// 단축키(`Mod+Shift+J`)·전환 버튼. 포커스가 채팅에 있으면 그 pane을 터미널로 돌리고, 아니면 배치를 새로 읽어 활성 pane(또는 누른 버튼의 pane)을 채팅으로 연다
    pub fn toggle(
        &mut self,
        requested_pane: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_visible || self.is_toggle_pending {
            return;
        }
        self.failed_terminal_pane = None;
        let focused_chat = self.focused_pane.clone().filter(|focused| {
            self.chat_panes.contains(focused)
                && self
                    .layout
                    .as_ref()
                    .is_some_and(|layout| layout.panes.iter().any(|pane| &pane.id == focused))
        });
        if let (None, Some(focused)) = (&requested_pane, focused_chat) {
            self.close_pane(focused, window, cx);
            return;
        }
        self.is_toggle_pending = true;
        self.pending_toggle = Some(match requested_pane {
            Some(id) => ToggleTarget::Pane(id),
            None => ToggleTarget::Active {
                pane_at_shortcut: self
                    .layout
                    .as_ref()
                    .and_then(|layout| layout.active_pane_id.clone()),
            },
        });
        self.load_layout(true, window, cx);
    }

    fn complete_pending_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = self.layout.as_ref() else {
            return;
        };
        let Some(requested) = self.pending_toggle.take() else {
            return;
        };
        self.is_toggle_pending = false;
        let pane = match requested {
            ToggleTarget::Active { .. } => layout.active_pane_id.clone(),
            ToggleTarget::Pane(id) => Some(id),
            ToggleTarget::StillActive(id) => {
                Some(id).filter(|id| Some(id) == layout.active_pane_id.as_ref())
            }
        };
        let Some(pane) = pane.filter(|id| layout.panes.iter().any(|entry| &entry.id == id)) else {
            return;
        };
        let generation = self.generation;
        self.is_toggle_pending = true;
        let active_before = layout.active_pane_id.clone();
        let pointer_before = self.terminal_pointer_generation;
        // 에이전트 확인과 함께 대화 읽기를 시작한다. 확인되면 채팅을 바로 열고, 이 읽기를 그 화면의 첫 읽기로 넘긴다
        let check = self.client.get_agent_provider(&self.task_id, &pane, cx);
        let mut first_read = Some(self.client.get_snapshot(&self.task_id, Some(&pane), cx));
        self._switch = Some(cx.spawn_in(window, async move |this, cx| {
            let provider = check.await.ok().flatten();
            let _ = this.update_in(cx, |layer, window, cx| {
                if generation != layer.generation {
                    return;
                }
                layer.is_toggle_pending = false;
                let Some(provider) = provider else {
                    return;
                };
                let clicked = pointer_before != layer.terminal_pointer_generation;
                if clicked && layer.is_reading {
                    // 포인터 입력 뒤 시작한 배치 조회가 끝나야 선택된 pane을 알 수 있다.
                    layer.pending_toggle = Some(ToggleTarget::StillActive(pane));
                    layer.is_toggle_pending = true;
                    return;
                }
                if let Some(layout) = &layer.layout {
                    let active = &layout.active_pane_id;
                    let selection_matches = if clicked {
                        active.as_ref() == Some(&pane)
                    } else {
                        active == &active_before
                    };
                    if selection_matches && layout.panes.iter().any(|entry| entry.id == pane) {
                        layer.open_selected_chat(pane, provider, first_read.take(), window, cx);
                    }
                }
            });
        }));
    }

    fn open_selected_chat(
        &mut self,
        pane: String,
        provider: AiSessionProvider,
        first_read: Option<Task<PaneChatResult<PaneChatSnapshot>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saved_chat_panes_awaiting_agent.remove(&pane);
        self.saved_chat_panes_loading.remove(&pane);
        self.open_pane(&pane, None, first_read, Some(provider), window, cx);
        self.save_mode(&pane, true, cx);
        self.chat_panes.insert(pane.clone());
        self.sync_children(window, cx);
        self.focus_pane(&pane, window, cx);
    }

    /// 활성 pane과 그 pane에 붙은 이름. 배치를 읽기 전이면 `None`이다
    pub fn active_pane_name(&self) -> Option<(String, Option<String>)> {
        let layout = self.layout.as_ref()?;
        let active = layout.active_pane_id.as_deref()?;
        let pane = layout.panes.iter().find(|pane| pane.id == active)?;
        Some((pane.id.clone(), pane.title.clone()))
    }

    /// 활성 pane의 멀티플렉서 이름을 바꾸고 배치를 다시 읽어 머리글에 반영한다. 실패하면 알린다
    pub fn rename_active_pane(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((pane_id, _)) = self.active_pane_name() else {
            return;
        };
        let request = self.client.rename_pane(&self.task_id, &pane_id, &name, cx);
        self._rename = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |layer, window, cx| match result {
                Ok(true) => layer.load_layout(true, window, cx),
                Ok(false) => {}
                Err(error) => {
                    let message = layer
                        .translator
                        .translate_with("paneChat.renameFailed", &[("reason", &error.message)]);
                    show_alert(&message, window, cx);
                }
            });
        }));
    }

    /// 채팅 pane을 터미널로 돌린다. 런타임의 활성 pane을 그 pane으로 되돌린 뒤에만 채팅을 걷고, 실패하면 채팅을 둔 채 알린다
    pub fn close_pane(&mut self, pane_id: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_visible || self.is_toggle_pending {
            return;
        }
        let generation = self.generation;
        self.is_toggle_pending = true;
        self.pending_toggle = None;
        self.failed_terminal_pane = None;
        let request = self.client.focus_terminal(&self.task_id, &pane_id, cx);
        self._switch = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            let _ = this.update_in(cx, |layer, window, cx| {
                layer.finish_close(generation, pane_id, matches!(result, Ok(true)), window, cx)
            });
        }));
        cx.notify();
    }

    fn finish_close(
        &mut self,
        generation: u64,
        pane_id: String,
        is_returned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_visible || self.generation != generation {
            return;
        }
        self.is_toggle_pending = false;
        if !is_returned {
            if self.chat_panes.contains(&pane_id) {
                self.focus_pane(&pane_id, window, cx);
            }
            self.failed_terminal_pane = Some(pane_id);
            cx.notify();
            return;
        }
        if self.chat_panes.remove(&pane_id) {
            self.save_mode(&pane_id, false, cx);
        }
        self.focused_pane = None;
        self.focus_before_pane_is_visible = None;
        self.is_chat_focused = false;
        self.sync_children(window, cx);
        self.load_layout(true, window, cx);
        cx.emit(PaneChatLayerEvent::ReturnToTerminal);
        cx.notify();
    }

    /// 채팅 pane에 입력을 옮긴다. 입력창을 쓸 수 있으면 입력창, 아니면 채팅 화면 자체다
    fn focus_pane(&mut self, pane_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.focused_pane = Some(pane_id.to_string());
        self.is_chat_focused = true;
        if let Some(view) = self.visible_chat(pane_id) {
            self.focus_before_pane_is_visible = None;
            view.update(cx, |view, cx| view.focus_input(window, cx));
        } else {
            self.focus_before_pane_is_visible = window.focused(cx);
        }
        cx.notify();
    }

    fn restore_pane_focus(&mut self, pane_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let may_take_focus = self
            .focus_scope
            .as_ref()
            .is_none_or(|scope| scope.is_focused(window) || scope.contains_focused(window, cx));
        if may_take_focus {
            self.focus_pane(pane_id, window, cx);
        } else {
            // 목록이 입력을 쥐고 있으면 다음에 상세로 들어올 때의 대상만 기억한다.
            self.focused_pane = Some(pane_id.to_string());
            self.is_chat_focused = true;
        }
    }

    /// 작업 상세가 터미널 대신 채팅에 입력을 줄 때
    pub fn focus_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pane = self
            .focused_pane
            .as_deref()
            .or_else(|| self.active_chat_pane())
            .map(str::to_owned);
        if let Some(pane) = pane {
            self.focus_pane(&pane, window, cx);
        }
    }

    /// 터미널을 누르면 입력이 터미널로 가고 배치를 다시 읽는다
    pub fn handle_terminal_pointer_down(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal_pointer_generation += 1;
        self.focused_pane = None;
        self.focus_before_pane_is_visible = None;
        self.is_chat_focused = false;
        if self.is_visible {
            self.load_layout(self.is_toggle_pending, window, cx);
        }
    }

    fn handle_chat_pointer_down(&mut self, pane_id: &str, cx: &mut Context<Self>) {
        self.focused_pane = Some(pane_id.to_string());
        self.is_chat_focused = true;
        cx.notify();
    }

    /// `initial_snapshot`은 자동으로 열기 전에 방금 확인한 그 pane의 상태다. 화면은 그것으로 첫 화면을 그린다.
    /// `first_read`가 있으면 화면은 새로 읽지 않고 그 결과를 첫 읽기로 쓴다
    fn open_pane(
        &mut self,
        pane_id: &str,
        initial_snapshot: Option<PaneChatSnapshot>,
        first_read: Option<Task<PaneChatResult<PaneChatSnapshot>>>,
        initial_provider: Option<AiSessionProvider>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.views.iter().any(|(id, _)| id == pane_id) {
            return;
        }
        let props = PaneChatViewProps {
            client: self.client.clone(),
            task_id: self.task_id.clone(),
            pane_id: Some(pane_id.to_string()),
            task_title: self.task_title.clone(),
            translator: self.translator,
            preferences: self.preferences.clone(),
            initial_snapshot,
            initial_provider,
            first_read,
        };
        let view = cx.new(|cx| PaneChatView::new(props, window, cx));
        let terminal_prefixes = self.terminal_prefixes.clone();
        view.update(cx, |view, cx| {
            view.set_terminal_prefixes(terminal_prefixes, cx)
        });
        let owner = pane_id.to_string();
        self._subscriptions.push(cx.subscribe_in(
            &view,
            window,
            move |layer, _, event, window, cx| match event {
                PaneChatViewEvent::OpenTerminal => layer.close_pane(owner.clone(), window, cx),
                PaneChatViewEvent::OpenHistory => cx.emit(PaneChatLayerEvent::OpenHistory),
            },
        ));
        self.views.push((pane_id.to_string(), view));
    }

    /// 열린 채팅 화면마다 보이는지 알린다. 숨겨진 화면은 읽기를 멈춘다
    fn sync_children(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visibility: Vec<(Entity<PaneChatView>, bool)> = self
            .views
            .iter()
            .map(|(pane_id, view)| (view.clone(), self.is_pane_chat_visible(pane_id)))
            .collect();
        for (view, is_visible) in visibility {
            view.update(cx, |view, cx| view.set_visible(is_visible, window, cx));
        }
        if self
            .focused_pane
            .as_ref()
            .is_some_and(|pane| self.is_pane_chat_visible(pane))
            && self
                .focus_before_pane_is_visible
                .take()
                .is_some_and(|focus| focus.is_focused(window))
        {
            self.focus_chat(window, cx);
        }
    }
}

/// 자동으로 채팅을 열지 정하는 확인
impl PaneChatLayer {
    /// 저장된 채팅 모드나 기본 채팅 모드로 열 pane을, 그 pane의 CLI와 대화를 연결할 수 있는지 확인한 뒤 연다.
    /// 기본 채팅 모드는 저장된 기록을 읽은 뒤에만 적용해 사용자가 터미널로 둔 pane을 다시 열지 않는다
    fn probe_agent_panes(&mut self, cx: &mut Context<Self>) {
        let Some(layout) = self.layout.clone().filter(|_| self.is_visible) else {
            return;
        };
        let preferences = self.preferences.read(cx);
        let (is_loaded, is_default_enabled) =
            (preferences.is_loaded, preferences.is_default_enabled);
        let active = layout.active_pane_id.clone();
        let is_left_to_default = is_loaded
            && self.modes_status == ModesStatus::Loaded
            && active
                .as_ref()
                .is_some_and(|pane| !self.decided_modes.contains_key(pane));
        if let (true, false, Some(pane)) = (is_left_to_default, is_default_enabled, active.as_ref())
        {
            self.decided_modes.insert(pane.clone(), false);
        }
        let default_chat_pane = active
            .clone()
            .filter(|_| is_left_to_default && is_default_enabled);
        for pane in &layout.panes {
            let is_awaiting = Some(&pane.id) == default_chat_pane.as_ref()
                || self.saved_chat_panes_awaiting_agent.contains(&pane.id);
            let needs_header = is_loaded
                && self.modes_status == ModesStatus::Loaded
                && active.as_ref() == Some(&pane.id)
                && pane.provider.is_none()
                && !self.chat_panes.contains(&pane.id)
                && !self.active_provider.as_ref().is_some_and(|probe| {
                    probe.pane_id == pane.id
                        && probe
                            .checked_at
                            .is_some_and(|at| at.elapsed() < ACTIVE_PROVIDER_INTERVAL)
                });
            if (is_awaiting || needs_header) && self.probing_panes.insert(pane.id.clone()) {
                self.probe_pane(pane.id.clone(), active.clone(), is_awaiting, cx);
            }
        }
    }

    /// CLI가 실행 중이고, 대화를 보낼 수 있거나 Codex가 "대화 ID 표시"를 기다리면 열 수 있다. CLI가 없는 pane이 많아 값싼 확인부터 한다
    fn probe_pane(
        &mut self,
        pane_id: String,
        active: Option<String>,
        should_open: bool,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let client = self.client.clone();
        let task_id = self.task_id.clone();
        mark_screen_phase(PERF_SCREEN, "probe_start");
        let provider = client.get_agent_provider(&task_id, &pane_id, cx);
        cx.spawn(async move |this, cx| {
            let provider = provider.await.ok().flatten();
            let confirmed = match provider {
                Some(_) if should_open => {
                    let snapshot =
                        cx.update(|cx| client.get_snapshot(&task_id, Some(&pane_id), cx));
                    snapshot.await.ok().filter(|snapshot| {
                        snapshot.can_send
                            || snapshot.transcript.reason.as_deref()
                                == Some(CODEX_UNCONFIRMED_REASON)
                    })
                }
                _ => None,
            };
            mark_screen_phase(PERF_SCREEN, "probe_done");
            let is_ready = confirmed.is_some();
            let window_handle = this
                .update(cx, |layer, cx| {
                    layer.probing_panes.remove(&pane_id);
                    // 열 수 없다고 확인되면 로딩 화면을 걷고 터미널을 보인다. 열 수 있으면 채팅을 연 뒤에 걷는다
                    if !is_ready && layer.saved_chat_panes_loading.remove(&pane_id) {
                        cx.notify();
                    }
                    if layer.generation != generation {
                        return None;
                    }
                    if layer
                        .layout
                        .as_ref()
                        .and_then(|l| l.active_pane_id.as_ref())
                        == Some(&pane_id)
                    {
                        let previous = layer.active_provider.replace(ActivePaneProvider {
                            pane_id: pane_id.clone(),
                            provider,
                            checked_at: Some(Instant::now()),
                        });
                        if previous
                            .filter(|probe| probe.pane_id == pane_id)
                            .and_then(|probe| probe.provider)
                            != provider
                        {
                            cx.notify();
                        }
                    }
                    // 확인하는 사이 온 신호는 이 확인이 보지 못했을 수 있다. 연결하지 못했으면 그 신호 몫으로 한 번 더 확인한다
                    if layer.reprobe_panes.remove(&pane_id) && !is_ready {
                        if let Some(observation) = &mut layer.active_provider {
                            observation.checked_at = None;
                        }
                        layer.probe_agent_panes(cx);
                    }
                    layer.window_handle
                })
                .ok()
                .flatten();
            let (Some(window_handle), Some(snapshot)) = (window_handle, confirmed) else {
                return;
            };
            let _ = cx.update_window(window_handle, |_, window, cx| {
                this.update(cx, |layer, cx| {
                    if layer.generation == generation && layer.is_visible {
                        layer.open_confirmed_pane(pane_id, active, snapshot, window, cx);
                        cx.notify();
                    }
                })
            });
        })
        .detach();
    }

    /// 확인을 기다리는 사이 사용자가 직접 바꿨거나 기본 채팅 모드를 껐으면 그 선택을 따른다
    fn open_confirmed_pane(
        &mut self,
        pane_id: String,
        active: Option<String>,
        snapshot: PaneChatSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_saved_chat_pane = self.saved_chat_panes_awaiting_agent.remove(&pane_id);
        self.saved_chat_panes_loading.remove(&pane_id);
        if !is_saved_chat_pane && self.decided_modes.contains_key(&pane_id) {
            return;
        }
        if !is_saved_chat_pane {
            self.save_mode(&pane_id, true, cx);
        }
        // 방금 확인한 상태를 첫 화면과 첫 읽기로 함께 써 같은 pane을 바로 다시 읽지 않는다
        let first_read = Task::ready(Ok(snapshot.clone()));
        self.open_pane(&pane_id, Some(snapshot), Some(first_read), None, window, cx);
        self.chat_panes.insert(pane_id.clone());
        self.sync_children(window, cx);
        // 채팅이 덮는 pane이 지금 쓰는 pane이면 입력도 채팅으로 옮겨야, 가려진 터미널에 글자가 들어가지 않는다
        if Some(&pane_id) == active.as_ref() && self.focused_pane.is_none() {
            self.restore_pane_focus(&pane_id, window, cx);
        }
    }
}

impl PaneChatLayer {
    fn render_loading(&self, theme: &ThemeTokens, is_animated: bool) -> AnyElement {
        let title = self
            .task_title
            .clone()
            .unwrap_or_else(|| self.translator.translate("paneChat.toggle"));
        div()
            .id("pane-chat-loading")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .bg(theme.background.page)
            .occlude()
            .child(
                div()
                    .flex()
                    .min_h(px(56.0))
                    .items_center()
                    .gap(spacing(2.0))
                    .border_b_1()
                    .border_color(theme.border.default)
                    .px(spacing(4.0))
                    .text_scale(text_scale::SM)
                    .text_color(theme.text.primary)
                    .child(super::super::icons::detail_icon(
                        super::super::icons::DetailIcon::Chatting,
                        theme.text.primary,
                        px(18.0),
                    ))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_center()
                    .px(spacing(4.0))
                    .py(spacing(6.0))
                    .child(div().w_full().max_w(px(768.0)).child(skeleton_conversation(
                        theme,
                        self.translator.translate("paneChat.loading"),
                        is_animated,
                    ))),
            )
            .into_any_element()
    }

    fn render_loading_message(&self, theme: &ThemeTokens) -> gpui_kit::Div {
        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .text_scale(text_scale::SM)
            .text_color(theme.text.secondary)
            .child(self.translator.translate("paneChat.loading"))
    }

    fn positioned(area: PaneArea) -> gpui_kit::Div {
        match area {
            PaneArea::Full => div().absolute().inset_0(),
            PaneArea::Cells {
                left,
                top,
                width,
                height,
            } => div().absolute().left(left).top(top).w(width).h(height),
        }
    }

    fn pane_frame(&self, pane: &PaneChatLayoutPane, is_chat: bool) -> Option<PaneArea> {
        let grid = self.projected_grid()?;
        let (left, top, width, height) = match pane_area(Some(pane), Some(grid))? {
            PaneArea::Full => (px(0.), px(0.), grid.width, grid.height),
            PaneArea::Cells {
                left,
                top,
                width,
                height,
            } => (left, top, width, height),
        };
        Some(PaneArea::Cells {
            left,
            top,
            width,
            height: if is_chat {
                height
            } else {
                pane_header_height(height, grid.header_height)
            },
        })
    }

    fn render_panes(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(layout) = self.layout.as_ref().filter(|_| self.is_visible) else {
            return Vec::new();
        };
        let selected = self
            .focused_pane
            .as_ref()
            .or(layout.active_pane_id.as_ref());
        layout
            .panes
            .iter()
            .enumerate()
            .filter_map(|(index, pane)| {
                let chat = self
                    .chat_view(&pane.id)
                    .filter(|_| self.chat_panes.contains(&pane.id));
                let is_loading = chat.is_none() && self.is_pane_loading_shown(&pane.id);
                let frame = self.pane_frame(pane, chat.is_some() || is_loading)?;
                let foreground = self
                    .active_provider
                    .as_ref()
                    .filter(|probe| {
                        probe.pane_id == pane.id && layout.active_pane_id.as_ref() == Some(&pane.id)
                    })
                    .and_then(|probe| probe.provider);
                let provider = pane
                    .provider
                    .or(foreground)
                    .or_else(|| chat.as_ref()?.read(cx).snapshot()?.provider);
                let default_title = provider
                    .map(|agent| agent.label().to_owned())
                    .unwrap_or_else(|| self.translator.translate("paneChat.shell"));
                let mode = self.translator.translate(if chat.is_some() {
                    "paneChat.terminalMode"
                } else {
                    "paneChat.chatMode"
                });
                let pick = pane.id.clone();
                let toggle = pane.id.clone();
                let header = render_pane_header(
                    PaneHeader {
                        id: &pane.id,
                        number: index + 1,
                        tab_label: self.active_tab_label.as_deref(),
                        name: pane.title.clone(),
                        title: default_title,
                        mode,
                        selected: selected == Some(&pane.id),
                        provider,
                        chat: chat.as_ref(),
                    },
                    theme,
                    cx,
                    cx.listener(move |layer, _, window, cx| {
                        if layer.is_pane_chat_visible(&pick) {
                            layer.failed_terminal_pane = None;
                            layer.focus_pane(&pick, window, cx);
                        } else {
                            layer.close_pane(pick.clone(), window, cx);
                        }
                    }),
                    cx.listener(move |layer, _, window, cx| {
                        if layer.is_pane_chat_visible(&toggle) {
                            layer.close_pane(toggle.clone(), window, cx);
                        } else {
                            layer.toggle(Some(toggle.clone()), window, cx);
                        }
                    }),
                );
                let panel = Self::positioned(frame).overflow_hidden();
                if let Some(chat) = chat {
                    let owner = pane.id.clone();
                    return Some(
                        panel
                            .id(gpui_kit::SharedString::from(format!(
                                "pane-chat-cover-{owner}"
                            )))
                            .flex()
                            .flex_col()
                            .min_h_0()
                            .min_w_0()
                            .bg(theme.background.page)
                            .occlude()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |layer, _, _, cx| {
                                    layer.handle_chat_pointer_down(&owner, cx)
                                }),
                            )
                            .child(header)
                            .child(chat)
                            .into_any_element(),
                    );
                }
                if is_loading {
                    return Some(
                        panel
                            .flex()
                            .flex_col()
                            .bg(theme.background.page)
                            .occlude()
                            .child(header)
                            .child(self.render_loading_message(theme))
                            .into_any_element(),
                    );
                }
                Some(panel.child(header).into_any_element())
            })
            .collect()
    }

    fn render_alert(&self, theme: &ThemeTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = self.alert_message_key()?;
        let retry = view_button(
            theme,
            "pane-chat-layer-retry",
            self.translator.translate("paneChat.retry"),
            false,
        )
        .on_click(cx.listener(|layer, _, window, cx| {
            if let Some(pane_id) = layer.failed_terminal_pane.clone() {
                layer.close_pane(pane_id, window, cx);
            } else {
                layer.load_layout(true, window, cx);
            }
        }));
        Some(
            div()
                .absolute()
                .bottom(spacing(3.0))
                .left(spacing(3.0))
                .right(spacing(3.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(spacing(2.0))
                .rounded(radius::LG)
                .border_1()
                .border_color(theme.border.default)
                .bg(theme.background.surface)
                .p(spacing(3.0))
                .text_scale(text_scale::XS)
                .text_color(theme.text.primary)
                .occlude()
                .child(self.translator.translate(&format!("paneChat.{key}")))
                .child(retry)
                .into_any_element(),
        )
    }
}

impl Render for PaneChatLayer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<ThemeTokens>();
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(
                self.is_loading_shown()
                    .then(|| self.render_loading(&theme, is_spinner_animated(cx))),
            )
            .children(self.render_panes(&theme, cx))
            .children(self.render_alert(&theme, cx))
    }
}
