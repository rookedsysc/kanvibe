use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};
use kanvibe_domain::i18n::Translator;

use super::{
    BoardView, BoardViewMode, board_model,
    header::{HeaderLabels, is_mac_titlebar_layout, tool_icon, toolbar_button},
};
use crate::{qa::targets::qa_button_layer, theme::ThemeTokens};

impl BoardView {
    pub(super) fn show_destination(&mut self, mode: BoardViewMode, cx: &mut Context<Self>) {
        if self.view_mode == mode && self.route_content.is_none() && !self.is_project_manager {
            return;
        }
        let navigator = self.screen.navigator.clone();
        cx.defer(move |cx| navigator.navigate(mode.href(), cx));
    }

    pub(super) fn render_shell(
        &mut self,
        content: AnyElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<ThemeTokens>();
        self.watch_header_usage(window, cx);
        let labels = HeaderLabels::new(self.locale());
        let dark = theme.mode == crate::theme::ThemeMode::Dark;
        let header_bg = if dark {
            gpui_kit::rgb(0x151619)
        } else {
            theme.background.page
        };
        let shell = Translator::new(self.locale(), "board.shell");
        let is_detail = matches!(
            self.screen.route.route,
            crate::routes::AppRoute::TaskDetail { .. }
        );
        let wide_list = !self.is_project_manager
            && matches!(self.screen.route.route, crate::routes::AppRoute::Board)
            && self.view_mode == BoardViewMode::Workspace
            && window.viewport_size().width >= px(super::workspace::LIST_SPLIT_WIDTH);
        let selected =
            if let crate::routes::AppRoute::TaskDetail { task_id } = &self.screen.route.route {
                Some(task_id.clone())
            } else {
                match self.view_mode {
                    BoardViewMode::Kanban => self.focused_card(window),
                    BoardViewMode::Workspace => self.workspace.selected_task_id.clone(),
                    BoardViewMode::AgentSessions => None,
                }
            };
        let task = selected
            .filter(|_| !self.is_project_manager)
            .as_deref()
            .and_then(|id| board_model::find_task(&self.board.as_ref()?.tasks, id));
        let context_icon = task.and_then(|task| {
            let id = task.project_id.as_ref()?;
            let display = self.board.as_ref()?.catalog.displays.get(id)?;
            Some(if wide_list {
                div()
                    .min_w_0()
                    .max_w(px(185.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .pl(px(4.))
                    .pr(px(6.))
                    .py(px(2.))
                    .border_1()
                    .border_color(theme.border.default)
                    .rounded(px(5.))
                    .bg(if dark {
                        gpui_kit::rgb(0x1b1c20)
                    } else {
                        theme.background.surface
                    })
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .child(super::task_card::project_marker(display, 14.))
                    .child(div().min_w_0().truncate().child(display.name.clone()))
                    .into_any_element()
            } else {
                super::task_card::project_marker(display, 16.)
            })
        });
        let context_label = task.map(|task| {
            if wide_list {
                return task.title.clone();
            }
            let project = task
                .project_id
                .as_ref()
                .and_then(|id| self.board.as_ref()?.catalog.names.get(id));
            [project.map(String::as_str), Some(task.title.as_str())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
        });
        let count = self.live_sessions.running_panes.len();
        let session_label = format!("{} {count}", shell.translate("sessions"));
        let width = f32::from(window.viewport_size().width);
        let mut header = div()
            .bg(header_bg)
            .h(px(42.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(if width < 650. { 3. } else { 8. }))
            .px(px(if width < 650. { 5. } else { 12. }))
            .border_b_1()
            .border_color(theme.border.default);
        if is_mac_titlebar_layout(cx) {
            header = header.pl(px(76.));
        }
        if self.route_content.is_some() || self.view_mode != BoardViewMode::Kanban {
            let home = shell.translate("kanban");
            header = header.child(
                div()
                    .id("shell-kanban-home")
                    .role(gpui_kit::Role::Button)
                    .aria_label(home.clone())
                    .tab_index(0)
                    .relative()
                    .cursor_pointer()
                    .p(px(4.))
                    .rounded(px(4.))
                    .tooltip(crate::components::tooltip::text_tooltip(home.clone()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_destination(BoardViewMode::Kanban, cx)
                    }))
                    .child(
                        svg()
                            .path("icons/columns-3.svg")
                            .size(px(16.))
                            .text_color(theme.text.secondary),
                    )
                    .child(qa_button_layer(&home, "")),
            );
        }
        if !cfg!(target_os = "macos") {
            header = header.pr(crate::views::window_controls::WINDOW_CONTROLS_WIDTH + px(8.));
        }
        let is_settings =
            matches!(
                self.screen.route.route,
                crate::routes::AppRoute::Settings
                    | crate::routes::AppRoute::ShortcutSettings
                    | crate::routes::AppRoute::PaneLayout
            ) || (matches!(self.screen.route.route, crate::routes::AppRoute::AiAccounts)
                && crate::views::ai_accounts::usage_provider(&self.screen.route.search).is_none());
        let back_label = Translator::new(self.locale(), "settings").translate("returnLabel");
        let return_control = (is_settings || self.is_project_manager).then(|| {
            div()
                .id("shell-leave-preferences")
                .tab_index(0)
                .relative()
                .flex()
                .items_center()
                .h(px(28.))
                .px(px(8.))
                .rounded(px(4.))
                .border_1()
                .border_color(theme.border.default)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.is_project_manager {
                        this.close_project_registry(window, cx);
                    } else {
                        let navigator = this.screen.navigator.clone();
                        cx.defer(move |cx| navigator.leave_settings(cx));
                    }
                }))
                .child(format!("‹ {back_label}"))
                .child(qa_button_layer(&back_label, &back_label))
        });
        let compact = width < 820.;
        let sessions = self.route_content.is_none()
            && !self.is_project_manager
            && self.view_mode == BoardViewMode::AgentSessions;
        let rail_hidden = self.workspace.rail_folded && (is_detail || wide_list);
        let header = header
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(if wide_list { 12. } else { 8. }))
                    .children(return_control)
                    .children((wide_list || is_detail).then(|| {
                        let action = shell.translate(if self.workspace.rail_folded {
                            "showList"
                        } else {
                            "hideList"
                        });
                        div()
                            .id("workspace-rail-toggle")
                            .role(gpui_kit::Role::Button)
                            .aria_label(action.clone())
                            .aria_expanded(!self.workspace.rail_folded)
                            .tab_index(0)
                            .relative()
                            .cursor_pointer()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path(if self.workspace.rail_folded {
                                        "icons/panel-left-open.svg"
                                    } else {
                                        "icons/panel-left-close.svg"
                                    })
                                    .size(px(14.))
                                    .text_color(theme.text.secondary),
                            )
                            .child(qa_button_layer(&shell.translate("listRail"), &action))
                            .tooltip(crate::components::tooltip::text_tooltip(action))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_detail_list(window, cx)
                            }))
                    }))
                    .children(context_icon)
                    .children(context_label.map(|text| {
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text.secondary)
                            .child(text)
                    })),
            )
            .children(
                (self.route_content.is_some() && !is_detail || self.is_project_manager)
                    .then(|| self.render_search_button(&theme)),
            )
            .child(self.render_notification_button())
            .child(self.render_usage_indicators(&theme, width, cx))
            .child(
                toolbar_button("board-session-count", &session_label, &theme)
                    .flex_none()
                    .aria_toggled(sessions.into())
                    .when(sessions, |el| el.border_color(theme.brand.primary))
                    .child(tool_icon("icons/activity.svg", theme.text.secondary))
                    .children((!compact).then(|| shell.translate("sessions")))
                    .child(
                        div()
                            .px(px(4.))
                            .rounded(px(3.))
                            .bg(theme.background.page)
                            .text_color(theme.text.secondary)
                            .child(count.to_string()),
                    )
                    .child(qa_button_layer(&session_label, &session_label))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_destination(BoardViewMode::AgentSessions, cx)
                    })),
            )
            .children(
                (!self.is_project_manager)
                    .then(|| self.render_scan_button(&theme, &labels, compact, cx)),
            )
            .child(self.render_new_task_button(&theme, &labels, compact, cx))
            .child(self.render_settings_button(&theme, &labels, cx));
        let tools =
            rail_hidden.then(|| self.render_filter_toolbar(&theme, &labels, width < 550., cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .text_color(theme.text.primary)
            .bg(theme.background.page)
            .child(header)
            .children(tools.map(|tools| {
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .px(px(12.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(theme.border.default)
                    .child(tools)
            }))
            .child(div().relative().flex_1().min_w_0().min_h_0().child(content))
            .into_any_element()
    }
}
