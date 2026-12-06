// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view through the active camera: what it draws, what a click picks and what a
//! view-state effect does to the document.

use std::sync::Arc;

use glam::dvec3;
use seamwright_cmd::PanelId;
use seamwright_doc::view::{DisplayMode, ViewCamera, ViewState};

use super::picking::{add, selected, shell_with_view};
use crate::fixtures::{Shell, undo_len};
use crate::view3d::{CMD_PROJECTION_ORTHOGRAPHIC, camera_command};
use crate::{PanelContext, PanelView, UiMod, UiRegistrar, UiRegistryError};

/// Choosing the Top camera of an empty scene puts the world origin at the middle of the view.
#[test]
fn the_view_draws_through_the_active_camera() {
    let mut shell = shell_with_view();
    shell.run_command(camera_command(ViewCamera::Top));
    let rect = shell.app().view3d_rect().expect("the view drew a frame");
    let at = shell.view3d_point(glam::DVec3::ZERO);
    let centre = rect.center();
    assert!(
        (at.x - centre.x).abs() < 0.5,
        "x is {} not {}",
        at.x,
        centre.x
    );
    assert!(
        (at.y - centre.y).abs() < 0.5,
        "y is {} not {}",
        at.y,
        centre.y
    );
}

/// From above, a click on the top face of a cube selects the cube.
#[test]
fn clicking_a_primitive_from_the_top_camera_selects_it() {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", glam::DVec3::ZERO, None);
    shell.select(&[]);
    shell.run_command(camera_command(ViewCamera::Top));
    let at = shell.view3d_point(dvec3(0.0, 200.0, 0.0));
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
