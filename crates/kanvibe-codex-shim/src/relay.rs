//! pane 전용 중계기. TUI가 붙는 소켓을 열고, 연결마다 공유 app-server 데몬 소켓으로 바이트를 그대로 넘긴다.
//!
//! 넘기는 바이트는 바꾸지 않는다. 다만 WebSocket 업그레이드 요청의 압축 확장 헤더는 빼서 본문이 평문으로 오가게 하고,
//! 그 본문을 엿봐 TUI가 시작·재개·분기한 대화 ID를 연결 파일에 남긴다. 중계기는 TUI 프로세스가 끝나면 폴더를 지우고 끝난다.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::frame_tap::FrameTap;
use crate::relay_connection::{relay_socket_path, write_connection_thread_id};

const MAX_HANDSHAKE_BYTES: usize = 64 * 1024;
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(100);
const COPY_BUFFER_BYTES: usize = 64 * 1024;

/// TUI가 대화를 바꾸는 요청. 응답의 `thread.id`가 그 뒤로 TUI가 보는 대화다
const THREAD_METHODS: [&str; 3] = ["thread/start", "thread/resume", "thread/fork"];

/// TUI 요청 id와 메서드를 기억했다가 응답에서 대화 ID를 읽어 연결 파일에 쓴다
pub struct ThreadRecorder {
    relay_directory: PathBuf,
    pending_requests: HashMap<String, String>,
}

impl ThreadRecorder {
    pub fn new(relay_directory: &Path) -> Self {
        Self {
            relay_directory: relay_directory.to_path_buf(),
            pending_requests: HashMap::new(),
        }
    }

    fn observe_client_message(&mut self, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return;
        };
        if !THREAD_METHODS.contains(&method) {
            return;
        }
        if let Some(id) = message.get("id") {
            self.pending_requests
                .insert(id.to_string(), method.to_string());
        }
        let resumed_thread = message
            .pointer("/params/threadId")
            .and_then(Value::as_str)
            .filter(|_| method == "thread/resume");
        if let Some(thread_id) = resumed_thread {
            self.record(thread_id);
        }
    }

    fn observe_server_message(&mut self, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let Some(id) = message
            .get("id")
            .filter(|_| message.get("method").is_none())
        else {
            return;
        };
        if self.pending_requests.remove(&id.to_string()).is_none() {
            return;
        }
        if let Some(thread_id) = message.pointer("/result/thread/id").and_then(Value::as_str) {
            self.record(thread_id);
        }
    }

    /// 연결 파일 쓰기가 실패해도 중계는 계속한다. pane 채팅은 이전 경로로 대화를 찾는다
    fn record(&self, thread_id: &str) {
        let _ = write_connection_thread_id(&self.relay_directory, thread_id);
    }
}

/// 0700 폴더를 만들고 그 안에 중계 소켓을 연다
pub fn bind_relay(relay_directory: &Path) -> std::io::Result<UnixListener> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(relay_directory)?;
    std::fs::set_permissions(relay_directory, std::fs::Permissions::from_mode(0o700))?;
    UnixListener::bind(relay_socket_path(relay_directory))
}

/// `should_continue`가 거짓이 될 때까지 연결을 받아 데몬 소켓으로 잇는다
pub fn serve_relay(
    listener: UnixListener,
    relay_directory: &Path,
    upstream_socket: &Path,
    should_continue: &dyn Fn() -> bool,
) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let recorder = Arc::new(Mutex::new(ThreadRecorder::new(relay_directory)));
    while should_continue() {
        match listener.accept() {
            Ok((client, _)) => {
                let recorder = Arc::clone(&recorder);
                let upstream_socket = upstream_socket.to_path_buf();
                std::thread::spawn(move || {
                    let _ = relay_connection(client, &upstream_socket, recorder);
                });
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn relay_connection(
    client: UnixStream,
    upstream_socket: &Path,
    recorder: Arc<Mutex<ThreadRecorder>>,
) -> std::io::Result<()> {
    client.set_nonblocking(false)?;
    let mut client = client;
    let mut upstream = UnixStream::connect(upstream_socket)?;
    let request = read_http_head(&mut client)?;
    upstream.write_all(&without_extension_headers(&request))?;
    let response = read_http_head(&mut upstream)?;
    client.write_all(&response)?;

    let client_reader = client.try_clone()?;
    let upstream_writer = upstream.try_clone()?;
    let client_recorder = Arc::clone(&recorder);
    let to_upstream = std::thread::spawn(move || {
        copy_with_tap(client_reader, upstream_writer, |text| {
            lock(&client_recorder).observe_client_message(text);
        })
    });
    copy_with_tap(upstream, client, |text| {
        lock(&recorder).observe_server_message(text);
    });
    let _ = to_upstream.join();
    Ok(())
}

fn lock(recorder: &Mutex<ThreadRecorder>) -> std::sync::MutexGuard<'_, ThreadRecorder> {
    recorder
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 한쪽에서 읽은 바이트를 그대로 다른 쪽에 쓰고, 그 안에서 끝난 메시지를 `observe`로 넘긴다.
/// 요청을 넘기기 전에 엿봐야, 반대 방향 스레드가 그 요청의 응답을 먼저 읽어도 요청 id를 이미 기억하고 있다
fn copy_with_tap(mut source: UnixStream, mut target: UnixStream, observe: impl Fn(&str)) {
    let mut tap = FrameTap::default();
    let mut buffer = vec![0; COPY_BUFFER_BYTES];
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        tap.feed(&buffer[..read])
            .iter()
            .for_each(|text| observe(text));
        if target.write_all(&buffer[..read]).is_err() {
            break;
        }
    }
    let _ = target.shutdown(Shutdown::Write);
    let _ = source.shutdown(Shutdown::Read);
}

/// HTTP 머리(빈 줄까지)만 읽는다. 업그레이드 뒤 바이트는 머리 다음에야 오므로 더 읽지 않는다
fn read_http_head(stream: &mut UnixStream) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut byte = [0; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() >= MAX_HANDSHAKE_BYTES {
            return Err(std::io::Error::new(
                ErrorKind::InvalidData,
                "handshake too large",
            ));
        }
        if stream.read(&mut byte)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        head.push(byte[0]);
    }
    Ok(head)
}

/// 압축 확장을 협상하지 않도록 `Sec-WebSocket-Extensions` 줄만 뺀다
fn without_extension_headers(request: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(request);
    text.split_inclusive("\r\n")
        .filter(|line| {
            !line
                .to_ascii_lowercase()
                .starts_with("sec-websocket-extensions:")
        })
        .collect::<String>()
        .into_bytes()
}

/// 지금 연결을 받는 소켓의 실제 경로. codex는 데몬 소켓을 짧은 경로에 두고 링크로 가리키므로,
/// 링크 경로가 소켓 경로 길이 제한을 넘어도 연결할 수 있게 링크를 푼 경로로 잇는다
pub fn connectable_socket(socket: &Path) -> Option<PathBuf> {
    let resolved = std::fs::canonicalize(socket).ok()?;
    UnixStream::connect(&resolved).ok()?;
    Some(resolved)
}

/// 프로세스가 아직 살아 있는지. 권한이 없어도 살아 있는 것으로 본다
pub fn is_process_alive(pid: i32) -> bool {
    // SAFETY: 신호 0은 보내지 않고 대상 존재만 확인한다
    let result = unsafe { libc::kill(pid, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_daemon_socket_behind_a_long_link_is_reached_through_the_link_target() {
        let short = tempfile::Builder::new()
            .prefix("kv")
            .tempdir_in("/tmp")
            .unwrap();
        let target = short.path().join("d.sock");
        let _listener = UnixListener::bind(&target).unwrap();
        let deep = tempfile::tempdir().unwrap();
        let link_folder = deep.path().join("x".repeat(60)).join("app-server-control");
        std::fs::create_dir_all(&link_folder).unwrap();
        let link = link_folder.join("app-server-control.sock");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(link.as_os_str().len() > 108);

        assert_eq!(
            connectable_socket(&link),
            Some(std::fs::canonicalize(&target).unwrap())
        );
        assert_eq!(connectable_socket(&deep.path().join("missing.sock")), None);
    }

    #[test]
    fn the_upgrade_request_loses_only_the_extension_header() {
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nSec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\nSec-WebSocket-Key: a\r\n\r\n";
        assert_eq!(
            without_extension_headers(request),
            b"GET / HTTP/1.1\r\nHost: localhost\r\nSec-WebSocket-Key: a\r\n\r\n".to_vec()
        );
    }

    #[test]
    fn thread_ids_come_from_start_responses_and_resume_requests() {
        let directory = tempfile::tempdir().unwrap();
        let mut recorder = ThreadRecorder::new(directory.path());
        let read = || {
            std::fs::read_to_string(directory.path().join("connection.json"))
                .ok()
                .and_then(|text| crate::relay_connection::read_connection_thread_id(&text))
        };

        recorder.observe_client_message(r#"{"id":1,"method":"thread/start","params":{}}"#);
        recorder.observe_server_message(
            r#"{"method":"thread/started","params":{"thread":{"id":"noise"}}}"#,
        );
        assert_eq!(read(), None);
        recorder.observe_server_message(r#"{"id":1,"result":{"thread":{"id":"X"}}}"#);
        assert_eq!(read().as_deref(), Some("X"));
        recorder
            .observe_client_message(r#"{"id":2,"method":"turn/start","params":{"threadId":"X"}}"#);
        recorder.observe_server_message(r#"{"id":2,"result":{"thread":{"id":"ignored"}}}"#);
        assert_eq!(read().as_deref(), Some("X"));
        recorder.observe_client_message(
            r#"{"id":3,"method":"thread/resume","params":{"threadId":"Y"}}"#,
        );
        assert_eq!(read().as_deref(), Some("Y"));
    }
}
