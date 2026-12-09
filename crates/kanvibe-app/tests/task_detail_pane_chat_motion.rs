//! pane 채팅의 움직임이 있는 표시(시안 B3·G2·C1·D3). 진행 중 묶음이 펼쳐졌다가 끝나면 접히는지, 생각 줄이 접혀 있다가
//! 누르면 펼쳐지는지, 목록·대화를 받는 동안 스켈레톤이 기다리는 글을 접근성 이름으로 남기는지를 QA 대상으로 본다.
//! 전환이 끝난 화면을 보도록 다시 그릴 때마다 시계를 전환 시간보다 길게 앞당긴다.

mod task_detail_pane_chat_support;

use std::time::Duration;

use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext, gpui};
use kanvibe_app::qa::targets::{DescribedTarget, QaTargetRegistry, TargetQuery};
use kanvibe_app::views::task_detail::pane_chat::PaneChatView;
use serde_json::{Value, json};
use task_detail_pane_chat_support::*;

const SNAPSHOT: &str = "paneChat.getPaneChatSnapshot";
const SETTINGS: &str = "paneChat.getPaneChatModelSettings";
const SUGGEST: &str = "paneChat.getPaneChatSuggestions";
const DONE_RUN_LABEL: &str = "명령 2개 실행";

fn shell(command: &str) -> Value {
    json!({ "role": "tool", "timestamp": null, "text": command, "fullText": command, "isTruncated": false,
        "toolName": "exec_command", "toolStatus": "completed",
        "toolActivity": { "kind": "shell", "subject": command, "commands": [command] } })
}

/// `messages`는 서비스처럼 최신 메시지부터다
fn conversation(messages: Value, activity: &str) -> Value {
    let mut value = with(snapshot("pane-a"), "agentActivity", json!(activity));
    value["transcript"]["messages"] = messages;
    value
}

/// 두 도구가 끝났고 에이전트가 이어 일하는 중인 대화
fn live_run() -> Value {
    conversation(
        json!([
            shell("git status"),
            shell("ls"),
            message("user", "Check the repo")
        ]),
        "working",
    )
}

/// 같은 묶음 뒤에 생각이 붙어 묶음이 끝난 대화
fn finished_run() -> Value {
    conversation(
        json!([
            message("reasoning", "Next, read the config"),
            shell("git status"),
            shell("ls"),
            message("user", "Check the repo"),
        ]),
        "working",
    )
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    backend: &FakeBackend,
) -> (Entity<PaneChatView>, &'a mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_global(QaTargetRegistry::default()));
    let (view, cx) = open_view(cx, backend, None, None);
    redraw(cx);
    (view, cx)
}

/// QA 대상 표를 새로 채우며 그린다. 그리기 사이에 시계를 앞당겨 펼침·접힘·나타나기가 끝난 화면을 본다
fn redraw(cx: &mut VisualTestContext) {
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let window_id = window.window_handle().window_id();
        cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
        window.refresh();
    });
    settle(cx);
}

fn reload(
    view: &Entity<PaneChatView>,
    backend: &FakeBackend,
    cx: &mut VisualTestContext,
    value: Value,
) {
    backend.respond(SNAPSHOT, value);
    view.update_in(cx, |view, window, cx| view.refresh(window, cx));
    redraw(cx);
}

fn find(
    cx: &mut VisualTestContext,
    role: &str,
    name: &str,
) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    let query = TargetQuery::Described(DescribedTarget {
        role: Some(role.into()),
        name: Some(name.into()),
        exact: Some(true),
        ..DescribedTarget::default()
    });
    cx.update(|window, cx| {
        cx.global::<QaTargetRegistry>()
            .find(window.window_handle().window_id(), &query)
    })
}

fn header_name(label: &str, is_open: bool) -> String {
    let toggle = translator().translate(if is_open {
        "aiSessions.collapseTool"
    } else {
        "aiSessions.expandTool"
    });
    format!("{label} · {toggle}")
}

#[gpui::test]
fn a_live_run_lists_its_calls_and_folds_with_a_summary_once_it_ends(cx: &mut TestAppContext) {
    let backend = FakeBackend::new();
    backend.respond(SNAPSHOT, live_run());
    let (view, cx) = open(cx, &backend);

    // 누르지 않아도 행이 보이고, 머리줄은 최근 도구다
    assert!(find(cx, "button", &header_name("Shell git status", true)).is_some());
    assert!(find(cx, "button", "Shell ls").is_some());

    reload(&view, &backend, cx, finished_run());
    assert!(find(cx, "button", &header_name(DONE_RUN_LABEL, false)).is_some());
    assert!(find(cx, "button", "Shell ls").is_none());
}

#[gpui::test]
fn a_run_the_user_reopened_stays_open_after_it_ends(cx: &mut TestAppContext) {
    let backend = FakeBackend::new();
    backend.respond(SNAPSHOT, live_run());
    let (view, cx) = open(cx, &backend);

    let live_header = header_name("Shell git status", true);
    let header = find(cx, "button", &live_header).expect("live run header");
    cx.simulate_click(header.center(), Modifiers::none());
    redraw(cx);
    let header =
        find(cx, "button", &header_name("Shell git status", false)).expect("closed live run");
    cx.simulate_click(header.center(), Modifiers::none());
    redraw(cx);

    reload(&view, &backend, cx, finished_run());
    assert!(find(cx, "button", &header_name(DONE_RUN_LABEL, true)).is_some());
    assert!(find(cx, "button", "Shell ls").is_some());
}

#[gpui::test]
fn a_thought_between_runs_stays_a_folded_line_that_opens_on_click(cx: &mut TestAppContext) {
    let backend = FakeBackend::new();
    backend.respond(
        SNAPSHOT,
        conversation(
            json!([
                message("assistant", "Done"),
                shell("pwd"),
                shell("ls"),
                message("reasoning", "Read the config first\nthen the tests"),
                message("user", "Check the repo"),
            ]),
            "idle",
        ),
    );
    let (_view, cx) = open(cx, &backend);
    let thought = translator().translate("aiSessions.toolCallGroup.thought");
    let label = format!("{thought} · Read the config first");

    let line = find(cx, "button", &header_name(&label, false)).expect("folded thought line");
    cx.simulate_click(line.center(), Modifiers::none());
    redraw(cx);
    assert!(find(cx, "button", &header_name(&label, true)).is_some());
}

#[gpui::test]
fn pickers_show_a_skeleton_named_after_the_wait_while_their_list_loads(cx: &mut TestAppContext) {
    let backend = FakeBackend::new();
    let mut value = with(snapshot("pane-a"), "composer", composer_capabilities());
    value["modelPicker"] = json!({ "supported": true, "mode": "native-cli", "supportsApi": true });
    backend.respond(SNAPSHOT, value);
    let settings = backend.hold(SETTINGS);
    let _suggestions = backend.hold(SUGGEST);
    let (view, cx) = open(cx, &backend);

    view.update_in(cx, |view, window, cx| view.open_model_picker(window, cx));
    redraw(cx);
    let model_loading = translator().translate("paneChat.loading");
    assert!(find(cx, "status", &model_loading).is_some());
    let _ = settings.send(Ok(json!({ "model": "a", "effort": null, "isFast": false,
        "models": [{ "id": "a", "label": "Alpha", "supportsFast": false, "effortLevels": [] }] })));
    redraw(cx);
    assert!(find(cx, "status", &model_loading).is_none());
    view.update_in(cx, |view, window, cx| {
        view.close_model_picker(false, window, cx)
    });

    view.update_in(cx, |view, window, cx| {
        view.set_composer_text("$", 1, window, cx)
    });
    redraw(cx);
    let skill_loading = translator().translate("paneChat.loadingSuggestions");
    assert!(find(cx, "status", &skill_loading).is_some());
}

#[gpui::test]
fn the_first_conversation_load_shows_a_conversation_skeleton(cx: &mut TestAppContext) {
    let backend = FakeBackend::new();
    let first = backend.hold(SNAPSHOT);
    let (_view, cx) = open(cx, &backend);
    let loading = translator().translate("paneChat.loading");
    assert!(find(cx, "status", &loading).is_some());

    let _ = first.send(Ok(snapshot("pane-a")));
    redraw(cx);
    assert!(find(cx, "status", &loading).is_none());
}
