//! 스레드마다 띄운 외부 명령의 수. 동작 하나가 명령을 몇 번 실행했는지 성능 표식으로 남길 때 쓴다.
//!
//! pane chat 전송처럼 한 스레드에서 끝나는 동작은 시작 전과 끝난 뒤의 값 차이가 그 동작의 명령 수다. 같은 때 다른 스레드에서
//! 돈 폴링 조회는 섞이지 않는다. 로컬 실행은 프로세스 하나, 원격 실행은 ssh 왕복 하나를 한 번으로 센다.

use std::cell::Cell;

thread_local! {
    static STARTED_COMMANDS: Cell<u64> = const { Cell::new(0) };
}

/// 지금 스레드가 외부 명령을 하나 띄웠다고 센다
pub fn count_started_command() {
    STARTED_COMMANDS.with(|count| count.set(count.get() + 1));
}

/// 지금 스레드가 지금까지 띄운 외부 명령 수
pub fn started_command_count() -> u64 {
    STARTED_COMMANDS.with(Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_the_commands_started_on_the_same_thread() {
        let before = started_command_count();
        count_started_command();
        count_started_command();
        std::thread::spawn(count_started_command).join().unwrap();

        assert_eq!(started_command_count() - before, 2);
    }
}
