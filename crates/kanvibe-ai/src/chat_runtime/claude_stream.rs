//! `claude -p`를 stream-json 입출력으로 붙잡는 New chat 엔진. 탭마다 프로세스 하나를 띄워 두고,
//! 메시지를 보낼 때마다 표준 입력에 사용자 메시지 한 줄을 쓴다. 앱을 다시 열면 저장된 세션을 `--resume`으로 잇는다.
//!
//! 첫 전송 전에 `control_request{initialize}`로 제어 채널을 연다. 도구 허용은 `--permission-prompt-tool stdio`로
//! CLI가 보내는 `can_use_tool` 요청을 채팅의 질의 카드로 바꿔 받는다. 권한 규칙과 기본 모드는 사용자의 Claude 설정을 따른다.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use kanvibe_domain::chat_tabs::ChatAgentSettings;
use serde_json::{Value, json};

use super::agent_settings::{claude_settings_arguments, claude_settings_requests};
use super::{
    ApprovalDecision, ChatApproval, ChatChangeSignal, ChatEngine, ChatProcessIo, ChatRunError,
    ChatRunState, ConversationSignal, preview_message, received_timestamp,
};
use crate::message_files::summarize_claude_tool_use;
use crate::message_text::{extract_plain_text, record_transcript_message};
use crate::pane_chat::claude_prompt::PaneChatPromptKind;
use crate::providers::AiSessionProvider;
use crate::tool_activity::describe_claude_tool_use;
use crate::types::{AggregatedAiMessage, AiMessageRole, ToolStatus};

/// 처음 띄우면 로그인·설정·MCP 서버를 읽느라 몇 초 걸린다
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const CLAUDE_FILE_CHANGE_TOOLS: [&str; 4] = ["Write", "Edit", "MultiEdit", "NotebookEdit"];
/// 거절할 때 Claude에게 돌려주는 이유. 모델이 읽는 글이다
const DENIED_MESSAGE: &str = "The user denied this tool use.";

type PendingReplies = HashMap<String, mpsc::Sender<Result<Value, ChatRunError>>>;

/// 작업 폴더에서 실행할 `claude`의 인자. 저장된 세션이면 그 세션을 잇고, 탭의 에이전트 설정을 함께 넘긴다
pub fn claude_launch_arguments(
    resume_session_id: Option<&str>,
    settings: &ChatAgentSettings,
) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--permission-prompt-tool",
        "stdio",
    ]
    .map(str::to_string)
    .to_vec();
    if let Some(session_id) = resume_session_id {
        arguments.extend(["--resume".to_string(), session_id.to_string()]);
    }
    arguments.extend(claude_settings_arguments(settings));
    arguments
}

pub struct ClaudeStreamEngine {
    shared: Arc<Shared>,
}

struct Shared {
    writer: Mutex<Box<dyn Write + Send>>,
    pending: Mutex<PendingReplies>,
    next_request_id: AtomicU64,
    session: Mutex<SessionState>,
    on_change: ChatChangeSignal,
    on_conversation: ConversationSignal,
}

#[derive(Default)]
struct SessionState {
    run: ChatRunState,
    is_initialized: bool,
    /// 사용자가 멈춘 turn. 이 turn의 실패 결과는 오류로 보이지 않는다
    is_interrupting: bool,
    /// 결과를 기다리는 도구 호출 ID → `run.messages`의 자리. 결과가 오면 같은 카드에 붙인다
    pending_tools: HashMap<String, usize>,
    /// 화면에 보낸 허용 요청 ID → 허용할 때 그대로 돌려줄 도구 입력
    approval_inputs: HashMap<String, Value>,
    is_disconnected: bool,
    /// CLI에 이미 적용된 에이전트 설정. 처음에는 실행 인자로 넘긴 값이다
    applied_settings: ChatAgentSettings,
    /// 사용자가 고른 설정. 다음 메시지 앞에서 `applied_settings`와 다른 값만 제어 요청으로 보낸다
    desired_settings: ChatAgentSettings,
}

impl ClaudeStreamEngine {
    /// 읽기 스레드를 띄운다. 제어 채널은 첫 전송 때 연다. `launch_settings`는 실행 인자로 넘긴 에이전트 설정이다
    pub fn start(
        io: ChatProcessIo,
        resume_session_id: Option<String>,
        launch_settings: ChatAgentSettings,
        on_change: ChatChangeSignal,
        on_conversation: ConversationSignal,
    ) -> Self {
        let session = SessionState {
            run: ChatRunState {
                conversation_id: resume_session_id,
                ..ChatRunState::default()
            },
            applied_settings: launch_settings.clone(),
            desired_settings: launch_settings,
            ..SessionState::default()
        };
        let shared = Arc::new(Shared {
            writer: Mutex::new(io.stdin),
            pending: Mutex::new(HashMap::new()),
            next_request_id: AtomicU64::new(1),
            session: Mutex::new(session),
            on_change,
            on_conversation,
        });
        let reader_shared = shared.clone();
        let stdout = io.stdout;
        thread::spawn(move || reader_shared.read_messages(BufReader::new(stdout)));
        Self { shared }
    }
}

impl ChatEngine for ClaudeStreamEngine {
    fn state(&self) -> ChatRunState {
        self.shared.session().run.clone()
    }

    fn send(&self, text: &str) -> Result<(), ChatRunError> {
        self.shared.begin_turn(text)?;
        let result = self.shared.write_user_message(text);
        if let Err(error) = &result {
            self.shared.fail_turn(error);
        }
        result
    }

    /// 진행 중인 turn을 멈춘다. 응답 중이 아니면 아무것도 하지 않는다
    fn interrupt(&self) -> Result<(), ChatRunError> {
        {
            let mut session = self.shared.session();
            if !session.run.is_working {
                return Ok(());
            }
            session.is_interrupting = true;
        }
        self.shared
            .control_request(json!({ "subtype": "interrupt" }))?;
        Ok(())
    }

    fn answer_approval(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), ChatRunError> {
        let input = {
            let mut session = self.shared.session();
            let input = session
                .approval_inputs
                .remove(approval_id)
                .ok_or(ChatRunError::NoApproval)?;
            if session
                .run
                .approval
                .as_ref()
                .is_some_and(|approval| approval.id == approval_id)
            {
                session.run.approval = None;
            }
            input
        };
        let behavior = match decision {
            ApprovalDecision::Allow => json!({ "behavior": "allow", "updatedInput": input }),
            ApprovalDecision::Deny => json!({ "behavior": "deny", "message": DENIED_MESSAGE }),
        };
        self.shared.write(&json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": approval_id, "response": behavior },
        }))?;
        (self.shared.on_change)();
        Ok(())
    }

    fn set_agent_settings(&self, settings: &ChatAgentSettings) {
        self.shared.session().desired_settings = settings.clone();
    }
}

impl Shared {
    fn session(&self) -> MutexGuard<'_, SessionState> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 화면에 사용자 메시지를 먼저 보이고 작업 중으로 바꾼다. 이미 작업 중이면 보내지 않는다
    fn begin_turn(&self, text: &str) -> Result<(), ChatRunError> {
        {
            let mut session = self.session();
            if session.is_disconnected {
                return Err(ChatRunError::Disconnected);
            }
            if session.run.is_working {
                return Err(ChatRunError::Busy);
            }
            session.run.is_working = true;
            session.is_interrupting = false;
            session.run.error = None;
            if let Some(message) = preview_message(AiMessageRole::User, text) {
                session.run.messages.push(message);
            }
        }
        (self.on_change)();
        Ok(())
    }

    fn fail_turn(&self, error: &ChatRunError) {
        {
            let mut session = self.session();
            session.run.is_working = false;
            session.run.error = Some(error.to_string());
        }
        (self.on_change)();
    }

    fn write_user_message(&self, text: &str) -> Result<(), ChatRunError> {
        self.ensure_initialized()?;
        self.apply_pending_settings();
        self.write(&json!({
            "type": "user",
            "message": { "role": "user", "content": [{ "type": "text", "text": text }] },
            "parent_tool_use_id": null,
            "session_id": "",
        }))
    }

    /// 대화 중에 바꾼 설정을 메시지보다 먼저 CLI에 보낸다. CLI가 거절한 설정은 이유를 보이고, 메시지는 그대로 보낸다.
    /// 거절한 설정을 다음 메시지마다 다시 보내지 않도록 적용한 것으로 둔다
    fn apply_pending_settings(&self) {
        let (applied, desired) = {
            let session = self.session();
            (
                session.applied_settings.clone(),
                session.desired_settings.clone(),
            )
        };
        let failures: Vec<String> = claude_settings_requests(&applied, &desired)
            .into_iter()
            .filter_map(|request| self.control_request(request).err())
            .map(|error| error.to_string())
            .collect();
        let mut session = self.session();
        session.applied_settings = desired;
        if !failures.is_empty() {
            session.run.error = Some(format!("설정을 바꾸지 못했습니다: {}", failures.join(", ")));
        }
    }

    fn ensure_initialized(&self) -> Result<(), ChatRunError> {
        if self.session().is_initialized {
            return Ok(());
        }
        self.control_request(json!({ "subtype": "initialize" }))?;
        self.session().is_initialized = true;
        Ok(())
    }

    /// 제어 요청 하나를 보내고 같은 ID의 응답을 기다린다. 응답이 늦으면 다시 보내지 않고 실패로 끝낸다
    fn control_request(&self, request: Value) -> Result<Value, ChatRunError> {
        let request_id = format!(
            "kanvibe-{}",
            self.next_request_id.fetch_add(1, Ordering::Relaxed)
        );
        let (reply_sender, reply) = mpsc::channel();
        self.pending_replies()
            .insert(request_id.clone(), reply_sender);
        let written = self.write(&json!({
            "type": "control_request",
            "request_id": request_id,
            "request": request,
        }));
        if let Err(error) = written {
            self.pending_replies().remove(&request_id);
            return Err(error);
        }
        match reply.recv_timeout(REQUEST_TIMEOUT) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.pending_replies().remove(&request_id);
                Err(ChatRunError::TimedOut)
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(ChatRunError::Disconnected),
        }
    }

    fn pending_replies(&self) -> MutexGuard<'_, PendingReplies> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self, message: &Value) -> Result<(), ChatRunError> {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(writer, "{message}")
            .and_then(|_| writer.flush())
            .map_err(|_| ChatRunError::Disconnected)
    }

    fn read_messages(&self, stdout: impl BufRead) {
        for line in stdout.lines() {
            let Ok(line) = line else { break };
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            self.handle_message(&message);
        }
        self.disconnect();
    }

    fn handle_message(&self, message: &Value) {
        match message.get("type").and_then(Value::as_str) {
            Some("control_response") => self.deliver_reply(&message["response"]),
            Some("control_request") => self.handle_cli_request(message),
            Some("system") => self.apply_system(message),
            Some("assistant") => self.apply_assistant(message),
            Some("user") => self.apply_tool_results(message),
            Some("result") => self.apply_result(message),
            _ => {}
        }
    }

    fn deliver_reply(&self, response: &Value) {
        let Some(request_id) = response.get("request_id").and_then(Value::as_str) else {
            return;
        };
        let Some(reply_sender) = self.pending_replies().remove(request_id) else {
            return;
        };
        let result = match response.get("subtype").and_then(Value::as_str) {
            Some("error") => Err(ChatRunError::Protocol(
                response
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Claude가 요청을 거절했습니다.")
                    .to_string(),
            )),
            _ => Ok(response.get("response").cloned().unwrap_or(Value::Null)),
        };
        let _ = reply_sender.send(result);
    }

    /// 도구 허용 요청은 채팅의 질의 카드로 보낸다. 답할 수 없는 요청은 곧바로 거절해 CLI가 기다리지 않게 한다
    fn handle_cli_request(&self, message: &Value) {
        let request_id = message
            .get("request_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let request = message.get("request").unwrap_or(&Value::Null);
        if request.get("subtype").and_then(Value::as_str) != Some("can_use_tool") {
            let _ = self.write(&json!({
                "type": "control_response",
                "response": {
                    "subtype": "error",
                    "request_id": request_id,
                    "error": "KanVibe 채팅이 지원하지 않는 요청입니다.",
                },
            }));
            return;
        }
        let input = request.get("input").cloned().unwrap_or_else(|| json!({}));
        let approval = tool_approval(&request_id, request, &input);
        {
            let mut session = self.session();
            session.approval_inputs.insert(request_id, input);
            session.run.approval = Some(approval);
        }
        (self.on_change)();
    }

    /// 매 turn 앞의 `system/init`이 세션 ID를 알려 준다. 처음 받거나 바뀌었을 때만 저장한다
    fn apply_system(&self, message: &Value) {
        if message.get("subtype").and_then(Value::as_str) != Some("init") {
            return;
        }
        let Some(session_id) = message.get("session_id").and_then(Value::as_str) else {
            return;
        };
        {
            let mut session = self.session();
            if session.run.conversation_id.as_deref() == Some(session_id) {
                return;
            }
            session.run.conversation_id = Some(session_id.to_string());
        }
        (self.on_conversation)(session_id);
        (self.on_change)();
    }

    /// assistant 조각마다 메시지 하나를 만든다. 도구 호출은 결과를 기다리는 카드로 둔다
    fn apply_assistant(&self, message: &Value) {
        let parts = message
            .pointer("/message/content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let new_messages: Vec<AggregatedAiMessage> =
            parts.iter().filter_map(assistant_part_message).collect();
        if new_messages.is_empty() {
            return;
        }
        {
            let mut session = self.session();
            let SessionState {
                run, pending_tools, ..
            } = &mut *session;
            for new_message in new_messages {
                record_transcript_message(&mut run.messages, pending_tools, new_message);
            }
        }
        (self.on_change)();
    }

    /// 도구 결과는 같은 호출 카드에 붙는다. 사용자가 보낸 글은 보낼 때 이미 넣었다
    fn apply_tool_results(&self, message: &Value) {
        let parts = message
            .pointer("/message/content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let results: Vec<AggregatedAiMessage> =
            parts.iter().filter_map(tool_result_message).collect();
        if results.is_empty() {
            return;
        }
        {
            let mut session = self.session();
            let SessionState {
                run, pending_tools, ..
            } = &mut *session;
            for result in results {
                record_transcript_message(&mut run.messages, pending_tools, result);
            }
        }
        (self.on_change)();
    }

    /// turn이 끝났다. 사용자가 멈춘 turn이 아니면 실패 이유를 남긴다
    fn apply_result(&self, message: &Value) {
        {
            let mut session = self.session();
            session.run.is_working = false;
            session.run.approval = None;
            session.approval_inputs.clear();
            let is_error = message.get("is_error").and_then(Value::as_bool) == Some(true);
            if is_error && !session.is_interrupting {
                session.run.error = Some(result_error(message));
            }
            session.is_interrupting = false;
        }
        (self.on_change)();
    }

    /// CLI가 끝나면 기다리던 요청을 모두 실패로 돌리고 작업 중 표시를 끈다
    fn disconnect(&self) {
        {
            let mut session = self.session();
            session.is_disconnected = true;
            session.run.is_working = false;
            session.run.approval = None;
        }
        let waiting_replies: Vec<_> = self.pending_replies().drain().collect();
        for (_, reply_sender) in waiting_replies {
            let _ = reply_sender.send(Err(ChatRunError::Disconnected));
        }
        (self.on_change)();
    }
}

fn result_error(message: &Value) -> String {
    let result = message
        .get("result")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if !result.is_empty() {
        return result.to_string();
    }
    let subtype = message
        .get("subtype")
        .and_then(Value::as_str)
        .unwrap_or("error");
    format!("Claude가 응답을 끝내지 못했습니다 ({subtype}).")
}

/// 허용 카드의 제목과 내용. 명령은 명령을, 파일 도구는 파일 경로를 보인다
fn tool_approval(request_id: &str, request: &Value, input: &Value) -> ChatApproval {
    let tool_name = request
        .get("tool_name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let input_text = |field: &str| {
        input
            .get(field)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let (title, detail) = match tool_name {
        "Bash" => ("명령을 실행할까요?".to_string(), input_text("command")),
        name if CLAUDE_FILE_CHANGE_TOOLS.contains(&name) => (
            "파일을 바꿀까요?".to_string(),
            input_text("file_path").or_else(|| input_text("notebook_path")),
        ),
        _ => {
            let display_name = request
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or(tool_name);
            (format!("{display_name} 도구를 쓸까요?"), None)
        }
    };
    let detail = detail
        .or_else(|| {
            request
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| input.to_string());
    ChatApproval {
        id: request_id.to_string(),
        kind: PaneChatPromptKind::Permission,
        title,
        detail,
    }
}

fn assistant_part_message(part: &Value) -> Option<AggregatedAiMessage> {
    let text_field = |field: &str| part.get(field).and_then(Value::as_str).unwrap_or_default();
    match part.get("type").and_then(Value::as_str)? {
        "text" => preview_message(AiMessageRole::Assistant, text_field("text")),
        "thinking" => preview_message(AiMessageRole::Reasoning, text_field("thinking")),
        "tool_use" => tool_use_message(part),
        _ => None,
    }
}

fn tool_use_message(part: &Value) -> Option<AggregatedAiMessage> {
    let tool_call = summarize_claude_tool_use(part)?;
    let tool_use_id = part.get("id").and_then(Value::as_str)?;
    let received_at = received_timestamp();
    let mut message =
        AggregatedAiMessage::plain(AiMessageRole::Tool, Some(&received_at), &tool_call.summary);
    message.tool_activity = Some(describe_claude_tool_use(
        &tool_call.tool_name,
        part.get("input").unwrap_or(&Value::Null),
    ));
    message.tool_name = Some(tool_call.tool_name);
    message.tool_status = Some(ToolStatus::Running);
    message.tool_call = Some((AiSessionProvider::Claude, tool_use_id.to_string()));
    message.files = (!tool_call.files.is_empty()).then_some(tool_call.files);
    Some(message)
}

fn tool_result_message(part: &Value) -> Option<AggregatedAiMessage> {
    if part.get("type").and_then(Value::as_str) != Some("tool_result") {
        return None;
    }
    let tool_use_id = part.get("tool_use_id").and_then(Value::as_str)?;
    let status = match part.get("is_error").and_then(Value::as_bool) {
        Some(true) => ToolStatus::Failed,
        _ => ToolStatus::Completed,
    };
    let text = extract_plain_text(part.get("content").unwrap_or(&Value::Null));
    let mut message = AggregatedAiMessage::plain(AiMessageRole::Tool, None, &text);
    message.tool_status = Some(status);
    message.tool_call = Some((AiSessionProvider::Claude, tool_use_id.to_string()));
    Some(message)
}

#[cfg(test)]
mod tests;
