//! Codex 0.174 rollout에서 실측한 압축·중단·하위 에이전트 줄을 대화 기록으로 읽는다
use super::*;
use crate::types::{TimelineNotice, ToolActivityDetail, ToolActivityKind};

const WORKTREE: &str = "/qa/codex-timeline";

fn read_rollout(events: Vec<Value>) -> AggregatedAiSessionDetail {
    let (_directory, root) = temp_home();
    let source = format!("{root}/rollout.jsonl");
    let mut lines = vec![session_meta(THREAD_ID, WORKTREE)];
    lines.extend(events);
    write_file(&source, &json_lines(&lines));
    detail(&context(local_host(&root), WORKTREE), THREAD_ID, &source)
}

#[test]
fn compacted_and_interrupted_turns_become_notices() {
    let detail = read_rollout(vec![
        response_item(1, user_text("고쳐 줘")),
        json!({"type": "compacted", "timestamp": "2026-01-01T00:02:00.000Z",
            "payload": {"message": "", "replacement_history": [], "window_number": 2}}),
        json!({"type": "event_msg", "timestamp": "2026-01-01T00:03:00.000Z",
            "payload": {"type": "turn_aborted", "turn_id": "t1", "reason": "interrupted", "duration_ms": 1151}}),
    ]);

    let notices: Vec<Option<TimelineNotice>> = detail
        .messages
        .iter()
        .map(|message| message.notice.clone())
        .collect();
    assert_eq!(
        notices,
        [
            Some(TimelineNotice::Interrupted),
            Some(TimelineNotice::Compaction {
                trigger: None,
                pre_tokens: None,
                post_tokens: None,
            }),
            None,
        ]
    );
    assert_eq!(detail.messages[0].role, AiMessageRole::System);
}

#[test]
fn spawn_agent_becomes_a_sub_agent_call_keyed_by_task_name() {
    let detail = read_rollout(vec![response_item(
        1,
        json!({"type": "function_call", "name": "spawn_agent", "call_id": "call_1",
            "arguments": "{\"task_name\":\"env\",\"message\":\"gAAAAABq-encrypted\"}"}),
    )]);

    let activity = detail.messages[0].tool_activity.clone().expect("도구 호출");
    assert_eq!(activity.kind, ToolActivityKind::SubAgent);
    let Some(ToolActivityDetail::SubAgent(call)) = activity.detail else {
        panic!("하위 에이전트 값");
    };
    assert_eq!(call.description.as_deref(), Some("env"));
    assert_eq!(call.link_key.as_deref(), Some("env"));
    assert_eq!(call.prompt, None);
}
