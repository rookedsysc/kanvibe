use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use kanvibe_domain::chat_tabs::ChatAgentSettings;
use serde_json::{Value, json};

use super::CodexStdioEngine;
use crate::chat_runtime::{ApprovalDecision, ChatEngine, ChatProcessIo, ChatRunState};
use crate::types::{AiMessageRole, ToolActivityKind, ToolStatus};

/// 엔진 반대편에서 `codex app-server`처럼 줄 단위 JSON-RPC를 읽고 쓴다
struct FakeAppServer {
    requests: BufReader<PipeReader>,
    replies: PipeWriter,
}

impl FakeAppServer {
    fn next_message(&mut self) -> Value {
        let mut line = String::new();
        self.requests.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn reply(&mut self, request: &Value, result: Value) {
        self.write(json!({ "id": request["id"], "result": result }));
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.write(json!({ "method": method, "params": params }));
    }

    fn write(&mut self, message: Value) {
        writeln!(self.replies, "{message}").unwrap();
        self.replies.flush().unwrap();
    }

    /// 초기화와 대화 시작 요청에 답하고, 받은 요청의 메서드를 순서대로 돌려준다
    fn accept_handshake(&mut self, thread_id: &str) -> Vec<Value> {
        let initialize = self.next_message();
        self.reply(&initialize, json!({ "userAgent": "fake" }));
        let initialized = self.next_message();
        let thread_request = self.next_message();
        self.reply(&thread_request, json!({ "thread": { "id": thread_id } }));
        vec![initialize, initialized, thread_request]
    }
}

struct EngineHarness {
    engine: Arc<CodexStdioEngine>,
    server: FakeAppServer,
    changes: mpsc::Receiver<()>,
    conversation_ids: Arc<Mutex<Vec<String>>>,
}

fn start_engine(resume_thread_id: Option<&str>) -> EngineHarness {
    let (engine_stdout, server_writer) = std::io::pipe().unwrap();
    let (server_reader, engine_stdin) = std::io::pipe().unwrap();
    let (change_sender, changes) = mpsc::channel();
    let change_sender = Mutex::new(change_sender);
    let conversation_ids = Arc::new(Mutex::new(Vec::new()));
    let recorded_ids = conversation_ids.clone();
    let engine = CodexStdioEngine::start(
        ChatProcessIo {
            stdin: Box::new(engine_stdin),
            stdout: Box::new(engine_stdout),
        },
        "/work/tree".to_string(),
        resume_thread_id.map(str::to_string),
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
        engine: Arc::new(engine),
        server: FakeAppServer {
            requests: BufReader::new(server_reader),
            replies: server_writer,
        },
        changes,
        conversation_ids,
    }
}

impl EngineHarness {
    /// 전송은 `turn/start` 응답까지 막으므로 다른 스레드에서 보낸다
    fn send_in_background(&self, text: &str) -> thread::JoinHandle<Result<(), String>> {
        let engine = self.engine.clone();
        let text = text.to_string();
        thread::spawn(move || engine.send(&text).map_err(|error| error.to_string()))
    }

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
}

#[test]
fn a_first_message_starts_a_thread_in_the_worktree_and_collects_the_turn() {
    let mut harness = start_engine(None);
    let send = harness.send_in_background("ls 실행해");

    let handshake = harness.server.accept_handshake("thread-1");
    let turn_start = harness.server.next_message();
    harness
        .server
        .reply(&turn_start, json!({ "turn": { "id": "turn-1" } }));
    send.join().unwrap().unwrap();

    let methods: Vec<&str> = handshake
        .iter()
        .chain([&turn_start])
        .map(|message| message["method"].as_str().unwrap())
        .collect();
    assert_eq!(
        methods,
        ["initialize", "initialized", "thread/start", "turn/start"]
    );
    assert_eq!(handshake[2]["params"]["cwd"], "/work/tree");
    assert_eq!(turn_start["params"]["threadId"], "thread-1");
    assert_eq!(turn_start["params"]["input"][0]["text"], "ls 실행해");

    let server = &mut harness.server;
    server.notify(
        "turn/started",
        json!({ "threadId": "thread-1", "turn": { "id": "turn-1" } }),
    );
    server.notify(
        "item/started",
        json!({ "threadId": "thread-1", "turnId": "turn-1",
                "item": { "type": "commandExecution", "id": "c1", "command": "ls", "status": "inProgress" } }),
    );
    server.notify(
        "item/completed",
        json!({ "threadId": "thread-1", "turnId": "turn-1",
                "item": { "type": "commandExecution", "id": "c1", "command": "ls",
                          "aggregatedOutput": "a.rs\n", "exitCode": 0, "status": "completed" } }),
    );
    server.notify(
        "item/started",
        json!({ "threadId": "thread-1", "turnId": "turn-1",
                "item": { "type": "agentMessage", "id": "m1", "text": "" } }),
    );
    server.notify(
        "item/agentMessage/delta",
        json!({ "threadId": "thread-1", "turnId": "turn-1", "itemId": "m1", "delta": "끝" }),
    );
    server.notify(
        "item/completed",
        json!({ "threadId": "thread-1", "turnId": "turn-1",
                "item": { "type": "agentMessage", "id": "m1", "text": "끝났어요" } }),
    );
    server.notify(
        "turn/completed",
        json!({ "threadId": "thread-1", "turn": { "id": "turn-1", "status": "completed" } }),
    );

    let state = harness.wait_for(|state| {
        !state.is_working && state.messages.len() == 3 && state.messages[2].full_text == "끝났어요"
    });
    assert_eq!(state.conversation_id.as_deref(), Some("thread-1"));
    assert_eq!(*harness.conversation_ids.lock().unwrap(), ["thread-1"]);
    assert_eq!(state.messages[0].role, AiMessageRole::User);
    assert_eq!(state.messages[0].full_text, "ls 실행해");
    let command = &state.messages[1];
    assert_eq!(command.role, AiMessageRole::Tool);
    assert_eq!(command.tool_status, Some(ToolStatus::Completed));
    let activity = command.tool_activity.as_ref().unwrap();
    assert_eq!(activity.kind, ToolActivityKind::Shell);
    assert_eq!(activity.commands, ["ls"]);
    let output_start = activity.output_start.unwrap();
    assert_eq!(command.full_text[output_start..].trim(), "a.rs");
    assert_eq!(state.messages[2].role, AiMessageRole::Assistant);
}

#[test]
fn a_failed_command_and_an_approval_request_reach_the_chat() {
    let mut harness = start_engine(None);
    let send = harness.send_in_background("rm 해줘");
    harness.server.accept_handshake("thread-1");
    let turn_start = harness.server.next_message();
    harness
        .server
        .reply(&turn_start, json!({ "turn": { "id": "turn-1" } }));
    send.join().unwrap().unwrap();

    harness.server.write(json!({
        "id": 90, "method": "item/commandExecution/requestApproval",
        "params": { "threadId": "thread-1", "turnId": "turn-1", "itemId": "c2",
                    "command": "rm -rf build", "reason": "작업 폴더 밖을 지웁니다" }
    }));
    let state = harness.wait_for(|state| state.approval.is_some());
    let approval = state.approval.unwrap();
    assert_eq!(approval.detail, "rm -rf build");

    harness
        .engine
        .answer_approval(&approval.id, ApprovalDecision::Deny)
        .unwrap();
    let answer = harness.server.next_message();
    assert_eq!(
        answer,
        json!({ "id": 90, "result": { "decision": "decline" } })
    );
    assert!(harness.engine.state().approval.is_none());

    harness.server.notify(
        "item/completed",
        json!({ "threadId": "thread-1", "turnId": "turn-1",
                "item": { "type": "commandExecution", "id": "c3", "command": "false",
                          "aggregatedOutput": "", "exitCode": 1, "status": "failed" } }),
    );
    let state = harness.wait_for(|state| state.messages.len() == 2);
    assert_eq!(state.messages[1].tool_status, Some(ToolStatus::Failed));
}

#[test]
fn a_saved_tab_resumes_its_thread_instead_of_starting_one() {
    let mut harness = start_engine(Some("thread-9"));
    let send = harness.send_in_background("이어서");

    let handshake = harness.server.accept_handshake("thread-9");
    let turn_start = harness.server.next_message();
    harness
        .server
        .reply(&turn_start, json!({ "turn": { "id": "turn-2" } }));
    send.join().unwrap().unwrap();

    assert_eq!(handshake[2]["method"], "thread/resume");
    assert_eq!(handshake[2]["params"]["threadId"], "thread-9");
    assert_eq!(turn_start["params"]["threadId"], "thread-9");
}

#[test]
fn settings_changed_between_messages_ride_on_the_next_turn_start() {
    let mut harness = start_engine(None);
    harness.engine.set_agent_settings(&ChatAgentSettings {
        model: Some("gpt-6.2-sol".into()),
        effort: Some("high".into()),
        mode: Some("full-access".into()),
        is_fast: true,
        ..ChatAgentSettings::default()
    });
    let send = harness.send_in_background("ls 실행해");

    harness.server.accept_handshake("thread-1");
    let turn_start = harness.server.next_message();
    harness
        .server
        .reply(&turn_start, json!({ "turn": { "id": "turn-1" } }));
    send.join().unwrap().unwrap();

    let params = &turn_start["params"];
    assert_eq!(params["model"], "gpt-6.2-sol");
    assert_eq!(params["effort"], "high");
    assert_eq!(params["serviceTier"], "priority");
    assert_eq!(params["approvalPolicy"], "never");
    assert_eq!(params["sandboxPolicy"]["type"], "dangerFullAccess");
    assert_eq!(params["threadId"], "thread-1");
}
