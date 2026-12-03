use rusqlite::{OptionalExtension, params};

use crate::{database::Database, error::DatabaseResult};

pub fn read(database: &Database, task_id: &str) -> DatabaseResult<Option<String>> {
    Ok(database
        .connection()
        .query_row(
            "SELECT memo FROM kanban_tasks WHERE id = ?1",
            [task_id],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn save(database: &Database, task_id: &str, memo: &str) -> DatabaseResult<bool> {
    Ok(database.connection().execute(
        "UPDATE kanban_tasks SET memo = ?2 WHERE id = ?1",
        params![task_id, memo],
    )? == 1)
}
