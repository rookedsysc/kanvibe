use super::fakes::Harness;
use kanvibe_ai::{AiSessionProvider, types::RunningAgentPane};

fn pane(host: Option<&str>, id: &str) -> RunningAgentPane {
    RunningAgentPane {
        pane_id: Some(id.into()),
        provider: AiSessionProvider::Claude,
        ssh_host: host.map(str::to_string),
        session_name: "repair".into(),
        window_name: "Agent".into(),
        window_id: "@1".into(),
        worktree_path: "/app".into(),
    }
}

#[test]
fn running_agent_panes_include_each_registered_remote_host_once() {
    let harness = Harness::new();
    harness.project("app", "/app", None);
    harness.project("api", "/api", Some("build-host"));
    harness.project("web", "/web", Some("build-host"));
    harness.project("blank", "/blank", Some(""));
    *harness.ai_sessions.panes.lock().unwrap() = vec![
        pane(None, "%1"),
        pane(Some("build-host"), "%2"),
        pane(Some("unregistered-host"), "%3"),
    ];

    let panes = harness.service.get_running_agent_panes();

    let mut ids: Vec<_> = panes
        .iter()
        .map(|pane| pane.pane_id.clone().unwrap())
        .collect();
    ids.sort();
    assert_eq!(ids, ["%1", "%2"]);
}
