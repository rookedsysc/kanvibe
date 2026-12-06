use std::ops::Range;

use gpui_kit::{App, FocusHandle, Window};

pub(crate) fn focus_text_input(handle: &FocusHandle, window: &mut Window, cx: &mut App) {
    if handle.is_focused(window) {
        return;
    }
    handle.focus(window, cx);
    if cfg!(target_os = "macos") {
        let handle = handle.clone();
        // AppKit can deliver the next key to the IME before GPUI's scheduled paint
        // registers the newly focused handler. Register it after the focus event.
        window.defer(cx, move |window, cx| {
            if handle.is_focused(window) {
                window.draw(cx).clear(cx);
            }
        });
    }
}

/// UTF-16 범위를 문자 경계에 맞춘 뒤 문자열 바이트 범위와 함께 돌려준다.
pub(crate) fn utf16_range(text: &str, range: Range<usize>) -> (Range<usize>, Range<usize>) {
    let index = |offset| {
        let mut utf16_offset = 0;
        for (byte, character) in text.char_indices() {
            if utf16_offset >= offset {
                return (byte, utf16_offset);
            }
            utf16_offset += character.len_utf16();
        }
        (text.len(), utf16_offset)
    };
    let (start_byte, start_offset) = index(range.start);
    let (end_byte, end_offset) = index(range.end.max(range.start));
    (start_byte..end_byte, start_offset..end_offset)
}

/// 입력기가 지정한 선택은 새 조합 문자열 안의 상대 UTF-16 범위다.
pub(crate) fn composition_selection(
    start: usize,
    text: &str,
    selected: Option<Range<usize>>,
) -> Range<usize> {
    let selection = selected.map_or_else(
        || {
            let end = text.encode_utf16().count();
            end..end
        },
        |range| utf16_range(text, range).1,
    );
    start + selection.start..start + selection.end
}
