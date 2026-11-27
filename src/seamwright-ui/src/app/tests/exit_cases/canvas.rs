// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the canvas commands.

use seamwright_doc::Value;

use super::{Before, Case};
use crate::canvas::{ACTUAL_ZOOM, CanvasMode, CanvasSettings};
use crate::fixtures::Shell;

/// Whether the active document's undo log and objects are as in `before`.
fn document_unchanged(shell: &Shell, before: &Before) -> bool {
    let now = Before::of(shell);
    now.undo_len == before.undo_len && now.objects == before.objects
}

/// The zoom the canvas last reported, or zero before its first frame.
fn zoom(shell: &Shell) -> f64 {
    shell
        .app()
        .canvas_status()
        .map_or(0.0, |status| status.view.zoom)
}

/// Whether the zoom changed and the document did not.
fn zoom_changed(shell: &Shell, before: &Before) -> bool {
    let was = before
        .canvas
        .as_ref()
        .map_or(0.0, |status| status.view.zoom);
    zoom(shell) != was && document_unchanged(shell, before)
}

/// Whether the settings are `expected` and the document is as in `before`.
fn settings_are(shell: &Shell, before: &Before, expected: CanvasSettings) -> bool {
    shell.app().canvas_settings() == expected && document_unchanged(shell, before)
}

/// Creates one rectangle piece and zooms to fit it, so that a zoom command has a view to move.
fn rectangle(shell: &mut Shell) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
}

/// Creates one rectangle piece and selects it, then makes the view differ from its fit.
fn selected_rectangle(shell: &mut Shell) {
    rectangle(shell);
    shell.select_all();
    shell.run_command("canvas.zoom_actual");
}

/// The rows of the canvas commands.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("canvas.zoom_in").check(zoom_changed),
        Case::new("canvas.zoom_out").check(zoom_changed),
        Case::new("canvas.zoom_fit")
            .setup(|shell, _| {
                rectangle(shell);
                shell.run_command("canvas.zoom_actual");
            })
            .check(zoom_changed),
        Case::new("canvas.zoom_selection")
            .setup(|shell, _| selected_rectangle(shell))
            .check(zoom_changed),
        Case::new("canvas.zoom_actual")
            .setup(|shell, _| rectangle(shell))
            .check(zoom_changed),
        Case::new("canvas.zoom_to")
            .values(&[("Percent", "200")])
            .check(|shell, before| {
                (zoom(shell) - 2.0 * ACTUAL_ZOOM).abs() < 1e-9 && document_unchanged(shell, before)
            }),
        Case::new("canvas.mode_pieces")
            .setup(|shell, _| shell.run_command("canvas.mode_points"))
            .check(|shell, before| {
                let mode = shell.app().canvas_status().map(|status| status.mode);
                mode == Some(CanvasMode::Pieces) && document_unchanged(shell, before)
            }),
        Case::new("canvas.mode_points").check(|shell, before| {
            let mode = shell.app().canvas_status().map(|status| status.mode);
            mode == Some(CanvasMode::Points) && document_unchanged(shell, before)
        }),
        Case::new("canvas.toggle_grid").check(|shell, before| {
            let expected = CanvasSettings {
                show_grid: !before.settings.show_grid,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_grid_auto").check(|shell, before| {
            let expected = CanvasSettings {
                grid_auto: !before.settings.grid_auto,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_rulers").check(|shell, before| {
            let expected = CanvasSettings {
                show_rulers: !before.settings.show_rulers,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_names").check(|shell, before| {
            let expected = CanvasSettings {
                show_names: !before.settings.show_names,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_lengths").check(|shell, before| {
            let expected = CanvasSettings {
                show_lengths: !before.settings.show_lengths,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_autopan").check(|shell, before| {
            let expected = CanvasSettings {
                autopan: !before.settings.autopan,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.set_piece_style")
            .values(&[("Style", "Monochrome")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    piece_style: seamwright_render::canvas::PieceStyle::Monochrome,
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
            }),
        Case::new("canvas.set_grid_spacing")
            .values(&[("Spacing", "25")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    grid_spacing: 25.0,
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
            }),
    ]
}
