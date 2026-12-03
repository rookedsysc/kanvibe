use super::{TaskDetailView, data::desktop_runtime, load_states};
use crate::theme::ThemeTokens;
use gpui_kit::{
    AnyElement, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div,
};

#[derive(Default)]
pub(super) enum PaneRoute {
    #[default]
    Ready,
    Requested {
        window: Option<String>,
        pane: Option<String>,
    },
    Resolving,
    Unavailable,
}

impl PaneRoute {
    pub fn from_query(query: &str) -> Self {
        let mut window = None;
        let mut pane = None;
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            match key.as_ref() {
                "windowId" => window = Some(value.into_owned()),
                "paneId" => pane = Some(value.into_owned()),
                _ => {}
            }
        }
        if window.is_some() || pane.is_some() {
            Self::Requested { window, pane }
        } else {
            Self::Ready
        }
    }
    pub fn blocks_input(&self) -> bool {
        !matches!(self, Self::Ready)
    }
}

impl TaskDetailView {
    pub(super) fn resolve_pane_route(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.pane_route, PaneRoute::Requested { .. }) {
            return;
        }
        let PaneRoute::Requested { window, pane } =
            std::mem::replace(&mut self.pane_route, PaneRoute::Resolving)
        else {
            return;
        };
        let task = self.task_id.clone();
        let runtime = desktop_runtime(cx);
        let result = cx.background_spawn(async move {
            let runtime = runtime?;
            let tabs = runtime.terminal_tab_service();
            let chat = runtime.pane_chat().service();
            let targets = tabs.list_terminal_tabs(&task).ok()?;
            let tab = targets
                .tabs
                .iter()
                .filter(|tab| window.as_ref().is_none_or(|id| id == &tab.id))
                .find(|tab| {
                    pane.as_ref().is_none_or(|id| {
                        chat.get_pane_chat_layout(&task, Some(&tab.id))
                            .ok()
                            .is_some_and(|layout| {
                                layout
                                    .panes
                                    .iter()
                                    .any(|p| &p.id == id && p.tab_id == tab.id)
                            })
                    })
                })?;
            if !tabs.select_terminal_tab(&task, &tab.id).ok()?.is_ok {
                return None;
            }
            if let Some(pane) = pane {
                chat.focus_pane_chat_terminal(&task, &pane).ok()?;
            }
            let selected = tabs.list_terminal_tabs(&task).ok()?;
            if !selected.is_ok
                || !selected
                    .tabs
                    .iter()
                    .any(|item| item.id == tab.id && item.is_active)
            {
                return None;
            }
            Some(selected)
        });
        cx.spawn(async move |this, cx| {
            let target = result.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(selected) = target {
                    view.terminal_tabs.update(cx, |controller, cx| {
                        controller.accept_route_selection(selected, cx)
                    });
                    view.sync_terminal_tab_pane(cx);
                    view.pane_route = PaneRoute::Ready;
                    view.should_refocus_terminal = true;
                } else {
                    view.pane_route = PaneRoute::Unavailable;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_pending_pane(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !matches!(self.pane_route, PaneRoute::Unavailable) {
            return load_states::render_loading(theme, &self.common, true).into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(self.translator.translate("paneRouteUnavailable"))
            .child(
                div()
                    .id("continue-to-terminal")
                    .cursor_pointer()
                    .child(self.translator.translate("dockTabs.terminal"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.pane_route = PaneRoute::Ready;
                        view.should_refocus_terminal = true;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}
