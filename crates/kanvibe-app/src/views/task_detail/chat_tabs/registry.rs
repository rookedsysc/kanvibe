//! 채팅 탭 레지스트리를 GPUI 전역으로 두는 얇은 감싸개. 엔진·CLI 프로세스는 런타임이 가진
//! `kanvibe_services::chat_tabs::ChatTabRegistry` 하나이고, 모바일 서버도 같은 인스턴스를 쓴다.

use std::ops::Deref;

pub use kanvibe_services::chat_tabs::ChatTabError;
use kanvibe_services::chat_tabs::ChatTabRegistry as SharedChatTabRegistry;

#[derive(Clone)]
pub struct ChatTabRegistry(SharedChatTabRegistry);

impl gpui_kit::Global for ChatTabRegistry {}

impl ChatTabRegistry {
    pub fn new(shared: SharedChatTabRegistry) -> Self {
        Self(shared)
    }
}

impl Deref for ChatTabRegistry {
    type Target = SharedChatTabRegistry;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
