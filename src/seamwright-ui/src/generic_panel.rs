// SPDX-License-Identifier: GPL-3.0-only
//! The drawing of a panel that has no view of its own: its content, item by item.

use seamwright_cmd::{PanelContent, PanelItem};
use seamwright_doc::ObjectId;

use crate::{PanelContext, Text};

/// Draws the items of `content` into `ui`, top to bottom.
///
/// A heading and a line of text show their message in the active language. A command button
/// shows the command's name, is greyed out while the command is disabled, and asks the shell to
/// run the command the way a menu does. When the pane received the focus by keyboard, the
/// first command button takes the keyboard focus.
pub(crate) fn draw_content(ui: &mut egui::Ui, cx: &mut PanelContext<'_>, content: &PanelContent) {
    for item in &content.items {
        match item {
            PanelItem::Heading(message) => {
                let registry = cx.session().registry();
                ui.heading(cx.strings().message(registry, message, cx.units()));
            }
            PanelItem::Text(message) => {
                let registry = cx.session().registry();
                ui.label(cx.strings().message(registry, message, cx.units()));
            }
            PanelItem::Properties { object } => {
                if let Some(text) = object_text(cx, *object) {
                    ui.label(text);
                }
            }
            PanelItem::CommandButton { command } => {
                let Some(name) = cx.command_name(command) else {
                    continue;
                };
                let enabled = cx.session().is_enabled(command);
                let button = ui.add_enabled(enabled, egui::Button::new(name));
                if cx.take_focus_request() {
                    button.request_focus();
                }
                if button.clicked() {
                    cx.invoke(command.clone());
                }
            }
        }
    }
}

/// The line that stands for the object `object` of the active document: the name of its kind
/// and its id. `None` when the active document has no such object.
fn object_text(cx: &PanelContext<'_>, object: ObjectId) -> Option<String> {
    let open = cx.session().active_document()?;
    let kind = open.editor().document().object(object)?.kind();
    let kind = match cx.session().registry().catalog().kind(kind) {
        Some(schema) => cx.strings().kind_label(schema),
        None => kind.to_string(),
    };
    let id = object.raw().to_string();
    let args = [("kind", kind.as_str()), ("id", id.as_str())];
    Some(cx.strings().format(Text::PanelObject, &args))
}
