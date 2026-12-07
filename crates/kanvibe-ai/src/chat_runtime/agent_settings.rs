//! New chat 탭의 에이전트 설정(모델·사고 강도·권한 모드·Fast·Ultracode). Paseo의 에이전트 설정을 따라,
//! 고를 수 있는 선택지 목록을 만들고 고른 값을 CLI가 받는 모양으로 옮긴다.
//!
//! Claude는 처음 띄울 때 실행 인자로 넘기고, 대화 중에 바꾸면 다음 메시지 앞에 제어 요청으로 보낸다.
//! Codex는 매 `turn/start`에 설정을 실어 보내 다음 턴부터 적용된다.

use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// 사고 강도 슬라이더의 한 칸. id는 CLI에 그대로 넘기는 값이다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatEffortLevel {
    pub id: String,
    pub label: String,
}

/// 모델 시트의 한 줄
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatAgentModel {
    /// Claude는 `--model` 별칭, Codex는 slug
    pub id: String,
    pub label: String,
    pub description: String,
    /// 낮은 단계부터. 비어 있으면 사고 강도를 고를 수 없다
    pub effort_levels: Vec<ChatEffortLevel>,
    /// 사고 강도를 고르지 않았을 때 CLI가 쓰는 단계. 알 수 없으면 `None`이다
    pub default_effort: Option<String>,
    pub supports_fast: bool,
    pub supports_ultracode: bool,
}

/// 권한 모드 목록의 한 줄. 위험한 모드는 화면이 경고 색으로 그린다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatAgentMode {
    pub id: String,
    pub label: String,
    pub description: String,
    pub is_dangerous: bool,
}

/// 제공자 하나의 고를 수 있는 모델과 권한 모드
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatAgentCatalog {
    pub provider: ChatProvider,
    pub models: Vec<ChatAgentModel>,
    pub modes: Vec<ChatAgentMode>,
}

/// 설정 시트가 그리는 값. 첫 메시지 전에는 다른 CLI의 모델을 골라 CLI를 바꿀 수 있어 두 CLI의 목록을 함께 담는다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatAgentSettingsState {
    pub provider: ChatProvider,
    pub settings: ChatAgentSettings,
    /// 대화를 시작한 탭은 그 CLI에 묶인다
    pub can_change_provider: bool,
    pub catalogs: Vec<ChatAgentCatalog>,
}

/// 설정이 선택지 목록에 없을 때의 이유. 화면은 글을 그대로 보인다
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ChatAgentSettingsError(pub String);

fn effort_label(id: &str) -> &str {
    match id {
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "xhigh" => "Extra High",
        "max" => "Max",
        "ultra" => "Ultra",
        other => other,
    }
}

fn effort_levels<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<ChatEffortLevel> {
    ids.into_iter()
        .map(|id| ChatEffortLevel {
            id: id.to_string(),
            label: effort_label(id).to_string(),
        })
        .collect()
}

const CLAUDE_EFFORT_LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Claude Code가 `--model`로 받는 별칭. 계정별 실제 목록은 CLI 밖에서 읽을 수 없어, 공식 별칭과 Paseo의 설명을 옮긴다.
/// Fast는 Opus와 Fable만 받는다
const CLAUDE_MODELS: [(&str, &str, &str, bool); 4] = [
    ("opus", "Opus", "Most capable for complex work", true),
    ("fable", "Fable", "Latest frontier model", true),
    ("sonnet", "Sonnet", "Best for everyday tasks", false),
    ("haiku", "Haiku", "Fastest for quick answers", false),
];

/// `--permission-mode` 값과 Paseo의 이름. Bypass만 위험한 모드다
const CLAUDE_MODES: [(&str, &str, &str, bool); 5] = [
    ("plan", "Plan mode", "Plans before making changes", false),
    ("default", "Always ask", "Asks before every tool use", false),
    (
        "acceptEdits",
        "Accept file edits",
        "Edits files without asking",
        false,
    ),
    ("auto", "Auto mode", "Claude decides when to ask", false),
    (
        "bypassPermissions",
        "Bypass",
        "Runs every tool without asking",
        true,
    ),
];

/// Codex 권한 모드 ID. 승인 정책과 샌드박스를 함께 정한다(Paseo의 Default Permissions·Full Access)
const CODEX_MODE_DEFAULT: &str = "auto";
const CODEX_MODE_FULL_ACCESS: &str = "full-access";

pub fn claude_agent_catalog() -> ChatAgentCatalog {
    let models = CLAUDE_MODELS
        .iter()
        .map(|(id, label, description, supports_fast)| ChatAgentModel {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            effort_levels: effort_levels(CLAUDE_EFFORT_LEVELS),
            default_effort: None,
            supports_fast: *supports_fast,
            supports_ultracode: true,
        })
        .collect();
    let modes = CLAUDE_MODES
        .iter()
        .map(|(id, label, description, is_dangerous)| ChatAgentMode {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            is_dangerous: *is_dangerous,
        })
        .collect();
    ChatAgentCatalog {
        provider: ChatProvider::Claude,
        models,
        modes,
    }
}

fn codex_modes() -> Vec<ChatAgentMode> {
    vec![
        ChatAgentMode {
            id: CODEX_MODE_DEFAULT.into(),
            label: "Default permissions".into(),
            description: "Works in the folder and asks before going outside it".into(),
            is_dangerous: false,
        },
        ChatAgentMode {
            id: CODEX_MODE_FULL_ACCESS.into(),
            label: "Full access".into(),
            description: "Runs every command without asking or a sandbox".into(),
            is_dangerous: true,
        },
    ]
}

fn non_empty_text(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
}

/// Codex가 계정 기준으로 받아 둔 모델 캐시(`~/.codex/models_cache.json`)에서 목록에 보이는 모델을 우선순위 순으로 읽는다
pub fn parse_codex_agent_catalog(cache: &Value) -> ChatAgentCatalog {
    let mut listed: Vec<&Map<String, Value>> = cache
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter(|model| {
            model.get("visibility").and_then(Value::as_str) == Some("list")
                && non_empty_text(model.get("slug")).is_some()
        })
        .collect();
    listed.sort_by(|left, right| {
        let priority = |model: &Map<String, Value>| {
            model
                .get("priority")
                .and_then(Value::as_f64)
                .unwrap_or_default()
        };
        priority(left).total_cmp(&priority(right))
    });
    ChatAgentCatalog {
        provider: ChatProvider::Codex,
        models: listed.into_iter().map(codex_model).collect(),
        modes: codex_modes(),
    }
}

fn codex_model(model: &Map<String, Value>) -> ChatAgentModel {
    let slug = non_empty_text(model.get("slug")).unwrap_or_default();
    let efforts: Vec<&str> = model
        .get("supported_reasoning_levels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|level| non_empty_text(level.get("effort")))
        .collect();
    let supports_fast = model
        .get("service_tiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|tier| tier.get("id").and_then(Value::as_str) == Some("priority"));
    ChatAgentModel {
        id: slug.to_string(),
        label: non_empty_text(model.get("display_name"))
            .unwrap_or(slug)
            .to_string(),
        description: non_empty_text(model.get("description"))
            .unwrap_or_default()
            .to_string(),
        effort_levels: effort_levels(efforts),
        default_effort: non_empty_text(model.get("default_reasoning_level")).map(str::to_string),
        supports_fast,
        supports_ultracode: false,
    }
}

impl ChatAgentCatalog {
    fn model(&self, id: &str) -> Option<&ChatAgentModel> {
        self.models.iter().find(|model| model.id == id)
    }

    /// 고른 값이 목록에 있는지 확인하고, 그 모델이 받지 않는 Fast·Ultracode는 끈다.
    /// 모델을 고르지 않았으면 CLI 기본 모델이 무엇인지 몰라, 목록의 어느 모델이든 받는 값이면 받아들인다
    pub fn validate(
        &self,
        settings: &ChatAgentSettings,
    ) -> Result<ChatAgentSettings, ChatAgentSettingsError> {
        let candidates: Vec<&ChatAgentModel> =
            match settings.model.as_deref() {
                Some(id) => vec![self.model(id).ok_or_else(|| {
                    ChatAgentSettingsError(format!("고를 수 없는 모델입니다: {id}"))
                })?],
                None => self.models.iter().collect(),
            };
        if let Some(effort) = settings.effort.as_deref() {
            let is_listed = candidates
                .iter()
                .any(|model| model.effort_levels.iter().any(|level| level.id == effort));
            if !is_listed {
                return Err(ChatAgentSettingsError(format!(
                    "이 모델은 사고 강도 {effort}를 받지 않습니다."
                )));
            }
        }
        if let Some(mode) = settings.mode.as_deref()
            && !self.modes.iter().any(|candidate| candidate.id == mode)
        {
            return Err(ChatAgentSettingsError(format!(
                "고를 수 없는 권한 모드입니다: {mode}"
            )));
        }
        Ok(ChatAgentSettings {
            is_fast: settings.is_fast && candidates.iter().any(|model| model.supports_fast),
            is_ultracode: settings.is_ultracode
                && candidates.iter().any(|model| model.supports_ultracode),
            ..settings.clone()
        })
    }
}

/// Claude를 처음 띄울 때 설정을 옮긴 실행 인자. Bypass는 대화 중에도 고를 수 있도록 늘 허용해 두되,
/// 사용자가 그 모드를 고르기 전에는 켜지 않는다(Paseo와 같다)
pub fn claude_settings_arguments(settings: &ChatAgentSettings) -> Vec<String> {
    let mut arguments = vec!["--allow-dangerously-skip-permissions".to_string()];
    let flags = [
        ("--model", settings.model.as_deref()),
        ("--effort", settings.effort.as_deref()),
        ("--permission-mode", settings.mode.as_deref()),
    ];
    for (flag, value) in flags {
        if let Some(value) = value {
            arguments.extend([flag.to_string(), value.to_string()]);
        }
    }
    if settings.is_fast || settings.is_ultracode {
        let flag_settings = json!({
            "fastMode": settings.is_fast,
            "ultracode": settings.is_ultracode,
        });
        arguments.extend(["--settings".to_string(), flag_settings.to_string()]);
    }
    arguments
}

/// 띄울 때 넘긴 설정(`applied`)에서 지금 설정(`desired`)으로 옮기는 제어 요청들.
/// 고르지 않음으로 되돌린 모델·모드는 CLI 기본값으로 돌린다. effort를 바꿀 때 ultracode를 빼면 CLI가 ultracode를 끄므로 함께 보낸다
pub fn claude_settings_requests(
    applied: &ChatAgentSettings,
    desired: &ChatAgentSettings,
) -> Vec<Value> {
    let mut requests = Vec::new();
    if applied.model != desired.model {
        requests.push(json!({
            "subtype": "set_model",
            "model": desired.model.as_deref().unwrap_or("default"),
        }));
    }
    if applied.mode != desired.mode {
        requests.push(json!({
            "subtype": "set_permission_mode",
            "mode": desired.mode.as_deref().unwrap_or("default"),
        }));
    }
    if applied.effort != desired.effort || applied.is_ultracode != desired.is_ultracode {
        let mut flag_settings = Map::new();
        if let Some(effort) = desired.effort.as_deref() {
            flag_settings.insert("effortLevel".into(), effort.into());
        }
        flag_settings.insert("ultracode".into(), desired.is_ultracode.into());
        requests.push(json!({ "subtype": "apply_flag_settings", "settings": flag_settings }));
    }
    if applied.is_fast != desired.is_fast {
        requests.push(json!({
            "subtype": "apply_flag_settings",
            "settings": { "fastMode": desired.is_fast },
        }));
    }
    requests
}

/// `turn/start`에 더할 설정. 서버는 이 턴과 이후 턴에 적용한다.
/// 고르지 않은 모델·사고 강도·모드는 빼서 Codex 설정을 따른다. Fast를 끄면 표준 속도(`default`)로 되돌린다
pub fn codex_turn_settings(settings: &ChatAgentSettings) -> Map<String, Value> {
    let mut params = Map::new();
    if let Some(model) = settings.model.as_deref() {
        params.insert("model".into(), model.into());
    }
    if let Some(effort) = settings.effort.as_deref() {
        params.insert("effort".into(), effort.into());
    }
    let service_tier = match settings.is_fast {
        true => "priority",
        false => "default",
    };
    params.insert("serviceTier".into(), service_tier.into());
    match settings.mode.as_deref() {
        Some(CODEX_MODE_FULL_ACCESS) => {
            params.insert("approvalPolicy".into(), "never".into());
            params.insert(
                "sandboxPolicy".into(),
                json!({ "type": "dangerFullAccess" }),
            );
        }
        Some(CODEX_MODE_DEFAULT) => {
            params.insert("approvalPolicy".into(), "on-request".into());
            params.insert("sandboxPolicy".into(), json!({ "type": "workspaceWrite" }));
        }
        _ => {}
    }
    params
}

#[cfg(test)]
mod tests;
