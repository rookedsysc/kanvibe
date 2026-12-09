//! 대화 조회마다 하위 에이전트 카드의 진행 상황을 채운다. 하위 기록을 찾는 일과 읽는 일은 비싸서(원격이면 ssh 한 번씩)
//! 찾은 경로와 요약을 기억해 두고, 끝난 하위 에이전트는 다시 읽지 않으며 도는 것만 파일 수정 시각이 바뀌었을 때 다시 읽는다.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use kanvibe_ai::providers::AiSessionProvider;
use kanvibe_ai::sub_agents::{
    SubAgentLocator, SubAgentTranscript, find_sub_agent_transcript, read_sub_agent_messages,
    summarize_sub_agent,
};
use kanvibe_ai::types::{
    AggregatedAiMessage, AiSessionReaderContext, SubAgentCall, SubAgentSummary, ToolActivityDetail,
};

/// 하위 기록을 못 찾은 호출을 다시 찾기까지 기다리는 시간. 하위 기록 파일은 호출 직후에 생긴다
const MISSING_TRANSCRIPT_RETRY: Duration = Duration::from_secs(5);
/// 기억하는 호출 수. 넘치면 통째로 비운다
const MAX_CACHED_SUB_AGENTS: usize = 256;

#[derive(Clone)]
struct CachedSubAgent {
    transcript: Option<SubAgentTranscript>,
    looked_up_at: Instant,
    mtime_ms: Option<f64>,
    summary: Option<SubAgentSummary>,
}

/// 부모 대화 하나를 가리키는 값
pub(super) struct ParentConversation<'a> {
    pub provider: AiSessionProvider,
    pub session_id: &'a str,
    pub source_ref: &'a str,
}

#[derive(Default)]
pub(super) struct SubAgentSummaryCache {
    entries: Mutex<HashMap<String, CachedSubAgent>>,
}

impl SubAgentSummaryCache {
    /// 메시지의 하위 에이전트 호출마다 요약을 채운다. 못 찾으면 비워 둔다
    pub(super) fn fill(
        &self,
        context: &AiSessionReaderContext,
        parent: &ParentConversation<'_>,
        messages: &mut [AggregatedAiMessage],
    ) {
        for call in messages.iter_mut().filter_map(sub_agent_call) {
            let Some(link_key) = call.link_key.clone() else {
                continue;
            };
            call.summary = self.summary(context, parent, &link_key);
        }
    }

    fn summary(
        &self,
        context: &AiSessionReaderContext,
        parent: &ParentConversation<'_>,
        link_key: &str,
    ) -> Option<SubAgentSummary> {
        let key = format!("{:?}|{}|{link_key}", context.ssh_host(), parent.source_ref);
        let cached = self.entries.lock().ok()?.get(&key).cloned();
        if let Some(summary) = cached
            .as_ref()
            .and_then(|entry| entry.summary.clone())
            .filter(|summary| summary.is_finished)
        {
            return Some(summary);
        }
        let should_look_up = match cached.as_ref() {
            Some(entry) if entry.transcript.is_some() => false,
            Some(entry) => entry.looked_up_at.elapsed() >= MISSING_TRANSCRIPT_RETRY,
            None => true,
        };
        let (transcript, looked_up_at) = match (should_look_up, cached.as_ref()) {
            (false, Some(entry)) => (entry.transcript.clone(), entry.looked_up_at),
            _ => (
                find_parent_sub_agent(context, parent, link_key),
                Instant::now(),
            ),
        };
        let mtime_ms = transcript
            .as_ref()
            .and_then(|found| context.host.file_mtime_ms(&found.file_path).ok().flatten());
        let is_unchanged = cached
            .as_ref()
            .is_some_and(|entry| entry.transcript.is_some() && entry.mtime_ms == mtime_ms);
        let summary = match (is_unchanged, &transcript) {
            (true, _) => cached.as_ref().and_then(|entry| entry.summary.clone()),
            (false, Some(found)) => read_sub_agent_messages(context, found)
                .ok()
                .map(|messages| summarize_sub_agent(&messages, found.is_finished)),
            (false, None) => None,
        };
        let mut entries = self.entries.lock().ok()?;
        if entries.len() >= MAX_CACHED_SUB_AGENTS && !entries.contains_key(&key) {
            entries.clear();
        }
        entries.insert(
            key,
            CachedSubAgent {
                transcript,
                looked_up_at,
                mtime_ms,
                summary: summary.clone(),
            },
        );
        summary
    }
}

fn sub_agent_call(message: &mut AggregatedAiMessage) -> Option<&mut SubAgentCall> {
    match message.tool_activity.as_mut()?.detail.as_mut()? {
        ToolActivityDetail::SubAgent(call) => Some(call),
        _ => None,
    }
}

pub(super) fn find_parent_sub_agent(
    context: &AiSessionReaderContext,
    parent: &ParentConversation<'_>,
    link_key: &str,
) -> Option<SubAgentTranscript> {
    find_sub_agent_transcript(
        context,
        parent.provider,
        parent.session_id,
        Some(parent.source_ref),
        &SubAgentLocator::LinkKey(link_key.to_string()),
        kanvibe_ai::javascript::now_ms(),
    )
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    use kanvibe_ai::host::SessionHost;
    use kanvibe_ai::tool_activity::describe_claude_tool_use;
    use kanvibe_ai::types::AiMessageRole;
    use serde_json::{Value, json};

    use super::*;
    use crate::session_command_runner::ShellSessionCommandRunner;
    use crate::test_support::ScriptedShellRunner;

    const WORKTREE: &str = "/qa/pane-sub-agent";
    const PARENT: &str = "parent-session";

    fn local_context(root: &str) -> AiSessionReaderContext {
        let runner = Arc::new(ShellSessionCommandRunner::new(ScriptedShellRunner::new()));
        let host = SessionHost::local(root, BTreeMap::new(), runner);
        let mut context = AiSessionReaderContext::new(host, Some(WORKTREE));
        context.repo_path = Some(WORKTREE.to_string());
        context
    }

    fn child_line(minute: u32, message: Value) -> String {
        json!({"sessionId": PARENT, "cwd": WORKTREE, "isSidechain": true,
            "timestamp": format!("2026-12-07T10:{minute:02}:00Z"), "type": message["role"], "message": message})
        .to_string()
    }

    fn agent_call_message() -> AggregatedAiMessage {
        let mut activity = describe_claude_tool_use("Agent", &json!({"description": "조사"}));
        if let Some(ToolActivityDetail::SubAgent(call)) = activity.detail.as_mut() {
            call.link_key = Some("toolu_parent".to_string());
        }
        let mut message = AggregatedAiMessage::plain(AiMessageRole::Tool, None, "Agent");
        message.tool_activity = Some(activity);
        message
    }

    fn summary_of(message: &AggregatedAiMessage) -> Option<SubAgentSummary> {
        match message.tool_activity.as_ref()?.detail.as_ref()? {
            ToolActivityDetail::SubAgent(call) => call.summary.clone(),
            _ => None,
        }
    }

    fn write_child(path: &str, lines: &[String], modified: SystemTime) {
        fs::write(path, lines.join("\n")).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }

    #[test]
    fn a_running_sub_agent_is_read_again_only_after_its_file_changes_and_a_finished_one_never() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_str().unwrap().to_string();
        let subagents = format!("{root}/project/{PARENT}/subagents");
        fs::create_dir_all(&subagents).unwrap();
        let parent_source = format!("{root}/project/{PARENT}.jsonl");
        fs::write(&parent_source, "").unwrap();
        let meta_path = format!("{subagents}/agent-a1.meta.json");
        let child_path = format!("{subagents}/agent-a1.jsonl");
        fs::write(&meta_path, json!({"toolUseId": "toolu_parent"}).to_string()).unwrap();
        let started = SystemTime::now() - Duration::from_secs(60);
        let mut lines = vec![
            child_line(1, json!({"role": "user", "content": "찾아 줘"})),
            child_line(
                2,
                json!({"role": "assistant", "content": [
                {"type": "tool_use", "id": "s1", "name": "Grep", "input": {"pattern": "fn main"}}]}),
            ),
        ];
        write_child(&child_path, &lines, started);
        let context = local_context(&root);
        let parent = ParentConversation {
            provider: AiSessionProvider::Claude,
            session_id: PARENT,
            source_ref: &parent_source,
        };
        let cache = SubAgentSummaryCache::default();
        let read = |cache: &SubAgentSummaryCache| {
            let mut messages = [agent_call_message()];
            cache.fill(&context, &parent, &mut messages);
            summary_of(&messages[0]).expect("요약")
        };

        let running = read(&cache);
        lines.push(child_line(
            3,
            json!({"role": "assistant", "content": [{"type": "text", "text": "찾았습니다."}]}),
        ));
        fs::write(&child_path, lines.join("\n")).unwrap();
        fs::File::options()
            .write(true)
            .open(&child_path)
            .unwrap()
            .set_modified(started)
            .unwrap();
        let unchanged_mtime = read(&cache);
        write_child(&child_path, &lines, started + Duration::from_secs(30));
        let finished = read(&cache);
        lines.push(child_line(
            4,
            json!({"role": "assistant", "content": [{"type": "text", "text": "더 씀"}]}),
        ));
        write_child(&child_path, &lines, started + Duration::from_secs(45));
        let after_finish = read(&cache);

        assert!(!running.is_finished);
        assert_eq!(running.last_tool.as_deref(), Some("Grep fn main"));
        assert_eq!(unchanged_mtime, running);
        assert!(finished.is_finished);
        assert_eq!(finished.last_answer.as_deref(), Some("찾았습니다."));
        assert_eq!(after_finish, finished);
    }
}
