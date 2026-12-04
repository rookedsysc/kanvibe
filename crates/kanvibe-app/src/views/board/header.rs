//! 칸반 도구 모음과 셸·리스트에서 공유하는 보드 컨트롤.

use gpui_kit::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, ParentElement, Rgba, Stateful,
    StatefulInteractiveElement, Styled, div, px, svg,
};
use kanvibe_domain::i18n::{Locale, Translator};

use super::header_popovers::desktop_filter_label;
use super::task_filters::TaskKindFilter;
use super::{BoardView, HeaderPopover};
use crate::assets::icon_paths;
use crate::components::{TailwindText, box_shadows};
use crate::theme::{ThemeTokens, radius, spacing, text_scale};

pub(super) struct HeaderLabels {
    pub board: Translator,
    pub settings: Translator,
    pub common: Translator,
    pub sort: Translator,
}

impl HeaderLabels {
    pub fn new(locale: Locale) -> Self {
        Self {
            board: Translator::new(locale, "board"),
            settings: Translator::new(locale, "settings"),
            common: Translator::new(locale, "common"),
            sort: Translator::new(locale, "board.sort"),
        }
    }
}

pub(super) use crate::qa::targets::{qa_button_layer, qa_text_layer};

impl BoardView {
    pub(super) fn render_board_header(
        &mut self,
        theme: &ThemeTokens,
        window_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let labels = HeaderLabels::new(self.locale());
        let statuses = self.render_status_filter(theme, cx);
        let compact = window_width <= 480.;
        let sort = self.render_sort_button(theme, &labels, compact, cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(if window_width <= 650. { 6. } else { 20. }))
            .min_h(px(38.))
            .border_b_1()
            .border_color(theme.border.default)
            .child(
                div()
                    .id("board-status-tabs")
                    .min_w_0()
                    .overflow_x_scroll()
                    .child(statuses),
            )
            .child(sort)
    }

    pub(super) fn render_task_kind_filter(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let active_filter = self.filters.task_kind;
        let buttons = TaskKindFilter::ORDER.into_iter().map(|filter| {
            let label = labels
                .board
                .translate(&format!("taskKindFilter.options.{}", filter.as_str()));
            let is_active = filter == active_filter;
            let button = div()
                .id(filter.as_str())
                .role(gpui_kit::Role::Button)
                .aria_toggled(is_active.into())
                .tab_index(0)
                .focus_visible({
                    let ring = crate::components::focus_ring(theme);
                    move |s| s.shadow(ring)
                })
                .relative()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .rounded(radius::BASE)
                .text_scale(text_scale::SM)
                .css_weight(500)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.set_task_kind_filter(filter, cx)))
                .child(label.clone())
                .child(qa_button_layer(&label, &label));
            if is_active {
                button
                    .bg(theme.brand.primary)
                    .text_color(theme.text.inverse)
                    .shadow(box_shadows(&theme.shadow.sm))
            } else {
                let hover_background = theme.background.surface;
                let hover_text = theme.text.primary;
                button
                    .text_color(theme.text.secondary)
                    .hover(move |style| style.bg(hover_background).text_color(hover_text))
            }
        });
        div()
            .flex()
            .h(px(34.0))
            .w_full()
            .flex_none()
            .rounded(radius::MD)
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.page)
            .p(px(2.0))
            .children(buttons)
    }

    pub(super) fn render_project_filter(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let placeholder = labels.board.translate(
            if self
                .filters
                .selected_project_ids
                .as_ref()
                .is_some_and(Vec::is_empty)
            {
                "noProjectsSelected"
            } else {
                "allProjects"
            },
        );
        let selected_names = self.selected_project_names();
        let trigger_text = if selected_names.is_empty() {
            placeholder.clone()
        } else {
            selected_names.join(", ")
        };
        let content: AnyElement = if selected_names.is_empty() {
            div()
                .px(spacing(1.0))
                .text_scale(text_scale::SM)
                .text_color(theme.text.muted)
                .child(placeholder.clone())
                .into_any_element()
        } else {
            self.render_project_chips(theme).into_any_element()
        };
        let is_open = self.open_popover == Some(HeaderPopover::ProjectFilter);
        let popover = is_open.then(|| self.render_project_filter_popover(theme, cx));
        let trigger_border = if is_open {
            theme.brand.primary
        } else {
            theme.border.default
        };
        div()
            .w_full()
            .relative()
            .child(
                div()
                    .id("board-project-filter")
                    .role(gpui_kit::Role::Button)
                    .aria_label(trigger_text.clone())
                    .aria_expanded(is_open)
                    .tab_index(0)
                    .focus_visible({
                        let ring = crate::components::focus_ring(theme);
                        move |s| s.shadow(ring)
                    })
                    .relative()
                    .w_full()
                    .px(spacing(2.0))
                    .py(spacing(1.0))
                    .min_h(px(34.0))
                    .bg(theme.background.page)
                    .border_1()
                    .border_color(trigger_border)
                    .rounded(radius::MD)
                    .text_color(theme.text.primary)
                    .flex()
                    .items_center()
                    .gap(spacing(1.0))
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_popover(HeaderPopover::ProjectFilter, window, cx)
                    }))
                    .child(content)
                    .child(chevron(theme))
                    .child(qa_button_layer(&placeholder, &trigger_text)),
            )
            .children(popover)
    }

    pub(super) fn render_desktop_filter(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = desktop_filter_label(self, labels);
        let aria_label = labels.board.translate("desktopFilter");
        let popover = (self.open_popover == Some(HeaderPopover::DesktopFilter))
            .then(|| self.render_desktop_filter_popover(theme, labels, cx));
        div()
            .relative()
            .w_full()
            .flex_none()
            .child(
                div()
                    .id("board-desktop-filter")
                    .role(gpui_kit::Role::Button)
                    .aria_label(aria_label.clone())
                    .aria_expanded(self.open_popover == Some(HeaderPopover::DesktopFilter))
                    .tab_index(0)
                    .focus_visible({
                        let ring = crate::components::focus_ring(theme);
                        move |s| s.shadow(ring)
                    })
                    .relative()
                    .flex()
                    .h(px(34.0))
                    .w_full()
                    .items_center()
                    .gap(spacing(2.0))
                    .rounded(radius::MD)
                    .border_1()
                    .border_color(theme.border.default)
                    .bg(theme.background.page)
                    .px(spacing(3.0))
                    .text_scale(text_scale::SM)
                    .text_color(theme.text.primary)
                    .cursor_pointer()
                    .hover({
                        let hover_border = theme.border.strong;
                        move |style| style.border_color(hover_border)
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_popover(HeaderPopover::DesktopFilter, window, cx)
                    }))
                    .child(
                        svg()
                            .path(icon_paths::MONITOR)
                            .size(px(16.0))
                            .flex_none()
                            .text_color(theme.text.muted),
                    )
                    .child(div().min_w_0().truncate().child(label.clone()))
                    .child(chevron(theme))
                    .child(qa_button_layer(&aria_label, &label)),
            )
            .children(popover)
    }

    pub(super) fn render_sort_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.sort.translate("label");
        let active_count = self
            .board
            .as_ref()
            .map(|board| board.sort_preference.keys.len())
            .unwrap_or(0);
        let text = if active_count == 0 {
            label.clone()
        } else {
            format!("{label} {active_count}")
        };
        let color = if active_count == 0 {
            theme.text.secondary
        } else {
            theme.brand.accent_text
        };
        let ring = crate::components::focus_ring(theme);
        div()
            .id("board-sort")
            .role(gpui_kit::Role::Button)
            .aria_label(text.clone())
            .tab_index(0)
            .focus_visible(move |style| style.shadow(ring))
            .relative()
            .flex()
            .flex_none()
            .h(px(if compact { 34. } else { 28. }))
            .justify_center()
            .items_center()
            .gap(px(5.))
            .rounded(radius::MD)
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .px(px(10.))
            .text_scale(text_scale::XS)
            .text_color(color)
            .cursor_pointer()
            .hover({
                let border = theme.border.strong;
                move |s| s.border_color(border)
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(HeaderPopover::Sort, window, cx)
            }))
            .child(
                svg()
                    .path(icon_paths::SORT_LINES)
                    .size(px(16.))
                    .flex_none()
                    .text_color(color),
            )
            .children((!compact).then(|| text.clone()))
            .child(qa_button_layer(&label, &text))
    }

    pub(super) fn render_scan_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.settings.translate("scanTitle");
        let hover_border = theme.brand.primary;
        let ring = crate::components::focus_ring(theme);
        div()
            .id("board-scan")
            .role(gpui_kit::Role::Button)
            .aria_label(label.clone())
            .tab_index(0)
            .focus_visible(move |style| style.shadow(ring))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .p(px(6.))
            .rounded(radius::MD)
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .text_color(theme.text.primary)
            .cursor_pointer()
            .hover(move |style| style.border_color(hover_border))
            .child(
                svg()
                    .path(icon_paths::FOLDER_PLUS)
                    .size(px(20.))
                    .flex_none()
                    .text_color(theme.text.secondary),
            )
            .child(label.clone())
            .child(qa_button_layer(&label, &label))
            .on_click(cx.listener(|this, _, window, cx| this.open_project_registry(window, cx)))
    }

    pub(super) fn render_new_task_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.board.translate("newTask");
        let hover = theme.brand.hover;
        div()
            .id("board-new-task")
            .relative()
            .flex_none()
            .px(spacing(4.0))
            .py(px(6.0))
            .text_scale(text_scale::SM)
            .css_weight(500)
            .bg(theme.brand.primary)
            .hover(move |style| style.bg(hover))
            .text_color(theme.text.inverse)
            .rounded(radius::MD)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| this.open_create_task(None, window, cx)))
            .child(label.clone())
            .child(qa_button_layer(&label, &label))
    }

    pub(super) fn render_settings_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let hover_border = theme.border.default;
        let hover_background = theme.background.page;
        icon_button(
            "board-settings",
            icon_paths::SETTINGS,
            labels.common.translate("settings"),
            theme.text.muted,
        )
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .hover(move |style| style.border_color(hover_border).bg(hover_background))
        .on_click(cx.listener(|this, _, window, cx| {
            let navigator = this.screen.navigator.clone();
            navigator.open_settings(window.focused(cx), cx);
        }))
    }

    pub(super) fn render_notification_button(&self) -> impl IntoElement + use<> {
        self.notification_center.clone()
    }
}

/// 렌더러가 macOS로 판정한 데스크톱 앱인지(플랫폼은 앱 공용 판정을 따른다)
pub(super) fn is_mac_titlebar_layout(cx: &App) -> bool {
    cx.global::<crate::services::AppServices>()
        .shortcut_platform
        == kanvibe_domain::platform::ShortcutPlatform::Mac
}

fn chevron(theme: &ThemeTokens) -> impl IntoElement {
    svg()
        .path(icon_paths::CHEVRON_DOWN_SMALL)
        .size(px(12.0))
        .ml_auto()
        .flex_none()
        .text_color(theme.text.muted)
}

/// `p-1.5 rounded-md` 아이콘 버튼(20px SVG)
fn icon_button(
    id: &'static str,
    icon_path: &'static str,
    label: String,
    icon_color: Rgba,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex_none()
        .rounded(radius::MD)
        .p(px(6.0))
        .cursor_pointer()
        .child(svg().path(icon_path).size(px(20.0)).text_color(icon_color))
        .child(qa_button_layer(&label, ""))
}
