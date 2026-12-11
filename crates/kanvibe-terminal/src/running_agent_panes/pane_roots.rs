//! pane root PID에서 그 pane의 에이전트 CLI를 찾는다. tmux와 Herdr처럼 pane의 실행 명령을 알려 주는 조회가 없는
//! zellij pane과 KanVibe 일반 터미널 탭은, pane 채팅이 입력 대상을 고를 때와 같은 프로세스 표 판정으로 에이전트를 찾는다.

use kanvibe_ai::AiSessionProvider;
use kanvibe_ai::pane_chat::process::find_pane_chat_process;
use kanvibe_process::exec::ShellCommandRunner;

use crate::pane_chat::service::{build_pane_process_table_command, probe_options};

/// 명령 출력 안에서 root 하나의 프로세스 표가 시작함을 알리는 줄의 머리. `ps` 출력 줄은 숫자나 공백으로 시작하므로 겹치지 않는다
const ROOT_SECTION_HEAD: &str = "@@kanvibe-root ";

/// root PID마다 그 pane의 에이전트 provider를 찾는다. 판정이 모호하거나 에이전트가 없으면 그 root는 빠진다.
/// root가 여러 개여도 명령 한 번으로 모두 읽어, 원격 호스트에서도 왕복이 한 번이다
pub(super) fn find_root_agents(
    runner: &dyn ShellCommandRunner,
    ssh_host: Option<&str>,
    roots: &[i64],
) -> Vec<(i64, AiSessionProvider)> {
    if roots.is_empty() {
        return Vec::new();
    }
    let command = roots
        .iter()
        .map(|root| {
            format!(
                "printf '%s\\n' '{ROOT_SECTION_HEAD}{root}'; {}",
                build_pane_process_table_command(*root)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let Ok(output) = runner.exec_git(&command, ssh_host, &probe_options()) else {
        return Vec::new();
    };
    split_root_sections(&output)
        .into_iter()
        .filter_map(|(root, table)| {
            let process = find_pane_chat_process(&table, root)?;
            Some((root, process.provider.session_provider()))
        })
        .collect()
}

fn split_root_sections(output: &str) -> Vec<(i64, String)> {
    let mut sections: Vec<(i64, String)> = Vec::new();
    for line in output.lines() {
        if let Some(root) = line.strip_prefix(ROOT_SECTION_HEAD) {
            if let Ok(root) = root.trim().parse() {
                sections.push((root, String::new()));
            }
            continue;
        }
        if let Some((_, table)) = sections.last_mut() {
            table.push_str(line);
            table.push('\n');
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::ScriptedShellRunner;

    const LSTART: &str = "Mon Dec  9 10:00:00 2026";

    fn row(pid: i64, parent: i64, group: i64, command: &str, args: &str) -> String {
        format!("{pid} {parent} {group} 300 pts/4 {LSTART} {command} {args}")
    }

    #[test]
    fn each_root_gets_the_agent_running_in_its_foreground_and_shell_only_roots_are_dropped() {
        let runner = ScriptedShellRunner::new();
        let claude_pane = [
            row(100, 1, 100, "zsh", "-zsh"),
            row(110, 100, 300, "claude", "claude"),
        ];
        let shell_pane = [format!("{} 1 200 200 pts/5 {LSTART} zsh -zsh", 200)];
        let output = format!(
            "{ROOT_SECTION_HEAD}100\n{}\n{ROOT_SECTION_HEAD}200\n{}\n",
            claude_pane.join("\n"),
            shell_pane.join("\n")
        );
        runner.respond(move |_, _| Some(Ok(output.clone())));

        let agents = find_root_agents(runner.as_ref(), Some("remote"), &[100, 200]);

        assert_eq!(agents, vec![(100, AiSessionProvider::Claude)]);
        let calls = runner.calls();
        assert_eq!(calls.len(), 1, "모든 root를 명령 한 번으로 읽는다");
        assert_eq!(calls[0].ssh_host.as_deref(), Some("remote"));
    }

    #[test]
    fn no_roots_runs_nothing() {
        let runner = ScriptedShellRunner::new();
        assert!(find_root_agents(runner.as_ref(), None, &[]).is_empty());
        assert!(runner.calls().is_empty());
    }
}
