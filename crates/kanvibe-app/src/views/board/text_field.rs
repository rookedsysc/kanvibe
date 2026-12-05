//! 보드 화면의 한 줄 입력(검색어·찾기·작업 제목). 커서는 항상 끝에 있고, 입력기(IME) 조합 글자를 받는다.
//! 겉모양(테두리·여백)은 부르는 쪽이 감싸서 정하고, 여기서는 글자·placeholder·커서만 그린다.

use std::ops::Range;

use gpui_kit::{
    App, Bounds, Context, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render, Rgba,
    SharedString, Styled, UTF16Selection, Window, canvas, div, px,
};

use crate::components::ime::{composition_selection, utf16_range};
use crate::qa::targets::qa_text_input_layer;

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
            .unwrap_or(self.text.len()..self.text.len());
        let start = range.start;
        self.text.replace_range(range, new_text);
        cx.emit(TextFieldEvent::Changed(self.text.clone()));
        cx.notify();
        self.text[..start].encode_utf16().count()
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let has_command_modifier = keystroke.modifiers.control || keystroke.modifiers.platform;
        match keystroke.key.as_str() {
            "backspace" if self.composition.is_none() => {
                if self.text.pop().is_some() {
                    cx.emit(TextFieldEvent::Changed(self.text.clone()));
                    cx.notify();
                }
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
            "a" if has_command_modifier => cx.stop_propagation(),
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
        let range = self.composition.as_ref().map_or_else(
            || {
                let end = self.text.encode_utf16().count();
                end..end
            },
            |marked| marked.selection.clone(),
        );
        Some(UTF16Selection {
            range,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.composition.as_ref().map(|marked| marked.range.clone())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.composition = None;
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
        Some(self.text.encode_utf16().count())
    }
}

impl Render for BoardTextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window);
        if !is_focused {
            self.composition = None;
        }
        let entity = cx.entity();
        let focus_handle = self.focus_handle.clone();
        let (content, color) = if self.text.is_empty() {
            (self.placeholder.to_string(), self.placeholder_color)
        } else {
            (self.text.clone(), self.text_color)
        };
        let caret_color = self.caret_color;
        let caret =
            move || is_focused.then(|| div().w(px(1.0)).h(px(16.0)).flex_none().bg(caret_color));
        let caret_first = self.text.is_empty();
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
            .children(caret().filter(|_| caret_first))
            .child(div().flex_none().whitespace_nowrap().child(content))
            .children(caret().filter(|_| !caret_first))
            .children(qa_target)
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window: &mut Window, cx: &mut App| {
                        window.handle_input(
                            &focus_handle,
                            ElementInputHandler::new(bounds, entity.clone()),
                            cx,
                        );
                    },
                )
                .absolute()
                .size_full(),
            )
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
