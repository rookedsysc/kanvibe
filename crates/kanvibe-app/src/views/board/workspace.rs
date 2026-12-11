//! 작업 상세 왼쪽 목록의 상태 그룹과 선택을 관리한다. 넓은 창은 목록을 상세 옆에 두고 좁은 창은 상세 위에 덮는다.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Rgba,
    ScrollAnchor, StatefulInteractiveElement, Styled, Window, div, px, rgb, svg,
};
use kanvibe_domain::board_sort::BoardSortPreference;
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_domain::task::{KanbanTask, TASK_STATUS_ORDER, TaskStatus};
use kanvibe_services::kanban::TasksByStatus;

use super::BoardView;
use super::board_model::{ProjectCatalog, column, root_priorities};
use super::column::{status_dot_color, status_label};
use super::header::{
    HeaderLabels, chevron, qa_button_layer, qa_text_layer, tool_icon, toolbar_button,
};
use super::header_popovers::{desktop_checkbox, popover_shell};
use super::task_filters::{
    BoardSortContext, build_project_filter_set, is_on_desktops, matches_project_filter,
    pick_available_desktops, sort_tasks_for_board,
};
use crate::components::TailwindText;
use crate::qa::targets::{QaTargetDescription, qa_target_layer};
use crate::routes::AppRoute;
use crate::text_collation::LocaleCollator;
use crate::theme::{ThemeMode, ThemeTokens, radius, spacing, text_scale};
use crate::views::task_detail::TaskDetailView;

pub(super) const LIST_SPLIT_WIDTH: f32 = 768.0;

const STATUS_FILTER_ICON: &str = "icons/list-filter.svg";

const WORKSPACE_STATUS_ORDER: [TaskStatus; 5] = [
    TaskStatus::Progress,
    TaskStatus::Review,
    TaskStatus::Todo,
    TaskStatus::Pending,
    TaskStatus::Done,
];

/// 상태 필터 칩과 체크 행이 함께 쓰는 요소 ID. 상태가 없으면 "모든 상태"다
fn status_filter_element_id(status: Option<TaskStatus>) -> gpui_kit::SharedString {
    format!(
        "workspace-status-{}",
        status.map(|s| s.as_str()).unwrap_or("all")
    )
    .into()
}

/// 고른 상태 옆에 붙는 선택 순서 배지
fn status_selection_order_badge(theme: &ThemeTokens, position: usize) -> impl IntoElement {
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
}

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

/// 워크스페이스 화면 상태
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct WorkspaceState {
    pub selected_task_id: Option<String>,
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

    /// 목록·필터가 고른 행을 갱신한다.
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
                Ok(None) => {}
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
                ) && current.as_deref() != Some(next.as_str())
                {
                    self.activate_task_card(&next, false, window, cx);
                }
            }
            // Enter는 상세 경로 대신 오른쪽 터미널로 포커스를 넘긴다
            "enter" | "space" => {
                if window.viewport_size().width < px(LIST_SPLIT_WIDTH) {
                    self.workspace.rail_folded = true;
                    cx.notify();
                }
                self.focus_route_detail(window, cx);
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
        let lookups = self.card_lookups();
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
                    .children(tasks.iter().map(|task| {
                        let unread_count = lookups
                            .as_ref()
                            .map_or(0, |lookups| lookups.unread_count(&task.id));
                        self.render_workspace_card(theme, task, unread_count, anchor.as_ref(), cx)
                    }))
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
        } else {
            div().w(px((width - 24.).clamp(0., 328.)))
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
        let detail_controls = {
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
        };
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
                    .child(detail_controls),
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
        let is_filtered = !selected.is_empty();
        let button = toolbar_button("workspace-status-picker", &label, theme)
            .flex_none()
            .aria_expanded(open)
            .when(open, |button| {
                button
                    .border_color(theme.brand.primary)
                    .child(self.popover_trigger_bounds.layer())
            })
            .when(is_filtered, |button| {
                button.text_color(theme.brand.accent_text)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(super::HeaderPopover::StatusFilter, window, cx)
            }))
            .child(tool_icon(STATUS_FILTER_ICON, theme.text.secondary))
            .child(summary.clone())
            .child(chevron(theme))
            .child(qa_button_layer(&label, &summary));
        let panel = open.then(|| {
            gpui_kit::deferred(
                gpui_kit::anchored().snap_to_window().child(
                    popover_shell(theme)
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
                        .w(spacing(56.0))
                        .p(spacing(1.0))
                        .children(self.status_filter_options(theme, cx)),
                ),
            )
            .with_priority(2)
        });
        div().relative().child(button).children(panel)
    }

    /// 작업 목록 상태 필터의 체크 행. "모든 상태"는 고른 상태가 없을 때 체크되고, 고른 상태에는 목록에 놓일 순서를 붙인다
    fn status_filter_options(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let column_labels = Translator::new(self.locale(), "board.filterStatus");
        let all_statuses_label =
            Translator::new(self.locale(), "board").translate("allStatusesLabel");
        let hover_background = theme.background.page;
        std::iter::once(None)
            .chain(TASK_STATUS_ORDER.into_iter().map(Some))
            .map(|status| {
                let rank = self.status_selection_rank(status);
                let label = status
                    .map(|s| status_label(&column_labels, s))
                    .unwrap_or_else(|| all_statuses_label.clone());
                let is_checked =
                    rank.is_some() || (status.is_none() && self.filters.statuses.is_empty());
                let ring = crate::components::focus_ring(theme);
                div()
                    .id(status_filter_element_id(status))
                    .role(gpui_kit::Role::CheckBox)
                    .aria_label(match rank {
                        Some(rank) => format!("{label} {rank}"),
                        None => label.clone(),
                    })
                    .aria_toggled(is_checked.into())
                    .tab_index(0)
                    .focus_visible(move |style| style.shadow(ring))
                    .relative()
                    .flex()
                    .min_h(spacing(9.0))
                    .w_full()
                    .items_center()
                    .gap(spacing(3.0))
                    .rounded(radius::BASE)
                    .px(spacing(2.0))
                    .py(px(6.0))
                    .text_scale(text_scale::SM)
                    .text_color(theme.text.primary)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover_background))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_board_status(status, cx)),
                    )
                    .child(desktop_checkbox(theme, is_checked))
                    .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                    .children(rank.map(|position| status_selection_order_badge(theme, position)))
                    .child(qa_target_layer(QaTargetDescription {
                        role: "checkbox",
                        name: label.clone().into(),
                        text: label.into(),
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// 고른 상태 중 몇 번째로 골랐는지. 목록은 이 순서로 상태 그룹을 놓는다
    fn status_selection_rank(&self, status: Option<TaskStatus>) -> Option<usize> {
        status
            .and_then(|value| self.filters.statuses.iter().position(|s| *s == value))
            .map(|index| index + 1)
    }

    pub(super) fn render_status_filter(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let column_labels = Translator::new(self.locale(), "board.filterStatus");
        let statuses = std::iter::once(None)
            .chain(TASK_STATUS_ORDER.into_iter().map(Some))
            .map(|status| {
                let rank = self.status_selection_rank(status);
                let label = status
                    .map(|s| status_label(&column_labels, s))
                    .unwrap_or_else(|| {
                        Translator::new(self.locale(), "board").translate("allTasksLabel")
                    });
                let is_active =
                    rank.is_some() || (status.is_none() && self.filters.statuses.is_empty());
                let chip = div()
                    .id(status_filter_element_id(status))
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
                    .h(px(28.))
                    .px(px(if is_active { 8. } else { 8.5 }))
                    .py(spacing(1.0))
                    .text_scale(text_scale::XS)
                    .css_weight(500)
                    .cursor_pointer()
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_board_status(status, cx)),
                    )
                    .children((status.is_none() && is_active).then_some("✓"))
                    .child(label.clone())
                    .children(rank.map(|position| status_selection_order_badge(theme, position)))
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
        div().flex().gap(px(5.)).children(statuses)
    }

    fn render_workspace_card(
        &mut self,
        theme: &ThemeTokens,
        task: &KanbanTask,
        unread_count: usize,
        anchor: Option<&ScrollAnchor>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // 로컬 작업은 머신 줄 없이 두고 원격 작업만 호스트를 보인다
        let remote_host = self
            .board
            .as_ref()
            .and_then(|board| board.catalog.task_host(task))
            .map(str::to_owned);
        let unread = self.task_unread_badge(theme, unread_count);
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
                }),
            )
            .child(qa_text_layer("link", &title))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(5.))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .text_scale(text_scale::SM)
                            .child(title.clone())
                            .child(qa_text_layer("text", &title)),
                    )
                    .children(unread),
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
                            .child(super::task_card::project_prefixed_text(
                                subtitle,
                                project,
                                theme.background.surface,
                            )),
                    )
                    .children(project.map(|display| qa_text_layer("text", &display.name)))
            }))
            .children(remote_host.map(|host| super::task_card::desktop_line(theme, host)));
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
    use kanvibe_domain::task::TaskPriority;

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
}
