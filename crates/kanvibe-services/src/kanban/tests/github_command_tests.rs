//! gh를 부르는 셸 명령은 문자열 비교만으로는 검증되지 않는다.
//! 실제 저장소 배치를 만들고 gh·direnv를 흉내 내는 stub을 PATH 앞에 둔 `sh -c`로 돌려, 어느 디렉터리에서 gh가 실행되는지 본다.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kanvibe_domain::task::TaskStatus;
use kanvibe_process::exec::ExecGitError;

use super::fakes::KanbanFixture;
use super::{add_project, add_task, with_branch};
use crate::kanban::github_cli::{DIRENV_NOT_FOUND_GUIDANCE, KNOWN_DIRENV_FOLDERS};
use crate::test_support::LoopbackShellRunner;

const GH_STUB: &str = "#!/bin/sh\nprintf \"gh:%s\" \"$(pwd)\"\n";
const DIRENV_STUB: &str = "#!/bin/sh\nshift 2\nprintf \"direnv:%s\" \"$(pwd)\"\n";
const BLOCKED_DIRENV_STUB: &str = "#!/bin/sh\necho \"direnv: .envrc is blocked\" >&2\nexit 1\n";

fn write_executable(path: &Path, content: &str) {
    std::fs::write(path, content).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// gh와 direnv stub 디렉터리
fn create_shell_stubs(workspace: &Path, direnv_stub: &str) -> PathBuf {
    let stub_directory = workspace.join("__bin");
    std::fs::create_dir_all(&stub_directory).unwrap();
    write_executable(&stub_directory.join("gh"), GH_STUB);
    write_executable(&stub_directory.join("direnv"), direnv_stub);
    stub_directory
}

fn run_github_cli_command(command: &str, stub_directory: &Path) -> Result<String, String> {
    let output = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", stub_directory.display()),
        )
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

fn create_repository(workspace: &Path, relative_path: &str) -> PathBuf {
    let repository = workspace.join(relative_path);
    std::fs::create_dir_all(repository.join(".git")).unwrap();
    repository
}

/// 등록 경로가 `repo_path`인 프로젝트의 task로 PR을 조회해 실행된 명령을 얻는다
fn capture_github_cli_command(repo_path: &Path) -> String {
    capture_github_cli_command_on(repo_path, None)
}

/// SSH 호스트에서 돌릴 명령. direnv 안내는 원격 실행에만 붙는다
fn capture_remote_github_cli_command(repo_path: &Path) -> String {
    capture_github_cli_command_on(repo_path, Some("dev-vm"))
}

fn capture_github_cli_command_on(repo_path: &Path, ssh_host: Option<&str>) -> String {
    let fixture = KanbanFixture::new();
    let project = add_project(&fixture, &repo_path.to_string_lossy(), ssh_host);
    let task = add_task(
        &fixture,
        "login",
        TaskStatus::Todo,
        with_branch(&project, "feat/login", None),
    );
    fixture
        .service
        .fetch_and_save_pr_url(&task.id, false)
        .unwrap();
    fixture.runner.commands().last().cloned().unwrap()
}

fn gh_directory(workspace: &Path, repo_path: &Path) -> String {
    let command = capture_github_cli_command(repo_path);
    run_github_cli_command(&command, &create_shell_stubs(workspace, DIRENV_STUB)).unwrap()
}

#[test]
fn a_single_nested_repository_under_the_registered_path_runs_gh() {
    let workspace = tempfile::tempdir().unwrap();
    let nested = create_repository(workspace.path(), "web");

    assert_eq!(
        gh_directory(workspace.path(), workspace.path()),
        format!("gh:{}", nested.display())
    );
}

#[test]
fn real_shell_recovers_through_the_git_origin_after_gh_cannot_resolve_the_repository() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = workspace.path().join("git-fallback");
    std::fs::create_dir_all(&repository).unwrap();
    let git = LoopbackShellRunner::new(workspace.path());
    git.git(&repository, &["init", "-q"]);
    git.git(
        &repository,
        &["remote", "add", "origin", "git@github.com:example/repo.git"],
    );
    let stub_directory = create_shell_stubs(workspace.path(), DIRENV_STUB);
    let gh_resolving_only_explicit_repository = [
        "#!/bin/sh",
        "case \"$*\" in",
        "  *\"--repo example/repo\"*) printf %s \"https://github.com/example/repo/pull/12\" ;;",
        "  *) echo \"GraphQL: Could not resolve to a Repository\" >&2; exit 1 ;;",
        "esac",
    ]
    .join("\n");
    write_executable(
        &stub_directory.join("gh"),
        &gh_resolving_only_explicit_repository,
    );
    let fixture = KanbanFixture::new();
    let project = add_project(&fixture, &repository.to_string_lossy(), None);
    let task = add_task(
        &fixture,
        "login",
        TaskStatus::Todo,
        with_branch(&project, "feat/login", None),
    );
    let stubs = Arc::new(stub_directory);
    fixture
        .responses
        .set(move |call| run_github_cli_command(&call.command, &stubs).map_err(ExecGitError::new));

    let result = fixture
        .service
        .fetch_and_save_pr_url(&task.id, false)
        .unwrap();

    assert_eq!(
        result.as_deref(),
        Some("https://github.com/example/repo/pull/12")
    );
}

/// 엉뚱한 저장소의 PR을 저장하면 머지 알림까지 잘못 뜬다. 실패가 낫다
#[test]
fn several_nested_repositories_keep_gh_in_the_registered_path() {
    let workspace = tempfile::tempdir().unwrap();
    create_repository(workspace.path(), "api");
    create_repository(workspace.path(), "web");

    assert_eq!(
        gh_directory(workspace.path(), workspace.path()),
        format!("gh:{}", workspace.path().display())
    );
}

#[test]
fn a_registered_repository_does_not_descend_into_nested_ones() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "solo");
    create_repository(workspace.path(), "solo/nested");

    assert_eq!(
        gh_directory(workspace.path(), &repository),
        format!("gh:{}", repository.display())
    );
}

#[test]
fn without_envrc_plain_gh_runs_even_when_direnv_is_installed() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "plain");

    assert_eq!(
        gh_directory(workspace.path(), &repository),
        format!("gh:{}", repository.display())
    );
}

#[test]
fn envrc_in_the_repository_runs_gh_through_direnv() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "direnv-repo");
    std::fs::write(repository.join(".envrc"), "export GH_TOKEN=token\n").unwrap();

    assert_eq!(
        gh_directory(workspace.path(), &repository),
        format!("direnv:{}", repository.display())
    );
}

/// 상위 폴더에 경로별 GitHub 인증을 둔 경우도 direnv는 그 설정을 읽는다
#[test]
fn envrc_in_a_parent_directory_also_runs_gh_through_direnv() {
    let workspace = tempfile::tempdir().unwrap();
    std::fs::write(workspace.path().join(".envrc"), "export GH_TOKEN=token\n").unwrap();
    let repository = create_repository(workspace.path(), "work/direnv-parent-repo");

    assert_eq!(
        gh_directory(workspace.path(), &repository),
        format!("direnv:{}", repository.display())
    );
}

/// direnv allow가 안 된 .envrc면 direnv 경로가 늘 실패하므로 평범한 gh로 되돌아가야 조회할 수 있다
#[test]
fn a_failing_direnv_falls_back_to_plain_gh() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "blocked-envrc");
    std::fs::write(repository.join(".envrc"), "export GH_TOKEN=token\n").unwrap();
    let command = capture_github_cli_command(&repository);

    let output = run_github_cli_command(
        &command,
        &create_shell_stubs(workspace.path(), BLOCKED_DIRENV_STUB),
    );

    assert_eq!(output, Ok(format!("gh:{}", repository.display())));
}

/// 경로 없음은 재시도해도 회복되지 않는다. 오류로 올리면 매 background sync마다 실패 창이 뜬다
#[test]
fn a_vanished_repository_prints_the_marker_without_calling_gh() {
    let workspace = tempfile::tempdir().unwrap();

    let output = gh_directory(workspace.path(), &workspace.path().join("gone"));

    assert_eq!(output, "kanvibe-missing-repository");
}

/// 원격 실행기는 이 패턴이 든 명령을 조용한 probe로 보고 실패 로그를 지우므로, 원격 PR 조회 실패가 로그에 남지 않게 된다
#[test]
fn the_command_has_no_quiet_probe_redirections() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "logging");

    let command = capture_github_cli_command(&repository);

    assert!(!command.contains(">/dev/null 2>&1"));
    assert!(!command.contains("2>/dev/null"));
}

/// 만료된 기본 토큰으로 조회한 gh. gh는 인증 실패에 종료 코드 4를 쓴다
const AUTH_FAILING_GH_STUB: &str =
    "#!/bin/sh\necho \"HTTP 401: Bad credentials (https://api.github.com/graphql)\" >&2\nexit 4\n";
const WARNING_GH_STUB: &str =
    "#!/bin/sh\necho \"warning: gh update available\" >&2\nprintf \"gh:%s\" \"$(pwd)\"\n";

/// PATH에 direnv가 없는 원격 로그인 sh처럼 gh만 둔 stub 디렉터리
fn create_gh_only_stubs(workspace: &Path, gh_stub: &str) -> PathBuf {
    let stub_directory = workspace.join("__gh_only_bin");
    std::fs::create_dir_all(&stub_directory).unwrap();
    write_executable(&stub_directory.join("gh"), gh_stub);
    stub_directory
}

/// 이 호스트처럼 알려진 절대 경로에 진짜 direnv가 있어도 결과가 바뀌지 않게, 절대 경로 설치 폴더만 비어 있는 임시 폴더로 바꾼다.
/// `$HOME` 아래 폴더는 실행할 때 준 HOME으로 정해진다
fn redirect_absolute_direnv_folders(command: &str, workspace: &Path) -> String {
    KNOWN_DIRENV_FOLDERS
        .iter()
        .filter(|folder| folder.starts_with('/'))
        .fold(command.to_string(), |redirected, folder| {
            let absent_folder = format!("{}/absent{folder}", workspace.display());
            redirected.replace(&format!("\"{folder}\""), &format!("\"{absent_folder}\""))
        })
}

/// HOME을 정해 원격 로그인 sh처럼 실행한다. 종료 코드와 stderr를 함께 보려고 출력 전체를 돌려준다
fn run_login_shell(command: &str, stub_directory: &Path, home: &Path) -> std::process::Output {
    std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .env_clear()
        .env("HOME", home)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", stub_directory.display()),
        )
        .output()
        .unwrap()
}

/// 원격 오류 메시지는 stderr의 마지막 줄만 남긴다(`normalize_ssh_exec_error`)
fn last_stderr_line(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .to_string()
}

fn create_envrc_repository(workspace: &Path, relative_path: &str) -> PathBuf {
    let repository = create_repository(workspace, relative_path);
    std::fs::write(repository.join(".envrc"), "export GH_TOKEN=token\n").unwrap();
    repository
}

/// 원격 로그인 sh의 PATH에는 linuxbrew 같은 설치 폴더가 없다. 알려진 폴더의 direnv로 .envrc 계정을 써야 한다
#[test]
fn a_direnv_outside_path_in_a_known_install_folder_runs_gh_through_it() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_envrc_repository(workspace.path(), "linuxbrew-direnv");
    let home = workspace.path().join("home");
    std::fs::create_dir_all(home.join(".local/bin")).unwrap();
    write_executable(&home.join(".local/bin/direnv"), DIRENV_STUB);
    let command = redirect_absolute_direnv_folders(
        &capture_github_cli_command(&repository),
        workspace.path(),
    );

    let output = run_login_shell(
        &command,
        &create_gh_only_stubs(workspace.path(), GH_STUB),
        &home,
    );

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("direnv:{}", repository.display())
    );
}

/// 401만 보이면 원인을 알 수 없다. 원래 오류와 종료 코드는 그대로 두고 같은 마지막 줄에 안내를 붙인다
#[test]
fn a_failing_gh_without_direnv_keeps_its_exit_code_and_adds_the_guidance() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_envrc_repository(workspace.path(), "missing-direnv");
    let command = redirect_absolute_direnv_folders(
        &capture_remote_github_cli_command(&repository),
        workspace.path(),
    );

    let output = run_login_shell(
        &command,
        &create_gh_only_stubs(workspace.path(), AUTH_FAILING_GH_STUB),
        &workspace.path().join("home"),
    );

    assert_eq!(output.status.code(), Some(4));
    let last_line = last_stderr_line(&output);
    assert!(
        last_line.contains("HTTP 401: Bad credentials"),
        "{last_line}"
    );
    assert!(last_line.contains(DIRENV_NOT_FOUND_GUIDANCE), "{last_line}");
}

/// 기본 gh 토큰으로 잘 되던 사용자는 안내도, 출력 변화도 없어야 한다
#[test]
fn a_succeeding_gh_without_direnv_prints_its_output_without_the_guidance() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_envrc_repository(workspace.path(), "plain-token");
    let command = redirect_absolute_direnv_folders(
        &capture_remote_github_cli_command(&repository),
        workspace.path(),
    );

    let output = run_login_shell(
        &command,
        &create_gh_only_stubs(workspace.path(), WARNING_GH_STUB),
        &workspace.path().join("home"),
    );

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("gh:{}", repository.display())
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "warning: gh update available\n"
    );
}

/// .envrc가 없으면 direnv와 무관한 실패이므로 안내를 붙이지 않는다
#[test]
fn a_failing_gh_without_envrc_gets_no_guidance() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_repository(workspace.path(), "no-envrc");
    let command = redirect_absolute_direnv_folders(
        &capture_remote_github_cli_command(&repository),
        workspace.path(),
    );

    let output = run_login_shell(
        &command,
        &create_gh_only_stubs(workspace.path(), AUTH_FAILING_GH_STUB),
        &workspace.path().join("home"),
    );

    assert!(!output.status.success());
    assert!(!last_stderr_line(&output).contains(DIRENV_NOT_FOUND_GUIDANCE));
}

/// 로컬 실패 메시지는 명령 원문을 담는다. 명령에 안내가 있으면 direnv와 무관한 로컬 실패에도 안내가 보인다
#[test]
fn a_local_pr_lookup_command_carries_no_direnv_guidance() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_envrc_repository(workspace.path(), "local-envrc");

    let command = capture_github_cli_command(&repository);

    assert!(!command.contains(DIRENV_NOT_FOUND_GUIDANCE), "{command}");
    assert!(capture_remote_github_cli_command(&repository).contains(DIRENV_NOT_FOUND_GUIDANCE));
}

/// 사용자에게 보이는 원격 PR 조회 실패에 안내가 남고, 같은 저장소의 다음 자동 조회는 인증 실패로 기억돼 건너뛴다
#[test]
fn a_remote_pr_lookup_without_direnv_shows_the_guidance_and_is_still_an_auth_failure() {
    let workspace = tempfile::tempdir().unwrap();
    let repository = create_envrc_repository(workspace.path(), "remote-envrc");
    let stub_directory = create_gh_only_stubs(workspace.path(), AUTH_FAILING_GH_STUB);
    let fixture = KanbanFixture::new();
    let project = add_project(&fixture, &repository.to_string_lossy(), Some("dev-vm"));
    let tasks: Vec<_> = ["feat/a", "feat/b"]
        .into_iter()
        .map(|branch| {
            add_task(
                &fixture,
                branch,
                TaskStatus::Progress,
                with_branch(&project, branch, None),
            )
        })
        .collect();
    let workspace_path = workspace.path().to_path_buf();
    fixture.responses.set(move |call| {
        let command = redirect_absolute_direnv_folders(&call.command, &workspace_path);
        let output = run_login_shell(&command, &stub_directory, &workspace_path.join("home"));
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        Err(ExecGitError::new(format!(
            "dev-vm 원격 명령 실패: {}",
            last_stderr_line(&output)
        )))
    });

    let error = fixture
        .service
        .fetch_and_save_pr_url(&tasks[0].id, true)
        .unwrap_err();
    let next_lookup = fixture.service.fetch_and_save_pr_url(&tasks[1].id, true);

    assert!(error.message.contains("HTTP 401"), "{}", error.message);
    assert!(
        error.message.contains(DIRENV_NOT_FOUND_GUIDANCE),
        "{}",
        error.message
    );
    assert_eq!(next_lookup, Ok(None));
    assert_eq!(fixture.runner.calls().len(), 1);
}
