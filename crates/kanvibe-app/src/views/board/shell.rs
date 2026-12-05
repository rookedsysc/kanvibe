use gpui_kit::{
    AnyElement, BoxShadow, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Role, StatefulInteractiveElement, Styled, Window, div, point, px, svg,
};
use kanvibe_domain::{i18n::Translator, project::Project};

use super::{
    BoardView, BoardViewMode, board_model,
    header::{HeaderLabels, is_mac_titlebar_layout},
    services::{BOARD_VIEW_MODE_KEY, remember_board_view_mode},
};
use crate::{
    components::{fade, tooltip::text_tooltip},
    qa::targets::{QaTargetDescription, qa_button_layer, qa_target_layer},
    services::AppServices,
    shortcuts::OpenTaskSearch,
    theme::ThemeTokens,
};

impl BoardView {
    pub(super) fn show_destination(
        &mut self,
        mode: BoardViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view_mode == mode && self.route_content.is_none() && !self.is_project_manager {
            return;
        }
        if let Some(runtime) = cx.global::<AppServices>().runtime()
            && let Err(error) = runtime
                .app_settings()
                .set_app_setting(BOARD_VIEW_MODE_KEY, mode.setting_value())
        {
            self.show_failure_toast(error.to_string(), cx);
        }
        if self.view_mode == BoardViewMode::AgentSessions {
            self.close_session_graph();
        }
        self.view_mode = mode;
        remember_board_view_mode(mode, cx);
        self.leave_project_manager_for_board(cx);
        if self.route_content.is_some() {
            self.screen.navigator.navigate("/", cx);
            return;
        }
        self.open_popover = None;
        self.board_focus.focus(window, cx);
        cx.notify();
    }

    fn render_sidebar_project(
        &self,
        project: Project,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let filtering = self.route_content.is_none() && !self.is_project_manager;
        let checked = filtering
            && self
                .filters
                .selected_project_ids
                .as_ref()
                .is_none_or(|ids| ids.contains(&project.id));
        let colors = theme.sidebar;
        let accent = theme.brand.accent_text;
        let marker = self
            .board
            .as_ref()
            .and_then(|board| board.catalog.displays.get(&project.id))
            .map(|display| super::task_card::project_marker(display, 17.));
        let label = project.name;
        let id = project.id;
        let outline = |spread, color: gpui_kit::Rgba| BoxShadow {
            color: color.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset: false,
        };
        let mut row = div()
            .id(gpui_kit::SharedString::from(format!(
                "sidebar-project-{id}"
            )))
            .role(if filtering {
                Role::CheckBox
            } else {
                Role::Link
            })
            .aria_label(label.clone())
            .tab_index(0)
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .mx(px(4.))
            .my(px(2.))
            .h(px(34.))
            .px(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .text_size(px(13.))
            .line_height(px(19.5))
            .font_weight(FontWeight(480.))
            .cursor_pointer()
            .tooltip(text_tooltip(label.clone()))
            .focus_visible(move |style| {
                style.shadow(vec![outline(4., accent), outline(2., colors.background)])
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if filtering {
                    this.toggle_project_selection(&id, cx);
                } else {
                    let query = form_urlencoded::Serializer::new(String::new())
                        .append_pair("projects", &id)
                        .finish();
                    this.screen.navigator.navigate(&format!("/?{query}"), cx);
                }
            }))
            .children(marker)
            .child(div().min_w_0().flex_1().truncate().child(label.clone()));
        if filtering {
            row = row.aria_toggled(checked.into()).child(
                div()
                    .flex_none()
                    .size(px(15.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if checked { accent } else { colors.edge })
                    .children(checked.then(|| {
                        svg()
                            .path("icons/check.svg")
                            .size(px(12.))
                            .text_color(accent)
                    })),
            );
        }
        row = if checked {
            row.bg(colors.selection)
                .border_color(fade(accent, 0.45))
                .text_color(accent)
        } else {
            row.text_color(colors.text)
                .hover(move |style| style.bg(colors.hover).text_color(colors.hover_text))
        };
        row.child(qa_target_layer(QaTargetDescription {
            role: if filtering { "checkbox" } else { "link" },
            name: label.into(),
            text: "".into(),
        }))
        .into_any_element()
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
        let sidebar_bg = theme.sidebar.background;
        let header_bg = if dark {
            gpui_kit::rgb(0x151619)
        } else {
            theme.background.page
        };
        let selected_bg = if dark {
            gpui_kit::rgb(0x24262c)
        } else {
            theme.background.surface
        };
        let shell = Translator::new(self.locale(), "board.shell");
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
        let toggle = div()
            .id("board-sidebar-toggle")
            .relative()
            .px(px(8.))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.sidebar_folded = !this.sidebar_folded;
                cx.notify();
            }))
            .child(
                svg()
                    .path("icons/panel-left.svg")
                    .size(px(16.))
                    .text_color(theme.text.secondary),
            )
            .child(qa_button_layer(&shell.translate("sidebar"), ""));
        let sidebar = if self.sidebar_folded {
            None
        } else {
            let pad = if is_mac_titlebar_layout(cx) { 76. } else { 8. };
            let modes = [
                BoardViewMode::Kanban,
                BoardViewMode::Workspace,
                BoardViewMode::AgentSessions,
            ]
            .map(|mode| {
                let text = shell.translate(mode.setting_value());
                let icon = match mode {
                    BoardViewMode::Kanban => "icons/columns-3.svg",
                    BoardViewMode::Workspace => "icons/list.svg",
                    BoardViewMode::AgentSessions => "icons/activity.svg",
                };
                let mut row = div()
                    .id(("board-destination", mode as usize))
                    .relative()
                    .cursor_pointer()
                    .rounded(px(5.))
                    .px(px(10.))
                    .py(px(7.))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_destination(mode, window, cx)
                    }))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        svg()
                            .path(icon)
                            .size(px(15.))
                            .text_color(theme.text.secondary),
                    )
                    .child(text.clone())
                    .child(qa_button_layer(&text, &text));
                if self.view_mode == mode && !self.is_project_manager {
                    row = row.bg(selected_bg)
                }
                row
            });
            let projects = self
                .board
                .as_ref()
                .map(|board| {
                    board
                        .catalog
                        .filterable_projects(&self.filters.selected_desktops)
                })
                .unwrap_or_default();
            let project_rows = projects
                .into_iter()
                .map(|project| self.render_sidebar_project(project, &theme, cx))
                .collect::<Vec<_>>();
            let manage_label = labels.settings.translate("registryEditor.manage");
            let project_filter = self.render_project_filter(&theme, &labels, cx);
            Some(
                div()
                    .flex_none()
                    .w(px(209.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(theme.border.default)
                    .bg(sidebar_bg)
                    .child(
                        div()
                            .h(px(42.))
                            .flex()
                            .items_center()
                            .pl(px(pad))
                            .border_b_1()
                            .border_color(theme.border.default)
                            .child(
                                div()
                                    .id("board-sidebar-fold")
                                    .relative()
                                    .px(px(8.))
                                    .cursor_pointer()
                                    .child(
                                        svg()
                                            .path("icons/panel-left.svg")
                                            .size(px(16.))
                                            .text_color(theme.text.secondary),
                                    )
                                    .child(qa_button_layer(&shell.translate("sidebar"), ""))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sidebar_folded = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .p(px(12.))
                            .children(modes)
                            .children(
                                (self.view_mode == BoardViewMode::Kanban
                                    && self.route_content.is_none())
                                .then(|| self.render_task_kind_filter(&theme, &labels, cx)),
                            )
                            .children(
                                self.route_content
                                    .is_none()
                                    .then(|| self.render_desktop_filter(&theme, &labels, cx)),
                            )
                            .child(project_filter)
                            .child(
                                div()
                                    .id("sidebar-projects")
                                    .role(Role::Group)
                                    .aria_label(
                                        Translator::new(self.locale(), "task")
                                            .translate("projectSelect"),
                                    )
                                    .mx(px(-4.))
                                    .py(px(2.))
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .children(project_rows),
                            )
                            .child(self.render_scan_button(&theme, &labels, cx))
                            .child(
                                div()
                                    .id("sidebar-project-manager")
                                    .relative()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .p(px(8.))
                                    .child(
                                        svg()
                                            .path("icons/folder.svg")
                                            .size(px(16.))
                                            .text_color(theme.text.secondary),
                                    )
                                    .child(manage_label.clone())
                                    .child(qa_button_layer(&manage_label, &manage_label))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if !this.is_project_manager {
                                            this.screen.navigator.navigate_with_focus(
                                                "/?manageProjects=1",
                                                window.focused(cx),
                                                cx,
                                            );
                                        }
                                    })),
                            ),
                    )
                    .child(self.render_settings_button(&theme, &labels, cx)),
            )
        };
        let count = self.live_sessions.running_panes.len();
        let session_label = format!("{} {count}", shell.translate("sessions"));
        let mut header = div()
            .bg(header_bg)
            .h(px(42.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .border_b_1()
            .border_color(theme.border.default);
        if self.sidebar_folded {
            if is_mac_titlebar_layout(cx) {
                header = header.pl(px(76.));
            }
            header = header.child(toggle);
        }
        if !cfg!(target_os = "macos") {
            header = header.pr(crate::views::window_controls::WINDOW_CONTROLS_WIDTH + px(8.));
        }
        let mut mode_label = div().flex().items_center();
        if wide_list {
            mode_label = mode_label.pl(px(8.)).gap(px(7.)).child(
                svg()
                    .path("icons/list.svg")
                    .size(px(14.))
                    .text_color(theme.text.muted),
            );
        }
        let is_settings =
            matches!(
                self.screen.route.route,
                crate::routes::AppRoute::Settings
                    | crate::routes::AppRoute::ShortcutSettings
                    | crate::routes::AppRoute::PaneLayout
            ) || (matches!(self.screen.route.route, crate::routes::AppRoute::AiAccounts)
                && crate::views::ai_accounts::usage_provider(&self.screen.route.search).is_none());
        let destination_label = if self.is_registry_open && self.is_project_manager {
            Translator::new(self.locale(), "settings").translate("registryEditor.manage")
        } else if matches!(self.screen.route.route, crate::routes::AppRoute::AiAccounts)
            && !is_settings
        {
            Translator::new(self.locale(), "taskDetail.aiUsage").translate("title")
        } else if is_settings {
            Translator::new(self.locale(), "settings").translate("title")
        } else {
            shell.translate(self.view_mode.setting_value())
        };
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
                        this.screen.navigator.leave_settings(cx);
                    }
                }))
                .child(format!("‹ {back_label}"))
                .child(qa_button_layer(&back_label, &back_label))
        });
        let header = header
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(if wide_list { 12. } else { 8. }))
                    .children(return_control)
                    .child(mode_label.child(destination_label))
                    .children(wide_list.then(|| {
                        let action = shell.translate(if self.workspace.rail_folded {
                            "showList"
                        } else {
                            "hideList"
                        });
                        div()
                            .id("workspace-rail-toggle")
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
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.workspace.rail_folded = !this.workspace.rail_folded;
                                cx.notify();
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
            .child(
                div()
                    .id("board-open-search")
                    .relative()
                    .cursor_pointer()
                    .px(px(6.))
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenTaskSearch), cx))
                    .child(
                        svg()
                            .path("icons/search.svg")
                            .size(px(16.))
                            .text_color(theme.text.secondary),
                    )
                    .child(qa_button_layer(&shell.translate("search"), "")),
            )
            .child(self.render_notification_button())
            .child(self.render_usage_indicators(
                &theme,
                window.viewport_size().width > px(1050.),
                cx,
            ))
            .child(
                div()
                    .id("board-session-count")
                    .relative()
                    .cursor_pointer()
                    .px(px(8.))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.show_destination(BoardViewMode::AgentSessions, window, cx)
                    }))
                    .child(session_label.clone())
                    .child(qa_button_layer(&session_label, &session_label)),
            )
            .child(self.render_new_task_button(&theme, &labels, cx));
        div()
            .size_full()
            .flex()
            .text_size(px(13.))
            .text_color(theme.text.primary)
            .bg(theme.background.page)
            .children(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(div().relative().flex_1().min_h_0().child(content)),
            )
            .into_any_element()
    }
}
