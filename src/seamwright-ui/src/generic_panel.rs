// SPDX-License-Identifier: GPL-3.0-only
//! The drawing of a panel that has no view of its own: its content, item by item.

use seamwright_cmd::{PanelContent, PanelItem};

use crate::PanelContext;
use crate::properties::object_fields;

/// Draws the items of `content` into `ui`, top to bottom.
///
/// A heading and a line of text show their message in the active language. A command button
/// shows the command's name, is greyed out while the command is disabled, and asks the shell to
/// run the command the way a menu does. When the pane received the focus by keyboard, the
/// first command button or properties item takes the keyboard focus, and the items after it do
/// not. A properties item consumes the request even when it has no editable field to focus. It
/// shows the editable parameters of its object.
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
            PanelItem::Properties { object } => object_fields(ui, cx, &[*object]),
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
