//! pane 셸 `PATH` 맨 앞에 둘 `codex` 래퍼 폴더(CLAUDE.md 승인 예외 "pane 셸 PATH의 codex 래퍼").
//!
//! 폴더는 앱 데이터 폴더 아래 `shims/`이고, 그 안의 `codex`는 앱과 함께 배포한 `kanvibe-codex-shim`을 가리키는 링크다.
//! 래퍼를 켜고 끄는 상태는 이 링크가 있는지로만 정한다. 새 pane을 띄울 때 링크가 있으면 그 pane의 자식 환경에만 폴더를 붙이고,
//! 프로세스 전역 환경이나 사용자 셸 파일은 건드리지 않는다.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const CODEX_SHIM_DIRECTORY_NAME: &str = "shims";
pub const BUNDLED_CODEX_SHIM_FILE_NAME: &str = "kanvibe-codex-shim";
const SHIM_COMMAND_NAME: &str = "codex";

pub fn codex_shim_directory(app_data_directory: &Path) -> PathBuf {
    app_data_directory.join(CODEX_SHIM_DIRECTORY_NAME)
}

/// 래퍼 링크가 있는지. 가리키는 파일이 없어진 링크도 있는 것으로 보지 않는다
pub fn is_codex_shim_installed(shim_directory: &Path) -> bool {
    shim_directory.join(SHIM_COMMAND_NAME).is_file()
}

/// 앱 실행 파일과 함께 배포한 래퍼. 개발 빌드와 macOS 번들은 같은 폴더, Linux 설치는 `<prefix>/lib/kanvibe`다
pub fn find_bundled_codex_shim(app_executable: &Path) -> Option<PathBuf> {
    let executable_directory = app_executable.parent()?;
    [
        executable_directory.join(BUNDLED_CODEX_SHIM_FILE_NAME),
        executable_directory
            .join("../lib/kanvibe")
            .join(BUNDLED_CODEX_SHIM_FILE_NAME),
    ]
    .into_iter()
    .find(|candidate| candidate.is_file())
}

/// 설정에 맞춰 링크를 만들거나 지운다. 켜져 있어도 배포한 래퍼가 없으면 링크를 지워 원래 codex가 실행되게 한다
pub fn apply_codex_shim_setting(
    shim_directory: &Path,
    bundled_shim: Option<&Path>,
    is_enabled: bool,
) -> std::io::Result<()> {
    match bundled_shim.filter(|_| is_enabled) {
        Some(bundled_shim) => install_codex_shim(shim_directory, bundled_shim),
        None => remove_codex_shim(shim_directory),
    }
}

/// 링크를 임시 이름으로 만든 뒤 옮겨, 이미 떠 있는 셸이 링크가 잠깐 없는 순간을 보지 않게 한다
fn install_codex_shim(shim_directory: &Path, bundled_shim: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(shim_directory)?;
    let link = shim_directory.join(SHIM_COMMAND_NAME);
    let temporary = shim_directory.join(format!(".{SHIM_COMMAND_NAME}.{}", std::process::id()));
    let _ = std::fs::remove_file(&temporary);
    std::os::unix::fs::symlink(bundled_shim, &temporary)?;
    std::fs::rename(&temporary, &link)
}

fn remove_codex_shim(shim_directory: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(shim_directory.join(SHIM_COMMAND_NAME)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_creates_and_removes_the_codex_link() {
        let root = tempfile::tempdir().unwrap();
        let bundled = root.path().join("bin").join(BUNDLED_CODEX_SHIM_FILE_NAME);
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::fs::write(&bundled, "#!/bin/sh\n").unwrap();
        let shims = codex_shim_directory(&root.path().join("data"));

        apply_codex_shim_setting(&shims, Some(&bundled), true).unwrap();
        assert!(is_codex_shim_installed(&shims));
        assert_eq!(std::fs::read_link(shims.join("codex")).unwrap(), bundled);
        apply_codex_shim_setting(&shims, Some(&bundled), true).unwrap();
        assert!(is_codex_shim_installed(&shims));

        apply_codex_shim_setting(&shims, Some(&bundled), false).unwrap();
        assert!(!is_codex_shim_installed(&shims));
        apply_codex_shim_setting(&shims, None, true).unwrap();
        assert!(!is_codex_shim_installed(&shims));
    }

    #[test]
    fn the_bundled_shim_is_found_next_to_the_app_or_in_lib() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("bin/kanvibe");
        let installed = root
            .path()
            .join("lib/kanvibe")
            .join(BUNDLED_CODEX_SHIM_FILE_NAME);
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::create_dir_all(app.parent().unwrap()).unwrap();
        assert_eq!(find_bundled_codex_shim(&app), None);
        std::fs::write(&installed, "").unwrap();
        assert_eq!(
            find_bundled_codex_shim(&app).map(|path| std::fs::canonicalize(path).unwrap()),
            Some(std::fs::canonicalize(&installed).unwrap())
        );
        let beside = root.path().join("bin").join(BUNDLED_CODEX_SHIM_FILE_NAME);
        std::fs::write(&beside, "").unwrap();
        assert_eq!(find_bundled_codex_shim(&app), Some(beside));
    }
}
