use super::fakes::Harness;
use kanvibe_ai::{AiSessionProvider, types::RunningAgentPane};

#[test]
fn session_graph_matches_host_and_session_and_distinguishes_splits_in_one_tab() {
    let harness = Harness::new();
    let local = harness.project("app", "/app", None);
    let remote = harness.project("app", "/app", Some("build-host"));
    let owner = |project: &kanvibe_domain::project::Project| {
        harness.task(|t| {
            t.project_id = Some(project.id.clone());
            t.ssh_host.clone_from(&project.ssh_host);
            t.session_name = Some("repair".into());
            t.title = "Same task".into();
            t.worktree_path = Some("/app".into());
        })
    };
    let task_a = owner(&local);
    let task_b = owner(&remote);
    let pane = |host: Option<&str>, id: &str, session: &str| RunningAgentPane {
        pane_id: Some(id.into()),
        provider: AiSessionProvider::Claude,
        ssh_host: host.map(str::to_string),
        session_name: session.into(),
        window_name: "Agent".into(),
        window_id: "@1".into(),
        worktree_path: "/app".into(),
    };
    *harness.ai_sessions.panes.lock().unwrap() = vec![
        pane(None, "%1", "repair"),
        pane(None, "%2", "repair"),
        pane(None, "%2", "repair"),
        pane(Some("build-host"), "%1", "repair"),
        pane(None, "%5", "foreign"),
    ];
    let graph = harness.service.session_graph().unwrap();
    assert_eq!(graph.bindings.len(), 3);
    assert_eq!(graph.tasks.len(), 2);
    assert_eq!(graph.projects.len(), 2);
    let ids = |task_id: &str| {
        graph
            .bindings
            .iter()
            .filter(|b| b.task_id == task_id)
            .map(|b| b.pane.pane_id.clone().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&task_a.id), ["%1", "%2"]);
    assert_eq!(ids(&task_b.id), ["%1"]);
    owner(&local);
    let graph = harness.service.session_graph().unwrap();
    assert_eq!(graph.bindings.len(), 1);
    assert_eq!(graph.bindings[0].task_id, task_b.id);
}
