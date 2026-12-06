use kanvibe_domain::chat_tabs::{ChatProvider, ChatTab};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{new_record_id, parse_stored_value};
use crate::error::DatabaseResult;

const CHAT_TAB_COLUMNS: &str =
    "id, task_id, provider, conversation_id, title, position, created_at";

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
    })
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
