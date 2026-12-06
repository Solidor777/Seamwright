// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pattern canvas's top bar: grid snap and the snap step.

use glam::DVec2;
use seamwright_cmd::PanelId;
use seamwright_render::view3d::{GizmoAxes, PivotMode};

use super::assert_close;
use crate::BarGroup;
use crate::canvas::{CanvasRequest, CanvasSettings, CanvasShared, PANEL_CANVAS};
use crate::fixtures::Shell;

/// The label of the grid snap toggle.
const GRID_SNAP: &str = "Snap to Grid";

/// The label of the snap step field.
const SNAP_STEP: &str = "Snap Step…";

/// A check that the settings show the effect of one request.
type Shows = fn(&CanvasSettings) -> bool;

/// The bar holds grid snap and the snap step, above the canvas, and nothing in its start group.
#[test]
fn the_canvas_bar_holds_grid_snap_and_the_snap_step() {
    let shell = Shell::start();
    let canvas_origin = shell.canvas_screen_of(DVec2::ZERO);
    for label in [GRID_SNAP, SNAP_STEP] {
        assert!(shell.has(label), "{label}");
        assert!(shell.rect_of(label).max.y <= canvas_origin.y, "{label}");
    }
    let panel = PanelId::parse(PANEL_CANVAS).unwrap();
    let registry = shell.app().ui_registry();
    assert!(registry.bar_items(&panel, BarGroup::Start).is_empty());
    assert_eq!(registry.bar_items(&panel, BarGroup::End).len(), 2);
}

/// Clicking the toggle flips grid snapping, and the toggle follows a change made elsewhere.
#[test]
fn the_grid_snap_toggle_follows_and_changes_the_setting() {
    let mut shell = Shell::start();
    assert!(!shell.app().canvas_settings().snap_grid);
    assert!(!shell.is_selected(GRID_SNAP));
    shell.click(GRID_SNAP);
    assert!(shell.app().canvas_settings().snap_grid);
    assert!(shell.is_selected(GRID_SNAP));
    shell.run_command("canvas.toggle_grid_snap");
    assert!(!shell.app().canvas_settings().snap_grid);
    assert!(!shell.is_selected(GRID_SNAP));
}

/// The field shows the snap step and a typed value sets it.
#[test]
fn the_snap_step_field_shows_and_sets_the_step() {
    let mut shell = Shell::start();
    assert_eq!(shell.field_number(SNAP_STEP), Some(25.0));
    shell.enter_value(SNAP_STEP, "40");
    assert_close(shell.app().canvas_settings().snap_step, 40.0, 0.0);
}

/// Each of the eight view setting requests changes the settings at once and marks them changed.
#[test]
fn view_setting_requests_change_the_settings_at_once() {
    let requests: [(CanvasRequest, Shows); 8] = [
        (CanvasRequest::SetPivotMode(PivotMode::Smart), |s| {
            s.pivot_mode == PivotMode::Smart
        }),
        (CanvasRequest::SetGizmoAxes(GizmoAxes::Relative), |s| {
            s.gizmo_axes == GizmoAxes::Relative
        }),
        (CanvasRequest::ToggleMoveSnap, |s| s.move_snap),
        (CanvasRequest::ToggleTurnSnap, |s| s.turn_snap),
        (CanvasRequest::ToggleScaleSnap, |s| s.scale_snap),
        (CanvasRequest::SetMoveStep(5.0), |s| s.move_step == 5.0),
        (CanvasRequest::SetTurnStep(0.5), |s| s.turn_step == 0.5),
        (CanvasRequest::SetScaleStep(2.5), |s| s.scale_step == 2.5),
    ];
    for (request, shows) in requests {
        let shared = CanvasShared::default();
        shared.post(request.clone());
        assert!(shows(&shared.settings()), "{request:?}");
        assert!(shared.take_changed_settings().is_some(), "{request:?}");
        assert!(!shared.has_requests(), "{request:?}");
    }
}
