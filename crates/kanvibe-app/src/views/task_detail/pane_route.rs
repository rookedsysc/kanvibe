use super::{TaskDetailView, data::desktop_runtime, load_states};
use crate::theme::ThemeTokens;
use gpui_kit::{
    AnyElement, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};
use kanvibe_domain::task::SessionType;
use kanvibe_terminal::terminal_tab_service::TerminalTabListResult;

#[derive(Default)]
pub(super) enum PaneRoute {
    #[default]
    Ready,
    Requested {
        window: Option<String>,
        pane: Option<String>,
    },
    Resolving,
    Retry {
        window: Option<String>,
        pane: Option<String>,
    },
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
        let is_plain_terminal = self
            .snapshot()
            .is_some_and(|snapshot| snapshot.task.session_type == Some(SessionType::Terminal));
        let runtime = desktop_runtime(cx);
        let request = (window.clone(), pane.clone());
        let result = cx.background_spawn(async move {
            let runtime = runtime.ok_or(())?;
            let tabs = runtime.terminal_tab_service();
            let chat = runtime.pane_chat().service();
            confirm_pane_route(
                || tabs.list_terminal_tabs(&task).map_err(|_| ()),
                |targets| {
                    let mut layout_unavailable = false;
                    for tab in targets
                        .tabs
                        .iter()
                        .filter(|tab| window.as_ref().is_none_or(|id| id == &tab.id))
                    {
                        if let Some(pane_id) = pane.as_ref() {
                            if is_plain_terminal {
                                // 일반 터미널 탭은 PTY가 열리기 전에도 탭 ID가 pane ID다.
                                if pane_id != &tab.id {
                                    continue;
                                }
                            } else {
                                let Ok(layout) = chat.get_pane_chat_layout(&task, Some(&tab.id))
                                else {
                                    layout_unavailable = true;
                                    continue;
                                };
                                // 레이아웃 서비스는 조회 실패도 빈 목록으로 반환한다.
                                layout_unavailable |= layout.panes.is_empty();
                                if !layout
                                    .panes
                                    .iter()
                                    .any(|p| &p.id == pane_id && p.tab_id == tab.id)
                                {
                                    continue;
                                }
                            }
                        }
                        if !tabs
                            .select_terminal_tab(&task, &tab.id)
                            .map_err(|_| ())?
                            .is_ok
                        {
                            return Err(());
                        }
                        if !is_plain_terminal && let Some(pane_id) = pane.as_ref() {
                            chat.focus_pane_chat_terminal(&task, pane_id)
                                .map_err(|_| ())?;
                        }
                        return Ok(Some(tab.id.clone()));
                    }
                    if layout_unavailable {
                        Err(())
                    } else {
                        Ok(None)
                    }
                },
            )
        });
        cx.spawn(async move |this, cx| {
            let target = result.await;
            let _ = this.update(cx, |view, cx| {
                match target {
                    Ok(Some(selected)) => {
                        view.terminal_tabs.update(cx, |controller, cx| {
                            controller.accept_route_selection(selected, cx)
                        });
                        view.sync_terminal_tab_pane(cx);
                        view.pane_route = PaneRoute::Ready;
                        view.should_refocus_terminal = true;
                    }
                    Ok(None) => view.pane_route = PaneRoute::Unavailable,
                    Err(()) => {
                        let (window, pane) = request;
                        view.pane_route = PaneRoute::Retry { window, pane };
                    }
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
        let retry = matches!(self.pane_route, PaneRoute::Retry { .. });
        if !retry && !matches!(self.pane_route, PaneRoute::Unavailable) {
            return load_states::render_loading(theme, &self.common, true).into_any_element();
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .when(retry, |element| {
                element.child(
                    load_states::render_inline_load_error(
                        theme,
                        self.translator.translate("paneRouteRetry"),
                        self.common.translate("retry"),
                    )
                    .on_click_retry(cx.listener(|view, _, _, cx| {
                        if let PaneRoute::Retry { window, pane } = &view.pane_route {
                            view.pane_route = PaneRoute::Requested {
                                window: window.clone(),
                                pane: pane.clone(),
                            };
                            view.resolve_pane_route(cx);
                            cx.notify();
                        }
                    })),
                )
            })
            .when(!retry, |element| {
                element.child(self.translator.translate("paneRouteUnavailable"))
            })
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

fn confirm_pane_route(
    mut list: impl FnMut() -> Result<TerminalTabListResult, ()>,
    select: impl FnOnce(&TerminalTabListResult) -> Result<Option<String>, ()>,
) -> Result<Option<TerminalTabListResult>, ()> {
    let targets = list()?;
    if !targets.is_ok {
        return Err(());
    }
    let Some(tab_id) = select(&targets)? else {
        return Ok(None);
    };
    let selected = list()?;
    if selected.is_ok
        && selected
            .tabs
            .iter()
            .any(|tab| tab.id == tab_id && tab.is_active)
    {
        Ok(Some(selected))
    } else {
        Err(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kanvibe_domain::terminal_tabs::TerminalTab;

    #[test]
    fn pane_link_recovers_when_the_same_requested_tab_can_be_read_again() {
        let failed = TerminalTabListResult {
            is_ok: false,
            tabs: vec![],
            error: Some("multiplexer unavailable".into()),
        };
        let ready = listing(true);
        let mut listings = [failed, ready.clone(), ready.clone()].into_iter();
        let mut list = || Ok(listings.next().expect("scripted listing"));
        let select = |targets: &TerminalTabListResult| {
            assert_eq!(targets.tabs[0].id, "@10");
            Ok(Some("@10".to_owned()))
        };
        assert_eq!(confirm_pane_route(&mut list, select), Err(()));
        assert_eq!(confirm_pane_route(&mut list, select), Ok(Some(ready)));
    }

    #[test]
    fn pane_link_keeps_input_blocked_if_the_requested_tab_is_still_inactive() {
        assert_eq!(
            confirm_pane_route(|| Ok(listing(false)), |_| Ok(Some("@10".into()))),
            Err(())
        );
    }

    #[test]
    fn pane_link_allows_fallback_when_a_successful_listing_has_no_target() {
        assert_eq!(
            confirm_pane_route(|| Ok(listing(false)), |_| Ok(None)),
            Ok(None)
        );
    }

    fn listing(is_active: bool) -> TerminalTabListResult {
        TerminalTabListResult {
            is_ok: true,
            tabs: vec![TerminalTab {
                id: "@10".into(),
                native_index: 0,
                name: "terminal".into(),
                is_active,
            }],
            error: None,
        }
    }
}
