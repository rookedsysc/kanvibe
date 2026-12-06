use serde_json::{Value, json};

use super::*;
use crate::test_support::{json_lines, local_host, temp_home, write_file};
use crate::types::{AiMessageRole, AiSessionReaderContext};

const CLAUDE_SESSION_ID: &str = "5b0c1d2e-3f40-4a51-8b62-7c83d94ea5f6";
const CODEX_THREAD_ID: &str = "0190aaaa-0000-7000-8000-00000000000a";

fn task_context(home: &str, worktree_path: &str) -> AiSessionReaderContext {
    AiSessionReaderContext::new(local_host(home), Some(worktree_path))
}

fn role_texts(messages: &[AggregatedAiMessage]) -> Vec<(AiMessageRole, String)> {
    messages
        .iter()
        .map(|message| (message.role, message.full_text.clone()))
        .collect()
}

fn claude_event(session_id: &str, cwd: &str, second: u32, message: Value) -> Value {
    let role = message["role"].clone();
    json!({ "type": role, "sessionId": session_id, "cwd": cwd, "uuid": format!("{session_id}-{second}"), "timestamp": format!("2026-12-07T01:00:{second:02}Z"), "message": message })
}

/// Claude Code는 작업 폴더 경로의 `/`와 `_`를 `-`로 바꾼 이름의 폴더에 대화마다 `<대화 ID>.jsonl`을 남긴다
fn claude_project_directory(home: &str, worktree_path: &str) -> String {
    format!(
        "{home}/.claude/projects/{}",
        worktree_path.replace(['/', '_'], "-")
    )
}

#[test]
fn a_saved_claude_conversation_reads_back_oldest_first_from_its_own_session_file() {
    let (_directory, home) = temp_home();
    let worktree_path = format!("{home}/task");
    let project_directory = claude_project_directory(&home, &worktree_path);
    write_file(
        &format!("{project_directory}/{CLAUDE_SESSION_ID}.jsonl"),
        &json_lines(&[
            claude_event(
                CLAUDE_SESSION_ID,
                &worktree_path,
                1,
                json!({ "role": "user", "content": "파일을 만들어 줘" }),
            ),
            claude_event(
                CLAUDE_SESSION_ID,
                &worktree_path,
                2,
                json!({ "role": "assistant", "content": [{ "type": "text", "text": "만들었습니다." }] }),
            ),
            claude_event(
                CLAUDE_SESSION_ID,
                &worktree_path,
                3,
                json!({ "role": "user", "content": "이름은?" }),
            ),
        ]),
    );
    write_file(
        &format!("{project_directory}/other-session.jsonl"),
        &json_lines(&[claude_event(
            "other-session",
            &worktree_path,
            4,
            json!({ "role": "user", "content": "다른 대화" }),
        )]),
    );

    let messages = read_conversation_history(
        &task_context(&home, &worktree_path),
        ChatProvider::Claude,
        CLAUDE_SESSION_ID,
    )
    .unwrap();

    assert_eq!(
        role_texts(&messages),
        vec![
            (AiMessageRole::User, "파일을 만들어 줘".to_string()),
            (AiMessageRole::Assistant, "만들었습니다.".to_string()),
            (AiMessageRole::User, "이름은?".to_string()),
        ]
    );
}

#[test]
fn a_saved_codex_thread_reads_back_oldest_first_from_its_rollout() {
    let (_directory, home) = temp_home();
    let worktree_path = format!("{home}/task");
    let response_item = |minute: u32, payload: Value| json!({ "type": "response_item", "timestamp": format!("2026-12-07T00:{minute:02}:00.000Z"), "payload": payload });
    write_file(
        &format!(
            "{home}/.codex/sessions/2026/12/07/rollout-2026-12-07T00-00-00-{CODEX_THREAD_ID}.jsonl"
        ),
        &json_lines(&[
            json!({ "type": "session_meta", "timestamp": "2026-12-07T00:00:00.000Z", "payload": { "id": CODEX_THREAD_ID, "cwd": worktree_path, "source": "vscode" } }),
            response_item(
                1,
                json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "테스트를 돌려 줘" }] }),
            ),
            response_item(
                2,
                json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "모두 통과했습니다." }] }),
            ),
        ]),
    );

    let messages = read_conversation_history(
        &task_context(&home, &worktree_path),
        ChatProvider::Codex,
        CODEX_THREAD_ID,
    )
    .unwrap();

    assert_eq!(
        role_texts(&messages),
        vec![
            (AiMessageRole::User, "테스트를 돌려 줘".to_string()),
            (AiMessageRole::Assistant, "모두 통과했습니다.".to_string()),
        ]
    );
}

#[test]
fn a_conversation_without_a_history_file_has_no_earlier_messages() {
    let (_directory, home) = temp_home();
    let context = task_context(&home, &format!("{home}/task"));

    for provider in [ChatProvider::Claude, ChatProvider::Codex] {
        let messages = read_conversation_history(&context, provider, CODEX_THREAD_ID).unwrap();
        assert!(messages.is_empty(), "{provider:?}");
    }
}
