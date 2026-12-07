//! New chat 채팅 탭 행. 작업마다 만든 순서대로 남고, 작업이 지워지면 함께 지워진다.

use std::fs;
use std::path::Path;

use kanvibe_db::repositories::{chat_tabs, tasks};
use kanvibe_db::{Database, DatabaseLocation};
use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider};

/// TS 앱이 만든 DB 복사본. 작업 세 개가 들어 있다
fn open_reference_database() -> (tempfile::TempDir, Database) {
    let directory = tempfile::tempdir().unwrap();
    let database_path = directory.path().join("kanvibe.db");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ts-reference.db");
    fs::copy(fixture, &database_path).unwrap();
    let location = DatabaseLocation {
        database_path,
        seed_database_path: None,
    };
    let database = Database::open(&location).unwrap();
    (directory, database)
}

fn first_two_task_ids(database: &Database) -> (String, String) {
    let stored_tasks = tasks::list_tasks(&database.connection()).unwrap();
    (stored_tasks[0].id.clone(), stored_tasks[1].id.clone())
}

#[test]
fn chat_tabs_are_listed_per_task_in_creation_order() {
    let (_directory, database) = open_reference_database();
    let (task_id, other_task_id) = first_two_task_ids(&database);
    let connection = database.connection();

    let first = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Claude).unwrap();
    let second = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Codex).unwrap();
    chat_tabs::insert_chat_tab(&connection, &other_task_id, ChatProvider::Codex).unwrap();

    let listed = chat_tabs::list_chat_tabs(&connection, &task_id).unwrap();
    let listed_ids: Vec<&str> = listed.iter().map(|tab| tab.id.as_str()).collect();
    assert_eq!(listed_ids, [first.id.as_str(), second.id.as_str()]);
    assert_eq!(listed[0].provider, ChatProvider::Claude);
    assert_eq!(listed[0].conversation_id, None);
    assert_eq!(listed[0].title, "");
    assert!(listed[0].position < listed[1].position);
}

#[test]
fn a_chat_tab_keeps_its_conversation_title_and_draft_provider() {
    let (_directory, database) = open_reference_database();
    let (task_id, _) = first_two_task_ids(&database);
    let connection = database.connection();
    let tab = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Claude).unwrap();

    chat_tabs::update_chat_tab_provider(&connection, &tab.id, ChatProvider::Codex).unwrap();
    chat_tabs::update_chat_tab_conversation(&connection, &tab.id, "thread-1").unwrap();
    chat_tabs::update_chat_tab_title(&connection, &tab.id, "ls 실행").unwrap();

    let stored = chat_tabs::find_chat_tab(&connection, &tab.id)
        .unwrap()
        .unwrap();
    assert_eq!(stored.provider, ChatProvider::Codex);
    assert_eq!(stored.conversation_id.as_deref(), Some("thread-1"));
    assert_eq!(stored.title, "ls 실행");
}

#[test]
fn deleting_a_chat_tab_or_its_task_removes_the_row() {
    let (_directory, database) = open_reference_database();
    let (task_id, other_task_id) = first_two_task_ids(&database);
    let connection = database.connection();
    let closed = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Claude).unwrap();
    let kept = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Codex).unwrap();
    chat_tabs::insert_chat_tab(&connection, &other_task_id, ChatProvider::Codex).unwrap();

    chat_tabs::delete_chat_tab(&connection, &closed.id).unwrap();
    let remaining = chat_tabs::list_chat_tabs(&connection, &task_id).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, kept.id);

    tasks::delete_task(&connection, &other_task_id).unwrap();
    assert!(
        chat_tabs::list_chat_tabs(&connection, &other_task_id)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn agent_settings_start_empty_and_survive_a_reload() {
    let (_directory, database) = open_reference_database();
    let (task_id, _) = first_two_task_ids(&database);
    let connection = database.connection();
    let tab = chat_tabs::insert_chat_tab(&connection, &task_id, ChatProvider::Claude).unwrap();
    assert_eq!(tab.agent_settings, ChatAgentSettings::default());

    let chosen = ChatAgentSettings {
        model: Some("opus".into()),
        effort: Some("max".into()),
        mode: Some("bypassPermissions".into()),
        is_fast: true,
        is_ultracode: true,
    };
    chat_tabs::update_chat_tab_agent_settings(&connection, &tab.id, &chosen).unwrap();

    let reloaded = chat_tabs::find_chat_tab(&connection, &tab.id)
        .unwrap()
        .unwrap();
    assert_eq!(reloaded.agent_settings, chosen);
}
