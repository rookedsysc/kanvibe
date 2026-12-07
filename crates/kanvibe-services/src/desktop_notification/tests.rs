use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use kanvibe_domain::notifications::{
    AppNotificationAction, BackgroundSyncRegisteredWorktreePayload, BackgroundSyncReviewPayload,
    HookTunnelFailedPayload, HookTunnelFailureKind, HookTunnelRecoveredPayload,
    TaskPrMergedDetectedPayload,
};

use super::*;
use crate::board_notifier::TaskStatusChangedPayload;
use crate::notification_store::DatabaseNotificationListStorage;
use crate::test_support::TemporaryDatabase;

/// 띄운 알림과 클릭 처리를 모아 두어 테스트가 직접 누를 수 있게 한다
struct RecordingPresenter {
    is_supported: bool,
    shown: Mutex<Vec<(AppNotification, Option<NotificationClick>)>>,
}

impl RecordingPresenter {
    fn new(is_supported: bool) -> Arc<Self> {
        Arc::new(Self {
            is_supported,
            shown: Mutex::new(Vec::new()),
        })
    }

    fn shown_count(&self) -> usize {
        self.shown.lock().unwrap().len()
    }

    fn click(&self, index: usize) {
        let on_click = self.shown.lock().unwrap()[index].1.take().unwrap();
        on_click();
    }
}

impl DesktopNotificationPresenter for RecordingPresenter {
    fn is_supported(&self) -> bool {
        self.is_supported
    }

    fn show(&self, notification: &AppNotification, on_click: NotificationClick) {
        self.shown
            .lock()
            .unwrap()
            .push((notification.clone(), Some(on_click)));
    }
}

struct Fixture {
    database: TemporaryDatabase,
    store: Arc<NotificationStore>,
    presenter: Arc<RecordingPresenter>,
    service: DesktopNotificationService,
}

fn fixture() -> Fixture {
    let database = TemporaryDatabase::open();
    let storage = DatabaseNotificationListStorage::new(Arc::clone(&database.database));
    let store = Arc::new(NotificationStore::new(Arc::new(storage)));
    let presenter = RecordingPresenter::new(true);
    let service = DesktopNotificationService::new(
        Arc::clone(&database.database),
        Arc::clone(&store),
        Arc::clone(&presenter) as Arc<dyn DesktopNotificationPresenter>,
    );
    Fixture {
        database,
        store,
        presenter,
        service,
    }
}

impl Fixture {
    fn set_notification_settings(&self, is_enabled: bool, statuses: &[&str]) {
        let settings =
            AppSettingsService::new(&self.database.database, ShortcutPlatform::current());
        settings.set_notification_enabled(is_enabled).unwrap();
        let statuses: Vec<String> = statuses.iter().map(|status| status.to_string()).collect();
        settings.set_notification_statuses(&statuses).unwrap();
    }
}

fn counting_callbacks() -> (NotificationDeliveryCallbacks, Arc<AtomicUsize>) {
    let change_count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&change_count);
    let callbacks = NotificationDeliveryCallbacks {
        on_notifications_changed: Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })),
        on_notification_click: None,
    };
    (callbacks, change_count)
}

fn task_payload() -> DesktopNotificationPayload {
    DesktopNotificationPayload {
        task_context: None,
        pane_id: None,
        title: "title".into(),
        body: "body".into(),
        task_id: Some("task-1".into()),
        locale: "ko".into(),
        relative_path: Some("/ko/task/task-1".into()),
        dedupe_key: Some("task-status:task-1:review".into()),
        action: None,
    }
}

fn status_changed(new_status: &str) -> BoardEvent {
    BoardEvent::TaskStatusChanged(TaskStatusChangedPayload {
        ssh_host: None,
        pane_id: None,
        last_assistant_message: None,
        project_name: "kanvibe".into(),
        branch_name: "feat/login".into(),
        task_title: "로그인 구현".into(),
        description: None,
        new_status: new_status.into(),
        task_id: "task-1".into(),
    })
}

#[test]
fn stores_sync_results_quietly_even_when_os_notifications_are_off() {
    let fixture = fixture();
    fixture.set_notification_settings(false, &[]);
    let (callbacks, change_count) = counting_callbacks();
    let review = BoardEvent::BackgroundSyncReviewNeeded(BackgroundSyncReviewPayload {
        merged_pull_requests: Vec::new(),
        registered_worktrees: Vec::new(),
        pulled_tasks: None,
        failures: None,
    });

    let is_handled = fixture
        .service
        .deliver_board_event_notification(&review, "ko", &callbacks)
        .unwrap();

    assert!(is_handled);
    assert_eq!(fixture.store.list_notifications().unwrap().len(), 1);
    assert_eq!(change_count.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.presenter.shown_count(), 0);
}

fn hook_tunnel_failed(kind: HookTunnelFailureKind, reason: &str) -> BoardEvent {
    BoardEvent::HookTunnelFailed(HookTunnelFailedPayload {
        ssh_host: "dev-vm".into(),
        kind,
        reason: reason.into(),
    })
}

/// 제목에 `title_part`가 든 저장된 알림
fn stored_with_title(store: &NotificationStore, title_part: &str) -> AppNotification {
    store
        .list_notifications()
        .unwrap()
        .into_iter()
        .find(|notification| notification.title.contains(title_part))
        .unwrap_or_else(|| panic!("{title_part} 알림이 없다"))
}

#[test]
fn ssh_failures_and_daemon_rejections_show_different_recovery_hints() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &[]);
    let (callbacks, _) = counting_callbacks();

    for event in [
        hook_tunnel_failed(HookTunnelFailureKind::Ssh, "Operation timed out"),
        hook_tunnel_failed(
            HookTunnelFailureKind::ClientInUse,
            "A desktop with this client ID is already connected",
        ),
    ] {
        fixture
            .service
            .deliver_board_event_notification(&event, "ko", &callbacks)
            .unwrap();
    }

    let ssh_failure = stored_with_title(&fixture.store, "SSH 연결 실패");
    let rejection = stored_with_title(&fixture.store, "KanVibe 연결 거부");
    let (ssh_hint, ssh_reason) = ssh_failure.body.split_once('\n').unwrap();
    let (rejection_hint, rejection_reason) = rejection.body.split_once('\n').unwrap();
    assert!(ssh_hint.contains("VPN"), "{}", ssh_failure.body);
    assert_eq!(ssh_reason, "Operation timed out");
    assert!(
        rejection_hint.contains("기존 데스크톱"),
        "{}",
        rejection.body
    );
    assert_eq!(
        rejection_reason,
        "A desktop with this client ID is already connected"
    );
    assert_eq!(fixture.presenter.shown_count(), 2);
}

#[test]
fn the_daemon_rejection_reason_stays_in_the_inbox_when_os_notifications_are_off() {
    let fixture = fixture();
    fixture.set_notification_settings(false, &[]);
    let (callbacks, change_count) = counting_callbacks();

    fixture
        .service
        .deliver_board_event_notification(
            &hook_tunnel_failed(
                HookTunnelFailureKind::Handshake,
                "Host hello buildHash mismatch",
            ),
            "en",
            &callbacks,
        )
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert_eq!(stored[0].title, "dev-vm — KanVibe handshake failed");
    assert!(
        stored[0].body.contains("Host hello buildHash mismatch"),
        "{}",
        stored[0].body
    );
    assert_eq!(change_count.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.presenter.shown_count(), 0);
}

#[test]
fn replacing_an_unresponsive_connection_leaves_the_recovery_reason_in_the_inbox() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &[]);
    let (callbacks, change_count) = counting_callbacks();
    let recovered = BoardEvent::HookTunnelRecovered(HookTunnelRecoveredPayload {
        ssh_host: "dev-vm".into(),
    });

    fixture
        .service
        .deliver_board_event_notification(&recovered, "ko", &callbacks)
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert_eq!(stored[0].title, "dev-vm — Hook 터널 복구");
    assert!(stored[0].body.contains("응답이 없어"), "{}", stored[0].body);
    assert_eq!(change_count.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.presenter.shown_count(), 0);
}

#[test]
fn an_existing_notification_counts_as_delivered_without_showing_again() {
    let fixture = fixture();
    let (callbacks, _) = counting_callbacks();
    fixture.store.create_notification(&task_payload()).unwrap();

    let is_delivered = fixture
        .service
        .deliver_desktop_notification(&task_payload(), &callbacks)
        .unwrap();

    assert!(is_delivered);
    assert_eq!(fixture.presenter.shown_count(), 0);
}

#[test]
fn shows_a_new_notification_and_reads_it_on_click() {
    let fixture = fixture();
    let (mut callbacks, change_count) = counting_callbacks();
    let clicked = Arc::new(Mutex::new(Vec::new()));
    let clicked_sink = Arc::clone(&clicked);
    callbacks.on_notification_click = Some(Arc::new(move |notification: &AppNotification| {
        clicked_sink.lock().unwrap().push(notification.id.clone());
    }));

    let is_delivered = fixture
        .service
        .deliver_desktop_notification(&task_payload(), &callbacks)
        .unwrap();
    fixture.presenter.click(0);

    let stored = fixture.store.list_notifications().unwrap();
    assert!(is_delivered);
    assert_eq!(fixture.presenter.shown_count(), 1);
    assert_eq!(change_count.load(Ordering::SeqCst), 2);
    assert!(stored[0].is_read);
    assert_eq!(*clicked.lock().unwrap(), [stored[0].id.clone()]);
}

#[test]
fn delivers_board_events_whose_status_is_enabled() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &["review"]);

    let is_delivered = fixture
        .service
        .deliver_board_event_notification(&status_changed("review"), "ko", &Default::default())
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert!(is_delivered);
    assert_eq!(stored[0].title, "kanvibe — feat/login");
    assert_eq!(stored[0].dedupe_key, "task-status:task-1:review");
    assert_eq!(fixture.presenter.shown_count(), 1);
}

#[test]
fn a_status_change_from_a_hook_pane_keeps_that_pane_on_the_notification() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &["review"]);
    let BoardEvent::TaskStatusChanged(changed) = status_changed("review") else {
        unreachable!()
    };
    let from_pane = BoardEvent::TaskStatusChanged(TaskStatusChangedPayload {
        pane_id: Some("w1:p2".into()),
        ..changed
    });

    fixture
        .service
        .deliver_board_event_notification(&from_pane, "ko", &Default::default())
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert_eq!(stored[0].pane_id.as_deref(), Some("w1:p2"));
    let shown = fixture.presenter.shown.lock().unwrap();
    assert_eq!(shown[0].0.pane_id.as_deref(), Some("w1:p2"));
}

#[test]
fn a_status_change_with_the_last_answer_shows_and_stores_it_in_the_body() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &["review"]);
    let BoardEvent::TaskStatusChanged(changed) = status_changed("review") else {
        unreachable!()
    };
    let with_answer = BoardEvent::TaskStatusChanged(TaskStatusChangedPayload {
        last_assistant_message: Some("작업을 마쳤습니다.".into()),
        ..changed
    });

    fixture
        .service
        .deliver_board_event_notification(&with_answer, "ko", &Default::default())
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert!(stored[0].body.ends_with("\n작업을 마쳤습니다."));
    let shown = fixture.presenter.shown.lock().unwrap();
    assert!(shown[0].0.body.ends_with("\n작업을 마쳤습니다."));
}

#[test]
fn ignores_board_events_whose_status_is_disabled() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &["progress"]);

    let is_delivered = fixture
        .service
        .deliver_board_event_notification(&status_changed("review"), "ko", &Default::default())
        .unwrap();

    assert!(!is_delivered);
    assert!(fixture.store.list_notifications().unwrap().is_empty());
}

#[test]
fn background_sync_review_creates_a_notification_with_review_action() {
    let fixture = fixture();
    fixture.set_notification_settings(true, &["progress"]);
    let review = BackgroundSyncReviewPayload {
        merged_pull_requests: vec![TaskPrMergedDetectedPayload {
            task_id: "task-10".into(),
            task_title: "Merged PR task".into(),
            branch_name: "feature/merged-pr".into(),
            pr_url: "https://github.com/kanvibe/kanvibe/pull/211".into(),
            merged_at: "2026-04-30T02:00:00Z".into(),
        }],
        registered_worktrees: vec![BackgroundSyncRegisteredWorktreePayload {
            task_id: "task-worktree".into(),
            project_name: "api".into(),
            branch_name: "feature-sync".into(),
            worktree_path: "/workspace/api__worktrees/feature-sync".into(),
            ssh_host: None,
        }],
        pulled_tasks: Some(Vec::new()),
        failures: None,
    };

    let is_handled = fixture
        .service
        .deliver_board_event_notification(
            &BoardEvent::BackgroundSyncReviewNeeded(review.clone()),
            "ko",
            &Default::default(),
        )
        .unwrap();

    let stored = fixture.store.list_notifications().unwrap();
    assert!(is_handled);
    assert_eq!(
        (stored[0].locale.as_str(), stored[0].relative_path.as_str()),
        ("ko", "/ko")
    );
    let Some(Some(AppNotificationAction::BackgroundSyncReview { payload })) = &stored[0].action
    else {
        panic!("review action이 있어야 한다");
    };
    assert_eq!(payload.merged_pull_requests, review.merged_pull_requests);
    assert_eq!(payload.registered_worktrees, review.registered_worktrees);
    assert_eq!(payload.pulled_tasks, Some(Vec::new()));
}

#[test]
fn reports_unsupported_os_notifications_after_storing() {
    let database = TemporaryDatabase::open();
    let storage = DatabaseNotificationListStorage::new(Arc::clone(&database.database));
    let store = Arc::new(NotificationStore::new(Arc::new(storage)));
    let service = DesktopNotificationService::new(
        Arc::clone(&database.database),
        Arc::clone(&store),
        RecordingPresenter::new(false),
    );

    let is_delivered = service
        .deliver_desktop_notification(&task_payload(), &Default::default())
        .unwrap();

    assert!(!is_delivered);
    assert_eq!(store.list_notifications().unwrap().len(), 1);
}
