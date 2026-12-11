//! New chat 엔진. 터미널 없이 KanVibe가 직접 띄운 CLI 프로세스와 표준 입출력으로 대화하고,
//! 받은 사건을 pane 채팅 화면이 그리는 메시지(`AggregatedAiMessage`)로 모은다.
//!
//! 엔진은 프로세스의 입출력만 받는다. 프로세스를 띄우고 환경을 좁히는 일은 앱이 `create_local_shell_environment()`로 맡는다.

pub mod agent_settings;
pub mod claude_stream;
pub mod codex_stdio;
pub mod history;

use std::io::{Read, Write};
use std::sync::Arc;

use kanvibe_domain::chat_tabs::ChatAgentSettings;
use serde_json::Value;

use crate::message_text::make_preview_message;
use crate::pane_chat::claude_prompt::PaneChatPromptKind;
use crate::types::{AggregatedAiMessage, AiMessageRole};

/// 엔진이 쓰는 CLI 프로세스의 표준 입출력
pub struct ChatProcessIo {
    pub stdin: Box<dyn Write + Send>,
    pub stdout: Box<dyn Read + Send>,
}

/// 채팅 탭 하나를 맡는 CLI 엔진. 앱은 제공자와 상관없이 이 동작만 부른다
pub trait ChatEngine: Send + Sync {
    fn state(&self) -> ChatRunState;
    /// 메시지 하나를 보낸다. CLI가 받아들이면 돌아오고, 응답은 상태 알림으로 이어서 쌓인다
    fn send(&self, text: &str) -> Result<(), ChatRunError>;
    fn interrupt(&self) -> Result<(), ChatRunError>;
    fn answer_approval(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), ChatRunError>;
    /// 에이전트 설정을 바꾼다. 응답 중이어도 받아 두고 다음 메시지부터 적용한다
    fn set_agent_settings(&self, settings: &ChatAgentSettings);
}

/// 대화 ID가 정해지거나 바뀌었을 때 부르는 알림. 앱은 이 값을 채팅 탭 행에 저장한다
pub type ConversationSignal = Arc<dyn Fn(&str) + Send + Sync>;

/// 상태가 바뀔 때마다 부르는 알림. 엔진의 읽기 스레드에서 불린다
pub type ChatChangeSignal = Arc<dyn Fn() + Send + Sync>;

/// 채팅 화면이 읽는 대화 상태
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatRunState {
    /// 오래된 것부터 쌓인 메시지
    pub messages: Vec<AggregatedAiMessage>,
    /// CLI가 응답을 만들거나 도구를 실행하는 중
    pub is_working: bool,
    /// CLI가 알려 준 대화 ID(Codex thread, Claude session)
    pub conversation_id: Option<String>,
    /// 사용자의 허용을 기다리는 도구 실행
    pub approval: Option<ChatApproval>,
    /// 마지막으로 실패한 이유. 다음 전송이 성공하면 지운다
    pub error: Option<String>,
}

/// CLI가 도구를 실행하기 전에 묻는 허용 요청
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatApproval {
    /// 답을 보낼 때 돌려줄 요청 식별값
    pub id: String,
    pub kind: PaneChatPromptKind,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChatRunError {
    #[error("{0}")]
    Protocol(String),
    #[error("CLI 프로세스와의 연결이 끊어졌습니다.")]
    Disconnected,
    #[error("CLI가 응답하지 않습니다. 요청을 다시 보내지 않습니다.")]
    TimedOut,
    #[error("응답을 만드는 중입니다. 끝나거나 중단한 뒤에 보내 주세요.")]
    Busy,
    #[error("기다리는 허용 요청이 없습니다.")]
    NoApproval,
}

/// 미리보기와 전문을 함께 담은 메시지. 글이 비었으면 `None`이다.
/// 화면은 역할·시각·글이 같은 메시지를 하나로 합치므로, 같은 글을 두 번 보내도 남도록 받은 시각을 붙인다
pub(crate) fn preview_message(role: AiMessageRole, text: &str) -> Option<AggregatedAiMessage> {
    let received_at = Value::String(received_timestamp());
    make_preview_message(role, &received_at, text, Vec::new())
}

pub(crate) fn received_timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
