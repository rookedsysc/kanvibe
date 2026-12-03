use std::io::Read;

use super::{BoardView, header::qa_button_layer, text_field::BoardTextField};
use crate::theme::ThemeTokens;
use base64::Engine;
use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, StatefulInteractiveElement, Styled, Window, div, px,
};
use kanvibe_domain::{i18n::Translator, project::Project};

pub(super) struct ProjectEditor {
    id: String,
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
            .on_click(cx.listener(move |view, _, _, cx| {
                if view.registry_editor.as_ref().is_some_and(|e| e.busy) {
                    return;
                }
                let name = cx.new(|cx| {
                    let mut field = BoardTextField::new("", colors, cx);
                    field.set_text(project.name.clone(), cx);
                    field
                });
                view.registry_editor = Some(ProjectEditor {
                    id: project.id.clone(),
                    name,
                    icon: None,
                    busy: false,
                    error: None,
                });
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn project_edit_form(
        &self,
        theme: &ThemeTokens,
        labels: &Translator,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let edit = self.registry_editor.as_ref().filter(|edit| edit.id == id)?;
        let mut controls = div().flex().gap(px(8.));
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
                .px(px(6.))
                .py(px(4.))
                .child(label.clone())
                .child(qa_button_layer(&label, &label));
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
                                    }
                                }
                                "cancel" => view.registry_editor = None,
                                _ => view.save_project_metadata(cx),
                            }
                            cx.notify();
                        }));
            }
            controls = controls.child(button);
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .h(px(32.))
                        .border_1()
                        .border_color(theme.border.default)
                        .child(edit.name.clone()),
                )
                .child(controls)
                .children(edit.error.map(|key| labels.translate(key)))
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
