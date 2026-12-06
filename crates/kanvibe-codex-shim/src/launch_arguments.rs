//! codex 인자를 보고 어떻게 실행할지 정한다.
//!
//! 대화형 TUI 실행만 중계 대상이다. 원격 모드는 권한 인자를 버리거나 거부하므로 그런 실행은 `--no-daemon`으로 돌리고,
//! 사용자가 연결 방식을 직접 고른 실행과 비대화형 하위 명령은 손대지 않는다. 판정이 애매하면 손대지 않는 쪽을 고른다.

use std::ffi::{OsStr, OsString};

/// 실제 codex를 실행하는 방식
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    /// pane 중계기를 거쳐 공유 데몬에 붙는다(B)
    Relay,
    /// 데몬 없이 TUI 자체 서버로 실행한다(A)
    NoDaemon,
    /// 원래 인자 그대로 실행한다
    Passthrough,
}

/// 값을 하나 받는 옵션. 이 옵션 다음 인자는 하위 명령이나 프롬프트가 아니다
const VALUE_OPTIONS: [&str; 19] = [
    "-c",
    "--config",
    "--enable",
    "--disable",
    "--remote",
    "--remote-auth-token-env",
    "--env",
    "-m",
    "--model",
    "--local-provider",
    "-p",
    "--profile",
    "-s",
    "--sandbox",
    "-C",
    "--cd",
    "--add-dir",
    "-a",
    "--ask-for-approval",
];

/// 값을 여러 개 받는 옵션. 다음 옵션이 나올 때까지 값이다
const MULTI_VALUE_OPTIONS: [&str; 2] = ["-i", "--image"];

/// 원격 모드가 받지 않는 권한 인자
const PERMISSION_OPTIONS: [&str; 12] = [
    "-s",
    "--sandbox",
    "-a",
    "--ask-for-approval",
    "-p",
    "--profile",
    "--yolo",
    "--full-auto",
    "--approve-for-me",
    "--dangerously-bypass-approvals-and-sandbox",
    "--add-dir",
    "--worktree",
];

/// 사용자가 연결 방식을 직접 고른 인자와 TUI를 띄우지 않는 인자
const PASSTHROUGH_OPTIONS: [&str; 7] = [
    "--remote",
    "--no-daemon",
    "--cloud",
    "-h",
    "--help",
    "-V",
    "--version",
];

/// TUI로 대화를 이어 가는 하위 명령. 이 밖의 하위 명령은 비대화형이거나 원격 모드를 쓰지 않는다
const RELAY_SUBCOMMANDS: [&str; 2] = ["resume", "fork"];

/// `-c key=value`의 key 중 권한을 바꾸는 것
const PERMISSION_CONFIG_PREFIXES: [&str; 5] = [
    "sandbox",
    "approval_policy",
    "profile",
    "permissions",
    "default_permissions",
];

pub fn classify_launch_arguments(arguments: &[OsString]) -> LaunchMode {
    let mut has_permission_option = false;
    let mut has_positional = false;
    let mut index = 0;
    while index < arguments.len() {
        let Some(argument) = arguments[index].to_str() else {
            return LaunchMode::Passthrough;
        };
        if argument == "--" {
            break;
        }
        let (name, inline_value) = split_inline_value(argument);
        if PASSTHROUGH_OPTIONS.contains(&name) {
            return LaunchMode::Passthrough;
        }
        if PERMISSION_OPTIONS.contains(&name) || is_permission_config(&arguments[index..]) {
            has_permission_option = true;
        }
        if MULTI_VALUE_OPTIONS.contains(&name) {
            index += 1;
            while index < arguments.len() && !starts_with_dash(&arguments[index]) {
                index += 1;
            }
            continue;
        }
        if VALUE_OPTIONS.contains(&name) {
            index += if inline_value.is_some() { 1 } else { 2 };
            continue;
        }
        let is_first_positional = !argument.starts_with('-') && !has_positional;
        if is_first_positional && is_unknown_subcommand(argument) {
            return LaunchMode::Passthrough;
        }
        has_positional |= !argument.starts_with('-');
        index += 1;
    }
    interactive_mode(has_permission_option)
}

/// 첫 위치 인자가 대화형 하위 명령도 프롬프트도 아닌지. 소문자 한 단어는 새 하위 명령일 수 있으므로 손대지 않는다.
/// 대화형 하위 명령 뒤의 옵션도 권한 인자일 수 있어 판정은 끝까지 이어 간다
fn is_unknown_subcommand(argument: &str) -> bool {
    let looks_like_subcommand = argument
        .chars()
        .all(|character| character.is_ascii_lowercase() || character == '-');
    looks_like_subcommand && !RELAY_SUBCOMMANDS.contains(&argument)
}

fn interactive_mode(has_permission_option: bool) -> LaunchMode {
    if has_permission_option {
        LaunchMode::NoDaemon
    } else {
        LaunchMode::Relay
    }
}

fn split_inline_value(argument: &str) -> (&str, Option<&str>) {
    match argument.split_once('=') {
        Some((name, value)) if name.starts_with("--") => (name, Some(value)),
        _ => (argument, None),
    }
}

fn starts_with_dash(argument: &OsStr) -> bool {
    argument.to_str().is_some_and(|text| text.starts_with('-'))
}

/// `-c key=value` 또는 `--config=key=value`가 권한을 바꾸는지
fn is_permission_config(rest: &[OsString]) -> bool {
    let Some(argument) = rest[0].to_str() else {
        return false;
    };
    let assignment = match argument {
        "-c" | "--config" => rest.get(1).and_then(|value| value.to_str()),
        _ => argument.strip_prefix("--config="),
    };
    let Some(key) = assignment.and_then(|assignment| assignment.split('=').next()) else {
        return false;
    };
    let key = key.trim();
    PERMISSION_CONFIG_PREFIXES.iter().any(|prefix| {
        key == *prefix
            || key.starts_with(&format!("{prefix}."))
            || key.starts_with(&format!("{prefix}_"))
    })
}

/// 중계 소켓으로 붙는 인자. 하위 명령보다 앞에 둬도 `resume`·`fork`가 같은 옵션을 받는다
pub fn with_remote_socket(arguments: &[OsString], socket_path: &str) -> Vec<OsString> {
    let mut launched = vec![
        OsString::from("--remote"),
        OsString::from(format!("unix://{socket_path}")),
    ];
    launched.extend(arguments.iter().cloned());
    launched
}

pub fn with_no_daemon(arguments: &[OsString]) -> Vec<OsString> {
    let mut launched = vec![OsString::from("--no-daemon")];
    launched.extend(arguments.iter().cloned());
    launched
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classify(arguments: &[&str]) -> LaunchMode {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        classify_launch_arguments(&arguments)
    }

    #[test]
    fn interactive_runs_go_through_the_relay() {
        assert_eq!(classify(&[]), LaunchMode::Relay);
        assert_eq!(classify(&["resume", "0199-abc"]), LaunchMode::Relay);
        assert_eq!(classify(&["fork", "0199-abc"]), LaunchMode::Relay);
        assert_eq!(
            classify(&["-m", "gpt-5", "fix the failing test"]),
            LaunchMode::Relay
        );
        assert_eq!(
            classify(&["-c", "model=\"o3\"", "resume", "--last"]),
            LaunchMode::Relay
        );
        assert_eq!(
            classify(&["-i", "a.png", "b.png", "--search"]),
            LaunchMode::Relay
        );
    }

    #[test]
    fn permission_arguments_fall_back_to_no_daemon() {
        for arguments in [
            &["-s", "read-only"][..],
            &["-a", "never"],
            &["-p", "work"],
            &["--yolo"],
            &["--dangerously-bypass-approvals-and-sandbox"],
            &["-c", "sandbox_mode=\"danger-full-access\""],
            &["--config=approval_policy=\"never\""],
            &["--add-dir", "/tmp"],
            &["--worktree"],
            &["resume", "--last", "-s", "read-only"],
        ] {
            assert_eq!(classify(arguments), LaunchMode::NoDaemon, "{arguments:?}");
        }
    }

    #[test]
    fn explicit_connections_and_non_interactive_commands_pass_through() {
        for arguments in [
            &["--remote", "ws://127.0.0.1:4500"][..],
            &["--remote=unix://"],
            &["--no-daemon"],
            &["exec", "ls"],
            &["review"],
            &["login"],
            &["--help"],
            &["--version"],
            &["-s", "read-only", "exec", "ls"],
            &["hello"],
        ] {
            assert_eq!(
                classify(arguments),
                LaunchMode::Passthrough,
                "{arguments:?}"
            );
        }
    }

    #[test]
    fn the_relay_socket_goes_before_the_original_arguments() {
        let arguments = vec![OsString::from("resume"), OsString::from("id")];
        assert_eq!(
            with_remote_socket(&arguments, "/run/r/relay.sock"),
            ["--remote", "unix:///run/r/relay.sock", "resume", "id"].map(OsString::from)
        );
        assert_eq!(
            with_no_daemon(&arguments),
            ["--no-daemon", "resume", "id"].map(OsString::from)
        );
    }
}
