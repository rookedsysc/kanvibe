//! 원격 tmux client를 알아보는 표식. 로컬에서는 PTY의 PID가 곧 tmux client PID지만, 원격에서는 ssh PID라 맞지 않는다.
//! 그래서 원격 셸이 attach 직전에 자기 tty를 OSC 표식으로 내고, 레지스트리가 출력 앞부분에서 그 값을 읽어 둔다.
//! tmux client는 셸의 tty를 물려받으므로 `list-clients`의 `client_tty`와 견줄 수 있다.

/// 표준 OSC 번호와 겹치지 않는 KanVibe 전용 번호. 터미널 화면은 모르는 OSC를 그리지 않고 지나간다
const REPORT_KEY: &str = "5379;kanvibe-tmux-client-tty=";
const OSC_START: &str = "\x1b]";
const REPORT_TERMINATOR: char = '\x07';
/// attach 직전에 나온 표식만 믿는다. 세션 화면이 흐르기 시작한 뒤 원격 프로그램이 흉내 낸 출력은 받지 않는다
const REPORT_SCAN_LIMIT_BYTES: usize = 16 * 1024;
/// tty 경로로 받을 최대 길이
const MAX_TTY_PATH_LENGTH: usize = 64;

/// 원격 셸에서 attach 전에 실행해 자기 tty를 알린다. tty가 없으면 `not a tty`가 나가고 읽는 쪽이 버린다
pub(super) fn build_client_tty_report_command() -> String {
    format!("printf '\\033]{REPORT_KEY}%s\\007' \"$(tty)\" 2>/dev/null;")
}

/// PTY 출력 앞부분에서 표식을 찾는다. 읽기 경계에 걸친 표식을 잇도록 상한까지 모아 둔다
#[derive(Default)]
pub(super) struct ClientTtyReportScan {
    pending_output: String,
    is_finished: bool,
    reported_tty: Option<String>,
}

impl ClientTtyReportScan {
    pub fn observe(&mut self, data: &str) {
        if self.is_finished {
            return;
        }
        self.pending_output.push_str(data);
        self.reported_tty = find_reported_tty(&self.pending_output);
        if self.reported_tty.is_some() || self.pending_output.len() > REPORT_SCAN_LIMIT_BYTES {
            self.is_finished = true;
            self.pending_output = String::new();
        }
    }

    pub fn reported_tty(&self) -> Option<&str> {
        self.reported_tty.as_deref()
    }
}

/// 장치 경로 모양이 아니면 버린다
fn find_reported_tty(output: &str) -> Option<String> {
    let prefix = format!("{OSC_START}{REPORT_KEY}");
    let start = output.find(&prefix)? + prefix.len();
    let length = output[start..].find(REPORT_TERMINATOR)?;
    let tty = &output[start..start + length];
    let is_device_path = tty.starts_with("/dev/")
        && tty.len() <= MAX_TTY_PATH_LENGTH
        && !tty.chars().any(char::is_control);
    is_device_path.then(|| tty.to_string())
}
