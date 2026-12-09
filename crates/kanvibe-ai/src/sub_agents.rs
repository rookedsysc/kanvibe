//! 부모 대화의 하위 에이전트 호출에서 그 하위 에이전트의 기록을 찾고, 진행 상황을 요약하거나 전부 읽는다.
//!
//! 잇는 열쇠는 추측하지 않는다. Claude는 하위 기록 옆 `.meta.json`의 `toolUseId`가 부모 `Agent` 호출 id와 같을 때만,
//! Codex는 하위 thread의 `parent_thread_id`가 부모 id이고 `agent_path` 끝이 `spawn_agent`의 `task_name`일 때만 잇는다.

use serde_json::Value;

use crate::claude_sessions::{find_claude_session_directory, read_claude_session_detail};
use crate::codex_sessions::{find_codex_child_thread, read_codex_session_detail};
use crate::error::AiResult;
use crate::message_text::truncate_text_to;
use crate::node_path;
use crate::providers::AiSessionProvider;
use crate::types::{
    AggregatedAiMessage, AiMessageRole, AiSessionReaderContext, SubAgentSummary, ToolActivityDetail,
};

/// 하위 기록을 한 번에 읽는 최대 메시지 수. 시트와 요약 모두 이 안에서 센다
pub const SUB_AGENT_MESSAGE_LIMIT: usize = 1000;
const LAST_TOOL_LENGTH: usize = 120;
const LAST_ANSWER_LENGTH: usize = 1200;

/// 하위 에이전트를 가리키는 값
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubAgentLocator {
    /// 부모 대화의 호출에서 얻은 열쇠(`SubAgentCall::link_key`): Claude 호출 id, Codex `task_name`
    LinkKey(String),
    /// 호출 그래프 노드 id: Claude agentId, Codex thread id
    AgentId(String),
}

/// 찾은 하위 기록
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubAgentTranscript {
    pub provider: AiSessionProvider,
    pub file_path: String,
    /// 기록을 읽을 때 쓰는 대화 id. Claude 하위 기록의 줄은 부모 대화 id를 그대로 쓴다
    pub session_id: String,
    /// Claude `.meta.json`의 `finished`. 없으면 마지막 줄로 판단한다
    pub is_finished: Option<bool>,
}

/// 부모 대화(`parent_session_id`, 기록 파일 `parent_source`)가 띄운 하위 에이전트의 기록. 못 찾으면 `None`이다
pub fn find_sub_agent_transcript(
    context: &AiSessionReaderContext,
    provider: AiSessionProvider,
    parent_session_id: &str,
    parent_source: Option<&str>,
    locator: &SubAgentLocator,
    now_ms: f64,
) -> AiResult<Option<SubAgentTranscript>> {
    match provider {
        AiSessionProvider::Claude => {
            find_claude_sub_agent(context, parent_session_id, parent_source, locator)
        }
        AiSessionProvider::Codex => {
            find_codex_sub_agent(context, parent_session_id, locator, now_ms)
        }
        _ => Ok(None),
    }
}

/// `<세션 기록>/subagents`. 부모 기록 경로를 알면 그 옆을, 모르면 프로젝트 폴더에서 찾는다
fn claude_sub_agent_directory(
    context: &AiSessionReaderContext,
    parent_session_id: &str,
    parent_source: Option<&str>,
) -> AiResult<Option<String>> {
    if let Some(stem) = parent_source.and_then(|source| source.strip_suffix(".jsonl")) {
        return Ok(Some(node_path::join(&[stem, "subagents"])));
    }
    Ok(find_claude_session_directory(context, parent_session_id)?
        .map(|directory| node_path::join(&[&directory, parent_session_id, "subagents"])))
}

fn find_claude_sub_agent(
    context: &AiSessionReaderContext,
    parent_session_id: &str,
    parent_source: Option<&str>,
    locator: &SubAgentLocator,
) -> AiResult<Option<SubAgentTranscript>> {
    let Some(directory) = claude_sub_agent_directory(context, parent_session_id, parent_source)?
    else {
        return Ok(None);
    };
    let transcript = |file_path: String, meta: Option<&Value>| SubAgentTranscript {
        provider: AiSessionProvider::Claude,
        file_path,
        session_id: parent_session_id.to_string(),
        is_finished: meta
            .and_then(|meta| meta.get("finished"))
            .and_then(Value::as_bool),
    };
    for meta_path in context
        .host
        .read_directory_files_by_suffix(&directory, ".meta.json")?
    {
        let Some(stem) = meta_path.strip_suffix(".meta.json") else {
            continue;
        };
        let agent_id = stem
            .rsplit('/')
            .next()
            .and_then(|name| name.strip_prefix("agent-"));
        let meta: Option<Value> =
            serde_json::from_str(&context.host.read_text_file(&meta_path)?).ok();
        let is_match = match locator {
            SubAgentLocator::LinkKey(call_id) => {
                meta.as_ref()
                    .and_then(|meta| meta.get("toolUseId"))
                    .and_then(Value::as_str)
                    == Some(call_id.as_str())
            }
            SubAgentLocator::AgentId(id) => agent_id == Some(id.as_str()),
        };
        if is_match {
            return Ok(Some(transcript(format!("{stem}.jsonl"), meta.as_ref())));
        }
    }
    // 예전 버전은 `.meta.json`을 남기지 않았다. 그래프 노드 id로는 파일 이름만으로 찾을 수 있다
    if let SubAgentLocator::AgentId(id) = locator {
        let file_path = node_path::join(&[&directory, &format!("agent-{id}.jsonl")]);
        if context.host.path_exists(&file_path)? {
            return Ok(Some(transcript(file_path, None)));
        }
    }
    Ok(None)
}

fn find_codex_sub_agent(
    context: &AiSessionReaderContext,
    parent_session_id: &str,
    locator: &SubAgentLocator,
    now_ms: f64,
) -> AiResult<Option<SubAgentTranscript>> {
    let found =
        find_codex_child_thread(context, parent_session_id, now_ms, |meta| match locator {
            SubAgentLocator::LinkKey(task_name) => {
                meta.agent_path
                    .as_deref()
                    .and_then(|path| path.rsplit('/').next())
                    == Some(task_name.as_str())
            }
            SubAgentLocator::AgentId(thread_id) => meta.thread_id == *thread_id,
        })?;
    Ok(found.map(|(file_path, thread_id)| SubAgentTranscript {
        provider: AiSessionProvider::Codex,
        file_path,
        session_id: thread_id,
        is_finished: None,
    }))
}

/// 하위 기록의 메시지. 최신 메시지가 먼저 온다
pub fn read_sub_agent_messages(
    context: &AiSessionReaderContext,
    transcript: &SubAgentTranscript,
) -> AiResult<Vec<AggregatedAiMessage>> {
    let reader = match transcript.provider {
        AiSessionProvider::Claude => read_claude_session_detail,
        AiSessionProvider::Codex => read_codex_session_detail,
        _ => return Ok(Vec::new()),
    };
    let detail = reader(
        context,
        &transcript.session_id,
        Some(&transcript.file_path),
        None,
        Some(SUB_AGENT_MESSAGE_LIMIT),
    )?;
    Ok(detail.map(|detail| detail.messages).unwrap_or_default())
}

/// 대화 기록 한 페이지의 하위 에이전트 호출마다 진행 상황을 채운다. 기억하지 않고 매번 읽으므로 주기 조회에는 쓰지 않는다
pub fn fill_sub_agent_summaries(
    context: &AiSessionReaderContext,
    provider: AiSessionProvider,
    parent_session_id: &str,
    parent_source: Option<&str>,
    messages: &mut [AggregatedAiMessage],
    now_ms: f64,
) {
    for message in messages.iter_mut() {
        let Some(ToolActivityDetail::SubAgent(call)) = message
            .tool_activity
            .as_mut()
            .and_then(|activity| activity.detail.as_mut())
        else {
            continue;
        };
        let Some(link_key) = call.link_key.clone() else {
            continue;
        };
        let locator = SubAgentLocator::LinkKey(link_key);
        let found = find_sub_agent_transcript(
            context,
            provider,
            parent_session_id,
            parent_source,
            &locator,
            now_ms,
        );
        call.summary = found.ok().flatten().and_then(|transcript| {
            read_sub_agent_messages(context, &transcript)
                .ok()
                .map(|messages| summarize_sub_agent(&messages, transcript.is_finished))
        });
    }
}

/// 최신순 메시지에서 카드에 보일 진행 상황을 센다
pub fn summarize_sub_agent(
    newest_first: &[AggregatedAiMessage],
    is_finished: Option<bool>,
) -> SubAgentSummary {
    let last_tool = newest_first
        .iter()
        .find(|message| message.role == AiMessageRole::Tool)
        .map(tool_headline);
    let last_answer = newest_first
        .iter()
        .find(|message| message.role == AiMessageRole::Assistant)
        .map(|message| truncate_text_to(&message.full_text, LAST_ANSWER_LENGTH));
    let newest = newest_first
        .iter()
        .find(|message| message.notice.is_none() && message.role != AiMessageRole::System);
    let is_finished = is_finished
        .unwrap_or_else(|| newest.is_some_and(|message| message.role == AiMessageRole::Assistant));
    SubAgentSummary {
        tool_count: newest_first
            .iter()
            .filter(|message| message.role == AiMessageRole::Tool)
            .count(),
        started_at: newest_first
            .last()
            .and_then(|message| message.timestamp.clone()),
        ended_at: is_finished
            .then(|| newest.and_then(|message| message.timestamp.clone()))
            .flatten(),
        last_tool,
        last_answer,
        is_finished,
    }
}

/// "Bash cargo test"처럼 도구 이름과 대상
fn tool_headline(message: &AggregatedAiMessage) -> String {
    let name = message.tool_name.as_deref().unwrap_or("Tool");
    let subject = message
        .tool_activity
        .as_ref()
        .and_then(|activity| activity.subject.clone())
        .unwrap_or_else(|| message.text.lines().next().unwrap_or_default().to_string());
    let headline = match subject.is_empty() {
        true => name.to_string(),
        false => format!("{name} {subject}"),
    };
    truncate_text_to(&headline, LAST_TOOL_LENGTH)
}

#[cfg(test)]
mod tests;
