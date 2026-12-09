//! Claude Code 2.1.337 기록에서 실측한 할 일·계획·알림·압축·중단 줄을 대화 기록으로 읽는다
use super::*;
use crate::types::{
    CompactionTrigger, NoticeLevel, TimelineNotice, TodoItem, TodoStatus, ToolActivityDetail,
};

const WORKTREE: &str = "/qa/timeline-worktree";
const SESSION: &str = "timeline-session";

fn line(index: usize, body: Value) -> Value {
    let mut event = json!({
        "sessionId": SESSION,
        "cwd": WORKTREE,
        "timestamp": format!("2026-12-07T10:{:02}:00Z", index),
    });
    for (key, value) in body.as_object().expect("줄 본문") {
        event[key] = value.clone();
    }
    event
}

fn tool_use(id: &str, name: &str, input: Value) -> Value {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [
        {"type": "tool_use", "id": id, "name": name, "input": input}
    ]}})
}

fn tool_result(id: &str, text: &str, tool_use_result: Value) -> Value {
    json!({"type": "user", "toolUseResult": tool_use_result, "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": id, "content": text}
    ]}})
}

/// 줄들을 기록 파일로 쓰고 위에서부터(오래된 것 먼저) 읽는다
fn read_chronological(bodies: Vec<Value>) -> Vec<AggregatedAiMessage> {
    let (_directory, root) = temp_home();
    let source = format!("{root}/session.jsonl");
    let events: Vec<Value> = bodies
        .into_iter()
        .enumerate()
        .map(|(index, body)| line(index, body))
        .collect();
    write_joined_events(&source, &events);
    let mut context = context_for(local_host(&root), WORKTREE);
    context.include_instructions = true;
    let detail = read_source_detail(&context, SESSION, &source).expect("대화");
    let mut messages = detail.messages;
    messages.reverse();
    messages
}

fn todo_list(message: &AggregatedAiMessage) -> Vec<(String, TodoStatus)> {
    match message
        .tool_activity
        .as_ref()
        .and_then(|activity| activity.detail.as_ref())
    {
        Some(ToolActivityDetail::Todo { items }) => items
            .iter()
            .map(|item| (item.text.clone(), item.status))
            .collect(),
        other => panic!("할 일 목록이 아니다: {other:?}"),
    }
}

#[test]
fn task_create_and_update_calls_build_the_todo_list_step_by_step() {
    use TodoStatus::*;
    let created = |id: &str, number: &str, subject: &str| {
        tool_result(
            id,
            &format!("Task #{number} created successfully: {subject}"),
            json!({"task": {"id": number, "subject": subject, "description": subject}}),
        )
    };
    let updated = |id: &str, number: &str| {
        tool_result(
            id,
            &format!("Updated task #{number} status"),
            json!({"success": true, "taskId": number}),
        )
    };
    let messages = read_chronological(vec![
        tool_use(
            "c1",
            "TaskCreate",
            json!({"subject": "write script", "description": "Write it", "activeForm": "Writing script"}),
        ),
        created("c1", "1", "write script"),
        tool_use(
            "c2",
            "TaskCreate",
            json!({"subject": "test script", "description": "Test it", "activeForm": "Testing script"}),
        ),
        created("c2", "2", "test script"),
        tool_use(
            "c3",
            "TaskCreate",
            json!({"subject": "document script", "description": "Document it", "activeForm": "Documenting script"}),
        ),
        created("c3", "3", "document script"),
        tool_use(
            "u1",
            "TaskUpdate",
            json!({"taskId": "1", "status": "in_progress"}),
        ),
        updated("u1", "1"),
        tool_use(
            "u2",
            "TaskUpdate",
            json!({"taskId": "1", "status": "completed"}),
        ),
        updated("u2", "1"),
        tool_use(
            "u3",
            "TaskUpdate",
            json!({"taskId": "2", "status": "in_progress"}),
        ),
        updated("u3", "2"),
    ]);

    assert_eq!(messages.len(), 6);
    assert_eq!(
        todo_list(&messages[0]),
        [("write script".to_string(), Pending)]
    );
    assert_eq!(
        todo_list(&messages[5]),
        [
            ("write script".to_string(), Completed),
            ("test script".to_string(), InProgress),
            ("document script".to_string(), Pending),
        ]
    );
    let Some(ToolActivityDetail::Todo { items }) = messages[5]
        .tool_activity
        .as_ref()
        .and_then(|activity| activity.detail.clone())
    else {
        panic!("할 일 목록");
    };
    assert_eq!(
        items[1],
        TodoItem {
            text: "test script".to_string(),
            status: InProgress,
            active_text: Some("Testing script".to_string()),
        }
    );
}

#[test]
fn an_update_for_an_unknown_task_and_a_deleted_task_change_the_list_as_expected() {
    use TodoStatus::*;
    let messages = read_chronological(vec![
        tool_use(
            "c1",
            "TaskCreate",
            json!({"subject": "a", "activeForm": "A"}),
        ),
        tool_result(
            "c1",
            "Task #7 created successfully: a",
            json!({"task": {"id": "7"}}),
        ),
        tool_use(
            "c2",
            "TaskCreate",
            json!({"subject": "b", "activeForm": "B"}),
        ),
        tool_result(
            "c2",
            "Task #8 created successfully: b",
            json!({"task": {"id": "8"}}),
        ),
        tool_use(
            "u1",
            "TaskUpdate",
            json!({"taskId": "99", "status": "completed"}),
        ),
        tool_use(
            "u2",
            "TaskUpdate",
            json!({"taskId": "7", "status": "deleted"}),
        ),
    ]);

    assert_eq!(
        todo_list(&messages[2]),
        [("a".to_string(), Pending), ("b".to_string(), Pending)]
    );
    assert_eq!(todo_list(&messages[3]), [("b".to_string(), Pending)]);
}

#[test]
fn todo_write_replaces_the_whole_list() {
    use TodoStatus::*;
    let messages = read_chronological(vec![tool_use(
        "w1",
        "TodoWrite",
        json!({"todos": [
            {"content": "수정", "status": "completed", "activeForm": "수정하는 중"},
            {"content": "테스트", "status": "in_progress", "activeForm": "테스트하는 중"},
            {"content": "문서", "status": "pending", "activeForm": "문서 쓰는 중"}
        ]}),
    )]);

    assert_eq!(
        todo_list(&messages[0]),
        [
            ("수정".to_string(), Completed),
            ("테스트".to_string(), InProgress),
            ("문서".to_string(), Pending),
        ]
    );
}

fn notice_rows(
    messages: &[AggregatedAiMessage],
) -> Vec<(AiMessageRole, Option<TimelineNotice>, String)> {
    messages
        .iter()
        .map(|message| {
            (
                message.role,
                message.notice.clone(),
                message.full_text.clone(),
            )
        })
        .collect()
}

#[test]
fn system_lines_become_compaction_and_leveled_notices_and_noise_stays_hidden() {
    let messages = read_chronological(vec![
        json!({"type": "system", "subtype": "compact_boundary", "level": "info", "content": "Conversation compacted",
            "compactMetadata": {"trigger": "auto", "preTokens": 302586, "postTokens": 34542}}),
        json!({"type": "user", "isCompactSummary": true, "isVisibleInTranscriptOnly": true,
            "message": {"role": "user", "content": "This session is being continued from a previous conversation"}}),
        json!({"type": "system", "subtype": "informational", "level": "notice",
            "content": "Compacted while idle, before the prompt cache expired"}),
        json!({"type": "system", "subtype": "model_refusal_fallback", "level": "warning",
            "content": "Opus 5.5's safeguards flagged this session."}),
        json!({"type": "system", "subtype": "stop_hook_summary", "level": "suggestion"}),
        json!({"type": "system", "subtype": "turn_duration", "durationMs": 1200}),
        json!({"type": "system", "subtype": "local_command", "level": "info", "content": "<local-command-stdout></local-command-stdout>"}),
    ]);

    let rows = notice_rows(&messages);
    assert_eq!(
        rows,
        [
            (
                AiMessageRole::System,
                Some(TimelineNotice::Compaction {
                    trigger: Some(CompactionTrigger::Auto),
                    pre_tokens: Some(302586),
                    post_tokens: Some(34542),
                }),
                "Conversation compacted".to_string(),
            ),
            (
                AiMessageRole::System,
                None,
                "This session is being continued from a previous conversation".to_string(),
            ),
            (
                AiMessageRole::System,
                Some(TimelineNotice::Message {
                    level: NoticeLevel::Info
                }),
                "Compacted while idle, before the prompt cache expired".to_string(),
            ),
            (
                AiMessageRole::System,
                Some(TimelineNotice::Message {
                    level: NoticeLevel::Warning
                }),
                "Opus 5.5's safeguards flagged this session.".to_string(),
            ),
        ]
    );
}

#[test]
fn api_errors_and_interrupted_turns_become_notices() {
    let messages = read_chronological(vec![
        json!({"type": "user", "message": {"role": "user", "content": "고쳐 줘"}}),
        json!({"type": "assistant", "isApiErrorMessage": true, "error": "server_error",
        "message": {"role": "assistant", "model": "<synthetic>", "content": [
            {"type": "text", "text": "API Error: 500 Internal server error"}
        ]}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "text", "text": "[Request interrupted by user]"}
        ]}}),
        json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t1", "content": "stopped", "is_error": true},
            {"type": "text", "text": "[Request interrupted by user for tool use]"}
        ]}}),
    ]);

    let rows = notice_rows(&messages);
    assert_eq!(rows[0].0, AiMessageRole::User);
    assert_eq!(
        rows[1],
        (
            AiMessageRole::System,
            Some(TimelineNotice::Message {
                level: NoticeLevel::Error
            }),
            "API Error: 500 Internal server error".to_string(),
        )
    );
    assert_eq!(rows[2].1, Some(TimelineNotice::Interrupted));
    assert_eq!(rows[2].0, AiMessageRole::System);
    assert_eq!(
        rows.last().map(|row| row.1.clone()),
        Some(Some(TimelineNotice::Interrupted))
    );
}
