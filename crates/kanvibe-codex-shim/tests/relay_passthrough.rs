//! 가짜 app-server(WebSocket 서버)와 TUI 역할의 WebSocket 클라이언트 사이에 중계기를 두고,
//! 요청·응답이 그대로 오가며 TUI가 연 대화 ID가 연결 파일에 순서대로 남는지 본다.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use kanvibe_codex_shim::relay::{bind_relay, serve_relay};
use kanvibe_codex_shim::relay_connection::{
    CONNECTION_FILE_NAME, read_connection_thread_id, relay_socket_path,
};
use tungstenite::Message;

/// 받은 요청마다 `responses`에서 같은 순서의 응답을 돌려주고, 받은 원문을 기록한다
fn spawn_fake_upstream(
    socket: &Path,
    responses: Vec<String>,
) -> std::thread::JoinHandle<Vec<String>> {
    let listener = UnixListener::bind(socket).unwrap();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut server = tungstenite::accept(stream).unwrap();
        let mut received = Vec::new();
        for response in responses {
            let Message::Text(text) = server.read().unwrap() else {
                panic!("text frame expected");
            };
            received.push(text.to_string());
            server.send(Message::text(response)).unwrap();
        }
        received
    })
}

fn wait_for_thread(relay_directory: &Path, expected: &str) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let current = std::fs::read_to_string(relay_directory.join(CONNECTION_FILE_NAME))
            .ok()
            .and_then(|text| read_connection_thread_id(&text));
        if current.as_deref() == Some(expected) || Instant::now() > deadline {
            return current;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn tui_traffic_passes_through_and_thread_ids_are_recorded_in_order() {
    let root = tempfile::tempdir().unwrap();
    let upstream_socket = root.path().join("daemon.sock");
    let relay_directory = root.path().join("kanvibe/codex-relay/test");
    let start_request = r#"{"id":1,"method":"thread/start","params":{"cwd":"/w"}}"#;
    let start_response = r#"{"id":1,"result":{"thread":{"id":"X"},"model":"gpt"}}"#;
    let resume_request = r#"{"id":2,"method":"thread/resume","params":{"threadId":"Y"}}"#;
    let resume_response = r#"{"id":2,"result":{"thread":{"id":"Y"}}}"#;
    let upstream = spawn_fake_upstream(
        &upstream_socket,
        vec![start_response.to_string(), resume_response.to_string()],
    );
    let listener = bind_relay(&relay_directory).unwrap();
    let is_running = Arc::new(AtomicBool::new(true));
    let relay = {
        let is_running = Arc::clone(&is_running);
        let relay_directory = relay_directory.clone();
        std::thread::spawn(move || {
            let should_continue = || is_running.load(Ordering::SeqCst);
            serve_relay(
                listener,
                &relay_directory,
                &upstream_socket,
                &should_continue,
            )
            .unwrap();
        })
    };

    let stream = UnixStream::connect(relay_socket_path(&relay_directory)).unwrap();
    let request =
        tungstenite::client::IntoClientRequest::into_client_request("ws://localhost/").unwrap();
    let (mut tui, _) = tungstenite::client::client(request, stream).unwrap();
    tui.send(Message::text(start_request)).unwrap();
    let first = tui.read().unwrap();
    assert_eq!(first, Message::text(start_response));
    assert_eq!(wait_for_thread(&relay_directory, "X").as_deref(), Some("X"));
    tui.send(Message::text(resume_request)).unwrap();
    let second = tui.read().unwrap();
    assert_eq!(second, Message::text(resume_response));
    assert_eq!(wait_for_thread(&relay_directory, "Y").as_deref(), Some("Y"));

    assert_eq!(
        upstream.join().unwrap(),
        vec![start_request.to_string(), resume_request.to_string()]
    );
    is_running.store(false, Ordering::SeqCst);
    relay.join().unwrap();
    let mode = std::os::unix::fs::PermissionsExt::mode(
        &std::fs::metadata(&relay_directory).unwrap().permissions(),
    );
    assert_eq!(mode & 0o777, 0o700);
}
