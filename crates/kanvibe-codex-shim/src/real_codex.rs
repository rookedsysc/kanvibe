//! 래퍼 자신을 건너뛰고 `PATH`에서 실제 codex 실행 파일을 찾고, 그 버전이 데몬 연결 옵션을 받는지 확인한다.

use std::ffi::OsStr;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// 셸이 실행 파일을 찾지 못했을 때와 같은 종료 코드
pub const COMMAND_NOT_FOUND_EXIT_CODE: i32 = 127;
pub const COMMAND_NOT_FOUND_MESSAGE: &str = "codex: command not found";

const HELP_TIMEOUT: Duration = Duration::from_secs(5);
/// 데몬 기동은 패키지를 처음 풀 때 몇 초 걸린다. 그보다 늦으면 데몬 없이 실행한다
const DAEMON_START_TIMEOUT: Duration = Duration::from_secs(15);

/// `PATH` 순서대로 `codex`를 찾는다. 래퍼 자신(같은 실행 파일이나 래퍼 폴더)은 건너뛴다
pub fn find_real_codex(
    path_value: Option<&OsStr>,
    shim_executable: Option<&Path>,
) -> Option<PathBuf> {
    let shim_identity = shim_executable.and_then(|path| std::fs::canonicalize(path).ok());
    let path_value = path_value?;
    std::env::split_paths(path_value)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| directory.join("codex"))
        .find(|candidate| {
            let Ok(identity) = std::fs::canonicalize(candidate) else {
                return false;
            };
            Some(&identity) != shim_identity.as_ref() && is_executable_file(&identity)
        })
}

fn is_executable_file(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// 실제 codex가 `--remote`와 `--no-daemon`을 받는지. `--help` 결과를 실행 파일 경로와 수정 시각으로 캐시한다
pub fn supports_daemon_options(real_codex: &Path, cache_file: Option<&Path>) -> bool {
    let Some(stamp) = executable_stamp(real_codex) else {
        return false;
    };
    if let Some(cached) = cache_file.and_then(|file| read_cached_support(file, &stamp)) {
        return cached;
    }
    let supports = read_help_text(real_codex)
        .is_some_and(|help| help.contains("--no-daemon") && help.contains("--remote"));
    if let Some(file) = cache_file {
        write_cached_support(file, &stamp, supports);
    }
    supports
}

fn executable_stamp(path: &Path) -> Option<Value> {
    let identity = std::fs::canonicalize(path).ok()?;
    let metadata = std::fs::metadata(&identity).ok()?;
    Some(json!({
        "path": identity.to_string_lossy(),
        "modifiedSeconds": metadata.mtime(),
        "modifiedNanoseconds": metadata.mtime_nsec(),
        "size": metadata.size(),
    }))
}

fn read_cached_support(file: &Path, stamp: &Value) -> Option<bool> {
    let cached: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    (cached.get("executable") == Some(stamp))
        .then(|| cached.get("supportsDaemonOptions").and_then(Value::as_bool))
        .flatten()
}

/// 캐시는 다음 실행을 빠르게 할 뿐이라 쓰기 실패는 무시한다
fn write_cached_support(file: &Path, stamp: &Value, supports: bool) {
    let Some(directory) = file.parent() else {
        return;
    };
    let _ = std::fs::create_dir_all(directory);
    let temporary = file.with_extension(format!("tmp-{}", std::process::id()));
    let body = json!({ "executable": stamp, "supportsDaemonOptions": supports }).to_string();
    if std::fs::write(&temporary, body).is_ok() && std::fs::rename(&temporary, file).is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// 출력이 크지 않은 `--help`라 파이프가 차서 멈추지 않는다. 늦으면 지원하지 않는 것으로 본다
fn read_help_text(real_codex: &Path) -> Option<String> {
    let mut command = Command::new(real_codex);
    command.arg("--help").stdout(Stdio::piped());
    let output = run_with_timeout(command, HELP_TIMEOUT)?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// codex가 직접 실행할 때처럼 계정의 공유 데몬을 띄운다. 이미 떠 있으면 아무것도 하지 않는다
pub fn start_daemon(real_codex: &Path) -> bool {
    let mut command = Command::new(real_codex);
    command
        .args(["app-server", "daemon", "start"])
        .stdout(Stdio::null());
    run_with_timeout(command, DAEMON_START_TIMEOUT).is_some_and(|output| output.status.success())
}

/// 늦으면 프로세스를 끝내고 `None`이다
fn run_with_timeout(mut command: Command, timeout: Duration) -> Option<std::process::Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    child.wait_with_output().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_executable(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn the_first_codex_after_the_shim_folder_is_the_real_one() {
        let root = tempfile::tempdir().unwrap();
        let shim_directory = root.path().join("shims");
        let shim = root.path().join("kanvibe-codex-shim");
        write_executable(&shim, "#!/bin/sh\n");
        std::fs::create_dir_all(&shim_directory).unwrap();
        std::os::unix::fs::symlink(&shim, shim_directory.join("codex")).unwrap();
        let first = root.path().join("a");
        std::fs::create_dir_all(&first).unwrap();
        let second = root.path().join("b");
        write_executable(&second.join("codex"), "#!/bin/sh\n");
        let path_value = std::env::join_paths([&shim_directory, &first, &second]).unwrap();

        let found = find_real_codex(Some(&path_value), Some(&shim_directory.join("codex")));

        assert_eq!(found, Some(second.join("codex")));
    }

    #[test]
    fn no_codex_anywhere_is_not_found() {
        let root = tempfile::tempdir().unwrap();
        let path_value = std::env::join_paths([root.path()]).unwrap();
        assert_eq!(find_real_codex(Some(&path_value), None), None);
        assert_eq!(find_real_codex(None, None), None);
        assert_eq!(COMMAND_NOT_FOUND_EXIT_CODE, 127);
    }

    #[test]
    fn daemon_option_support_is_read_once_from_help_and_cached() {
        let root = tempfile::tempdir().unwrap();
        let codex = root.path().join("bin/codex");
        let counter = root.path().join("runs");
        write_executable(
            &codex,
            &format!(
                "#!/bin/sh\necho run >> '{}'\necho '      --remote <ADDR>'\necho '      --no-daemon'\n",
                counter.display()
            ),
        );
        let cache = root.path().join("cache/support.json");

        assert!(supports_daemon_options(&codex, Some(&cache)));
        assert!(supports_daemon_options(&codex, Some(&cache)));
        assert_eq!(
            std::fs::read_to_string(&counter).unwrap().lines().count(),
            1
        );

        let old = root.path().join("bin/old-codex");
        write_executable(&old, "#!/bin/sh\necho 'Usage: codex [OPTIONS]'\n");
        assert!(!supports_daemon_options(&old, None));
    }
}
