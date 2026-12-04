use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px, svg,
};
use kanvibe_domain::i18n::Translator;

use super::{
    BoardView, BoardViewMode, board_model,
    header::{HeaderLabels, is_mac_titlebar_layout},
    services::{BOARD_VIEW_MODE_KEY, remember_board_view_mode},
};
use crate::{
    qa::targets::qa_button_layer, services::AppServices, shortcuts::OpenTaskSearch,
    theme::ThemeTokens,
};

impl BoardView {
    pub(super) fn load_header_usage(&mut self, cx: &mut Context<Self>) {
        let backend = crate::views::ai_accounts::backend::runtime_backend(cx);
        let request = crate::views::settings::service_call::call_service(
            cx,
            "aiUsage.getCachedAiUsageSnapshot",
            "[]".into(),
            move || {
                let identities = backend.list_ai_accounts()?;
                let mut cached = backend.get_cached_ai_usage_snapshot()?;
                if let Some(snapshot) = &mut cached {
                    snapshot.accounts.retain(|sample| {
                        let mut matches = identities
                            .iter()
                            .filter(|a| a.is_logged_in && a.provider == sample.provider);
                        let Some(first) = matches.next() else {
                            return false;
                        };
                        let identity = if let Some(second) = matches.next() {
                            std::iter::once(first)
                                .chain(std::iter::once(second))
                                .chain(matches)
                                .find(|a| a.account_name.is_none())
                        } else {
                            Some(first)
                        };
                        identity.is_some_and(|a| {
                            sample.account_id == a.account_id
                                || sample.account_id == a.cached_account_id
                        })
                    });
                }
                Ok(cached)
            },
        );
        self._header_usage_load = Some(cx.spawn(async move |this, cx| {
            if let Ok(snapshot) = request.await {
                let _ = this.update(cx, |this, cx| {
                    this.header_usage = snapshot;
                    cx.notify();
                });
            }
        }));
    }

    fn render_usage_indicators(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        use kanvibe_ai::usage::types::{AiUsageProvider, AiUsageWindowKind};
        let items = [AiUsageProvider::Claude, AiUsageProvider::Codex].map(|provider| {
            let mut accounts = self
                .header_usage
                .iter()
                .flat_map(|snapshot| &snapshot.accounts)
                .filter(|account| account.provider == provider);
            let first = accounts.next();
            let window = first
                .filter(|_| accounts.next().is_none())
                .and_then(|account| {
                    account
                        .windows
                        .iter()
                        .find(|window| window.kind == AiUsageWindowKind::Session)
                });
            let value = window.map_or_else(
                || "—".to_string(),
                |window| format!("{:.0}%", window.used_percent),
            );
            let (name, path) = match provider {
                AiUsageProvider::Claude => ("Claude", crate::assets::provider_icon_paths::CLAUDE),
                _ => ("Codex", crate::assets::provider_icon_paths::CODEX),
            };
            let label = format!("{name} · {value}");
            div()
                .id(("header-usage", provider as usize))
                .relative()
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.screen
                        .navigator
                        .navigate(&format!("/ai-accounts?provider={}", provider.id()), cx)
                }))
                .child(gpui_kit::img(path).size(px(15.)))
                .child(value)
                .child(qa_button_layer(&label, &label))
        });
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(11.))
            .text_color(theme.text.secondary)
            .children(items)
    }

    pub(super) fn show_destination(
        &mut self,
        mode: BoardViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view_mode == mode && self.route_content.is_none() {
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
        if self.route_content.is_some() {
            self.screen.navigator.navigate("/", cx);
            return;
        }
        self.open_popover = None;
        self.board_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn render_shell(
        &mut self,
        content: AnyElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<ThemeTokens>();
        let labels = HeaderLabels::new(self.locale());
        let dark = theme.mode == crate::theme::ThemeMode::Dark;
        let sidebar_bg = if dark {
            gpui_kit::rgb(0x101114)
        } else {
            theme.background.surface
        };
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
        let wide_list = matches!(self.screen.route.route, crate::routes::AppRoute::Board)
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
                if self.view_mode == mode {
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
                .map(|project| {
                    let selected = self
                        .filters
                        .selected_project_ids
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&project.id));
                    let icon = self
                        .board
                        .as_ref()
                        .and_then(|board| board.catalog.displays.get(&project.id))
                        .map(|display| super::task_card::project_marker(display, 16.));
                    let title = project.name;
                    let id = project.id;
                    div()
                        .id(gpui_kit::SharedString::from(format!(
                            "sidebar-project-{id}"
                        )))
                        .relative()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.route_content.is_some() {
                                let query = form_urlencoded::Serializer::new(String::new())
                                    .append_pair("projects", &id)
                                    .finish();
                                this.screen.navigator.navigate(&format!("/?{query}"), cx);
                            } else {
                                this.toggle_project_selection(&id, cx)
                            }
                        }))
                        .children(icon)
                        .child(div().min_w_0().flex_1().truncate().child(title.clone()))
                        .children(selected.then_some("✓"))
                        .child(qa_button_layer(&title, ""))
                })
                .collect::<Vec<_>>();
            let manage_label = labels.settings.translate("registryEditor.manage");
            let project_filter = self.render_project_filter(&theme, &labels, false, cx);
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
                            .child(project_filter)
                            .child(
                                div()
                                    .id("sidebar-projects")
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
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.screen.navigator.navigate("/?manageProjects=1", cx)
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
        let destination_label = if self.is_registry_open && self.registry_returns_to_settings {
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
        let return_control = is_settings.then(|| {
            let nav = self.screen.navigator.clone();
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
                .on_click(move |_, _, cx| nav.leave_settings(cx))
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
            .child(self.render_usage_indicators(&theme, cx))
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
