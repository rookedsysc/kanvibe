//! 모바일 경계([`MobileBridge`])를 실제 데스크톱 조립으로 지나 만든 터미널에 서버 런타임 값이 새지 않는지 본다.
//! 런타임 crate의 시험 준비물(격리 HOME·tmux·git 저장소)을 그대로 쓰고, tmux가 없으면 건너뛴다.

#[path = "../../kanvibe-runtime/tests/support/mod.rs"]
#[allow(dead_code)]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kanvibe_server::bridge::{FeatureCall, MobileBridge};
use kanvibe_server::desktop::{DesktopServerConfig, DesktopServices};
use kanvibe_services::board_notifier::BoardEvent;
use serde_json::{Value, json};

use support::{
    REPOSITORY_NAME, RuntimeFixture, assert_runtime_values_absent, environment_keys, has_tmux,
    register_sample_project,
};

fn open_services(fixture: &RuntimeFixture) -> DesktopServices {
    let runtime = Arc::new(fixture.open_runtime());
    DesktopServices::new(
        runtime,
        DesktopServerConfig {
            home_directory: PathBuf::from(fixture.home()),
            mobile_tls_port: 0,
            push_relay: None,
        },
    )
}

fn assert_pane_environment_is_clean(fixture: &RuntimeFixture, pane_target: &str, source: &str) {
    let pane_pid = fixture.tmux(&["display-message", "-p", "-t", pane_target, "#{pane_pid}"]);
    let pane_pid = String::from_utf8_lossy(&pane_pid.stdout).trim().to_string();
    assert!(
        pane_pid.parse::<u32>().is_ok(),
        "{source} pane pid: {pane_pid:?}"
    );
    let bytes =
        std::fs::read(Path::new("/proc").join(&pane_pid).join("environ")).unwrap_or_default();
    assert_runtime_values_absent(&environment_keys(&String::from_utf8_lossy(&bytes)), source);
}

#[test]
fn terminals_created_through_mobile_routes_get_no_server_runtime_values() {
    if !has_tmux() {
        eprintln!("tmux가 없어 건너뛴다");
        return;
    }
    let fixture = RuntimeFixture::new();
    fixture.create_git_repository();
    let services = open_services(&fixture);
    let project = register_sample_project(&services.runtime, &fixture);

    let draft = json!({ "projectId": project.id, "branchName": "feat-mobile", "baseBranch": "main", "sessionType": "tmux" });
    let task = services
        .create_mobile_task(&draft)
        .expect("모바일 태스크 생성");
    let task_id = task["id"].as_str().unwrap().to_string();
    let session = format!("={REPOSITORY_NAME}-feat-mobile:");
    let surfaces = services
        .get_task_surfaces(&task_id, None)
        .expect("pane 조회가 세션을 붙인다");
    assert_eq!(surfaces["sessionType"], Value::String("tmux".into()));
    assert_pane_environment_is_clean(&fixture, &session, "모바일이 만든 태스크 pane");

    let created = services
        .create_mobile_terminal_tab(&task_id)
        .expect("모바일 탭 생성");
    let pane_id = created["paneId"].as_str().unwrap().to_string();
    assert_pane_environment_is_clean(&fixture, &pane_id, "모바일이 만든 탭 pane");
}

#[test]
fn mobile_vim_toggle_reloads_the_desktop_board_after_save() {
    let fixture = RuntimeFixture::new();
    let services = open_services(&fixture);
    let (send, receive) = std::sync::mpsc::channel();
    let runtime = services.runtime.clone();
    let _subscription = services.runtime.board_notifier().subscribe(move |event| {
        if *event == BoardEvent::BoardUpdated {
            send.send(runtime.app_settings().get_vim_mode_enabled().unwrap())
                .unwrap();
        }
    });

    for enabled in [true, false] {
        let response = services
            .run_mobile_feature(FeatureCall::UpdateSettings {
                body: json!({ "isVimModeEnabled": enabled }),
            })
            .unwrap();
        assert_eq!(response["settings"]["isVimModeEnabled"], enabled);
        assert_eq!(receive.try_recv().unwrap(), enabled);
    }

    assert!(
        services
            .run_mobile_feature(FeatureCall::UpdateSettings {
                body: json!({ "isVimModeEnabled": "invalid" }),
            })
            .is_err()
    );
    assert!(receive.try_recv().is_err());
    assert!(
        !services
            .runtime
            .app_settings()
            .get_vim_mode_enabled()
            .unwrap()
    );
}

/// 작업 폴더만 있는 로컬 작업. 채팅 탭 경로는 CLI를 띄우지 않는 동작만 본다
fn insert_local_task(services: &DesktopServices, title: &str) -> String {
    use kanvibe_db::repositories::tasks::{NewKanbanTask, insert_task};
    let connection = services.runtime.database().connection();
    insert_task(
        &connection,
        &NewKanbanTask {
            title: title.into(),
            description: None,
            status: kanvibe_domain::task::TaskStatus::Progress,
            branch_name: Some("feat/chat".into()),
            worktree_path: Some("/repo/demo__worktrees/feat-chat".into()),
            session_type: None,
            session_name: None,
            ssh_host: None,
            agent_type: None,
            project_id: None,
            base_branch: None,
            pr_url: None,
            priority: None,
        },
    )
    .expect("작업 생성")
    .id
}

#[test]
fn chat_tabs_opened_from_mobile_reach_the_desktop_registry_and_back() {
    let fixture = RuntimeFixture::new();
    let services = open_services(&fixture);
    let task_id = insert_local_task(&services, "채팅 탭");
    let other_task_id = insert_local_task(&services, "다른 작업");
    let desktop_signals = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = desktop_signals.clone();
    let _desktop_watch = services.runtime.chat_tabs().watch(
        &task_id,
        Arc::new(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }),
    );
    let pushed = Arc::new(std::sync::Mutex::new(Vec::new()));
    let received = pushed.clone();
    services.set_chat_tab_subscription(
        7,
        std::slice::from_ref(&task_id),
        Arc::new(move |event| received.lock().unwrap().push(event)),
    );

    let created = services
        .run_mobile_feature(FeatureCall::CreateChatTab {
            task_id: task_id.clone(),
        })
        .expect("모바일 채팅 탭 생성");
    let tab_id = created["tab"]["id"].as_str().unwrap().to_string();
    assert_eq!(
        created["tab"]["provider"], "claude",
        "처음 여는 탭은 Claude다"
    );
    assert_eq!(created["tab"]["title"], "");
    let desktop_tabs = services.runtime.chat_tabs().list_tabs(&task_id).unwrap();
    assert_eq!(
        desktop_tabs.len(),
        1,
        "데스크톱 레지스트리가 같은 탭을 본다"
    );
    assert_eq!(desktop_signals.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        *pushed.lock().unwrap(),
        [json!({ "type": "chat-tabs-changed", "taskId": task_id })]
    );

    let changed = services
        .run_mobile_feature(FeatureCall::SetChatTabProvider {
            task_id: task_id.clone(),
            tab_id: tab_id.clone(),
            provider: kanvibe_domain::chat_tabs::ChatProvider::Codex,
        })
        .unwrap();
    assert_eq!(changed["tab"]["provider"], "codex");

    let full_access = kanvibe_domain::chat_tabs::ChatAgentSettings {
        mode: Some("full-access".into()),
        ..Default::default()
    };
    let saved = services
        .run_mobile_feature(FeatureCall::SetChatTabAgentSettings {
            task_id: task_id.clone(),
            tab_id: tab_id.clone(),
            settings: full_access,
        })
        .expect("대화 전 탭의 권한 모드 변경");
    assert_eq!(saved["settings"]["mode"], "full-access");
    assert_eq!(saved["provider"], "codex");
    let providers: Vec<&Value> = saved["catalogs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|catalog| &catalog["provider"])
        .collect();
    assert_eq!(providers, [&json!("claude"), &json!("codex")]);
    let unknown_mode = services.run_mobile_feature(FeatureCall::SetChatTabAgentSettings {
        task_id: task_id.clone(),
        tab_id: tab_id.clone(),
        settings: kanvibe_domain::chat_tabs::ChatAgentSettings {
            mode: Some("plan".into()),
            ..Default::default()
        },
    });
    assert!(
        matches!(
            unknown_mode,
            Err(kanvibe_server::bridge::BridgeError::Feature { status: 409, .. })
        ),
        "Codex에 없는 모드는 이유와 함께 거절한다: {unknown_mode:?}"
    );

    let listed = services
        .run_mobile_feature(FeatureCall::ChatTabs {
            task_id: task_id.clone(),
        })
        .unwrap();
    assert_eq!(listed["tabs"][0]["id"], tab_id.as_str());
    assert_eq!(listed["tabs"][0]["isWorking"], false);
    assert_eq!(listed["tabs"][0]["agentSettings"]["mode"], "full-access");
    assert_eq!(listed["defaultProvider"], "claude");

    let chat = services
        .run_mobile_feature(FeatureCall::ChatTabSnapshot {
            task_id: task_id.clone(),
            tab_id: tab_id.clone(),
        })
        .unwrap();
    assert_eq!(chat["chat"]["messages"], json!([]));
    assert_eq!(chat["chat"]["approval"], Value::Null);
    assert_eq!(chat["chat"]["isWorking"], false);

    let foreign = services.run_mobile_feature(FeatureCall::ChatTabSnapshot {
        task_id: other_task_id,
        tab_id: tab_id.clone(),
    });
    assert!(
        matches!(
            foreign,
            Err(kanvibe_server::bridge::BridgeError::Feature { status: 404, .. })
        ),
        "다른 작업의 경로로는 탭에 닿지 않는다: {foreign:?}"
    );
    let ended = services.run_mobile_feature(FeatureCall::AnswerChatTabApproval {
        task_id: task_id.clone(),
        tab_id: tab_id.clone(),
        approval_id: "1".into(),
        is_allowed: true,
    });
    assert!(
        matches!(
            ended,
            Err(kanvibe_server::bridge::BridgeError::Feature { status: 409, .. })
        ),
        "대화가 없는 탭의 허용 응답은 이유와 함께 거절한다: {ended:?}"
    );

    services
        .run_mobile_feature(FeatureCall::CloseChatTab {
            task_id: task_id.clone(),
            tab_id,
        })
        .unwrap();
    assert!(
        services
            .runtime
            .chat_tabs()
            .list_tabs(&task_id)
            .unwrap()
            .is_empty()
    );
    services.set_chat_tab_subscription(7, &[], Arc::new(|_| {}));
    let pushed_before = pushed.lock().unwrap().len();
    services
        .run_mobile_feature(FeatureCall::CreateChatTab {
            task_id: task_id.clone(),
        })
        .unwrap();
    assert_eq!(
        pushed.lock().unwrap().len(),
        pushed_before,
        "구독을 푼 소켓에는 보내지 않는다"
    );
}
