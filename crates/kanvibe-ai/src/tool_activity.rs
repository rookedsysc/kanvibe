//! 도구 호출 원문을 채팅 화면이 쓰는 구조(`ToolActivity`)로 읽고, 한 턴 안에서 이어진 도구 호출을 Paseo처럼 한 묶음으로 모은다.
//! 묶음은 화면과 무관한 순서 정보만 돌려주고, 요약 문구와 그리기는 앱이 맡는다.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::types::{
    AggregatedAiMessage, AiMessageFile, AiMessageRole, ToolActivity, ToolActivityKind, ToolStatus,
};

/// 코드 모드 셀 안의 `tools.exec_command({cmd:"…"})`. 명령은 JS 문자열 그대로 적혀 있어 따옴표 안만 잡는다
static CODE_MODE_COMMAND_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"tools\.exec_command\(\s*\{\s*"?cmd"?\s*:\s*"((?:[^"\\]|\\.)*)""#)
        .expect("코드 모드 명령 패턴")
});

/// 코드 모드 셀이 부른 도구 이름
static CODE_MODE_TOOL_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"tools\.([A-Za-z0-9_]+)\(").expect("코드 모드 도구 패턴"));

const CLAUDE_EDIT_TOOLS: [&str; 3] = ["Edit", "MultiEdit", "NotebookEdit"];
const CLAUDE_SEARCH_TOOLS: [&str; 3] = ["Grep", "Glob", "WebSearch"];
const CODEX_SHELL_FUNCTIONS: [&str; 3] = ["exec_command", "shell", "local_shell"];
const CODEX_SEARCH_TOOLS: [&str; 2] = ["web__run", "web_search"];

/// Claude 기록의 `tool_use` 하나가 한 일
pub fn describe_claude_tool_use(tool_name: &str, input: &Value) -> ToolActivity {
    let text_field = |field: &str| {
        input
            .get(field)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    match tool_name {
        "Bash" => match text_field("command") {
            Some(command) => shell_activity(vec![command]),
            None => described(ToolActivityKind::Shell, None),
        },
        "Read" => described(ToolActivityKind::Read, text_field("file_path")),
        "Write" => described(ToolActivityKind::Write, text_field("file_path")),
        name if CLAUDE_EDIT_TOOLS.contains(&name) => described(
            ToolActivityKind::Edit,
            text_field("file_path").or_else(|| text_field("notebook_path")),
        ),
        name if CLAUDE_SEARCH_TOOLS.contains(&name) => described(
            ToolActivityKind::Search,
            text_field("pattern").or_else(|| text_field("query")),
        ),
        _ => described(ToolActivityKind::Other, None),
    }
}

/// Codex 기록의 `function_call` 하나가 한 일. `arguments`는 JSON 문자열이거나 이미 풀린 값이다
pub fn describe_codex_function_call(tool_name: &str, arguments: &Value) -> ToolActivity {
    if !CODEX_SHELL_FUNCTIONS.contains(&tool_name) {
        return described(ToolActivityKind::Other, None);
    }
    let decoded_arguments = match arguments {
        Value::String(raw) => serde_json::from_str(raw).unwrap_or(Value::Null),
        other => other.clone(),
    };
    match read_function_call_command(&decoded_arguments) {
        Some(command) => shell_activity(vec![command]),
        None => described(ToolActivityKind::Shell, None),
    }
}

/// `exec_command`는 `cmd` 문자열, 예전 `shell`은 `["bash", "-lc", 명령]` 배열로 명령을 넘긴다
fn read_function_call_command(arguments: &Value) -> Option<String> {
    if let Some(command) = arguments.get("cmd").and_then(Value::as_str) {
        return Some(command.to_string());
    }
    let parts: Vec<&str> = arguments
        .get("command")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    match parts.as_slice() {
        [_, flag, command] if matches!(*flag, "-lc" | "-c") => Some(command.to_string()),
        [] => None,
        _ => Some(parts.join(" ")),
    }
}

/// Codex 기록의 `custom_tool_call` 하나가 한 일. 요즘 Codex는 거의 모든 도구를 코드 모드 `exec` 셀 안의
/// `tools.exec_command({cmd:"…"})`·`tools.apply_patch(…)` 호출로 남긴다
pub fn describe_codex_custom_tool_call(
    tool_name: &str,
    input: &Value,
    files: &[AiMessageFile],
) -> ToolActivity {
    let script = input.as_str().unwrap_or_default();
    let commands: Vec<String> = CODE_MODE_COMMAND_PATTERN
        .captures_iter(script)
        .map(|captures| unescape_script_string(&captures[1]))
        .collect();
    let called_tools: Vec<&str> = CODE_MODE_TOOL_PATTERN
        .captures_iter(script)
        .filter_map(|captures| captures.get(1).map(|name| name.as_str()))
        .collect();
    let first_file = files.first().map(|file| file.path.clone());
    let is_patch = tool_name == "apply_patch" || called_tools.contains(&"apply_patch");
    if is_patch {
        return ToolActivity {
            commands,
            ..described(ToolActivityKind::Edit, first_file)
        };
    }
    if !commands.is_empty() {
        return shell_activity(commands);
    }
    if called_tools
        .iter()
        .any(|name| CODEX_SEARCH_TOOLS.contains(name))
    {
        return described(ToolActivityKind::Search, None);
    }
    let mut distinct_tools: Vec<&str> = Vec::new();
    for name in called_tools {
        if !distinct_tools.contains(&name) {
            distinct_tools.push(name);
        }
    }
    let subject = (!distinct_tools.is_empty()).then(|| distinct_tools.join(", "));
    described(ToolActivityKind::Other, subject)
}

pub(crate) fn described(kind: ToolActivityKind, subject: Option<String>) -> ToolActivity {
    ToolActivity {
        kind,
        subject,
        commands: Vec::new(),
        output_start: None,
    }
}

/// 셸 호출. 카드 머리줄에는 첫 명령의 첫 줄만 보인다
pub(crate) fn shell_activity(commands: Vec<String>) -> ToolActivity {
    let subject = commands
        .first()
        .and_then(|command| command.lines().next())
        .map(str::to_string);
    ToolActivity {
        kind: ToolActivityKind::Shell,
        subject,
        commands,
        output_start: None,
    }
}

/// JS 문자열 리터럴 안쪽을 푼다. JSON에 없는 `\'`·`` \` ``도 받고, 모르는 이스케이프는 글자를 그대로 둔다
fn unescape_script_string(raw: &str) -> String {
    let mut decoded = String::with_capacity(raw.len());
    let mut characters = raw.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => decoded.push('\n'),
            Some('t') => decoded.push('\t'),
            Some('r') => decoded.push('\r'),
            Some('u') => {
                let code: String = characters.by_ref().take(4).collect();
                match u32::from_str_radix(&code, 16).ok().and_then(char::from_u32) {
                    Some(unicode) => decoded.push(unicode),
                    None => decoded.push_str(&format!("\\u{code}")),
                }
            }
            Some(escaped) => decoded.push(escaped),
            None => decoded.push('\\'),
        }
    }
    decoded
}

/// 대화를 위에서부터 읽은 한 덩어리. 인덱스는 넘겨받은 메시지 목록의 자리다
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptSegment {
    Message(usize),
    ToolCallRun(ToolCallRun),
}

/// 생각·AI 설명·사용자 메시지 없이 바로 이어진 도구 호출들
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallRun {
    pub message_indices: Vec<usize>,
    pub summary: ToolCallRunSummary,
    /// 아직 끝나지 않은 도구 호출이 있다
    pub is_loading: bool,
}

/// 묶음 머리줄 요약에 쓰는 수. 수정·읽기는 같은 파일을 한 번만 센다
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolCallRunSummary {
    pub edited_file_count: usize,
    pub command_count: usize,
    pub read_file_count: usize,
    pub search_count: usize,
    pub other_tool_count: usize,
}

/// 위에서부터 읽은 대화를 메시지와 도구 묶음으로 나눈다. 도구 호출이 두 개 이상 바로 이어질 때만 묶는다.
///
/// 생각·AI 설명·사용자 메시지처럼 도구가 아닌 메시지가 끼면 그 앞의 묶음은 끝나고, 그 메시지는 묶음 사이에 그대로 남는다
pub fn group_tool_runs(messages: &[&AggregatedAiMessage]) -> Vec<TranscriptSegment> {
    let mut segments = Vec::new();
    let mut run_indices: Vec<usize> = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        if message.role == AiMessageRole::Tool {
            run_indices.push(index);
            continue;
        }
        flush_run(messages, &mut run_indices, &mut segments);
        segments.push(TranscriptSegment::Message(index));
    }
    flush_run(messages, &mut run_indices, &mut segments);
    segments
}

/// 모아 둔 도구 호출을 내보낸다. 하나뿐이면 묶지 않고 메시지로 둔다
fn flush_run(
    messages: &[&AggregatedAiMessage],
    run_indices: &mut Vec<usize>,
    segments: &mut Vec<TranscriptSegment>,
) {
    let indices = std::mem::take(run_indices);
    if indices.len() < 2 {
        segments.extend(indices.into_iter().map(TranscriptSegment::Message));
        return;
    }
    segments.push(TranscriptSegment::ToolCallRun(ToolCallRun {
        summary: summarize_run(messages, &indices),
        is_loading: indices
            .iter()
            .any(|index| messages[*index].tool_status == Some(ToolStatus::Running)),
        message_indices: indices,
    }));
}

fn summarize_run(messages: &[&AggregatedAiMessage], indices: &[usize]) -> ToolCallRunSummary {
    let mut summary = ToolCallRunSummary::default();
    let mut edited_files: HashSet<&str> = HashSet::new();
    let mut read_files: HashSet<&str> = HashSet::new();
    for message in indices.iter().map(|index| messages[*index]) {
        count_tool_call(message, &mut summary, &mut edited_files, &mut read_files);
    }
    summary.edited_file_count = edited_files.len();
    summary.read_file_count = read_files.len();
    summary
}

/// 도구 호출 하나를 요약 수에 더한다. 코드 모드 셀은 패치와 명령을 함께 실행할 수 있어 명령 수는 종류와 상관없이 센다
fn count_tool_call<'message>(
    message: &'message AggregatedAiMessage,
    summary: &mut ToolCallRunSummary,
    edited_files: &mut HashSet<&'message str>,
    read_files: &mut HashSet<&'message str>,
) {
    let Some(activity) = &message.tool_activity else {
        summary.other_tool_count += 1;
        return;
    };
    summary.command_count += activity.commands.len();
    let subject = activity.subject.as_deref();
    match activity.kind {
        ToolActivityKind::Shell if activity.commands.is_empty() => summary.command_count += 1,
        ToolActivityKind::Shell => {}
        ToolActivityKind::Edit | ToolActivityKind::Write => {
            let changed_paths: Vec<&str> = message
                .files
                .iter()
                .flatten()
                .map(|file| file.path.as_str())
                .collect();
            match changed_paths.is_empty() {
                true => edited_files.extend(subject),
                false => edited_files.extend(changed_paths),
            }
        }
        ToolActivityKind::Read => match subject {
            Some(path) => {
                read_files.insert(path);
            }
            None => summary.other_tool_count += 1,
        },
        ToolActivityKind::Search => summary.search_count += 1,
        ToolActivityKind::Other => summary.other_tool_count += 1,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::types::{AiFileChange, AiMessageRole, ToolStatus};

    fn tool(activity: ToolActivity, files: &[&str]) -> AggregatedAiMessage {
        let mut message = AggregatedAiMessage::plain(AiMessageRole::Tool, None, "도구");
        message.tool_status = Some(ToolStatus::Completed);
        message.files = (!files.is_empty()).then(|| {
            files
                .iter()
                .map(|path| AiMessageFile {
                    path: path.to_string(),
                    change: AiFileChange::Modified,
                })
                .collect()
        });
        message.tool_activity = Some(activity);
        message
    }

    fn activity(kind: ToolActivityKind, subject: &str, commands: &[&str]) -> ToolActivity {
        ToolActivity {
            kind,
            subject: Some(subject.to_string()),
            commands: commands.iter().map(|command| command.to_string()).collect(),
            output_start: None,
        }
    }

    fn plain(role: AiMessageRole, text: &str) -> AggregatedAiMessage {
        AggregatedAiMessage::plain(role, None, text)
    }

    #[test]
    fn consecutive_tool_calls_in_one_turn_become_one_run_with_counts() {
        let messages = [
            plain(AiMessageRole::User, "고쳐 줘"),
            tool(activity(ToolActivityKind::Shell, "ls", &["ls"]), &[]),
            tool(
                activity(ToolActivityKind::Shell, "git status", &["git status"]),
                &[],
            ),
            tool(activity(ToolActivityKind::Read, "a.rs", &[]), &[]),
            tool(
                activity(ToolActivityKind::Edit, "b.rs", &[]),
                &["b.rs", "c.rs"],
            ),
            tool(activity(ToolActivityKind::Other, "mcp__x", &[]), &[]),
            plain(AiMessageRole::Assistant, "끝났습니다"),
        ];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        let segments = group_tool_runs(&references);

        assert_eq!(
            segments,
            vec![
                TranscriptSegment::Message(0),
                TranscriptSegment::ToolCallRun(ToolCallRun {
                    message_indices: vec![1, 2, 3, 4, 5],
                    summary: ToolCallRunSummary {
                        edited_file_count: 2,
                        command_count: 2,
                        read_file_count: 1,
                        search_count: 0,
                        other_tool_count: 1,
                    },
                    is_loading: false,
                }),
                TranscriptSegment::Message(6),
            ]
        );
    }

    #[test]
    fn a_single_tool_call_stays_a_plain_message() {
        let messages = [
            plain(AiMessageRole::User, "보여 줘"),
            tool(activity(ToolActivityKind::Shell, "ls", &["ls"]), &[]),
            plain(AiMessageRole::Assistant, "목록입니다"),
        ];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        assert_eq!(
            group_tool_runs(&references),
            vec![
                TranscriptSegment::Message(0),
                TranscriptSegment::Message(1),
                TranscriptSegment::Message(2),
            ]
        );
    }

    #[test]
    fn reasoning_between_tool_calls_splits_the_run_in_two() {
        let messages = [
            tool(activity(ToolActivityKind::Shell, "ls", &["ls"]), &[]),
            tool(activity(ToolActivityKind::Shell, "pwd", &["pwd"]), &[]),
            plain(AiMessageRole::Reasoning, "다음엔 파일을 읽자"),
            tool(activity(ToolActivityKind::Read, "a.rs", &[]), &[]),
            tool(activity(ToolActivityKind::Read, "b.rs", &[]), &[]),
        ];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        let segments = group_tool_runs(&references);

        assert_eq!(
            segments,
            vec![
                TranscriptSegment::ToolCallRun(ToolCallRun {
                    message_indices: vec![0, 1],
                    summary: ToolCallRunSummary {
                        command_count: 2,
                        ..ToolCallRunSummary::default()
                    },
                    is_loading: false,
                }),
                TranscriptSegment::Message(2),
                TranscriptSegment::ToolCallRun(ToolCallRun {
                    message_indices: vec![3, 4],
                    summary: ToolCallRunSummary {
                        read_file_count: 2,
                        ..ToolCallRunSummary::default()
                    },
                    is_loading: false,
                }),
            ]
        );
    }

    #[test]
    fn narration_between_tool_calls_leaves_a_lone_tool_call_as_a_message() {
        let mut running = tool(activity(ToolActivityKind::Shell, "make", &["make"]), &[]);
        running.tool_status = Some(ToolStatus::Running);
        let messages = [
            plain(AiMessageRole::User, "빌드해 줘"),
            tool(activity(ToolActivityKind::Shell, "ls", &["ls"]), &[]),
            plain(AiMessageRole::Assistant, "빌드를 시작합니다"),
            tool(
                activity(ToolActivityKind::Shell, "cargo fetch", &["cargo fetch"]),
                &[],
            ),
            running,
        ];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        let segments = group_tool_runs(&references);

        assert_eq!(
            segments,
            vec![
                TranscriptSegment::Message(0),
                TranscriptSegment::Message(1),
                TranscriptSegment::Message(2),
                TranscriptSegment::ToolCallRun(ToolCallRun {
                    message_indices: vec![3, 4],
                    summary: ToolCallRunSummary {
                        command_count: 2,
                        ..ToolCallRunSummary::default()
                    },
                    is_loading: true,
                }),
            ]
        );
    }

    #[test]
    fn a_user_message_ends_the_run() {
        let messages = [
            tool(activity(ToolActivityKind::Shell, "ls", &["ls"]), &[]),
            plain(AiMessageRole::User, "다음"),
            tool(activity(ToolActivityKind::Shell, "pwd", &["pwd"]), &[]),
            tool(activity(ToolActivityKind::Search, "foo", &[]), &[]),
        ];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        let segments = group_tool_runs(&references);

        assert_eq!(segments[0], TranscriptSegment::Message(0));
        assert_eq!(segments[1], TranscriptSegment::Message(1));
        let TranscriptSegment::ToolCallRun(run) = &segments[2] else {
            panic!("두 번째 턴의 도구 호출이 묶이지 않았다: {segments:?}");
        };
        assert_eq!(run.message_indices, vec![2, 3]);
        assert_eq!(run.summary.search_count, 1);
    }

    #[test]
    fn a_tool_message_without_activity_counts_as_another_tool() {
        let mut gemini_tool = plain(AiMessageRole::Tool, "read_file");
        gemini_tool.tool_status = Some(ToolStatus::Completed);
        let messages = [gemini_tool.clone(), gemini_tool];
        let references: Vec<&AggregatedAiMessage> = messages.iter().collect();

        let TranscriptSegment::ToolCallRun(run) = &group_tool_runs(&references)[0] else {
            panic!("묶이지 않았다");
        };
        assert_eq!(run.summary.other_tool_count, 2);
    }

    #[test]
    fn claude_bash_and_file_tools_are_described() {
        assert_eq!(
            describe_claude_tool_use("Bash", &json!({"command": "ls -la\npwd"})),
            ToolActivity {
                kind: ToolActivityKind::Shell,
                subject: Some("ls -la".to_string()),
                commands: vec!["ls -la\npwd".to_string()],
                output_start: None,
            }
        );
        let read = describe_claude_tool_use("Read", &json!({"file_path": "/repo/a.rs"}));
        assert_eq!(
            (read.kind, read.subject.as_deref()),
            (ToolActivityKind::Read, Some("/repo/a.rs"))
        );
        let edit = describe_claude_tool_use("MultiEdit", &json!({"file_path": "/repo/b.rs"}));
        assert_eq!(edit.kind, ToolActivityKind::Edit);
        let search = describe_claude_tool_use("Grep", &json!({"pattern": "fn main"}));
        assert_eq!(
            (search.kind, search.subject.as_deref()),
            (ToolActivityKind::Search, Some("fn main"))
        );
        let other = describe_claude_tool_use("mcp__serena__find_symbol", &json!({}));
        assert_eq!((other.kind, other.subject), (ToolActivityKind::Other, None));
    }

    #[test]
    fn codex_function_calls_read_the_command_from_their_arguments() {
        let exec = describe_codex_function_call(
            "exec_command",
            &json!(r#"{"cmd":"ls -la","workdir":"/repo"}"#),
        );
        assert_eq!(
            (exec.kind, exec.commands),
            (ToolActivityKind::Shell, vec!["ls -la".to_string()])
        );
        let shell = describe_codex_function_call(
            "shell",
            &json!({"command": ["bash", "-lc", "git status"]}),
        );
        assert_eq!(shell.commands, vec!["git status".to_string()]);
        let other = describe_codex_function_call("send_message", &json!("{}"));
        assert_eq!(other.kind, ToolActivityKind::Other);
    }

    #[test]
    fn codex_code_mode_cells_list_every_command_they_ran() {
        let script = concat!(
            r#"const r = await tools.exec_command({cmd:"ls -la","max_output_tokens":12000});text(r.output);"#,
            "\n",
            r#"text((await tools.exec_command({"cmd":"echo \"hi\" && printf 'a\\n'"})).output);"#,
        );

        let described = describe_codex_custom_tool_call("exec", &json!(script), &[]);

        assert_eq!(described.kind, ToolActivityKind::Shell);
        assert_eq!(
            described.commands,
            vec![
                "ls -la".to_string(),
                r#"echo "hi" && printf 'a\n'"#.to_string()
            ]
        );
        assert_eq!(described.subject.as_deref(), Some("ls -la"));
    }

    #[test]
    fn codex_code_mode_patches_and_web_searches_are_classified() {
        let patch_files = [AiMessageFile {
            path: "src/a.rs".to_string(),
            change: AiFileChange::Modified,
        }];
        let patch = describe_codex_custom_tool_call(
            "exec",
            &json!(r#"await tools.apply_patch("*** Begin Patch\n");"#),
            &patch_files,
        );
        assert_eq!(
            (patch.kind, patch.subject.as_deref()),
            (ToolActivityKind::Edit, Some("src/a.rs"))
        );
        let search = describe_codex_custom_tool_call(
            "exec",
            &json!(r#"text(await tools.web__run({search_query:[{q:"gpui"}]}));"#),
            &[],
        );
        assert_eq!(search.kind, ToolActivityKind::Search);
        let stdin = describe_codex_custom_tool_call(
            "exec",
            &json!(r#"text(await tools.write_stdin({session_id:1,chars:""}));"#),
            &[],
        );
        assert_eq!(
            (stdin.kind, stdin.subject.as_deref()),
            (ToolActivityKind::Other, Some("write_stdin"))
        );
    }
}
