use super::*;

fn settings(model: Option<&str>, effort: Option<&str>, mode: Option<&str>) -> ChatAgentSettings {
    ChatAgentSettings {
        model: model.map(str::to_string),
        effort: effort.map(str::to_string),
        mode: mode.map(str::to_string),
        ..ChatAgentSettings::default()
    }
}

fn codex_cache() -> Value {
    json!({
        "models": [
            {
                "slug": "gpt-6.2-astra", "display_name": "GPT-6.2-Astra", "description": "Most capable",
                "visibility": "list", "priority": 2, "default_reasoning_level": "low",
                "supported_reasoning_levels": [{ "effort": "low" }, { "effort": "ultra" }],
                "service_tiers": [{ "id": "priority" }],
            },
            {
                "slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "description": "Fast, go-to model",
                "visibility": "list", "priority": 1,
                "supported_reasoning_levels": [{ "effort": "medium" }],
                "service_tiers": [],
            },
            { "slug": "hidden", "visibility": "hide", "priority": 0 },
        ],
    })
}

#[test]
fn the_codex_catalog_lists_visible_models_by_priority_with_their_descriptions() {
    let catalog = parse_codex_agent_catalog(&codex_cache());

    let ids: Vec<&str> = catalog
        .models
        .iter()
        .map(|model| model.id.as_str())
        .collect();
    assert_eq!(ids, ["gpt-6.2-sol", "gpt-6.2-astra"]);
    let astra = &catalog.models[1];
    assert_eq!(astra.description, "Most capable");
    assert_eq!(astra.default_effort.as_deref(), Some("low"));
    assert_eq!(astra.effort_levels[1].label, "Ultra");
    assert!(astra.supports_fast);
    assert!(!catalog.models[0].supports_fast);
    assert!(!astra.supports_ultracode, "Codex에는 ultracode가 없다");
    let modes: Vec<&str> = catalog.modes.iter().map(|mode| mode.id.as_str()).collect();
    assert_eq!(modes, ["auto", "full-access"]);
}

#[test]
fn the_claude_catalog_offers_paseo_modes_and_marks_only_bypass_dangerous() {
    let catalog = claude_agent_catalog();

    let modes: Vec<(&str, bool)> = catalog
        .modes
        .iter()
        .map(|mode| (mode.id.as_str(), mode.is_dangerous))
        .collect();
    assert_eq!(
        modes,
        [
            ("plan", false),
            ("default", false),
            ("acceptEdits", false),
            ("auto", false),
            ("bypassPermissions", true),
        ]
    );
    let opus = catalog.model("opus").unwrap();
    assert!(opus.supports_fast && opus.supports_ultracode);
    assert_eq!(opus.effort_levels.last().unwrap().id, "max");
    assert!(!catalog.model("haiku").unwrap().supports_fast);
}

#[test]
fn validation_rejects_values_outside_the_catalog() {
    let catalog = parse_codex_agent_catalog(&codex_cache());

    assert!(
        catalog
            .validate(&settings(Some("--yolo"), None, None))
            .is_err()
    );
    assert!(
        catalog
            .validate(&settings(Some("gpt-6.2-sol"), Some("ultra"), None))
            .is_err(),
        "Sol은 ultra를 받지 않는다"
    );
    assert!(
        catalog
            .validate(&settings(None, None, Some("plan")))
            .is_err()
    );
    assert!(
        catalog
            .validate(&settings(None, Some("ultra"), Some("full-access")))
            .is_ok(),
        "모델을 고르지 않았으면 어느 모델이든 받는 값을 받는다"
    );
}

#[test]
fn validation_turns_off_fast_and_ultracode_the_model_cannot_use() {
    let claude = claude_agent_catalog();
    let haiku = ChatAgentSettings {
        is_fast: true,
        is_ultracode: true,
        ..settings(Some("haiku"), None, None)
    };

    let validated = claude.validate(&haiku).unwrap();

    assert!(!validated.is_fast);
    assert!(validated.is_ultracode);
}

#[test]
fn claude_launch_arguments_carry_the_settings_and_keep_bypass_available() {
    let chosen = ChatAgentSettings {
        is_fast: true,
        ..settings(Some("opus"), Some("max"), Some("plan"))
    };

    let arguments = claude_settings_arguments(&chosen);

    assert_eq!(
        arguments,
        [
            "--allow-dangerously-skip-permissions",
            "--model",
            "opus",
            "--effort",
            "max",
            "--permission-mode",
            "plan",
            "--settings",
            r#"{"fastMode":true,"ultracode":false}"#,
        ]
    );
    assert_eq!(
        claude_settings_arguments(&ChatAgentSettings::default()),
        ["--allow-dangerously-skip-permissions"],
        "고르지 않은 값은 사용자의 Claude 설정을 따른다"
    );
}

#[test]
fn claude_sends_only_the_changed_settings_as_control_requests() {
    let applied = settings(Some("opus"), Some("low"), None);
    let desired = ChatAgentSettings {
        is_ultracode: true,
        ..settings(None, Some("high"), Some("bypassPermissions"))
    };

    let requests = claude_settings_requests(&applied, &desired);

    assert_eq!(
        requests,
        [
            json!({ "subtype": "set_model", "model": "default" }),
            json!({ "subtype": "set_permission_mode", "mode": "bypassPermissions" }),
            json!({
                "subtype": "apply_flag_settings",
                "settings": { "effortLevel": "high", "ultracode": true },
            }),
        ]
    );
    assert!(claude_settings_requests(&desired, &desired).is_empty());
}

#[test]
fn codex_turns_carry_the_model_effort_speed_and_permission_preset() {
    let full_access = ChatAgentSettings {
        is_fast: true,
        ..settings(Some("gpt-6.2-sol"), Some("high"), Some("full-access"))
    };

    let params = codex_turn_settings(&full_access);

    assert_eq!(
        Value::Object(params),
        json!({
            "model": "gpt-6.2-sol",
            "effort": "high",
            "serviceTier": "priority",
            "approvalPolicy": "never",
            "sandboxPolicy": { "type": "dangerFullAccess" },
        })
    );
    assert_eq!(
        Value::Object(codex_turn_settings(&ChatAgentSettings::default())),
        json!({ "serviceTier": "default" }),
        "고르지 않은 값은 Codex 설정을 따른다"
    );
}
