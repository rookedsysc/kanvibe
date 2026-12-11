//! pane 채팅의 도구 묶음 머리줄과 도구 카드(Paseo 도구 묶음).
//! 가짜 서비스가 돌려준 대화로 채팅 화면을 열고, 머리줄을 마우스와 키보드로 펼치고 접은 결과를 QA 대상으로 본다.

mod task_detail_pane_chat_support;

use gpui_kit::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, gpui};
use kanvibe_app::qa::targets::{DescribedTarget, QaTargetRegistry, TargetQuery};
use kanvibe_app::views::task_detail::pane_chat::BodyBlock;
use serde_json::{Value, json};
use task_detail_pane_chat_support::*;

const SNAPSHOT: &str = "paneChat.getPaneChatSnapshot";
const RUN_LABEL: &str = "명령 2개 실행, 다른 도구 1개 사용";

fn tool(name: &str, status: &str, full_text: &str, activity: Value) -> Value {
    json!({ "role": "tool", "timestamp": null, "text": full_text, "fullText": full_text, "isTruncated": false,
        "toolName": name, "toolStatus": status, "toolActivity": activity })
}

fn transcript() -> Value {
    json!([
        message("user", "Run the checks"),
        tool(
            "exec_command",
            "completed",
            "ls\n\nfile-a",
            json!({ "kind": "shell", "subject": "ls", "commands": ["ls"], "outputStart": 4 })
        ),
        tool(
            "exec_command",
            "failed",
            "git status\n\nnot a repo",
            json!({ "kind": "shell", "subject": "git status", "commands": ["git status"], "outputStart": 12 })
        ),
        tool(
            "mcp__docs__search",
            "completed",
            "{}",
            json!({ "kind": "other", "subject": "mcp__docs__search" })
        ),
        message("assistant", "All done."),
    ])
}

fn open_transcript(cx: &mut TestAppContext) -> &mut VisualTestContext {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let mut value = snapshot("process-a");
    value["transcript"]["messages"] = transcript();
    let backend = FakeBackend::new();
    backend.respond(SNAPSHOT, value);
    let (view, cx) = open_view(cx, &backend, None, None);
    std::mem::forget(backend);
    let blocks = view.read_with(cx, |view, cx| view.body_blocks(cx));
    let run_labels: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            BodyBlock::ToolCallRun { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(run_labels, vec![RUN_LABEL]);
    redraw(cx);
    cx
}

/// QA 대상 표를 새로 채우며 그린다. 누른 뒤 펼침·접힘이 끝나도록 시계를 전환 시간보다 길게 앞당긴다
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

fn button(cx: &mut VisualTestContext, name: &str) -> Option<Bounds<Pixels>> {
    let query = TargetQuery::Described(DescribedTarget {
        role: Some("button".into()),
        name: Some(name.into()),
        exact: Some(true),
        ..DescribedTarget::default()
    });
    cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
    })
}

/// 포커스된 요소의 키보드 누름. 키를 눌렀다 떼야 누름으로 친다
fn press_key(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = gpui_kit::Keystroke::parse(key).unwrap();
    cx.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
}

fn run_header_name(is_open: bool) -> String {
    let toggle = translator().translate(if is_open {
        "aiSessions.collapseTool"
    } else {
        "aiSessions.expandTool"
    });
    format!("{RUN_LABEL} · {toggle}")
}

#[gpui::test]
fn tool_run_folds_into_one_header_that_mouse_and_keyboard_toggle(cx: &mut TestAppContext) {
    let cx = open_transcript(cx);
    let failed = translator().translate("aiSessions.toolStatus.failed");
    assert!(button(cx, "Shell ls").is_none());

    let header = button(cx, &run_header_name(false)).expect("folded run header");
    cx.simulate_click(header.center(), Modifiers::none());
    redraw(cx);
    assert!(button(cx, "Shell ls").is_some());
    assert!(button(cx, &format!("Shell git status {failed}")).is_some());
    assert!(button(cx, "mcp__docs__search mcp__docs__search").is_some());

    // 마우스로 누른 머리줄이 포커스를 받아, Enter로 다시 접힌다
    press_key(cx, "enter");
    redraw(cx);
    assert!(button(cx, &run_header_name(false)).is_some());
    assert!(button(cx, "Shell ls").is_none());

    press_key(cx, "space");
    redraw(cx);
    assert!(button(cx, &run_header_name(true)).is_some());
}

#[gpui::test]
fn shell_card_opens_to_the_command_and_its_output(cx: &mut TestAppContext) {
    let cx = open_transcript(cx);
    let header = button(cx, &run_header_name(false)).expect("folded run header");
    cx.simulate_click(header.center(), Modifiers::none());
    redraw(cx);
    let card = button(cx, "Shell ls").expect("shell card");
    cx.simulate_click(card.center(), Modifiers::none());
    redraw(cx);
    let query = TargetQuery::Described(DescribedTarget {
        role: Some("region".into()),
        name: Some("Shell".into()),
        text: Some("$ ls\n\nfile-a".into()),
        exact: Some(true),
        ..DescribedTarget::default()
    });
    let is_detail_shown = cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
            .is_some()
    });
    assert!(
        is_detail_shown,
        "shell card shows `$ command`, a blank line and the output"
    );
}
