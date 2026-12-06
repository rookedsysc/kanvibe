//! Ordering for sibling rows in a live session hierarchy.
use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::board_sort::BoardSortDirection;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionSortField {
    LastActivityAt,
    Title,
    Project,
    Agent,
    Status,
}

impl SessionSortField {
    pub const ALL: [Self; 5] = [
        Self::LastActivityAt,
        Self::Title,
        Self::Project,
        Self::Agent,
        Self::Status,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::LastActivityAt => "lastActivityAt",
            Self::Title => "title",
            Self::Project => "project",
            Self::Agent => "agent",
            Self::Status => "status",
        }
    }

    pub fn default_direction(self) -> BoardSortDirection {
        if self == Self::LastActivityAt {
            BoardSortDirection::Desc
        } else {
            BoardSortDirection::Asc
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSortKey {
    pub field: SessionSortField,
    pub direction: BoardSortDirection,
}

pub fn parse_session_sort(raw: &str) -> Vec<SessionSortKey> {
    let mut result = Vec::new();
    if let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(raw) {
        for item in items {
            let Ok(field) = serde_json::from_value::<SessionSortField>(item["field"].clone())
            else {
                continue;
            };
            if result.iter().any(|key: &SessionSortKey| key.field == field) {
                continue;
            }
            let direction = serde_json::from_value(item["direction"].clone())
                .unwrap_or_else(|_| field.default_direction());
            result.push(SessionSortKey { field, direction });
        }
    }
    result
}

pub struct SessionSortValues<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub project: &'a str,
    pub agent: &'a str,
    pub status: &'a str,
    pub last_activity_at: Option<i64>,
}

fn status_rank(status: &str) -> u8 {
    match status {
        "running" => 0,
        "idle" | "waiting" => 1,
        "completed" => 2,
        "stopped" => 3,
        _ => 4,
    }
}

pub fn compare_sessions(
    left: &SessionSortValues<'_>,
    right: &SessionSortValues<'_>,
    keys: &[SessionSortKey],
) -> Ordering {
    let fallback = SessionSortKey {
        field: SessionSortField::LastActivityAt,
        direction: BoardSortDirection::Desc,
    };
    let has_activity = keys.iter().any(|key| key.field == fallback.field);
    for key in keys.iter().chain((!has_activity).then_some(&fallback)) {
        let ordering = match key.field {
            SessionSortField::LastActivityAt => {
                match (left.last_activity_at, right.last_activity_at) {
                    (Some(a), Some(b)) => a.cmp(&b),
                    (None, Some(_)) => return Ordering::Greater,
                    (Some(_), None) => return Ordering::Less,
                    (None, None) => Ordering::Equal,
                }
            }
            SessionSortField::Title => left.title.cmp(right.title),
            SessionSortField::Project => left.project.cmp(right.project),
            SessionSortField::Agent => left.agent.cmp(right.agent),
            SessionSortField::Status => status_rank(left.status).cmp(&status_rank(right.status)),
        };
        if ordering != Ordering::Equal {
            return if key.direction == BoardSortDirection::Desc {
                ordering.reverse()
            } else {
                ordering
            };
        }
    }
    left.project
        .cmp(right.project)
        .then_with(|| left.title.cmp(right.title))
        .then_with(|| left.id.cmp(right.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_breaks_agent_ties_unless_explicitly_sorted_ascending() {
        let older = SessionSortValues {
            id: "older",
            title: "Alpha",
            project: "Project",
            agent: "Codex",
            status: "running",
            last_activity_at: Some(1),
        };
        let newer = SessionSortValues {
            id: "newer",
            title: "Zulu",
            last_activity_at: Some(2),
            ..older
        };
        let agent = SessionSortKey {
            field: SessionSortField::Agent,
            direction: BoardSortDirection::Asc,
        };
        let activity = SessionSortKey {
            field: SessionSortField::LastActivityAt,
            direction: BoardSortDirection::Asc,
        };

        assert_eq!(
            compare_sessions(&older, &newer, &[agent]),
            Ordering::Greater
        );
        assert_eq!(
            compare_sessions(&older, &newer, &[agent, activity]),
            Ordering::Less
        );
    }

    #[test]
    fn stale_and_duplicate_fields_do_not_discard_valid_later_criteria() {
        let keys = parse_session_sort(
            r#"[{"field":"old"},{"field":"lastActivityAt"},{"field":"lastActivityAt","direction":"asc"},{"field":"title","direction":"asc"}]"#,
        );
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].direction, BoardSortDirection::Desc);
        assert_eq!(keys[1].field, SessionSortField::Title);
    }
}
