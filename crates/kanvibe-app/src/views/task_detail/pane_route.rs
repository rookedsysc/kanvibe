use super::{TaskDetailView, data::desktop_runtime, load_states};
use crate::components::toast::ToastKind;
use crate::theme::ThemeTokens;
use gpui_kit::{
    AnyElement, AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};
use kanvibe_domain::task::SessionType;
use kanvibe_domain::terminal_tabs::TerminalTab;
use kanvibe_terminal::terminal_tab_service::TerminalTabListResult;
use std::time::Duration;

/// zellij·Herdr는 탭 고르기와 pane 포커스를 화면에 붙은 client에 적용하므로, 그래프에서 막 연 태스크는 터미널이 붙기 전에
/// 확인이 실패한다. 그동안 이 간격으로 다시 확인하고, 이 횟수를 넘으면 다시 시도 안내를 보인다
const PANE_ROUTE_RETRY_INTERVAL: Duration = Duration::from_millis(500);
const PANE_ROUTE_MAX_RETRIES: u32 = 16;

/// 링크가 가리킨 터미널 창·pane. 알림에서 온 링크는 대상이 사라졌을 때 안내만 남기고 task 터미널로 넘어간다
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PaneTarget {
    window: Option<String>,
    pane: Option<String>,
    should_fall_back_to_task: bool,
}

#[derive(Default)]
pub(super) enum PaneRoute {
    #[default]
    Ready,
    Requested(PaneTarget),
    Resolving,
    Retry(PaneTarget),
    Unavailable,
}

impl PaneRoute {
    pub fn from_query(query: &str) -> Self {
        let mut window = None;
        let mut pane = None;
        let mut should_fall_back_to_task = false;
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            match key.as_ref() {
                "windowId" => window = Some(value.into_owned()),
                "paneId" => pane = Some(value.into_owned()),
                "fallback" => should_fall_back_to_task = value == "task",
                _ => {}
            }
        }
        if window.is_some() || pane.is_some() {
            Self::Requested(PaneTarget {
                window,
                pane,
                should_fall_back_to_task,
            })
        } else {
            Self::Ready
        }
    }
    /// 세션 그래프에서 고른 pane. 사라졌으면 안내 화면을 보여 준다
    pub fn session_pane(window_id: &str, pane_id: &str) -> Self {
        Self::Requested(PaneTarget {
            window: Some(window_id.to_owned()),
            pane: Some(pane_id.to_owned()),
            should_fall_back_to_task: false,
        })
    }

    pub fn blocks_input(&self) -> bool {
        !matches!(self, Self::Ready)
    }
}

impl TaskDetailView {
    pub(super) fn resolve_pane_route(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.pane_route, PaneRoute::Requested(_)) {
            return;
        }
        let PaneRoute::Requested(target) =
            std::mem::replace(&mut self.pane_route, PaneRoute::Resolving)
        else {
            return;
        };
        let requested = target.clone();
        let task = self.task_id.clone();
        let session_type = self
            .snapshot()
            .and_then(|snapshot| snapshot.task.session_type);
        let is_plain_terminal = session_type == Some(SessionType::Terminal);
        let should_wait_for_client =
            matches!(session_type, Some(SessionType::Zellij | SessionType::Herdr));
        let runtime = desktop_runtime(cx);
        let result = cx.background_spawn(async move {
            let runtime = runtime.ok_or(())?;
            let tabs = runtime.terminal_tab_service();
            let chat = runtime.pane_chat().service();
            confirm_pane_route(
                || tabs.list_terminal_tabs(&task).map_err(|_| ()),
                |targets| {
                    let read_pane_tab =
                        |pane_id: &str| chat.get_pane_chat_tab(&task, pane_id).map_err(|_| ());
                    let Some(tab) =
                        find_requested_tab(targets, &requested, is_plain_terminal, read_pane_tab)?
                    else {
                        return Ok(None);
                    };
                    if !tabs
                        .select_terminal_tab(&task, &tab.id)
                        .map_err(|_| ())?
                        .is_ok
                    {
                        return Err(());
                    }
                    if !is_plain_terminal && let Some(pane_id) = requested.pane.as_ref() {
                        chat.focus_pane_chat_terminal(&task, pane_id)
                            .map_err(|_| ())?;
                    }
                    Ok(Some(tab.id.clone()))
                },
            )
        });
        cx.spawn(async move |this, cx| {
            let resolution = result.await;
            let _ = this.update(cx, |view, cx| {
                if resolution.is_err()
                    && should_wait_for_client
                    && view.pane_route_retries < PANE_ROUTE_MAX_RETRIES
                {
                    view.pane_route_retries += 1;
                    view.retry_pane_route_later(target, cx);
                    return;
                }
                view.pane_route_retries = 0;
                match resolution {
                    Ok(Some(selected)) => {
                        view.terminal_tabs.update(cx, |controller, cx| {
                            controller.accept_route_selection(selected, cx)
                        });
                        view.sync_terminal_tab_pane(cx);
                        view.pane_route = PaneRoute::Ready;
                        view.should_refocus_terminal = true;
                    }
                    Ok(None) if target.should_fall_back_to_task => {
                        view.fall_back_to_task_terminal(cx)
                    }
                    Ok(None) => view.pane_route = PaneRoute::Unavailable,
                    Err(()) => view.pane_route = PaneRoute::Retry(target),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 탭 바의 pane 칩이나 미리보기 칸을 눌렀다. 링크와 달리 화면을 막지 않고, 그 탭을 고른 뒤 pane에 포커스를 옮긴다.
    /// pane이 그새 사라졌거나 멀티플렉서가 거절하면 안내를 띄우고 탭 목록을 다시 읽는다
    pub(super) fn select_terminal_pane(
        &mut self,
        tab_id: String,
        pane_id: String,
        cx: &mut Context<Self>,
    ) {
        let task = self.task_id.clone();
        let runtime = desktop_runtime(cx);
        let result = cx.background_spawn(async move {
            let runtime = runtime.ok_or(())?;
            let tabs = runtime.terminal_tab_service();
            let chat = runtime.pane_chat().service();
            confirm_pane_route(
                || tabs.list_terminal_tabs(&task).map_err(|_| ()),
                |targets| {
                    let Some(tab) = targets.tabs.iter().find(|tab| tab.id == tab_id) else {
                        return Ok(None);
                    };
                    let is_selected = tab.is_active
                        || tabs
                            .select_terminal_tab(&task, &tab.id)
                            .map_err(|_| ())?
                            .is_ok;
                    if !is_selected {
                        return Err(());
                    }
                    chat.focus_pane_chat_terminal(&task, &pane_id)
                        .map_err(|_| ())?;
                    Ok(Some(tab.id.clone()))
                },
            )
        });
        cx.spawn(async move |this, cx| {
            let resolution = result.await;
            let _ = this.update(cx, |view, cx| {
                match resolution {
                    Ok(Some(selected)) => {
                        view.terminal_tabs.update(cx, |controller, cx| {
                            controller.accept_route_selection(selected, cx)
                        });
                        view.sync_terminal_tab_pane(cx);
                        view.refresh_pane_layout_after_tab_select(cx);
                        view.should_refocus_terminal = true;
                    }
                    _ => {
                        view.terminal_tabs
                            .update(cx, |controller, cx| controller.refresh(cx));
                        let notice = view.translator.translate("paneRouteRetry");
                        view.show_action_status(ToastKind::Failure, notice.to_string(), None, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 확인 중(`Resolving`) 상태로 입력을 막아 둔 채 잠시 뒤 같은 링크를 다시 확인한다
    fn retry_pane_route_later(&mut self, target: PaneTarget, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(PANE_ROUTE_RETRY_INTERVAL)
                .await;
            let _ = this.update(cx, |view, cx| {
                if matches!(view.pane_route, PaneRoute::Resolving) {
                    view.pane_route = PaneRoute::Requested(target);
                    view.resolve_pane_route(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 알림이 가리킨 pane이 사라졌다. 화면을 막지 않고 안내를 띄운 뒤 task 터미널을 보여 준다
    fn fall_back_to_task_terminal(&mut self, cx: &mut Context<Self>) {
        self.pane_route = PaneRoute::Ready;
        self.should_refocus_terminal = true;
        let notice = self.translator.translate("notificationPaneUnavailable");
        self.show_action_status(ToastKind::Failure, notice.to_string(), None, cx);
    }

    pub(super) fn render_pending_pane(
        &self,
        theme: &ThemeTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let retry = matches!(self.pane_route, PaneRoute::Retry(_));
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
                        if let PaneRoute::Retry(target) = &view.pane_route {
                            view.pane_route = PaneRoute::Requested(target.clone());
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

/// 링크가 가리킨 탭. pane이 든 탭을 세션의 pane 목록에서 찾으므로, 화면에 붙은 client가 없는 Herdr 태스크에서도 찾는다.
/// 바로 앞의 탭 목록 조회가 성공했으므로 pane이 세션에 없으면 사라진 것으로 본다
fn find_requested_tab<'a>(
    targets: &'a TerminalTabListResult,
    requested: &PaneTarget,
    is_plain_terminal: bool,
    read_pane_tab: impl FnOnce(&str) -> Result<Option<String>, ()>,
) -> Result<Option<&'a TerminalTab>, ()> {
    let pane_tab_id = match requested.pane.as_deref() {
        // 일반 터미널 탭은 PTY가 열리기 전에도 탭 ID가 pane ID다.
        Some(pane_id) if is_plain_terminal => Some(pane_id.to_owned()),
        Some(pane_id) => {
            let Some(tab_id) = read_pane_tab(pane_id)? else {
                return Ok(None);
            };
            Some(tab_id)
        }
        None => None,
    };
    Ok(targets.tabs.iter().find(|tab| {
        requested.window.as_ref().is_none_or(|id| id == &tab.id)
            && pane_tab_id.as_ref().is_none_or(|id| id == &tab.id)
    }))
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

    #[test]
    fn a_multiplexer_pane_link_asks_for_the_tab_by_pane_and_picks_the_tab_holding_it() {
        let tmux_tabs = two_tmux_windows();
        let requested = PaneTarget {
            window: None,
            pane: Some("%1".into()),
            should_fall_back_to_task: true,
        };
        let read_pane_tab = |requested_id: &str| {
            assert_eq!(requested_id, "%1");
            Ok(Some("@1".to_owned()))
        };
        let tab = find_requested_tab(&tmux_tabs, &requested, false, read_pane_tab);
        assert_eq!(
            tab.map(|tab| tab.map(|tab| tab.id.as_str())),
            Ok(Some("@1"))
        );
    }

    #[test]
    fn a_multiplexer_pane_missing_from_its_session_finds_no_tab() {
        let tmux_tabs = two_tmux_windows();
        let requested = PaneTarget {
            window: None,
            pane: Some("%7".into()),
            should_fall_back_to_task: true,
        };
        let missing_pane = |_: &str| Ok(None);
        assert_eq!(
            find_requested_tab(&tmux_tabs, &requested, false, missing_pane),
            Ok(None)
        );
    }

    fn two_tmux_windows() -> TerminalTabListResult {
        let window = |id: &str, is_active: bool| TerminalTab {
            id: id.into(),
            native_index: 0,
            name: id.into(),
            is_active,
        };
        TerminalTabListResult {
            is_ok: true,
            tabs: vec![window("@0", true), window("@1", false)],
            error: None,
        }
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
