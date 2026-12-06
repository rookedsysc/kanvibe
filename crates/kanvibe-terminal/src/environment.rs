//! 터미널 계층이 쓰는 호스트 환경. 앱이 시작할 때 한 번 만들어 넘기고, 이 crate의 다른 모듈은 프로세스 환경을 직접 읽지 않는다.
//! 자식 프로세스·PTY에는 [`TerminalHostEnvironment::shell_environment`]만 넘긴다. 이 값은 `PORT`, `HOST`, `NODE_ENV`,
//! `KANVIBE_*`를 걷어 낸 로컬 셸 환경이다(CLAUDE.md 런타임 환경 규칙).

use std::path::PathBuf;

use kanvibe_process::shell_environment::{
    ShellEnvironment, ShellPlatform, create_local_shell_environment, current_user_home_directory,
    merge_shell_path_entries,
};

use crate::codex_shim::is_codex_shim_installed;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalHostEnvironment {
    /// TS `process.env.HOME || "/"`에서 쓰는 홈. HOME이 없으면 OS 사용자 홈이다
    pub home_directory: String,
    /// TS `process.env.SHELL`. 로그인 셸과 기본 탭 이름을 정한다
    pub login_shell: Option<String>,
    /// 자식 프로세스에 그대로 넘길 좁힌 환경
    pub shell_environment: ShellEnvironment,
    /// 새 pane 셸 `PATH` 맨 앞에 둘 `codex` 래퍼 폴더. 래퍼가 설치돼 있을 때만 붙인다
    pub codex_shim_directory: Option<PathBuf>,
}

impl TerminalHostEnvironment {
    /// 부모 환경을 받아 만든다. 테스트는 임의의 부모 환경을 넘긴다
    pub fn from_parent_environment(
        parent_environment: &ShellEnvironment,
        platform: ShellPlatform,
        fallback_home_directory: &str,
    ) -> Self {
        let shell_environment =
            create_local_shell_environment(parent_environment, platform, fallback_home_directory);
        let home_directory = shell_environment
            .get("HOME")
            .cloned()
            .filter(|home| !home.is_empty())
            .unwrap_or_else(|| "/".to_string());
        let login_shell = parent_environment
            .get("SHELL")
            .cloned()
            .filter(|shell| !shell.is_empty());
        Self {
            home_directory,
            login_shell,
            shell_environment,
            codex_shim_directory: None,
        }
    }

    pub fn with_codex_shim_directory(mut self, codex_shim_directory: PathBuf) -> Self {
        self.codex_shim_directory = Some(codex_shim_directory);
        self
    }

    /// 사용자가 명령을 치는 새 pane 셸의 환경. 래퍼가 켜져 있으면 래퍼 폴더를 `PATH` 맨 앞에 붙인다.
    /// 이 값은 그 pane의 자식 환경으로만 넘기고, 프로세스 전역 환경은 바꾸지 않는다
    pub fn pane_shell_environment(&self) -> ShellEnvironment {
        let mut environment = self.shell_environment.clone();
        if let Some(path) = self.codex_shim_pane_path() {
            environment.insert("PATH".into(), path);
        }
        environment
    }

    /// 래퍼가 켜져 있을 때 pane 셸이 받을 `PATH`. 꺼져 있으면 `None`이고 pane은 기존 환경 그대로다
    pub fn codex_shim_pane_path(&self) -> Option<String> {
        let shim_directory = self
            .codex_shim_directory
            .as_deref()
            .filter(|directory| is_codex_shim_installed(directory))?;
        Some(merge_shell_path_entries(&[
            Some(&shim_directory.to_string_lossy()),
            self.shell_environment.get("PATH").map(String::as_str),
        ]))
    }

    /// 지금 프로세스의 환경을 읽기만 해서 만든다
    pub fn for_current_process() -> Self {
        let parent_environment: ShellEnvironment = std::env::vars().collect();
        Self::from_parent_environment(
            &parent_environment,
            ShellPlatform::current(),
            &current_user_home_directory(),
        )
    }

    /// 좁힌 환경의 값. 비어 있으면 없는 것으로 본다(JS `process.env.X || ...`)
    pub fn variable(&self, key: &str) -> Option<&str> {
        self.shell_environment
            .get(key)
            .map(String::as_str)
            .filter(|value| !value.is_empty())
    }

    /// TS `process.env.SHELL || "/bin/sh"`
    pub fn resolve_login_shell(&self) -> String {
        self.login_shell
            .clone()
            .unwrap_or_else(|| "/bin/sh".to_string())
    }

    /// tmux가 window 이름에 실행 중인 명령을 쓰는 것과 같이 기본 탭 이름은 셸 이름이다. SHELL이 없으면 `shell`이다
    pub fn default_tab_name(&self) -> String {
        match &self.login_shell {
            Some(shell) => kanvibe_domain::project::posix_basename(shell).to_string(),
            None => "shell".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parent(entries: &[(&str, &str)]) -> ShellEnvironment {
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn server_runtime_variables_never_reach_the_terminal_environment() {
        let environment = TerminalHostEnvironment::from_parent_environment(
            &parent(&[
                ("HOME", "/home/user"),
                ("PATH", "/usr/bin"),
                ("PORT", "9736"),
                ("HOST", "0.0.0.0"),
                ("NODE_ENV", "production"),
                ("KANVIBE_APP_DATA_DIR", "/tmp/kanvibe"),
                ("KANVIBE_QA_MODE", "1"),
                ("SHELL", "/bin/zsh"),
            ]),
            ShellPlatform::Other,
            "/fallback",
        );

        for key in [
            "PORT",
            "HOST",
            "NODE_ENV",
            "KANVIBE_APP_DATA_DIR",
            "KANVIBE_QA_MODE",
        ] {
            assert!(!environment.shell_environment.contains_key(key), "{key}");
        }
        assert_eq!(environment.variable("HOME"), Some("/home/user"));
        assert_eq!(environment.default_tab_name(), "zsh");
        assert_eq!(environment.resolve_login_shell(), "/bin/zsh");
    }

    #[test]
    fn pane_shells_get_the_codex_shim_folder_first_only_while_it_is_enabled() {
        let root = tempfile::tempdir().unwrap();
        let bundled = root.path().join("kanvibe-codex-shim");
        std::fs::write(&bundled, "").unwrap();
        let shims = crate::codex_shim::codex_shim_directory(root.path());
        let environment = TerminalHostEnvironment::from_parent_environment(
            &parent(&[
                ("HOME", "/home/user"),
                ("PATH", "/usr/bin:/bin"),
                ("PORT", "9736"),
                ("HOST", "0.0.0.0"),
                ("NODE_ENV", "production"),
                ("KANVIBE_APP_DATA_DIR", "/tmp/kanvibe"),
            ]),
            ShellPlatform::Other,
            "/fallback",
        )
        .with_codex_shim_directory(shims.clone());
        let assert_no_runtime_values = |pane: &ShellEnvironment| {
            for key in ["PORT", "HOST", "NODE_ENV", "KANVIBE_APP_DATA_DIR"] {
                assert!(!pane.contains_key(key), "{key}");
            }
        };

        crate::codex_shim::apply_codex_shim_setting(&shims, Some(&bundled), true).unwrap();
        let enabled = environment.pane_shell_environment();
        assert_eq!(
            enabled.get("PATH").map(String::as_str),
            Some(format!("{}:/usr/bin:/bin", shims.display()).as_str())
        );
        assert_no_runtime_values(&enabled);

        crate::codex_shim::apply_codex_shim_setting(&shims, Some(&bundled), false).unwrap();
        let disabled = environment.pane_shell_environment();
        assert_eq!(
            disabled.get("PATH").map(String::as_str),
            Some("/usr/bin:/bin")
        );
        assert_no_runtime_values(&disabled);
        assert_eq!(
            environment
                .shell_environment
                .get("PATH")
                .map(String::as_str),
            Some("/usr/bin:/bin")
        );
    }

    #[test]
    fn missing_shell_falls_back_to_sh_and_shell_tab_name() {
        let environment = TerminalHostEnvironment::from_parent_environment(
            &parent(&[]),
            ShellPlatform::Other,
            "/fallback",
        );

        assert_eq!(environment.home_directory, "/fallback");
        assert_eq!(environment.resolve_login_shell(), "/bin/sh");
        assert_eq!(environment.default_tab_name(), "shell");
    }
}
