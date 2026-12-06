// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test row of the view command.

use glam::dvec2;
use seamwright_doc::Value;

use super::{Before, Case};
use crate::fixtures::Shell;

/// Creates a piece, makes the zoom differ from its fit and clicks the piece, so that the canvas
/// is the pane that has the panel focus.
fn focused_canvas(shell: &mut Shell) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command("canvas.zoom_actual");
    shell.canvas_click(dvec2(50.0, 25.0));
}

/// Whether the canvas zoom differs from the one in `before`.
fn zoom_changed(shell: &Shell, before: &Before) -> bool {
    let now = shell.app().canvas_status().map(|status| status.view.zoom);
    now.is_some() && now != before.canvas.as_ref().map(|status| status.view.zoom)
}

/// The rows of the view commands.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("view.focus")
            .setup(|shell, _| focused_canvas(shell))
            .check(zoom_changed),
    ]
}
