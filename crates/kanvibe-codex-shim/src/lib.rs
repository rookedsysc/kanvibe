//! KanVibe pane 셸의 `codex` 래퍼.
//!
//! pane 셸의 `PATH` 맨 앞 폴더에 `codex`라는 이름으로 놓인다. 대화형 실행이면 pane 전용 중계기를 띄우고
//! 실제 codex를 `--remote unix://<중계 소켓>`으로 실행한다. 중계기는 TUI와 공유 app-server 데몬 사이를 그대로
//! 전달하면서 TUI가 연 대화 ID를 연결 파일에 남기고, KanVibe pane 채팅은 그 파일로 대화를 확정한다.
//! 권한 인자처럼 원격 모드가 받지 않는 실행은 `--no-daemon`으로, 그 밖의 실행은 원래 인자 그대로 넘긴다.

pub mod frame_tap;
pub mod launch_arguments;
pub mod real_codex;
pub mod relay;
pub mod relay_connection;
