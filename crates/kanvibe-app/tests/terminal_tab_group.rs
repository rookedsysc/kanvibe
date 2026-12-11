//! 지금 탭의 묶음 상자와 닫기 버튼을 실제 탭 바로 확인한다. 탭 목록과 pane 닫기 응답은 QA 고장 주입으로 정하고,
//! 지금 탭의 pane 배치는 pane 채팅이 읽어 넘기는 배치(`follow_active_tab_layout`)로 넣는다.

mod task_detail_panels_support;

use gpui_kit::gpui;
use gpui_kit::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};
use kanvibe_ai::pane_chat::snapshot::{PaneChatBounds, PaneChatLayout, PaneChatLayoutPane};
use kanvibe_app::components::terminal_tabs::TerminalTabsController;
use kanvibe_app::qa::QaRuntime;
use kanvibe_app::qa::faults::{FaultMode, ServiceFault};
use kanvibe_app::qa::targets::{QaTargetRegistry, TargetQuery};
use kanvibe_app::services::AppServices;
use kanvibe_domain::i18n::Locale;
use serde_json::{Value, json};
use task_detail_panels_support::{init_app, role_name, temp_dir};

const LIST_TABS: &str = "terminalTabs.listTerminalTabs";
const PANE_CLOSE_INFO: &str = "terminalTabs.getPaneCloseInfo";
const CLOSE_PANE: &str = "terminalTabs.closePane";

struct TabBar {
    controller: Entity<TerminalTabsController>,
    cx: VisualTestContext,
}

impl TabBar {
    fn open(cx: &mut TestAppContext) -> Self {
        let (controller, visual) =
            cx.add_window_view(|_, _| TerminalTabsController::new("task-1".into(), Locale::Ko));
        let mut bar = Self {
            controller,
            cx: visual.clone(),
        };
        bar.substitute(
            LIST_TABS,
            json!({"ok": true, "tabs": [
                {"id": "@1", "nativeIndex": 0, "name": "work", "isActive": true},
                {"id": "@2", "nativeIndex": 1, "name": "logs", "isActive": false},
            ]}),
        );
        bar.controller
            .update(&mut bar.cx, |tabs, cx| tabs.refresh(cx));
        bar.draw();
        bar
    }

    /// pane 채팅이 지금 탭(`@1`)의 배치를 읽은 것처럼 넘긴다. 이름 없는 pane은 `None`이다
    fn show_active_tab_panes(&mut self, titles: &[Option<&str>]) {
        let panes = titles
            .iter()
            .enumerate()
            .map(|(index, title)| PaneChatLayoutPane {
                id: format!("%{}", index + 1),
                tab_id: "@1".into(),
                provider: None,
                bounds: Some(PaneChatBounds {
                    left: index as i64 * 50,
                    top: 0,
                    width: 50,
                    height: 30,
                }),
                title: title.map(str::to_owned),
            })
            .collect();
        let layout = PaneChatLayout {
            active_pane_id: Some("%1".into()),
            panes,
        };
        self.controller.update(&mut self.cx, |tabs, cx| {
            tabs.follow_active_tab_layout(&layout, cx)
        });
        self.draw();
    }

    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|window, cx| {
            let window_id = window.window_handle().window_id();
            cx.global_mut::<QaTargetRegistry>().begin_frame(window_id);
            window.refresh();
        });
        self.cx.run_until_parked();
    }

    fn find(&mut self, query: TargetQuery) -> Option<Bounds<Pixels>> {
        self.cx.update(|window, cx| {
            cx.global::<QaTargetRegistry>()
                .find(window.window_handle().window_id(), &query)
        })
    }

    fn has_button(&mut self, name: &str) -> bool {
        self.find(role_name("button", name)).is_some()
    }

    fn click_button(&mut self, name: &str) {
        let bounds = self
            .find(role_name("button", name))
            .unwrap_or_else(|| panic!("button {name} not found"));
        self.cx
            .simulate_click(bounds.center(), Modifiers::default());
        self.draw();
    }

    fn substitute(&mut self, target: &str, value: Value) {
        self.add_fault(ServiceFault {
            value: Some(value),
            ..fault(target, FaultMode::Result)
        });
    }

    fn fail(&mut self, target: &str, message: &str) {
        self.add_fault(ServiceFault {
            message: Some(message.into()),
            ..fault(target, FaultMode::Fail)
        });
    }

    fn add_fault(&mut self, fault: ServiceFault) {
        self.cx.update(|_, cx| {
            cx.global::<AppServices>()
                .faults()
                .expect("qa faults")
                .add(fault)
        });
    }

    /// 먼저 건 고장이 이기므로, 응답을 바꾸려면 지우고 다시 건다
    fn clear_fault(&mut self, target: &str) {
        self.cx.update(|_, cx| {
            cx.global::<AppServices>()
                .faults()
                .expect("qa faults")
                .clear(target)
        });
    }

    /// 확인 대화상자를 자동으로 받아들이지 않고 묻게 한다
    fn ask_confirmations(&mut self) {
        self.cx.update(|_, cx| {
            cx.remove_global::<QaRuntime>();
        });
    }

    fn pending_prompt(&mut self) -> Option<String> {
        self.cx.pending_prompt().map(|(message, _)| message)
    }

    fn answer_prompt(&mut self, button: &str) {
        self.cx.simulate_prompt_answer(button);
        self.draw();
    }
}

fn fault(target: &str, mode: FaultMode) -> ServiceFault {
    ServiceFault {
        target: target.into(),
        mode,
        message: None,
        ms: None,
        value: None,
        after_calls: None,
        argument_match: None,
    }
}

fn lies_within(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    outer.origin.x <= inner.origin.x
        && inner.origin.x + inner.size.width <= outer.origin.x + outer.size.width
        && outer.origin.y <= inner.origin.y
        && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height
}

#[gpui::test]
fn every_pane_chip_of_a_split_tab_has_its_own_close_button(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);

    bar.show_active_tab_panes(&[None, Some("review")]);

    assert!(bar.has_button("Pane 1 pane 닫기"));
    assert!(bar.has_button("review pane 닫기"));
}

#[gpui::test]
fn a_tab_with_one_pane_has_no_pane_close_button(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);

    bar.show_active_tab_panes(&[Some("solo")]);

    assert!(!bar.has_button("solo pane 닫기"));
    assert!(!bar.has_button("Pane 1 pane 닫기"));
}

#[gpui::test]
fn the_current_tab_close_button_sits_inside_the_tab_and_counts_its_panes(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);

    bar.show_active_tab_panes(&[None, Some("review")]);

    let close = bar
        .find(role_name("button", "work 탭 닫기 (pane 2개 함께 닫힘)"))
        .expect("current tab close button");
    let current_tab = bar.find(role_name("tab", "work")).expect("current tab");
    assert!(
        lies_within(close, current_tab),
        "{close:?} outside {current_tab:?}"
    );
}

#[gpui::test]
fn closing_an_idle_pane_sends_the_close_without_asking(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);
    bar.ask_confirmations();
    bar.show_active_tab_panes(&[None, Some("review")]);
    bar.substitute(PANE_CLOSE_INFO, json!({"processNames": []}));
    // 닫기 요청이 실패하게 해, 요청이 갔는지를 실패 알림으로 본다
    bar.fail(CLOSE_PANE, "boom");

    bar.click_button("review pane 닫기");

    let alert = bar.pending_prompt().expect("close failure alert");
    assert!(alert.starts_with("pane을 닫지 못했습니다."), "{alert}");
}

#[gpui::test]
fn closing_a_busy_pane_asks_first_and_cancel_keeps_it(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);
    bar.ask_confirmations();
    bar.show_active_tab_panes(&[None, Some("review")]);
    bar.substitute(PANE_CLOSE_INFO, json!({"processNames": ["claude"]}));
    bar.fail(CLOSE_PANE, "boom");

    bar.click_button("review pane 닫기");

    let question = bar.pending_prompt().expect("close confirmation");
    assert!(question.contains("claude"), "{question}");
    bar.answer_prompt("Cancel");
    assert_eq!(bar.pending_prompt(), None, "cancel must not send the close");
}

#[gpui::test]
fn a_hidden_terminal_tab_and_a_lone_tab_offer_no_tab_close(cx: &mut TestAppContext) {
    let dir = temp_dir();
    init_app(cx, dir.path().to_path_buf());
    let mut bar = TabBar::open(cx);
    bar.show_active_tab_panes(&[None, Some("review")]);
    let close = "work 탭 닫기 (pane 2개 함께 닫힘)";
    assert!(bar.has_button(close));

    // 채팅 탭을 보는 중이면 숨은 터미널 탭을 닫지 않게 닫기를 내린다
    bar.controller.update(&mut bar.cx, |tabs, cx| {
        tabs.set_selection_elsewhere(true, cx)
    });
    bar.draw();
    assert!(!bar.has_button(close));

    bar.controller.update(&mut bar.cx, |tabs, cx| {
        tabs.set_selection_elsewhere(false, cx)
    });
    bar.clear_fault(LIST_TABS);
    bar.substitute(
        LIST_TABS,
        json!({"ok": true, "tabs": [{"id": "@1", "nativeIndex": 0, "name": "work", "isActive": true}]}),
    );
    bar.controller
        .update(&mut bar.cx, |tabs, cx| tabs.refresh(cx));
    bar.draw();
    assert!(
        !bar.has_button(close),
        "the last tab closes with the window shortcut"
    );
}
