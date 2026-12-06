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
}
