//! 채팅을 연 뒤 새로 도착한 AI 답변을 일정한 속도로 풀어 보인다(시안 F1, Paseo `text-reveal.ts`).
//! 아직 안 보인 글자(밀린 글자)를 150ms 안에 따라잡도록 프레임마다 글자 수를 늘리므로, 조회 주기마다 글이 덩어리로 붙어도
//! 화면에서는 이어 쓰듯 보인다. 채팅을 열 때 이미 있던 답변과 위로 불러온 이전 답변은 처음부터 전부 보인다.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// 밀린 글자를 모두 따라잡는 시간
const CATCH_UP_HORIZON: Duration = Duration::from_millis(150);
/// 한 프레임 경과로 치는 최대 시간. 창이 한동안 안 그려졌다 돌아와도 한 번에 너무 많이 풀지 않는다
const MAX_FRAME_ELAPSED: Duration = Duration::from_millis(250);

/// 이번 프레임에 더 보일 글자 수
pub(super) fn reveal_step(backlog: usize, elapsed: Duration) -> usize {
    if backlog == 0 {
        return 0;
    }
    let elapsed = elapsed.min(MAX_FRAME_ELAPSED);
    if elapsed >= CATCH_UP_HORIZON {
        return backlog;
    }
    let share = backlog as f32 * elapsed.as_secs_f32() / CATCH_UP_HORIZON.as_secs_f32();
    (share.ceil() as usize).clamp(1, backlog)
}

/// 풀고 있는 답변 하나
#[derive(Debug, Clone, Copy)]
struct Reveal {
    shown_characters: usize,
    last_frame_at: Instant,
}

/// 답변별로 지금까지 보인 글자 수
#[derive(Debug, Default)]
pub(super) struct TextReveals {
    /// 채팅을 연 뒤 대화를 한 번이라도 그렸다. 그 전에 있던 답변은 풀지 않는다
    is_primed: bool,
    /// 처음부터 전부 보이는 답변
    settled_keys: HashSet<String>,
    revealing: HashMap<String, Reveal>,
}

impl TextReveals {
    /// 대상이 바뀌거나 채팅을 다시 열면 처음 그리는 대화를 다시 기준으로 삼는다
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// 처음 그린 대화의 답변을 기준으로 삼는다. 이 답변들은 풀지 않는다
    pub(super) fn prime<'key>(&mut self, keys: impl IntoIterator<Item = &'key str>) {
        self.settled_keys
            .extend(keys.into_iter().map(str::to_string));
        self.is_primed = true;
    }

    pub(super) fn is_primed(&self) -> bool {
        self.is_primed
    }

    /// 이번 프레임에 보일 글자 수. `is_newest`는 대화 맨 끝 줄인지다. 맨 끝이 아니면서 처음 보는 답변은 위로 불러온 이전 답변이라 풀지 않는다
    pub(super) fn visible_characters(
        &mut self,
        key: &str,
        total_characters: usize,
        is_newest: bool,
        now: Instant,
    ) -> usize {
        let is_arriving = self.is_primed && is_newest;
        if self.settled_keys.contains(key) || (!is_arriving && !self.revealing.contains_key(key)) {
            self.settled_keys.insert(key.to_string());
            return total_characters;
        }
        let Some(reveal) = self.revealing.get_mut(key) else {
            let arrival = Reveal {
                shown_characters: 0,
                last_frame_at: now,
            };
            self.revealing.insert(key.to_string(), arrival);
            return 0;
        };
        let backlog = total_characters.saturating_sub(reveal.shown_characters);
        let step = reveal_step(backlog, now.saturating_duration_since(reveal.last_frame_at));
        reveal.shown_characters = (reveal.shown_characters + step).min(total_characters);
        reveal.last_frame_at = now;
        reveal.shown_characters
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_backlog_is_caught_up_within_the_horizon() {
        assert_eq!(reveal_step(100, Duration::from_millis(16)), 11);
        assert_eq!(reveal_step(0, Duration::from_millis(16)), 0);
        assert_eq!(reveal_step(100, CATCH_UP_HORIZON), 100);
        assert_eq!(reveal_step(3, Duration::ZERO), 1);
    }

    #[test]
    fn only_an_answer_that_arrives_after_opening_is_revealed() {
        let start = Instant::now();
        let mut reveals = TextReveals::default();
        reveals.prime(["old-answer"]);

        assert_eq!(
            reveals.visible_characters("old-answer", 40, true, start),
            40
        );
        assert_eq!(
            reveals.visible_characters("new-answer", 100, true, start),
            0
        );
        assert_eq!(
            reveals.visible_characters("new-answer", 100, true, start + Duration::from_millis(16)),
            11
        );
        // 이어 쓴 글은 보인 자리에서 이어 푼다
        assert_eq!(
            reveals.visible_characters("new-answer", 200, true, start + CATCH_UP_HORIZON * 2),
            200
        );
        // 위로 불러온 이전 답변은 처음 보더라도 전부 보인다
        assert_eq!(
            reveals.visible_characters("older-page", 50, false, start),
            50
        );
    }

    #[test]
    fn nothing_is_revealed_before_the_first_conversation_is_drawn() {
        let mut reveals = TextReveals::default();
        assert_eq!(
            reveals.visible_characters("answer", 30, true, Instant::now()),
            30
        );
    }
}
