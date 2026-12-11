//! 채팅 탭의 pane 채팅 화면이 부르는 서비스. 터미널 pane 대신 KanVibe가 띄운 CLI 엔진에 같은 호출 이름으로 답한다.
//! `pane_id` 자리에 채팅 탭 ID가 오고, 보내기 권한 토큰도 그 탭에서 만든다. 엔진이 할 수 없는 호출은 이유를 담아 거절한다.

use std::sync::Arc;

use gpui_kit::{App, BackgroundExecutor};
use kanvibe_ai::chat_runtime::agent_settings::ChatAgentCatalog;
use kanvibe_ai::chat_runtime::{ApprovalDecision, ChatRunState};
use kanvibe_ai::pane_chat::claude_prompt::{PaneChatPromptOption, PaneChatPromptScreen};
use kanvibe_ai::pane_chat::model_settings::{
    PaneChatEffortLevel, PaneChatModeOption, PaneChatModelOption, PaneChatModelOptionKeyOrder,
    PaneChatModelSettingChange, PaneChatModelSettings,
};
use kanvibe_ai::pane_chat::snapshot::{
    PaneChatAgentActivity, PaneChatComposerCapabilities, PaneChatInputState, PaneChatModelPicker,
    PaneChatModelPickerMode, PaneChatPrompt, PaneChatSnapshot, PaneChatTranscript,
    PaneChatTranscriptStatus,
};
use kanvibe_ai::providers::AiSessionProvider;
use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider, ChatTab};
use kanvibe_domain::i18n::Translator;
use kanvibe_domain::pane_chat::PaneChatPromptAnswer;
use serde_json::{Value, json};

use super::registry::{ChatTabError, ChatTabRegistry};
use crate::blocking_call::run_blocking_call;
use crate::views::task_detail::pane_chat::backend::{
    PaneChatBackend, PaneChatCall, PaneChatCallError, PaneChatConnectionSignal,
    PaneChatConnectionWatch, PaneChatRequest, RuntimePaneChatBackend,
};

/// 허용 요청 카드의 선택지 번호
const ALLOW_OPTION_NUMBER: u64 = 1;
const DENY_OPTION_NUMBER: u64 = 2;

pub struct KanvibeChatBackend {
    registry: ChatTabRegistry,
    /// 앱 설정 호출(입력란 높이 같은 화면 설정)은 터미널 pane 채팅과 같은 저장소로 보낸다
    app_settings: Arc<dyn PaneChatBackend>,
    executor: BackgroundExecutor,
    translator: Translator,
}

impl KanvibeChatBackend {
    pub fn from_app(
        registry: ChatTabRegistry,
        translator: Translator,
        cx: &App,
    ) -> Arc<dyn PaneChatBackend> {
        Arc::new(Self {
            registry,
            app_settings: RuntimePaneChatBackend::from_app(cx),
            executor: cx.background_executor().clone(),
            translator,
        })
    }
}

impl PaneChatBackend for KanvibeChatBackend {
    fn call(&self, request: PaneChatRequest) -> PaneChatCall {
        if request.target.starts_with("appSettings.") {
            return self.app_settings.call(request);
        }
        let registry = self.registry.clone();
        let translator = self.translator;
        let is_test = self.executor.is_test();
        Box::pin(async move {
            run_blocking_call(is_test, move || {
                dispatch(&registry, translator, &request)
                    .map_err(|error| PaneChatCallError::new(error.0))
            })
            .await
        })
    }

    fn watch_connection(
        &self,
        task_id: &str,
        signal: PaneChatConnectionSignal,
    ) -> Option<PaneChatConnectionWatch> {
        Some(Box::new(self.registry.watch(task_id, signal)))
    }
}

fn text_argument(request: &PaneChatRequest, index: usize) -> &str {
    request
        .arguments
        .get(index)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// 보내기 권한 토큰은 `chat:<탭 ID>`다
fn tab_id_from_token(token: &str) -> Result<&str, ChatTabError> {
    token
        .strip_prefix(CHAT_TOKEN_PREFIX)
        .ok_or_else(|| ChatTabError("채팅 탭이 바뀌어 보내지 않았습니다.".into()))
}

const CHAT_TOKEN_PREFIX: &str = "chat:";

fn dispatch(
    registry: &ChatTabRegistry,
    translator: Translator,
    request: &PaneChatRequest,
) -> Result<Value, ChatTabError> {
    let success = || Ok(json!({ "success": true }));
    match request.target {
        "paneChat.getPaneChatSnapshot" => {
            let tab_id = text_argument(request, 1);
            registry.restore_history(tab_id)?;
            let (tab, state) = registry.tab_state(tab_id)?;
            let catalog = registry.agent_catalog(tab.provider);
            let snapshot = chat_tab_snapshot(&tab, &state, &catalog, translator);
            serde_json::to_value(snapshot).map_err(|error| ChatTabError(error.to_string()))
        }
        "paneChat.sendPaneChatPrompt" => {
            let tab_id = tab_id_from_token(text_argument(request, 1))?;
            registry.send(tab_id, text_argument(request, 2))?;
            success()
        }
        "paneChat.interruptPaneChat" => {
            registry.interrupt(tab_id_from_token(text_argument(request, 1))?)?;
            success()
        }
        "paneChat.answerPaneChatPrompt" => {
            let tab_id = tab_id_from_token(text_argument(request, 1))?;
            let approval_id = text_argument(request, 2);
            let answer: Option<PaneChatPromptAnswer> = request
                .arguments
                .get(3)
                .and_then(|value| serde_json::from_value(value.clone()).ok());
            registry.answer_approval(tab_id, approval_id, approval_decision(answer.as_ref()))?;
            success()
        }
        "paneChat.getPaneChatModelSettings" => {
            let tab_id = tab_id_from_token(text_argument(request, 1))?;
            let (tab, _) = registry.tab_state(tab_id)?;
            let catalog = registry.agent_catalog(tab.provider);
            let settings = tab_model_settings(&tab.agent_settings, &catalog);
            serde_json::to_value(settings).map_err(|error| ChatTabError(error.to_string()))
        }
        "paneChat.changePaneChatModelSetting" => {
            let tab_id = tab_id_from_token(text_argument(request, 1))?;
            let change: PaneChatModelSettingChange = request
                .arguments
                .get(2)
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .ok_or_else(|| ChatTabError("에이전트 설정 값이 올바르지 않습니다.".into()))?;
            let (tab, _) = registry.tab_state(tab_id)?;
            registry.set_agent_settings(tab_id, &changed_settings(tab.agent_settings, change))?;
            success()
        }
        _ => Err(ChatTabError(
            "새 채팅에서는 지원하지 않는 동작입니다.".into(),
        )),
    }
}

/// 모델 버튼과 팝오버가 그리는 지금 설정과 지금 CLI의 선택지. 고르지 않은 모델은 버튼이 "모델 선택"으로 보인다
fn tab_model_settings(
    settings: &ChatAgentSettings,
    catalog: &ChatAgentCatalog,
) -> PaneChatModelSettings {
    let models = catalog
        .models
        .iter()
        .map(|model| PaneChatModelOption {
            id: model.id.clone(),
            label: model.label.clone(),
            effort_levels: model
                .effort_levels
                .iter()
                .map(|level| PaneChatEffortLevel {
                    id: level.id.clone(),
                    label: level.label.clone(),
                })
                .collect(),
            supports_fast: model.supports_fast,
            key_order: PaneChatModelOptionKeyOrder::EffortLevelsFirst,
        })
        .collect();
    let supports_ultracode = catalog
        .models
        .iter()
        .find(|model| settings.model.as_ref() == Some(&model.id))
        .is_some_and(|model| model.supports_ultracode);
    PaneChatModelSettings {
        model: settings.model.clone(),
        effort: settings.effort.clone(),
        is_fast: Some(settings.is_fast),
        models,
        modes: catalog
            .modes
            .iter()
            .map(|mode| PaneChatModeOption {
                id: mode.id.clone(),
                label: mode.label.clone(),
                description: mode.description.clone(),
                is_dangerous: mode.is_dangerous,
            })
            .collect(),
        mode: settings.mode.clone(),
        is_ultracode: supports_ultracode.then_some(settings.is_ultracode),
    }
}

/// 팝오버에서 고른 값 하나를 탭 설정에 옮긴다. 모델을 바꾸면 사고 강도는 그 모델의 기본값으로 돌아간다
fn changed_settings(
    settings: ChatAgentSettings,
    change: PaneChatModelSettingChange,
) -> ChatAgentSettings {
    match change {
        PaneChatModelSettingChange::Model { model } => ChatAgentSettings {
            model: Some(model),
            effort: None,
            ..settings
        },
        PaneChatModelSettingChange::Effort { effort } => ChatAgentSettings {
            effort: Some(effort),
            ..settings
        },
        PaneChatModelSettingChange::Reset => ChatAgentSettings {
            effort: None,
            ..settings
        },
        PaneChatModelSettingChange::Fast { is_fast } => ChatAgentSettings {
            is_fast,
            ..settings
        },
        PaneChatModelSettingChange::Mode { mode } => ChatAgentSettings {
            mode: Some(mode),
            ..settings
        },
        PaneChatModelSettingChange::Ultracode { is_ultracode } => ChatAgentSettings {
            is_ultracode,
            ..settings
        },
    }
}

/// "허용"만 실행을 허락한다. 거절·취소·그 밖의 답은 모두 거절이다
fn approval_decision(answer: Option<&PaneChatPromptAnswer>) -> ApprovalDecision {
    match answer {
        Some(PaneChatPromptAnswer::Option { number })
            if u64::from(*number) == ALLOW_OPTION_NUMBER =>
        {
            ApprovalDecision::Allow
        }
        _ => ApprovalDecision::Deny,
    }
}

pub(super) fn session_provider(provider: ChatProvider) -> AiSessionProvider {
    match provider {
        ChatProvider::Claude => AiSessionProvider::Claude,
        ChatProvider::Codex => AiSessionProvider::Codex,
    }
}

/// 엔진 상태를 pane 채팅 화면이 그리는 스냅샷으로 바꾼다. 메시지는 최신순으로 넘긴다
pub fn chat_tab_snapshot(
    tab: &ChatTab,
    state: &ChatRunState,
    catalog: &ChatAgentCatalog,
    translator: Translator,
) -> PaneChatSnapshot {
    let target = format!("{CHAT_TOKEN_PREFIX}{}", tab.id);
    let newest_first: Vec<_> = state.messages.iter().rev().cloned().collect();
    let message_count = newest_first.len() as u64;
    let prompt = state.approval.as_ref().map(|approval| PaneChatPrompt {
        screen: PaneChatPromptScreen {
            kind: approval.kind,
            title: approval.title.clone(),
            detail: approval.detail.clone(),
            steps_line: None,
            options: vec![
                approval_option(ALLOW_OPTION_NUMBER, translator.translate("allow")),
                approval_option(DENY_OPTION_NUMBER, translator.translate("deny")),
            ],
            highlighted_number: ALLOW_OPTION_NUMBER,
            is_multi_select: false,
            is_text_entry_active: false,
            has_hidden_options: false,
        },
        id: approval.id.clone(),
    });
    PaneChatSnapshot {
        task_id: tab.task_id.clone(),
        pane_id: Some(tab.id.clone()),
        session_type: None,
        provider: Some(session_provider(tab.provider)),
        target_token: Some(target.clone()),
        conversation_key: Some(target),
        // 보낼 대상(채팅 탭)은 늘 있다. 응답 중인지는 `agent_activity`로만 알리고, 그동안 보내기는 `composer`가 막는다.
        // 채팅 탭에는 터미널 입력줄이 없어 `Occupied`(터미널에 남은 초안)를 쓰지 않는다
        can_send: true,
        input_state: PaneChatInputState::Ready,
        input_draft: None,
        agent_activity: match state.is_working {
            true => PaneChatAgentActivity::Working,
            false => PaneChatAgentActivity::Idle,
        },
        screen: String::new(),
        reason: state.error.clone(),
        transcript: PaneChatTranscript {
            status: PaneChatTranscriptStatus::Available,
            reason: None,
            session_id: state.conversation_id.clone(),
            messages: newest_first,
            next_cursor: None,
            epoch: Some(tab.id.clone()),
            seq: Some(message_count),
        },
        // 대화 중에도 설정을 바꿀 수 있어 응답 중에도 버튼을 열어 둔다
        model_picker: PaneChatModelPicker {
            is_supported: true,
            mode: PaneChatModelPickerMode::AgentSettings,
            is_api_supported: Some(true),
        },
        model_settings: Some(tab_model_settings(&tab.agent_settings, catalog)),
        prompt,
        composer: Some(PaneChatComposerCapabilities {
            can_attach: false,
            can_use_skills: false,
            can_mention_files: false,
            can_send_while_busy: Some(false),
            max_attachment_bytes: 0,
            max_attachments: 0,
        }),
    }
}

fn approval_option(number: u64, label: String) -> PaneChatPromptOption {
    PaneChatPromptOption {
        number,
        label,
        description: String::new(),
        is_checked: false,
        is_text_entry: false,
    }
}

#[cfg(test)]
mod tests {
    use kanvibe_ai::chat_runtime::ChatApproval;
    use kanvibe_ai::pane_chat::claude_prompt::PaneChatPromptKind;
    use kanvibe_ai::types::{AggregatedAiMessage, AiMessageRole};
    use kanvibe_domain::i18n::Locale;

    use super::*;

    fn draft_tab() -> ChatTab {
        ChatTab {
            id: "tab-1".into(),
            task_id: "task-1".into(),
            provider: ChatProvider::Codex,
            conversation_id: None,
            title: String::new(),
            position: 0,
            created_at: "2026-12-06 00:00:00".into(),
            agent_settings: ChatAgentSettings {
                model: Some("gpt-6.2-sol".into()),
                effort: Some("high".into()),
                ..ChatAgentSettings::default()
            },
        }
    }

    fn codex_catalog() -> ChatAgentCatalog {
        kanvibe_ai::chat_runtime::agent_settings::parse_codex_agent_catalog(&json!({
            "models": [{ "slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "visibility": "list" }],
        }))
    }

    #[test]
    fn a_running_turn_blocks_sending_and_lists_the_newest_message_first() {
        let state = ChatRunState {
            messages: vec![
                AggregatedAiMessage::plain(AiMessageRole::User, Some("t1"), "ls"),
                AggregatedAiMessage::plain(AiMessageRole::Assistant, Some("t2"), "a.rs"),
            ],
            is_working: true,
            conversation_id: Some("thread-1".into()),
            ..ChatRunState::default()
        };
        let snapshot = chat_tab_snapshot(
            &draft_tab(),
            &state,
            &codex_catalog(),
            Translator::new(Locale::Ko, "chatTab"),
        );

        assert!(snapshot.can_send, "응답 중에도 대화는 보여야 한다");
        assert_eq!(snapshot.agent_activity, PaneChatAgentActivity::Working);
        assert_eq!(
            snapshot.input_state,
            PaneChatInputState::Ready,
            "채팅 탭은 터미널 입력줄이 없어 응답 중에도 `Occupied`(터미널 초안)를 쓰지 않는다"
        );
        assert_eq!(snapshot.target_token.as_deref(), Some("chat:tab-1"));
        assert_eq!(snapshot.provider, Some(AiSessionProvider::Codex));
        assert_eq!(snapshot.transcript.messages[0].full_text, "a.rs");
        assert_eq!(snapshot.transcript.session_id.as_deref(), Some("thread-1"));
        assert_eq!(
            snapshot.model_picker.mode,
            PaneChatModelPickerMode::AgentSettings,
            "모델 버튼이 에이전트 설정 시트를 연다"
        );
        let trigger = snapshot.model_settings.unwrap();
        assert_eq!(trigger.model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(trigger.models[0].label, "GPT-6.2-Sol");
        assert_eq!(trigger.effort.as_deref(), Some("high"));
    }

    #[test]
    fn an_approval_becomes_an_allow_or_deny_card_and_only_allow_permits() {
        let state = ChatRunState {
            approval: Some(ChatApproval {
                id: "90".into(),
                kind: PaneChatPromptKind::Permission,
                title: "명령을 실행할까요?".into(),
                detail: "rm -rf build".into(),
            }),
            ..ChatRunState::default()
        };
        let snapshot = chat_tab_snapshot(
            &draft_tab(),
            &state,
            &codex_catalog(),
            Translator::new(Locale::Ko, "chatTab"),
        );
        let prompt = snapshot.prompt.unwrap();
        let labels: Vec<&str> = prompt
            .screen
            .options
            .iter()
            .map(|option| option.label.as_str())
            .collect();
        assert_eq!(labels, ["허용", "거절"]);
        assert_eq!(prompt.id, "90");

        assert_eq!(
            approval_decision(Some(&PaneChatPromptAnswer::Option { number: 1 })),
            ApprovalDecision::Allow
        );
        assert_eq!(
            approval_decision(Some(&PaneChatPromptAnswer::Option { number: 2 })),
            ApprovalDecision::Deny
        );
        assert_eq!(
            approval_decision(Some(&PaneChatPromptAnswer::Cancel)),
            ApprovalDecision::Deny
        );
    }

    #[test]
    fn the_model_popover_gets_the_tab_modes_and_ultracode_only_where_the_model_has_it() {
        let claude = kanvibe_ai::chat_runtime::agent_settings::claude_agent_catalog();
        let first_model = claude.models[0].id.clone();
        let chosen = ChatAgentSettings {
            model: Some(first_model),
            mode: Some(claude.modes[1].id.clone()),
            is_ultracode: true,
            ..ChatAgentSettings::default()
        };
        let settings = tab_model_settings(&chosen, &claude);
        assert_eq!(settings.modes.len(), claude.modes.len());
        assert_eq!(settings.mode, chosen.mode);
        assert_eq!(settings.is_ultracode, Some(true));

        let codex = tab_model_settings(&draft_tab().agent_settings, &codex_catalog());
        assert_eq!(codex.is_ultracode, None, "Codex has no ultracode");
    }

    #[test]
    fn choosing_another_model_returns_the_effort_to_its_default_and_keeps_the_rest() {
        let settings = ChatAgentSettings {
            model: Some("opus".into()),
            effort: Some("max".into()),
            mode: Some("plan".into()),
            is_fast: true,
            is_ultracode: true,
        };
        let changed = changed_settings(
            settings.clone(),
            PaneChatModelSettingChange::Model {
                model: "sonnet".into(),
            },
        );
        assert_eq!(
            changed,
            ChatAgentSettings {
                model: Some("sonnet".into()),
                effort: None,
                ..settings.clone()
            }
        );
        let changed = changed_settings(
            settings.clone(),
            PaneChatModelSettingChange::Mode {
                mode: "default".into(),
            },
        );
        assert_eq!(changed.mode.as_deref(), Some("default"));
        assert_eq!(changed.effort.as_deref(), Some("max"));
    }
}
