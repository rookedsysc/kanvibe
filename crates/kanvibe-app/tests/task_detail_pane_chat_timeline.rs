//! pane 채팅의 타임라인 줄(할 일·압축·알림·중단·계획·하위 에이전트).
//! 가짜 서비스가 돌려준 대화로 채팅 화면을 열고, 화면에 붙은 QA 대상으로 줄의 모양과 누른 결과를 본다.

mod task_detail_pane_chat_support;

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext, gpui,
};
use kanvibe_app::qa::targets::{DescribedTarget, QaTargetRegistry, TargetQuery};
use kanvibe_app::views::task_detail::pane_chat::PaneChatView;
use serde_json::{Value, json};
use task_detail_pane_chat_support::*;

const SNAPSHOT: &str = "paneChat.getPaneChatSnapshot";
const SEND: &str = "paneChat.sendPaneChatPrompt";
const SUB_AGENT_MESSAGES: &str = "paneChat.getPaneChatSubAgentMessages";
const HIDDEN_INSTRUCTION: &str = "SYSTEM INSTRUCTION TEXT";

fn timeline(key: &str) -> String {
    translator().translate(&format!("aiSessions.timeline.{key}"))
}

fn timeline_with(key: &str, values: &[(&str, &str)]) -> String {
    translator().translate_with(&format!("aiSessions.timeline.{key}"), values)
}

/// 도구 줄. 화면은 시각이 없는 줄을 역할·글로 가려 내므로 호출마다 다른 글을 준다
fn tool(name: &str, status: &str, activity: Value) -> Value {
    let text = format!("{name} {status} {activity}");
    json!({ "role": "tool", "timestamp": null, "text": text, "fullText": text, "isTruncated": false,
        "toolName": name, "toolStatus": status, "toolActivity": activity })
}

fn todo_call(items: Value) -> Value {
    tool(
        "TaskCreate",
        "completed",
        json!({ "kind": "todo", "detail": { "type": "todo", "items": items } }),
    )
}

fn notice(text: &str, notice: Value) -> Value {
    json!({ "role": "system", "timestamp": null, "text": text, "fullText": text, "isTruncated": false,
        "notice": notice })
}

fn items(statuses: [&str; 3]) -> Value {
    let names = ["write", "test", "document"];
    Value::Array(
        names
            .iter()
            .zip(statuses)
            .map(|(name, status)| json!({ "text": name, "status": status }))
            .collect(),
    )
}

/// 오래된 것부터 쓴 대화를 스냅샷 순서(최신순)로 바꿔 채팅 화면을 연다
fn open_chronological(
    cx: &mut TestAppContext,
    chronological: Vec<Value>,
) -> (FakeBackend, Entity<PaneChatView>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let mut value = snapshot("process-a");
    value["provider"] = json!("claude");
    value["transcript"]["messages"] = Value::Array(chronological.into_iter().rev().collect());
    let backend = FakeBackend::new();
    backend.respond(SNAPSHOT, value);
    backend.respond(SEND, Value::Null);
    let (view, cx) = open_view(cx, &backend, None, None);
    redraw(cx);
    (backend, view, cx)
}

fn redraw(cx: &mut VisualTestContext) {
    settle(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let window_id = window.window_handle().window_id();
        cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
        window.refresh();
    });
    settle(cx);
}

fn target(
    cx: &mut VisualTestContext,
    role: &str,
    name: &str,
    text: Option<&str>,
) -> Option<Bounds<Pixels>> {
    let query = TargetQuery::Described(DescribedTarget {
        role: Some(role.into()),
        name: Some(name.into()),
        text: text.map(Into::into),
        exact: Some(true),
        ..DescribedTarget::default()
    });
    cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
    })
}

fn has_text(cx: &mut VisualTestContext, text: &str) -> bool {
    let query = TargetQuery::Described(DescribedTarget {
        text: Some(text.into()),
        exact: Some(false),
        ..DescribedTarget::default()
    });
    cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
            .is_some()
    })
}

fn click(cx: &mut VisualTestContext, bounds: Bounds<Pixels>) {
    cx.simulate_click(bounds.center(), Modifiers::none());
    redraw(cx);
}

fn todo_title(done: usize, total: usize) -> String {
    timeline_with(
        "todoTitle",
        &[("done", &done.to_string()), ("total", &total.to_string())],
    )
}

fn expand_label() -> String {
    translator().translate("aiSessions.expandTool")
}

#[gpui::test]
fn todo_lists_show_once_in_full_and_then_as_change_lines_that_open_to_the_list(
    cx: &mut TestAppContext,
) {
    let (_backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("user", "작업해"),
            todo_call(json!([{ "text": "write", "status": "pending" }])),
            todo_call(
                json!([{ "text": "write", "status": "pending" }, { "text": "test", "status": "pending" }]),
            ),
            todo_call(items(["pending", "pending", "pending"])),
            tool(
                "Bash",
                "completed",
                json!({ "kind": "shell", "subject": "make", "commands": ["make"] }),
            ),
            todo_call(items(["completed", "inProgress", "pending"])),
            message("assistant", "진행 중입니다."),
        ],
    );

    let full_list = target(
        cx,
        "region",
        &todo_title(0, 3),
        Some("write\ntest\ndocument"),
    );
    let change = [
        timeline_with("todoCompleted", &[("text", "write")]),
        timeline_with("todoStarted", &[("text", "test")]),
        todo_title(1, 3),
    ]
    .join(" · ");
    let change_line = target(
        cx,
        "button",
        &format!("{change} · {}", expand_label()),
        None,
    );
    let opened_list_before = target(cx, "region", &todo_title(1, 3), None);

    assert!(
        full_list.is_some(),
        "the first list is a full card, and three adjacent calls merge into one"
    );
    assert!(
        opened_list_before.is_none(),
        "a later update is one folded line"
    );
    click(cx, change_line.expect("todo change line"));
    assert!(
        target(
            cx,
            "region",
            &todo_title(1, 3),
            Some("write\ntest\ndocument")
        )
        .is_some()
    );
}

#[gpui::test]
fn compaction_notices_and_interruptions_show_while_system_instructions_stay_hidden(
    cx: &mut TestAppContext,
) {
    let (_backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("system", HIDDEN_INSTRUCTION),
            message("user", "작업해"),
            notice(
                "Conversation compacted",
                json!({ "type": "compaction", "trigger": "auto", "preTokens": 302586, "postTokens": 34542 }),
            ),
            notice(
                "Fast mode is on",
                json!({ "type": "message", "level": "info" }),
            ),
            notice(
                "Fell back to Sonnet",
                json!({ "type": "message", "level": "warning" }),
            ),
            notice(
                "[Request interrupted by user]",
                json!({ "type": "interrupted" }),
            ),
            message("assistant", "다시 시작합니다."),
        ],
    );
    let compaction = timeline_with(
        "compactionTokens",
        &[
            ("label", &timeline("compactionAuto")),
            ("before", "303k"),
            ("after", "35k"),
        ],
    );
    let info = format!("{}: Fast mode is on", timeline("noticeLevel.info"));
    let warning = format!("{}: Fell back to Sonnet", timeline("noticeLevel.warning"));

    assert!(target(cx, "separator", &compaction, None).is_some());
    assert!(target(cx, "note", &info, None).is_some());
    assert!(target(cx, "note", &warning, None).is_some());
    assert!(target(cx, "note", &timeline("interrupted"), None).is_some());
    assert!(!has_text(cx, HIDDEN_INSTRUCTION));
}

#[gpui::test]
fn retry_appears_only_under_a_final_error_and_fills_the_composer_without_sending(
    cx: &mut TestAppContext,
) {
    let error = json!({ "type": "message", "level": "error" });
    let (backend, view, cx) = open_chronological(
        cx,
        vec![
            message("user", "처음 요청"),
            notice("API Error: 500", error.clone()),
            message("user", "두 번째 요청"),
            notice("API Error: 529 overloaded", error),
        ],
    );
    let level = timeline("noticeLevel.error");
    let first_error =
        target(cx, "note", &format!("{level}: API Error: 500"), None).expect("first error");
    let last_error = target(
        cx,
        "note",
        &format!("{level}: API Error: 529 overloaded"),
        None,
    )
    .expect("last error");
    let retry = target(cx, "button", &timeline("retry"), None).expect("retry button");

    assert!(retry.origin.y > first_error.origin.y && retry.origin.y >= last_error.origin.y);
    click(cx, retry);
    assert_eq!(
        view.read_with(cx, |view, _| view.draft_text()),
        "두 번째 요청"
    );
    assert_eq!(backend.call_count(SEND), 0, "retry only fills the composer");
}

#[gpui::test]
fn no_retry_when_the_conversation_moved_on_after_an_error(cx: &mut TestAppContext) {
    let (_backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("user", "요청"),
            notice(
                "API Error: 500",
                json!({ "type": "message", "level": "error" }),
            ),
            message("assistant", "다시 해 보니 됐습니다."),
        ],
    );
    assert!(target(cx, "button", &timeline("retry"), None).is_none());
}

fn plan_call(status: &str) -> Value {
    tool(
        "ExitPlanMode",
        status,
        json!({ "kind": "plan", "detail": { "type": "plan", "plan": "# 계획\n\n- 고친다" } }),
    )
}

#[gpui::test]
fn a_waiting_plan_stays_open_and_a_finished_plan_folds(cx: &mut TestAppContext) {
    let (_backend, _view, cx) =
        open_chronological(cx, vec![message("user", "계획 세워"), plan_call("running")]);
    let waiting = format!("{} · {}", timeline("plan"), timeline("planWaiting"));
    assert!(target(cx, "button", &waiting, None).is_some());
    assert!(target(cx, "region", &timeline("plan"), Some("# 계획\n\n- 고친다")).is_some());
}

#[gpui::test]
fn a_finished_plan_folds_until_opened(cx: &mut TestAppContext) {
    let (_backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("user", "계획 세워"),
            plan_call("completed"),
            message("assistant", "시작합니다."),
        ],
    );
    assert!(target(cx, "region", &timeline("plan"), None).is_none());
    let header = target(cx, "button", &timeline("plan"), None).expect("plan header");
    click(cx, header);
    assert!(target(cx, "region", &timeline("plan"), Some("# 계획\n\n- 고친다")).is_some());
}

fn agent_call(status: &str, summary: Value) -> Value {
    tool(
        "Agent",
        status,
        json!({ "kind": "subAgent", "subject": "코드 조사", "detail": { "type": "subAgent",
            "description": "코드 조사", "agentType": "Explore", "linkKey": "toolu_1", "summary": summary } }),
    )
}

#[gpui::test]
fn a_running_sub_agent_shows_its_last_tool_and_a_finished_one_opens_to_its_answer(
    cx: &mut TestAppContext,
) {
    let (_backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("user", "조사해"),
            agent_call(
                "completed",
                json!({ "toolCount": 4, "lastAnswer": "main.rs에 있습니다.", "isFinished": true }),
            ),
            agent_call(
                "running",
                json!({ "toolCount": 2, "lastTool": "Grep fn main", "isFinished": false }),
            ),
        ],
    );
    let tools = |count: &str| timeline_with("subAgentTools", &[("count", count)]);
    let running = [
        "코드 조사",
        &timeline("subAgentRunning"),
        &tools("2"),
        "Grep fn main",
    ]
    .join(" · ");
    let finished = ["코드 조사", &timeline("subAgentFinished"), &tools("4")].join(" · ");

    assert!(target(cx, "button", &running, None).is_some());
    assert!(target(cx, "region", "코드 조사", Some("main.rs에 있습니다.")).is_none());
    let header = target(cx, "button", &finished, None).expect("finished sub-agent header");
    click(cx, header);
    assert!(target(cx, "region", "코드 조사", Some("main.rs에 있습니다.")).is_some());
    assert!(target(cx, "button", &timeline("openSubAgent"), None).is_some());
}

#[gpui::test]
fn the_sub_agent_sheet_shows_its_conversation_closes_on_escape_and_returns_focus(
    cx: &mut TestAppContext,
) {
    let (backend, _view, cx) = open_chronological(
        cx,
        vec![
            message("user", "조사해"),
            agent_call(
                "completed",
                json!({ "toolCount": 1, "lastAnswer": "main.rs에 있습니다.", "isFinished": true }),
            ),
        ],
    );
    backend.respond(
        SUB_AGENT_MESSAGES,
        json!([
            { "role": "assistant", "timestamp": null, "text": "main.rs에 있습니다.", "fullText": "main.rs에 있습니다.", "isTruncated": false },
            { "role": "user", "timestamp": null, "text": "main 함수를 찾아", "fullText": "main 함수를 찾아", "isTruncated": false },
        ]),
    );
    let open = target(cx, "button", &timeline("openSubAgent"), None).expect("open button");
    cx.simulate_mouse_down(open.center(), MouseButton::Left, Modifiers::none());
    let pressed_button = cx
        .update(|window, cx| window.focused(cx))
        .expect("the pressed button takes focus");
    cx.simulate_mouse_up(open.center(), MouseButton::Left, Modifiers::none());
    redraw(cx);

    assert_eq!(
        backend.calls(SUB_AGENT_MESSAGES),
        vec![vec![json!("task-1"), json!("process-a"), json!("toolu_1")]]
    );
    assert!(target(cx, "dialog", "코드 조사", None).is_some());
    assert!(has_text(cx, "main 함수를 찾아"));
    assert!(
        !cx.update(|window, _| pressed_button.is_focused(window)),
        "the sheet holds focus while open"
    );
    cx.simulate_keystrokes("escape");
    redraw(cx);
    assert!(target(cx, "dialog", "코드 조사", None).is_none());
    assert!(
        cx.update(|window, _| pressed_button.is_focused(window)),
        "closing returns focus to the pressed button"
    );
}
