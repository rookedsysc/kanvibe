//! Claude 할 일 도구 호출을 대화 순서대로 쌓아, 호출마다 그 시점의 목록을 만든다.
//! 2.1 이후의 `TaskCreate`·`TaskUpdate`는 한 번에 한 항목만 바꾸고 id는 결과 줄에서야 알 수 있어, 목록을 기억해야 그릴 수 있다.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::events::{message_content, string_field};
use crate::types::{TodoItem, TodoStatus};

/// `TaskCreate` 결과 글 "Task #3 created successfully: …"
static CREATED_TASK_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Task #(\S+) created").expect("할 일 생성 결과 패턴"));

struct TrackedTodo {
    /// 결과 줄을 읽은 뒤에야 안다
    task_id: Option<String>,
    created_by_call: Option<String>,
    item: TodoItem,
}

/// 한 대화의 할 일 목록
#[derive(Default)]
pub(super) struct ClaudeTodoTracker {
    todos: Vec<TrackedTodo>,
    /// 반영한 호출. 같은 호출을 두 번 읽어도 목록이 두 번 바뀌지 않게 한다
    applied_call_ids: HashSet<String>,
}

impl ClaudeTodoTracker {
    /// 할 일 도구 호출 하나를 반영하고 반영한 뒤의 목록을 돌려준다. 할 일 도구가 아니면 `None`이다
    pub(super) fn apply_tool_use(&mut self, part: &Value) -> Option<Vec<TodoItem>> {
        let tool_name = string_field(part, "name")?;
        let input = part.get("input").unwrap_or(&Value::Null);
        let call_id = string_field(part, "id").map(str::to_string);
        let is_new_call = call_id
            .clone()
            .is_none_or(|id| self.applied_call_ids.insert(id));
        match tool_name {
            "TaskCreate" if is_new_call => self.create(call_id, input),
            "TaskUpdate" if is_new_call => self.update(input),
            "TodoWrite" if is_new_call => self.replace(input),
            "TaskCreate" | "TaskUpdate" | "TodoWrite" => {}
            _ => return None,
        }
        Some(self.items())
    }

    /// 결과 줄에서 `TaskCreate`가 받은 id를 그 호출이 만든 항목에 붙인다
    pub(super) fn record_tool_results(&mut self, event: &Value) {
        let Some(parts) = message_content(event).as_array() else {
            return;
        };
        let reported_id = event
            .pointer("/toolUseResult/task/id")
            .and_then(Value::as_str);
        for part in parts.iter().filter(|part| part["type"] == "tool_result") {
            let Some(call_id) = string_field(part, "tool_use_id") else {
                continue;
            };
            let result_text = crate::message_text::extract_plain_text(&part["content"]);
            let task_id = CREATED_TASK_PATTERN
                .captures(&result_text)
                .map(|captures| captures[1].to_string())
                .or_else(|| {
                    (parts.len() == 1)
                        .then(|| reported_id.map(str::to_string))
                        .flatten()
                });
            let created = self
                .todos
                .iter_mut()
                .find(|todo| todo.created_by_call.as_deref() == Some(call_id));
            if let (Some(todo), Some(task_id)) = (created, task_id) {
                todo.task_id = Some(task_id);
            }
        }
    }

    fn items(&self) -> Vec<TodoItem> {
        self.todos.iter().map(|todo| todo.item.clone()).collect()
    }

    fn create(&mut self, call_id: Option<String>, input: &Value) {
        let Some(subject) = string_field(input, "subject").filter(|text| !text.is_empty()) else {
            return;
        };
        self.todos.push(TrackedTodo {
            task_id: None,
            created_by_call: call_id,
            item: TodoItem {
                text: subject.to_string(),
                status: TodoStatus::Pending,
                active_text: non_empty(input, "activeForm"),
            },
        });
    }

    /// 모르는 id를 가리키는 호출은 목록을 바꾸지 않는다. `deleted`는 항목을 뺀다
    fn update(&mut self, input: &Value) {
        let Some(task_id) = string_field(input, "taskId") else {
            return;
        };
        let Some(position) = self
            .todos
            .iter()
            .position(|todo| todo.task_id.as_deref() == Some(task_id))
        else {
            return;
        };
        let requested_status = string_field(input, "status");
        if requested_status == Some("deleted") {
            self.todos.remove(position);
            return;
        }
        let item = &mut self.todos[position].item;
        if let Some(status) = requested_status.and_then(parse_status) {
            item.status = status;
        }
        if let Some(subject) = non_empty(input, "subject") {
            item.text = subject;
        }
        if let Some(active_text) = non_empty(input, "activeForm") {
            item.active_text = Some(active_text);
        }
    }

    /// `TodoWrite`는 매번 목록 전체를 보낸다
    fn replace(&mut self, input: &Value) {
        let Some(todos) = input.get("todos").and_then(Value::as_array) else {
            return;
        };
        self.todos = todos
            .iter()
            .filter_map(|todo| {
                Some(TrackedTodo {
                    task_id: None,
                    created_by_call: None,
                    item: TodoItem {
                        text: non_empty(todo, "content")?,
                        status: string_field(todo, "status")
                            .and_then(parse_status)
                            .unwrap_or(TodoStatus::Pending),
                        active_text: non_empty(todo, "activeForm"),
                    },
                })
            })
            .collect();
    }
}

fn parse_status(status: &str) -> Option<TodoStatus> {
    match status {
        "pending" => Some(TodoStatus::Pending),
        "in_progress" => Some(TodoStatus::InProgress),
        "completed" => Some(TodoStatus::Completed),
        _ => None,
    }
}

fn non_empty(value: &Value, key: &str) -> Option<String> {
    string_field(value, key)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}
