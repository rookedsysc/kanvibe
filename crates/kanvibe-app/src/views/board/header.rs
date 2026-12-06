//! 칸반 도구 모음과 셸·리스트에서 공유하는 보드 컨트롤.

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Context, Div, InteractiveElement, IntoElement, ParentElement, Rgba, Stateful,
    StatefulInteractiveElement, Styled, div, px, svg,
};
use kanvibe_domain::i18n::{Locale, Translator};

use super::header_popovers::desktop_filter_label;
use super::{BoardView, HeaderPopover};
use crate::assets::icon_paths;
use crate::components::TailwindText;
use crate::components::tooltip::text_tooltip;
use crate::shortcuts::OpenTaskSearch;
use crate::theme::{ThemeTokens, radius, text_scale};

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
        let stacked = window_width < 920.;
        let tools = self.render_filter_toolbar(theme, &labels, window_width < 550., cx);
        let bar = div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .px(px(if stacked { 8. } else { 16. }))
            .py(px(5.))
            .border_b_1()
            .border_color(theme.border.default);
        let bar = if stacked {
            bar.flex_col()
        } else {
            bar.items_center().justify_between()
        };
        bar.child(
            div()
                .id("board-status-tabs")
                .min_w_0()
                .overflow_x_scroll()
                .child(statuses),
        )
        .child(tools)
    }

    pub(super) fn render_filter_toolbar(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        dense: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.render_search_filters(theme, labels, dense, cx)
            .child(self.render_sort_button(theme, labels, dense, cx))
    }

    pub(super) fn render_search_filters(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        dense: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(if dense { 4. } else { 6. }))
            .child(self.render_search_button(theme))
            .child(self.render_project_filter(theme, labels, dense, cx))
            .child(self.render_desktop_filter(theme, labels, dense, cx))
    }

    pub(super) fn render_search_button(&self, theme: &ThemeTokens) -> Stateful<Div> {
        let label = Translator::new(self.locale(), "board.shell").translate("search");
        toolbar_button("board-open-search", &label, theme)
            .w(px(28.))
            .px_0()
            .child(tool_icon("icons/search.svg", theme.text.secondary))
            .child(qa_button_layer(&label, ""))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenTaskSearch), cx))
    }

    pub(super) fn render_project_filter(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        dense: bool,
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
        let names = self.selected_project_names();
        let label = if names.is_empty() {
            placeholder.clone()
        } else {
            names.join(", ")
        };
        let content = if names.is_empty() {
            div()
                .min_w_0()
                .truncate()
                .child(placeholder.clone())
                .into_any_element()
        } else if dense {
            let mut summary = names[0].clone();
            if names.len() > 1 {
                summary.push_str(&format!(" +{}", names.len() - 1));
            }
            div().min_w_0().truncate().child(summary).into_any_element()
        } else {
            self.render_project_chips(theme).into_any_element()
        };
        let open = self.open_popover == Some(HeaderPopover::ProjectFilter);
        let button = toolbar_button("board-project-filter", &label, theme)
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .aria_expanded(open)
            .when(open, |el| {
                el.border_color(theme.brand.primary)
                    .child(self.popover_trigger_bounds.layer())
            })
            .when(self.filters.selected_project_ids.is_some(), |el| {
                el.text_color(theme.brand.accent_text)
            })
            .child(tool_icon("icons/folder.svg", theme.text.secondary))
            .child(content)
            .when(!dense, |el| el.child(chevron(theme)))
            .child(qa_button_layer(&placeholder, &label))
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(HeaderPopover::ProjectFilter, window, cx)
            }));
        div()
            .relative()
            .min_w_0()
            .w(px(if dense { 110. } else { 150. }))
            .child(button)
            .children(open.then(|| self.render_project_filter_popover(theme, cx)))
    }

    pub(super) fn render_desktop_filter(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        dense: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = desktop_filter_label(self, labels);
        let aria_label = labels.board.translate("desktopFilter");
        let open = self.open_popover == Some(HeaderPopover::DesktopFilter);
        let button = toolbar_button("board-desktop-filter", &label, theme)
            .aria_label(aria_label.clone())
            .aria_expanded(open)
            .w_full()
            .min_w_0()
            .when(open, |el| {
                el.border_color(theme.brand.primary)
                    .child(self.popover_trigger_bounds.layer())
            })
            .when(!self.filters.selected_desktops.is_empty(), |el| {
                el.text_color(theme.brand.accent_text)
            })
            .child(tool_icon(icon_paths::MONITOR, theme.text.secondary))
            .child(div().min_w_0().truncate().child(label.clone()))
            .when(!dense, |el| el.child(chevron(theme)))
            .child(qa_button_layer(&aria_label, &label))
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(HeaderPopover::DesktopFilter, window, cx)
            }));
        div()
            .relative()
            .min_w_0()
            .w(px(if dense { 110. } else { 140. }))
            .child(button)
            .children(open.then(|| self.render_desktop_filter_popover(theme, labels, cx)))
    }

    fn render_sort_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.sort.translate("label");
        let count = self
            .board
            .as_ref()
            .map_or(0, |board| board.sort_preference.keys.len());
        let text = if count == 0 {
            label.clone()
        } else {
            format!("{label} {count}")
        };
        let color = if count == 0 {
            theme.text.secondary
        } else {
            theme.brand.accent_text
        };
        toolbar_button("board-sort", &text, theme)
            .flex_none()
            .text_color(color)
            .aria_expanded(self.open_popover == Some(HeaderPopover::Sort))
            .when(compact, |el| el.w(px(28.)).px_0())
            .child(tool_icon(icon_paths::SORT_LINES, color))
            .children((!compact).then(|| text.clone()))
            .child(qa_button_layer(&label, &text))
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_popover(HeaderPopover::Sort, window, cx)
            }))
    }

    pub(super) fn render_scan_button(
        &self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.settings.translate("scanTitle");
        toolbar_button("board-scan", &label, theme)
            .flex_none()
            .when(compact, |el| el.w(px(28.)).px_0())
            .child(tool_icon(icon_paths::FOLDER_PLUS, theme.text.secondary))
            .children((!compact).then(|| label.clone()))
            .child(qa_button_layer(&label, &label))
            .on_click(cx.listener(|this, _, window, cx| this.open_project_registry(window, cx)))
    }

    pub(super) fn render_new_task_button(
        &self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.board.translate("newTask");
        toolbar_button("board-new-task", &label, theme)
            .flex_none()
            .when(compact, |el| el.w(px(28.)).px_0())
            .child(tool_icon("icons/plus.svg", theme.text.secondary))
            .children((!compact).then(|| label.trim_start_matches("+ ").to_owned()))
            .child(qa_button_layer(&label, &label))
            .on_click(cx.listener(|this, _, window, cx| this.open_create_task(None, window, cx)))
    }

    pub(super) fn render_settings_button(
        &mut self,
        theme: &ThemeTokens,
        labels: &HeaderLabels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = labels.common.translate("settings");
        toolbar_button("board-settings", &label, theme)
            .w(px(28.))
            .px_0()
            .flex_none()
            .child(tool_icon(icon_paths::SETTINGS, theme.text.secondary))
            .child(qa_button_layer(&label, ""))
            .on_click(cx.listener(|this, _, window, cx| {
                let navigator = this.screen.navigator.clone();
                let focus = window.focused(cx);
                cx.defer(move |cx| navigator.open_settings(focus, cx));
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

pub(super) fn chevron(theme: &ThemeTokens) -> impl IntoElement {
    svg()
        .path(icon_paths::CHEVRON_DOWN_SMALL)
        .size(px(12.0))
        .ml_auto()
        .flex_none()
        .text_color(theme.text.muted)
}

pub(super) fn toolbar_button(id: &'static str, label: &str, theme: &ThemeTokens) -> Stateful<Div> {
    let border = theme.border.strong;
    let ring = crate::components::focus_ring(theme);
    div()
        .id(id)
        .relative()
        .role(gpui_kit::Role::Button)
        .aria_label(label.to_owned())
        .tab_index(0)
        .focus_visible(move |style| style.shadow(ring))
        .tooltip(text_tooltip(label.to_owned()))
        .cursor_pointer()
        .flex()
        .h(px(28.))
        .items_center()
        .justify_center()
        .gap(px(5.))
        .px(px(8.))
        .rounded(radius::MD)
        .border_1()
        .border_color(theme.border.default)
        .bg(theme.background.surface)
        .text_scale(text_scale::XS)
        .text_color(theme.text.secondary)
        .hover(move |style| style.border_color(border))
}

pub(super) fn tool_icon(path: &'static str, color: Rgba) -> impl IntoElement {
    svg().path(path).flex_none().size(px(15.)).text_color(color)
}
