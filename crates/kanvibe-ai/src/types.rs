//! AI 세션 목록·상세·실시간 세션·호출 그래프 모델. 모바일 API와 화면으로 나가는 값이라 TS와 같은 camelCase 이름을 쓴다.

use serde::{Deserialize, Serialize};

use crate::host::SessionHost;
use crate::providers::AiSessionProvider;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiSessionMatchScope {
    Worktree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiMessageRole {
    User,
    Assistant,
    Tool,
    System,
    Developer,
    Reasoning,
    Unknown,
}

impl AiMessageRole {
    pub fn parse(value: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(value.to_string())).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiAttachmentKind {
    Image,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMessageAttachment {
    pub id: String,
    pub kind: AiAttachmentKind,
    pub name: String,
    pub mime_type: Option<String>,
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSessionAttachmentContent {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub data_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AiFileChange {
    Created,
    Modified,
}

/// AI가 만들거나 고친 파일 하나. `path`는 에이전트가 기록한 그대로라 대개 절대 경로다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiMessageFile {
    pub path: String,
    pub change: AiFileChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Completed,
    Failed,
}

/// 도구 호출이 한 일의 종류. 채팅 화면의 도구 묶음 요약("명령 3개 실행")과 카드 이름이 이 값을 쓴다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolActivityKind {
    Shell,
    Edit,
    Write,
    Read,
    Search,
    /// 웹 페이지 읽기·웹 검색
    Web,
    /// 하위 에이전트에게 일을 맡긴 호출
    SubAgent,
    /// 승인을 받으려고 내놓은 계획
    Plan,
    /// 할 일 목록을 만들거나 고친 호출
    Todo,
    Other,
}

/// 리더가 도구 호출 원문에서 읽어 둔 구조. 화면이 합쳐진 글을 다시 쪼개지 않도록 명령과 결과 위치를 따로 둔다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub kind: ToolActivityKind,
    /// 카드 머리줄에 보일 대상(명령 첫 줄, 파일 경로, 검색어). 없으면 도구 이름만 보인다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// 이 호출이 실행한 셸 명령. Codex 코드 모드 셀 하나는 명령을 여러 개 실행할 수 있다
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    /// `full_text`에서 도구 결과가 시작하는 바이트 위치. 결과를 아직 받지 못했으면 없다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_start: Option<usize>,
    /// 종류별로 화면이 따로 그리는 원문 값. 요약 글(240자 JSON)만으로는 다시 읽을 수 없는 것을 리더가 미리 담는다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ToolActivityDetail>,
}

/// 도구 종류별 원문 값
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToolActivityDetail {
    /// 읽은 웹 주소와 물은 것, 또는 검색어
    Web {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        query: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prompt: Option<String>,
    },
    SubAgent(SubAgentCall),
    /// 마크다운 계획 본문
    Plan {
        plan: String,
    },
    /// 이 호출이 끝난 뒤의 할 일 목록 전체
    Todo {
        items: Vec<TodoItem>,
    },
}

/// 하위 에이전트에게 맡긴 일
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubAgentCall {
    /// 맡긴 일을 한 줄로 적은 것(Claude `description`, Codex `task_name`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// 하위 기록을 찾는 열쇠. Claude는 부모 `Agent` 호출 id(하위 `.meta.json`의 `toolUseId`), Codex는 `task_name`이다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_key: Option<String>,
    /// 하위 기록을 읽어 서비스가 채운 진행 상황. 기록을 못 찾으면 없다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<SubAgentSummary>,
}

/// 하위 에이전트 기록에서 읽은 진행 상황
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubAgentSummary {
    pub tool_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// 마지막으로 부른 도구의 머리줄(이름과 대상)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_tool: Option<String>,
    /// 마지막 답의 글
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_answer: Option<String>,
    /// 마지막 assistant 줄이 도구 호출 없이 끝났다
    pub is_finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoItem {
    pub text: String,
    pub status: TodoStatus,
    /// 진행 중일 때 보일 글("테스트하는 중")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_text: Option<String>,
}

/// 도구가 아닌 대화 줄 중 화면이 따로 그리는 것. 메시지의 글은 `full_text`에 그대로 있다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TimelineNotice {
    /// 대화 압축. 토큰 수는 Claude만 남긴다
    Compaction {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trigger: Option<CompactionTrigger>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pre_tokens: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        post_tokens: Option<u64>,
    },
    /// CLI가 남긴 알림·경고·오류
    Message { level: NoticeLevel },
    /// 사용자가 턴을 중단했다
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompactionTrigger {
    Auto,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedAiMessage {
    pub role: AiMessageRole,
    pub timestamp: Option<String>,
    pub text: String,
    pub full_text: String,
    pub is_truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<AiMessageAttachment>>,
    /// 도구 호출 메시지일 때 그 도구의 이름
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_status: Option<ToolStatus>,
    /// Provider-scoped identity used to recognize in-place updates in a pane transcript.
    #[serde(skip)]
    pub(crate) tool_call: Option<(AiSessionProvider, String)>,
    /// 이 도구 호출이 만들거나 고친 파일
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<Vec<AiMessageFile>>,
    /// 도구 호출일 때 리더가 읽어 둔 종류·명령·결과 위치
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_activity: Option<ToolActivity>,
    /// 압축·알림·중단 줄일 때 그 종류. 이런 메시지는 시스템 역할이지만 지침이 아니라서 숨기지 않는다
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notice: Option<TimelineNotice>,
}

impl AggregatedAiMessage {
    /// 테스트와 리더가 쓰는 짧은 생성자. 미리보기와 전문이 같은 메시지다
    pub fn plain(role: AiMessageRole, timestamp: Option<&str>, text: &str) -> Self {
        Self {
            role,
            timestamp: timestamp.map(str::to_string),
            text: text.to_string(),
            full_text: text.to_string(),
            is_truncated: false,
            attachments: None,
            tool_name: None,
            tool_status: None,
            tool_call: None,
            files: None,
            tool_activity: None,
            notice: None,
        }
    }

    pub fn attachment_list(&self) -> &[AiMessageAttachment] {
        self.attachments.as_deref().unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedAiSession {
    pub id: String,
    pub provider: AiSessionProvider,
    pub started_at: Option<String>,
    pub updated_at: Option<String>,
    pub matched_path: Option<String>,
    pub match_scope: AiSessionMatchScope,
    pub title: Option<String>,
    pub first_user_prompt: Option<String>,
    pub message_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedAiSessionDetail {
    pub session_id: String,
    pub provider: AiSessionProvider,
    pub title: Option<String>,
    pub matched_path: Option<String>,
    pub source_ref: Option<String>,
    pub messages: Vec<AggregatedAiMessage>,
    pub next_cursor: Option<String>,
}

impl AggregatedAiSessionDetail {
    /// TS `createSessionDetail()` 기본값. provider 기본은 claude다
    pub fn empty(provider: AiSessionProvider) -> Self {
        Self {
            session_id: String::new(),
            provider,
            title: None,
            matched_path: None,
            source_ref: None,
            messages: Vec::new(),
            next_cursor: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSessionSourceStatus {
    pub provider: AiSessionProvider,
    pub available: bool,
    pub session_count: u64,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedAiSessionsResult {
    pub is_remote: bool,
    pub target_path: Option<String>,
    pub repo_path: Option<String>,
    pub sessions: Vec<AggregatedAiSession>,
    pub sources: Vec<AiSessionSourceStatus>,
    pub next_cursor: Option<String>,
}

/// 세션이 지금 돌고 있는지. `running`은 에이전트 프로세스가 붙어 있거나 기록이 방금 갱신됐다는 뜻이고,
/// `idle`은 세션은 남아 있지만 최근 활동이 없다는 뜻이다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveAiSessionState {
    Running,
    Idle,
}

/// 지금 돌고 있는 서브에이전트 하나
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveAiSubtask {
    pub id: String,
    pub name: Option<String>,
    pub last_active_at: Option<String>,
}

/// 세션이 붙어 있는 tmux window. 세션을 누르면 이 window로 전환한다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSessionTerminalWindow {
    pub session_name: String,
    pub window_id: String,
    pub window_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveAiSession {
    pub provider: AiSessionProvider,
    pub session_id: Option<String>,
    /// 세션이 지금 붙들고 있는 작업. 가장 최근 사용자 요청에서 뽑는다
    pub current_task: Option<String>,
    pub state: LiveAiSessionState,
    pub last_active_at: Option<String>,
    pub running_subtasks: Vec<LiveAiSubtask>,
    pub terminal_window: Option<LiveSessionTerminalWindow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveAiSessionsResult {
    pub task_id: String,
    pub is_remote: bool,
    pub sessions: Vec<LiveAiSession>,
}

/// 실행중 판정에 쓰는 두 시간창. `running_window_ms`는 "방금 움직였다"를,
/// `recent_window_ms`는 "유휴 상태로 보여 줄 만큼 최근이다"를 가른다
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveAiSessionWindows {
    pub running_window_ms: u64,
    pub recent_window_ms: u64,
}

/// provider 리더가 돌려주는 실행중 세션 스냅샷
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveProviderSnapshot {
    pub session_id: Option<String>,
    pub current_task: Option<String>,
    pub last_active_at: Option<String>,
    pub running_subtasks: Vec<LiveAiSubtask>,
}

/// 세션이 띄운 에이전트 하나. 서브에이전트가 또 서브에이전트를 띄우므로 재귀 구조다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCallNode {
    pub id: String,
    /// Latest verified messages from this child's own transcript, in chronological order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview: Vec<AggregatedAiMessage>,
    /// Explore, general-purpose 같은 에이전트 종류
    pub agent_type: Option<String>,
    /// 그 에이전트가 따르고 있는 skill
    pub skill: Option<String>,
    /// 위임받은 작업
    pub task: Option<String>,
    pub started_at: Option<String>,
    /// 아직 돌고 있으면 `None`
    pub ended_at: Option<String>,
    pub children: Vec<AgentCallNode>,
}

/// 세션 하나의 호출 그래프. 기록 전문을 훑어야 만들 수 있어 폴링에 얹지 않고 상세보기를 열 때만 만든다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCallGraph {
    pub provider: AiSessionProvider,
    pub session_id: String,
    pub started_at: Option<String>,
    /// 그래프를 읽은 시각. 아직 도는 막대의 오른쪽 끝이 된다
    pub read_at: String,
    pub roots: Vec<AgentCallNode>,
}

/// tmux pane에서 관측한 실행중 에이전트. 보드 배지는 이 정보만으로 그린다
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningAgentPane {
    /// A terminal window may contain several independent AI processes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_host: Option<String>,
    pub provider: AiSessionProvider,
    pub worktree_path: String,
    pub session_name: String,
    pub window_id: String,
    pub window_name: String,
}

/// 리더 하나가 받는 조회 조건. 원격 여부와 홈 디렉터리·환경 변수 재정의는 `host`가 들고 있다
#[derive(Clone)]
pub struct AiSessionReaderContext {
    pub host: SessionHost,
    pub worktree_path: Option<String>,
    pub repo_path: Option<String>,
    pub query: Option<String>,
    pub roles: Option<Vec<AiMessageRole>>,
    /// 채팅 화면에서 지침 표시를 고를 수 있도록 자동 주입 문맥도 함께 읽는다
    pub include_instructions: bool,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
}

impl AiSessionReaderContext {
    pub fn new(host: SessionHost, worktree_path: Option<&str>) -> Self {
        Self {
            host,
            worktree_path: worktree_path.map(str::to_string),
            repo_path: None,
            query: None,
            roles: None,
            include_instructions: false,
            cursor: None,
            limit: None,
        }
    }

    pub fn ssh_host(&self) -> Option<&str> {
        self.host.ssh_host()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSessionReaderResult {
    pub provider: AiSessionProvider,
    pub available: bool,
    pub session_count: u64,
    pub reason: Option<String>,
    pub sessions: Vec<AggregatedAiSession>,
}

pub type AiSessionDetailReaderResult = AggregatedAiSessionDetail;
