// SPDX-License-Identifier: GPL-3.0-only
//! The document area: the pane in the middle of the window that stands for the active document.

use crate::{PanelContext, PanelView};

/// The view of the document panel. It takes its whole pane and draws nothing.
pub(crate) struct DocumentAreaView;

impl PanelView for DocumentAreaView {
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut PanelContext<'_>) {
        ui.allocate_space(ui.available_size());
    }
}
