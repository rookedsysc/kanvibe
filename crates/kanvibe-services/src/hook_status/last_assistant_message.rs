//! 상태 알림에 붙이는 에이전트의 마지막 답변.
//! OpenCode 플러그인은 답변을 본문에 직접 보내고, 셸 hook은 CLI가 준 hook 입력을 `agentSession.payloadBase64`로 그대로 넘긴다.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

/// 알림에 싣는 답변의 상한. 답변 맨 앞 문자부터 이 바이트 수까지만 남긴다
pub(super) const MAX_LAST_ASSISTANT_MESSAGE_BYTES: usize = 4 * 1024;

/// 본문에 직접 온 답변이 있으면 그것을, 없으면 hook 입력의 답변을 읽어 맨 앞부터 4KiB로 자른다. 비어 있으면 싣지 않는다
pub(super) fn read_last_assistant_message(
    sent_message: Option<&str>,
    agent_session: Option<&Value>,
) -> Option<String> {
    let message = match sent_message {
        Some(message) => message.to_string(),
        None => read_from_hook_input(agent_session?)?,
    };
    let trimmed_message = message.trim();
    if trimmed_message.is_empty() {
        return None;
    }
    let end = trimmed_message.floor_char_boundary(MAX_LAST_ASSISTANT_MESSAGE_BYTES);
    Some(trimmed_message[..end].to_string())
}

/// hook 입력이 64KiB를 넘어 셸 hook이 잘라 보냈으면 JSON으로 읽히지 않으므로 답변 없이 알린다
fn read_from_hook_input(agent_session: &Value) -> Option<String> {
    let answer_field = hook_input_answer_field(agent_session.get("provider")?.as_str()?)?;
    let encoded_hook_input = agent_session.get("payloadBase64")?.as_str()?;
    let hook_input_bytes = STANDARD.decode(encoded_hook_input).ok()?;
    let hook_input: Value = serde_json::from_slice(&hook_input_bytes).ok()?;
    hook_input.get(answer_field)?.as_str().map(str::to_string)
}

/// Claude Code·Codex의 Stop hook은 `last_assistant_message`, Gemini CLI의 AfterAgent hook은 `prompt_response`에 답변을 싣는다
fn hook_input_answer_field(provider: &str) -> Option<&'static str> {
    match provider {
        "claude" | "codex" => Some("last_assistant_message"),
        "gemini" => Some("prompt_response"),
        _ => None,
    }
}
