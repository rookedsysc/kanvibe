//! 화면에서 읽는 입력란 상태와 에이전트 작업 여부. CLI마다 실제 화면에서 확인한 배치만 판정하고 나머지는 unknown이다.

use std::sync::LazyLock;

use kanvibe_ai::javascript::{
    JS_WHITESPACE_CLASS, js_trim, js_trim_end, utf16_length, utf16_prefix, utf16_suffix_from,
};
use kanvibe_ai::pane_chat::codex_display::{display_columns, is_codex_main_composer_ready};
use kanvibe_ai::pane_chat::process::{PaneChatProcess, PaneChatProvider};
use kanvibe_ai::pane_chat::snapshot::{PaneChatAgentActivity, PaneChatInputState};
use regex::Regex;

use super::codex_display::codex_display;
use crate::pane_chat::surface::PaneChatSurface;

/// 입력란이 비어 있을 때 Codex가 그 자리에 보여 주는 안내 문구
pub(super) const EMPTY_CODEX_COMPOSER_HINT: &str = "Ask Codex to do anything";
/// Codex 상태 줄과 입력란 사이에는 사용량 경고 같은 줄이 끼어들 수 있어 입력란 위로 이만큼 찾는다
const CODEX_WORKING_STATUS_SEARCH_ROWS: usize = 6;

/// JS 정규식의 `\s`를 JS 공백 글자로 바꿔 컴파일한다
fn compile(pattern: &str) -> Regex {
    Regex::new(&pattern.replace(r"\s", &format!("[{JS_WHITESPACE_CLASS}]"))).expect("입력란 패턴")
}

static GEMINI_MARKER: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*> "));
static OPENCODE_MARKER: LazyLock<Regex> = LazyLock::new(|| compile(r"^\s*┃ {2}"));
static GEMINI_PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| compile(r"^Type your message(?: or @path/to/file)?$"));
static OPENCODE_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| compile(r"^Ask anything…(?:\s|$)"));
static GEMINI_BORDER: LazyLock<Regex> = LazyLock::new(|| compile(r"^─{3,}\s*$"));
static CLAUDE_TRY_HINT: LazyLock<Regex> = LazyLock::new(|| compile(r"^Try\s+"));
/// Claude가 작업 중일 때만 입력란 아래 footer에 붙이는 중단 안내
static CLAUDE_WORKING_FOOTER_HINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)esc to interrupt(?-u:\b)").expect("작업 중 안내 패턴"));
/// Codex가 작업 중일 때만 입력란 위에 띄우는 상태 줄. 예: "• Working (3s • esc to interrupt)"
static CODEX_WORKING_STATUS_LINE: LazyLock<Regex> = LazyLock::new(|| {
    compile(&format!(
        r"^•\s{dot}*\({dot}*(?-u:\b)esc to interrupt\)$",
        dot = kanvibe_ai::javascript::JS_DOT
    ))
});

/// 입력 줄 바로 위아래에 긋는 가로선. Claude 2.1.341과 Codex 0.175에서 확인했다
static COMPOSER_RULE_ROW: LazyLock<Regex> = LazyLock::new(|| compile(r"^─{3,}\s*$"));
/// 붙여넣은 글·이미지를 줄여 보여 주는 자리표시. 화면의 글이 초안 그대로가 아니므로 가져오지 않는다
static PASTE_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(?:Pasted text #\d+|Pasted Content \d+|Image #\d+)").expect("자리표시 패턴")
});
/// 입력 줄 글이 시작하는 칸. 첫 줄은 입력란 표시와 공백, 이어지는 줄은 두 칸 들여쓰기다
const DRAFT_TEXT_COLUMN: usize = 2;
/// Claude 2.1.341은 pane 너비에서 네 칸을 뺀 너비로 입력 글을 접는다(100칸에서 96칸, 60칸에서 56칸)
const CLAUDE_DRAFT_MARGIN_COLUMNS: usize = 4;
/// Codex 0.175는 입력란 표시 두 칸만 빼고 접는다
const CODEX_DRAFT_MARGIN_COLUMNS: usize = 2;

/// 터미널 CLI 입력줄에 남은 초안과 화면에서 차지한 줄 수
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TerminalInputDraft {
    pub text: String,
    pub rows: usize,
}

/// JS `line.indexOf(pattern)`의 UTF-16 위치
fn utf16_index_of(line: &str, pattern: &str) -> Option<usize> {
    line.find(pattern)
        .map(|byte_index| utf16_length(&line[..byte_index]))
}

/// 입력란이 비어 있어 바로 붙여넣어도 되는지. `verify_codex_empty`를 켜면 Codex 표시 대상은 Codex 고유의 빈 입력란 표시가 있어야만 ready다
pub(crate) fn read_input_state(
    surface: &PaneChatSurface,
    process: &PaneChatProcess,
    verify_codex_empty: bool,
) -> PaneChatInputState {
    let (Some(line), Some(cursor_column)) = (surface.input_line.as_deref(), surface.cursor_column)
    else {
        return PaneChatInputState::Unknown;
    };
    match process.provider {
        PaneChatProvider::Gemini | PaneChatProvider::Opencode => {
            read_bordered_input_state(surface, process.provider, line, cursor_column)
        }
        PaneChatProvider::Codex => read_codex_composer_state(surface, verify_codex_empty)
            .unwrap_or_else(|| {
                read_marker_input_state(surface, process.provider, line, cursor_column)
            }),
        PaneChatProvider::Claude => {
            read_marker_input_state(surface, process.provider, line, cursor_column)
        }
    }
}

/// Codex 화면 판정으로 결론이 나는 경우만 돌려준다
fn read_codex_composer_state(
    surface: &PaneChatSurface,
    verify_codex_empty: bool,
) -> Option<PaneChatInputState> {
    let text = codex_display(surface).map(|display| display.composer_text);
    let is_native_empty = surface.is_input_placeholder
        && surface.cursor_column == Some(2)
        && surface
            .input_line
            .as_deref()
            .is_some_and(|line| line.starts_with("› "))
        && match (&surface.viewport_lines, surface.cursor_row) {
            (Some(lines), Some(row)) => is_codex_main_composer_ready(lines, row),
            _ => false,
        };
    if verify_codex_empty && is_native_empty {
        return Some(PaneChatInputState::Ready);
    }
    let is_hint_or_empty = |text: &str| text.is_empty() || text == EMPTY_CODEX_COMPOSER_HINT;
    match text.as_deref() {
        Some(text) if !is_hint_or_empty(text) => Some(PaneChatInputState::Occupied),
        Some(_) if verify_codex_empty => Some(PaneChatInputState::Occupied),
        _ => None,
    }
}

/// 입력란 표시(`❯`, `›`) 바로 뒤에 커서가 있고 글이 없거나 안내 문구뿐이면 ready다
fn read_marker_input_state(
    surface: &PaneChatSurface,
    provider: PaneChatProvider,
    line: &str,
    cursor_column: usize,
) -> PaneChatInputState {
    let marker = if provider == PaneChatProvider::Claude {
        "❯"
    } else {
        "›"
    };
    let Some(start) = utf16_index_of(line, marker) else {
        return PaneChatInputState::Unknown;
    };
    if !js_trim(utf16_prefix(line, start)).is_empty() {
        return PaneChatInputState::Unknown;
    }
    let value = js_trim(utf16_suffix_from(line, start + 1));
    let is_placeholder = surface.is_input_placeholder
        || match provider {
            PaneChatProvider::Codex => value == EMPTY_CODEX_COMPOSER_HINT,
            _ => CLAUDE_TRY_HINT.is_match(value),
        };
    if cursor_column == start + 2 && (value.is_empty() || is_placeholder) {
        PaneChatInputState::Ready
    } else {
        PaneChatInputState::Occupied
    }
}

/// Gemini는 위아래 경계선 사이, OpenCode는 `┃` 테두리 블록 안의 글을 모두 본다. 커서 줄만 비어 있고 다른 줄에 draft가 남은 경우를 막는다
fn read_bordered_input_state(
    surface: &PaneChatSurface,
    provider: PaneChatProvider,
    line: &str,
    cursor_column: usize,
) -> PaneChatInputState {
    let is_gemini = provider == PaneChatProvider::Gemini;
    let marker = if is_gemini {
        &GEMINI_MARKER
    } else {
        &OPENCODE_MARKER
    };
    let Some(found) = marker.find(line) else {
        return PaneChatInputState::Unknown;
    };
    let input_column = match is_gemini {
        true => utf16_index_of(line, ">").map_or(1, |index| index + 2),
        false => utf16_length(found.as_str()),
    };
    let value = js_trim(utf16_suffix_from(line, input_column));
    let is_placeholder = match is_gemini {
        true => GEMINI_PLACEHOLDER.is_match(value),
        false => OPENCODE_PLACEHOLDER.is_match(value),
    };
    let (Some(lines), Some(row)) = (surface.viewport_lines.as_ref(), surface.cursor_row) else {
        return PaneChatInputState::Unknown;
    };
    if lines.get(row).map(String::as_str) != Some(line) {
        return PaneChatInputState::Unknown;
    }
    let block = match is_gemini {
        true => read_gemini_block(lines, row),
        false => read_opencode_block(lines, row, line, input_column, is_placeholder),
    };
    if let Some(state) = block {
        return state;
    }
    if cursor_column == input_column && (value.is_empty() || is_placeholder) {
        PaneChatInputState::Ready
    } else {
        PaneChatInputState::Occupied
    }
}

/// 경계선 배치가 맞지 않으면 unknown, 첫 줄 아래에 글이 남았으면 occupied다. 판정을 이어 가야 하면 `None`이다
fn read_gemini_block(lines: &[String], row: usize) -> Option<PaneChatInputState> {
    if row < 1 || !GEMINI_BORDER.is_match(&lines[row - 1]) {
        return Some(PaneChatInputState::Unknown);
    }
    let Some(end) = (row + 1..lines.len()).find(|index| GEMINI_BORDER.is_match(&lines[*index]))
    else {
        return Some(PaneChatInputState::Unknown);
    };
    let has_draft = lines[row + 1..end]
        .iter()
        .any(|content| !js_trim(content).is_empty());
    has_draft.then_some(PaneChatInputState::Occupied)
}

fn read_opencode_block(
    lines: &[String],
    row: usize,
    line: &str,
    input_column: usize,
    is_placeholder: bool,
) -> Option<PaneChatInputState> {
    let prefix_length = utf16_index_of(line, "┃").map_or(0, |index| index + 1);
    let prefix = utf16_prefix(line, prefix_length);
    let mut start = row;
    let mut end = row;
    while start > 0 && lines[start - 1].starts_with(prefix) {
        start -= 1;
    }
    while end + 1 < lines.len() && lines[end + 1].starts_with(prefix) {
        end += 1;
    }
    let bottom = format!(
        "{}╹▀",
        utf16_prefix(prefix, prefix_length.saturating_sub(1))
    );
    let has_bottom = lines
        .get(end + 1)
        .is_some_and(|next| next.starts_with(&bottom));
    if !has_bottom || end <= start || !lines[end].contains(" · ") {
        return Some(PaneChatInputState::Unknown);
    }
    let is_occupied = (start..end).any(|index| {
        let text = js_trim(utf16_suffix_from(&lines[index], input_column));
        !text.is_empty() && !(index == row && is_placeholder)
    });
    (is_occupied || row == end).then_some(PaneChatInputState::Occupied)
}

/// 입력줄에 남은 초안 전체를 읽는다. 지우는 키(`Ctrl+U`)를 실제 CLI에서 확인한 Claude와 Codex만 읽는다.
/// 위아래 가로선 사이의 입력 줄이 모두 보이고, 커서가 마지막 줄의 글 끝에 있으며, 붙여넣기 자리표시가 없을 때만 돌려준다.
/// 커서가 글 중간에 있으면 `Ctrl+U`가 커서 뒤의 글을 남기므로 읽지 않는다
pub(crate) fn read_input_draft(
    surface: &PaneChatSurface,
    process: &PaneChatProcess,
) -> Option<TerminalInputDraft> {
    let (marker, margin_columns) = match process.provider {
        PaneChatProvider::Claude => ('❯', CLAUDE_DRAFT_MARGIN_COLUMNS),
        PaneChatProvider::Codex => ('›', CODEX_DRAFT_MARGIN_COLUMNS),
        _ => return None,
    };
    let lines = surface.viewport_lines.as_ref()?;
    let (cursor_row, cursor_column) = (surface.cursor_row?, surface.cursor_column?);
    if surface.is_input_placeholder || cursor_row >= lines.len() {
        return None;
    }
    let first_row = (0..=cursor_row)
        .rev()
        .find(|row| is_draft_first_row(&lines[*row], marker))?;
    let is_framed = first_row > 0
        && COMPOSER_RULE_ROW.is_match(&lines[first_row - 1])
        && lines
            .get(cursor_row + 1)
            .is_some_and(|below| COMPOSER_RULE_ROW.is_match(below));
    let draft_rows = &lines[first_row..=cursor_row];
    let is_continued = draft_rows[1..]
        .iter()
        .all(|row| row.starts_with("  ") || js_trim(row).is_empty());
    if !is_framed || !is_continued {
        return None;
    }
    let texts: Vec<&str> = draft_rows
        .iter()
        .map(|row| js_trim_end(utf16_suffix_from(row, DRAFT_TEXT_COLUMN)))
        .collect();
    let last_text = texts.last().copied().unwrap_or_default();
    let is_cursor_at_end =
        cursor_column as isize >= DRAFT_TEXT_COLUMN as isize + display_columns(last_text);
    let text_columns = surface
        .viewport_columns
        .map(|columns| columns.saturating_sub(margin_columns));
    let text = join_draft_rows(&texts, text_columns)?;
    let is_readable =
        is_cursor_at_end && !js_trim(&text).is_empty() && !PASTE_PLACEHOLDER.is_match(&text);
    is_readable.then_some(TerminalInputDraft {
        text,
        rows: texts.len(),
    })
}

/// 입력란 표시와 공백으로 시작하는 줄. Claude는 표시 뒤에 줄바꿈 없는 공백(U+00A0)을 그린다
fn is_draft_first_row(row: &str, marker: char) -> bool {
    let mut characters = row.chars();
    characters.next() == Some(marker) && matches!(characters.next(), Some(' ' | '\u{a0}'))
}

/// 화면 줄들을 초안 글로 잇는다. 다음 줄의 첫 낱말이 앞 줄에 들어갈 수 없었으면 CLI가 접은 자리라 공백으로,
/// 앞 줄이 꽉 찼으면 낱말을 자른 자리라 그대로, 그 밖에는 사용자가 넣은 줄바꿈으로 잇는다.
/// 여러 줄인데 화면 너비를 모르면 접힌 자리를 가릴 수 없어 읽지 않는다
fn join_draft_rows(texts: &[&str], text_columns: Option<usize>) -> Option<String> {
    let mut joined = texts.first()?.to_string();
    for pair in texts.windows(2) {
        let (previous, next) = (pair[0], pair[1]);
        let columns = text_columns? as isize;
        let next_word = next.split(' ').next().unwrap_or_default();
        let previous_columns = display_columns(previous);
        let separator = if previous_columns >= columns {
            ""
        } else if !next.is_empty() && previous_columns + 1 + display_columns(next_word) > columns {
            " "
        } else {
            "\n"
        };
        joined.push_str(separator);
        joined.push_str(next);
    }
    Some(joined)
}

/// 에이전트가 응답을 만들거나 도구를 실행하는 중인지 화면 표시로 판정한다.
/// Claude 2.1.325와 Codex 0.169에서 작업 중에만 나타나고 끝나면 사라지는 것을 확인한 자리만 본다.
/// 대화 본문에 같은 문구가 있어도 속지 않게 입력란 기준 위치로 좁히고, 확인하지 않은 CLI나 화면 좌표가 없는 surface는 unknown이다
pub(super) fn read_agent_activity(
    surface: &PaneChatSurface,
    process: &PaneChatProcess,
) -> PaneChatAgentActivity {
    let (Some(lines), Some(input_row)) = (surface.viewport_lines.as_ref(), surface.cursor_row)
    else {
        return PaneChatAgentActivity::Unknown;
    };
    if input_row >= lines.len() {
        return PaneChatAgentActivity::Unknown;
    }
    let is_working = match process.provider {
        PaneChatProvider::Claude => lines[input_row + 1..]
            .iter()
            .any(|line| CLAUDE_WORKING_FOOTER_HINT.is_match(line)),
        PaneChatProvider::Codex => lines
            [input_row.saturating_sub(CODEX_WORKING_STATUS_SEARCH_ROWS)..input_row]
            .iter()
            .any(|line| CODEX_WORKING_STATUS_LINE.is_match(js_trim(line))),
        _ => return PaneChatAgentActivity::Unknown,
    };
    match is_working {
        true => PaneChatAgentActivity::Working,
        false => PaneChatAgentActivity::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane_chat::service::tests::harness::surface;

    const RULE_100: &str = "────────────────────────────────────────────────────────────────────────────────────────────────────";

    fn process(provider: PaneChatProvider) -> PaneChatProcess {
        PaneChatProcess {
            pid: 200,
            process_start_time: "start".to_string(),
            provider,
            codex_server_socket: None,
        }
    }

    /// tmux `capture-pane`으로 받은 화면. `cursor`는 tmux `cursor_x,cursor_y`를 화면 줄 번호로 옮긴 값이다
    fn screen(rows: &[&str], cursor: (usize, usize), columns: usize) -> PaneChatSurface {
        PaneChatSurface {
            input_line: Some(rows[cursor.1].to_string()),
            cursor_column: Some(cursor.0),
            cursor_row: Some(cursor.1),
            viewport_lines: Some(rows.iter().map(|row| row.to_string()).collect()),
            viewport_columns: Some(columns),
            ..surface()
        }
    }

    fn draft_text(surface: &PaneChatSurface, provider: PaneChatProvider) -> Option<String> {
        read_input_draft(surface, &process(provider)).map(|draft| draft.text)
    }

    /// Claude Code 2.1.341(100칸)에서 한 줄 초안을 친 화면. 입력란 표시 뒤는 줄바꿈 없는 공백이다
    #[test]
    fn claude_single_line_draft_is_read_with_its_row_count() {
        let shown = screen(
            &[
                "                                                                                ◐ medium · /effort",
                RULE_100,
                "❯\u{a0}hello draft text",
                RULE_100,
                "  ⏵⏵ auto mode on (shift+tab to cycle)",
            ],
            (18, 2),
            100,
        );
        let draft = read_input_draft(&shown, &process(PaneChatProvider::Claude));
        assert_eq!(
            draft,
            Some(TerminalInputDraft {
                text: "hello draft text".to_string(),
                rows: 1
            })
        );
    }

    /// Claude는 pane 너비에서 네 칸을 뺀 96칸에서 낱말 단위로 접는다. 접힌 자리는 공백 하나로 잇는다
    #[test]
    fn claude_wrapped_draft_joins_the_folded_rows_with_a_space() {
        let shown = screen(
            &[
                RULE_100,
                "❯\u{a0}this is a much longer draft that will certainly wrap across more than one row of the terminal",
                "  because it is long and keeps going with words",
                RULE_100,
                "  ⏵⏵ auto mode on (shift+tab to cycle)",
            ],
            (47, 2),
            100,
        );
        let draft = read_input_draft(&shown, &process(PaneChatProvider::Claude)).unwrap();
        assert_eq!(
            draft.text,
            "this is a much longer draft that will certainly wrap across more than one row of the terminal because it is long and keeps going with words"
        );
        assert_eq!(draft.rows, 2);
    }

    /// 다음 낱말이 앞 줄에 들어갈 수 있었는데 줄이 바뀌었으면 사용자가 넣은 줄바꿈이다
    #[test]
    fn claude_multi_line_draft_keeps_the_user_line_break() {
        let shown = screen(
            &[
                RULE_100,
                "❯\u{a0}first line",
                "  second line",
                RULE_100,
                "  ⏵⏵ auto mode on (shift+tab to cycle)",
            ],
            (13, 2),
            100,
        );
        assert_eq!(
            draft_text(&shown, PaneChatProvider::Claude).as_deref(),
            Some("first line\nsecond line")
        );
    }

    /// 60칸 pane에서 띄어쓰기 없는 130자는 56자씩 잘린다. 꽉 찬 줄은 그대로 잇는다
    #[test]
    fn claude_forced_split_rows_join_without_a_separator() {
        let rule = "─".repeat(60);
        let first = format!("❯\u{a0}{}", "a".repeat(56));
        let second = format!("  {}", "a".repeat(56));
        let third = format!("  {}", "a".repeat(18));
        let shown = screen(&[&rule, &first, &second, &third, &rule], (20, 3), 60);
        assert_eq!(
            draft_text(&shown, PaneChatProvider::Claude),
            Some("a".repeat(130))
        );
    }

    /// Codex 0.175(100칸)는 표시 두 칸만 빼고 98칸에서 접는다
    #[test]
    fn codex_wrapped_and_multi_line_drafts_are_read() {
        let wrapped = screen(
            &[
                "                                                            ⚠ weekly limit: only <1% left · /status",
                RULE_100,
                "› this is a much longer codex draft that will certainly wrap across more than one row of the",
                "  terminal because it is long",
                RULE_100,
                "  GPT-6-Luna high · /work",
            ],
            (29, 3),
            100,
        );
        assert_eq!(
            draft_text(&wrapped, PaneChatProvider::Codex).as_deref(),
            Some(
                "this is a much longer codex draft that will certainly wrap across more than one row of the terminal because it is long"
            )
        );
        let multi_line = screen(
            &[RULE_100, "› first line", "  second line", RULE_100],
            (13, 2),
            100,
        );
        let draft = read_input_draft(&multi_line, &process(PaneChatProvider::Codex)).unwrap();
        assert_eq!(draft.text, "first line\nsecond line");
        assert_eq!(draft.rows, 2);
    }

    /// `Ctrl+U`는 커서 뒤의 글을 남기므로, 커서가 글 끝이 아니면 읽지 않는다
    #[test]
    fn a_draft_with_the_cursor_inside_it_is_not_read() {
        let shown = screen(
            &[RULE_100, "❯\u{a0}hello draft text", RULE_100],
            (15, 1),
            100,
        );
        assert_eq!(draft_text(&shown, PaneChatProvider::Claude), None);
        let above_last_row = screen(
            &[RULE_100, "› first line", "  second line", RULE_100],
            (12, 1),
            100,
        );
        assert_eq!(draft_text(&above_last_row, PaneChatProvider::Codex), None);
    }

    /// 화면이 초안 그대로가 아닌 경우: 접어 보인 붙여넣기, 이미지 자리표시, 아래 가로선이 없는 배치, 셸 모드
    #[test]
    fn drafts_the_screen_does_not_show_verbatim_are_not_read() {
        let cases = [
            (
                "❯\u{a0}[Pasted text #1 +12 lines]",
                PaneChatProvider::Claude,
            ),
            ("❯\u{a0}look at [Image #1]", PaneChatProvider::Claude),
            ("› [Pasted Content 1204 chars]", PaneChatProvider::Codex),
            ("!\u{a0}ls -la", PaneChatProvider::Claude),
        ];
        for (row, provider) in cases {
            let column = 2 + display_columns(utf16_suffix_from(row, 2)) as usize;
            let shown = screen(&[RULE_100, row, RULE_100], (column, 1), 100);
            assert_eq!(draft_text(&shown, provider), None, "{row}");
        }
        let unframed = screen(&[RULE_100, "› hello", "", "  ? for shortcuts"], (7, 1), 100);
        assert_eq!(draft_text(&unframed, PaneChatProvider::Codex), None);
    }

    /// 여러 줄 초안은 화면 너비를 알아야 접힌 자리를 가린다
    #[test]
    fn a_multi_row_draft_without_the_viewport_width_is_not_read() {
        let shown = PaneChatSurface {
            viewport_columns: None,
            ..screen(
                &[RULE_100, "❯\u{a0}first", "  second", RULE_100],
                (8, 2),
                100,
            )
        };
        assert_eq!(draft_text(&shown, PaneChatProvider::Claude), None);
    }

    /// 지우는 키를 확인하지 않은 CLI는 초안을 읽지 않고 지금처럼 막는다
    #[test]
    fn gemini_and_opencode_drafts_are_not_read() {
        let shown = screen(&[RULE_100, "› native draft", RULE_100], (14, 1), 100);
        for provider in [PaneChatProvider::Gemini, PaneChatProvider::Opencode] {
            assert_eq!(draft_text(&shown, provider), None);
        }
    }
}
