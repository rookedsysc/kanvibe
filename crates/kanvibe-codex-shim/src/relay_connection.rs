//! 중계 폴더와 연결 파일의 형식. 래퍼가 쓰고 KanVibe pane 채팅이 읽는다.
//!
//! 중계 폴더는 `<런타임 폴더>/kanvibe/codex-relay/<id>/`이고 그 안에 `relay.sock`과 `connection.json`이 있다.
//! pane 프로세스 명령줄의 `--remote unix://…/relay.sock`만 보고 연결 파일을 찾을 수 있게 같은 폴더에 둔다.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

pub const RELAY_PARENT_DIRECTORY_NAME: &str = "codex-relay";
pub const RELAY_SOCKET_FILE_NAME: &str = "relay.sock";
pub const CONNECTION_FILE_NAME: &str = "connection.json";
/// Unix 소켓 경로 최대 길이(macOS 104바이트, 끝의 NUL 포함)
const MAX_SOCKET_PATH_BYTES: usize = 103;

/// 중계 소켓 경로이면 같은 폴더의 연결 파일 경로. KanVibe가 만든 중계 소켓이 아니면 `None`이다
pub fn connection_file_for_socket(socket_path: &str) -> Option<String> {
    let socket = Path::new(socket_path);
    let is_relay_socket = socket.file_name()? == RELAY_SOCKET_FILE_NAME
        && socket.parent()?.parent()?.file_name()? == RELAY_PARENT_DIRECTORY_NAME;
    is_relay_socket.then(|| {
        socket
            .with_file_name(CONNECTION_FILE_NAME)
            .to_string_lossy()
            .into_owned()
    })
}

/// 연결 파일이 가리키는 지금 TUI의 대화 ID
pub fn read_connection_thread_id(text: &str) -> Option<String> {
    let connection: Value = serde_json::from_str(text).ok()?;
    connection
        .get("threadId")
        .and_then(Value::as_str)
        .filter(|thread_id| !thread_id.is_empty())
        .map(str::to_string)
}

/// 대화 ID를 새로 쓴다. 읽는 쪽이 반쯤 쓴 파일을 보지 않도록 임시 파일을 옮긴다
pub fn write_connection_thread_id(relay_directory: &Path, thread_id: &str) -> std::io::Result<()> {
    let updated_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64);
    let body = json!({ "threadId": thread_id, "updatedAtMs": updated_at_ms }).to_string();
    let temporary = relay_directory.join(format!("{CONNECTION_FILE_NAME}.tmp"));
    std::fs::write(&temporary, body)?;
    std::fs::rename(&temporary, relay_directory.join(CONNECTION_FILE_NAME))
}

/// 후보 루트를 순서대로 보고 소켓 경로가 길이 제한 안에 드는 첫 루트 아래 중계 폴더. 모두 길면 `None`이다
pub fn choose_relay_directory(roots: &[Option<PathBuf>], relay_id: &str) -> Option<PathBuf> {
    roots
        .iter()
        .flatten()
        .filter(|root| !root.as_os_str().is_empty())
        .map(|root| {
            root.join("kanvibe")
                .join(RELAY_PARENT_DIRECTORY_NAME)
                .join(relay_id)
        })
        .find(|directory| relay_socket_path(directory).as_os_str().len() <= MAX_SOCKET_PATH_BYTES)
}

pub fn relay_socket_path(relay_directory: &Path) -> PathBuf {
    relay_directory.join(RELAY_SOCKET_FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_kanvibe_relay_sockets_have_a_connection_file() {
        assert_eq!(
            connection_file_for_socket("/run/user/1000/kanvibe/codex-relay/1a2b/relay.sock")
                .as_deref(),
            Some("/run/user/1000/kanvibe/codex-relay/1a2b/connection.json")
        );
        assert_eq!(
            connection_file_for_socket("/home/u/.codex/app-server-control/app-server-control.sock"),
            None
        );
        assert_eq!(connection_file_for_socket("/tmp/other/relay.sock"), None);
    }

    #[test]
    fn the_relay_folder_goes_under_the_first_root_whose_socket_path_fits() {
        let long_root = format!("/tmp/{}", "x".repeat(80));
        let roots = [
            None,
            Some(PathBuf::from(&long_root)),
            Some(PathBuf::from("/run/user/1000")),
        ];

        let folder = choose_relay_directory(&roots, "3c0f2a1b2c3d4");

        assert_eq!(
            folder,
            Some(PathBuf::from(
                "/run/user/1000/kanvibe/codex-relay/3c0f2a1b2c3d4"
            ))
        );
        assert_eq!(
            choose_relay_directory(&[Some(PathBuf::from(long_root))], "3c0f2a1b2c3d4"),
            None
        );
    }

    #[test]
    fn the_written_thread_id_reads_back() {
        let directory = tempfile::tempdir().unwrap();
        write_connection_thread_id(directory.path(), "thread-x").unwrap();
        let text = std::fs::read_to_string(directory.path().join(CONNECTION_FILE_NAME)).unwrap();
        assert_eq!(
            read_connection_thread_id(&text).as_deref(),
            Some("thread-x")
        );
        assert_eq!(read_connection_thread_id("{\"threadId\":\"\"}"), None);
        assert_eq!(read_connection_thread_id("not json"), None);
    }
}
