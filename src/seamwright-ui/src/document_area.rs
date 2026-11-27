// SPDX-License-Identifier: GPL-3.0-only
//! The document area: the pane in the middle of the window that stands for the active document.

use seamwright_cmd::CommandId;
use seamwright_cmd::builtin::{CMD_NEW, CMD_OPEN};

use crate::shell_mod::CMD_COMMAND_PALETTE;
use crate::{PanelContext, PanelView, Text};

/// The commands the context menu of the document area offers, top to bottom.
const CONTEXT_COMMANDS: [&str; 3] = [CMD_NEW, CMD_OPEN, CMD_COMMAND_PALETTE];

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
    area.context_menu(|ui| {
        extra(ui, cx);
        for id in CONTEXT_COMMANDS {
            let id = CommandId::parse(id).expect("the built-in command ids are qualified names");
            cx.command_menu_item(ui, &id);
        }
    });
}
