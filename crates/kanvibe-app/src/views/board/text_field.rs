//! 보드와 전역 검색의 한 줄 입력. 테두리와 여백은 호출부가 정하고, 입력란은 글자·선택·커서를 그린다.

use std::ops::Range;

use gpui_kit::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels,
    Render, Rgba, SharedString, Styled, TextAlign, TextRun, UTF16Selection, Window, canvas, div,
    fill, point, px, size,
};
use kanvibe_domain::platform::ShortcutPlatform;
use kanvibe_domain::shortcuts::key_event::match_shortcut_event;

use crate::components::ime::{composition_selection, utf16_range};
use crate::qa::targets::qa_text_input_layer;
use crate::shortcuts::{
    ShortcutState, TextFieldMovement, shortcut_event_from_keystroke, text_field_movement,
};
use crate::theme::ThemeTokens;
use crate::views::diff::word_boundary::{next_word_end, previous_word_start};

/// 입력이 바뀌었거나 Enter·Esc를 눌렀을 때 부모에게 알린다
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed(String),
    Submitted {
        is_shift_pressed: bool,
    },
    Escaped,
    /// ↑·↓·Tab(`tab`·`shift-tab`)처럼 입력이 쓰지 않는 키(목록 이동에 쓴다)
    NavigationKey(String),
}

pub struct BoardTextField {
    text: String,
    cursor: usize,
    anchor: usize,
    composition: Option<FieldComposition>,
    placeholder: SharedString,
    focus_handle: FocusHandle,
    pub text_color: Rgba,
    pub placeholder_color: Rgba,
    pub caret_color: Rgba,
}

struct FieldComposition {
    range: Range<usize>,
    selection: Range<usize>,
}

impl EventEmitter<TextFieldEvent> for BoardTextField {}

impl Focusable for BoardTextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BoardTextField {
    pub fn new(
        placeholder: impl Into<SharedString>,
        colors: [Rgba; 3],
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            text: String::new(),
            cursor: 0,
            anchor: 0,
            composition: None,
            placeholder: placeholder.into(),
            focus_handle: cx.focus_handle(),
            text_color: colors[0],
            placeholder_color: colors[1],
            caret_color: colors[2],
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        self.composition = None;
        cx.notify();
    }

    /// 값을 통째로 바꾸고 입력이 바뀌었다고 알린다(Playwright `fill`)
    pub fn fill(&mut self, text: &str, cx: &mut Context<Self>) {
        self.set_text(text, cx);
        cx.emit(TextFieldEvent::Changed(self.text.clone()));
    }

    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        cx: &mut Context<Self>,
    ) -> usize {
        let range = range
            .or_else(|| self.composition.as_ref().map(|marked| marked.range.clone()))
            .map(|range| utf16_range(&self.text, range).0)
            .unwrap_or_else(|| self.selection());
        let start = range.start;
        self.text.replace_range(range, new_text);
        self.cursor = start + new_text.len();
        self.anchor = self.cursor;
        cx.emit(TextFieldEvent::Changed(self.text.clone()));
        cx.notify();
        self.text[..start].encode_utf16().count()
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn previous_character(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next_character(&self) -> usize {
        self.text[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |character| self.cursor + character.len_utf8())
    }

    fn move_cursor(&mut self, movement: TextFieldMovement, is_extending: bool) {
        use TextFieldMovement::*;

        let selection = self.selection();
        self.cursor = match movement {
            Left if !is_extending && !selection.is_empty() => selection.start,
            Right if !is_extending && !selection.is_empty() => selection.end,
            Left => self.previous_character(),
            Right => self.next_character(),
            PreviousWord => previous_word_start(&self.text, self.cursor),
            NextWord => next_word_end(&self.text, self.cursor),
            Start => 0,
            End => self.text.len(),
        };
        if !is_extending {
            self.anchor = self.cursor;
        }
        self.composition = None;
    }

    fn delete(&mut self, is_backward: bool, cx: &mut Context<Self>) {
        if self.selection().is_empty() {
            self.anchor = if is_backward {
                self.previous_character()
            } else {
                self.next_character()
            };
        }
        if !self.selection().is_empty() {
            self.replace(None, "", cx);
        }
    }

    /// 고른 글자를 클립보드에 넣고, 잘라내기면 입력에서 지운다. 고른 글자가 없으면 아무것도 하지 않는다
    fn copy_selection(&mut self, is_cut: bool, cx: &mut Context<Self>) {
        let selection = self.selection();
        if selection.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(self.text[selection].to_string()));
        if is_cut {
            self.replace(None, "", cx);
        }
    }

    /// 한 줄 입력이라 클립보드 글의 줄바꿈은 공백으로 바꿔 커서(또는 고른 글자) 자리에 넣는다
    fn paste_clipboard_text(&mut self, cx: &mut Context<Self>) {
        let Some(pasted) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.replace(None, &pasted.replace(['\r', '\n'], " "), cx);
        self.composition = None;
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let shortcut = shortcut_event_from_keystroke(keystroke);
        let platform = cx
            .try_global::<ShortcutState>()
            .map_or_else(ShortcutPlatform::current, |state| state.platform);
        if match_shortcut_event(&shortcut, "Mod+A", platform) {
            self.anchor = 0;
            self.move_cursor(TextFieldMovement::End, true);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        let is_cut = match_shortcut_event(&shortcut, "Mod+X", platform);
        if is_cut || match_shortcut_event(&shortcut, "Mod+C", platform) {
            self.copy_selection(is_cut, cx);
            cx.stop_propagation();
            return;
        }
        if match_shortcut_event(&shortcut, "Mod+V", platform) {
            self.paste_clipboard_text(cx);
            cx.stop_propagation();
            return;
        }
        if let Some(movement) = text_field_movement(&shortcut, platform) {
            self.move_cursor(movement, shortcut.modifiers.has_shift);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        match keystroke.key.as_str() {
            "backspace" | "delete" if self.composition.is_none() => {
                self.delete(keystroke.key == "backspace", cx);
                cx.stop_propagation();
            }
            "enter" => {
                cx.emit(TextFieldEvent::Submitted {
                    is_shift_pressed: keystroke.modifiers.shift,
                });
                cx.stop_propagation();
            }
            "escape" => {
                cx.emit(TextFieldEvent::Escaped);
                cx.stop_propagation();
            }
            "tab" if keystroke.modifiers.shift => {
                cx.emit(TextFieldEvent::NavigationKey("shift-tab".into()));
                cx.stop_propagation();
            }
            "up" | "down" | "tab" => {
                cx.emit(TextFieldEvent::NavigationKey(keystroke.key.clone()));
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl EntityInputHandler for BoardTextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (bytes, adjusted) = utf16_range(&self.text, range);
        *adjusted_range = Some(adjusted);
        self.text.get(bytes).map(str::to_string)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if let Some(marked) = &self.composition {
            return Some(UTF16Selection {
                range: marked.selection.clone(),
                reversed: false,
            });
        }
        let range = self.selection();
        Some(UTF16Selection {
            range: self.text[..range.start].encode_utf16().count()
                ..self.text[..range.end].encode_utf16().count(),
            reversed: self.cursor < self.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.composition.as_ref().map(|marked| marked.range.clone())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(marked) = self.composition.take() {
            let (selection, _) = utf16_range(&self.text, marked.selection);
            self.anchor = selection.start;
            self.cursor = selection.end;
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range, text, cx);
        self.composition = None;
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        selection: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.replace(range, new_text, cx);
        self.composition = (!new_text.is_empty()).then(|| FieldComposition {
            range: start..start + new_text.encode_utf16().count(),
            selection: composition_selection(start, new_text, selection),
        });
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _: gpui_kit::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text[..self.cursor].encode_utf16().count())
    }
}

struct FieldPaint {
    text: SharedString,
    cursor: Option<usize>,
    selection: Range<usize>,
    is_placeholder: bool,
    caret_color: Rgba,
    selection_color: Rgba,
}

impl FieldPaint {
    fn paint(self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let run = TextRun {
            len: self.text.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window
            .text_system()
            .shape_line(self.text, font_size, &[run], None);
        let caret_x = self
            .cursor
            .filter(|_| !self.is_placeholder)
            .map_or(px(0.0), |index| line.x_for_index(index));
        let scroll = (caret_x + px(1.0) - bounds.size.width).max(px(0.0));
        let origin = point(bounds.origin.x - scroll, bounds.origin.y);
        let bar = |x, width| {
            let height = px(16.0).min(bounds.size.height);
            let y = bounds.origin.y + (bounds.size.height - height) / 2.0;
            Bounds::new(point(origin.x + x, y), size(width, height))
        };

        if !self.selection.is_empty() {
            let start = line.x_for_index(self.selection.start);
            let end = line.x_for_index(self.selection.end);
            window.paint_quad(fill(
                bar(start.min(end), (end - start).abs()),
                self.selection_color,
            ));
        }
        let _ = line.paint(
            origin,
            bounds.size.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if self.cursor.is_some() && self.selection.is_empty() {
            window.paint_quad(fill(bar(caret_x.round(), px(1.0)), self.caret_color));
        }
    }
}

impl Render for BoardTextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        if !is_focused {
            self.unmark_text(window, cx);
        }
        let entity = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let is_placeholder = self.text.is_empty();
        let (text, color) = if is_placeholder {
            (self.placeholder.clone(), self.placeholder_color)
        } else {
            (self.text.replace(['\r', '\n'], " ").into(), self.text_color)
        };
        let selection_color = cx
            .try_global::<ThemeTokens>()
            .map_or(self.caret_color, |theme| theme.sidebar.selection);
        let line = FieldPaint {
            text,
            cursor: is_focused.then_some(self.cursor),
            selection: if is_focused { self.selection() } else { 0..0 },
            is_placeholder,
            caret_color: self.caret_color,
            selection_color,
        };
        let line_height = window.line_height().max(px(16.0));
        let fill_target = cx.entity().downgrade();
        let qa_target = (!self.placeholder.is_empty()).then(|| {
            qa_text_input_layer(
                self.placeholder.clone(),
                self.focus_handle.clone(),
                move |value, _, cx| {
                    let _ = fill_target.update(cx, |field, cx| field.fill(value, cx));
                },
            )
        });
        div()
            .id("board-text-field")
            .key_context(crate::shortcuts::BOARD_TEXT_FIELD_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .overflow_hidden()
            .text_color(color)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window: &mut Window, cx: &mut App| {
                        window.handle_input(
                            &focus_handle,
                            ElementInputHandler::new(bounds, entity),
                            cx,
                        );
                        line.paint(bounds, window, cx);
                    },
                )
                .w_full()
                .h(line_height),
            )
            .children(qa_target)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{EntityInputHandler, TestAppContext, rgb};
    use kanvibe_process::project_search::matches_project_search;

    use super::{BoardTextField, TextFieldEvent};
    use crate::views::board::task_filters::tests::project;

    /// 프로젝트 검색칸에 입력기 조합 글자를 넣고, 바뀐 검색어로 걸러지는 프로젝트 이름을 돌려준다
    fn filter_while_composing(cx: &mut TestAppContext, composing: &str) -> Vec<String> {
        let (field, cx) =
            cx.add_window_view(|_, cx| BoardTextField::new("프로젝트 검색...", [rgb(0); 3], cx));
        let queries = Rc::new(RefCell::new(Vec::new()));
        let recorded = queries.clone();
        let _subscription = cx.update(|_, cx| {
            cx.subscribe(&field, move |_, event: &TextFieldEvent, _| {
                if let TextFieldEvent::Changed(query) = event {
                    recorded.borrow_mut().push(query.clone());
                }
            })
        });
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.replace_and_mark_text_in_range(None, composing, None, window, cx)
            })
        });
        let query = queries.borrow().last().cloned().unwrap_or_default();
        let mut korean = project("korean");
        korean.name = "한글 프로젝트".into();
        let mut english = project("english");
        english.name = "English Project".into();
        [korean, english]
            .into_iter()
            .filter(|candidate| matches_project_search(candidate, &query))
            .map(|candidate| candidate.name)
            .collect()
    }

    #[gpui_kit::gpui::test]
    fn ime_replaces_the_selected_initial_jamo_in_the_board_field(cx: &mut TestAppContext) {
        let (field, cx) = cx.add_window_view(|_, cx| BoardTextField::new("", [rgb(0); 3], cx));
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.focus_handle.focus(window, cx);
                field.replace_text_in_range(None, "🦀", window, cx);
                field.replace_and_mark_text_in_range(None, "ㅎ", Some(0..1), window, cx);
                let selected = field.selected_text_range(false, window, cx).unwrap().range;
                assert_eq!(selected, 2..3);
                field.replace_and_mark_text_in_range(Some(selected), "하", Some(0..1), window, cx);
                field.replace_text_in_range(None, "한", window, cx);
                field.replace_and_mark_text_in_range(None, "ㄱ", Some(0..1), window, cx);
                field.replace_text_in_range(None, "글", window, cx);
                assert_eq!(field.text(), "🦀한글");
                assert_eq!(field.marked_text_range(window, cx), None);
            });
        });
    }

    #[gpui_kit::gpui::test]
    fn projects_filter_while_korean_text_is_composing(cx: &mut TestAppContext) {
        assert_eq!(filter_while_composing(cx, "한글"), ["한글 프로젝트"]);
    }

    #[gpui_kit::gpui::test]
    fn english_entered_during_unfinished_composition_keeps_filtering(cx: &mut TestAppContext) {
        assert_eq!(filter_while_composing(cx, "English"), ["English Project"]);
    }
}
