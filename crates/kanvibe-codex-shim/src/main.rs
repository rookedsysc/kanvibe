//! `codex` 래퍼 실행 파일. 실행 방식을 고르고 실제 codex로 `exec`한다.
//!
//! 어떤 판정이나 준비가 실패해도 사용자가 친 명령은 실행되어야 하므로, 실패는 모두 원래 인자로 실제 codex를 실행하는 쪽으로 떨어진다.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use kanvibe_codex_shim::launch_arguments::{
    LaunchMode, classify_launch_arguments, with_no_daemon, with_remote_socket,
};
use kanvibe_codex_shim::real_codex::{
    COMMAND_NOT_FOUND_EXIT_CODE, COMMAND_NOT_FOUND_MESSAGE, find_real_codex, start_daemon,
    supports_daemon_options,
};
use kanvibe_codex_shim::relay::{bind_relay, connectable_socket, is_process_alive, serve_relay};
use kanvibe_codex_shim::relay_connection::{choose_relay_directory, relay_socket_path};

/// 래퍼가 자기 자신을 중계기로 다시 실행할 때 쓰는 숨은 첫 인자
const RELAY_COMMAND: &str = "__kanvibe_codex_relay";

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if arguments
        .first()
        .is_some_and(|first| first == RELAY_COMMAND)
    {
        return run_relay_command(&arguments[1..]);
    }
    let shim_executable = std::env::current_exe().ok();
    let path_value = std::env::var_os("PATH");
    let Some(real_codex) = find_real_codex(path_value.as_deref(), shim_executable.as_deref())
    else {
        eprintln!("{COMMAND_NOT_FOUND_MESSAGE}");
        return ExitCode::from(COMMAND_NOT_FOUND_EXIT_CODE as u8);
    };
    let launched_arguments =
        choose_launch_arguments(&arguments, &real_codex, shim_executable.as_deref());
    let error = Command::new(&real_codex)
        .arg0("codex")
        .args(&launched_arguments)
        .exec();
    eprintln!("codex: {error}");
    ExitCode::from(126)
}

fn choose_launch_arguments(
    arguments: &[OsString],
    real_codex: &Path,
    shim_executable: Option<&Path>,
) -> Vec<OsString> {
    let mode = classify_launch_arguments(arguments);
    if mode == LaunchMode::Passthrough
        || !supports_daemon_options(real_codex, support_cache_file().as_deref())
    {
        return arguments.to_vec();
    }
    if mode == LaunchMode::NoDaemon {
        return with_no_daemon(arguments);
    }
    let daemon_socket =
        daemon_socket_path().and_then(|socket| listening_daemon_socket(real_codex, &socket));
    let started_relay = shim_executable
        .zip(daemon_socket)
        .and_then(|(shim, socket)| start_relay(shim, &socket));
    match started_relay {
        Some(relay_socket) => with_remote_socket(arguments, &relay_socket.to_string_lossy()),
        None => with_no_daemon(arguments),
    }
}

/// 계정의 공유 app-server 데몬 소켓. `CODEX_HOME`이 있으면 그 아래다
fn daemon_socket_path() -> Option<PathBuf> {
    let codex_home = std::env::var_os("CODEX_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")))?;
    Some(codex_home.join("app-server-control/app-server-control.sock"))
}

/// 연결을 받는 데몬 소켓의 실제 경로. 꺼져 있으면 codex처럼 한 번 띄워 본다
fn listening_daemon_socket(real_codex: &Path, socket: &Path) -> Option<PathBuf> {
    connectable_socket(socket).or_else(|| {
        start_daemon(real_codex)
            .then(|| connectable_socket(socket))
            .flatten()
    })
}

/// 중계기를 TUI와 떨어진 프로세스로 띄우고 소켓이 열리면 그 경로를 돌려준다.
/// 중계기는 소켓을 연 뒤 한 번 더 갈라져 부모를 끝내므로, 여기서 기다리는 프로세스가 끝나면 소켓이 준비된 것이다
fn start_relay(shim_executable: &Path, daemon_socket: &Path) -> Option<PathBuf> {
    // 소켓 경로가 너무 긴 루트는 건너뛴다. 바인드가 실패하면 데몬 없이 실행하게 되기 때문이다
    let roots = [
        std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
        std::env::var_os("TMPDIR").map(PathBuf::from),
        Some(PathBuf::from("/tmp")),
    ];
    let relay_directory = choose_relay_directory(&roots, &relay_id())?;
    let status = Command::new(shim_executable)
        .arg(RELAY_COMMAND)
        .arg(&relay_directory)
        .arg(daemon_socket)
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    let socket = relay_socket_path(&relay_directory);
    (status.success() && socket.exists()).then_some(socket)
}

/// Unix 소켓 경로 길이 제한(macOS 104바이트)을 넘지 않도록 짧은 id를 쓴다
fn relay_id() -> String {
    let nanoseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    format!("{:x}{:05x}", std::process::id(), nanoseconds & 0xfffff)
}

fn support_cache_file() -> Option<PathBuf> {
    let cache_home = std::env::var_os("XDG_CACHE_HOME")
        .filter(|directory| !directory.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(cache_home.join("kanvibe/codex-shim-support.json"))
}

/// `<중계 폴더> <데몬 소켓> <TUI pid>`. 소켓을 연 뒤 갈라져 자식이 TUI가 끝날 때까지 중계한다
fn run_relay_command(arguments: &[OsString]) -> ExitCode {
    let [relay_directory, daemon_socket, tui_pid] = arguments else {
        return ExitCode::FAILURE;
    };
    let relay_directory = PathBuf::from(relay_directory);
    let Some(tui_pid) = tui_pid.to_str().and_then(|pid| pid.parse::<i32>().ok()) else {
        return ExitCode::FAILURE;
    };
    let Ok(listener) = bind_relay(&relay_directory) else {
        let _ = std::fs::remove_dir_all(&relay_directory);
        return ExitCode::FAILURE;
    };
    // SAFETY: 스레드를 만들기 전이라 fork 뒤 자식에서 표준 라이브러리를 써도 안전하다
    match unsafe { libc::fork() } {
        -1 => {
            let _ = std::fs::remove_dir_all(&relay_directory);
            return ExitCode::FAILURE;
        }
        0 => {}
        _ => return ExitCode::SUCCESS,
    }
    // SAFETY: 새 세션을 만들어 터미널의 신호와 끊는다
    unsafe { libc::setsid() };
    let should_continue = || is_process_alive(tui_pid);
    let _ = serve_relay(
        listener,
        &relay_directory,
        Path::new(daemon_socket),
        &should_continue,
    );
    let _ = std::fs::remove_dir_all(&relay_directory);
    ExitCode::SUCCESS
}
