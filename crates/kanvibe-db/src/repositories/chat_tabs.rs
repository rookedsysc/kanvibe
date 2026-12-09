use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider, ChatTab};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{new_record_id, parse_stored_value};
use crate::error::DatabaseResult;

const CHAT_TAB_COLUMNS: &str =
    "id, task_id, provider, conversation_id, title, position, created_at, agent_settings";

fn chat_tab_from_row(row: &Row<'_>) -> rusqlite::Result<ChatTab> {
    Ok(ChatTab {
        id: row.get("id")?,
        task_id: row.get("task_id")?,
        provider: parse_stored_value(
            "chat_tabs.provider",
            row.get("provider")?,
            ChatProvider::parse,
        )?,
        conversation_id: row.get("conversation_id")?,
        title: row.get("title")?,
        position: row.get("position")?,
        created_at: row.get("created_at")?,
        agent_settings: parse_agent_settings(&row.get::<_, String>("agent_settings")?),
    })
}

/// 저장된 설정을 읽지 못하면 CLI 기본값으로 연다. 설정 하나 때문에 탭과 대화가 사라지지 않게 한다
fn parse_agent_settings(stored: &str) -> ChatAgentSettings {
    serde_json::from_str(stored).unwrap_or_default()
}

/// 작업의 탭 줄 맨 뒤에 빈 채팅 탭을 붙인다
pub fn insert_chat_tab(
    connection: &Connection,
    task_id: &str,
    provider: ChatProvider,
) -> DatabaseResult<ChatTab> {
    let tab_id = new_record_id();
    connection.execute(
        "INSERT INTO chat_tabs (id, task_id, provider, position) \
         VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position), -1) + 1 FROM chat_tabs WHERE task_id = ?2))",
        params![tab_id, task_id, provider.as_str()],
    )?;
    let sql = format!("SELECT {CHAT_TAB_COLUMNS} FROM chat_tabs WHERE id = ?1");
    Ok(connection.query_row(&sql, [&tab_id], chat_tab_from_row)?)
}

pub fn list_chat_tabs(connection: &Connection, task_id: &str) -> DatabaseResult<Vec<ChatTab>> {
    let sql =
        format!("SELECT {CHAT_TAB_COLUMNS} FROM chat_tabs WHERE task_id = ?1 ORDER BY position");
    let mut statement = connection.prepare(&sql)?;
    let stored_tabs = statement
        .query_map([task_id], chat_tab_from_row)?
        .collect::<Result<_, _>>()?;
    Ok(stored_tabs)
}

pub fn find_chat_tab(connection: &Connection, tab_id: &str) -> DatabaseResult<Option<ChatTab>> {
    let sql = format!("SELECT {CHAT_TAB_COLUMNS} FROM chat_tabs WHERE id = ?1");
    Ok(connection
        .query_row(&sql, [tab_id], chat_tab_from_row)
        .optional()?)
}

/// 첫 메시지 전 초안에서 고른 CLI
pub fn update_chat_tab_provider(
    connection: &Connection,
    tab_id: &str,
    provider: ChatProvider,
) -> DatabaseResult<()> {
    connection.execute(
        "UPDATE chat_tabs SET provider = ?2 WHERE id = ?1",
        params![tab_id, provider.as_str()],
    )?;
    Ok(())
}

/// 첫 메시지 전에 CLI를 바꾸면 다른 CLI의 설정은 쓸 수 없어 함께 비운다
pub fn update_chat_tab_agent_settings(
    connection: &Connection,
    tab_id: &str,
    settings: &ChatAgentSettings,
) -> DatabaseResult<()> {
    let stored = serde_json::to_string(settings).unwrap_or_else(|_| "{}".to_string());
    connection.execute(
        "UPDATE chat_tabs SET agent_settings = ?2 WHERE id = ?1",
        params![tab_id, stored],
    )?;
    Ok(())
}

pub fn update_chat_tab_conversation(
    connection: &Connection,
    tab_id: &str,
    conversation_id: &str,
) -> DatabaseResult<()> {
    connection.execute(
        "UPDATE chat_tabs SET conversation_id = ?2 WHERE id = ?1",
        params![tab_id, conversation_id],
    )?;
    Ok(())
}

pub fn update_chat_tab_title(
    connection: &Connection,
    tab_id: &str,
    title: &str,
) -> DatabaseResult<()> {
    connection.execute(
        "UPDATE chat_tabs SET title = ?2 WHERE id = ?1",
        params![tab_id, title],
    )?;
    Ok(())
}

pub fn delete_chat_tab(connection: &Connection, tab_id: &str) -> DatabaseResult<()> {
    connection.execute("DELETE FROM chat_tabs WHERE id = ?1", [tab_id])?;
    Ok(())
}
