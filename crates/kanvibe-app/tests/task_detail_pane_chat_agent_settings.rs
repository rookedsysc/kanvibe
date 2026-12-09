//! New chat 탭의 모델 버튼. 기존 CLI 채팅과 같은 모델 팝오버를 열고, 팝오버 아래에 모드와 Ultracode를 둔다.
//! 가짜 채팅 탭 서비스로 설정과 선택지를 정하고, 화면에서 누른 값이 서비스에 어떤 변경으로 가는지 확인한다.

mod task_detail_pane_chat_support;

use std::sync::{Arc, Mutex};

use gpui_kit::{VisualTestContext, gpui};
use kanvibe_app::qa::targets::{QaTargetRegistry, TargetQuery};
use serde_json::{Value, json};
use task_detail_pane_chat_support::*;

const GET_SETTINGS: &str = "paneChat.getPaneChatModelSettings";
const CHANGE_SETTING: &str = "paneChat.changePaneChatModelSetting";

fn model_settings(stored: &Value) -> Value {
    json!({
        "model": "opus", "effort": stored["effort"], "isFast": stored["isFast"],
        "models": [
            { "id": "opus", "label": "Opus", "supportsFast": true,
              "effortLevels": [{ "id": "low", "label": "Low" }, { "id": "high", "label": "High" }, { "id": "max", "label": "Max" }] }],
        "modes": [
            { "id": "default", "label": "Always ask", "description": "Ask before tools", "isDangerous": false },
            { "id": "bypassPermissions", "label": "Bypass", "description": "Skip all permission prompts", "isDangerous": true }],
        "mode": stored["mode"],
        "isUltracode": stored["isUltracode"],
    })
}

/// 서비스가 받은 변경을 저장하고 다시 읽으면 그 값을 돌려주는 가짜 채팅 탭 서비스
fn settings_backend() -> FakeBackend {
    let stored = Arc::new(Mutex::new(
        json!({ "effort": null, "mode": "default", "isFast": false, "isUltracode": false }),
    ));
    let mut value = snapshot("chat-token");
    value["provider"] = json!("claude");
    value["modelPicker"] =
        json!({ "supported": true, "mode": "agent-settings", "supportsApi": true });
    value["modelSettings"] = model_settings(&stored.lock().unwrap());
    let backend = FakeBackend::new();
    backend.respond("paneChat.getPaneChatSnapshot", value);
    let reader = stored.clone();
    backend.respond_with(GET_SETTINGS, move |_| {
        Ok(model_settings(&reader.lock().unwrap()))
    });
    backend.respond_with(CHANGE_SETTING, move |args| {
        let change = &args[2];
        let mut stored = stored.lock().unwrap();
        match change["kind"].as_str().unwrap() {
            "mode" => stored["mode"] = change["mode"].clone(),
            "ultracode" => stored["isUltracode"] = change["isUltracode"].clone(),
            "fast" => stored["isFast"] = change["isFast"].clone(),
            "effort" => stored["effort"] = change["effort"].clone(),
            _ => {}
        }
        Ok(json!({ "success": true }))
    });
    backend
}

fn click(cx: &mut VisualTestContext, role: &str, name: &str) {
    cx.update(|window, cx| {
        let window_id = window.window_handle().window_id();
        cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
        window.refresh();
    });
    settle(cx);
    let query: TargetQuery =
        serde_json::from_value(json!({ "role": role, "name": name, "exact": true })).unwrap();
    let bounds = cx
        .update(|window, cx| {
            let window_id = window.window_handle().window_id();
            cx.global::<QaTargetRegistry>().find(window_id, &query)
        })
        .unwrap_or_else(|| panic!("{role} {name} not found"));
    cx.simulate_click(bounds.center(), gpui_kit::Modifiers::default());
    settle(cx);
}

fn is_visible(cx: &mut VisualTestContext, role: &str, name: &str) -> bool {
    cx.update(|window, cx| {
        let window_id = window.window_handle().window_id();
        cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
        window.refresh();
    });
    settle(cx);
    let query: TargetQuery =
        serde_json::from_value(json!({ "role": role, "name": name, "exact": true })).unwrap();
    cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
            .is_some()
    })
}

fn last_change(backend: &FakeBackend) -> Value {
    backend
        .last_call(CHANGE_SETTING)
        .expect("a change was sent")[2]
        .clone()
}

#[gpui::test]
fn the_new_chat_model_button_opens_the_model_popover_with_mode_and_ultracode(
    cx: &mut gpui_kit::TestAppContext,
) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let backend = settings_backend();
    let (view, cx) = open_view(cx, &backend, None, None);
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.model_picker().is_some()));
    assert_eq!(
        backend.last_call(GET_SETTINGS).unwrap(),
        [json!("task-1"), json!("chat-token")]
    );
    assert_eq!(backend.call_count("paneChat.openPaneChatModelPicker"), 0);

    click(cx, "menuitemradio", "Bypass");
    assert_eq!(
        last_change(&backend),
        json!({ "kind": "mode", "mode": "bypassPermissions" })
    );

    click(cx, "switch", &t("agentUltracode"));
    assert_eq!(
        last_change(&backend),
        json!({ "kind": "ultracode", "isUltracode": true })
    );

    click(cx, "switch", &t("fastMode"));
    assert_eq!(
        last_change(&backend),
        json!({ "kind": "fast", "isFast": true })
    );

    click(cx, "button", "Max");
    assert_eq!(
        last_change(&backend),
        json!({ "kind": "effort", "effort": "max" })
    );
}

#[gpui::test]
fn pressing_the_model_button_again_closes_the_popover(cx: &mut gpui_kit::TestAppContext) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let backend = settings_backend();
    let (view, cx) = open_view(cx, &backend, None, None);
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    assert!(is_visible(cx, "menuitemradio", "Bypass"));
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    assert!(!is_visible(cx, "menuitemradio", "Bypass"));
}
