//! 모바일 채팅 탭 경로를 런타임의 채팅 탭 레지스트리에 잇는다. 데스크톱 작업 상세가 쓰는 인스턴스와 같아서,
//! 모바일에서 시작한 대화가 데스크톱에 보이고 데스크톱에서 시작한 대화를 모바일에서 이어 간다.
//! 경로의 작업 ID와 탭의 작업이 다르면 없는 탭으로 본다. 레지스트리가 거절한 동작은 그 이유를 409로 돌려준다.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use kanvibe_ai::chat_runtime::{ApprovalDecision, ChatRunState};
use kanvibe_db::repositories::tasks;
use kanvibe_domain::chat_tabs::ChatTab;
use kanvibe_services::chat_tabs::{ChatChangeWatch, ChatTabError, ChatTabRegistry};
use serde_json::{Map, Value, json};

use super::DesktopServices;
use crate::bridge::{BridgeError, BridgeResult, EventSink, FeatureCall};

/// 소켓마다 채팅 탭 변화를 받는 작업들. 값을 버리면 레지스트리 알림도 풀린다
#[derive(Default)]
pub(super) struct ChatTabSubscriptions(Mutex<HashMap<u64, Vec<ChatChangeWatch>>>);

impl ChatTabSubscriptions {
    /// 소켓 하나의 구독을 통째로 바꾼다. 빈 목록이면 모두 푼다
    pub(super) fn replace(
        &self,
        registry: &ChatTabRegistry,
        owner: u64,
        task_ids: &[String],
        send: EventSink,
    ) {
        let unique_task_ids: BTreeSet<&String> = task_ids.iter().collect();
        let watches: Vec<ChatChangeWatch> = unique_task_ids
            .into_iter()
            .map(|task_id| {
                let send = send.clone();
                let changed = json!({ "type": "chat-tabs-changed", "taskId": task_id });
                registry.watch(task_id, Arc::new(move || send(changed.clone())))
            })
            .collect();
        let mut subscriptions = lock(&self.0);
        let previous = match watches.is_empty() {
            true => subscriptions.remove(&owner),
            false => subscriptions.insert(owner, watches),
        };
        // 이전 구독을 풀 때 레지스트리 잠금을 잡으므로 이 표의 잠금을 먼저 놓는다
        drop(subscriptions);
        drop(previous);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl DesktopServices {
    pub(super) fn set_chat_tab_subscription_call(
        &self,
        owner: u64,
        task_ids: &[String],
        send: EventSink,
    ) {
        self.chat_tab_subscriptions
            .replace(self.runtime.chat_tabs(), owner, task_ids, send);
    }

    pub(super) fn run_chat_tab_feature(
        &self,
        call: FeatureCall,
    ) -> BridgeResult<Map<String, Value>> {
        let registry = self.runtime.chat_tabs();
        match call {
            FeatureCall::ChatTabs { task_id } => {
                let tabs = registry.list_tabs(&task_id).map_err(from_chat_tab)?;
                let tabs: Vec<Value> = tabs.iter().map(|tab| tab_json(registry, tab)).collect();
                let mut result = single("tabs", Value::Array(tabs));
                result.insert(
                    "defaultProvider".into(),
                    registry.default_provider().as_str().into(),
                );
                Ok(result)
            }
            FeatureCall::CreateChatTab { task_id } => {
                self.require_task(&task_id)?;
                let tab = registry.create_tab(&task_id).map_err(from_chat_tab)?;
                Ok(single("tab", tab_json(registry, &tab)))
            }
            FeatureCall::ChatTabSnapshot { task_id, tab_id } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry.restore_history(&tab_id).map_err(from_chat_tab)?;
                let (tab, state) = registry.tab_state(&tab_id).map_err(from_chat_tab)?;
                Ok(single("chat", chat_json(registry, &tab, &state)))
            }
            FeatureCall::SetChatTabProvider {
                task_id,
                tab_id,
                provider,
            } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry
                    .set_provider(&tab_id, provider)
                    .map_err(from_chat_tab)?;
                let tab = require_tab(registry, &task_id, &tab_id)?;
                Ok(single("tab", tab_json(registry, &tab)))
            }
            FeatureCall::ChatTabAgentSettings { task_id, tab_id } => {
                require_tab(registry, &task_id, &tab_id)?;
                agent_settings_json(registry, &tab_id)
            }
            FeatureCall::SetChatTabAgentSettings {
                task_id,
                tab_id,
                settings,
            } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry
                    .set_agent_settings(&tab_id, &settings)
                    .map_err(from_chat_tab)?;
                agent_settings_json(registry, &tab_id)
            }
            FeatureCall::CloseChatTab { task_id, tab_id } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry.close_tab(&tab_id).map_err(from_chat_tab)?;
                Ok(Map::new())
            }
            FeatureCall::SendChatTabPrompt {
                task_id,
                tab_id,
                text,
            } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry.send(&tab_id, &text).map_err(from_chat_tab)?;
                Ok(Map::new())
            }
            FeatureCall::InterruptChatTab { task_id, tab_id } => {
                require_tab(registry, &task_id, &tab_id)?;
                registry.interrupt(&tab_id).map_err(from_chat_tab)?;
                Ok(Map::new())
            }
            FeatureCall::AnswerChatTabApproval {
                task_id,
                tab_id,
                approval_id,
                is_allowed,
            } => {
                require_tab(registry, &task_id, &tab_id)?;
                let decision = match is_allowed {
                    true => ApprovalDecision::Allow,
                    false => ApprovalDecision::Deny,
                };
                registry
                    .answer_approval(&tab_id, &approval_id, decision)
                    .map_err(from_chat_tab)?;
                Ok(Map::new())
            }
            _ => unreachable!("기능 분류에서 채팅 탭 경로만 넘어온다"),
        }
    }

    fn require_task(&self, task_id: &str) -> BridgeResult<()> {
        let connection = self.runtime.database().connection();
        let task = tasks::find_task(&connection, task_id)
            .map_err(|error| BridgeError::Internal(error.to_string()))?;
        task.map(|_| ())
            .ok_or_else(|| not_found("작업을 찾을 수 없습니다"))
    }
}

/// 경로의 작업에 속한 탭만 받는다. 다른 작업의 탭 ID로는 그 대화에 닿지 않는다
fn require_tab(registry: &ChatTabRegistry, task_id: &str, tab_id: &str) -> BridgeResult<ChatTab> {
    registry
        .find_tab(tab_id)
        .map_err(from_chat_tab)?
        .filter(|tab| tab.task_id == task_id)
        .ok_or_else(|| not_found("채팅 탭을 찾을 수 없습니다"))
}

fn not_found(message: &str) -> BridgeError {
    BridgeError::Feature {
        status: 404,
        message: message.to_string(),
    }
}

/// 레지스트리의 거절 이유(대화를 시작한 탭의 CLI 변경, CLI 실행 실패, 끝난 대화의 허용 응답 등)는 화면에 그대로 보인다
fn from_chat_tab(error: ChatTabError) -> BridgeError {
    BridgeError::Feature {
        status: 409,
        message: error.0,
    }
}

fn single(name: &str, value: Value) -> Map<String, Value> {
    let mut result = Map::new();
    result.insert(name.to_string(), value);
    result
}

fn tab_json(registry: &ChatTabRegistry, tab: &ChatTab) -> Value {
    json!({
        "id": tab.id,
        "taskId": tab.task_id,
        "provider": tab.provider.as_str(),
        "title": tab.title,
        "conversationId": tab.conversation_id,
        "position": tab.position,
        "isWorking": registry.is_working(&tab.id),
        "agentSettings": tab.agent_settings,
    })
}

/// 탭의 설정과 두 CLI의 선택지. 첫 메시지 전에는 다른 CLI의 모델을 골라 CLI를 바꿀 수 있어 둘 다 준다
fn agent_settings_json(
    registry: &ChatTabRegistry,
    tab_id: &str,
) -> BridgeResult<Map<String, Value>> {
    let state = registry
        .agent_settings_state(tab_id)
        .map_err(from_chat_tab)?;
    match json!(state) {
        Value::Object(result) => Ok(result),
        _ => unreachable!("구조체는 객체로 직렬화된다"),
    }
}

/// 메시지는 pane chat 대화와 같이 최신순으로 넘긴다
fn chat_json(registry: &ChatTabRegistry, tab: &ChatTab, state: &ChatRunState) -> Value {
    let newest_first: Vec<_> = state.messages.iter().rev().collect();
    let approval = state.approval.as_ref().map(|approval| {
        json!({
            "id": approval.id,
            "kind": approval.kind,
            "title": approval.title,
            "detail": approval.detail,
        })
    });
    json!({
        "tab": tab_json(registry, tab),
        "isWorking": state.is_working,
        "conversationId": state.conversation_id,
        "error": state.error,
        "messages": newest_first,
        "approval": approval,
    })
}
