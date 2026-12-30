// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the canvas commands.

use glam::dvec2;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::pattern::measure::DistanceMode;
use seamwright_doc::{ObjectId, Value};

use super::{Before, Case};
use crate::canvas::{ACTUAL_ZOOM, CanvasMode, CanvasSettings};
use crate::fixtures::{Shell, piece_bounds};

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

/// Creates two squares apart, zooms to fit them, switches to walk mode and sets up a walk from
/// the corner of one to the corner of the other.
fn walk_setup(shell: &mut Shell) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let far = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(200.0, 0.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    shell.run_command("canvas.zoom_fit");
    shell.run_command("canvas.mode_walk");
    shell.canvas_click(dvec2(0.0, 0.0));
    shell.canvas_click(dvec2(200.0, 0.0));
}

/// The walk pose the canvas last reported.
fn pose(shell: &Shell) -> Option<seamwright_doc::pattern::measure::WalkPose> {
    shell.app().canvas_status().and_then(|status| status.walk)
}

/// Whether the walking point moved `distance` millimetres from where it was before and the
/// document did not change.
fn walked(shell: &Shell, before: &Before, distance: f64) -> bool {
    let was = before
        .canvas
        .as_ref()
        .and_then(|status| status.walk.clone());
    match (pose(shell), was) {
        (Some(now), Some(was)) => {
            (now.fixed_point.distance(was.fixed_point) - distance.abs()).abs() < 1e-6
                && document_unchanged(shell, before)
        }
        _ => false,
    }
}

/// Whether the walk's transform changed with the reverse or mirror flip, and the document did
/// not. `reverse` and `mirror` name the flip that ran.
fn walk_flag(shell: &Shell, before: &Before, reverse: bool, mirror: bool) -> bool {
    let was = before
        .canvas
        .as_ref()
        .and_then(|status| status.walk.clone());
    match (pose(shell), was) {
        (Some(now), Some(was)) => {
            (reverse || mirror)
                && now.transform != was.transform
                && document_unchanged(shell, before)
        }
        _ => false,
    }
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

/// Creates one rectangle piece, so that a zoom command has a piece to frame.
fn rectangle(shell: &mut Shell) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
}

/// Whether the only piece moved by `offset` millimetres from the origin in one undo step.
fn nudged(shell: &Shell, before: &Before, offset: glam::DVec2) -> bool {
    let piece = piece_ids(shell)[0];
    piece_bounds(shell, piece).min.abs_diff_eq(offset, 1e-9)
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The ids of the pieces of the active document, in id order.
fn piece_ids(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    geometry.pieces().iter().map(|piece| piece.id).collect()
}

/// Creates two rectangle pieces side by side, zooms to fit them and selects the piece at
/// `index`.
fn two_pieces_one_selected(shell: &mut Shell, index: usize) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let far = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(200.0, 0.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    shell.run_command("canvas.zoom_fit");
    let chosen = piece_ids(shell)[index];
    let session = shell.app_mut().session_mut();
    let handle = session.active().unwrap();
    session.set_selection(handle, Selection::from_ids([chosen]));
    shell.step();
}

/// Whether the piece at `index` is the only selected object and the document is as in `before`.
fn only_piece_selected(shell: &Shell, before: &Before, index: usize) -> bool {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids() == [piece_ids(shell)[index]] && document_unchanged(shell, before)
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
        Case::new("canvas.zoom_actual")
            .setup(|shell, _| rectangle(shell))
            .check(zoom_changed),
        Case::new("canvas.zoom_to")
            .values(&[("Percent", "200")])
            .check(|shell, before| {
                (zoom(shell) - 2.0 * ACTUAL_ZOOM).abs() < 1e-9 && document_unchanged(shell, before)
            }),
        Case::new("canvas.select_next")
            .setup(|shell, _| two_pieces_one_selected(shell, 0))
            .check(|shell, before| only_piece_selected(shell, before, 1)),
        Case::new("canvas.select_previous")
            .setup(|shell, _| two_pieces_one_selected(shell, 1))
            .check(|shell, before| only_piece_selected(shell, before, 0)),
        Case::new("canvas.clear_selection")
            .setup(|shell, _| two_pieces_one_selected(shell, 0))
            .check(|shell, before| {
                let open = shell.app().session().active_document().unwrap();
                open.selection().is_empty() && document_unchanged(shell, before)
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
        Case::new("canvas.mode_curvature").check(|shell, before| {
            let mode = shell.app().canvas_status().map(|status| status.mode);
            mode == Some(CanvasMode::Curvature) && document_unchanged(shell, before)
        }),
        Case::new("canvas.mode_measure").check(|shell, before| {
            let mode = shell.app().canvas_status().map(|status| status.mode);
            mode == Some(CanvasMode::Measure) && document_unchanged(shell, before)
        }),
        Case::new("canvas.mode_walk").check(|shell, before| {
            let mode = shell.app().canvas_status().map(|status| status.mode);
            mode == Some(CanvasMode::Walk) && document_unchanged(shell, before)
        }),
        Case::new("canvas.walk_forward")
            .setup(|shell, _| walk_setup(shell))
            .check(|shell, before| walked(shell, before, 1.0)),
        Case::new("canvas.walk_back")
            .setup(|shell, _| walk_setup(shell))
            .check(|shell, before| walked(shell, before, -1.0)),
        Case::new("canvas.walk_reverse")
            .setup(|shell, _| walk_setup(shell))
            .check(|shell, before| walk_flag(shell, before, true, false)),
        Case::new("canvas.walk_mirror")
            .setup(|shell, _| walk_setup(shell))
            .check(|shell, before| walk_flag(shell, before, false, true)),
        Case::new("canvas.set_distance_display")
            .values(&[("Mode", "From centre")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    distance_display: Some(DistanceMode::ToCentre),
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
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
        Case::new("canvas.toggle_guides").check(|shell, before| {
            let expected = CanvasSettings {
                show_guides: !before.settings.show_guides,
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
        Case::new("canvas.toggle_seams").check(|shell, before| {
            let expected = CanvasSettings {
                show_seams: !before.settings.show_seams,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_check_seams").check(|shell, before| {
            let expected = CanvasSettings {
                check_seams: !before.settings.check_seams,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.set_seam_difference")
            .values(&[("Difference", "5")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    seam_difference_mm: 5.0,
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
        Case::new("canvas.toggle_lasso").check(|shell, before| {
            let expected = CanvasSettings {
                lasso: !before.settings.lasso,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_snap").check(|shell, before| {
            let expected = CanvasSettings {
                snap_geometry: !before.settings.snap_geometry,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_grid_snap").check(|shell, before| {
            let expected = CanvasSettings {
                snap_grid: !before.settings.snap_grid,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_smart_guides").check(|shell, before| {
            let expected = CanvasSettings {
                smart_guides: !before.settings.smart_guides,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_guide_snap").check(|shell, before| {
            let expected = CanvasSettings {
                snap_guides: !before.settings.snap_guides,
                ..before.settings.clone()
            };
            settings_are(shell, before, expected)
        }),
        Case::new("canvas.toggle_reference_outline").check(|shell, before| {
            let expected = CanvasSettings {
                show_reference_outline: !before.settings.show_reference_outline,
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
        Case::new("canvas.nudge_left")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(-1.0, 0.0))),
        Case::new("canvas.nudge_right")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(1.0, 0.0))),
        Case::new("canvas.nudge_up")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(0.0, 1.0))),
        Case::new("canvas.nudge_down")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(0.0, -1.0))),
        Case::new("canvas.nudge_left_large")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(-10.0, 0.0))),
        Case::new("canvas.nudge_right_large")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(10.0, 0.0))),
        Case::new("canvas.nudge_up_large")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(0.0, 10.0))),
        Case::new("canvas.nudge_down_large")
            .setup(|shell, _| rectangle(shell))
            .check(|shell, before| nudged(shell, before, dvec2(0.0, -10.0))),
        Case::new("canvas.set_nudge_steps")
            .values(&[("Step", "2"), ("Large step", "20")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    nudge_step: 2.0,
                    nudge_large_step: 20.0,
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
            }),
        Case::new("canvas.set_snap_step")
            .values(&[("Snap step", "1/4")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    snap_step: 0.25,
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
            }),
        Case::new("canvas.set_grid_spacing")
            .values(&[("Spacing", "40")])
            .check(|shell, before| {
                let expected = CanvasSettings {
                    grid_spacing: 40.0,
                    ..before.settings.clone()
                };
                settings_are(shell, before, expected)
            }),
    ]
}
