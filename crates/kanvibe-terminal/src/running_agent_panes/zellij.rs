//! zellij 세션에서 실행 중인 에이전트 pane. zellij `list-panes` JSON은 pane의 실행 명령을 바꿔 쓰지 않고(셸에서 띄운 CLI는
//! 보이지 않는다) 0.46.0에는 PID도 없으므로, pane 프로세스의 환경 변수로 root PID를 찾고 그 아래 에이전트를 판정한다.

use std::collections::HashMap;

use kanvibe_ai::types::RunningAgentPane;
use kanvibe_process::exec::{ExecGitOptions, ShellCommandRunner};
use kanvibe_process::worktree::quote_for_posix_shell;
use serde_json::Value;

use super::pane_roots::find_root_agents;
use crate::pane_chat::surface::zellij_root::zellij_servers_on_this_socket_folder;

/// 세션 하나의 `list-panes` 출력이 시작함을 알리는 줄의 머리
const SESSION_SECTION_HEAD: &str = "@@kanvibe-zellij-session ";

/// 이 환경의 소켓 폴더에 있는 zellij 서버의 직접 자식 가운데 pane 환경(`ZELLIJ_SESSION_NAME`, `ZELLIJ_PANE_ID`)을 가진 프로세스를
/// `세션\tpane 번호\tPID`로 한 줄씩 출력한다. pane 안에서 띄운 자손도 같은 값을 물려받으므로 직접 자식만 본다.
/// `/proc`만 읽고 아무것도 바꾸지 않으며, `/proc`가 없으면(macOS) 아무것도 출력하지 않는다. 첫 인자는 테스트가 쓰는 `/proc` 자리다
const ZELLIJ_PANE_ROOTS_SCRIPT: &str = concat!(
    "proc=${1:-/proc}\n",
    zellij_servers_on_this_socket_folder!(),
    r#"for server in $(zellij_servers); do
  for child in $(cat "$proc/$server"/task/*/children 2>/dev/null); do
    environ=$(tr '\0' '\n' < "$proc/$child/environ" 2>/dev/null)
    session=$(printf '%s\n' "$environ" | sed -n 's/^ZELLIJ_SESSION_NAME=//p' | head -n 1)
    pane=$(printf '%s\n' "$environ" | sed -n 's/^ZELLIJ_PANE_ID=//p' | head -n 1)
    [ -n "$session" ] && [ -n "$pane" ] && printf '%s\t%s\t%s\n' "$session" "$pane" "$child"
  done
done"#
);

/// `list-panes` JSON의 터미널 pane 하나
struct ZellijPane {
    session_name: String,
    number: u64,
    tab_id: String,
    tab_name: String,
    cwd: String,
    /// 이 값을 주는 zellij 버전에서만 있다
    root_pid: Option<i64>,
}

pub(super) fn list_zellij_agent_panes(
    runner: &dyn ShellCommandRunner,
    ssh_host: Option<&str>,
) -> Vec<RunningAgentPane> {
    let options = ExecGitOptions::default();
    // zellij가 없거나 세션이 없으면 실패한다. 에이전트가 없는 정상 상태다
    let Ok(sessions) = runner.exec_git(
        "zellij list-sessions --short --no-formatting",
        ssh_host,
        &options,
    ) else {
        return Vec::new();
    };
    let sessions: Vec<&str> = sessions
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    if sessions.is_empty() {
        return Vec::new();
    }
    let Ok(listing) = runner.exec_git(&build_list_panes_command(&sessions), ssh_host, &options)
    else {
        return Vec::new();
    };
    let mut panes = parse_session_panes(&listing);
    if panes.iter().any(|pane| pane.root_pid.is_none()) {
        let roots = runner
            .exec_git(
                &format!(
                    "sh -c {} kanvibe-zellij-pane-roots",
                    quote_for_posix_shell(ZELLIJ_PANE_ROOTS_SCRIPT)
                ),
                ssh_host,
                &options,
            )
            .map(|output| parse_pane_roots(&output))
            .unwrap_or_default();
        for pane in panes.iter_mut().filter(|pane| pane.root_pid.is_none()) {
            pane.root_pid = roots
                .get(&(pane.session_name.clone(), pane.number))
                .copied();
        }
    }
    let roots: Vec<i64> = panes.iter().filter_map(|pane| pane.root_pid).collect();
    let agents: HashMap<i64, _> = find_root_agents(runner, ssh_host, &roots)
        .into_iter()
        .collect();
    panes
        .into_iter()
        .filter_map(|pane| {
            let provider = *agents.get(&pane.root_pid?)?;
            Some(RunningAgentPane {
                pane_id: Some(format!("terminal_{}", pane.number)),
                ssh_host: None,
                provider,
                worktree_path: pane.cwd,
                session_name: pane.session_name,
                window_id: pane.tab_id,
                window_name: pane.tab_name,
            })
        })
        .collect()
}

/// 세션마다 머리 줄을 찍고 그 세션의 pane 목록을 잇는다. 끝난(EXITED) 세션의 조회 실패는 그 세션만 비운다
fn build_list_panes_command(sessions: &[&str]) -> String {
    sessions
        .iter()
        .map(|session| {
            let quoted = quote_for_posix_shell(session);
            format!(
                "printf '%s%s\\n' {} {quoted}; zellij --session {quoted} action list-panes --json -a 2>/dev/null; echo",
                quote_for_posix_shell(SESSION_SECTION_HEAD)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn parse_session_panes(listing: &str) -> Vec<ZellijPane> {
    let mut sections: Vec<(String, String)> = Vec::new();
    for line in listing.lines() {
        if let Some(session) = line.strip_prefix(SESSION_SECTION_HEAD) {
            sections.push((session.to_string(), String::new()));
        } else if let Some((_, json)) = sections.last_mut() {
            json.push_str(line);
            json.push('\n');
        }
    }
    sections
        .into_iter()
        .flat_map(|(session_name, json)| {
            let entries = match serde_json::from_str::<Value>(&json) {
                Ok(Value::Array(entries)) => entries,
                _ => Vec::new(),
            };
            entries
                .into_iter()
                .filter_map(move |entry| parse_terminal_pane(&session_name, &entry))
        })
        .collect()
}

fn parse_terminal_pane(session_name: &str, entry: &Value) -> Option<ZellijPane> {
    if entry.get("is_plugin") != Some(&Value::Bool(false)) {
        return None;
    }
    let text = |key: &str| match entry.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    };
    Some(ZellijPane {
        session_name: session_name.to_string(),
        number: entry.get("id")?.as_u64()?,
        tab_id: text("tab_id"),
        tab_name: text("tab_name"),
        cwd: text("pane_cwd"),
        root_pid: entry
            .get("terminal_pid")
            .and_then(Value::as_i64)
            .filter(|pid| *pid > 0),
    })
}

fn parse_pane_roots(output: &str) -> HashMap<(String, u64), i64> {
    let mut roots: HashMap<(String, u64), Option<i64>> = HashMap::new();
    for line in output.lines() {
        let mut fields = line.split('\t');
        let (Some(session), Some(pane), Some(pid)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Ok(pane), Ok(pid)) = (pane.parse(), pid.trim().parse::<i64>()) else {
            continue;
        };
        // 같은 pane에 후보가 둘 이상이면 어느 것도 고르지 않는다
        roots
            .entry((session.to_string(), pane))
            .and_modify(|root| *root = None)
            .or_insert(Some(pid));
    }
    roots
        .into_iter()
        .filter_map(|(key, root)| Some((key, root?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use kanvibe_ai::AiSessionProvider;
    use kanvibe_process::exec::ExecGitError;

    use super::*;
    use crate::test_support::ScriptedShellRunner;

    const LSTART: &str = "Mon Dec  9 10:00:00 2026";

    /// `kv-a` 세션 탭 1에 claude pane(terminal_0)과 셸 pane(terminal_1)이 있다
    fn respond_with_two_panes(runner: &ScriptedShellRunner) {
        runner.respond_when_contains("list-sessions", "kv-a\n");
        let panes = r#"[
            {"id": 0, "is_plugin": false, "tab_id": 1, "tab_name": "agent", "pane_cwd": "/repo/a"},
            {"id": 1, "is_plugin": false, "tab_id": 1, "tab_name": "agent", "pane_cwd": "/repo/a"},
            {"id": 2, "is_plugin": true, "tab_id": 1, "tab_name": "agent"}
        ]"#;
        runner.respond_when_contains(
            "action list-panes",
            &format!("{SESSION_SECTION_HEAD}kv-a\n{panes}\n"),
        );
        runner.respond_when_contains("kanvibe-zellij-pane-roots", "kv-a\t0\t100\nkv-a\t1\t200\n");
        let tables = format!(
            "@@kanvibe-root 100\n100 1 100 300 pts/4 {LSTART} zsh -zsh\n110 100 300 300 pts/4 {LSTART} claude claude\n@@kanvibe-root 200\n200 1 200 200 pts/5 {LSTART} zsh -zsh\n"
        );
        runner.respond_when_contains("kanvibe-pane-processes", &tables);
    }

    #[test]
    fn a_claude_pane_in_a_zellij_session_becomes_a_running_agent_pane_with_its_tab() {
        let runner = ScriptedShellRunner::new();
        respond_with_two_panes(&runner);

        let panes = list_zellij_agent_panes(runner.as_ref(), None);

        assert_eq!(
            panes,
            vec![RunningAgentPane {
                pane_id: Some("terminal_0".into()),
                ssh_host: None,
                provider: AiSessionProvider::Claude,
                worktree_path: "/repo/a".into(),
                session_name: "kv-a".into(),
                window_id: "1".into(),
                window_name: "agent".into(),
            }]
        );
    }

    #[test]
    fn a_pane_with_two_root_candidates_is_skipped_rather_than_guessed() {
        let roots = parse_pane_roots("kv-a\t0\t100\nkv-a\t0\t101\nkv-a\t1\t200\n");
        assert_eq!(roots.get(&("kv-a".to_string(), 0)), None);
        assert_eq!(roots.get(&("kv-a".to_string(), 1)), Some(&200));
    }

    /// 가짜 `/proc`에 zellij 서버 하나와 그 pane 셸 하나를 둔다
    fn add_fake_zellij_server(
        proc_root: &std::path::Path,
        server: u32,
        socket: &str,
        pane_shell: u32,
    ) {
        let server_dir = proc_root.join(server.to_string());
        std::fs::create_dir_all(server_dir.join("task").join(server.to_string())).unwrap();
        std::fs::write(server_dir.join("comm"), "zellij\n").unwrap();
        std::fs::write(
            server_dir.join("cmdline"),
            format!("zellij\0--server\0{socket}\0"),
        )
        .unwrap();
        std::fs::write(
            server_dir
                .join("task")
                .join(server.to_string())
                .join("children"),
            format!("{pane_shell} "),
        )
        .unwrap();
        let shell_dir = proc_root.join(pane_shell.to_string());
        std::fs::create_dir_all(&shell_dir).unwrap();
        std::fs::write(shell_dir.join("comm"), "zsh\n").unwrap();
        std::fs::write(
            shell_dir.join("environ"),
            "HOME=/home/u\0ZELLIJ_SESSION_NAME=kv-a\0ZELLIJ_PANE_ID=0\0",
        )
        .unwrap();
    }

    #[test]
    fn pane_roots_come_only_from_servers_on_this_environments_socket_folder() {
        let root = tempfile::tempdir().unwrap();
        let proc_root = root.path().join("proc");
        // 다른 런타임 폴더(다른 격리 환경이나 다른 사용자 설정)의 서버가 같은 세션 이름을 써도 섞이지 않아야 한다
        add_fake_zellij_server(
            &proc_root,
            10,
            "/run/mine/zellij/contract_version_1/kv-a",
            100,
        );
        add_fake_zellij_server(
            &proc_root,
            20,
            "/run/other/zellij/contract_version_1/kv-a",
            200,
        );

        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(ZELLIJ_PANE_ROOTS_SCRIPT)
            .arg("kanvibe-zellij-pane-roots")
            .arg(&proc_root)
            .env_remove("ZELLIJ_SOCKET_DIR")
            .env("XDG_RUNTIME_DIR", "/run/mine")
            .output()
            .unwrap();

        assert_eq!(String::from_utf8_lossy(&output.stdout), "kv-a\t0\t100\n");
    }

    #[test]
    fn no_zellij_on_the_host_is_an_empty_list() {
        let runner = ScriptedShellRunner::new();
        runner.respond(|_, _| Some(Err(ExecGitError::new("zellij: command not found"))));
        assert!(list_zellij_agent_panes(runner.as_ref(), None).is_empty());
        assert_eq!(runner.calls().len(), 1);
    }
}
