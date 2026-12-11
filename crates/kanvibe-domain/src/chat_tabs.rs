//! New chat 채팅 탭. KanVibe가 터미널 없이 직접 띄운 Claude·Codex 대화 하나가 작업 상세의 탭 하나다.
//! 멀티플렉서 탭은 KanVibe 밖에서도 바뀌어 다시 읽지만, 채팅 탭은 KanVibe만 바꾸므로 `chat_tabs` 테이블에 둔다.

use serde::{Deserialize, Serialize};

/// 채팅 탭이 띄우는 CLI. 첫 메시지를 보내기 전에는 바꿀 수 있고, 그 뒤에는 대화가 그 CLI에 묶인다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatProvider {
    Claude,
    Codex,
}

impl ChatProvider {
    pub const ALL: [ChatProvider; 2] = [Self::Claude, Self::Codex];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|provider| provider.as_str() == value)
    }
}

/// `chat_tabs` 테이블의 행. `title`이 비어 있으면 화면은 "새 채팅"으로 보인다
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTab {
    pub id: String,
    pub task_id: String,
    pub provider: ChatProvider,
    /// 첫 메시지로 만든 Codex thread ID 또는 Claude session ID. 그 전에는 없다
    pub conversation_id: Option<String>,
    pub title: String,
    /// 작업 안에서의 순서. 새 탭은 맨 뒤에 붙는다
    pub position: i64,
    pub created_at: String,
    /// 사용자가 고른 모델·사고 강도·권한 모드. 대화 중에 바꾸면 다음 메시지부터 적용된다
    pub agent_settings: ChatAgentSettings,
}

/// 채팅 탭의 에이전트 설정. 비어 있는 값은 CLI의 기본값을 따른다는 뜻이다.
/// 값은 제공자의 선택지 목록에 있는 것만 저장한다. 목록 확인은 레지스트리가 한다
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatAgentSettings {
    /// Claude는 별칭(`opus`), Codex는 slug(`gpt-6.2-sol`)
    pub model: Option<String>,
    /// 사고 강도(`low`~`max`). 모델이 받는 단계만 쓴다
    pub effort: Option<String>,
    /// 권한 모드 ID. Claude는 `--permission-mode` 값, Codex는 KanVibe가 정한 승인·샌드박스 묶음이다
    pub mode: Option<String>,
    pub is_fast: bool,
    /// Claude의 ultracode(상시 워크플로 오케스트레이션). Codex에는 없다
    pub is_ultracode: bool,
}
