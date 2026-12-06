//! 앱을 다시 켜 New chat 탭을 열면 이전 대화를 CLI의 기록 파일에서 읽어 보인다.
//! 프로젝트의 기록 전체를 훑지 않도록 대화 ID로 그 대화의 파일 하나만 찾아 최근 메시지만 읽는다.

use kanvibe_domain::chat_tabs::ChatProvider;

use crate::aggregate::get_ai_session_detail;
use crate::claude_sessions::find_claude_session_file;
use crate::codex_sessions::find_codex_main_thread_rollout;
use crate::error::AiResult;
use crate::providers::AiSessionProvider;
use crate::types::{AggregatedAiMessage, AiSessionReaderContext};

/// 다시 연 탭에 보일 이전 메시지 수. 터미널 pane 채팅의 한 페이지와 같다
pub const HISTORY_MESSAGE_LIMIT: usize = 100;

/// 그 대화의 최근 메시지를 오래된 것부터 돌려준다. 기록 파일이 없으면 빈 대화다
pub fn read_conversation_history(
    context: &AiSessionReaderContext,
    provider: ChatProvider,
    conversation_id: &str,
) -> AiResult<Vec<AggregatedAiMessage>> {
    let (session_provider, history_file) = match provider {
        ChatProvider::Claude => (
            AiSessionProvider::Claude,
            find_claude_session_file(context, conversation_id)?,
        ),
        ChatProvider::Codex => (
            AiSessionProvider::Codex,
            find_codex_main_thread_rollout(context, conversation_id)?,
        ),
    };
    let Some(history_file) = history_file else {
        return Ok(Vec::new());
    };
    let detail = get_ai_session_detail(
        context,
        session_provider,
        conversation_id,
        Some(&history_file),
        None,
        Some(HISTORY_MESSAGE_LIMIT),
    )?;
    // 기록 조회는 최신 메시지부터 준다. 채팅 엔진처럼 오래된 것부터 쌓는다
    let mut messages = detail.map(|detail| detail.messages).unwrap_or_default();
    messages.reverse();
    Ok(messages)
}

#[cfg(test)]
mod tests;
