//! 공용 터미널 뷰(TS `Terminal`)를 헤드리스 GPUI로 띄워, PTY로 나간 요청과 화면에 보이는 상태로 TS 동작을 확인한다.
//! 입출력은 기록용 전송 길로 받고, 응답 지연·전송 실패는 TS 채널 이름의 QA 고장 주입으로 건다.

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::gpui;
use gpui_kit::{
    Bounds, ClipboardItem, Entity, EntityInputHandler, Focusable, Image, ImageFormat, Modifiers,
    MouseButton, ParentElement, Pixels, TestAppContext, VisualTestContext, WeakEntity,
};
use kanvibe_app::components::terminal_view::window::ViewTerminalWindow;
use kanvibe_app::components::terminal_view::{
    ImagePasteOutcome, TerminalPane, TerminalPaneEvent, TerminalTarget, TerminalTransport,
};
use kanvibe_app::qa::faults::{FaultMode, ServiceFault};
use kanvibe_app::qa::options::{DEFAULT_WINDOW_SIZE, LaunchOptions, QaOptions};
use kanvibe_app::qa::targets::{DescribedTarget, QaTargetRegistry, TargetQuery};
use kanvibe_app::services::AppServices;
use kanvibe_domain::i18n::{Locale, Translator};
use kanvibe_domain::terminal_tabs::HERDR_SERVER_REPLACED_CLOSE_REASON;
use kanvibe_terminal::terminal_bridge::{TerminalBridgeError, TerminalOpenResult, TerminalWindow};

const CONNECTING: &str = "터미널에 연결하고 있습니다…";
const RECONNECTING: &str = "SSH 연결을 복구하고 있습니다. 잠시만 기다려 주세요…";
const RECONNECT_PAUSED: &str = "자동 재연결이 일시 중지되었습니다. 다시 시도해 주세요.";
const RETRY: &str = "다시 연결";

/// TS `window.kanvibeDesktop` 목 자리. 열기 응답은 차례로 꺼내고, 비면 성공이다
#[derive(Default)]
struct RecordingTransport {
    open_results: Mutex<VecDeque<TerminalOpenResult>>,
    opens: Mutex<Vec<(String, Option<String>)>>,
    writes: Mutex<Vec<String>>,
    resizes: Mutex<Vec<(u16, u16)>>,
    closes: Mutex<Vec<(String, Option<String>)>>,
    paste_outcomes: Mutex<VecDeque<ImagePasteOutcome>>,
    paste_paths: Mutex<HashMap<String, String>>,
    pastes: Mutex<Vec<String>>,
    windows: Mutex<Vec<Arc<ViewTerminalWindow>>>,
}

impl RecordingTransport {
    fn with_open_results(results: Vec<TerminalOpenResult>) -> Arc<Self> {
        let transport = Self::default();
        *transport.open_results.lock().unwrap() = results.into();
        Arc::new(transport)
    }

    fn open_count(&self) -> usize {
        self.opens.lock().unwrap().len()
    }

    fn writes(&self) -> Vec<String> {
        self.writes.lock().unwrap().clone()
    }

    fn pastes(&self) -> Vec<String> {
        self.pastes.lock().unwrap().clone()
    }

    fn close_count(&self) -> usize {
        self.closes.lock().unwrap().len()
    }
}

impl TerminalTransport for RecordingTransport {
    fn open(
        &self,
        window: Arc<ViewTerminalWindow>,
        target: &TerminalTarget,
        _columns: u16,
        _rows: u16,
    ) -> TerminalOpenResult {
        self.windows.lock().unwrap().push(window);
        self.opens
            .lock()
            .unwrap()
            .push((target.task_id.clone(), target.tab_id.clone()));
        self.open_results
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(()))
    }

    fn write(&self, _window_id: u64, _target: &TerminalTarget, data: &str) {
        self.writes.lock().unwrap().push(data.to_string());
    }

    fn resize(&self, _window_id: u64, _target: &TerminalTarget, columns: u16, rows: u16) {
        self.resizes.lock().unwrap().push((columns, rows));
    }

    fn close(&self, _window_id: u64, target: &TerminalTarget) {
        self.closes
            .lock()
            .unwrap()
            .push((target.task_id.clone(), target.tab_id.clone()));
    }

    fn paste_image(&self, _task_id: &str, image_data_url: &str) -> ImagePasteOutcome {
        self.pastes.lock().unwrap().push(image_data_url.to_string());
        if let Some(outcome) = self.paste_outcomes.lock().unwrap().pop_front() {
            return outcome;
        }
        let path = self
            .paste_paths
            .lock()
            .unwrap()
            .get(image_data_url)
            .cloned();
        ImagePasteOutcome::Pasted(path.unwrap_or_else(|| "/tmp/kanvibe-paste.png".into()))
    }
}

fn cooldown(message: &str, wait_ms: u32) -> TerminalOpenResult {
    Err(TerminalBridgeError {
        message: message.into(),
        retry_after_ms: NonZeroU32::new(wait_ms),
    })
}

fn init_app(cx: &mut TestAppContext, data_dir: PathBuf) {
    let launch = LaunchOptions {
        data_dir: Some(data_dir),
        initial_route: "/ko".into(),
        window_size: DEFAULT_WINDOW_SIZE,
        qa: Some(QaOptions {
            fixture_root: None,
            fixed_now_ms: 1_768_445_820_000,
            network_responses_path: None,
            faults_path: None,
            control_socket_path: None,
            platform_override: None,
            loading_holds: Default::default(),
        }),
    };
    cx.update(|cx| {
        kanvibe_app::init_app(&launch, cx).expect("app init");
        if !cx.has_global::<QaTargetRegistry>() {
            cx.set_global(QaTargetRegistry::default());
        }
    });
}

fn add_fault(cx: &mut TestAppContext, fault: ServiceFault) {
    cx.update(|cx| {
        cx.global::<AppServices>()
            .faults()
            .expect("qa faults")
            .add(fault)
    });
}

fn fault(target: &str, mode: FaultMode, ms: Option<u64>) -> ServiceFault {
    ServiceFault {
        target: target.into(),
        mode,
        message: None,
        ms,
        value: None,
        after_calls: None,
        argument_match: None,
    }
}

struct Pane {
    view: WeakEntity<TerminalPane>,
    cx: VisualTestContext,
}

fn target(task_id: &str, tab_id: Option<&str>, is_remote: bool) -> TerminalTarget {
    TerminalTarget {
        task_id: task_id.into(),
        tab_id: tab_id.map(str::to_string),
        is_remote,
    }
}

/// 창에 터미널 하나를 띄운다. 뷰는 창만 쥐므로 창을 닫으면 뷰도 사라진다(언마운트)
fn open_pane(
    cx: &mut TestAppContext,
    target: TerminalTarget,
    transport: &Arc<RecordingTransport>,
) -> Pane {
    let transport: Arc<dyn TerminalTransport> = transport.clone();
    let translator = Translator::new(Locale::Ko, "taskDetail");
    let (view, visual) = cx.add_window_view(|_, cx| {
        TerminalPane::with_transport(target, translator, Some(transport), cx)
    });
    let mut pane = Pane {
        view: view.downgrade(),
        cx: visual.clone(),
    };
    drop(view);
    pane.draw();
    pane
}

impl Pane {
    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            let window_id = window.window_handle().window_id();
            cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
            window.refresh();
        });
        self.cx.run_until_parked();
    }

    fn advance(&mut self, duration: Duration) {
        self.cx.executor().advance_clock(duration);
        self.draw();
    }

    fn entity(&self) -> Entity<TerminalPane> {
        self.view.upgrade().expect("pane is alive")
    }

    fn find(&mut self, query: TargetQuery) -> Option<Bounds<Pixels>> {
        self.cx.update(|window, cx| {
            cx.global::<QaTargetRegistry>()
                .find(window.window_handle().window_id(), &query)
        })
    }

    fn has_role_text(&mut self, role: &str, text: &str) -> bool {
        self.find(TargetQuery::Described(DescribedTarget {
            role: Some(role.into()),
            name: Some(text.into()),
            exact: Some(false),
            ..DescribedTarget::default()
        }))
        .is_some()
    }

    fn has_status(&mut self) -> bool {
        self.find(TargetQuery::Described(DescribedTarget {
            role: Some("status".into()),
            ..DescribedTarget::default()
        }))
        .is_some()
    }

    fn has_alert(&mut self) -> bool {
        self.find(TargetQuery::Described(DescribedTarget {
            role: Some("alert".into()),
            ..DescribedTarget::default()
        }))
        .is_some()
    }

    fn click_button(&mut self, name: &str) {
        let bounds = self
            .find(TargetQuery::Described(DescribedTarget {
                role: Some("button".into()),
                name: Some(name.into()),
                exact: Some(true),
                ..DescribedTarget::default()
            }))
            .unwrap_or_else(|| panic!("button {name} not found"));
        self.cx
            .simulate_click(bounds.center(), Modifiers::default());
        self.draw();
    }

    fn focus(&mut self) {
        let pane = self.entity();
        self.cx.update(|window, cx| {
            let handle = pane.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        });
        self.draw();
    }

    fn keys(&mut self, keystrokes: &str) {
        self.focus();
        self.cx.simulate_keystrokes(keystrokes);
        self.draw();
    }

    fn middle_click(&mut self) {
        let center = self.cx.update(|window, _| {
            let size = window.viewport_size();
            gpui_kit::point(size.width / 2.0, size.height / 2.0)
        });
        self.cx
            .simulate_mouse_down(center, MouseButton::Middle, Modifiers::default());
        self.cx
            .simulate_mouse_up(center, MouseButton::Middle, Modifiers::default());
        self.draw();
    }

    fn close_window(&mut self) {
        self.cx.update(|window, _| window.remove_window());
        self.cx.run_until_parked();
    }
}

fn copy_image(cx: &mut TestAppContext, bytes: &[u8]) {
    let image = Image::from_bytes(ImageFormat::Png, bytes.to_vec());
    cx.write_to_clipboard(ClipboardItem::new_image(&image));
}

fn copy_text(cx: &mut TestAppContext, text: &str) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
}

fn data_url(bytes: &[u8]) -> String {
    let encoded: String = {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut text = String::new();
        for chunk in bytes.chunks(3) {
            let value = chunk.iter().enumerate().fold(0u32, |value, (index, byte)| {
                value | u32::from(*byte) << (16 - 8 * index)
            });
            for index in 0..4 {
                if index <= chunk.len() {
                    text.push(char::from(
                        ALPHABET[((value >> (18 - 6 * index)) & 0x3f) as usize],
                    ));
                } else {
                    text.push('=');
                }
            }
        }
        text
    };
    format!("data:image/png;base64,{encoded}")
}

// ───────────── 연결 ─────────────

#[gpui::test]
fn shows_a_connecting_status_until_the_open_answer_arrives(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    add_fault(
        cx,
        fault("kanvibe:terminal-open", FaultMode::Delay, Some(1_000)),
    );
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("loading", None, false), &transport);
    assert!(pane.has_role_text("status", CONNECTING));
    pane.advance(Duration::from_millis(1_000));
    assert!(!pane.has_status());
    assert_eq!(transport.open_count(), 1);
}

#[gpui::test]
fn cooldown_shows_reconnecting_and_opens_once_more_after_the_wait(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = RecordingTransport::with_open_results(vec![cooldown("SSH cooldown", 1_200)]);
    let mut pane = open_pane(cx, target("cooldown", None, false), &transport);
    assert!(pane.has_role_text("status", RECONNECTING));
    assert!(!pane.has_alert());
    pane.advance(Duration::from_millis(1_199));
    assert_eq!(transport.open_count(), 1);
    pane.advance(Duration::from_millis(1));
    assert_eq!(transport.open_count(), 2);
    assert!(!pane.has_status());
}

#[gpui::test]
fn a_failed_reconnect_stops_and_offers_a_manual_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = RecordingTransport::with_open_results(vec![
        cooldown("SSH cooldown", 1),
        cooldown("SSH cooldown", 1),
    ]);
    let mut pane = open_pane(cx, target("exhausted", None, false), &transport);
    pane.advance(Duration::from_millis(5));
    assert!(pane.has_role_text("alert", "SSH cooldown"));
    assert_eq!(transport.open_count(), 2);
    assert!(!pane.has_status());
    pane.click_button(RETRY);
    assert_eq!(transport.open_count(), 3);
    assert!(!pane.has_alert());
    assert_eq!(transport.close_count(), 1);
}

#[gpui::test]
fn a_real_error_is_shown_at_once_without_an_automatic_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport =
        RecordingTransport::with_open_results(vec![Err(TerminalBridgeError::new("tmux missing"))]);
    let mut pane = open_pane(cx, target("permanent", None, false), &transport);
    pane.advance(Duration::from_secs(5));
    assert!(pane.has_role_text("alert", "tmux missing"));
    assert_eq!(transport.open_count(), 1);
}

#[gpui::test]
fn closing_during_the_cooldown_cancels_the_retry_and_cleans_up_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = RecordingTransport::with_open_results(vec![cooldown("SSH cooldown", 1_000)]);
    let mut pane = open_pane(cx, target("cancel", None, false), &transport);
    pane.close_window();
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(pane.view.upgrade().is_none());
    assert_eq!(transport.open_count(), 1);
    assert_eq!(transport.close_count(), 1);
}

#[gpui::test]
fn hiding_a_tab_pauses_the_retry_and_showing_it_offers_a_manual_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = RecordingTransport::with_open_results(vec![cooldown("SSH cooldown", 1_000)]);
    let mut pane = open_pane(cx, target("hidden", Some("tab-1"), false), &transport);
    let entity = pane.entity();
    pane.cx
        .update(|_, cx| entity.update(cx, |pane, cx| pane.set_hidden(true, cx)));
    pane.advance(Duration::from_secs(2));
    assert_eq!(transport.open_count(), 1);
    assert!(!pane.has_status());
    pane.cx
        .update(|_, cx| entity.update(cx, |pane, cx| pane.set_hidden(false, cx)));
    pane.draw();
    assert!(pane.has_role_text("alert", RECONNECT_PAUSED));
    pane.click_button(RETRY);
    assert_eq!(transport.open_count(), 2);
    assert!(!pane.has_alert());
}

#[gpui::test]
fn switching_task_tab_or_session_cancels_the_previous_retry(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let next_targets = [
        target("other-task", Some("tab-1"), false),
        target("switch", Some("tab-2"), false),
        target("switch", Some("tab-1"), false),
    ];
    for next in next_targets {
        let transport =
            RecordingTransport::with_open_results(vec![cooldown("SSH cooldown", 1_000)]);
        let mut previous = open_pane(cx, target("switch", Some("tab-1"), false), &transport);
        previous.close_window();
        let mut replacement = open_pane(cx, next.clone(), &transport);
        replacement.advance(Duration::from_secs(2));
        let opens = transport.opens.lock().unwrap().clone();
        assert_eq!(
            opens,
            vec![
                ("switch".to_string(), Some("tab-1".to_string())),
                (next.task_id.clone(), next.tab_id.clone()),
            ]
        );
        assert!(
            transport
                .closes
                .lock()
                .unwrap()
                .contains(&("switch".to_string(), Some("tab-1".to_string())))
        );
    }
}

#[gpui::test]
fn coming_back_to_the_window_reports_the_terminal_size_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    transport.resizes.lock().unwrap().clear();
    pane.cx.deactivate_window();
    pane.cx.update(|window, _| window.activate_window());
    pane.draw();
    assert_eq!(transport.resizes.lock().unwrap().len(), 1);
}

/// 열린 터미널의 칸 수가 바뀌면 멀티플렉서가 pane 배치를 다시 짜므로, 화면이 새 배치를 기다리도록 한 번 알린다
#[gpui::test]
fn a_size_change_after_opening_tells_the_screen_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    let terminal = pane.entity();
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let _subscription = pane.cx.update(|_, cx| {
        cx.subscribe(&terminal, move |_, event: &TerminalPaneEvent, _| {
            recorded.lock().unwrap().push(*event)
        })
    });

    pane.cx
        .simulate_resize(gpui_kit::size(gpui_kit::px(1600.0), gpui_kit::px(900.0)));
    pane.draw();

    assert_eq!(*events.lock().unwrap(), vec![TerminalPaneEvent::Resized]);
}

#[gpui::test]
fn a_size_change_while_opening_is_reported_again_once_connected(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    add_fault(
        cx,
        fault("kanvibe:terminal-open", FaultMode::Delay, Some(1_000)),
    );
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("slow-open", None, false), &transport);
    pane.cx
        .simulate_resize(gpui_kit::size(gpui_kit::px(1600.0), gpui_kit::px(900.0)));
    pane.draw();
    let resized_while_opening = *transport
        .resizes
        .lock()
        .unwrap()
        .last()
        .expect("열기 중 크기 변경");
    transport.resizes.lock().unwrap().clear();

    pane.advance(Duration::from_secs(2));

    assert_eq!(transport.open_count(), 1);
    assert_eq!(
        *transport.resizes.lock().unwrap(),
        vec![resized_while_opening]
    );
}

#[gpui::test]
fn a_closed_session_tells_the_screen_to_reread_its_tabs(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("shell-exit", Some("tab-1"), false), &transport);
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let entity = pane.entity();
    let _subscription = pane.cx.update(|_, cx| {
        cx.subscribe(&entity, move |_, event: &TerminalPaneEvent, _| {
            recorded.lock().unwrap().push(*event);
        })
    });
    let window = transport.windows.lock().unwrap()[0].clone();

    window.send_terminal_closed("shell-exit", Some("tab-1"), None);
    pane.draw();

    assert_eq!(*events.lock().unwrap(), vec![TerminalPaneEvent::Closed]);
}

#[gpui::test]
fn herdr_server_replacement_reconnects_without_an_error_line(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("handoff", None, false), &transport);
    assert_eq!(transport.open_count(), 1);
    let window = transport.windows.lock().unwrap()[0].clone();
    window.send_terminal_closed("handoff", None, Some(HERDR_SERVER_REPLACED_CLOSE_REASON));
    pane.draw();
    assert_eq!(transport.open_count(), 2);
    assert!(!pane.has_role_text("row", "연결이 종료되었습니다."));
    assert!(!pane.has_alert());
}

#[gpui::test]
fn closing_while_the_open_is_pending_releases_the_terminal_once(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    add_fault(
        cx,
        fault("kanvibe:terminal-open", FaultMode::Delay, Some(1_000)),
    );
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("pending", None, false), &transport);
    pane.close_window();
    assert!(pane.view.upgrade().is_none());
    assert_eq!(transport.close_count(), 1);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(transport.open_count(), 0);
    assert_eq!(transport.close_count(), 1);
}

#[gpui::test]
fn prefix_from_chat_reports_once_after_the_next_typed_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    let terminal = pane.entity();
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let _subscription = pane.cx.update(|_, cx| {
        cx.subscribe(&terminal, move |_, event: &TerminalPaneEvent, _| {
            recorded.lock().unwrap().push(*event)
        })
    });

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        let prefix = gpui_kit::Keystroke::parse("ctrl-b").unwrap();
        view.send_prefix_from_chat(&prefix, window, cx);
    });
    pane.draw();
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        assert!(view.focus_handle(cx).is_focused(window));
    });
    assert_eq!(transport.writes(), ["\x02"]);
    assert!(events.lock().unwrap().is_empty());

    // 글자 키는 키 처리가 아니라 글자 입력으로 들어온다
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_text_in_range(None, "o", window, cx);
    });
    pane.cx.simulate_keystrokes("left");
    assert_eq!(transport.writes(), ["\x02", "o", "\x1b[D"]);
    assert_eq!(
        *events.lock().unwrap(),
        vec![TerminalPaneEvent::PrefixCommandSent]
    );
}

/// 멀티플렉서 prefix 뒤에 친 키는 pane 배치를 바꿀 수 있어 화면에 배치를 다시 읽으라고 한 번 알린다.
/// 글자나 prefix가 아닌 Ctrl 키(Ctrl+C 같은) 뒤에는 알리지 않는다
#[gpui::test]
fn a_key_typed_after_the_multiplexer_prefix_asks_once_to_reread_the_pane_layout(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    let terminal = pane.entity();
    let events = Arc::new(Mutex::new(Vec::new()));
    let recorded = events.clone();
    let _subscription = pane.cx.update(|_, cx| {
        cx.subscribe(&terminal, move |_, event: &TerminalPaneEvent, _| {
            recorded.lock().unwrap().push(*event)
        })
    });

    terminal.update(&mut pane.cx, |view, _| {
        view.set_multiplexer_prefixes(vec!["Ctrl+B".into()])
    });

    pane.keys("a");
    pane.keys("ctrl-c");
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_text_in_range(None, "b", window, cx);
    });
    assert!(events.lock().unwrap().is_empty());

    pane.keys("ctrl-b");
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_text_in_range(None, "z", window, cx);
        view.replace_text_in_range(None, "c", window, cx);
    });

    assert_eq!(
        *events.lock().unwrap(),
        vec![TerminalPaneEvent::LayoutKeySent]
    );
}

#[gpui::test]
fn ime_commits_only_the_finished_hangul_syllable(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    pane.focus();
    let terminal = pane.entity();

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        for syllable in ["ㅎ", "하", "한"] {
            view.replace_and_mark_text_in_range(None, syllable, Some(1..1), window, cx);
        }
    });
    assert!(transport.writes().is_empty());

    let window = transport.windows.lock().unwrap()[0].clone();
    window.send_terminal_output("task-1", None, "redraw");
    pane.draw();
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        assert!(view.focus_handle(cx).is_focused(window));
        assert_eq!(view.marked_text_range(window, cx), Some(0..1));
    });

    pane.cx
        .simulate_keystrokes("enter backspace left right up down");
    assert!(transport.writes().is_empty());
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_text_in_range(None, "한", window, cx);
        view.replace_and_mark_text_in_range(None, "ㄱ", Some(1..1), window, cx);
        assert_eq!(
            view.text_for_range(0..1, &mut None, window, cx).as_deref(),
            Some("ㄱ"),
        );
        view.replace_and_mark_text_in_range(None, "", None, window, cx);
    });
    assert_eq!(transport.writes(), ["한"]);

    pane.cx.simulate_keystrokes("enter backspace left");
    assert_eq!(transport.writes(), ["한", "\r", "\x7f", "\x1b[D"]);

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "ㄷ", None, window, cx);
        window.blur(cx);
    });
    pane.draw();
    pane.keys("enter");
    assert_eq!(transport.writes(), ["한", "\r", "\x7f", "\x1b[D", "\r"]);
}

#[gpui::test]
fn focused_terminal_receives_tab_and_backtab_despite_saved_app_bindings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("completion", None, false), &transport);
    pane.cx.update(|_, cx| {
        let bindings = &mut cx
            .global_mut::<kanvibe_app::shortcuts::ShortcutState>()
            .bindings;
        use kanvibe_domain::shortcuts::bindings::ShortcutCommandId;
        bindings.set_shortcut(ShortcutCommandId::CreateTask, "Tab");
        bindings.set_shortcut(ShortcutCommandId::CommandPalette, "Shift+Tab");
    });
    pane.keys("tab shift-tab tab");
    assert_eq!(transport.writes(), ["\t", "\x1b[Z", "\t"]);
}

#[gpui::test]
fn only_the_focused_terminal_accepts_ime_input(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("ime-focus", None, false), &transport);
    pane.focus();
    pane.entity().update_in(&mut pane.cx, |view, window, cx| {
        assert!(view.accepts_text_input(window, cx));
        window.blur(cx);
        assert!(!view.accepts_text_input(window, cx));
    });
}

#[gpui::test]
fn ime_unmark_preserves_the_final_syllable_once_and_cancellation_writes_nothing(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("ime-unmark", None, false), &transport);
    pane.focus();
    pane.entity().update_in(&mut pane.cx, |view, window, cx| {
        for text in ["ㅎ", "하", "한"] {
            view.replace_and_mark_text_in_range(None, text, Some(0..1), window, cx);
        }
        assert!(transport.writes().is_empty());
        view.unmark_text(window, cx);
        view.unmark_text(window, cx);
        view.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx);
        view.replace_and_mark_text_in_range(None, "", None, window, cx);
        view.unmark_text(window, cx);
    });
    assert_eq!(transport.writes(), ["한"]);
}

#[gpui::test]
fn ime_composition_allows_terminal_interrupt(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("interrupt", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    pane.focus();
    let terminal = pane.entity();

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "한", None, window, cx);
    });
    pane.cx.simulate_keystrokes("ctrl-c enter backspace left");

    assert_eq!(transport.writes(), ["\x03"]);
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        assert_eq!(view.marked_text_range(window, cx), Some(0..1));
    });
}

#[gpui::test]
fn ime_composition_is_cleared_when_terminal_leaves_render_tree(cx: &mut TestAppContext) {
    struct TabContents(Option<Entity<TerminalPane>>);

    impl gpui::Render for TabContents {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div().children(self.0.clone())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("hidden-tab", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    pane.focus();
    let terminal = pane.entity();
    let focus = terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "한", None, window, cx);
        let focus = view.focus_handle(cx);
        assert!(focus.is_rendered(window));
        focus
    });

    let tab = pane.cx.update(|window, cx| {
        terminal.update(cx, |view, cx| view.set_hidden(true, cx));
        window.replace_root(cx, |_, _| TabContents(None))
    });
    pane.draw();
    pane.cx.update(|window, _| {
        assert!(focus.is_focused(window));
        assert!(!focus.is_rendered(window));
    });
    pane.cx.update(|_, cx| {
        terminal.update(cx, |view, cx| view.set_hidden(false, cx));
        tab.update(cx, |tab, cx| {
            tab.0 = Some(terminal.clone());
            cx.notify();
        });
    });
    pane.draw();
    pane.cx.simulate_keystrokes("enter backspace");

    assert_eq!(transport.writes(), ["\r", "\x7f"]);
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        assert_eq!(view.marked_text_range(window, cx), None);
    });
}

#[gpui::test]
fn ime_composition_is_cleared_when_inactive_terminal_leaves_render_tree(cx: &mut TestAppContext) {
    struct TabContents(Option<Entity<TerminalPane>>);

    impl gpui::Render for TabContents {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            gpui::div().children(self.0.clone())
        }
    }

    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("hidden-tab", None, false), &transport);
    pane.cx.update(|window, _| window.activate_window());
    pane.focus();
    let terminal = pane.entity();
    let focus = terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "한", None, window, cx);
        let focus = view.focus_handle(cx);
        assert!(focus.is_rendered(window));
        focus
    });

    pane.cx.deactivate_window();
    pane.draw();
    pane.cx
        .update(|window, _| assert!(!window.is_window_active()));
    terminal.update_in(&mut pane.cx, |view, window, cx| {
        assert_eq!(view.marked_text_range(window, cx), Some(0..1));
    });

    let tab = pane.cx.update(|window, cx| {
        terminal.update(cx, |view, cx| view.set_hidden(true, cx));
        window.replace_root(cx, |_, _| TabContents(None))
    });
    pane.draw();
    pane.cx.update(|window, _| {
        assert!(focus.is_focused(window));
        assert!(!focus.is_rendered(window));
    });
    pane.cx.update(|_, cx| {
        terminal.update(cx, |view, cx| view.set_hidden(false, cx));
        tab.update(cx, |tab, cx| {
            tab.0 = Some(terminal.clone());
            cx.notify();
        });
    });
    pane.draw();
    pane.cx.update(|window, _| window.activate_window());
    pane.draw();
    pane.cx
        .update(|window, _| assert!(window.is_window_active()));
    pane.focus();
    pane.cx.simulate_keystrokes("enter backspace");
    let marked_range = terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.marked_text_range(window, cx)
    });
    assert_eq!(
        (marked_range, transport.writes()),
        (None, vec!["\r".to_owned(), "\x7f".to_owned()])
    );
}

#[gpui::test]
fn ime_replaces_partial_marked_text_and_reports_utf16_selection(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    let terminal = pane.entity();

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_and_mark_text_in_range(None, "한🦀글", None, window, cx);
        view.replace_and_mark_text_in_range(Some(1..3), "새", Some(0..1), window, cx);

        assert_eq!(view.marked_text_range(window, cx), Some(0..3));
        let selection = view.selected_text_range(false, window, cx).unwrap();
        assert_eq!(selection.range, 1..2);
        assert!(!selection.reversed);
        let mut adjusted = None;
        assert_eq!(
            view.text_for_range(1..10, &mut adjusted, window, cx)
                .as_deref(),
            Some("새글"),
        );
        assert_eq!(adjusted, Some(1..3));
    });
    assert!(transport.writes().is_empty());

    terminal.update_in(&mut pane.cx, |view, window, cx| {
        view.replace_text_in_range(Some(1..2), "국", window, cx);
        assert_eq!(view.marked_text_range(window, cx), None);
        assert_eq!(
            view.selected_text_range(false, window, cx).unwrap().range,
            0..0
        );
        assert_eq!(view.text_for_range(0..3, &mut None, window, cx), None);
    });
    assert_eq!(transport.writes(), ["한국글"]);
}

// ───────────── 원격 이미지 붙여넣기 ─────────────

#[gpui::test]
fn remote_paste_with_an_image_sends_it_and_types_the_remote_path(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    transport.paste_paths.lock().unwrap().insert(
        data_url(b"fake"),
        "/tmp/kanvibe-paste-fixed-uuid.png".into(),
    );
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    assert_eq!(transport.pastes(), vec![data_url(b"fake")]);
    assert_eq!(
        transport.writes(),
        vec!["/tmp/kanvibe-paste-fixed-uuid.png"]
    );
}

#[gpui::test]
fn a_rejected_remote_image_shows_the_reason_without_covering_the_terminal(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    transport
        .paste_outcomes
        .lock()
        .unwrap()
        .push_back(ImagePasteOutcome::Rejected("원격 세션이 아닙니다.".into()));
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    assert!(pane.has_role_text("alert", "원격 세션이 아닙니다."));
    assert!(!pane.has_role_text("row", "원격 세션이 아닙니다."));
    assert!(!pane.has_role_text("button", "다시 보내기"));
    assert!(transport.writes().is_empty());
}

#[gpui::test]
fn a_progress_toast_stays_while_the_image_is_sent(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    add_fault(
        cx,
        fault(
            "kanvibe:terminal-paste-image",
            FaultMode::Delay,
            Some(1_000),
        ),
    );
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    assert!(pane.has_role_text("button", "닫기"));
    pane.advance(Duration::from_millis(1_000));
    assert!(!pane.has_role_text("button", "닫기"));
    assert_eq!(transport.writes(), vec!["/tmp/kanvibe-paste.png"]);
}

#[gpui::test]
fn a_failed_image_request_offers_resending_the_same_image(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    transport.paste_outcomes.lock().unwrap().extend([
        ImagePasteOutcome::RequestFailed("scp failed".into()),
        ImagePasteOutcome::Pasted("/tmp/retry.png".into()),
    ]);
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    pane.click_button("다시 보내기");
    assert_eq!(transport.writes(), vec!["/tmp/retry.png"]);
    assert_eq!(
        transport.pastes(),
        vec![data_url(b"fake"), data_url(b"fake")]
    );
}

#[gpui::test]
fn two_images_type_their_paths_in_paste_order(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let mut slow_first = fault(
        "kanvibe:terminal-paste-image",
        FaultMode::Delay,
        Some(1_000),
    );
    slow_first.argument_match = Some(data_url(b"first"));
    add_fault(cx, slow_first);
    let transport = Arc::new(RecordingTransport::default());
    transport.paste_paths.lock().unwrap().extend([
        (data_url(b"first"), "/tmp/first.png".to_string()),
        (data_url(b"second"), "/tmp/second.png".to_string()),
    ]);
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"first");
    pane.keys("ctrl-shift-v");
    copy_image(cx, b"second");
    pane.keys("ctrl-shift-v");
    pane.advance(Duration::from_millis(1_000));
    assert_eq!(
        transport.writes(),
        vec!["/tmp/first.png", "/tmp/second.png"]
    );
}

#[gpui::test]
fn remote_text_paste_goes_to_the_terminal_as_text(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_text(cx, "echo hi");
    pane.keys("ctrl-shift-v");
    assert!(transport.pastes().is_empty());
    assert_eq!(transport.writes(), vec!["echo hi"]);
}

#[gpui::test]
fn local_paste_never_sends_images(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    assert!(transport.pastes().is_empty());
}

#[gpui::test]
fn remote_ctrl_v_with_an_image_sends_the_image_instead_of_the_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-v");
    assert_eq!(transport.pastes(), vec![data_url(b"fake")]);
    assert!(!transport.writes().contains(&"\x16".to_string()));
}

#[gpui::test]
fn remote_ctrl_v_without_an_image_keeps_the_terminal_key(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_text(cx, "not an image");
    pane.keys("ctrl-v");
    assert!(transport.pastes().is_empty());
    assert_eq!(transport.writes(), vec!["\x16"]);
}

#[gpui::test]
fn local_ctrl_v_keeps_the_terminal_key_even_with_an_image(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-v");
    assert!(transport.pastes().is_empty());
    assert_eq!(transport.writes(), vec!["\x16"]);
}

#[gpui::test]
fn remote_ctrl_shift_v_and_shift_insert_also_send_images(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.keys("ctrl-shift-v");
    pane.keys("shift-insert");
    assert_eq!(transport.pastes().len(), 2);
}

#[gpui::test]
fn remote_middle_click_sends_the_clipboard_image(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_image(cx, b"fake");
    pane.middle_click();
    assert_eq!(transport.pastes(), vec![data_url(b"fake")]);
}

#[gpui::test]
fn remote_middle_click_without_an_image_does_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, true), &transport);
    copy_text(cx, "plain");
    pane.middle_click();
    assert!(transport.pastes().is_empty());
    assert!(transport.writes().is_empty());
}

#[gpui::test]
fn local_middle_click_ignores_clipboard_images(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    init_app(cx, dir.path().to_path_buf());
    let transport = Arc::new(RecordingTransport::default());
    let mut pane = open_pane(cx, target("task-1", None, false), &transport);
    copy_image(cx, b"fake");
    pane.middle_click();
    assert!(transport.pastes().is_empty());
}
