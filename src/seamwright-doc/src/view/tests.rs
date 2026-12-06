// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the view-state types.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_4, PI};

use glam::DVec3;

use super::*;

/// A valid orthographic pose looking down at the origin.
fn ortho_pose() -> CameraPose {
    CameraPose {
        eye: DVec3::new(0.0, 3000.0, 0.0),
        target: DVec3::ZERO,
        up: DVec3::NEG_Z,
        pivot: DVec3::ZERO,
        projection: Projection::Orthographic { height: 2000.0 },
    }
}

#[test]
fn a_new_view_state_is_the_free_camera_lit_at_the_fixed_pose() {
    let state = ViewState::new();
    assert_eq!(state.active(), ViewCamera::Free);
    assert_eq!(state.display(), DisplayMode::Lit);
    let cameras: Vec<ViewCamera> = state.cameras().map(|(camera, _)| camera).collect();
    assert_eq!(cameras, vec![ViewCamera::Free]);
    assert_eq!(
        *state.active_pose(),
        CameraPose {
            eye: DVec3::new(0.0, 1000.0, 2000.0),
            target: DVec3::ZERO,
            up: DVec3::Y,
            pivot: DVec3::ZERO,
            projection: Projection::Perspective { fov_y: FRAC_PI_4 },
        }
    );
}

#[test]
fn set_active_keeps_the_pose_it_is_given() {
    let mut state = ViewState::new();
    let free = *state.pose(ViewCamera::Free).unwrap();
    state.set_active(ViewCamera::Top, ortho_pose());
    assert_eq!(state.active(), ViewCamera::Top);
    assert_eq!(*state.active_pose(), ortho_pose());
    assert_eq!(state.pose(ViewCamera::Free), Some(&free));
}

#[test]
fn camera_and_display_ids_round_trip() {
    for camera in ViewCamera::ALL {
        assert_eq!(ViewCamera::from_id(camera.id()), Some(camera));
    }
    for mode in DisplayMode::ALL {
        assert_eq!(DisplayMode::from_id(mode.id()), Some(mode));
    }
    assert_eq!(ViewCamera::from_id("side"), None);
    assert_eq!(DisplayMode::from_id("side"), None);
}

#[test]
fn only_free_is_not_a_side_camera() {
    for camera in ViewCamera::ALL {
        assert_eq!(camera.is_side(), camera != ViewCamera::Free);
    }
}

#[test]
fn from_parts_refuses_a_state_without_free() {
    let mut cameras = BTreeMap::new();
    cameras.insert(ViewCamera::Top, ortho_pose());
    assert_eq!(
        ViewState::from_parts(ViewCamera::Top, cameras, DisplayMode::Lit),
        Err(ViewStateError::MissingCamera(ViewCamera::Free))
    );
}

#[test]
fn from_parts_refuses_an_active_camera_without_a_pose() {
    let mut cameras = BTreeMap::new();
    cameras.insert(ViewCamera::Free, CameraPose::free_default());
    assert_eq!(
        ViewState::from_parts(ViewCamera::Top, cameras, DisplayMode::Lit),
        Err(ViewStateError::MissingCamera(ViewCamera::Top))
    );
}

#[test]
fn from_parts_refuses_a_side_camera_in_perspective() {
    let mut cameras = BTreeMap::new();
    cameras.insert(ViewCamera::Free, CameraPose::free_default());
    cameras.insert(ViewCamera::Front, CameraPose::free_default());
    assert_eq!(
        ViewState::from_parts(ViewCamera::Free, cameras, DisplayMode::Lit),
        Err(ViewStateError::SideNotOrthographic(ViewCamera::Front))
    );
}

#[test]
fn pose_check_names_each_fault() {
    let base = ortho_pose();
    let faulty = |pose: CameraPose| pose.check();
    assert_eq!(
        faulty(CameraPose {
            target: base.eye,
            ..base
        }),
        Err(PoseFault::EyeAtTarget)
    );
    assert_eq!(
        faulty(CameraPose {
            up: DVec3::ZERO,
            ..base
        }),
        Err(PoseFault::BadUp)
    );
    assert_eq!(
        faulty(CameraPose {
            up: DVec3::new(0.0, -2.0, 0.0),
            ..base
        }),
        Err(PoseFault::BadUp)
    );
    let fov = |fov_y| CameraPose {
        projection: Projection::Perspective { fov_y },
        ..base
    };
    assert_eq!(fov(0.0).check(), Err(PoseFault::BadFieldOfView));
    assert_eq!(fov(PI).check(), Err(PoseFault::BadFieldOfView));
    let height = |height| CameraPose {
        projection: Projection::Orthographic { height },
        ..base
    };
    assert_eq!(height(0.0).check(), Err(PoseFault::BadHeight));
    assert_eq!(height(-1.0).check(), Err(PoseFault::BadHeight));
    assert_eq!(
        faulty(CameraPose {
            eye: DVec3::new(f64::NAN, 3000.0, 0.0),
            ..base
        }),
        Err(PoseFault::NotFinite)
    );
    assert_eq!(CameraPose::free_default().check(), Ok(()));
}

#[test]
fn from_parts_reports_the_first_faulty_camera() {
    let base = ortho_pose();
    let mut cameras = BTreeMap::new();
    cameras.insert(ViewCamera::Free, CameraPose::free_default());
    cameras.insert(
        ViewCamera::Top,
        CameraPose {
            projection: Projection::Orthographic { height: 0.0 },
            ..base
        },
    );
    cameras.insert(
        ViewCamera::Left,
        CameraPose {
            target: base.eye,
            ..base
        },
    );
    assert_eq!(
        ViewState::from_parts(ViewCamera::Free, cameras, DisplayMode::Lit),
        Err(ViewStateError::Pose {
            camera: ViewCamera::Top,
            fault: PoseFault::BadHeight
        })
    );
}
