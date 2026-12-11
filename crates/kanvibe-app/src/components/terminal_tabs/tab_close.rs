//! 탭 닫기(TS `closeTerminalTabOrWindow`). 닫기 전에 그 탭에서 도는 프로세스를 확인받고,
//! 마지막 탭이라 창까지 닫아야 하면 화면에 `TerminalTabsEvent::WindowCloseRequested`로 알린다.
//! pane 칩의 닫기는 모바일과 같은 pane 닫기를 쓴다. 그 pane에서 프로그램이 돌고 있을 때만 확인받는다.

use std::sync::Arc;

use gpui_kit::{App, AppContext, Context, Task, Window};
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::bindings::ShortcutCommandId;
use kanvibe_runtime::DesktopRuntime;
use kanvibe_terminal::terminal_tab_service::TerminalTabClosePreview;
use serde_json::Value;

use super::tab_bar::tab_close_confirm_message;
use super::{TerminalTabsController, TerminalTabsEvent, desktop_runtime};
use crate::qa::faults::FaultOutcome;
use crate::qa::prompts::confirm_action;
use crate::services::{AppServices, apply_fault};
use crate::shortcuts::ShortcutState;
use crate::views::task_detail::show_alert;

/// TS IPC `terminalTabs.getTerminalTabCloseInfo`
const CLOSE_PREVIEW_SERVICE: &str = "terminalTabs.getTerminalTabCloseInfo";
/// TS IPC `terminalTabs.closeTerminalTab`
const CLOSE_TAB_SERVICE: &str = "terminalTabs.closeTerminalTab";
/// pane 닫기 전 확인할 프로세스(모바일 `get_mobile_pane_close_info`와 같은 판정)
const PANE_CLOSE_INFO_SERVICE: &str = "terminalTabs.getPaneCloseInfo";
/// pane 하나 닫기(모바일 `close_mobile_pane`과 같은 동작)
const CLOSE_PANE_SERVICE: &str = "terminalTabs.closePane";

impl TerminalTabsController {
    /// 닫을지 묻고 닫는다. 확인 중이거나 닫는 중이면 겹쳐 시작하지 않는다.
    /// 화면이 사라지면 진행 중인 확인도 함께 버려 묻지도 닫지도 않는다
    pub fn close_tab(&mut self, tab_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_closing_tab {
            return;
        }
        let Some(runtime) = desktop_runtime(cx) else {
            return;
        };
        self.is_closing_tab = true;
        let preview = preview_tab_close(&runtime, &self.task_id, tab_id, cx);
        let (close_window_shortcut, platform) = close_window_shortcut(cx);
        let translator = self.translator;
        let task_id = self.task_id.clone();
        let tab_id = tab_id.to_string();
        self._close = Some(cx.spawn_in(window, async move |this, cx| {
            let outcome = async {
                let preview = Some(preview.await).filter(|preview| preview.is_ok)?;
                if preview.should_close_window {
                    return Some(true);
                }
                let message = tab_close_confirm_message(
                    &translator,
                    preview.process_names.as_deref(),
                    &close_window_shortcut,
                    platform,
                );
                let answer = cx
                    .update(|window, cx| confirm_action(&message, None, window, cx))
                    .ok()?;
                if !answer.await {
                    return Some(false);
                }
                let close = cx
                    .update(|_, cx| close_tab(&runtime, &task_id, &tab_id, cx))
                    .ok()?;
                close.await
            }
            .await;
            let _ = this.update_in(cx, |tabs, window, cx| {
                tabs.finish_tab_close(outcome, window, cx)
            });
        }));
    }

    /// pane 하나를 닫는다. 그 pane에서 프로그램이 돌면 먼저 묻고, 닫는 중이면 다른 닫기를 겹쳐 시작하지 않는다
    pub fn close_pane(&mut self, pane_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing_pane_id.is_some() {
            return;
        }
        let Some(runtime) = desktop_runtime(cx) else {
            return;
        };
        self.closing_pane_id = Some(pane_id.to_string());
        cx.notify();
        let close_info = read_pane_close_info(&runtime, &self.task_id, pane_id, cx);
        let translator = self.translator;
        let task_id = self.task_id.clone();
        let pane_id = pane_id.to_string();
        self._pane_close = Some(cx.spawn_in(window, async move |this, cx| {
            let outcome = async {
                let process_names = close_info.await?;
                if !process_names.is_empty() {
                    let message = translator.translate_with(
                        "terminalPaneCloseConfirm",
                        &[("processes", &process_names.join(", "))],
                    );
                    let answer = cx
                        .update(|window, cx| confirm_action(&message, None, window, cx))
                        .ok()?;
                    if !answer.await {
                        return Some(false);
                    }
                }
                let close = cx
                    .update(|_, cx| close_pane(&runtime, &task_id, &pane_id, cx))
                    .ok()?;
                close.await.then_some(true)
            }
            .await;
            let _ = this.update_in(cx, |tabs, window, cx| {
                tabs.finish_pane_close(outcome, window, cx)
            });
        }));
    }

    /// 닫았거나 묻고 그만뒀으면 목록을 다시 읽고, 확인·닫기에 실패하면 알린다
    fn finish_pane_close(
        &mut self,
        outcome: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.closing_pane_id = None;
        cx.emit(TerminalTabsEvent::PaneCloseEnded);
        match outcome {
            Some(_) => self.refresh(cx),
            None => show_alert(
                &self.translator.translate("terminalPaneCloseFailed"),
                window,
                cx,
            ),
        }
        cx.notify();
    }

    /// 창까지 닫아야 하면 화면에 맡기고, 묻고 그만뒀거나 닫았으면 목록을 다시 읽고, 확인·닫기에 실패하면 알린다
    fn finish_tab_close(
        &mut self,
        outcome: Option<bool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_closing_tab = false;
        match outcome {
            Some(true) => cx.emit(TerminalTabsEvent::WindowCloseRequested),
            Some(false) => self.refresh(cx),
            None => show_alert(
                &self.translator.translate("terminalTabCloseCheckFailed"),
                window,
                cx,
            ),
        }
    }
}

/// 확인 문구에 넣을 창 닫기 단축키(사용자가 바꾼 조합)와 표기 플랫폼
fn close_window_shortcut(cx: &App) -> (String, ShortcutPlatform) {
    let shortcut_state = cx.global::<ShortcutState>();
    let shortcut = shortcut_state
        .bindings
        .shortcut(ShortcutCommandId::TerminalWindowClose)
        .to_string();
    (shortcut, shortcut_state.platform)
}

/// TS IPC `terminalTabs.getTerminalTabCloseInfo`. 던진 실패는 확인 실패(`is_ok: false`)로 합친다
fn preview_tab_close(
    runtime: &Arc<DesktopRuntime>,
    task_id: &str,
    tab_id: &str,
    cx: &App,
) -> Task<TerminalTabClosePreview> {
    let fault = cx.global::<AppServices>().check_fault(
        CLOSE_PREVIEW_SERVICE,
        &serde_json::json!([task_id, tab_id]).to_string(),
    );
    let executor = cx.background_executor().clone();
    let runtime = Arc::clone(runtime);
    let (task_id, tab_id) = (task_id.to_string(), tab_id.to_string());
    cx.background_spawn(async move {
        if let FaultOutcome::Result(value) = &fault {
            return close_preview_from_fault_value(value);
        }
        if apply_fault(fault, &executor).await.is_err() {
            return close_preview_from_fault_value(&Value::Null);
        }
        runtime
            .terminal_tab_service()
            .preview_terminal_tab_close(&task_id, &tab_id)
    })
}

/// TS IPC `terminalTabs.closeTerminalTab`. 창까지 닫아야 하면 `Some(true)`, 실패하면 `None`
fn close_tab(
    runtime: &Arc<DesktopRuntime>,
    task_id: &str,
    tab_id: &str,
    cx: &App,
) -> Task<Option<bool>> {
    let fault = cx.global::<AppServices>().check_fault(
        CLOSE_TAB_SERVICE,
        &serde_json::json!([task_id, tab_id]).to_string(),
    );
    let executor = cx.background_executor().clone();
    let runtime = Arc::clone(runtime);
    let (task_id, tab_id) = (task_id.to_string(), tab_id.to_string());
    cx.background_spawn(async move {
        if let FaultOutcome::Result(value) = &fault {
            return Some(value.get("shouldCloseWindow").and_then(Value::as_bool) == Some(true));
        }
        apply_fault(fault, &executor).await.ok()?;
        let closed = runtime
            .terminal_tab_service()
            .close_terminal_tab(&task_id, &tab_id)
            .ok()?;
        Some(closed.should_close_window == Some(true))
    })
}

/// QA 고장 주입 값(TS `{ ok, shouldCloseWindow, processNames }`)
fn close_preview_from_fault_value(value: &Value) -> TerminalTabClosePreview {
    TerminalTabClosePreview {
        is_ok: value.get("ok").and_then(Value::as_bool) == Some(true),
        should_close_window: value.get("shouldCloseWindow").and_then(Value::as_bool) == Some(true),
        process_names: value
            .get("processNames")
            .and_then(Value::as_array)
            .map(|names| {
                names
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            }),
        error: None,
    }
}

/// 닫으면 끝나는 프로그램 이름. 읽지 못하면 `None`이라 닫지 않는다
fn read_pane_close_info(
    runtime: &Arc<DesktopRuntime>,
    task_id: &str,
    pane_id: &str,
    cx: &App,
) -> Task<Option<Vec<String>>> {
    let fault = cx.global::<AppServices>().check_fault(
        PANE_CLOSE_INFO_SERVICE,
        &serde_json::json!([task_id, pane_id]).to_string(),
    );
    let executor = cx.background_executor().clone();
    let runtime = Arc::clone(runtime);
    let (task_id, pane_id) = (task_id.to_string(), pane_id.to_string());
    cx.background_spawn(async move {
        if let FaultOutcome::Result(value) = &fault {
            return Some(process_names_from_fault_value(value));
        }
        apply_fault(fault, &executor).await.ok()?;
        let info = runtime
            .pane_mirror()
            .get_mobile_pane_close_info(&task_id, &pane_id)
            .ok()?;
        Some(info.process_names)
    })
}

/// pane을 닫는다. 닫혔으면 `true`
fn close_pane(runtime: &Arc<DesktopRuntime>, task_id: &str, pane_id: &str, cx: &App) -> Task<bool> {
    let fault = cx.global::<AppServices>().check_fault(
        CLOSE_PANE_SERVICE,
        &serde_json::json!([task_id, pane_id]).to_string(),
    );
    let executor = cx.background_executor().clone();
    let runtime = Arc::clone(runtime);
    let (task_id, pane_id) = (task_id.to_string(), pane_id.to_string());
    cx.background_spawn(async move {
        if let FaultOutcome::Result(_) = &fault {
            return true;
        }
        if apply_fault(fault, &executor).await.is_err() {
            return false;
        }
        runtime
            .pane_mirror()
            .close_mobile_pane(&task_id, &pane_id)
            .is_ok()
    })
}

/// QA 고장 주입 값(`{ processNames }`)
fn process_names_from_fault_value(value: &Value) -> Vec<String> {
    value
        .get("processNames")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
