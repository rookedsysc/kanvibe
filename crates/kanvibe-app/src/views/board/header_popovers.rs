//! 헤더 팝오버: 프로젝트 필터(TS `ProjectSelector` 다중 선택), 데스크톱 필터(`DesktopFilter`), 정렬(`BoardSortPicker`).
//! 바깥을 누르거나 Esc를 누르면 닫히고 포커스는 보드로 돌아간다.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use kanvibe_domain::board_sort::{
    BoardSortDirection, BoardSortField, BoardSortKey, BoardSortPreference,
};
use kanvibe_domain::i18n::Translator;
use kanvibe_domain::project::Project;
use kanvibe_process::project_search::matches_project_search;

use super::BoardView;
use super::board_model::column;
use super::header::{HeaderLabels, qa_button_layer};
use super::icons::{BoardIcon, board_icon, board_icon_sized};
use super::services::detach_setting_save;
use super::task_card::project_marker;
use super::task_filters::{ProjectDisplay, desktop_key, pick_available_desktops};
use crate::components::dialog::MODAL_LAYER_PRIORITY;
use crate::components::list_popup::{
    ENTER_KEY_SYMBOL, popup_list_padding, popup_search_field, selectable_row, selected_row_key,
    shortcut_hint_footer,
};
use crate::components::popover::POPOVER_LAYER_PRIORITY;
use crate::components::{TailwindText, box_shadows, fade};
use crate::qa::targets::{QaTargetDescription, qa_target_layer, qa_text_layer};
use crate::theme::{ThemeTokens, project_name_color, radius, spacing, text_scale};
use crate::views::task_detail::saved_project_color;

pub(super) const MAX_VISIBLE_CHIPS: usize = 2;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SortMenu {
    Add,
    Direction(BoardSortField),
}

const SORT_FIELDS: [BoardSortField; 5] = [
    BoardSortField::Priority,
    BoardSortField::CreatedAt,
    BoardSortField::UpdatedAt,
    BoardSortField::Title,
    BoardSortField::Project,
];

fn sort_field_key(field: BoardSortField) -> &'static str {
    match field {
        BoardSortField::Priority => "priority",
        BoardSortField::CreatedAt => "createdAt",
        BoardSortField::UpdatedAt => "updatedAt",
        BoardSortField::Title => "title",
        BoardSortField::Project => "project",
    }
}

fn direction_key(direction: BoardSortDirection) -> &'static str {
    match direction {
        BoardSortDirection::Asc => "asc",
        BoardSortDirection::Desc => "desc",
    }
}

/// 고른 기준을 켜고 끈다. 새 기준은 맨 뒤에 오름차순으로 쌓인다
pub(super) fn toggle_sort_field(
    preference: &BoardSortPreference,
    field: BoardSortField,
) -> BoardSortPreference {
    let mut keys = preference.keys.clone();
    match keys.iter().position(|key| key.field == field) {
        Some(index) => {
            keys.remove(index);
        }
        None => keys.push(BoardSortKey {
            field,
            direction: BoardSortDirection::Asc,
        }),
    }
    BoardSortPreference { keys }
}

pub(super) fn toggle_sort_direction(
    preference: &BoardSortPreference,
    field: BoardSortField,
) -> BoardSortPreference {
    let keys = preference
        .keys
        .iter()
        .map(|key| {
            if key.field != field {
                return *key;
            }
            let direction = match key.direction {
                BoardSortDirection::Asc => BoardSortDirection::Desc,
                BoardSortDirection::Desc => BoardSortDirection::Asc,
            };
            BoardSortKey { direction, ..*key }
        })
        .collect();
    BoardSortPreference { keys }
}

/// 고른 프로젝트를 먼저, 나머지는 원래 순서대로
pub(super) fn ordered_project_options(
    projects: &[Project],
    selected_ids: &[String],
    query: &str,
) -> Vec<Project> {
    let matching: Vec<&Project> = projects
        .iter()
        .filter(|project| matches_project_search(project, query))
        .collect();
    let (selected, others): (Vec<&Project>, Vec<&Project>) = matching
        .into_iter()
        .partition(|project| selected_ids.contains(&project.id));
    selected.into_iter().chain(others).cloned().collect()
}

/// 데스크톱 필터 버튼 글자
pub(super) fn desktop_filter_label(view: &BoardView, labels: &HeaderLabels) -> String {
    let options = view.desktop_options(labels);
    let selected: Vec<&(String, String)> = options
        .iter()
        .filter(|(value, _)| view.filters.selected_desktops.contains(value))
        .collect();
    match selected.as_slice() {
        [] => labels.board.translate("allDesktops"),
        [single] => single.1.clone(),
        many => labels
            .board
            .translate_with("selectedDesktops", &[("count", &many.len().to_string())]),
    }
}

/// 트리거 오른쪽 끝에 맞춰 아래로 펼친다(`absolute right-0 mt-1`)
/// 프로젝트 필터 팝오버 폭과 안내 줄 높이
const PROJECT_FILTER_WIDTH: f32 = 280.0;
const PROJECT_FILTER_FOOTER_HEIGHT: f32 = 32.0;

fn right_aligned_popover(panel: impl IntoElement) -> AnyElement {
    div()
        .absolute()
        .top_full()
        .right_0()
        .w_0()
        .child(
            deferred(
                gpui_kit::anchored()
                    .anchor(gpui_kit::Anchor::TopRight)
                    .snap_to_window()
                    .child(panel),
            )
            .with_priority(POPOVER_LAYER_PRIORITY),
        )
        .into_any_element()
}

pub(crate) fn popover_shell(theme: &ThemeTokens) -> gpui_kit::Div {
    div()
        .occlude()
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.surface)
        .shadow(box_shadows(&theme.shadow.md))
}

fn sort_option(
    theme: &ThemeTokens,
    id: &'static str,
    label: String,
    selected: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = theme.background.page;
    div()
        .id(id)
        .relative()
        .tab_index(0)
        .cursor_pointer()
        .rounded(radius::MD)
        .px(px(8.))
        .py(px(5.))
        .text_color(if selected {
            theme.brand.primary
        } else {
            theme.text.primary
        })
        .hover(move |style| style.bg(hover))
        .child(label.clone())
        .child(qa_target_layer(QaTargetDescription {
            role: "option",
            name: label.clone().into(),
            text: label.into(),
        }))
}

fn sort_menu(
    theme: &ThemeTokens,
    options: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    div().absolute().top_full().left_0().w_0().child(
        deferred(
            gpui_kit::anchored().snap_to_window().child(
                popover_shell(theme)
                    .p(px(4.))
                    .text_size(px(13.))
                    .children(options),
            ),
        )
        .with_priority(MODAL_LAYER_PRIORITY + 1),
    )
}

fn sort_select(
    theme: &ThemeTokens,
    id: String,
    label: String,
    accessible_name: &str,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(gpui_kit::SharedString::from(id))
        .relative()
        .tab_index(0)
        .cursor_pointer()
        .flex()
        .gap(px(8.))
        .items_center()
        .justify_between()
        .h(px(36.))
        .px(px(10.))
        .rounded(px(5.))
        .border_1()
        .border_color(theme.border.strong)
        .bg(theme.background.page)
        .text_color(theme.text.primary)
        .text_size(px(13.))
        .focus_visible({
            let accent = theme.brand.primary;
            move |style| style.border_color(accent)
        })
        .child(label.clone())
        .child(board_icon(
            BoardIcon::ChevronDown,
            theme.text.secondary,
            14.,
        ))
        .child(qa_button_layer(accessible_name, &label))
}

fn sort_icon(
    theme: &ThemeTokens,
    id: String,
    icon: BoardIcon,
    label: &str,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(gpui_kit::SharedString::from(id))
        .relative()
        .w(px(30.))
        .h(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .child(board_icon(icon, theme.text.secondary, 14.))
        .child(qa_button_layer(label, label))
}

fn checkbox(
    theme: &ThemeTokens,
    is_checked: bool,
    size: f32,
    rounded: gpui_kit::Pixels,
) -> gpui_kit::Div {
    let mark = div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(rounded)
        .border_1();
    if is_checked {
        mark.border_color(theme.brand.primary)
            .bg(theme.brand.primary)
            .child(board_icon_sized(
                BoardIcon::Check,
                theme.text.inverse,
                10.0,
                8.0,
            ))
    } else {
        mark.border_color(theme.border.default)
    }
}

/// `h-3.5 w-3.5 rounded-sm border border-border-strong`, 고르면 글자색 체크
pub(crate) fn desktop_checkbox(theme: &ThemeTokens, is_checked: bool) -> gpui_kit::Div {
    div()
        .size(px(14.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(2.0))
        .border_1()
        .border_color(theme.border.strong)
        .children(
            is_checked.then(|| board_icon_sized(BoardIcon::Check, theme.text.primary, 10.0, 8.0)),
        )
}

impl BoardView {
    /// `local` + 보드가 아는 SSH 호스트
    pub(super) fn desktop_options(&self, labels: &HeaderLabels) -> Vec<(String, String)> {
        let mut options = vec![("local".to_string(), labels.common.translate("local"))];
        if let Some(board) = self.board.as_ref() {
            options.extend(
                board
                    .catalog
                    .desktop_hosts(&board.ssh_hosts, &board.tasks)
                    .into_iter()
                    .map(|host| (desktop_key(Some(&host)), host)),
            );
        }
        options
    }

    fn filterable_projects(&self) -> Vec<Project> {
        let Some(board) = self.board.as_ref() else {
            return Vec::new();
        };
        let hosts = board.catalog.desktop_hosts(&board.ssh_hosts, &board.tasks);
        let active = pick_available_desktops(&self.filters.selected_desktops, &hosts);
        board.catalog.filterable_projects(&active)
    }

    pub(super) fn render_project_chips(&self, theme: &ThemeTokens) -> impl IntoElement + use<> {
        let (visible_names, hidden_count) = self.selected_project_chips();
        let name_colors = self
            .selected_project_displays()
            .into_iter()
            .map(|display| project_name_color(&display.color(), theme.background.surface))
            .collect::<Vec<_>>();
        let chip = |label: String, text_color: gpui_kit::Rgba| {
            div()
                .relative()
                .min_w_0()
                .max_w(px(120.))
                .rounded(radius::BASE)
                .bg(fade(theme.brand.primary, 0.1))
                .px(px(4.))
                .text_scale(text_scale::XS)
                .css_weight(500)
                .text_color(text_color)
                .child(div().truncate().child(label.clone()))
                .child(qa_text_layer("status", &label))
        };
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(2.))
            .children(
                visible_names
                    .into_iter()
                    .zip(name_colors)
                    .map(|(name, text_color)| chip(name, text_color)),
            )
            .children(
                (hidden_count > 0)
                    .then(|| chip(format!("+{hidden_count}"), theme.brand.accent_text).flex_none()),
            )
    }

    pub(super) fn render_project_filter_popover(
        &mut self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self.project_search.read(cx).text().to_string();
        let options = ordered_project_options(
            &self.filterable_projects(),
            self.filters
                .selected_project_ids
                .as_deref()
                .unwrap_or_default(),
            &query,
        );
        let highlight = self.popover_highlight.min(options.len());
        let displays = self
            .board
            .as_ref()
            .map(|board| board.catalog.displays.clone())
            .unwrap_or_default();
        let rows: Vec<AnyElement> = if options.is_empty() {
            vec![
                div()
                    .px(spacing(3.0))
                    .py(spacing(2.0))
                    .text_scale(text_scale::SM)
                    .text_color(theme.text.muted)
                    .child(Translator::new(self.locale(), "board").translate("allProjects"))
                    .into_any_element(),
            ]
        } else {
            options
                .iter()
                .enumerate()
                .map(|(index, project)| {
                    self.render_project_option(
                        theme,
                        project,
                        displays.get(&project.id),
                        index + 1 == highlight,
                        cx,
                    )
                })
                .collect()
        };
        let all_label = Translator::new(self.locale(), "board").translate("allProjects");
        let all_checked = self.all_projects_checked();
        let all = div()
            .id("all-project-options")
            .role(gpui_kit::Role::CheckBox)
            .aria_label(all_label.clone())
            .aria_toggled(all_checked.into())
            .flex()
            .items_center()
            .gap(px(8.))
            .text_scale(text_scale::SM)
            .text_color(theme.text.primary)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| this.toggle_all_projects(cx)))
            .child(checkbox(theme, all_checked, 16., radius::BASE))
            .child(all_label.clone())
            .child(selected_row_key(theme, ENTER_KEY_SYMBOL, highlight == 0))
            .child(qa_target_layer(QaTargetDescription {
                role: "option",
                name: all_label.clone().into(),
                text: all_label.into(),
            }));
        let all = selectable_row(theme, all, highlight == 0);
        let labels = Translator::new(self.locale(), "board");
        let selected_count = self
            .filters
            .selected_project_ids
            .as_ref()
            .map_or(self.filterable_projects().len(), |ids| ids.len());
        let footer = shortcut_hint_footer(theme, &labels.translate("projectFilterHint"))
            .h(px(PROJECT_FILTER_FOOTER_HEIGHT))
            .child(div().ml_auto().child(labels.translate_with(
                "projectFilterSelectedCount",
                &[("count", &selected_count.to_string())],
            )));
        let panel = popover_shell(theme)
            .id("board-project-filter-panel")
            .w(px(PROJECT_FILTER_WIDTH))
            .mt(px(4.0))
            .rounded(radius::LG)
            .overflow_hidden()
            .on_mouse_down_out(cx.listener(Self::close_popover_on_outside_press))
            .child(popup_search_field(theme, self.project_search.clone(), true))
            .child(
                popup_list_padding(
                    div()
                        .id("board-project-options")
                        .max_h(spacing(48.0))
                        .overflow_y_scroll()
                        .track_scroll(&self.project_options_scroll),
                )
                .child(all)
                .children(rows),
            )
            .child(footer);
        deferred(gpui_kit::anchored().snap_to_window().child(panel))
            .with_priority(POPOVER_LAYER_PRIORITY)
            .into_any_element()
    }

    fn render_project_option(
        &self,
        theme: &ThemeTokens,
        project: &Project,
        display: Option<&ProjectDisplay>,
        is_highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_checked = self
            .filters
            .selected_project_ids
            .as_ref()
            .is_none_or(|ids| ids.contains(&project.id));
        let project_id = project.id.clone();
        let project_color = display
            .map(ProjectDisplay::color)
            .unwrap_or_else(|| saved_project_color(project));
        let row = div()
            .id(gpui_kit::SharedString::from(format!(
                "project-option-{}",
                project.id
            )))
            .role(gpui_kit::Role::CheckBox)
            .aria_label(project.name.clone())
            .aria_toggled(is_checked.into())
            .flex()
            .items_center()
            .gap(spacing(2.0))
            .text_scale(text_scale::SM)
            .text_color(theme.text.primary)
            .cursor_pointer()
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.toggle_project_selection(&project_id, cx)),
            )
            .child(checkbox(theme, is_checked, 16.0, radius::BASE))
            .children(
                project
                    .icon_data_url
                    .as_ref()
                    .filter(|icon| !icon.is_empty())
                    .and(display)
                    .map(|display| project_marker(display, 14.0)),
            )
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .truncate()
                    .text_color(project_name_color(&project_color, theme.background.surface))
                    .child(project.name.clone())
                    .children(project.ssh_host.as_ref().map(|host| {
                        div()
                            .ml(spacing(1.0))
                            .text_color(theme.text.muted)
                            .child(format!("({host})"))
                    })),
            )
            .child(selected_row_key(theme, ENTER_KEY_SYMBOL, is_highlighted))
            .child(qa_target_layer(QaTargetDescription {
                role: "option",
                name: project.name.clone().into(),
                text: project.name.clone().into(),
            }));
        selectable_row(theme, row, is_highlighted).into_any_element()
    }

    fn all_projects_checked(&self) -> bool {
        self.filters
            .selected_project_ids
            .as_ref()
            .is_none_or(|ids| {
                let projects = self.filterable_projects();
                !projects.is_empty() && projects.iter().all(|p| ids.contains(&p.id))
            })
    }

    fn toggle_all_projects(&mut self, cx: &mut Context<Self>) {
        self.workspace.hidden_selection_id = self.workspace.selected_task_id.clone();
        self.filters.get_mut().selected_project_ids = self.all_projects_checked().then(Vec::new);
        self.sync_project_filter_query(cx);
        cx.notify();
    }

    pub(super) fn toggle_project_selection(&mut self, project_id: &str, cx: &mut Context<Self>) {
        let all: Vec<_> = self
            .filterable_projects()
            .into_iter()
            .map(|p| p.id)
            .collect();
        let mut selected = self
            .filters
            .selected_project_ids
            .clone()
            .unwrap_or_else(|| all.clone());
        if let Some(index) = selected.iter().position(|id| id == project_id) {
            selected.remove(index);
        } else {
            selected.push(project_id.to_string());
        }
        self.workspace.hidden_selection_id = self.workspace.selected_task_id.clone();
        self.filters.get_mut().selected_project_ids =
            if !all.is_empty() && all.iter().all(|id| selected.contains(id)) {
                None
            } else {
                Some(selected)
            };
        self.sync_project_filter_query(cx);
        cx.notify();
    }

    /// 프로젝트 필터 검색칸 ↑↓·Enter·Esc
    pub(super) fn handle_project_filter_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.project_search.read(cx).text().to_string();
        let options = ordered_project_options(
            &self.filterable_projects(),
            self.filters
                .selected_project_ids
                .as_deref()
                .unwrap_or_default(),
            &query,
        );
        let count = options.len() + 1;
        match key {
            // 키보드로 고른 항목은 목록 안에서 보이게 굴린다(TS `scrollIntoView({ block: "nearest" })`)
            "down" if count > 0 => {
                self.popover_highlight = (self.popover_highlight + 1) % count;
                self.project_options_scroll
                    .scroll_to_item(self.popover_highlight);
            }
            "up" if count > 0 => {
                self.popover_highlight = (self.popover_highlight + count - 1) % count;
                self.project_options_scroll
                    .scroll_to_item(self.popover_highlight);
            }
            "enter" => {
                if self.popover_highlight == 0 {
                    self.toggle_all_projects(cx);
                } else if let Some(project) = options.get(self.popover_highlight - 1) {
                    self.toggle_project_selection(&project.id, cx);
                }
            }
            "escape" => self.close_popover(window, cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn render_desktop_filter_popover(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let all_label = labels.board.translate("allDesktops");
        let mut rows = vec![(String::new(), all_label)];
        rows.extend(self.desktop_options(labels));
        let highlight = self.popover_highlight;
        let is_keyboard_focus = self.is_popover_keyboard_navigated;
        let row_elements = rows.into_iter().enumerate().map(|(index, (value, label))| {
            let is_checked = if value.is_empty() {
                self.filters.selected_desktops.is_empty()
            } else {
                self.filters.selected_desktops.contains(&value)
            };
            let hover_background = theme.background.page;
            let row = div()
                .id(gpui_kit::SharedString::from(format!("desktop-{index}")))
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
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_desktop(&value, cx)))
                .child(desktop_checkbox(theme, is_checked))
                .child(div().truncate().child(label.clone()))
                .child(qa_target_layer(QaTargetDescription {
                    role: "checkbox",
                    name: label.clone().into(),
                    text: label.into(),
                }));
            // 키보드로 옮겨 온 행에만 `focus-visible:outline-2 outline-border-strong`을 그린다
            if is_keyboard_focus && index == highlight {
                row.border_2().border_color(theme.border.strong)
            } else {
                row
            }
        });
        let dialog_label = labels.board.translate("desktopFilter");
        let panel = popover_shell(theme)
            .id("board-desktop-filter-panel")
            .track_focus(&self.popover_focus)
            .on_key_down(cx.listener(Self::handle_desktop_filter_key))
            .on_mouse_down_out(cx.listener(Self::close_popover_on_outside_press))
            .relative()
            .mt(px(4.0))
            .w(spacing(56.0))
            .max_h(spacing(64.0))
            .p(spacing(1.0))
            .children(row_elements)
            .child(qa_target_layer(QaTargetDescription {
                role: "dialog",
                name: dialog_label.into(),
                text: "".into(),
            }));
        right_aligned_popover(panel)
    }

    /// 빈 값은 "전체"다. 행 이름을 눌러도 선택이 바뀌고 메뉴는 열린 채 남는다
    pub(super) fn toggle_desktop(&mut self, desktop: &str, cx: &mut Context<Self>) {
        let mut desktops = self.filters.selected_desktops.clone();
        if desktop.is_empty() {
            desktops.clear();
        } else if let Some(index) = desktops.iter().position(|value| value == desktop) {
            desktops.remove(index);
        } else {
            desktops.push(desktop.to_string());
        }
        self.change_desktop_filter(desktops, cx);
    }

    /// 데스크톱 필터를 바꾸면 다른 데스크톱 프로젝트의 선택을 지워, 숨은 선택이 보드를 비우지 않게 한다
    pub(super) fn change_desktop_filter(&mut self, desktops: Vec<String>, cx: &mut Context<Self>) {
        self.workspace.hidden_selection_id = self.workspace.selected_task_id.clone();
        self.filters.get_mut().selected_desktops = desktops;
        if let Some(board) = self.board.as_ref() {
            let hosts = board.catalog.desktop_hosts(&board.ssh_hosts, &board.tasks);
            let active = pick_available_desktops(&self.filters.selected_desktops, &hosts);
            let catalog = &board.catalog;
            if let Some(ids) = self.filters.get_mut().selected_project_ids.as_mut()
                && !ids.is_empty()
            {
                ids.retain(|project_id| {
                    let host = catalog
                        .by_id
                        .get(project_id)
                        .and_then(|project| project.ssh_host.as_deref());
                    super::task_filters::is_on_desktops(host, &active)
                });
                if ids.is_empty() {
                    self.filters.get_mut().selected_project_ids = None;
                }
            }
            self.sync_project_filter_query(cx);
        }
        cx.notify();
    }

    fn handle_desktop_filter_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let labels = HeaderLabels::new(self.locale());
        let options = self.desktop_options(&labels);
        let count = options.len() + 1;
        match event.keystroke.key.as_str() {
            "down" => self.popover_highlight = (self.popover_highlight + 1) % count,
            "up" => self.popover_highlight = (self.popover_highlight + count - 1) % count,
            "enter" | "space" => {
                let value = match self.popover_highlight {
                    0 => String::new(),
                    index => options[index - 1].0.clone(),
                };
                self.toggle_desktop(&value, cx);
            }
            "escape" => self.close_popover(window, cx),
            _ => return,
        }
        self.is_popover_keyboard_navigated = true;
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn render_sort_dialog(
        &self,
        theme: &ThemeTokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::components::button::{Button, ButtonSize, ButtonVariant};
        let labels = HeaderLabels::new(self.locale());
        let sort = &labels.sort;
        let keys = &self.sort_draft.as_ref().expect("open sort dialog").keys;
        let title = sort.translate("title");
        let close = labels.common.translate("close");
        let header = div()
            .flex()
            .h(px(57.))
            .flex_none()
            .items_center()
            .justify_between()
            .px(px(17.))
            .border_b_1()
            .border_color(theme.border.default)
            .child(
                div()
                    .text_size(px(16.))
                    .css_weight(700)
                    .child(title.clone()),
            )
            .child(
                div()
                    .id("close-sort")
                    .relative()
                    .size(px(32.))
                    .tab_index(0)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, window, cx| this.close_popover(window, cx)))
                    .child(board_icon(BoardIcon::Close, theme.text.muted, 16.))
                    .child(qa_button_layer(&close, &close)),
            );
        let mut body = div().p(px(18.)).flex().flex_col().child(
            div()
                .mb(px(10.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(theme.text.secondary)
                .child(sort.translate(if keys.is_empty() {
                    "defaultHint"
                } else {
                    "ruleHint"
                })),
        );
        for (index, key) in keys.iter().copied().enumerate() {
            body = body.child(self.render_sort_key_row(theme, sort, index, keys.len(), key, cx));
        }
        let mut tools = div()
            .mt(px(10.))
            .flex()
            .items_center()
            .justify_between()
            .min_h(px(36.));
        if keys.len() < SORT_FIELDS.len() {
            let mut add = sort_select(
                theme,
                "sort-add".to_string(),
                sort.translate("add"),
                &sort.translate("add"),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle_sort_menu(SortMenu::Add, cx)));
            if self.sort_menu == Some(SortMenu::Add) {
                let options = SORT_FIELDS
                    .into_iter()
                    .filter(|field| !keys.iter().any(|key| key.field == *field))
                    .map(|field| {
                        let name = sort_field_key(field);
                        sort_option(
                            theme,
                            name,
                            sort.translate(&format!("fields.{name}")),
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.sort_menu = None;
                            this.update_sort(|preference| toggle_sort_field(preference, field), cx);
                            cx.stop_propagation();
                        }))
                    });
                add = add.child(sort_menu(theme, options));
            }
            tools = tools.child(add);
        }
        if !keys.is_empty() {
            tools = tools.child(
                div()
                    .id("sort-clear")
                    .relative()
                    .tab_index(0)
                    .cursor_pointer()
                    .px(px(8.))
                    .text_size(px(12.))
                    .text_color(theme.text.secondary)
                    .child(sort.translate("reset"))
                    .child(qa_button_layer(
                        &sort.translate("reset"),
                        &sort.translate("reset"),
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sort_menu = None;
                        this.update_sort(|_| BoardSortPreference::default(), cx)
                    })),
            );
        }
        body = body.child(tools);
        let actions = div()
            .mt(px(14.))
            .h(px(36.))
            .flex()
            .justify_end()
            .items_center()
            .gap(px(7.))
            .child(
                Button::new("sort-cancel", labels.common.translate("cancel"))
                    .size(ButtonSize::Small)
                    .on_click(cx.listener(|this, _, window, cx| this.close_popover(window, cx))),
            )
            .child(
                Button::new("sort-done", labels.common.translate("apply"))
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.apply_sort(window, cx))),
            );
        let panel = popover_shell(theme)
            .id("board-sort-panel")
            .relative()
            .flex()
            .flex_col()
            .w(px(470.).min(window.viewport_size().width - px(28.)))
            .max_h(window.viewport_size().height * 0.85)
            .rounded(px(11.))
            .track_focus(&self.popover_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    if this.sort_menu.take().is_some() {
                        cx.notify();
                    } else {
                        this.close_popover(window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(header)
            .child(
                div()
                    .id("sort-dialog-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body.child(actions)),
            )
            .child(qa_target_layer(QaTargetDescription {
                role: "dialog",
                name: title.clone().into(),
                text: title.into(),
            }));
        div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("board-sort-backdrop")
                    .absolute()
                    .inset_0()
                    .on_any_mouse_down(cx.listener(|this, _, window, cx| {
                        this.close_popover(window, cx);
                    })),
            )
            .child(panel)
            .into_any_element()
    }

    fn toggle_sort_menu(&mut self, menu: SortMenu, cx: &mut Context<Self>) {
        self.sort_menu = (self.sort_menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    fn render_sort_key_row(
        &self,
        theme: &ThemeTokens,
        sort: &Translator,
        index: usize,
        count: usize,
        key: BoardSortKey,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let field = key.field;
        let name = sort_field_key(field);
        let field_label = sort.translate(&format!("fields.{name}"));
        let direction = sort.translate(&format!(
            "directions.{name}.{}",
            direction_key(key.direction)
        ));
        let mut direction_select =
            sort_select(
                theme,
                format!("sort-direction-{name}"),
                direction.clone(),
                &sort.translate_with(
                    "toggleDirection",
                    &[("field", &field_label), ("direction", &direction)],
                ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_sort_menu(SortMenu::Direction(field), cx)
            }));
        if self.sort_menu == Some(SortMenu::Direction(field)) {
            let options = [BoardSortDirection::Asc, BoardSortDirection::Desc]
                .into_iter()
                .map(|direction| {
                    let label =
                        sort.translate(&format!("directions.{name}.{}", direction_key(direction)));
                    sort_option(
                        theme,
                        direction_key(direction),
                        label,
                        direction == key.direction,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sort_menu = None;
                        if direction == key.direction {
                            cx.notify();
                        } else {
                            this.update_sort(
                                |preference| toggle_sort_direction(preference, field),
                                cx,
                            );
                        }
                        cx.stop_propagation();
                    }))
                });
            direction_select = direction_select.child(sort_menu(theme, options));
        }
        let row = div()
            .flex()
            .h(px(49.))
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(theme.border.default)
            .child(
                div()
                    .w(px(18.))
                    .text_center()
                    .text_color(theme.text.muted)
                    .child((index + 1).to_string()),
            )
            .child(div().flex_1().css_weight(600).child(field_label.clone()))
            .child(direction_select);
        let mut controls = div().flex().gap(px(2.));
        for (id, icon, destination) in [
            ("moveUp", BoardIcon::ArrowUp, index.checked_sub(1)),
            (
                "moveDown",
                BoardIcon::ArrowDown,
                (index + 1 < count).then_some(index + 1),
            ),
        ] {
            let label = format!("{} {}", field_label, sort.translate(id));
            let mut button = sort_icon(theme, format!("{name}-{id}"), icon, &label);
            if let Some(to) = destination {
                button = button.tab_index(0).cursor_pointer().on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.sort_menu = None;
                        this.update_sort(
                            |preference| {
                                let mut draft = preference.clone();
                                draft.keys.swap(index, to);
                                draft
                            },
                            cx,
                        );
                    },
                ));
            } else {
                button = button.opacity(0.32);
            }
            controls = controls.child(button);
        }
        row.child(
            controls.child(
                sort_icon(
                    theme,
                    format!("sort-remove-{name}"),
                    BoardIcon::Close,
                    &sort.translate_with("removeField", &[("field", &field_label)]),
                )
                .tab_index(0)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sort_menu = None;
                    this.update_sort(|preference| toggle_sort_field(preference, field), cx)
                })),
            ),
        )
        .into_any_element()
    }

    /// 정렬 설정을 바꾸고 AppSettings `board_sort_preference`에 남긴다
    pub(super) fn update_sort(
        &mut self,
        change: impl FnOnce(&BoardSortPreference) -> BoardSortPreference,
        cx: &mut Context<Self>,
    ) {
        if let Some(draft) = self.sort_draft.as_mut() {
            *draft = change(draft);
            cx.notify();
        }
    }

    fn apply_sort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.sort_draft.take() else {
            return;
        };
        self.close_popover(window, cx);
        let Some(board) = self.board.get_mut().as_mut() else {
            return;
        };
        if board.sort_preference == draft {
            return;
        }
        board.sort_preference = draft;
        if let Some(services) = &self.services {
            let save = services.save_board_sort_preference(board.sort_preference.clone(), cx);
            detach_setting_save(save, "board sort", cx);
        }
        cx.notify();
    }

    /// 화면에 늘어놓을 열(필터·정렬 적용). 보드·필터·언어가 그대로면 앞서 만든 열을 다시 쓴다
    pub(super) fn displayed_tasks(&self) -> Rc<kanvibe_services::kanban::TasksByStatus> {
        let inputs = (
            self.board.revision(),
            self.filters.revision(),
            self.locale(),
        );
        self.displayed_tasks_cache.get_or_build(inputs, || {
            let Some(board) = self.board.as_ref() else {
                return Default::default();
            };
            let hosts = board.catalog.desktop_hosts(&board.ssh_hosts, &board.tasks);
            super::board_model::displayed_tasks(
                &board.tasks,
                &self.filters,
                &board.catalog,
                &hosts,
                &board.sort_preference,
                &crate::text_collation::LocaleCollator::for_locale(self.locale()),
            )
        })
    }

    /// 지금 보이는 카드 수(열 순서대로)
    pub(super) fn visible_card_ids(&self) -> Vec<Vec<String>> {
        let displayed = self.displayed_tasks();
        self.filters
            .status_order()
            .iter()
            .copied()
            .map(|status| {
                if self.collapsed_columns.contains(&status) {
                    return Vec::new();
                }
                column(&displayed, status)
                    .iter()
                    .map(|task| task.id.clone())
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::board::task_filters::tests::project;

    fn fields(preference: &BoardSortPreference) -> Vec<(BoardSortField, BoardSortDirection)> {
        preference
            .keys
            .iter()
            .map(|key| (key.field, key.direction))
            .collect()
    }

    #[test]
    fn picked_fields_stack_in_ascending_order() {
        let first = toggle_sort_field(&BoardSortPreference::default(), BoardSortField::Priority);
        let second = toggle_sort_field(&first, BoardSortField::Title);
        assert_eq!(
            fields(&second),
            [
                (BoardSortField::Priority, BoardSortDirection::Asc),
                (BoardSortField::Title, BoardSortDirection::Asc)
            ]
        );
    }

    #[test]
    fn picking_a_chosen_field_again_removes_it() {
        let picked = toggle_sort_field(&BoardSortPreference::default(), BoardSortField::Priority);
        assert!(
            toggle_sort_field(&picked, BoardSortField::Priority)
                .keys
                .is_empty()
        );
    }

    #[test]
    fn direction_toggles_for_the_chosen_field_only() {
        let picked = toggle_sort_field(
            &toggle_sort_field(&BoardSortPreference::default(), BoardSortField::Priority),
            BoardSortField::Title,
        );
        let flipped = toggle_sort_direction(&picked, BoardSortField::Title);
        assert_eq!(
            fields(&flipped),
            [
                (BoardSortField::Priority, BoardSortDirection::Asc),
                (BoardSortField::Title, BoardSortDirection::Desc)
            ]
        );
    }

    #[test]
    fn remote_projects_match_by_ssh_host() {
        let remote = Project {
            ssh_host: Some("devbox".into()),
            ..project("api")
        };
        assert!(matches_project_search(&remote, "devb"));
        assert!(!matches_project_search(&project("api"), "devb"));
    }

    #[test]
    fn projects_match_by_repo_path() {
        assert!(matches_project_search(&project("api"), "/repo/a"));
    }

    #[test]
    fn selected_projects_are_listed_first() {
        let projects = [project("a"), project("b"), project("c")];
        let ordered = ordered_project_options(&projects, &["c".to_string()], "");
        let ids: Vec<_> = ordered.iter().map(|project| project.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }
}
