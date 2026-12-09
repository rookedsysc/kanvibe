//! New chat 채팅 탭 경로와 변화 구독 명령. 경로는 기능 호출 하나로만 바뀌고, 본문 검증은 서비스보다 먼저 한다.

use kanvibe_domain::chat_tabs::{ChatAgentSettings, ChatProvider};
use kanvibe_server::bridge::{BridgeError, FeatureCall};
use serde_json::json;

use crate::harness::*;

#[tokio::test]
async fn each_chat_tab_route_becomes_one_feature_call() {
    let server = TestServer::start().await;
    let task = "/api/mobile/tasks/task-1/chat-tabs";
    let tab = "/api/mobile/tasks/task-1/chat-tabs/tab-1";
    let requests = [
        HttpCall::get(task),
        HttpCall::new("POST", task),
        HttpCall::get(tab),
        HttpCall::new("PATCH", tab).json(&json!({ "provider": "codex" })),
        HttpCall::new("DELETE", tab),
        HttpCall::get(&format!("{tab}/agent-settings")),
        HttpCall::new("PUT", &format!("{tab}/agent-settings"))
            .json(&json!({ "model": "opus", "mode": "plan", "isFast": true })),
        HttpCall::new("POST", &format!("{tab}/prompt")).json(&json!({ "text": "ls 실행해" })),
        HttpCall::new("POST", &format!("{tab}/interrupt")),
        HttpCall::new("POST", &format!("{tab}/approval"))
            .json(&json!({ "approvalId": "90", "decision": "deny" })),
    ];
    for request in requests {
        let reply = server.request(request.auth(GOOD)).await;
        assert_eq!(reply.pair(), (200, json!({ "success": true })));
    }
    let task_id = || "task-1".to_string();
    let tab_id = || "tab-1".to_string();
    assert_eq!(
        server.fake.feature_calls(),
        vec![
            FeatureCall::ChatTabs { task_id: task_id() },
            FeatureCall::CreateChatTab { task_id: task_id() },
            FeatureCall::ChatTabSnapshot {
                task_id: task_id(),
                tab_id: tab_id()
            },
            FeatureCall::SetChatTabProvider {
                task_id: task_id(),
                tab_id: tab_id(),
                provider: ChatProvider::Codex
            },
            FeatureCall::CloseChatTab {
                task_id: task_id(),
                tab_id: tab_id()
            },
            FeatureCall::ChatTabAgentSettings {
                task_id: task_id(),
                tab_id: tab_id()
            },
            FeatureCall::SetChatTabAgentSettings {
                task_id: task_id(),
                tab_id: tab_id(),
                settings: ChatAgentSettings {
                    model: Some("opus".into()),
                    mode: Some("plan".into()),
                    is_fast: true,
                    ..ChatAgentSettings::default()
                }
            },
            FeatureCall::SendChatTabPrompt {
                task_id: task_id(),
                tab_id: tab_id(),
                text: "ls 실행해".into()
            },
            FeatureCall::InterruptChatTab {
                task_id: task_id(),
                tab_id: tab_id()
            },
            FeatureCall::AnswerChatTabApproval {
                task_id: task_id(),
                tab_id: tab_id(),
                approval_id: "90".into(),
                is_allowed: false
            },
        ]
    );
}

#[tokio::test]
async fn malformed_chat_tab_bodies_are_rejected_before_delegation() {
    let server = TestServer::start().await;
    let tab = "/api/mobile/tasks/task-1/chat-tabs/tab-1";
    let cases = [
        (
            HttpCall::new("PATCH", tab).json(&json!({ "provider": "gemini" })),
            "CLI 값이 올바르지 않습니다",
        ),
        (
            HttpCall::new("PUT", &format!("{tab}/agent-settings"))
                .json(&json!({ "isFast": "yes" })),
            "에이전트 설정 값이 올바르지 않습니다",
        ),
        (
            HttpCall::new("POST", &format!("{tab}/prompt")).json(&json!({ "text": "   " })),
            "보낼 메시지를 입력해 주세요",
        ),
        (
            HttpCall::new("POST", &format!("{tab}/prompt")).json(&json!({ "text": 3 })),
            "보낼 메시지를 입력해 주세요",
        ),
        (
            HttpCall::new("POST", &format!("{tab}/approval"))
                .json(&json!({ "approvalId": "90", "decision": "maybe" })),
            "허용 요청 값이 올바르지 않습니다",
        ),
        (
            HttpCall::new("POST", &format!("{tab}/approval"))
                .json(&json!({ "approvalId": "", "decision": "allow" })),
            "허용 요청 값이 올바르지 않습니다",
        ),
    ];
    for (request, error) in cases {
        let reply = server.request(request.auth(GOOD)).await;
        assert_eq!(reply.pair(), (400, failure(error)));
    }
    assert!(server.fake.feature_calls().is_empty());
}

#[tokio::test]
async fn refusals_from_the_registry_keep_their_reason_and_status() {
    let server = TestServer::start().await;
    server.fake.fails(
        "feature.SetChatTabProvider",
        BridgeError::Feature {
            status: 409,
            message: "대화를 시작한 탭은 CLI를 바꿀 수 없습니다.".into(),
        },
    );
    server.fake.fails(
        "feature.ChatTabSnapshot",
        BridgeError::Feature {
            status: 404,
            message: "채팅 탭을 찾을 수 없습니다".into(),
        },
    );
    let tab = "/api/mobile/tasks/task-1/chat-tabs/tab-1";
    let locked = server
        .request(
            HttpCall::new("PATCH", tab)
                .auth(GOOD)
                .json(&json!({ "provider": "claude" })),
        )
        .await;
    assert_eq!(
        locked.pair(),
        (409, failure("대화를 시작한 탭은 CLI를 바꿀 수 없습니다."))
    );
    let missing = server.get(tab, Some(GOOD)).await;
    assert_eq!(missing.pair(), (404, failure("채팅 탭을 찾을 수 없습니다")));
}

#[tokio::test]
async fn chat_tab_routes_are_not_reached_without_authorization() {
    let server = TestServer::start().await;
    let reply = server
        .get("/api/mobile/tasks/task-1/chat-tabs", Some("Bearer bad"))
        .await;
    assert_eq!(reply.status, 401);
    assert!(server.fake.feature_calls().is_empty());
}

#[tokio::test]
async fn a_chat_tab_subscription_pushes_changes_until_the_socket_closes() {
    let server = TestServer::start().await;
    let mut client = server.events(GOOD).await;
    let result = run_command(
        &mut client,
        json!({ "command": "set-chat-tab-subscription", "taskIds": ["task-1"] }),
    )
    .await;
    assert_eq!(
        result,
        json!({ "type": "command-result", "requestId": "r1", "ok": true })
    );
    let call = &server.fake.calls("set_chat_tab_subscription")[0];
    assert!(call[0].is_u64(), "구독자는 보낸 소켓이다");
    assert_eq!(call[1], json!(["task-1"]));

    let changed = json!({ "type": "chat-tabs-changed", "taskId": "task-1" });
    server.fake.push_chat_tab_event(changed.clone());
    assert_eq!(client.next_json().await, changed);

    client.close().await;
    wait_until(|| server.fake.count("set_chat_tab_subscription") == 2).await;
    assert_eq!(
        server.fake.calls("set_chat_tab_subscription")[1],
        json!([call[0], []]),
        "닫힌 소켓의 구독을 모두 푼다"
    );
}

#[tokio::test]
async fn malformed_chat_tab_subscriptions_are_rejected() {
    let server = TestServer::start().await;
    let mut client = server.events(GOOD).await;
    let cases = [
        json!({ "command": "set-chat-tab-subscription" }),
        json!({ "command": "set-chat-tab-subscription", "taskIds": "task-1" }),
        json!({ "command": "set-chat-tab-subscription", "taskIds": [""] }),
        json!({ "command": "set-chat-tab-subscription", "taskIds": [1] }),
        json!({ "command": "set-chat-tab-subscription", "taskIds": ["a", "b", "c", "d", "e"] }),
    ];
    for command in cases {
        let result = run_command(&mut client, command).await;
        assert_eq!(result["code"], "invalid-command", "{result}");
    }
    assert_eq!(server.fake.count("set_chat_tab_subscription"), 0);
}
