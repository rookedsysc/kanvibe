//! `codex app-server`를 표준 입출력으로 붙잡는 New chat 엔진. Paseo·Orca처럼 탭마다 서버 프로세스 하나를 쓰고,
//! 공유 데몬을 거치지 않아 도구 허용 요청도 이 엔진이 직접 받는다.
//!
//! 첫 전송에서 `initialize` → `initialized` → `thread/start{cwd}`(저장된 대화면 `thread/resume`)를 거친 뒤
//! `turn/start`를 보낸다. 서버가 보내는 `item/*` 알림은 읽기 스레드가 채팅 메시지로 바꿔 쌓는다.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use kanvibe_domain::chat_tabs::ChatAgentSettings;
use serde_json::{Value, json};

use super::agent_settings::codex_turn_settings;
use super::{
    ApprovalDecision, ChatApproval, ChatChangeSignal, ChatEngine, ChatProcessIo, ChatRunError,
    ChatRunState, ConversationSignal, preview_message, received_timestamp,
};
use crate::pane_chat::claude_prompt::PaneChatPromptKind;
use crate::providers::AiSessionProvider;
use crate::tool_activity::{described, shell_activity};
use crate::types::{
    AggregatedAiMessage, AiMessageRole, ToolActivity, ToolActivityKind, ToolStatus,
};

/// 서버를 처음 띄우면 로그인·설정을 읽느라 몇 초 걸린다
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// JSON-RPC "method not found". 이 엔진이 답하지 못하는 서버 요청에 돌려준다
const METHOD_NOT_FOUND: i64 = -32601;

type PendingReplies = HashMap<u64, mpsc::Sender<Result<Value, ChatRunError>>>;

pub struct CodexStdioEngine {
    shared: Arc<Shared>,
}

struct Shared {
    writer: Mutex<Box<dyn Write + Send>>,
    pending: Mutex<PendingReplies>,
    next_request_id: AtomicU64,
    session: Mutex<SessionState>,
    cwd: String,
    on_change: ChatChangeSignal,
    on_conversation: ConversationSignal,
}

#[derive(Default)]
struct SessionState {
    run: ChatRunState,
    is_initialized: bool,
    is_thread_ready: bool,
    /// 이어 갈 대화. 저장된 탭이면 처음부터 있고, 새 탭이면 `thread/start` 응답으로 정해진다
    thread_id: Option<String>,
    turn_id: Option<String>,
    /// 서버 item ID → `run.messages`의 자리. 시작·변경·완료 알림이 같은 메시지를 고친다
    message_indices: HashMap<String, usize>,
    /// 화면에 보낸 허용 요청 ID → 답할 JSON-RPC 요청 ID
    approval_request_ids: HashMap<String, Value>,
    is_disconnected: bool,
    /// 사용자가 고른 에이전트 설정. 매 `turn/start`에 실어 보낸다
    agent_settings: ChatAgentSettings,
}

impl CodexStdioEngine {
    /// 읽기 스레드를 띄운다. 서버와의 첫 대화는 첫 전송 때 시작한다
    pub fn start(
        io: ChatProcessIo,
        cwd: String,
        resume_thread_id: Option<String>,
        agent_settings: ChatAgentSettings,
        on_change: ChatChangeSignal,
        on_conversation: ConversationSignal,
    ) -> Self {
        let session = SessionState {
            run: ChatRunState {
                conversation_id: resume_thread_id.clone(),
                ..ChatRunState::default()
            },
            thread_id: resume_thread_id,
            agent_settings,
            ..SessionState::default()
        };
        let shared = Arc::new(Shared {
            writer: Mutex::new(io.stdin),
            pending: Mutex::new(HashMap::new()),
            next_request_id: AtomicU64::new(1),
            session: Mutex::new(session),
            cwd,
            on_change,
            on_conversation,
        });
        let reader_shared = shared.clone();
        let stdout = io.stdout;
        thread::spawn(move || reader_shared.read_messages(BufReader::new(stdout)));
        Self { shared }
    }
}

impl ChatEngine for CodexStdioEngine {
    fn state(&self) -> ChatRunState {
        self.shared.session().run.clone()
    }

    /// 메시지 하나를 보낸다. 서버가 turn을 받아들이면 돌아오고, 응답은 알림으로 이어서 쌓인다
    fn send(&self, text: &str) -> Result<(), ChatRunError> {
        self.shared.begin_turn(text)?;
        let result = self.shared.start_turn(text);
        if let Err(error) = &result {
            self.shared.fail_turn(error);
        }
        result
    }

    /// 진행 중인 turn을 멈춘다. 멈출 turn이 없으면 아무것도 하지 않는다
    fn interrupt(&self) -> Result<(), ChatRunError> {
        let (thread_id, turn_id) = {
            let session = self.shared.session();
            match (session.thread_id.clone(), session.turn_id.clone()) {
                (Some(thread_id), Some(turn_id)) => (thread_id, turn_id),
                _ => return Ok(()),
            }
        };
        self.shared.request(
            "turn/interrupt",
            json!({ "threadId": thread_id, "turnId": turn_id }),
        )?;
        Ok(())
    }

    fn answer_approval(
        &self,
        approval_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), ChatRunError> {
        let request_id = {
            let mut session = self.shared.session();
            let request_id = session
                .approval_request_ids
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
            request_id
        };
        let decision = match decision {
            ApprovalDecision::Allow => "accept",
            ApprovalDecision::Deny => "decline",
        };
        self.shared
            .write(&json!({ "id": request_id, "result": { "decision": decision } }))?;
        (self.shared.on_change)();
        Ok(())
    }

    fn set_agent_settings(&self, settings: &ChatAgentSettings) {
        self.shared.session().agent_settings = settings.clone();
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
            session.run.error = None;
            if let Some(message) = preview_message(AiMessageRole::User, text) {
                session.run.messages.push(message);
            }
        }
        (self.on_change)();
        Ok(())
    }

    fn start_turn(&self, text: &str) -> Result<(), ChatRunError> {
        self.ensure_initialized()?;
        let thread_id = self.ensure_thread()?;
        let mut params = codex_turn_settings(&self.session().agent_settings);
        params.insert("threadId".into(), thread_id.into());
        params.insert(
            "input".into(),
            json!([{ "type": "text", "text": text, "text_elements": [] }]),
        );
        let result = self.request("turn/start", Value::Object(params))?;
        if let Some(turn_id) = result.pointer("/turn/id").and_then(Value::as_str) {
            self.session().turn_id = Some(turn_id.to_string());
        }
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

    fn ensure_initialized(&self) -> Result<(), ChatRunError> {
        if self.session().is_initialized {
            return Ok(());
        }
        self.request(
            "initialize",
            json!({
                "clientInfo": {
                    "name": "kanvibe",
                    "title": "KanVibe",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "capabilities": null,
            }),
        )?;
        self.write(&json!({ "method": "initialized" }))?;
        self.session().is_initialized = true;
        Ok(())
    }

    /// 저장된 대화면 이어 열고, 아니면 작업 폴더에서 새 대화를 연다
    fn ensure_thread(&self) -> Result<String, ChatRunError> {
        let (is_ready, saved_thread_id) = {
            let session = self.session();
            (session.is_thread_ready, session.thread_id.clone())
        };
        if is_ready && let Some(thread_id) = saved_thread_id {
            return Ok(thread_id);
        }
        let result = match &saved_thread_id {
            Some(thread_id) => self.request("thread/resume", json!({ "threadId": thread_id }))?,
            None => self.request("thread/start", json!({ "cwd": self.cwd }))?,
        };
        let thread_id = result
            .pointer("/thread/id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or(saved_thread_id)
            .ok_or_else(|| {
                ChatRunError::Protocol("Codex가 대화 ID를 알려 주지 않았습니다.".into())
            })?;
        {
            let mut session = self.session();
            session.thread_id = Some(thread_id.clone());
            session.run.conversation_id = Some(thread_id.clone());
            session.is_thread_ready = true;
        }
        (self.on_conversation)(&thread_id);
        Ok(thread_id)
    }

    /// 요청 하나를 보내고 같은 ID의 응답을 기다린다. 응답이 늦으면 다시 보내지 않고 실패로 끝낸다
    fn request(&self, method: &str, params: Value) -> Result<Value, ChatRunError> {
        let request_id = self.next_request_id.fetch_add(1, Ordering::Relaxed);
        let (reply_sender, reply) = mpsc::channel();
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(request_id, reply_sender);
        let written = self.write(&json!({ "id": request_id, "method": method, "params": params }));
        if let Err(error) = written {
            self.forget_request(request_id);
            return Err(error);
        }
        match reply.recv_timeout(REQUEST_TIMEOUT) {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.forget_request(request_id);
                Err(ChatRunError::TimedOut)
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(ChatRunError::Disconnected),
        }
    }

    fn forget_request(&self, request_id: u64) {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&request_id);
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
        let method = message.get("method").and_then(Value::as_str);
        let request_id = message.get("id");
        match (method, request_id) {
            (Some(method), Some(request_id)) => {
                self.handle_server_request(method, request_id, message)
            }
            (Some(method), None) => {
                let params = message.get("params").unwrap_or(&Value::Null);
                if self.apply_notification(method, params) {
                    (self.on_change)();
                }
            }
            (None, Some(request_id)) => self.deliver_reply(request_id, message),
            (None, None) => {}
        }
    }

    fn deliver_reply(&self, request_id: &Value, message: &Value) {
        let Some(request_id) = request_id.as_u64() else {
            return;
        };
        let Some(reply_sender) = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&request_id)
        else {
            return;
        };
        let result = match message.get("error") {
            Some(error) => Err(ChatRunError::Protocol(
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Codex가 요청을 거절했습니다.")
                    .to_string(),
            )),
            None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
        };
        let _ = reply_sender.send(result);
    }

    /// 도구 실행 허용 요청은 채팅의 질의 카드로 보낸다. 답할 수 없는 요청은 곧바로 거절해 서버가 멈추지 않게 한다
    fn handle_server_request(&self, method: &str, request_id: &Value, message: &Value) {
        let params = message.get("params").unwrap_or(&Value::Null);
        let text_param = |field: &str| {
            params
                .get(field)
                .and_then(Value::as_str)
                .unwrap_or_default()
        };
        let (title, detail) = match method {
            "item/commandExecution/requestApproval" => (
                approval_title(text_param("reason"), "명령을 실행할까요?"),
                text_param("command").to_string(),
            ),
            "item/fileChange/requestApproval" => (
                approval_title(text_param("reason"), "파일을 바꿀까요?"),
                text_param("grantRoot").to_string(),
            ),
            _ => {
                let _ = self.write(&json!({
                    "id": request_id,
                    "error": { "code": METHOD_NOT_FOUND, "message": "KanVibe 채팅이 지원하지 않는 요청입니다." },
                }));
                return;
            }
        };
        let approval_id = request_id.to_string();
        {
            let mut session = self.session();
            session
                .approval_request_ids
                .insert(approval_id.clone(), request_id.clone());
            session.run.approval = Some(ChatApproval {
                id: approval_id,
                kind: PaneChatPromptKind::Permission,
                title,
                detail,
            });
        }
        (self.on_change)();
    }

    /// 알림 하나를 상태에 반영한다. 화면을 다시 그려야 하면 `true`다
    fn apply_notification(&self, method: &str, params: &Value) -> bool {
        let mut session = self.session();
        match method {
            "turn/started" => {
                session.run.is_working = true;
                session.turn_id = params
                    .pointer("/turn/id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
            "turn/completed" => {
                session.run.is_working = false;
                session.turn_id = None;
                session.run.approval = None;
                session.approval_request_ids.clear();
                if params.pointer("/turn/status").and_then(Value::as_str) == Some("failed") {
                    session.run.error = params
                        .pointer("/turn/error/message")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                }
            }
            "item/started" | "item/completed" => {
                let item = params.get("item").unwrap_or(&Value::Null);
                return session.apply_item(item, method == "item/completed");
            }
            "item/agentMessage/delta" => {
                let item_id = params
                    .get("itemId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let delta = params
                    .get("delta")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                session.append_agent_delta(item_id, delta);
            }
            "error" => {
                session.run.error = params
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
            _ => return false,
        }
        true
    }

    /// 서버가 끝나면 기다리던 요청을 모두 실패로 돌리고 작업 중 표시를 끈다
    fn disconnect(&self) {
        {
            let mut session = self.session();
            session.is_disconnected = true;
            session.run.is_working = false;
            session.run.approval = None;
        }
        let waiting_replies: Vec<_> = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .drain()
            .collect();
        for (_, reply_sender) in waiting_replies {
            let _ = reply_sender.send(Err(ChatRunError::Disconnected));
        }
        (self.on_change)();
    }
}

fn approval_title(reason: &str, fallback: &str) -> String {
    match reason.trim() {
        "" => fallback.to_string(),
        reason => reason.to_string(),
    }
}

impl SessionState {
    /// item 하나를 메시지로 바꿔 넣거나 고친다. 사용자 메시지는 보낼 때 이미 넣었다
    fn apply_item(&mut self, item: &Value, is_completed: bool) -> bool {
        let item_id = item.get("id").and_then(Value::as_str).unwrap_or_default();
        let text_field = |field: &str| item.get(field).and_then(Value::as_str).unwrap_or_default();
        let message = match item.get("type").and_then(Value::as_str).unwrap_or_default() {
            "agentMessage" => preview_message(AiMessageRole::Assistant, text_field("text")),
            "reasoning" if is_completed => {
                preview_message(AiMessageRole::Reasoning, &joined_lines(item.get("summary")))
            }
            "commandExecution" => Some(command_message(item_id, item, is_completed)),
            "fileChange" => Some(file_change_message(item_id, item)),
            "mcpToolCall" | "dynamicToolCall" => Some(other_tool_message(item_id, item)),
            _ => None,
        };
        let Some(message) = message else {
            return false;
        };
        self.upsert_message(item_id, message);
        true
    }

    fn append_agent_delta(&mut self, item_id: &str, delta: &str) {
        let streamed_text = match self.message_indices.get(item_id) {
            Some(&index) => format!("{}{delta}", self.run.messages[index].full_text),
            None => delta.to_string(),
        };
        if let Some(message) = preview_message(AiMessageRole::Assistant, &streamed_text) {
            self.upsert_message(item_id, message);
        }
    }

    /// 같은 item의 메시지는 처음 받은 시각을 지켜 화면의 순서와 식별이 흔들리지 않게 한다
    fn upsert_message(&mut self, item_id: &str, mut message: AggregatedAiMessage) {
        match self.message_indices.get(item_id) {
            Some(&index) => {
                message.timestamp = self.run.messages[index].timestamp.clone();
                self.run.messages[index] = message;
            }
            None => {
                self.message_indices
                    .insert(item_id.to_string(), self.run.messages.len());
                self.run.messages.push(message);
            }
        }
    }
}

fn joined_lines(lines: Option<&Value>) -> String {
    lines
        .and_then(Value::as_array)
        .map(|lines| {
            lines
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// 서버의 item 상태. 실행 중이 아니면 끝난 것이고, 실패·거절이나 0이 아닌 종료 코드는 실패다
fn item_tool_status(item: &Value) -> ToolStatus {
    let status = item
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let exit_code = item.get("exitCode").and_then(Value::as_i64).unwrap_or(0);
    match status {
        "inProgress" => ToolStatus::Running,
        "failed" | "declined" => ToolStatus::Failed,
        _ if exit_code != 0 => ToolStatus::Failed,
        _ => ToolStatus::Completed,
    }
}

/// 명령 실행 카드. 결과를 받으면 명령 뒤에 빈 줄을 두고 출력을 붙여, 카드가 출력 자리를 `output_start`로 찾는다
fn command_message(item_id: &str, item: &Value, is_completed: bool) -> AggregatedAiMessage {
    let command = item
        .get("command")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut activity = shell_activity(vec![command.to_string()]);
    let status = match is_completed {
        true => item_tool_status(item),
        false => ToolStatus::Running,
    };
    let full_text = match is_completed {
        true => {
            let output = item
                .get("aggregatedOutput")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let call_prefix = format!("{command}\n\n");
            activity.output_start = Some(call_prefix.len());
            format!("{call_prefix}{output}")
        }
        false => command.to_string(),
    };
    tool_message(item_id, "exec_command", status, full_text, activity)
}

fn file_change_message(item_id: &str, item: &Value) -> AggregatedAiMessage {
    let changes = item.get("changes").and_then(Value::as_array);
    let paths: Vec<&str> = changes
        .into_iter()
        .flatten()
        .filter_map(|change| change.get("path").and_then(Value::as_str))
        .collect();
    let diffs: Vec<&str> = changes
        .into_iter()
        .flatten()
        .filter_map(|change| change.get("diff").and_then(Value::as_str))
        .collect();
    let activity = described(
        ToolActivityKind::Edit,
        paths.first().map(|path| path.to_string()),
    );
    let full_text = [paths.join("\n"), diffs.join("\n")].join("\n\n");
    tool_message(
        item_id,
        "apply_patch",
        item_tool_status(item),
        full_text,
        activity,
    )
}

fn other_tool_message(item_id: &str, item: &Value) -> AggregatedAiMessage {
    let tool_name = item
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or("tool")
        .to_string();
    let arguments = item
        .get("arguments")
        .map(Value::to_string)
        .unwrap_or_default();
    let activity = described(ToolActivityKind::Other, None);
    tool_message(
        item_id,
        &tool_name,
        item_tool_status(item),
        arguments,
        activity,
    )
}

fn tool_message(
    item_id: &str,
    tool_name: &str,
    status: ToolStatus,
    full_text: String,
    activity: ToolActivity,
) -> AggregatedAiMessage {
    let received_at = received_timestamp();
    let mut message =
        AggregatedAiMessage::plain(AiMessageRole::Tool, Some(&received_at), &full_text);
    message.tool_name = Some(tool_name.to_string());
    message.tool_status = Some(status);
    message.tool_call = Some((AiSessionProvider::Codex, item_id.to_string()));
    message.tool_activity = Some(activity);
    message
}

#[cfg(test)]
mod tests;
