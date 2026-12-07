//! New chat 탭의 에이전트 설정 팝오버(Paseo 설정 시트). 가짜 채팅 탭 서비스로 설정과 선택지를 정하고,
//! 화면에서 누른 모드·사고 강도·Fast·다른 CLI 모델이 서비스에 어떤 값으로 가는지 확인한다.

mod task_detail_pane_chat_support;

use std::sync::{Arc, Mutex};

use gpui_kit::{VisualTestContext, gpui};
use kanvibe_app::qa::targets::{QaTargetRegistry, TargetQuery};
use serde_json::{Value, json};
use task_detail_pane_chat_support::*;

const GET_SETTINGS: &str = "chatTab.getAgentSettings";
const SET_SETTINGS: &str = "chatTab.setAgentSettings";

fn catalogs() -> Value {
    json!([
        { "provider": "claude",
          "models": [
            { "id": "opus", "label": "Opus", "description": "Most capable for complex work",
              "effortLevels": [{ "id": "low", "label": "Low" }, { "id": "high", "label": "High" }, { "id": "max", "label": "Max" }],
              "defaultEffort": null, "supportsFast": true, "supportsUltracode": true }],
          "modes": [
            { "id": "default", "label": "Always ask", "description": "Ask before tools", "isDangerous": false },
            { "id": "bypassPermissions", "label": "Bypass", "description": "Skip all permission prompts", "isDangerous": true }] },
        { "provider": "codex",
          "models": [
            { "id": "gpt-6.2-sol", "label": "GPT-6.2-Sol", "description": "Fast, go-to model",
              "effortLevels": [{ "id": "medium", "label": "Medium" }],
              "defaultEffort": "medium", "supportsFast": false, "supportsUltracode": false }],
          "modes": [{ "id": "auto", "label": "Default permissions", "description": "Ask first", "isDangerous": false }] },
    ])
}

/// 서비스가 저장한 설정을 그대로 돌려주는 가짜 채팅 탭 서비스
fn settings_backend() -> FakeBackend {
    let mut value = snapshot("chat-token");
    value["provider"] = json!("claude");
    value["modelPicker"] =
        json!({ "supported": true, "mode": "agent-settings", "supportsApi": true });
    let backend = FakeBackend::new();
    backend.respond("paneChat.getPaneChatSnapshot", value);
    let stored = Arc::new(Mutex::new((
        json!("claude"),
        json!({ "model": null, "effort": null, "mode": null, "isFast": false, "isUltracode": false }),
    )));
    let state = |stored: &(Value, Value)| json!({ "provider": stored.0, "settings": stored.1, "canChangeProvider": true, "catalogs": catalogs() });
    let reader = stored.clone();
    backend.respond_with(GET_SETTINGS, move |_| Ok(state(&reader.lock().unwrap())));
    backend.respond_with(SET_SETTINGS, move |args| {
        let mut stored = stored.lock().unwrap();
        stored.1 = args[2].clone();
        if !args[3].is_null() {
            stored.0 = args[3].clone();
        }
        Ok(state(&stored))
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

fn last_settings(backend: &FakeBackend) -> (Value, Value) {
    let call = backend.last_call(SET_SETTINGS).expect("settings were sent");
    (call[2].clone(), call[3].clone())
}

#[gpui::test]
fn the_agent_settings_sheet_sends_each_choice_to_the_chat_tab(cx: &mut gpui_kit::TestAppContext) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let backend = settings_backend();
    let (view, cx) = open_view(cx, &backend, None, None);
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    assert_eq!(backend.call_count(GET_SETTINGS), 1);
    assert_eq!(
        backend.last_call(GET_SETTINGS).unwrap(),
        [json!("task-1"), json!("chat-token")]
    );
    assert_eq!(backend.call_count("paneChat.openPaneChatModelPicker"), 0);

    click(cx, "menuitemradio", "Bypass");
    assert_eq!(last_settings(&backend).0["mode"], "bypassPermissions");

    click(cx, "switch", "Fast");
    let (settings, provider) = last_settings(&backend);
    assert_eq!(settings["isFast"], true);
    assert_eq!(
        settings["mode"], "bypassPermissions",
        "앞서 고른 모드를 지킨다"
    );
    assert!(provider.is_null());

    click(cx, "button", "Max");
    assert_eq!(last_settings(&backend).0["effort"], "max");

    // 첫 메시지 전에는 다른 CLI의 모델을 고르면 CLI도 바꾸고 그 모델만 남긴다.
    // 모델 페이지는 지금 CLI만 펼쳐 두므로 Codex 카드를 먼저 연다
    click(cx, "button", &t("agentModel"));
    assert!(
        is_visible(cx, "menuitemradio", "Opus"),
        "지금 CLI 카드는 펼쳐서 연다"
    );
    assert!(
        !is_visible(cx, "menuitemradio", "GPT-6.2-Sol"),
        "다른 CLI 카드는 접어서 연다"
    );
    let codex_models =
        translator().translate_with("paneChat.agentProviderModels", &[("provider", "Codex")]);
    click(cx, "button", &codex_models);
    click(cx, "menuitemradio", "GPT-6.2-Sol");
    let (settings, provider) = last_settings(&backend);
    assert_eq!(provider, "codex");
    assert_eq!(settings["model"], "gpt-6.2-sol");
    assert!(settings["mode"].is_null() && settings["effort"].is_null());
    assert_eq!(settings["isFast"], false);
}

#[gpui::test]
fn pressing_the_model_button_again_closes_the_sheet(cx: &mut gpui_kit::TestAppContext) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let backend = settings_backend();
    let (view, cx) = open_view(cx, &backend, None, None);
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    click(cx, "menuitemradio", "Bypass");
    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    settle(cx);
    let query: TargetQuery =
        serde_json::from_value(json!({ "role": "menuitemradio", "name": "Bypass", "exact": true }))
            .unwrap();
    cx.update(|window, cx| {
        let window_id = window.window_handle().window_id();
        cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
        window.refresh();
    });
    settle(cx);
    let is_open = cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
            .is_some()
    });
    assert!(!is_open);
}
