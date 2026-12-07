use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use kanvibe_ai::message_text::make_preview_message;
use kanvibe_ai::types::{AggregatedAiMessage, AiMessageRole};
use kanvibe_db::repositories::projects::{NewProject, insert_project};
use kanvibe_db::repositories::tasks::{NewKanbanTask, insert_task};
use kanvibe_db::{Database, DatabaseLocation};
use kanvibe_domain::task::TaskStatus;
use serde_json::{Value, json};

use super::*;

struct RegistryFixture {
    _directory: tempfile::TempDir,
    database: Arc<Database>,
    task_id: String,
}

fn open_fixture() -> RegistryFixture {
    let directory = tempfile::tempdir().unwrap();
    let database = Arc::new(
        Database::open(&DatabaseLocation {
            database_path: directory.path().join("kanvibe.db"),
            seed_database_path: None,
        })
        .unwrap(),
    );
    let task_id = {
        let connection = database.connection();
        let project = insert_project(
            &connection,
            &NewProject {
                name: "demo".into(),
                repo_path: "/repo/demo".into(),
                default_branch: "main".into(),
                ssh_host: None,
                is_worktree: false,
                color: None,
                icon_data_url: None,
            },
        )
        .unwrap();
        insert_task(
            &connection,
            &NewKanbanTask {
                title: "보드 필터".into(),
                description: None,
                status: TaskStatus::Progress,
                branch_name: Some("feat/filter".into()),
                worktree_path: Some("/repo/demo__worktrees/feat-filter".into()),
                session_type: None,
                session_name: None,
                ssh_host: None,
                agent_type: None,
                project_id: Some(project.id),
                base_branch: None,
                pr_url: None,
                priority: None,
            },
        )
        .unwrap()
        .id
    };
    RegistryFixture {
        _directory: directory,
        database,
        task_id,
    }
}

/// 이 기기의 Codex 모델 캐시 대신 쓰는 고정 목록
fn fixed_catalogs() -> ChatCatalogReader {
    Arc::new(|provider| match provider {
        ChatProvider::Claude => claude_agent_catalog(),
        ChatProvider::Codex => parse_codex_agent_catalog(&json!({
            "models": [{
                "slug": "gpt-6.2-sol", "display_name": "GPT-6.2-Sol", "visibility": "list",
                "supported_reasoning_levels": [{ "effort": "low" }, { "effort": "high" }],
                "service_tiers": [{ "id": "priority" }],
            }],
        })),
    })
}

/// 이전 대화 기록이 없는 CLI
fn no_history() -> ChatHistoryReader {
    Arc::new(|_provider, _cwd, _conversation_id| Ok(Vec::new()))
}

/// 기록을 읽은 요청(제공자·작업 폴더·대화 ID)
type HistoryReads = Arc<Mutex<Vec<(ChatProvider, PathBuf, String)>>>;

fn history_message(role: AiMessageRole, text: &str) -> AggregatedAiMessage {
    make_preview_message(role, &json!("2026-12-06T09:00:00.000Z"), text, Vec::new()).unwrap()
}

/// 앱을 끄기 전에 나눈 대화가 CLI 기록 파일에 남아 있다
fn saved_history(reads: HistoryReads) -> ChatHistoryReader {
    Arc::new(move |provider, cwd, conversation_id| {
        reads
            .lock()
            .unwrap()
            .push((provider, cwd.to_path_buf(), conversation_id.to_string()));
        Ok(vec![
            history_message(AiMessageRole::User, "지난 질문"),
            history_message(AiMessageRole::Assistant, "지난 답"),
        ])
    })
}

fn message_texts(registry: &ChatTabRegistry, tab_id: &str) -> Vec<String> {
    let (_, state) = registry.tab_state(tab_id).unwrap();
    state
        .messages
        .iter()
        .map(|message| message.full_text.clone())
        .collect()
}

/// 파이프 반대편에서 `codex app-server`처럼 대화를 열고 turn을 받아 준다
fn fake_codex(spawned_in: Arc<Mutex<Vec<PathBuf>>>) -> ChatSpawner {
    Arc::new(move |_provider, cwd, _resume, _settings| {
        spawned_in.lock().unwrap().push(cwd.to_path_buf());
        let (engine_stdout, mut server_writer) = std::io::pipe()?;
        let (server_reader, engine_stdin) = std::io::pipe()?;
        thread::spawn(move || {
            let mut requests = BufReader::new(server_reader);
            let mut line = String::new();
            while requests.read_line(&mut line).unwrap_or(0) > 0 {
                let message: Value = serde_json::from_str(&line).unwrap();
                line.clear();
                let result = match message["method"].as_str() {
                    Some("initialize") => json!({}),
                    Some("thread/start" | "thread/resume") => {
                        json!({ "thread": { "id": "thread-7" } })
                    }
                    Some("turn/start") => json!({ "turn": { "id": "turn-1" } }),
                    _ => continue,
                };
                let reply = json!({ "id": message["id"], "result": result });
                writeln!(server_writer, "{reply}").unwrap();
            }
        });
        Ok(SpawnedChat {
            io: ChatProcessIo {
                stdin: Box::new(engine_stdin),
                stdout: Box::new(engine_stdout),
            },
            child: None,
        })
    })
}

#[test]
fn the_first_message_starts_the_cli_in_the_worktree_and_saves_the_conversation() {
    let fixture = open_fixture();
    let spawned_in = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(spawned_in.clone()),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    assert_eq!(
        tab.provider,
        ChatProvider::Claude,
        "처음 여는 탭은 Claude다"
    );
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();

    registry.send(&tab.id, "ls 실행해\n자세히").unwrap();

    assert_eq!(
        *spawned_in.lock().unwrap(),
        [PathBuf::from("/repo/demo__worktrees/feat-filter")]
    );
    let saved = registry.find_tab(&tab.id).unwrap().unwrap();
    assert_eq!(saved.conversation_id.as_deref(), Some("thread-7"));
    assert_eq!(saved.title, "ls 실행해");
    let (_, state) = registry.tab_state(&tab.id).unwrap();
    assert_eq!(state.messages[0].full_text, "ls 실행해\n자세히");
    assert_eq!(
        AppSettingsService::new(&fixture.database, ShortcutPlatform::current())
            .get_last_chat_provider()
            .unwrap(),
        ChatProvider::Codex
    );
    assert_eq!(
        registry.create_tab(&fixture.task_id).unwrap().provider,
        ChatProvider::Codex,
        "다음 탭은 마지막으로 쓴 CLI를 쓴다"
    );
}

#[test]
fn a_started_tab_keeps_its_cli_and_closing_removes_the_row() {
    let fixture = open_fixture();
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    registry.send(&tab.id, "안녕").unwrap();

    assert!(
        registry
            .set_provider(&tab.id, ChatProvider::Claude)
            .is_err()
    );

    registry.close_tab(&tab.id).unwrap();
    assert!(registry.list_tabs(&fixture.task_id).unwrap().is_empty());
    assert!(registry.tab_state(&tab.id).is_err());
}

#[test]
fn a_change_reaches_only_the_watchers_of_that_task() {
    let fixture = open_fixture();
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    let signals = Arc::new(Mutex::new(0));
    let counted = signals.clone();
    let watch = registry.watch(
        &fixture.task_id,
        Arc::new(move || *counted.lock().unwrap() += 1),
    );
    let _other = registry.watch("other-task", Arc::new(|| panic!("다른 작업에 알렸다")));

    registry.send(&tab.id, "안녕").unwrap();
    assert!(*signals.lock().unwrap() > 0);

    drop(watch);
    let before = *signals.lock().unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).ok();
    assert_eq!(*signals.lock().unwrap(), before);
}

/// 띄운 CLI와 이어 갈 대화 ID
type ChatLaunches = Arc<Mutex<Vec<(ChatProvider, Option<String>)>>>;

/// 파이프 반대편에서 `claude -p` stream-json처럼 제어 채널을 열고 받은 사용자 메시지를 남긴다
fn fake_claude(launches: ChatLaunches, received: Arc<Mutex<Vec<Value>>>) -> ChatSpawner {
    Arc::new(move |provider, _cwd, resume, _settings| {
        launches
            .lock()
            .unwrap()
            .push((provider, resume.map(str::to_string)));
        let (engine_stdout, mut claude_writer) = std::io::pipe()?;
        let (claude_reader, engine_stdin) = std::io::pipe()?;
        let received = received.clone();
        thread::spawn(move || {
            let mut input = BufReader::new(claude_reader);
            let mut line = String::new();
            while input.read_line(&mut line).unwrap_or(0) > 0 {
                let message: Value = serde_json::from_str(&line).unwrap();
                line.clear();
                if message["type"] == "control_request" {
                    let reply = json!({
                        "type": "control_response",
                        "response": { "subtype": "success", "request_id": message["request_id"], "response": {} },
                    });
                    writeln!(claude_writer, "{reply}").unwrap();
                    continue;
                }
                received.lock().unwrap().push(message);
            }
        });
        Ok(SpawnedChat {
            io: ChatProcessIo {
                stdin: Box::new(engine_stdin),
                stdout: Box::new(engine_stdout),
            },
            child: None,
        })
    })
}

#[test]
fn a_saved_claude_tab_starts_claude_with_its_session_to_continue() {
    let fixture = open_fixture();
    let launches = Arc::new(Mutex::new(Vec::new()));
    let received = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_claude(launches.clone(), received.clone()),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    chat_tabs::update_chat_tab_conversation(&fixture.database.connection(), &tab.id, "session-3")
        .unwrap();

    registry.send(&tab.id, "이어서 해줘").unwrap();

    assert_eq!(
        *launches.lock().unwrap(),
        [(ChatProvider::Claude, Some("session-3".to_string()))]
    );
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while received.lock().unwrap().is_empty() && std::time::Instant::now() < deadline {
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        received.lock().unwrap()[0]["message"]["content"][0]["text"],
        "이어서 해줘"
    );
    let (_, state) = registry.tab_state(&tab.id).unwrap();
    assert_eq!(state.conversation_id.as_deref(), Some("session-3"));
}

#[test]
fn the_cli_gets_only_the_narrowed_environment_and_not_the_server_values() {
    let directory = tempfile::tempdir().unwrap();
    let environment = ShellEnvironment::from([
        ("PATH".to_string(), "/usr/bin:/bin".to_string()),
        ("HOME".to_string(), "/home/someone".to_string()),
    ]);
    // 이 테스트 프로세스에 서버 값이 있어도 자식에게는 넘어가지 않아야 한다
    let spawned = spawn_piped(&mut Command::new("env"), directory.path(), &environment).unwrap();
    let mut printed = String::new();
    let mut stdout = spawned.io.stdout;
    std::io::Read::read_to_string(&mut stdout, &mut printed).unwrap();
    spawned.child.unwrap().wait().unwrap();

    let names: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.split_once('=').map(|(name, _)| name))
        .collect();
    assert!(names.contains(&"HOME"));
    for leaked in ["PORT", "HOST", "NODE_ENV", "CARGO", "RUST_TEST_THREADS"] {
        assert!(
            !names.contains(&leaked),
            "{leaked}이(가) 새어 들어갔다: {printed}"
        );
    }
    assert!(!names.iter().any(|name| name.starts_with("KANVIBE_")));
}

#[test]
fn a_reopened_tab_shows_its_saved_conversation_once_before_the_new_messages() {
    let fixture = open_fixture();
    let reads = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        saved_history(reads.clone()),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    chat_tabs::update_chat_tab_conversation(&fixture.database.connection(), &tab.id, "thread-7")
        .unwrap();

    registry.restore_history(&tab.id).unwrap();
    registry.restore_history(&tab.id).unwrap();

    assert_eq!(
        *reads.lock().unwrap(),
        [(
            ChatProvider::Codex,
            PathBuf::from("/repo/demo__worktrees/feat-filter"),
            "thread-7".to_string()
        )],
        "기록 파일은 탭마다 한 번만 읽는다"
    );
    assert_eq!(message_texts(&registry, &tab.id), ["지난 질문", "지난 답"]);

    registry.send(&tab.id, "이어서 해줘").unwrap();
    assert_eq!(
        message_texts(&registry, &tab.id),
        ["지난 질문", "지난 답", "이어서 해줘"]
    );
}

#[test]
fn sending_first_in_a_reopened_tab_still_keeps_the_earlier_conversation() {
    let fixture = open_fixture();
    let reads = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        saved_history(reads.clone()),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    chat_tabs::update_chat_tab_conversation(&fixture.database.connection(), &tab.id, "thread-7")
        .unwrap();

    registry.send(&tab.id, "이어서 해줘").unwrap();

    assert_eq!(
        message_texts(&registry, &tab.id),
        ["지난 질문", "지난 답", "이어서 해줘"]
    );
}

#[test]
fn a_conversation_started_in_this_run_is_not_read_back_from_its_file() {
    let fixture = open_fixture();
    let reads = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        saved_history(reads.clone()),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    registry.send(&tab.id, "안녕").unwrap();

    registry.restore_history(&tab.id).unwrap();

    assert!(
        reads.lock().unwrap().is_empty(),
        "이번 실행의 대화는 엔진이 이미 갖고 있다"
    );
    assert_eq!(message_texts(&registry, &tab.id), ["안녕"]);
}

#[test]
fn creating_or_closing_a_tab_tells_the_other_screens_of_that_task() {
    let fixture = open_fixture();
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        no_history(),
        fixed_catalogs(),
    );
    let signals = Arc::new(Mutex::new(0));
    let counted = signals.clone();
    let _watch = registry.watch(
        &fixture.task_id,
        Arc::new(move || *counted.lock().unwrap() += 1),
    );

    let tab = registry.create_tab(&fixture.task_id).unwrap();
    assert_eq!(
        *signals.lock().unwrap(),
        1,
        "모바일에서 만든 탭이 데스크톱 탭 줄에 나타나야 한다"
    );

    registry.close_tab(&tab.id).unwrap();
    assert_eq!(
        *signals.lock().unwrap(),
        2,
        "다른 화면에서 닫은 탭이 사라져야 한다"
    );
}

/// 띄울 때 넘긴 에이전트 설정을 남기고 나머지는 `inner`에 맡긴다
fn recording_settings(inner: ChatSpawner, seen: Arc<Mutex<Vec<ChatAgentSettings>>>) -> ChatSpawner {
    Arc::new(move |provider, cwd, resume, settings| {
        seen.lock().unwrap().push(settings.clone());
        inner(provider, cwd, resume, settings)
    })
}

#[test]
fn agent_settings_are_validated_saved_and_passed_to_the_cli_launch() {
    let fixture = open_fixture();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        recording_settings(fake_codex(Arc::new(Mutex::new(Vec::new()))), seen.clone()),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();
    let chosen = ChatAgentSettings {
        model: Some("gpt-6.2-sol".into()),
        effort: Some("high".into()),
        mode: Some("full-access".into()),
        is_fast: true,
        is_ultracode: true,
    };

    let saved = registry.set_agent_settings(&tab.id, &chosen).unwrap();
    registry.send(&tab.id, "ls").unwrap();

    assert!(
        !saved.is_ultracode,
        "Codex에는 ultracode가 없어 끈 채로 저장한다"
    );
    assert_eq!(
        registry.find_tab(&tab.id).unwrap().unwrap().agent_settings,
        saved
    );
    assert_eq!(*seen.lock().unwrap(), std::slice::from_ref(&saved));
    let rejected = ChatAgentSettings {
        model: Some("--dangerously-skip-permissions".into()),
        ..ChatAgentSettings::default()
    };
    assert!(registry.set_agent_settings(&tab.id, &rejected).is_err());
    assert_eq!(
        registry.find_tab(&tab.id).unwrap().unwrap().agent_settings,
        saved,
        "거절한 값은 저장하지 않는다"
    );
}

#[test]
fn switching_the_cli_before_the_first_message_clears_the_other_clis_settings() {
    let fixture = open_fixture();
    let registry = ChatTabRegistry::new(
        fixture.database.clone(),
        fake_codex(Arc::new(Mutex::new(Vec::new()))),
        no_history(),
        fixed_catalogs(),
    );
    let tab = registry.create_tab(&fixture.task_id).unwrap();
    let opus = ChatAgentSettings {
        model: Some("opus".into()),
        mode: Some("plan".into()),
        ..ChatAgentSettings::default()
    };
    registry.set_agent_settings(&tab.id, &opus).unwrap();

    registry.set_provider(&tab.id, ChatProvider::Codex).unwrap();

    assert_eq!(
        registry.find_tab(&tab.id).unwrap().unwrap().agent_settings,
        ChatAgentSettings::default()
    );
    let state = registry.agent_settings_state(&tab.id).unwrap();
    assert_eq!(state.provider, ChatProvider::Codex);
    assert!(state.can_change_provider);
    assert_eq!(state.catalogs[0].provider, ChatProvider::Claude);
    assert_eq!(state.catalogs[1].models[0].id, "gpt-6.2-sol");
}
