// SPDX-License-Identifier: GPL-3.0-only
//! The document area: the pane in the middle of the window that stands for the active document.

use seamwright_cmd::CommandId;
use seamwright_cmd::builtin::pattern::{CMD_COPY, CMD_LOCK_SELECTION, CMD_PASTE};
use seamwright_cmd::builtin::{CMD_DELETE, CMD_NEW, CMD_OPEN};

use crate::shell_mod::CMD_COMMAND_PALETTE;
use crate::{PanelContext, PanelView, Text};

/// The commands the context menu of the document area offers, top to bottom.
const CONTEXT_COMMANDS: [&str; 3] = [CMD_NEW, CMD_OPEN, CMD_COMMAND_PALETTE];

/// The commands of a right-clicked unlocked object's menu, top to bottom.
pub(crate) const SELECTION_COMMANDS: [&str; 4] =
    [CMD_COPY, CMD_PASTE, CMD_DELETE, CMD_LOCK_SELECTION];

/// The view of the document panel. It takes its whole pane and draws nothing; a secondary click
/// on it opens a menu of the commands in `CONTEXT_COMMANDS`.
pub(crate) struct DocumentAreaView;

impl PanelView for DocumentAreaView {
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        let name = cx.strings().text(Text::DocumentArea).to_owned();
        let size = ui.available_size();
        let area = ui.allocate_response(size, egui::Sense::click());
        let area = area.accessible_name(name);
        show_context_menu(&area, cx);
    }
}

/// Draws one entry per command of `SELECTION_COMMANDS` through `PanelContext::command_menu_item`.
pub(crate) fn selection_entries(ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
    for id in SELECTION_COMMANDS {
        let id = CommandId::parse(id).expect("the built-in command ids are qualified names");
        cx.command_menu_item(ui, &id);
    }
}

/// Draws the entry of `pattern.paste` through `PanelContext::command_menu_item`.
pub(crate) fn paste_entry(ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
    let id = CommandId::parse(CMD_PASTE).expect("the built-in command ids are qualified names");
    cx.command_menu_item(ui, &id);
}

/// Opens the context menu of the document area on a secondary click of `area`.
pub(crate) fn show_context_menu(area: &egui::Response, cx: &mut PanelContext<'_>) {
    show_context_menu_with(area, cx, |_, _| {});
}

/// Opens the context menu of the document area on a secondary click of `area`, with the entries
/// that `extra` adds above the commands of `CONTEXT_COMMANDS`.
pub(crate) fn show_context_menu_with(
    area: &egui::Response,
    cx: &mut PanelContext<'_>,
    extra: impl FnOnce(&mut egui::Ui, &mut PanelContext<'_>),
) {
    let open = if area.secondary_clicked() {
        Some(true)
    } else if area.clicked() {
        Some(false)
    } else {
        None
    };
    show_context_menu_opened(area, open, cx, extra);
}

/// Shows the context menu of `area` at the pointer, with the entries of `extra` above the
/// commands of `CONTEXT_COMMANDS`: `open` is `Some(true)` to open it, `Some(false)` to close it,
/// `None` to leave it as it is.
pub(crate) fn show_context_menu_opened(
    area: &egui::Response,
    open: Option<bool>,
    cx: &mut PanelContext<'_>,
    extra: impl FnOnce(&mut egui::Ui, &mut PanelContext<'_>),
) {
    egui::Popup::menu(area)
        .open_memory(open.map(egui::SetOpenCommand::Bool))
        .at_pointer_fixed()
        .show(|ui| {
            extra(ui, cx);
            for id in CONTEXT_COMMANDS {
                let id =
                    CommandId::parse(id).expect("the built-in command ids are qualified names");
                cx.command_menu_item(ui, &id);
            }
        });
}
