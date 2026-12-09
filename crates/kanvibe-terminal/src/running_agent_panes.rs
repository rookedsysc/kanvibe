//! tmux 서버, Herdr 세션, zellij 세션, KanVibe 일반 터미널 탭에서 실행 중인 에이전트 pane을 모은다(TS `aiSessions/runningAgentPanes.ts`).
//! tmux 판정 규칙은 `kanvibe_ai::running_agent_panes`에 있고, zellij와 일반 터미널은 pane root PID 아래 프로세스 표로 판정한다.
//! 별도 터미널 앱의 에이전트는 보이지 않으므로 호출자는 세션 기록을 폴백으로 함께 본다.

use std::sync::Arc;
use std::thread;

use kanvibe_ai::running_agent_panes::{RunningAgentPaneSource, running_agent_pane_from_tmux};
use kanvibe_ai::types::RunningAgentPane;
use kanvibe_process::exec::{ExecGitOptions, ShellCommandRunner};

use crate::herdr::HerdrService;
use crate::terminal_registry::{LocalTerminalTabRoot, TerminalRegistry};

mod pane_roots;
mod zellij;
use crate::terminal_tabs::{TmuxPaneSnapshot, build_tmux_list_panes_command, parse_tmux_pane_list};

/// Herdr 쪽 조회. 테스트에서는 가짜로 바꾼다
pub trait HerdrRunningAgentPanes: Send + Sync {
    fn list_herdr_running_agent_panes(&self, ssh_host: Option<&str>) -> Vec<RunningAgentPane>;
}

impl HerdrRunningAgentPanes for HerdrService {
    fn list_herdr_running_agent_panes(&self, ssh_host: Option<&str>) -> Vec<RunningAgentPane> {
        HerdrService::list_herdr_running_agent_panes(self, ssh_host)
    }
}

/// 이 앱이 띄운 로컬 일반 터미널 탭. 테스트에서는 가짜로 바꾼다
pub trait LocalTerminalTabRoots: Send + Sync {
    fn list_local_terminal_tab_roots(&self) -> Vec<LocalTerminalTabRoot>;
}

impl LocalTerminalTabRoots for TerminalRegistry {
    fn list_local_terminal_tab_roots(&self) -> Vec<LocalTerminalTabRoot> {
        TerminalRegistry::list_local_terminal_tab_roots(self)
    }
}

pub struct MultiplexerRunningAgentPanes {
    runner: Arc<dyn ShellCommandRunner>,
    herdr: Arc<dyn HerdrRunningAgentPanes>,
    local_terminals: Option<Arc<dyn LocalTerminalTabRoots>>,
}

impl MultiplexerRunningAgentPanes {
    pub fn new(
        runner: Arc<dyn ShellCommandRunner>,
        herdr: Arc<dyn HerdrRunningAgentPanes>,
    ) -> Self {
        Self {
            runner,
            herdr,
            local_terminals: None,
        }
    }

    /// 앱이 띄운 일반 터미널 탭도 함께 본다. 탭은 이 머신에만 있으므로 원격 호스트 조회에는 쓰지 않는다
    pub fn with_local_terminals(mut self, local_terminals: Arc<dyn LocalTerminalTabRoots>) -> Self {
        self.local_terminals = Some(local_terminals);
        self
    }

    /// 로컬 일반 터미널 탭 가운데 에이전트가 도는 탭. 탭 하나가 pane 하나라 탭 ID가 pane ID이자 창 ID다
    fn list_local_terminal_agent_panes(&self) -> Vec<RunningAgentPane> {
        let Some(local_terminals) = &self.local_terminals else {
            return Vec::new();
        };
        let tabs = local_terminals.list_local_terminal_tab_roots();
        let roots: Vec<i64> = tabs.iter().map(|tab| i64::from(tab.pid)).collect();
        let agents = pane_roots::find_root_agents(self.runner.as_ref(), None, &roots);
        tabs.into_iter()
            .filter_map(|tab| {
                let root = i64::from(tab.pid);
                let provider = agents.iter().find(|(pid, _)| *pid == root)?.1;
                let worktree_path = std::fs::read_link(format!("/proc/{root}/cwd"))
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Some(RunningAgentPane {
                    pane_id: Some(tab.tab_id.clone()),
                    ssh_host: None,
                    provider,
                    worktree_path,
                    session_name: tab.session_name,
                    window_id: tab.tab_id,
                    window_name: tab.tab_name,
                })
            })
            .collect()
    }

    /// tmux 세션이 하나도 없으면 tmux는 오류로 끝난다. 실행 중인 에이전트가 없는 정상 상태라 빈 목록으로 다룬다
    fn list_tmux_panes(&self, ssh_host: Option<&str>) -> Vec<TmuxPaneSnapshot> {
        self.runner
            .exec_git(
                &build_tmux_list_panes_command(),
                ssh_host,
                &ExecGitOptions::default(),
            )
            .map(|output| parse_tmux_pane_list(&output))
            .unwrap_or_default()
    }
}

fn to_running_agent_pane(pane: &TmuxPaneSnapshot) -> Option<RunningAgentPane> {
    let mut agent = running_agent_pane_from_tmux(
        &pane.command,
        &pane.current_path,
        &pane.session_name,
        &pane.window_id,
        &pane.window_name,
    )?;
    agent.pane_id.clone_from(&pane.pane_id);
    Some(agent)
}

impl RunningAgentPaneSource for MultiplexerRunningAgentPanes {
    /// 조회들은 서로 기다리지 않도록 동시에 돌리고, tmux, Herdr, zellij, 일반 터미널 순서로 둔다
    fn list_running_agent_panes(&self, ssh_host: Option<&str>) -> Vec<RunningAgentPane> {
        let (tmux_panes, herdr_panes, zellij_panes, terminal_panes) = thread::scope(|scope| {
            let herdr_lookup = scope.spawn(|| self.herdr.list_herdr_running_agent_panes(ssh_host));
            let zellij_lookup =
                scope.spawn(|| zellij::list_zellij_agent_panes(self.runner.as_ref(), ssh_host));
            let terminal_lookup = scope.spawn(|| match ssh_host {
                Some(_) => Vec::new(),
                None => self.list_local_terminal_agent_panes(),
            });
            let tmux_panes = self.list_tmux_panes(ssh_host);
            (
                tmux_panes,
                herdr_lookup.join().unwrap_or_default(),
                zellij_lookup.join().unwrap_or_default(),
                terminal_lookup.join().unwrap_or_default(),
            )
        });
        tmux_panes
            .iter()
            .filter_map(to_running_agent_pane)
            .chain(herdr_panes)
            .chain(zellij_panes)
            .chain(terminal_panes)
            .map(|mut pane| {
                pane.ssh_host = ssh_host.map(str::to_owned);
                pane
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use kanvibe_ai::AiSessionProvider;
    use kanvibe_process::exec::ExecGitError;

    use super::*;
    use crate::test_support::ScriptedShellRunner;

    struct FixedHerdrPanes(Vec<RunningAgentPane>);

    impl HerdrRunningAgentPanes for FixedHerdrPanes {
        fn list_herdr_running_agent_panes(&self, _ssh_host: Option<&str>) -> Vec<RunningAgentPane> {
            self.0.clone()
        }
    }

    fn herdr_pane() -> RunningAgentPane {
        RunningAgentPane {
            pane_id: None,
            ssh_host: None,
            provider: AiSessionProvider::Codex,
            worktree_path: "/repo/herdr".into(),
            session_name: "kanvibe:repo".into(),
            window_id: "w1:t1".into(),
            window_name: "codex".into(),
        }
    }

    #[test]
    fn agent_tmux_panes_come_before_herdr_panes_and_shells_are_skipped() {
        let runner = ScriptedShellRunner::new();
        let output = "main\t@1\t0\tclaude\t/repo/a\teditor\nmain\t@2\t1\tzsh\t/repo/a\tshell";
        runner.respond_when_contains("list-panes -a", output);
        let source = MultiplexerRunningAgentPanes::new(
            runner.clone(),
            Arc::new(FixedHerdrPanes(vec![herdr_pane()])),
        );

        let panes = source.list_running_agent_panes(Some("remote"));

        let providers: Vec<_> = panes.iter().map(|pane| pane.provider).collect();
        assert_eq!(
            providers,
            vec![AiSessionProvider::Claude, AiSessionProvider::Codex]
        );
        assert_eq!(panes[0].window_id, "@1");
        assert_eq!(runner.calls()[0].ssh_host.as_deref(), Some("remote"));
    }

    struct FixedTerminalTabs(Vec<LocalTerminalTabRoot>);

    impl LocalTerminalTabRoots for FixedTerminalTabs {
        fn list_local_terminal_tab_roots(&self) -> Vec<LocalTerminalTabRoot> {
            self.0.clone()
        }
    }

    #[test]
    fn zellij_and_local_terminal_agents_are_listed_after_tmux_and_herdr() {
        let runner = ScriptedShellRunner::new();
        let lstart = "Mon Dec  9 10:00:00 2026";
        runner.respond_when_contains("list-sessions", "kv-z\n");
        runner.respond_when_contains(
            "action list-panes",
            "@@kanvibe-zellij-session kv-z\n[{\"id\": 0, \"is_plugin\": false, \"tab_id\": 0, \"tab_name\": \"Tab #1\", \"pane_cwd\": \"/repo/z\"}]\n",
        );
        runner.respond_when_contains("kanvibe-zellij-pane-roots", "kv-z\t0\t100\n");
        runner.respond_when_contains(
            "kanvibe-pane-processes",
            &format!(
                "@@kanvibe-root 100\n100 1 100 300 pts/4 {lstart} zsh -zsh\n110 100 300 300 pts/4 {lstart} codex codex\n@@kanvibe-root 200\n200 1 200 400 pts/6 {lstart} zsh -zsh\n210 200 400 400 pts/6 {lstart} claude claude\n"
            ),
        );
        let terminals = FixedTerminalTabs(vec![LocalTerminalTabRoot {
            session_name: "kv-t".into(),
            tab_id: "tab-1".into(),
            tab_name: "claude".into(),
            pid: 200,
        }]);
        let source = MultiplexerRunningAgentPanes::new(runner, Arc::new(FixedHerdrPanes(vec![])))
            .with_local_terminals(Arc::new(terminals));

        let panes: Vec<_> = source
            .list_running_agent_panes(None)
            .into_iter()
            .map(|pane| {
                (
                    pane.session_name,
                    pane.pane_id,
                    pane.window_id,
                    pane.provider,
                )
            })
            .collect();

        assert_eq!(
            panes,
            vec![
                (
                    "kv-z".into(),
                    Some("terminal_0".into()),
                    "0".into(),
                    AiSessionProvider::Codex
                ),
                (
                    "kv-t".into(),
                    Some("tab-1".into()),
                    "tab-1".into(),
                    AiSessionProvider::Claude
                ),
            ]
        );
    }

    #[test]
    fn local_terminal_tabs_are_not_reported_for_a_remote_host() {
        let runner = ScriptedShellRunner::new();
        let terminals = FixedTerminalTabs(vec![LocalTerminalTabRoot {
            session_name: "kv-t".into(),
            tab_id: "tab-1".into(),
            tab_name: "claude".into(),
            pid: 200,
        }]);
        let source =
            MultiplexerRunningAgentPanes::new(runner.clone(), Arc::new(FixedHerdrPanes(vec![])))
                .with_local_terminals(Arc::new(terminals));

        assert!(source.list_running_agent_panes(Some("remote")).is_empty());
        assert!(
            !runner
                .commands()
                .iter()
                .any(|command| command.contains("kanvibe-pane-processes"))
        );
    }

    #[test]
    fn missing_tmux_server_is_an_empty_list_not_an_error() {
        let runner = ScriptedShellRunner::new();
        runner.respond(|_, _| Some(Err(ExecGitError::new("no server running"))));
        let source = MultiplexerRunningAgentPanes::new(runner, Arc::new(FixedHerdrPanes(vec![])));

        assert!(source.list_running_agent_panes(None).is_empty());
    }
}
