use std::io::Read;

use super::{
    BoardView,
    header::{qa_button_layer, qa_text_layer},
    text_field::{BoardTextField, TextFieldEvent},
};
use crate::components::{TailwindText, box_shadows, dialog::MODAL_LAYER_PRIORITY};
use crate::theme::ThemeTokens;
use base64::Engine;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, PathPromptOptions, StatefulInteractiveElement, Styled, Window,
    anchored, deferred, div, point, px,
};
use kanvibe_domain::{i18n::Translator, project::Project};

pub(super) struct ProjectEditor {
    id: String,
    path: String,
    name: Entity<BoardTextField>,
    icon: Option<String>,
    busy: bool,
    error: Option<&'static str>,
}

impl BoardView {
    pub(super) fn edit_project_button(
        &self,
        theme: &ThemeTokens,
        labels: &Translator,
        project: &Project,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = labels.translate("registryEditor.edit");
        let project = project.clone();
        let name_label = labels.translate("registryEditor.name");
        let colors = [theme.text.primary, theme.text.muted, theme.text.primary];
        div()
            .id(gpui_kit::SharedString::from(format!(
                "registry-edit-{}",
                project.id
            )))
            .relative()
            .cursor_pointer()
            .w(px(46.))
            .h(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .border_1()
            .border_color(theme.border.default)
            .text_size(px(12.))
            .child(label.clone())
            .child(qa_button_layer(&label, &label))
            .on_click(cx.listener(move |view, _, window, cx| {
                if view.registry_editor.as_ref().is_some_and(|e| e.busy) {
                    return;
                }
                let name = cx.new(|cx| {
                    let mut field = BoardTextField::new(name_label.clone(), colors, cx);
                    field.set_text(project.name.clone(), cx);
                    field
                });
                cx.subscribe_in(&name, window, |this, _, event, window, cx| match event {
                    TextFieldEvent::Escaped => this.close_project_editor(window, cx),
                    TextFieldEvent::Submitted { .. } => this.save_project_metadata(cx),
                    _ => {}
                })
                .detach();
                let focus = name.read(cx).focus_handle(cx);
                view.registry_editor = Some(ProjectEditor {
                    id: project.id.clone(),
                    path: project.repo_path.clone(),
                    name,
                    icon: None,
                    busy: false,
                    error: None,
                });
                window.defer(cx, move |window, cx| focus.focus(window, cx));
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn close_project_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.registry_editor.as_ref().is_some_and(|edit| !edit.busy) {
            self.registry_editor = None;
            self.dialog_focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn project_edit_dialog(
        &self,
        theme: &ThemeTokens,
        labels: &Translator,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let edit = self.registry_editor.as_ref()?;
        let viewport = window.viewport_size();
        let title = labels.translate("registryEditor.editTitle");
        let close = Translator::new(self.locale(), "common").translate("close");
        let mut icons = div().flex().gap(px(6.));
        let mut actions = div().flex().gap(px(6.));
        for action in ["pick", "clear", "cancel", "save"] {
            let key = if action == "pick" && edit.icon.as_ref().is_some_and(|s| !s.is_empty()) {
                "picked"
            } else {
                action
            };
            let label = labels.translate(&format!("registryEditor.{key}"));
            let mut button = div()
                .id(action)
                .relative()
                .h(px(32.))
                .px(px(9.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .border_1()
                .border_color(theme.border.default)
                .text_size(px(12.))
                .child(label.clone())
                .child(qa_button_layer(&label, &label));
            if action == "save" {
                button = button
                    .bg(theme.brand.primary)
                    .text_color(theme.text.inverse);
            }
            if !edit.busy {
                button =
                    button
                        .cursor_pointer()
                        .on_click(cx.listener(move |view, _, window, cx| {
                            match action {
                                "pick" => view.pick_project_icon(window, cx),
                                "clear" => {
                                    if let Some(edit) = &mut view.registry_editor {
                                        edit.icon = Some(String::new());
                                        edit.error = None;
                                    }
                                }
                                "cancel" => view.close_project_editor(window, cx),
                                _ => view.save_project_metadata(cx),
                            }
                            cx.notify();
                        }));
            }
            if matches!(action, "pick" | "clear") {
                icons = icons.child(button);
            } else {
                actions = actions.child(button);
            }
        }
        let field = || {
            div()
                .h(px(36.))
                .flex()
                .items_center()
                .px(px(9.))
                .bg(theme.background.page)
                .border_1()
                .border_color(theme.border.default)
                .rounded(px(5.))
        };
        let panel = div()
            .id("registry-editor-dialog")
            .relative()
            .occlude()
            .track_focus(&self.dialog_focus)
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    view.close_project_editor(window, cx);
                }
            }))
            .on_click(|_, _, cx| cx.stop_propagation())
            .w(px(470.))
            .max_w(viewport.width - px(24.))
            .max_h(viewport.height - px(20.))
            .flex()
            .flex_col()
            .rounded(px(10.))
            .overflow_hidden()
            .border_1()
            .border_color(theme.border.default)
            .bg(theme.background.surface)
            .shadow(box_shadows(&theme.shadow.lg))
            .child(qa_text_layer("dialog", &title))
            .child(
                div()
                    .h(px(56.))
                    .px(px(18.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(theme.border.default)
                    .child(div().text_size(px(16.)).css_weight(600).child(title))
                    .child(
                        div()
                            .id("registry-editor-close")
                            .relative()
                            .cursor_pointer()
                            .px(px(6.))
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.close_project_editor(window, cx)
                            }))
                            .child("×")
                            .child(qa_button_layer(&close, &close)),
                    ),
            )
            .child(
                div()
                    .id("registry-editor-fields")
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(18.))
                    .py(px(15.))
                    .text_size(px(13.))
                    .flex()
                    .flex_col()
                    .child(labels.translate("registryEditor.name"))
                    .child(
                        field()
                            .mt(px(6.))
                            .border_color(theme.brand.primary)
                            .child(edit.name.clone()),
                    )
                    .child(
                        div()
                            .mt(px(12.))
                            .child(labels.translate("registryEditor.repositoryPath")),
                    )
                    .child(field().mt(px(6.)).child(edit.path.clone()))
                    .children(edit.error.map(|key| {
                        div()
                            .mt(px(6.))
                            .text_color(theme.status.error)
                            .child(labels.translate(key))
                    }))
                    .child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .justify_between()
                            .child(icons)
                            .child(actions),
                    ),
            );
        let layer = div()
            .id("registry-editor-backdrop")
            .occlude()
            .w(viewport.width)
            .h(viewport.height)
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background.overlay)
            .on_click(cx.listener(|view, _, window, cx| view.close_project_editor(window, cx)))
            .child(panel);
        Some(
            deferred(anchored().position(point(px(0.), px(0.))).child(layer))
                .with_priority(MODAL_LAYER_PRIORITY + 3)
                .into_any_element(),
        )
    }

    fn pick_project_icon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.registry_editor.as_ref().map(|e| e.name.clone()) else {
            return;
        };
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = files.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let icon = cx
                .background_spawn(async move {
                    let mut data = Vec::new();
                    std::fs::File::open(path)
                        .ok()?
                        .take(750001)
                        .read_to_end(&mut data)
                        .ok()?;
                    if data.len() > 750000 {
                        return None;
                    }
                    let mime = kanvibe_services::attachment_content::detect_image_mime_type(&data)?;
                    Some(format!(
                        "data:{mime};base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(data)
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                if let Some(edit) = &mut view.registry_editor
                    && edit.name == field
                    && !edit.busy
                {
                    if let Some(icon) = icon {
                        edit.icon = Some(icon);
                        edit.error = None;
                    } else {
                        edit.error = Some("registryEditor.badIcon");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn save_project_metadata(&mut self, cx: &mut Context<Self>) {
        let (Some(edit), Some(services)) = (&mut self.registry_editor, &self.services) else {
            return;
        };
        if edit.busy {
            return;
        }
        let name = edit.name.read(cx).text().trim().to_string();
        if name.is_empty() || name.chars().count() > 48 {
            edit.error = Some("registryEditor.saveError");
            cx.notify();
            return;
        }
        edit.busy = true;
        let field = edit.name.clone();
        let save = services.edit_project(edit.id.clone(), name, edit.icon.clone(), cx);
        cx.spawn(async move |this, cx| {
            let result = save.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(edit) = &mut view.registry_editor
                    && edit.name == field
                {
                    if matches!(result, Ok(true)) {
                        view.registry_editor = None;
                    } else {
                        edit.busy = false;
                        edit.error = Some("registryEditor.saveError");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
