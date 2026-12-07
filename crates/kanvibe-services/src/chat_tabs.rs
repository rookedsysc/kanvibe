//! New chat 채팅 탭의 엔진과 CLI 프로세스. 프로세스에 하나 두어, 작업 상세를 닫았다 열어도 진행 중인 대화가 이어진다.
//! 데스크톱 화면과 모바일 서버가 같은 인스턴스를 받아, 어느 쪽에서 시작한 대화든 같은 CLI 프로세스로 이어진다.
//! 탭 행(제공자·대화 ID·제목)은 DB에, 살아 있는 엔진은 여기에 둔다. 탭을 닫거나 앱이 끝나면 프로세스를 멈춘다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use kanvibe_ai::chat_runtime::agent_settings::{
    ChatAgentCatalog, ChatAgentSettingsState, claude_agent_catalog, parse_codex_agent_catalog,
};
use kanvibe_ai::chat_runtime::claude_stream::{ClaudeStreamEngine, claude_launch_arguments};
use kanvibe_ai::chat_runtime::codex_stdio::CodexStdioEngine;
use kanvibe_ai::chat_runtime::history::read_conversation_history;
use kanvibe_ai::chat_runtime::{
    ApprovalDecision, ChatEngine, ChatProcessIo, ChatRunState, ConversationSignal,
};
use kanvibe_ai::host::SessionHost;
use kanvibe_ai::types::{AggregatedAiMessage, AiSessionReaderContext};
use kanvibe_db::Database;
use kanvibe_db::app_settings_service::AppSettingsService;
use kanvibe_db::repositories::{chat_tabs, projects, tasks};
use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider, ChatTab};
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_process::shell_environment::ShellEnvironment;

/// 작업의 채팅 탭이 바뀌었다는 신호. 데스크톱 화면과 모바일 소켓이 받아 다시 읽는다
pub type ChatChangeSignal = Arc<dyn Fn() + Send + Sync>;

/// 제목은 첫 메시지 앞부분이다. 탭 너비를 넘는 글은 줄여 둔다
const TITLE_CHARACTER_LIMIT: usize = 40;

/// 띄운 CLI의 입출력과 프로세스. 테스트는 프로세스 없이 파이프만 넘긴다
pub struct SpawnedChat {
    pub io: ChatProcessIo,
    pub child: Option<Child>,
}

/// 제공자·작업 폴더·이어 갈 대화 ID·에이전트 설정을 받아 CLI를 띄운다
pub type ChatSpawner = Arc<
    dyn Fn(ChatProvider, &Path, Option<&str>, &ChatAgentSettings) -> std::io::Result<SpawnedChat>
        + Send
        + Sync,
>;

/// 제공자의 고를 수 있는 모델과 권한 모드. Codex 목록은 계정 기준 모델 캐시에서 읽는다
pub type ChatCatalogReader = Arc<dyn Fn(ChatProvider) -> ChatAgentCatalog + Send + Sync>;

/// 제공자·작업 폴더·대화 ID로 그 대화의 이전 메시지를 오래된 것부터 읽는다
pub type ChatHistoryReader = Arc<
    dyn Fn(ChatProvider, &Path, &str) -> Result<Vec<AggregatedAiMessage>, String> + Send + Sync,
>;

#[derive(Clone)]
pub struct ChatTabRegistry {
    inner: Arc<RegistryInner>,
}

struct RegistryInner {
    database: Arc<Database>,
    spawner: ChatSpawner,
    history_reader: ChatHistoryReader,
    catalog_reader: ChatCatalogReader,
    sessions: Mutex<HashMap<String, Arc<ChatTabSession>>>,
    /// 다시 연 탭에서 읽어 둔 이전 대화. 탭마다 한 번만 읽는다
    histories: Mutex<HashMap<String, Arc<Vec<AggregatedAiMessage>>>>,
    listeners: Mutex<Vec<ChangeListener>>,
    next_listener_id: AtomicU64,
    /// 보드에서 New chat으로 만든 탭. 그 작업 상세가 열리며 이 탭을 고른다
    pending_selections: Mutex<HashMap<String, String>>,
}

struct ChangeListener {
    id: u64,
    task_id: String,
    signal: ChatChangeSignal,
}

struct ChatTabSession {
    engine: Arc<dyn ChatEngine>,
    child: Mutex<Option<Child>>,
}

impl Drop for ChatTabSession {
    fn drop(&mut self) {
        let child = self
            .child
            .get_mut()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(mut child) = child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// 변경 알림 구독. 값을 버리면 더는 알리지 않는다
pub struct ChatChangeWatch {
    inner: Arc<RegistryInner>,
    listener_id: u64,
}

impl Drop for ChatChangeWatch {
    fn drop(&mut self) {
        lock(&self.inner.listeners).retain(|listener| listener.id != self.listener_id);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 채팅 탭 동작이 실패한 이유. 화면은 글을 그대로 보인다
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ChatTabError(pub String);

impl ChatTabError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl From<kanvibe_db::error::DatabaseError> for ChatTabError {
    fn from(error: kanvibe_db::error::DatabaseError) -> Self {
        Self(error.to_string())
    }
}

impl ChatTabRegistry {
    pub fn new(
        database: Arc<Database>,
        spawner: ChatSpawner,
        history_reader: ChatHistoryReader,
        catalog_reader: ChatCatalogReader,
    ) -> Self {
        Self {
            inner: Arc::new(RegistryInner {
                database,
                spawner,
                history_reader,
                catalog_reader,
                sessions: Mutex::new(HashMap::new()),
                histories: Mutex::new(HashMap::new()),
                listeners: Mutex::new(Vec::new()),
                next_listener_id: AtomicU64::new(1),
                pending_selections: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// 실제 CLI를 띄우는 레지스트리. 환경은 `create_local_shell_environment()`로 좁힌 값만 넘긴다.
    /// 다시 연 탭의 이전 대화는 이 기기의 CLI 기록 파일에서 읽는다
    pub fn with_local_processes(
        database: Arc<Database>,
        environment: ShellEnvironment,
        session_host: SessionHost,
    ) -> Self {
        let home = environment.get("HOME").cloned();
        let spawner: ChatSpawner =
            Arc::new(move |provider, cwd, resume_conversation_id, settings| {
                spawn_local_chat(
                    provider,
                    cwd,
                    resume_conversation_id,
                    settings,
                    &environment,
                )
            });
        let catalog_reader: ChatCatalogReader =
            Arc::new(move |provider| read_local_catalog(provider, home.as_deref()));
        let history_reader: ChatHistoryReader = Arc::new(move |provider, cwd, conversation_id| {
            let task_directory = cwd.to_string_lossy();
            let context = AiSessionReaderContext::new(session_host.clone(), Some(&task_directory));
            read_conversation_history(&context, provider, conversation_id)
                .map_err(|error| error.to_string())
        });
        Self::new(database, spawner, history_reader, catalog_reader)
    }

    /// 작업의 탭 줄 맨 뒤에 새 채팅 탭을 만든다. 제공자는 마지막으로 쓴 CLI다.
    /// 다른 화면(데스크톱 창·모바일)도 탭 줄을 다시 읽도록 알린다
    pub fn create_tab(&self, task_id: &str) -> Result<ChatTab, ChatTabError> {
        let provider = self.default_provider();
        let connection = self.inner.database.connection();
        let tab = chat_tabs::insert_chat_tab(&connection, task_id, provider)?;
        drop(connection);
        self.notify(task_id);
        Ok(tab)
    }

    pub fn list_tabs(&self, task_id: &str) -> Result<Vec<ChatTab>, ChatTabError> {
        let connection = self.inner.database.connection();
        Ok(chat_tabs::list_chat_tabs(&connection, task_id)?)
    }

    pub fn find_tab(&self, tab_id: &str) -> Result<Option<ChatTab>, ChatTabError> {
        let connection = self.inner.database.connection();
        Ok(chat_tabs::find_chat_tab(&connection, tab_id)?)
    }

    /// 첫 메시지 전에만 바꿀 수 있다. 대화가 시작된 탭은 그 CLI에 묶인다.
    /// 고른 모델·모드는 다른 CLI에서 쓸 수 없어 CLI 기본값으로 되돌린다
    pub fn set_provider(&self, tab_id: &str, provider: ChatProvider) -> Result<(), ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        if tab.conversation_id.is_some() || lock(&self.inner.sessions).contains_key(tab_id) {
            return Err(ChatTabError::new(
                "대화를 시작한 탭은 CLI를 바꿀 수 없습니다.",
            ));
        }
        let connection = self.inner.database.connection();
        chat_tabs::update_chat_tab_provider(&connection, tab_id, provider)?;
        if tab.provider != provider {
            chat_tabs::update_chat_tab_agent_settings(
                &connection,
                tab_id,
                &ChatAgentSettings::default(),
            )?;
        }
        drop(connection);
        self.notify(&tab.task_id);
        Ok(())
    }

    /// 제공자의 고를 수 있는 모델과 권한 모드. Codex 목록은 파일을 읽으므로 화면 스레드에서 부르지 않는다
    pub fn agent_catalog(&self, provider: ChatProvider) -> ChatAgentCatalog {
        (self.inner.catalog_reader)(provider)
    }

    /// 설정 시트가 그리는 탭의 설정과 두 CLI의 선택지
    pub fn agent_settings_state(
        &self,
        tab_id: &str,
    ) -> Result<ChatAgentSettingsState, ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        let can_change_provider = tab.conversation_id.is_none() && self.session(tab_id).is_none();
        Ok(ChatAgentSettingsState {
            provider: tab.provider,
            settings: tab.agent_settings,
            can_change_provider,
            catalogs: ChatProvider::ALL
                .into_iter()
                .map(|provider| self.agent_catalog(provider))
                .collect(),
        })
    }

    /// 탭의 모델·사고 강도·권한 모드·Fast·Ultracode를 바꾼다. 대화 중이면 다음 메시지부터 적용된다.
    /// 목록에 없는 값은 거절하고, 그 모델이 받지 않는 Fast·Ultracode는 끈 채로 저장한다
    pub fn set_agent_settings(
        &self,
        tab_id: &str,
        settings: &ChatAgentSettings,
    ) -> Result<ChatAgentSettings, ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        let catalog = self.agent_catalog(tab.provider);
        let validated = catalog
            .validate(settings)
            .map_err(|error| ChatTabError::new(error.0))?;
        let connection = self.inner.database.connection();
        chat_tabs::update_chat_tab_agent_settings(&connection, tab_id, &validated)?;
        drop(connection);
        if let Some(session) = self.session(tab_id) {
            session.engine.set_agent_settings(&validated);
        }
        self.notify(&tab.task_id);
        Ok(validated)
    }

    /// 프로세스를 멈추고 탭 행을 지운다. 대화 기록은 CLI의 기록 파일에 남는다.
    /// 다른 화면에서 열어 둔 같은 탭도 사라지도록 알린다
    pub fn close_tab(&self, tab_id: &str) -> Result<(), ChatTabError> {
        let task_id = self.find_tab(tab_id)?.map(|tab| tab.task_id);
        let session = lock(&self.inner.sessions).remove(tab_id);
        drop(session);
        lock(&self.inner.histories).remove(tab_id);
        let connection = self.inner.database.connection();
        chat_tabs::delete_chat_tab(&connection, tab_id)?;
        drop(connection);
        if let Some(task_id) = task_id {
            self.notify(&task_id);
        }
        Ok(())
    }

    /// 제공자를 고르지 않은 새 탭이 쓸 CLI. 마지막으로 대화를 시작한 CLI이고, 처음이면 Claude다
    pub fn default_provider(&self) -> ChatProvider {
        let settings = AppSettingsService::new(&self.inner.database, ShortcutPlatform::current());
        // 저장된 값이 없으면 설정 계층이 Claude를 돌려준다. 설정을 읽지 못해도 같은 값을 쓴다
        settings
            .get_last_chat_provider()
            .unwrap_or(ChatProvider::Claude)
    }

    /// 응답을 만드는 중인지. 닫기 확인 창을 띄울지 정한다
    pub fn is_working(&self, tab_id: &str) -> bool {
        self.session(tab_id)
            .is_some_and(|session| session.engine.state().is_working)
    }

    /// 탭과 지금의 대화 상태. 다시 연 탭은 읽어 둔 이전 대화가 엔진의 메시지 앞에 온다.
    /// 기록 파일은 읽지 않아 화면 스레드에서 불러도 된다. 읽기는 `restore_history`가 한다
    pub fn tab_state(&self, tab_id: &str) -> Result<(ChatTab, ChatRunState), ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        let mut state = match self.session(tab_id) {
            Some(session) => session.engine.state(),
            None => ChatRunState {
                conversation_id: tab.conversation_id.clone(),
                ..ChatRunState::default()
            },
        };
        let history = lock(&self.inner.histories).get(tab_id).cloned();
        if let Some(history) = history.filter(|history| !history.is_empty()) {
            state.messages = history.iter().cloned().chain(state.messages).collect();
        }
        Ok((tab, state))
    }

    /// 앱을 다시 켜 연 탭이면 이전 대화를 CLI 기록 파일에서 한 번 읽어 둔다
    pub fn restore_history(&self, tab_id: &str) -> Result<(), ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        self.restore_history_of(&tab)
    }

    /// 메시지를 보낸다. 첫 전송이면 CLI를 띄우고, 제목·마지막 제공자를 저장한다
    pub fn send(&self, tab_id: &str, text: &str) -> Result<(), ChatTabError> {
        let tab = self.require_tab(tab_id)?;
        let session = self.ensure_session(&tab)?;
        if tab.title.is_empty() {
            let connection = self.inner.database.connection();
            chat_tabs::update_chat_tab_title(&connection, tab_id, &tab_title(text))?;
        }
        self.remember_provider(tab.provider);
        let sent = session.engine.send(text);
        self.notify(&tab.task_id);
        sent.map_err(|error| ChatTabError::new(error.to_string()))
    }

    pub fn interrupt(&self, tab_id: &str) -> Result<(), ChatTabError> {
        let Some(session) = self.session(tab_id) else {
            return Ok(());
        };
        session
            .engine
            .interrupt()
            .map_err(|error| ChatTabError::new(error.to_string()))
    }

    pub fn answer_approval(
        &self,
        tab_id: &str,
        approval_id: &str,
        decision: ApprovalDecision,
    ) -> Result<(), ChatTabError> {
        let session = self
            .session(tab_id)
            .ok_or_else(|| ChatTabError::new("대화가 끝나 답할 수 없습니다."))?;
        session
            .engine
            .answer_approval(approval_id, decision)
            .map_err(|error| ChatTabError::new(error.to_string()))
    }

    /// 그 작업의 채팅 탭이 바뀔 때마다 `signal`을 부른다
    pub fn watch(&self, task_id: &str, signal: ChatChangeSignal) -> ChatChangeWatch {
        let listener_id = self.inner.next_listener_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.inner.listeners).push(ChangeListener {
            id: listener_id,
            task_id: task_id.to_string(),
            signal,
        });
        ChatChangeWatch {
            inner: self.inner.clone(),
            listener_id,
        }
    }

    /// 이미 열린 작업 상세 창도 알림을 받아 다시 그리며 이 탭을 고른다
    pub fn request_selection(&self, task_id: &str, tab_id: &str) {
        lock(&self.inner.pending_selections).insert(task_id.to_string(), tab_id.to_string());
        self.notify(task_id);
    }

    pub fn has_selection_request(&self, task_id: &str) -> bool {
        lock(&self.inner.pending_selections).contains_key(task_id)
    }

    pub fn take_selection(&self, task_id: &str) -> Option<String> {
        lock(&self.inner.pending_selections).remove(task_id)
    }

    fn remember_provider(&self, provider: ChatProvider) {
        let settings = AppSettingsService::new(&self.inner.database, ShortcutPlatform::current());
        if let Err(error) = settings.set_last_chat_provider(provider) {
            eprintln!("[채팅] 마지막 제공자를 저장하지 못했습니다: {error}");
        }
    }

    fn require_tab(&self, tab_id: &str) -> Result<ChatTab, ChatTabError> {
        self.find_tab(tab_id)?
            .ok_or_else(|| ChatTabError::new("채팅 탭을 찾을 수 없습니다."))
    }

    fn session(&self, tab_id: &str) -> Option<Arc<ChatTabSession>> {
        lock(&self.inner.sessions).get(tab_id).cloned()
    }

    /// 이번 실행에서 엔진을 띄운 탭은 엔진이 대화를 이미 갖고 있어 다시 읽지 않는다.
    /// 기록을 읽지 못하면 새 메시지만 보이고, 실패한 읽기를 되풀이하지 않는다
    fn restore_history_of(&self, tab: &ChatTab) -> Result<(), ChatTabError> {
        let Some(conversation_id) = tab.conversation_id.as_deref() else {
            return Ok(());
        };
        if lock(&self.inner.histories).contains_key(&tab.id) || self.session(&tab.id).is_some() {
            return Ok(());
        }
        let cwd = self.task_directory(&tab.task_id)?;
        let messages = (self.inner.history_reader)(tab.provider, &cwd, conversation_id)
            .unwrap_or_else(|error| {
                eprintln!("[채팅] 이전 대화를 읽지 못했습니다: {error}");
                Vec::new()
            });
        lock(&self.inner.histories).insert(tab.id.clone(), Arc::new(messages));
        Ok(())
    }

    fn ensure_session(&self, tab: &ChatTab) -> Result<Arc<ChatTabSession>, ChatTabError> {
        if let Some(session) = self.session(&tab.id) {
            return Ok(session);
        }
        // 화면이 기록을 읽기 전에 보내도 이전 대화가 새 메시지 앞에 남도록 엔진보다 먼저 읽는다
        self.restore_history_of(tab)?;
        let cwd = self.task_directory(&tab.task_id)?;
        let resume_conversation_id = tab.conversation_id.as_deref();
        let spawned = (self.inner.spawner)(
            tab.provider,
            &cwd,
            resume_conversation_id,
            &tab.agent_settings,
        )
        .map_err(|error| {
            ChatTabError::new(format!(
                "{}을(를) 실행하지 못했습니다: {error}",
                tab.provider.as_str()
            ))
        })?;
        let engine = self.start_engine(tab, spawned.io, &cwd)?;
        let session = Arc::new(ChatTabSession {
            engine,
            child: Mutex::new(spawned.child),
        });
        lock(&self.inner.sessions).insert(tab.id.clone(), session.clone());
        Ok(session)
    }

    fn start_engine(
        &self,
        tab: &ChatTab,
        io: ChatProcessIo,
        cwd: &Path,
    ) -> Result<Arc<dyn ChatEngine>, ChatTabError> {
        let registry = Arc::downgrade(&self.inner);
        let task_id = tab.task_id.clone();
        let on_change = Arc::new(move || {
            if let Some(inner) = registry.upgrade() {
                notify_listeners(&inner, &task_id);
            }
        });
        let database = self.inner.database.clone();
        let tab_id = tab.id.clone();
        let on_conversation: ConversationSignal = Arc::new(move |conversation_id: &str| {
            let connection = database.connection();
            if let Err(error) =
                chat_tabs::update_chat_tab_conversation(&connection, &tab_id, conversation_id)
            {
                eprintln!("[채팅] 대화 ID를 저장하지 못했습니다: {error}");
            }
        });
        match tab.provider {
            ChatProvider::Codex => Ok(Arc::new(CodexStdioEngine::start(
                io,
                cwd.to_string_lossy().into_owned(),
                tab.conversation_id.clone(),
                tab.agent_settings.clone(),
                on_change,
                on_conversation,
            ))),
            ChatProvider::Claude => Ok(Arc::new(ClaudeStreamEngine::start(
                io,
                tab.conversation_id.clone(),
                tab.agent_settings.clone(),
                on_change,
                on_conversation,
            ))),
        }
    }

    /// 작업의 worktree, 없으면 프로젝트 저장소. 원격 작업은 아직 이 기기에서 띄울 수 없다
    fn task_directory(&self, task_id: &str) -> Result<PathBuf, ChatTabError> {
        let connection = self.inner.database.connection();
        let task = tasks::find_task(&connection, task_id)?
            .ok_or_else(|| ChatTabError::new("작업을 찾을 수 없습니다."))?;
        if task.ssh_host.is_some() {
            return Err(ChatTabError::new(
                "원격 작업에서는 아직 새 채팅을 열 수 없습니다.",
            ));
        }
        if let Some(worktree_path) = task.worktree_path.filter(|path| !path.is_empty()) {
            return Ok(PathBuf::from(worktree_path));
        }
        let project = match &task.project_id {
            Some(project_id) => projects::find_project(&connection, project_id)?,
            None => None,
        };
        project
            .map(|project| PathBuf::from(project.repo_path))
            .ok_or_else(|| ChatTabError::new("작업 폴더가 없어 채팅을 시작할 수 없습니다."))
    }

    fn notify(&self, task_id: &str) {
        notify_listeners(&self.inner, task_id);
    }
}

fn notify_listeners(inner: &RegistryInner, task_id: &str) {
    let signals: Vec<ChatChangeSignal> = lock(&inner.listeners)
        .iter()
        .filter(|listener| listener.task_id == task_id)
        .map(|listener| listener.signal.clone())
        .collect();
    for signal in signals {
        signal();
    }
}

/// 첫 메시지의 첫 줄을 탭 너비에 맞게 줄인다
fn tab_title(text: &str) -> String {
    let first_line = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut title: String = first_line.chars().take(TITLE_CHARACTER_LIMIT).collect();
    if first_line.chars().count() > TITLE_CHARACTER_LIMIT {
        title.push('…');
    }
    title
}

/// 작업 폴더에서 CLI를 띄운다. 부모 환경 대신 좁힌 환경만 넘겨 서버 값이 새지 않게 한다.
/// Codex는 대화를 서버 요청(`thread/resume`)으로 잇고, Claude는 실행 인자(`--resume`)로 잇는다
fn spawn_local_chat(
    provider: ChatProvider,
    cwd: &Path,
    resume_conversation_id: Option<&str>,
    settings: &ChatAgentSettings,
    environment: &ShellEnvironment,
) -> std::io::Result<SpawnedChat> {
    match provider {
        ChatProvider::Codex => {
            spawn_piped(Command::new("codex").arg("app-server"), cwd, environment)
        }
        ChatProvider::Claude => spawn_piped(
            Command::new("claude").args(claude_launch_arguments(resume_conversation_id, settings)),
            cwd,
            environment,
        ),
    }
}

/// Claude 목록은 CLI 별칭이라 고정이다. Codex 모델 캐시를 읽지 못하면(로그인 전 등) 모델 없이 권한 모드만 준다
fn read_local_catalog(provider: ChatProvider, home: Option<&str>) -> ChatAgentCatalog {
    match provider {
        ChatProvider::Claude => claude_agent_catalog(),
        ChatProvider::Codex => {
            let cache = home
                .map(|home| Path::new(home).join(".codex").join("models_cache.json"))
                .and_then(|cache_path| std::fs::read_to_string(cache_path).ok())
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            parse_codex_agent_catalog(&cache)
        }
    }
}

/// 상속 환경을 지우고 넘긴 환경만 준다. KanVibe 서버의 `PORT`·`KANVIBE_*` 같은 값이 CLI로 새지 않는다
fn spawn_piped(
    command: &mut Command,
    cwd: &Path,
    environment: &ShellEnvironment,
) -> std::io::Result<SpawnedChat> {
    let mut child = command
        .current_dir(cwd)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdin = child.stdin.take().expect("stdin을 파이프로 열었다");
    let stdout = child.stdout.take().expect("stdout을 파이프로 열었다");
    Ok(SpawnedChat {
        io: ChatProcessIo {
            stdin: Box::new(stdin),
            stdout: Box::new(stdout),
        },
        child: Some(child),
    })
}

#[cfg(test)]
mod tests;
