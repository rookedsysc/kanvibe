//! New chat 채팅 탭. 터미널 없이 KanVibe가 직접 띄운 Claude·Codex CLI와 대화하고, 화면은 pane 채팅 화면을 그대로 쓴다.

pub mod backend;
pub mod controller;
pub mod registry;
mod render;

pub use render::render_chat_body;
