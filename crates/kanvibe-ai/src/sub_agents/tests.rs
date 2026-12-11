use serde_json::{Value, json};

use super::*;
use crate::test_support::{json_lines, local_host, temp_home, write_file};

const WORKTREE: &str = "/qa/sub-agent-worktree";
const PARENT: &str = "parent-session";

fn context(root: &str) -> AiSessionReaderContext {
    let mut context = AiSessionReaderContext::new(local_host(root), Some(WORKTREE));
    context.repo_path = Some(WORKTREE.to_string());
    context
}

fn claude_line(minute: u32, body: Value) -> Value {
    let mut line = json!({"sessionId": PARENT, "cwd": WORKTREE, "isSidechain": true, "agentId": "a1b2",
        "timestamp": format!("2026-12-07T10:{minute:02}:00Z")});
    for (key, value) in body.as_object().expect("본문") {
        line[key] = value.clone();
    }
    line
}

/// 부모 기록 옆 `subagents/`에 실측 모양의 하위 기록과 `.meta.json`을 둔다
fn write_claude_sub_agent(root: &str, meta: Value, lines: &[Value]) -> String {
    let parent_source = format!("{root}/project/{PARENT}.jsonl");
    write_file(&parent_source, "");
    write_file(
        &format!("{root}/project/{PARENT}/subagents/agent-a1b2.meta.json"),
        &meta.to_string(),
    );
    write_file(
        &format!("{root}/project/{PARENT}/subagents/agent-a1b2.jsonl"),
        &json_lines(lines),
    );
    parent_source
}

fn claude_sub_agent_lines() -> Vec<Value> {
    vec![
        claude_line(
            1,
            json!({"type": "user", "message": {"role": "user", "content": "찾아 줘"}}),
        ),
        claude_line(
            2,
            json!({"type": "assistant", "message": {"role": "assistant", "content": [
                {"type": "tool_use", "id": "s1", "name": "Grep", "input": {"pattern": "fn main"}}
            ]}}),
        ),
        claude_line(
            3,
            json!({"type": "user", "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "s1", "content": "src/main.rs"}
            ]}}),
        ),
        claude_line(
            4,
            json!({"type": "assistant", "message": {"role": "assistant", "content": [
                {"type": "tool_use", "id": "s2", "name": "Read", "input": {"file_path": "/repo/src/main.rs"}}
            ]}}),
        ),
        claude_line(
            5,
            json!({"type": "user", "message": {"role": "user", "content": [
                {"type": "tool_result", "tool_use_id": "s2", "content": "fn main() {}"}
            ]}}),
        ),
        claude_line(
            6,
            json!({"type": "assistant", "message": {"role": "assistant", "content": [
                {"type": "text", "text": "main은 src/main.rs에 있습니다."}
            ]}}),
        ),
    ]
}

#[test]
fn a_claude_agent_call_finds_its_transcript_through_the_meta_tool_use_id_and_summarizes_it() {
    let (_directory, root) = temp_home();
    let parent_source = write_claude_sub_agent(
        &root,
        json!({"agentType": "Explore", "description": "조사", "toolUseId": "toolu_parent", "finished": true}),
        &claude_sub_agent_lines(),
    );
    let context = context(&root);
    let locator = SubAgentLocator::LinkKey("toolu_parent".to_string());

    let transcript = find_sub_agent_transcript(
        &context,
        AiSessionProvider::Claude,
        PARENT,
        Some(&parent_source),
        &locator,
        0.0,
    )
    .unwrap()
    .expect("하위 기록");
    let messages = read_sub_agent_messages(&context, &transcript).unwrap();
    let summary = summarize_sub_agent(&messages, transcript.is_finished);

    assert!(
        transcript
            .file_path
            .ends_with("/subagents/agent-a1b2.jsonl")
    );
    assert_eq!(
        summary,
        SubAgentSummary {
            tool_count: 2,
            started_at: Some("2026-12-07T10:01:00.000Z".to_string()),
            ended_at: Some("2026-12-07T10:06:00.000Z".to_string()),
            last_tool: Some("Read /repo/src/main.rs".to_string()),
            last_answer: Some("main은 src/main.rs에 있습니다.".to_string()),
            is_finished: true,
        }
    );
}

#[test]
fn a_running_claude_sub_agent_without_a_finished_flag_reads_its_last_line() {
    let (_directory, root) = temp_home();
    let mut lines = claude_sub_agent_lines();
    lines.truncate(4);
    let parent_source = write_claude_sub_agent(&root, json!({"toolUseId": "toolu_parent"}), &lines);
    let context = context(&root);

    let transcript = find_sub_agent_transcript(
        &context,
        AiSessionProvider::Claude,
        PARENT,
        Some(&parent_source),
        &SubAgentLocator::AgentId("a1b2".to_string()),
        0.0,
    )
    .unwrap()
    .expect("그래프 노드 id로도 찾는다");
    let summary = summarize_sub_agent(
        &read_sub_agent_messages(&context, &transcript).unwrap(),
        transcript.is_finished,
    );

    assert!(!summary.is_finished);
    assert_eq!(summary.ended_at, None);
    assert_eq!(summary.last_tool.as_deref(), Some("Read /repo/src/main.rs"));
}

#[test]
fn a_call_without_a_matching_meta_file_finds_nothing() {
    let (_directory, root) = temp_home();
    let parent_source = write_claude_sub_agent(
        &root,
        json!({"toolUseId": "toolu_other"}),
        &claude_sub_agent_lines(),
    );

    let found = find_sub_agent_transcript(
        &context(&root),
        AiSessionProvider::Claude,
        PARENT,
        Some(&parent_source),
        &SubAgentLocator::LinkKey("toolu_parent".to_string()),
        0.0,
    )
    .unwrap();

    assert_eq!(found, None);
}

#[test]
fn a_codex_spawn_agent_task_name_finds_the_child_thread_by_its_agent_path() {
    let (_directory, root) = temp_home();
    let parent_id = "0190aaaa-0000-7000-8000-00000000000a";
    let child_id = "0190cccc-0000-7000-8000-00000000000c";
    let other_child_id = "0190dddd-0000-7000-8000-00000000000d";
    let child_meta = |id: &str, path: &str| {
        json!({"type": "session_meta", "timestamp": "2026-12-07T10:00:00.000Z", "payload": {
            "id": id, "cwd": WORKTREE, "timestamp": "2026-12-07T10:00:00.000Z",
            "parent_thread_id": parent_id, "agent_nickname": "Einstein",
            "source": {"subagent": {"thread_spawn": {"parent_thread_id": parent_id, "depth": 1,
                "agent_path": path, "agent_nickname": "Einstein"}}}}})
    };
    let answer = json!({"type": "response_item", "timestamp": "2026-12-07T10:05:00.000Z", "payload": {
        "type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "환경을 확인했습니다."}]}});
    write_file(
        &format!("{root}/.codex/sessions/2026/12/07/rollout-a-{other_child_id}.jsonl"),
        &json_lines(&[child_meta(other_child_id, "/root/backend")]),
    );
    write_file(
        &format!("{root}/.codex/sessions/2026/12/07/rollout-b-{child_id}.jsonl"),
        &json_lines(&[child_meta(child_id, "/root/env"), answer]),
    );
    let context = context(&root);
    let now_ms = crate::javascript::now_ms();

    let transcript = find_sub_agent_transcript(
        &context,
        AiSessionProvider::Codex,
        parent_id,
        None,
        &SubAgentLocator::LinkKey("env".to_string()),
        now_ms,
    )
    .unwrap()
    .expect("하위 thread");
    let summary = summarize_sub_agent(
        &read_sub_agent_messages(&context, &transcript).unwrap(),
        transcript.is_finished,
    );

    assert_eq!(transcript.session_id, child_id);
    assert_eq!(summary.last_answer.as_deref(), Some("환경을 확인했습니다."));
    assert!(summary.is_finished);
}
