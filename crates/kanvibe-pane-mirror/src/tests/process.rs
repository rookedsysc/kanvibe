//! 미러 자식 프로세스를 실제 `sh`로 띄워 확인한다. tmux·ssh는 띄우지 않는다

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use kanvibe_process::shell_environment::ShellPlatform;
use kanvibe_process::ssh_config::SshConfigReader;
use kanvibe_terminal::environment::TerminalHostEnvironment;

use crate::ports::MirrorProcessSpawner;
use crate::process::{SystemMirrorProcessSpawner, WatchedProcess};

/// 서버 런타임 값이 섞인 부모 환경에서 만든 실행기
fn spawner_with_server_environment() -> SystemMirrorProcessSpawner {
    spawner_with_server_environment_on_path("/usr/bin:/bin")
}

/// `PATH`만 바꾼 실행기. 미러 명령의 `sh`를 다른 셸로 바꿔 시험할 때 쓴다
fn spawner_with_server_environment_on_path(path: &str) -> SystemMirrorProcessSpawner {
    let parent: BTreeMap<String, String> = [
        ("HOME", "/tmp"),
        ("PATH", path),
        ("SHELL", "/bin/sh"),
        ("PORT", "9736"),
        ("HOST", "0.0.0.0"),
        ("NODE_ENV", "production"),
        ("KANVIBE_APP_DATA_DIR", "/tmp/kanvibe-app-data"),
        ("KANVIBE_QA_MODE", "1"),
        ("MIRROR_VISIBLE_MARKER", "kept"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value.to_string()))
    .collect();
    let environment =
        TerminalHostEnvironment::from_parent_environment(&parent, ShellPlatform::Other, "/tmp");
    SystemMirrorProcessSpawner::new(
        Arc::new(environment),
        Arc::new(SshConfigReader::new("/nonexistent-home")),
    )
}

fn read_all(command: &str) -> String {
    let mut process = spawner_with_server_environment()
        .spawn(command, None)
        .unwrap();
    let mut output = String::new();
    process.stdout.read_to_string(&mut output).unwrap();
    process.control.wait_for_exit();
    output
}

#[test]
fn server_runtime_variables_never_reach_mirror_child_processes() {
    let output = read_all("env");

    for key in [
        "PORT",
        "HOST",
        "NODE_ENV",
        "KANVIBE_APP_DATA_DIR",
        "KANVIBE_QA_MODE",
    ] {
        assert!(
            !output
                .lines()
                .any(|line| line.starts_with(&format!("{key}="))),
            "{key} leaked: {output}"
        );
    }
    assert!(
        output
            .lines()
            .any(|line| line == "MIRROR_VISIBLE_MARKER=kept")
    );
}

#[test]
fn child_stderr_is_drained_so_a_full_pipe_never_stalls_the_stream() {
    // 읽지 않는 파이프라면 64KB에서 차서 자식이 stderr 쓰기에 멈추고 stdout도 오지 않는다
    let output = read_all("head -c 262144 /dev/zero >&2; echo stream-alive");

    assert_eq!(output, "stream-alive\n");
}

#[test]
fn terminating_a_mirror_stops_its_whole_process_group() {
    let process = spawner_with_server_environment()
        .spawn("sleep 30 & wait", None)
        .unwrap();
    let watched = WatchedProcess::start(process, |_| {}, || {});

    watched.stop();

    assert!(watched.wait_for_exit(Duration::from_secs(5)));
}

/// 지금 스레드에서 SIGTERM을 막는다. macOS GCD 워커처럼 신호를 막은 스레드에서 띄우는 상황을 만든다
fn block_sigterm_on_current_thread() {
    // SAFETY: 지역 sigset_t를 초기화해 이 테스트 스레드의 마스크에만 더한다
    unsafe {
        let mut signals: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        libc::sigaddset(&mut signals, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
    }
}

/// bash를 `sh`라는 이름으로 둔 디렉터리. macOS의 `/bin/sh`(bash)처럼 물려받은 신호 마스크를 그대로 두는 셸이다.
/// Linux의 dash는 시작할 때 마스크를 스스로 비워 이 문제를 가린다
fn directory_with_bash_as_sh() -> std::path::PathBuf {
    let directory =
        std::env::temp_dir().join(format!("kanvibe-mirror-bash-as-sh-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let link = directory.join("sh");
    if !link.exists() {
        std::os::unix::fs::symlink("/bin/bash", &link).unwrap();
    }
    directory
}

#[test]
fn a_mirror_spawned_from_a_thread_that_blocks_sigterm_still_dies_on_sigterm() {
    let bash_directory = directory_with_bash_as_sh();
    let path = format!("{}:/usr/bin:/bin", bash_directory.display());
    // 자식이 자기에게 SIGTERM을 보낸다. 막힌 마스크를 물려받았다면 살아남아 다음 줄을 출력한다
    let output = std::thread::spawn(move || {
        block_sigterm_on_current_thread();
        let mut process = spawner_with_server_environment_on_path(&path)
            .spawn("kill -TERM $$; echo survived-sigterm", None)
            .unwrap();
        let mut output = String::new();
        process.stdout.read_to_string(&mut output).unwrap();
        process.control.wait_for_exit();
        output
    })
    .join()
    .unwrap();
    std::fs::remove_dir_all(&bash_directory).unwrap();

    assert_eq!(output, "");
}

#[test]
fn a_mirror_that_ignores_sigterm_is_killed_after_the_grace_period() {
    let process = spawner_with_server_environment()
        .spawn("trap '' TERM; echo ready; sleep 30 & wait", None)
        .unwrap();
    let (ready_sender, ready_receiver) = std::sync::mpsc::channel();
    let watched = WatchedProcess::start(
        process,
        move |_| {
            let _ = ready_sender.send(());
        },
        || {},
    );
    // trap이 걸리기 전에 보낸 SIGTERM은 그대로 듣기 때문에, 무시하기 시작한 뒤에 멈춘다
    ready_receiver.recv_timeout(Duration::from_secs(5)).unwrap();

    watched.stop();

    assert!(watched.wait_for_exit(Duration::from_secs(5)));
}
