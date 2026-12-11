use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kanvibe_domain::chat_tabs::ChatAgentSettings;
use serde_json::{Value, json};

use super::{ClaudeStreamEngine, claude_launch_arguments};
use crate::chat_runtime::{ApprovalDecision, ChatEngine, ChatProcessIo, ChatRunState};
use crate::types::{AiMessageRole, ToolActivityKind, ToolStatus};

/// 엔진 반대편에서 `claude -p` stream-json처럼 줄 단위 JSON을 읽고 쓴다
struct FakeClaude {
    input: BufReader<PipeReader>,
    output: PipeWriter,
}

impl FakeClaude {
    fn next_message(&mut self) -> Value {
        let mut line = String::new();
        self.input.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn write(&mut self, message: Value) {
        writeln!(self.output, "{message}").unwrap();
        self.output.flush().unwrap();
    }

    fn reply_control(&mut self, request: &Value) {
        self.write(json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": request["request_id"], "response": {} },
        }));
    }

    /// 초기화 요청에 답하고 그 뒤에 온 사용자 메시지를 돌려준다
    fn accept_turn(&mut self) -> (Value, Value) {
        let initialize = self.next_message();
        self.reply_control(&initialize);
        (initialize, self.next_message())
    }

    fn init(&mut self, session_id: &str) {
        self.write(json!({ "type": "system", "subtype": "init", "session_id": session_id }));
    }

    fn assistant(&mut self, part: Value) {
        self.write(json!({ "type": "assistant", "message": { "id": "msg_1", "content": [part] } }));
    }

    fn tool_result(&mut self, tool_use_id: &str, content: &str, is_error: bool) {
        self.write(json!({
            "type": "user",
            "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": tool_use_id, "content": content, "is_error": is_error }
            ] },
        }));
    }
}

struct EngineHarness {
    engine: ClaudeStreamEngine,
    claude: FakeClaude,
    changes: mpsc::Receiver<()>,
    conversation_ids: Arc<Mutex<Vec<String>>>,
}

fn start_engine() -> EngineHarness {
    let (engine_stdout, claude_writer) = std::io::pipe().unwrap();
    let (claude_reader, engine_stdin) = std::io::pipe().unwrap();
    let (change_sender, changes) = mpsc::channel();
    let change_sender = Mutex::new(change_sender);
    let conversation_ids = Arc::new(Mutex::new(Vec::new()));
    let recorded_ids = conversation_ids.clone();
    let engine = ClaudeStreamEngine::start(
        ChatProcessIo {
            stdin: Box::new(engine_stdin),
            stdout: Box::new(engine_stdout),
        },
        None,
        ChatAgentSettings::default(),
        Arc::new(move || {
            let _ = change_sender.lock().unwrap().send(());
        }),
        Arc::new(move |conversation_id: &str| {
            recorded_ids
                .lock()
                .unwrap()
                .push(conversation_id.to_string())
        }),
    );
    EngineHarness {
        engine,
        claude: FakeClaude {
            input: BufReader::new(claude_reader),
            output: claude_writer,
        },
        changes,
        conversation_ids,
    }
}

impl EngineHarness {
    fn wait_for(&self, is_done: impl Fn(&ChatRunState) -> bool) -> ChatRunState {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let state = self.engine.state();
            if is_done(&state) {
                return state;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(!remaining.is_zero(), "상태가 바뀌지 않았다: {state:?}");
            let _ = self.changes.recv_timeout(remaining);
        }
    }

    /// 전송은 초기화 응답을 기다리므로, 가짜 CLI가 먼저 답하도록 다른 스레드에서 보낸다
    fn send(&mut self, text: &str) -> Value {
        let engine = self.engine.shared.clone();
        let text = text.to_string();
        let sending = std::thread::spawn(move || ClaudeStreamEngine { shared: engine }.send(&text));
        let (_, user_message) = self.claude.accept_turn();
        sending.join().unwrap().unwrap();
        user_message
    }
}

#[test]
fn a_saved_tab_resumes_its_session_and_tools_ask_through_stdio() {
    let fresh = claude_launch_arguments(None, &ChatAgentSettings::default());
    let saved = claude_launch_arguments(Some("session-7"), &ChatAgentSettings::default());

    for expected in [
        ["--input-format", "stream-json"],
        ["--output-format", "stream-json"],
        ["--permission-prompt-tool", "stdio"],
    ] {
        assert!(fresh.windows(2).any(|pair| pair == expected), "{fresh:?}");
    }
    assert!(fresh.contains(&"--verbose".to_string()));
    assert!(!fresh.contains(&"--resume".to_string()));
    assert!(
        saved
            .windows(2)
            .any(|pair| pair == ["--resume", "session-7"])
    );
}

#[test]
fn the_first_message_saves_the_session_and_a_tool_call_and_its_result_make_one_card() {
    let mut harness = start_engine();

    let user_message = harness.send("ls 해줘");
    assert_eq!(user_message["type"], "user");
    assert_eq!(user_message["message"]["content"][0]["text"], "ls 해줘");

    harness.claude.init("session-1");
    harness.claude.assistant(json!({
        "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": { "command": "ls" }
    }));
    harness.claude.tool_result("toolu_1", "a.rs", false);
    harness
        .claude
        .assistant(json!({ "type": "text", "text": "a.rs가 있습니다." }));
    harness.claude.write(json!({ "type": "result", "subtype": "success", "is_error": false, "session_id": "session-1" }));

    let state = harness.wait_for(|state| !state.is_working && state.messages.len() == 3);
    assert_eq!(state.conversation_id.as_deref(), Some("session-1"));
    assert_eq!(*harness.conversation_ids.lock().unwrap(), ["session-1"]);
    let roles: Vec<AiMessageRole> = state.messages.iter().map(|message| message.role).collect();
    assert_eq!(
        roles,
        [
            AiMessageRole::User,
            AiMessageRole::Tool,
            AiMessageRole::Assistant
        ]
    );
    let tool = &state.messages[1];
    assert_eq!(tool.full_text, "ls\n\na.rs");
    assert_eq!(tool.tool_status, Some(ToolStatus::Completed));
    let activity = tool.tool_activity.as_ref().unwrap();
    assert_eq!(activity.kind, ToolActivityKind::Shell);
    assert_eq!(activity.output_start, Some("ls\n\n".len()));
    assert_eq!(state.messages[2].full_text, "a.rs가 있습니다.");

    // 같은 프로세스로 이어 보내므로 다시 초기화하지 않는다
    let engine = harness.engine.shared.clone();
    let second = std::thread::spawn(move || ClaudeStreamEngine { shared: engine }.send("또"));
    let next = harness.claude.next_message();
    second.join().unwrap().unwrap();
    assert_eq!(next["type"], "user");
}

#[test]
fn a_permission_request_waits_for_the_card_and_only_allow_runs_the_tool() {
    let mut harness = start_engine();
    harness.send("파일 만들어");
    let input = json!({ "file_path": "/work/a.txt", "content": "hi" });
    for request_id in ["perm-1", "perm-2"] {
        harness.claude.write(json!({
            "type": "control_request",
            "request_id": request_id,
            "request": { "subtype": "can_use_tool", "tool_name": "Write", "display_name": "Write", "input": input, "tool_use_id": "toolu_9" },
        }));
        let state = harness.wait_for(|state| state.approval.is_some());
        let approval = state.approval.unwrap();
        assert_eq!(approval.id, request_id);
        assert_eq!(approval.title, "파일을 바꿀까요?");
        assert_eq!(approval.detail, "/work/a.txt");

        let decision = match request_id {
            "perm-1" => ApprovalDecision::Allow,
            _ => ApprovalDecision::Deny,
        };
        harness
            .engine
            .answer_approval(request_id, decision)
            .unwrap();
        let reply = harness.claude.next_message();
        assert_eq!(reply["type"], "control_response");
        assert_eq!(reply["response"]["request_id"], request_id);
        let behavior = &reply["response"]["response"];
        match decision {
            ApprovalDecision::Allow => {
                assert_eq!(behavior["behavior"], "allow");
                assert_eq!(behavior["updatedInput"], input);
            }
            ApprovalDecision::Deny => assert_eq!(behavior["behavior"], "deny"),
        }
        assert!(harness.engine.state().approval.is_none());
    }
    assert!(
        harness
            .engine
            .answer_approval("perm-1", ApprovalDecision::Allow)
            .is_err()
    );
}

#[test]
fn an_interrupted_turn_ends_quietly_but_a_failed_turn_keeps_the_reason() {
    let mut harness = start_engine();
    harness.send("길게 해줘");

    let engine = harness.engine.shared.clone();
    let interrupting =
        std::thread::spawn(move || ClaudeStreamEngine { shared: engine }.interrupt());
    let interrupt = harness.claude.next_message();
    assert_eq!(interrupt["type"], "control_request");
    assert_eq!(interrupt["request"]["subtype"], "interrupt");
    harness.claude.reply_control(&interrupt);
    interrupting.join().unwrap().unwrap();
    harness.claude.write(json!({
        "type": "result", "subtype": "error_during_execution", "is_error": true, "session_id": "s"
    }));
    let state = harness.wait_for(|state| !state.is_working);
    assert_eq!(state.error, None, "사용자가 멈춘 turn은 오류가 아니다");

    let engine = harness.engine.shared.clone();
    let second = std::thread::spawn(move || ClaudeStreamEngine { shared: engine }.send("다시"));
    harness.claude.next_message();
    second.join().unwrap().unwrap();
    harness.claude.write(json!({
        "type": "result", "subtype": "error_max_turns", "is_error": true, "session_id": "s"
    }));
    let state = harness.wait_for(|state| !state.is_working);
    assert_eq!(
        state.error.as_deref(),
        Some("Claude가 응답을 끝내지 못했습니다 (error_max_turns).")
    );

    // 답할 수 없는 요청은 곧바로 거절해 CLI가 기다리지 않게 한다
    harness.claude.write(json!({
        "type": "control_request", "request_id": "hook-1", "request": { "subtype": "hook_callback" }
    }));
    let refused = harness.claude.next_message();
    assert_eq!(refused["response"]["subtype"], "error");
    assert_eq!(refused["response"]["request_id"], "hook-1");
}

#[test]
fn settings_changed_mid_conversation_go_out_as_control_requests_before_the_next_message() {
    let mut harness = start_engine();
    harness.engine.set_agent_settings(&ChatAgentSettings {
        model: Some("opus".into()),
        mode: Some("plan".into()),
        ..ChatAgentSettings::default()
    });
    let engine = harness.engine.shared.clone();
    let sending =
        std::thread::spawn(move || ClaudeStreamEngine { shared: engine }.send("계획 세워줘"));

    let claude = &mut harness.claude;
    let initialize = claude.next_message();
    claude.reply_control(&initialize);
    let set_model = claude.next_message();
    claude.reply_control(&set_model);
    let set_mode = claude.next_message();
    claude.reply_control(&set_mode);
    let user_message = claude.next_message();
    sending.join().unwrap().unwrap();

    assert_eq!(
        set_model["request"],
        json!({ "subtype": "set_model", "model": "opus" })
    );
    assert_eq!(
        set_mode["request"],
        json!({ "subtype": "set_permission_mode", "mode": "plan" })
    );
    assert_eq!(user_message["type"], "user");
    assert!(
        harness.engine.state().error.is_none(),
        "CLI가 받아들인 설정은 오류로 보이지 않는다"
    );
}
