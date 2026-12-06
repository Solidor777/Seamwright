// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view through the active camera: what a click picks, where the gizmo is hit and
//! what a view-state effect does to the document.

use std::sync::Arc;

use glam::{DVec3, dvec3};
use seamwright_cmd::PanelId;
use seamwright_doc::view::{DisplayMode, ViewCamera, ViewState};

use super::picking::{add, selected, shell_with_view};
use crate::fixtures::{Shell, centre_and_unit, triple, undo_len};
use crate::view3d::{CMD_PROJECTION_ORTHOGRAPHIC, CMD_TRANSFORM_TOOL, camera_command};
use crate::{PanelContext, PanelView, UiMod, UiRegistrar, UiRegistryError};

/// Under the Top camera a cone away from the origin is dragged along X by its gizmo's arrow, aimed
/// at where the Top camera shows the arrow. The fixed camera shows that spot elsewhere, so the drag
/// moves the cone only when the view hits and drags the gizmo through the active camera.
#[test]
fn the_gizmo_is_hit_and_dragged_through_the_active_camera() {
    let mut shell = shell_with_view();
    let cone = add(&mut shell, "cone", dvec3(300.0, 0.0, 200.0), None);
    shell.run_command(CMD_TRANSFORM_TOOL);
    shell.run_command(camera_command(ViewCamera::Top));
    let (centre, unit) = centre_and_unit(&shell, cone);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + 100.0));
    shell.drag_view3d(from, to, false, 5);
    let moved = triple(&shell, cone, "position");
    assert!(
        (moved - dvec3(400.0, 0.0, 200.0)).length() < 0.5,
        "the cone is at {moved}"
    );
}

/// From above, a click on the top face of a cube away from the view centre selects the cube. The
/// fixed camera's ray through that spot misses the cube.
#[test]
fn clicking_a_primitive_from_the_top_camera_selects_it() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", dvec3(400.0, 0.0, 300.0), None);
    shell.select(&[]);
    shell.run_command(camera_command(ViewCamera::Top));
    let at = shell.view3d_point(dvec3(400.0, 200.0, 300.0));
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cube]);
}

/// With the free camera orthographic, a click on the front face of a cube selects the cube.
#[test]
fn clicking_a_primitive_under_an_orthographic_free_camera_selects_it() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", glam::DVec3::ZERO, None);
    shell.select(&[]);
    shell.run_command(CMD_PROJECTION_ORTHOGRAPHIC);
    let at = shell.view3d_point(dvec3(0.0, 100.0, 100.0));
    shell.click_view3d(at, false);
    assert_eq!(selected(&shell), vec![cube]);
}

/// A view that asks, in its first frame, for a wireframe view state.
struct Asker {
    /// Whether the request is still to be made.
    pending: bool,
}

impl PanelView for Asker {
    fn ui(&mut self, _ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        if std::mem::take(&mut self.pending) {
            let mut state = ViewState::new();
            state.set_display(DisplayMode::Wireframe);
            cx.set_view_state(state);
        }
    }
}

/// The interface mod that gives the notes panel of the pad mod an `Asker` view.
struct AskerUi;

impl UiMod for AskerUi {
    fn namespace(&self) -> &str {
        "pad"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        let make = || -> Box<dyn PanelView> { Box::new(Asker { pending: true }) };
        registrar.panel_view(&PanelId::parse("pad.notes").unwrap(), Arc::new(make))
    }
}

/// A view-state request replaces the document's view state and leaves the document unmodified
/// with no undo step.
#[test]
fn a_set_view_state_effect_leaves_the_document_unmodified() {
    let mut shell = Shell::start_owned(|config| config.with_ui_mod(Box::new(AskerUi)));
    let steps = undo_len(&shell);
    shell.click("Notes");
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.view_state().display(), DisplayMode::Wireframe);
    assert!(!open.editor().is_modified());
    assert_eq!(undo_len(&shell), steps);
}
