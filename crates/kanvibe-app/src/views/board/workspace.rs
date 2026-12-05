//! 리스트의 상태 그룹과 선택을 관리한다. 넓은 창은 공통 작업 상세를 옆에 두고 좁은 창은 작업 화면을 연다.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AppContext, Context, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Rgba, ScrollAnchor, StatefulInteractiveElement, Styled, Window, div, px, rgb,
    svg,
};
use kanvibe_domain::board_sort::BoardSortPreference;
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_domain::shortcuts::key_event::{
    KeyPhase, KeyTransition, ModifierState, ShortcutKeyEvent,
};
use kanvibe_domain::shortcuts::workspace_focus::WorkspaceListFocusTracker;
use kanvibe_domain::task::{KanbanTask, TASK_STATUS_ORDER, TaskStatus};
use kanvibe_services::kanban::TasksByStatus;

use super::BoardView;
use super::board_model::{ProjectCatalog, column, root_priorities};
use super::column::{status_dot_color, status_label};
use super::header::{HeaderLabels, qa_button_layer, qa_text_layer};
use super::task_filters::{
    BoardSortContext, build_project_filter_set, is_on_desktops, matches_project_filter,
    pick_available_desktops, sort_tasks_for_board,
};
use crate::components::TailwindText;
use crate::routes::{AppRoute, LocalizedRoute};
use crate::text_collation::LocaleCollator;
use crate::theme::{ThemeMode, ThemeTokens, radius, spacing, text_scale};
use crate::views::{ScreenContext, task_detail::TaskDetailView};

pub(super) const LIST_SPLIT_WIDTH: f32 = 768.0;

const WORKSPACE_STATUS_ORDER: [TaskStatus; 5] = [
    TaskStatus::Progress,
    TaskStatus::Review,
    TaskStatus::Todo,
    TaskStatus::Pending,
    TaskStatus::Done,
];

fn workspace_rail_color(mode: ThemeMode, status: TaskStatus) -> Rgba {
    let (dark, light) = match status {
        TaskStatus::Todo => (0x9599a4, 0x626977),
        TaskStatus::Progress => (0xb99846, 0xb99846),
        TaskStatus::Pending => (0xdba777, 0x8b5826),
        TaskStatus::Review => (0x88a9ff, 0x365ab0),
        TaskStatus::Done => (0x72c7a7, 0x287258),
    };
    rgb(if mode == ThemeMode::Dark { dark } else { light })
}

/// 세션이 붙은 작업인지
pub(super) fn has_terminal_session(task: &KanbanTask) -> bool {
    task.session_type.is_some() && task.session_name.is_some()
}

/// 처음 고를 작업: 상태 순서대로 세션이 있는 첫 작업. 세션 없는 작업을 고르면 화면을 연 것만으로 세션이 생긴다
pub(super) fn initial_task_id(tasks: &TasksByStatus) -> Option<String> {
    WORKSPACE_STATUS_ORDER
        .into_iter()
        .flat_map(|status| column(tasks, status))
        .find(|task| has_terminal_session(task))
        .map(|task| task.id.clone())
}

/// 목록 거르기 조건
pub(super) struct WorkspaceListQuery<'a> {
    pub search: &'a str,
    pub statuses: &'a [TaskStatus],
    pub desktops: &'a [String],
    pub selected_project_ids: Option<&'a [String]>,
    pub sort_preference: &'a BoardSortPreference,
    pub collator: &'a LocaleCollator,
    pub selected_task_id: Option<&'a str>,
    /// 필터를 바꾼 사용자가 숨긴 선택. 필터 밖 선택을 맨 위에 붙이지 않는다
    pub hidden_selection_id: Option<&'a str>,
}

fn matches_search(task: &KanbanTask, query: &str, catalog: &ProjectCatalog) -> bool {
    if query.is_empty() {
        return true;
    }
    let project_name = task
        .project_id
        .as_ref()
        .and_then(|id| catalog.names.get(id))
        .cloned()
        .unwrap_or_default();
    let searchable = format!(
        "{} {} {}",
        task.title,
        task.branch_name.as_deref().unwrap_or_default(),
        project_name
    );
    searchable.to_lowercase().contains(query)
}

/// 왼쪽 목록에 늘어놓을 작업. 상태 순서 안에서 정렬 설정을 따르고, 필터 밖으로 밀린 선택은 맨 위에 둔다
pub(super) fn workspace_listed_tasks(
    tasks: &TasksByStatus,
    catalog: &ProjectCatalog,
    query: &WorkspaceListQuery,
) -> Vec<KanbanTask> {
    let normalized_search = query.search.trim().to_lowercase();
    let filter_set = build_project_filter_set(query.selected_project_ids, &catalog.projects);
    let roots = root_priorities(tasks, catalog);
    let context = BoardSortContext {
        root_priorities: &roots,
        project_names: &catalog.names,
        collator: query.collator,
    };
    let status_order = if query.statuses.is_empty() {
        &WORKSPACE_STATUS_ORDER[..]
    } else {
        query.statuses
    };
    let filtered: Vec<KanbanTask> = status_order
        .iter()
        .copied()
        .flat_map(|status| {
            let matching: Vec<KanbanTask> = column(tasks, status)
                .iter()
                .filter(|task| {
                    matches_project_filter(task, filter_set.as_ref())
                        && is_on_desktops(catalog.task_host(task), query.desktops)
                        && matches_search(task, &normalized_search, catalog)
                })
                .cloned()
                .collect();
            sort_tasks_for_board(&matching, query.sort_preference, &context)
        })
        .collect();
    let selected = query.selected_task_id.and_then(|selected_id| {
        TASK_STATUS_ORDER
            .into_iter()
            .flat_map(|status| column(tasks, status))
            .find(|task| task.id == selected_id)
    });
    match selected {
        Some(selected)
            if query.hidden_selection_id != Some(selected.id.as_str())
                && !filtered.iter().any(|task| task.id == selected.id) =>
        {
            std::iter::once(selected.clone()).chain(filtered).collect()
        }
        _ => filtered,
    }
}

/// ↑↓ 다음 선택. 경계에서 멈춘다
pub(super) fn next_workspace_selection(
    listed: &[KanbanTask],
    current: Option<&str>,
    is_up: bool,
) -> Option<String> {
    let index = current
        .and_then(|id| listed.iter().position(|task| task.id == id))
        .unwrap_or(0);
    let next = if is_up {
        index.saturating_sub(1)
    } else {
        (index + 1).min(listed.len().saturating_sub(1))
    };
    listed.get(next).map(|task| task.id.clone())
}

fn modifier_state(modifiers: gpui_kit::Modifiers) -> ModifierState {
    ModifierState {
        has_meta: modifiers.platform,
        has_ctrl: modifiers.control,
        has_alt: modifiers.alt,
        has_shift: modifiers.shift,
    }
}

/// 수식키 상태 변화를 브라우저 `keydown`·`keyup`처럼 키 하나씩의 누름·뗌으로 바꾼다. 각 입력의 수식키는 바뀐 뒤 상태다
fn modifier_transitions(
    previous: gpui_kit::Modifiers,
    current: gpui_kit::Modifiers,
) -> Vec<KeyTransition> {
    let keys = [
        ("Control", previous.control, current.control),
        ("Alt", previous.alt, current.alt),
        ("Meta", previous.platform, current.platform),
        ("Shift", previous.shift, current.shift),
    ];
    keys.into_iter()
        .filter(|(_, was_pressed, is_pressed)| was_pressed != is_pressed)
        .map(|(key, _, is_pressed)| KeyTransition {
            phase: if is_pressed {
                KeyPhase::Down
            } else {
                KeyPhase::Up
            },
            is_auto_repeat: false,
            is_composing: false,
            event: ShortcutKeyEvent {
                key: key.to_string(),
                modifiers: modifier_state(current),
            },
        })
        .collect()
}

/// 워크스페이스 화면 상태
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct WorkspaceState {
    pub selected_task_id: Option<String>,
    requested_terminal_task: Option<String>,
    pub hidden_selection_id: Option<String>,
    pub rail_folded: bool,
    follow_current_task: bool,
    reveal_current_task: bool,
    last_followed_row: Option<usize>,
    /// 보드에 없는 고른 작업을 따로 읽기 시작한 ID. 보드를 다시 받기 전까지 같은 작업을 또 읽지 않는다
    pub outside_task_lookup_id: Option<String>,
}

/// 왼쪽 목록을 정하는 입력. 보드·필터는 판 번호로, 나머지는 값으로 비교한다
#[derive(PartialEq)]
pub(super) struct WorkspaceListInputs {
    board_revision: u64,
    filters_revision: u64,
    locale: Locale,
    search: String,
    selected_task_id: Option<String>,
    hidden_selection_id: Option<String>,
}

impl BoardView {
    /// 왼쪽 목록의 작업. 보드·필터·검색어·고른 작업이 그대로면 앞서 만든 목록을 다시 쓴다
    fn workspace_listed(&self, cx: &gpui_kit::App) -> Rc<Vec<KanbanTask>> {
        let hidden_selection = self
            .workspace
            .hidden_selection_id
            .as_ref()
            .filter(|_| !self.workspace.follow_current_task);
        let inputs = WorkspaceListInputs {
            board_revision: self.board.revision(),
            filters_revision: self.filters.revision(),
            locale: self.locale(),
            search: self.workspace_search.read(cx).text().to_string(),
            selected_task_id: self.workspace.selected_task_id.clone(),
            hidden_selection_id: hidden_selection.cloned(),
        };
        self.workspace_listed_cache.get_or_build(inputs, || {
            let Some(board) = self.board.as_ref() else {
                return Vec::new();
            };
            let collator = LocaleCollator::for_locale(self.locale());
            let hosts = board.catalog.desktop_hosts(&board.ssh_hosts, &board.tasks);
            let desktops = pick_available_desktops(&self.filters.selected_desktops, &hosts);
            let query = WorkspaceListQuery {
                search: self.workspace_search.read(cx).text(),
                statuses: &self.filters.statuses,
                desktops: &desktops,
                selected_project_ids: self.filters.selected_project_ids.as_deref(),
                sort_preference: &board.sort_preference,
                collator: &collator,
                selected_task_id: self.workspace.selected_task_id.as_deref(),
                hidden_selection_id: hidden_selection.map(String::as_str),
            };
            workspace_listed_tasks(&board.tasks, &board.catalog, &query)
        })
    }

    /// 처음 데이터를 받으면 쿼리(`?taskId=`)나 세션 있는 첫 작업을 고른다
    pub(super) fn choose_initial_workspace_task(&mut self) {
        if self.workspace.selected_task_id.is_some() {
            return;
        }
        let requested = super::query_value(&self.screen.route.search, "taskId").map(str::to_string);
        self.workspace.selected_task_id = requested.or_else(|| {
            self.board
                .as_ref()
                .and_then(|board| initial_task_id(&board.tasks))
        });
    }

    /// 워크스페이스에서 고른 작업
    pub fn selected_workspace_task_id(&self) -> Option<String> {
        self.workspace.selected_task_id.clone()
    }

    /// 빠른 검색처럼 밖에서 새로 고르라고 한 요청. 같은 작업이어도 필터로 숨긴 선택을 다시 보인다
    /// (TS `selectionRequestKey`가 바뀌면 `hiddenSelectionId`를 지운다)
    pub(crate) fn request_workspace_selection(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.workspace.hidden_selection_id = None;
        self.choose_workspace_task(task_id, cx);
    }

    /// `Mod+Alt`만 눌렀다 떼면 왼쪽 목록에 포커스를 둔다(TS `createWorkspaceListFocusTracker`).
    /// 수식키 변화를 브라우저처럼 그 키의 누름·뗌으로 바꿔 공용 판정에 넘긴다
    fn track_workspace_list_focus(
        &mut self,
        event: &gpui_kit::ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let platform = cx.global::<crate::shortcuts::ShortcutState>().platform;
        let previous = std::mem::replace(&mut self.workspace_modifiers, event.modifiers);
        let tracker = self
            .workspace_focus_tracker
            .get_or_insert_with(|| WorkspaceListFocusTracker::new(platform));
        let mut should_focus = false;
        for transition in modifier_transitions(previous, event.modifiers) {
            should_focus |= tracker.handle_key_transition(&transition);
        }
        let is_capturing = cx
            .global::<crate::shortcuts::ShortcutState>()
            .capturing_windows
            .contains(&window.window_handle().window_id());
        // 대화상자가 열렸거나 단축키를 녹화하는 중에는 포커스 요청을 버린다
        if is_capturing || self.has_shortcut_blocker(cx) {
            if let Some(tracker) = self.workspace_focus_tracker.as_mut() {
                tracker.reset();
            }
            return;
        }
        if should_focus {
            self.focus_workspace_list(window, cx);
        }
    }

    /// 다른 키가 끼면 `Mod+Alt` 단독 입력이 아니다. GPUI는 일반 키의 뗌을 따로 주지 않으므로,
    /// 수식키 없이 누른 키는 브라우저에서 그 키를 뗄 때처럼 판정을 처음으로 돌린다
    fn cancel_workspace_list_focus(&mut self, event: &KeyDownEvent) {
        let modifiers = event.keystroke.modifiers;
        let has_held_modifier =
            modifiers.control || modifiers.alt || modifiers.platform || modifiers.shift;
        if !has_held_modifier {
            if let Some(tracker) = self.workspace_focus_tracker.as_mut() {
                tracker.reset();
            }
            return;
        }
        if let Some(tracker) = self.workspace_focus_tracker.as_mut() {
            let transition = KeyTransition {
                phase: KeyPhase::Down,
                is_auto_repeat: event.is_held,
                is_composing: false,
                event: ShortcutKeyEvent {
                    key: event.keystroke.key.clone(),
                    modifiers: modifier_state(event.keystroke.modifiers),
                },
            };
            tracker.handle_key_transition(&transition);
        }
    }

    /// 고른 작업(숨겨져 있으면 첫 표시 작업)을 고른 채 목록에 포커스를 둔다
    fn focus_workspace_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let listed = self.workspace_listed(cx);
        let selected = self.workspace.selected_task_id.clone();
        let is_selection_listed = listed
            .iter()
            .any(|task| Some(&task.id) == selected.as_ref());
        if !is_selection_listed
            && self.route_content.is_none()
            && let Some(first) = listed.first()
        {
            let first_id = first.id.clone();
            self.select_workspace_task(&first_id, cx);
        }
        self.workspace_list_focus.focus(window, cx);
        cx.notify();
    }

    fn choose_workspace_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.workspace.requested_terminal_task = Some(task_id.to_owned());
        self.select_workspace_task(task_id, cx);
    }

    /// 목록·필터가 고른 행을 갱신한다. 실제 열기 요청은 choose_workspace_task에서 구분한다.
    pub(crate) fn select_workspace_task(&mut self, task_id: &str, cx: &mut Context<Self>) {
        self.workspace.selected_task_id = Some(task_id.to_string());
        self.load_selected_task_outside_board(cx);
        cx.notify();
    }

    /// 고른 작업이 불러온 보드(Done 첫 페이지 밖 등)에 없으면 따로 읽어 보드에 덧붙인다(TS `TaskWorkspaceRoute`의 `getTaskById`)
    fn load_selected_task_outside_board(&mut self, cx: &mut Context<Self>) {
        let (Some(board), Some(services), Some(task_id)) = (
            self.board.as_ref(),
            self.services.clone(),
            self.workspace.selected_task_id.clone(),
        ) else {
            return;
        };
        let is_on_board = super::board_model::find_task(&board.tasks, &task_id).is_some();
        let is_already_looked_up =
            self.workspace.outside_task_lookup_id.as_deref() == Some(task_id.as_str());
        if is_on_board || is_already_looked_up {
            return;
        }
        self.workspace.outside_task_lookup_id = Some(task_id.clone());
        let load = services.load_task(task_id.clone(), cx);
        cx.spawn(async move |this, cx| {
            let result = load.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(Some(task)) => this.add_selected_task_outside_board(task, cx),
                Ok(None) => this.replace_deleted_workspace_selection(&task_id, cx),
                Err(failure) => {
                    eprintln!(
                        "[kanvibe] 고른 워크스페이스 작업을 읽지 못했습니다: {}",
                        failure.reason
                    )
                }
            });
        })
        .detach();
    }

    /// 고른 작업이 DB에도 없으면(다른 창이나 task CLI가 지움) 세션 있는 첫 작업으로 옮긴다
    /// (TS `setDefaultTaskId`가 새로고침마다 사라진 선택을 `findInitialTaskId`로 바꾸던 동작)
    fn replace_deleted_workspace_selection(
        &mut self,
        deleted_task_id: &str,
        cx: &mut Context<Self>,
    ) {
        if self.route_content.is_some()
            || self.workspace.selected_task_id.as_deref() != Some(deleted_task_id)
        {
            return;
        }
        let replacement = self
            .board
            .as_ref()
            .and_then(|board| initial_task_id(&board.tasks));
        match replacement {
            Some(task_id) => self.select_workspace_task(&task_id, cx),
            None => self.workspace.selected_task_id = None,
        }
        cx.notify();
    }

    fn add_selected_task_outside_board(&mut self, task: KanbanTask, cx: &mut Context<Self>) {
        if self.workspace.selected_task_id.as_deref() != Some(task.id.as_str()) {
            return;
        }
        let Some(board) = self.board.get_mut().as_mut() else {
            return;
        };
        if super::board_model::find_task(&board.tasks, &task.id).is_some() {
            return;
        }
        let task_id = task.id.clone();
        super::board_model::column_mut(&mut board.tasks, task.status).push(task);
        self.select_workspace_task(&task_id, cx);
        cx.notify();
    }

    fn handle_workspace_list_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control
            || modifiers.alt
            || modifiers.platform
            || modifiers.shift
            || self.has_shortcut_blocker(cx)
        {
            return;
        }
        let listed = self.workspace_listed(cx);
        let current = self.workspace.selected_task_id.clone();
        match event.keystroke.key.as_str() {
            "up" | "down" => {
                if let Some(next) = next_workspace_selection(
                    &listed,
                    current.as_deref(),
                    event.keystroke.key == "up",
                ) {
                    if self.route_content.is_some() {
                        if current.as_deref() != Some(next.as_str()) {
                            self.activate_task_card(&next, false, window, cx);
                        }
                    } else {
                        self.select_workspace_task(&next, cx);
                    }
                }
            }
            // Enter는 상세 경로 대신 오른쪽 터미널로 포커스를 넘긴다
            "enter" | "space" if self.route_content.is_some() => {
                if window.viewport_size().width < px(LIST_SPLIT_WIDTH) {
                    self.workspace.rail_folded = true;
                    cx.notify();
                }
                self.focus_route_detail(window, cx);
            }
            "enter" => {
                if let Some(current) = current {
                    self.choose_workspace_task(&current, cx);
                    if window.viewport_size().width < px(LIST_SPLIT_WIDTH) {
                        self.activate_task_card(&current, false, window, cx);
                    } else if let Some((_, detail)) = &self.workspace_detail {
                        detail.read(cx).focus_handle(cx).focus(window, cx);
                    }
                }
            }
            "space" => {
                if let Some(current) = current {
                    self.choose_workspace_task(&current, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn toggle_board_status(
        &mut self,
        status: Option<TaskStatus>,
        cx: &mut Context<Self>,
    ) {
        self.workspace.hidden_selection_id = self.workspace.selected_task_id.clone();
        match status {
            Some(status) => self.filters.get_mut().toggle_status(status),
            None => self.filters.get_mut().statuses.clear(),
        }
        self.remember_status_filter(cx);
        cx.notify();
    }

    pub(crate) fn toggle_detail_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace.rail_folded = !self.workspace.rail_folded;
        if self.route_content.is_some()
            && let Some(services) = &self.services
        {
            services.save_task_list_folded(self.workspace.rail_folded);
        }
        if self.workspace.rail_folded {
            self.focus_route_detail(window, cx);
        } else {
            self.workspace.reveal_current_task = true;
            self.workspace_list_focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn retain_list_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(detail) = self
            .route_content
            .clone()
            .and_then(|view| view.downcast::<TaskDetailView>().ok())
        {
            detail.update(cx, |detail, _| detail.keep_external_focus());
            self.workspace.reveal_current_task = true;
            self.workspace_list_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn focus_route_detail(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(detail) = self
            .route_content
            .clone()
            .and_then(|view| view.downcast::<TaskDetailView>().ok())
            .or_else(|| {
                self.workspace_detail
                    .as_ref()
                    .map(|(_, detail)| detail.clone())
            })
        {
            detail.update(cx, |detail, cx| detail.focus_terminal(window, cx));
        } else {
            self.board_focus.focus(window, cx);
        }
    }

    pub(super) fn render_detail_workspace(
        &mut self,
        detail: gpui_kit::AnyView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<ThemeTokens>();
        let wide = window.viewport_size().width >= px(LIST_SPLIT_WIDTH);
        if let AppRoute::TaskDetail { task_id } = &self.screen.route.route
            && self.workspace.selected_task_id.as_ref() != Some(task_id)
        {
            let first_entry = self.workspace.selected_task_id.is_none();
            if first_entry {
                self.workspace.rail_folded = self
                    .services
                    .as_ref()
                    .and_then(|services| services.task_list_folded())
                    .unwrap_or(!wide);
            }
            self.workspace.reveal_current_task |= first_entry || self.workspace.follow_current_task;
            self.workspace.selected_task_id = Some(task_id.clone());
            self.workspace.hidden_selection_id = None;
        }
        let shell = div().relative().size_full().flex().overflow_hidden();
        let pane = div().min_w_0().min_h_0().flex_1().h_full().child(detail);
        if self.workspace.rail_folded {
            return shell.child(pane).into_any_element();
        }
        self.load_selected_task_outside_board(cx);
        let list = self.render_workspace_list(&theme, window, cx);
        if wide {
            shell.child(list).child(pane).into_any_element()
        } else {
            shell
                .child(pane)
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .occlude()
                        .child(list),
                )
                .into_any_element()
        }
    }

    pub(super) fn render_workspace(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.global::<ThemeTokens>();
        self.choose_initial_workspace_task();
        self.load_selected_task_outside_board(cx);
        let wide = window.viewport_size().width >= px(LIST_SPLIT_WIDTH);
        let listed = self.workspace_listed(cx);
        let current = self.workspace.selected_task_id.as_deref();
        let requested_outside = current.is_some_and(|id| {
            self.workspace.outside_task_lookup_id.as_deref() == Some(id)
                && self
                    .board
                    .as_ref()
                    .is_some_and(|board| super::board_model::find_task(&board.tasks, id).is_none())
        });
        if !requested_outside && !listed.iter().any(|task| Some(task.id.as_str()) == current) {
            self.workspace.selected_task_id = listed.first().map(|task| task.id.clone());
        }
        let list = (!wide || !self.workspace.rail_folded)
            .then(|| self.render_workspace_list(&theme, window, cx));
        let pane = wide.then(|| self.render_workspace_detail(&theme, cx));
        if !wide {
            self.workspace_detail = None;
        }
        let overlays: Vec<AnyElement> = [
            self.render_workspace_refresh_banner(&theme, cx),
            self.render_board_dialogs(&theme, window, cx),
        ]
        .into_iter()
        .flatten()
        .collect();
        div()
            .relative()
            .size_full()
            .flex()
            .overflow_hidden()
            .bg(theme.background.page)
            .on_modifiers_changed(cx.listener(Self::track_workspace_list_focus))
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| {
                this.cancel_workspace_list_focus(event)
            }))
            .children(list)
            .children(pane)
            .children(overlays)
    }

    fn render_workspace_refresh_banner(
        &mut self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let reason = self.load_status.failure_reason.clone()?;
        let message = Translator::new(self.locale(), "common")
            .translate_with("refreshFailed", &[("reason", &reason)]);
        Some(
            div()
                .absolute()
                .top(spacing(3.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    super::inline_load_error(
                        theme,
                        self.locale(),
                        message,
                        "workspace-refresh-retry",
                        cx.listener(|this, _, _, cx| this.retry_load(cx)),
                    )
                    .w(px(512.0)),
                )
                .into_any_element(),
        )
    }

    fn render_workspace_list(
        &mut self,
        theme: &ThemeTokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let labels = Translator::new(self.locale(), "workspace");
        let header_labels = HeaderLabels::new(self.locale());
        let listed = self.workspace_listed(cx);
        let has_any_task = self.board.as_ref().is_some_and(|board| {
            TASK_STATUS_ORDER
                .into_iter()
                .any(|status| !column(&board.tasks, status).is_empty())
        });
        let column_labels = Translator::new(self.locale(), "task.cardStatus");
        let row_index = self
            .workspace
            .selected_task_id
            .as_deref()
            .and_then(|id| listed.iter().position(|task| task.id == id));
        let should_reveal = row_index.is_some()
            && (self.workspace.reveal_current_task
                || self.workspace.follow_current_task
                    && self.workspace.last_followed_row != row_index);
        self.workspace.last_followed_row = row_index;
        let anchor = should_reveal.then(|| {
            self.workspace.reveal_current_task = false;
            let anchor = ScrollAnchor::for_handle(self.workspace_scroll.clone());
            anchor.scroll_to(window, cx);
            window.request_animation_frame();
            anchor
        });
        let mut groups = Vec::new();
        for tasks in listed.chunk_by(|a, b| a.status == b.status) {
            let status = tasks[0].status;
            let color = status_dot_color(theme, status);
            let label = status_label(&column_labels, status);
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .mt(px(6.))
                    .border_l_2()
                    .border_color(workspace_rail_color(theme.mode, status))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .items_center()
                            .px(px(8.))
                            .py(px(4.))
                            .text_color(theme.text.secondary)
                            .text_scale(text_scale::XS)
                            .child(div().size(px(7.)).rounded_full().bg(color))
                            .child(label)
                            .child(tasks.len().to_string()),
                    )
                    .children(
                        tasks.iter().map(|task| {
                            self.render_workspace_card(theme, task, anchor.as_ref(), cx)
                        }),
                    )
                    .into_any_element(),
            );
        }
        let empty = listed.is_empty().then(|| {
            div()
                .relative()
                .px(px(10.0))
                .py(spacing(6.0))
                .text_scale(text_scale::SM)
                .text_color(theme.text.muted)
                .child(labels.translate(if has_any_task {
                    "noMatchingTasks"
                } else {
                    "emptyTasks"
                }))
                .child(qa_text_layer(
                    "status",
                    &labels.translate(if has_any_task {
                        "noMatchingTasks"
                    } else {
                        "emptyTasks"
                    }),
                ))
        });
        let load_more = self.render_workspace_load_more(theme, &labels, cx);
        let filters = self.render_workspace_filters(theme, &labels, &header_labels, window, cx);
        let width = f32::from(window.viewport_size().width);
        let rail = if width >= LIST_SPLIT_WIDTH {
            div().w(px((width * 0.24).clamp(304., 328.)))
        } else if self.route_content.is_some() {
            div().w(px((width - 24.).clamp(0., 328.)))
        } else {
            div().w_full()
        };
        rail.flex()
            .flex_col()
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .child(filters)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(crate::components::scroll_area::scroll_area(
                        "workspace-task-list",
                        &self.workspace_scroll,
                        theme.border.strong.into(),
                        div()
                            .id("workspace-list-keys")
                            .track_focus(&self.workspace_list_focus)
                            .on_key_down(cx.listener(Self::handle_workspace_list_key))
                            .p(px(6.0))
                            .flex()
                            .flex_col()
                            .children(groups)
                            .children(empty)
                            .children(load_more),
                    )),
            )
    }

    fn render_workspace_filters(
        &mut self,
        theme: &ThemeTokens,
        labels: &Translator,
        header_labels: &HeaderLabels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let detail_controls = self.route_content.is_some().then(|| {
            let pinned = self.workspace.follow_current_task;
            let button = |id: &'static str, icon: &'static str, label: String, active: bool| {
                let color = if active {
                    theme.brand.accent_text
                } else {
                    theme.text.secondary
                };
                let hover = theme.background.page;
                let ring = crate::components::focus_ring(theme);
                div()
                    .id(id)
                    .relative()
                    .role(gpui_kit::Role::Button)
                    .aria_label(label.clone())
                    .tooltip(crate::components::tooltip::text_tooltip(label.clone()))
                    .tab_index(0)
                    .focus_visible(move |style| style.shadow(ring))
                    .cursor_pointer()
                    .rounded(radius::MD)
                    .size(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |style| style.bg(hover))
                    .child(svg().path(icon).size(px(14.)).text_color(color))
                    .child(qa_button_layer(&label, ""))
            };
            let reveal = button(
                "workspace-reveal-current",
                "icons/locate-fixed.svg",
                labels.translate("revealCurrentTask"),
                false,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.workspace.hidden_selection_id = None;
                this.workspace.reveal_current_task = true;
                this.focus_route_detail(window, cx);
                cx.notify();
            }));
            let pin = button(
                "workspace-follow-current",
                "icons/pin.svg",
                labels.translate("followCurrentTask"),
                pinned,
            )
            .aria_toggled(pinned.into())
            .on_click(cx.listener(|this, _, _, cx| {
                this.workspace.follow_current_task = !this.workspace.follow_current_task;
                this.workspace.reveal_current_task = this.workspace.follow_current_task;
                cx.notify();
            }));
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(reveal)
                .child(if pinned {
                    pin.bg(theme.brand.subtle)
                } else {
                    pin
                })
        });
        let search_placeholder = labels.translate("searchPlaceholder");
        let is_search_focused =
            gpui_kit::Focusable::focus_handle(self.workspace_search.read(cx), cx)
                .is_focused(window);
        let search = div()
            .relative()
            .h(spacing(8.0))
            .w_full()
            .flex()
            .items_center()
            .rounded(radius::MD)
            .border_1()
            .border_color(if is_search_focused {
                theme.brand.primary
            } else {
                theme.border.default
            })
            .bg(theme.background.page)
            .px(px(10.0))
            .text_scale(text_scale::SM)
            .child(self.workspace_search.clone())
            .child(qa_text_layer("searchbox", &search_placeholder));
        let tools = self.render_filter_toolbar(theme, header_labels, true, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(9.))
            .py(px(10.5))
            .border_b_1()
            .border_color(theme.border.default)
            .child(tools)
            .child(
                div()
                    .min_h(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_scale(text_scale::XS)
                    .text_color(theme.text.secondary)
                    .child(labels.translate("searchLabel"))
                    .children(detail_controls),
            )
            .child(search)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.render_status_picker(theme, cx)),
            )
    }

    fn render_status_picker(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = Translator::new(self.locale(), "board").translate("statusFilterLabel");
        let selected = &self.filters.statuses;
        let summary = match selected.first() {
            Some(first) => {
                let first = status_label(
                    &Translator::new(self.locale(), "board.filterStatus"),
                    *first,
                );
                if selected.len() == 1 {
                    first
                } else {
                    format!("{first} +{}", selected.len() - 1)
                }
            }
            None => Translator::new(self.locale(), "board").translate("allStatusesLabel"),
        };
        let open = self.open_popover == Some(super::HeaderPopover::StatusFilter);
        let button = div()
            .id("workspace-status-picker")
            .relative()
            .tab_index(0)
            .cursor_pointer()
            .rounded(radius::MD)
            .h(px(29.))
            .px(px(8.))
            .bg(theme.background.surface)
            .text_color(theme.text.primary)
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(super::HeaderPopover::StatusFilter, window, cx)
            }))
            .when(open, |button| {
                button.child(self.popover_trigger_bounds.layer())
            })
            .child(summary.clone())
            .child(qa_button_layer(&label, &summary));
        let panel = open.then(|| {
            gpui_kit::deferred(
                gpui_kit::anchored().snap_to_window().child(
                    div()
                        .id("workspace-status-options")
                        .mt(px(4.))
                        .track_focus(&self.popover_focus)
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                this.close_popover(window, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .on_mouse_down_out(cx.listener(Self::close_popover_on_outside_press))
                        .occlude()
                        .w(px(184.))
                        .rounded(radius::MD)
                        .border_1()
                        .border_color(theme.border.default)
                        .bg(theme.background.surface)
                        .p(px(4.))
                        .child(self.status_choices(theme, true, cx)),
                ),
            )
            .with_priority(2)
        });
        div().relative().child(button).children(panel)
    }

    pub(super) fn render_status_filter(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.status_choices(theme, false, cx)
    }

    fn status_choices(
        &self,
        theme: &ThemeTokens,
        vertical: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let column_labels = Translator::new(self.locale(), "board.filterStatus");
        let statuses = std::iter::once(None)
            .chain(TASK_STATUS_ORDER.into_iter().map(Some))
            .map(|status| {
                let rank = status
                    .and_then(|value| self.filters.statuses.iter().position(|s| *s == value))
                    .map(|i| i + 1);
                let label = status
                    .map(|s| status_label(&column_labels, s))
                    .unwrap_or_else(|| {
                        Translator::new(self.locale(), "board").translate(if vertical {
                            "allStatusesLabel"
                        } else {
                            "allTasksLabel"
                        })
                    });
                let is_active =
                    rank.is_some() || (status.is_none() && self.filters.statuses.is_empty());
                let chip = div()
                    .id(gpui_kit::SharedString::from(format!(
                        "workspace-status-{}",
                        status.map(|s| s.as_str()).unwrap_or("all")
                    )))
                    .role(gpui_kit::Role::Button)
                    .aria_label(match rank {
                        Some(rank) => format!("{label} {rank}"),
                        None => label.clone(),
                    })
                    .aria_toggled(is_active.into())
                    .tab_index(0)
                    .focus_visible({
                        let ring = crate::components::focus_ring(theme);
                        move |s| s.shadow(ring)
                    })
                    .flex_none()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(radius::MD)
                    .h(px(if vertical { 34. } else { 28. }))
                    .px(px(if vertical || is_active { 8. } else { 8.5 }))
                    .py(spacing(1.0))
                    .text_scale(text_scale::XS)
                    .css_weight(500)
                    .cursor_pointer()
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_board_status(status, cx)),
                    )
                    .children((!vertical && status.is_none() && is_active).then_some("✓"))
                    .child(label.clone())
                    .children(vertical.then(|| div().flex_1()))
                    .children((vertical && status.is_none() && is_active).then_some("✓"))
                    .children(rank.map(|position| {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_w(px(15.))
                            .h(px(16.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(theme.border.default)
                            .bg(crate::components::fade(theme.brand.accent_text, 0.16))
                            .text_scale(text_scale::PX_11)
                            .child(position.to_string())
                    }))
                    .child(qa_button_layer(&label, &label));
                if is_active {
                    chip.bg(crate::components::fade(theme.brand.accent_text, 0.16))
                        .text_color(theme.brand.accent_text)
                        .border_1()
                        .border_color(crate::components::fade(theme.brand.accent_text, 0.45))
                } else {
                    chip.text_color(theme.text.secondary)
                }
            });
        {
            let list = div().flex();
            if vertical { list.flex_col() } else { list }
        }
        .gap(px(if vertical { 0. } else { 5. }))
        .children(statuses)
    }

    fn render_workspace_card(
        &mut self,
        theme: &ThemeTokens,
        task: &KanbanTask,
        anchor: Option<&ScrollAnchor>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let project = task
            .project_id
            .as_ref()
            .and_then(|id| self.board.as_ref()?.catalog.displays.get(id));
        let subtitle = project
            .map(|p| p.name.as_str())
            .into_iter()
            .chain(task.branch_name.as_deref())
            .collect::<Vec<_>>()
            .join(" · ");
        let selected = self.workspace.selected_task_id.as_deref() == Some(task.id.as_str());
        let id = task.id.clone();
        let title = task.title.clone();
        let hover = theme.background.page;
        let row = div()
            .id(gpui_kit::SharedString::from(format!("workspace-card-{id}")))
            .anchor_scroll(anchor.filter(|_| selected).cloned())
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .px(px(9.))
            .py(px(5.))
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                    if this.route_content.is_some() {
                        if window.viewport_size().width < px(LIST_SPLIT_WIDTH)
                            && !event.modifiers().shift
                        {
                            this.workspace.rail_folded = true;
                            cx.notify();
                        }
                        if selected && !event.modifiers().shift {
                            this.focus_route_detail(window, cx);
                        } else {
                            this.activate_task_card(&id, event.modifiers().shift, window, cx);
                        }
                        return;
                    }
                    this.choose_workspace_task(&id, cx);
                    if window.viewport_size().width < px(LIST_SPLIT_WIDTH) {
                        this.activate_task_card(&id, false, window, cx);
                    } else {
                        this.workspace_list_focus.focus(window, cx);
                    }
                }),
            )
            .child(qa_text_layer("link", &title))
            .child(
                div()
                    .relative()
                    .text_scale(text_scale::SM)
                    .child(title.clone())
                    .child(qa_text_layer("text", &title)),
            )
            .children((!subtitle.is_empty()).then(|| {
                div()
                    .relative()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(4.))
                    .children(project.map(|display| super::task_card::project_marker(display, 12.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text.muted)
                            .text_scale(text_scale::XS)
                            .child(subtitle),
                    )
                    .children(project.map(|display| qa_text_layer("text", &display.name)))
            }));
        if selected {
            row.bg(theme.brand.subtle)
                .child(qa_text_layer("current", &title))
                .into_any_element()
        } else {
            row.hover(move |style| style.bg(hover)).into_any_element()
        }
    }

    fn render_workspace_load_more(
        &mut self,
        theme: &ThemeTokens,
        labels: &Translator,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(board) = self.board.as_ref() else {
            return Vec::new();
        };
        if !board.done.has_more() {
            return Vec::new();
        }
        let label = labels.translate("loadMoreDone");
        let mut elements = vec![
            div()
                .id("workspace-load-more")
                .relative()
                .mt(spacing(1.0))
                .w_full()
                .rounded(radius::MD)
                .px(px(10.0))
                .py(spacing(2.0))
                .text_scale(text_scale::XS)
                .css_weight(500)
                .text_color(theme.brand.primary)
                .cursor_pointer()
                .when_loading(board.done.is_loading())
                .on_click(cx.listener(|this, _, _, cx| this.load_more_done(cx)))
                .child(label.clone())
                .child(qa_button_layer(&label, &label))
                .into_any_element(),
        ];
        if let Some(reason) = board.done.error.clone() {
            let message = Translator::new(self.locale(), "common")
                .translate_with("loadFailed", &[("reason", &reason)]);
            elements.push(
                super::inline_load_error(
                    theme,
                    self.locale(),
                    message,
                    "workspace-load-more-retry",
                    cx.listener(|this, _, _, cx| this.load_more_done(cx)),
                )
                .mt(spacing(1.0))
                .into_any_element(),
            );
        }
        elements
    }

    /// 고른 작업의 터미널. 같은 작업이면 붙은 터미널을 그대로 쓰고, 다른 작업이면 버리고 새로 붙는다.
    fn render_workspace_detail(
        &mut self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shell = div().flex_1().min_h_0().min_w_0().h_full();
        let Some(task) = self.workspace.selected_task_id.as_ref().and_then(|id| {
            self.board
                .as_ref()
                .and_then(|board| super::board_model::find_task(&board.tasks, id))
        }) else {
            self.workspace_detail = None;
            let message = Translator::new(self.locale(), "workspace").translate("noTaskSelected");
            return shell
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.text.muted)
                .child(
                    div()
                        .relative()
                        .child(message.clone())
                        .child(qa_text_layer("status", &message)),
                )
                .into_any_element();
        };
        let id = task.id.clone();
        if self
            .workspace_detail
            .as_ref()
            .is_none_or(|(old, _)| old != &id)
        {
            let tab = self
                .workspace_detail
                .as_ref()
                .map(|(_, detail)| detail.read(cx).active_tab())
                .unwrap_or("terminal");
            let tab = if tab == "pr" && task.pr_url.as_deref().is_none_or(str::is_empty) {
                "terminal"
            } else {
                tab
            };
            let screen = ScreenContext {
                route: LocalizedRoute {
                    locale: self.locale(),
                    route: AppRoute::TaskDetail {
                        task_id: id.clone(),
                    },
                    search: format!("tab={tab}"),
                },
                navigator: self.screen.navigator.clone(),
            };
            self.workspace_detail =
                Some((id, cx.new(|cx| TaskDetailView::new_embedded(screen, cx))));
        }
        if let Some((id, detail)) = &self.workspace_detail
            && self.workspace.requested_terminal_task.take().as_ref() == Some(id)
        {
            detail.update(cx, |view, cx| view.request_terminal_connection(cx));
        }
        shell
            .children(
                self.workspace_detail
                    .as_ref()
                    .map(|(_, detail)| detail.clone()),
            )
            .into_any_element()
    }
}

trait LoadingStyle: Styled + Sized {
    fn when_loading(self, is_loading: bool) -> Self {
        if is_loading { self.opacity(0.6) } else { self }
    }
}

impl<E: Styled> LoadingStyle for E {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::board::board_model::column_mut;
    use crate::views::board::task_filters::tests::{project, task};
    use kanvibe_domain::board_sort::{BoardSortDirection, BoardSortField, BoardSortKey};
    use kanvibe_domain::task::{SessionType, TaskPriority};

    fn board(entries: &[(TaskStatus, KanbanTask)]) -> TasksByStatus {
        let mut tasks = TasksByStatus::default();
        for (status, entry) in entries {
            column_mut(&mut tasks, *status).push(KanbanTask {
                status: *status,
                ..entry.clone()
            });
        }
        tasks
    }

    fn listed(
        tasks: &TasksByStatus,
        catalog: &ProjectCatalog,
        edit: impl FnOnce(&mut WorkspaceListQuery),
    ) -> Vec<String> {
        let statuses = vec![];
        let preference = BoardSortPreference::default();
        let collator = LocaleCollator::for_locale(kanvibe_domain::i18n::Locale::Ko);
        let mut query = WorkspaceListQuery {
            search: "",
            statuses: &statuses,
            desktops: &[],
            selected_project_ids: None,
            sort_preference: &preference,
            collator: &collator,
            selected_task_id: None,
            hidden_selection_id: None,
        };
        edit(&mut query);
        workspace_listed_tasks(tasks, catalog, &query)
            .into_iter()
            .map(|task| task.id)
            .collect()
    }

    fn sample() -> (TasksByStatus, ProjectCatalog) {
        let catalog = ProjectCatalog::new(vec![project("demo")]);
        let tasks = board(&[
            (TaskStatus::Done, task("done")),
            (
                TaskStatus::Todo,
                KanbanTask {
                    title: "Login fix".into(),
                    branch_name: Some("fix/login".into()),
                    ..task("todo")
                },
            ),
            (
                TaskStatus::Review,
                KanbanTask {
                    project_id: Some("demo".into()),
                    branch_name: Some("main".into()),
                    ..task("root")
                },
            ),
        ]);
        (tasks, catalog)
    }

    #[test]
    fn without_filters_all_tasks_including_done_are_listed_in_status_order() {
        let (tasks, catalog) = sample();
        assert_eq!(listed(&tasks, &catalog, |_| {}), ["root", "todo", "done"]);
    }

    #[test]
    fn search_matches_title_branch_and_project_name_ignoring_case() {
        let (tasks, catalog) = sample();
        assert_eq!(
            listed(&tasks, &catalog, |query| query.search = "LOGIN"),
            ["todo"]
        );
        assert_eq!(
            listed(&tasks, &catalog, |query| query.search = "fix/"),
            ["todo"]
        );
        assert_eq!(
            listed(&tasks, &catalog, |query| query.search = "demo"),
            ["root"]
        );
    }

    #[test]
    fn status_chips_combine_and_toggle() {
        let (tasks, catalog) = sample();
        let statuses = [TaskStatus::Done, TaskStatus::Todo];
        let ids = {
            let preference = BoardSortPreference::default();
            let collator = LocaleCollator::for_locale(kanvibe_domain::i18n::Locale::Ko);
            let query = WorkspaceListQuery {
                search: "",
                statuses: &statuses,
                desktops: &[],
                selected_project_ids: None,
                sort_preference: &preference,
                collator: &collator,
                selected_task_id: None,
                hidden_selection_id: None,
            };
            workspace_listed_tasks(&tasks, &catalog, &query)
                .into_iter()
                .map(|task| task.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids, ["done", "todo"]);
    }

    #[test]
    fn project_filter_follows_the_kanban_rules() {
        let (tasks, catalog) = sample();
        let selected = ["demo".to_string()];
        let statuses = vec![];
        let preference = BoardSortPreference::default();
        let collator = LocaleCollator::for_locale(kanvibe_domain::i18n::Locale::Ko);
        let query = WorkspaceListQuery {
            search: "",
            statuses: &statuses,
            desktops: &[],
            selected_project_ids: Some(&selected),
            sort_preference: &preference,
            collator: &collator,
            selected_task_id: None,
            hidden_selection_id: None,
        };
        assert_eq!(
            workspace_listed_tasks(&tasks, &catalog, &query)
                .into_iter()
                .map(|task| task.id)
                .collect::<Vec<_>>(),
            ["root"]
        );
    }

    #[test]
    fn sort_preference_orders_tasks_within_each_status() {
        let catalog = ProjectCatalog::default();
        let tasks = board(&[
            (
                TaskStatus::Todo,
                KanbanTask {
                    priority: Some(TaskPriority::Low),
                    ..task("low")
                },
            ),
            (
                TaskStatus::Todo,
                KanbanTask {
                    priority: Some(TaskPriority::High),
                    ..task("high")
                },
            ),
            (
                TaskStatus::Review,
                KanbanTask {
                    priority: Some(TaskPriority::High),
                    ..task("review")
                },
            ),
        ]);
        let preference = BoardSortPreference {
            keys: vec![BoardSortKey {
                field: BoardSortField::Priority,
                direction: BoardSortDirection::Asc,
            }],
        };
        let statuses = vec![];
        let collator = LocaleCollator::for_locale(kanvibe_domain::i18n::Locale::Ko);
        let query = WorkspaceListQuery {
            search: "",
            statuses: &statuses,
            desktops: &[],
            selected_project_ids: None,
            sort_preference: &preference,
            collator: &collator,
            selected_task_id: None,
            hidden_selection_id: None,
        };
        let ids: Vec<_> = workspace_listed_tasks(&tasks, &catalog, &query)
            .into_iter()
            .map(|task| task.id)
            .collect();
        assert_eq!(ids, ["review", "high", "low"]);
    }

    #[test]
    fn unmatched_filters_leave_an_empty_list() {
        let (tasks, catalog) = sample();
        assert!(listed(&tasks, &catalog, |query| query.search = "zzzz").is_empty());
    }

    #[test]
    fn arrow_selection_follows_the_listed_order_and_stops_at_the_edges() {
        let (tasks, catalog) = sample();
        let statuses = vec![];
        let preference = BoardSortPreference::default();
        let collator = LocaleCollator::for_locale(kanvibe_domain::i18n::Locale::Ko);
        let query = WorkspaceListQuery {
            search: "",
            statuses: &statuses,
            desktops: &[],
            selected_project_ids: None,
            sort_preference: &preference,
            collator: &collator,
            selected_task_id: None,
            hidden_selection_id: None,
        };
        let listed = workspace_listed_tasks(&tasks, &catalog, &query);
        assert_eq!(
            next_workspace_selection(&listed, Some("root"), false).as_deref(),
            Some("todo")
        );
        assert_eq!(
            next_workspace_selection(&listed, Some("done"), false).as_deref(),
            Some("done")
        );
        assert_eq!(
            next_workspace_selection(&listed, Some("root"), true).as_deref(),
            Some("root")
        );
    }

    #[test]
    fn selected_task_stays_visible_outside_the_filter_until_the_user_hides_it() {
        let (tasks, catalog) = sample();
        assert_eq!(
            listed(&tasks, &catalog, |query| {
                query.search = "demo";
                query.selected_task_id = Some("todo");
            }),
            ["todo", "root"]
        );
        assert_eq!(
            listed(&tasks, &catalog, |query| {
                query.search = "demo";
                query.selected_task_id = Some("todo");
                query.hidden_selection_id = Some("todo");
            }),
            ["root"]
        );
    }

    #[test]
    fn initial_selection_is_the_first_task_with_a_session() {
        let tasks = board(&[
            (TaskStatus::Todo, task("no-session")),
            (
                TaskStatus::Review,
                KanbanTask {
                    session_type: Some(SessionType::Tmux),
                    session_name: Some("s".into()),
                    ..task("with-session")
                },
            ),
        ]);
        assert_eq!(initial_task_id(&tasks).as_deref(), Some("with-session"));
        assert_eq!(
            initial_task_id(&board(&[(TaskStatus::Todo, task("no-session"))])),
            None
        );
    }
}
