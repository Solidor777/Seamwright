// SPDX-License-Identifier: GPL-3.0-only
//! Tests that the view state is stored in the project file, comes back bit for bit, and that a
//! damaged entry costs only the view state.

use glam::DVec3;
use serde_json::json;

use super::{entries_of, manifest_patched, sample_editor, section_patched, with_entry};
use crate::fixtures::geo_catalog;
use crate::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState, ViewStateError};
use crate::{LoadWarning, ReadErrorKind, native};

/// A state with the top camera active, the free camera at its default, and wireframe display.
fn sample_state() -> ViewState {
    let mut state = ViewState::new();
    state.set_active(
        ViewCamera::Top,
        CameraPose {
            eye: DVec3::new(0.0, 3000.0, 0.0),
            target: DVec3::ZERO,
            up: DVec3::new(0.0, 0.0, -1.0),
            pivot: DVec3::ZERO,
            projection: Projection::Orthographic { height: 2000.0 },
        },
    );
    state.set_display(DisplayMode::Wireframe);
    state
}

/// The sample container with the view state written, and the entry replaced by `entry`.
fn with_view_entry(entry: serde_json::Value) -> Vec<u8> {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        Some(&sample_state()),
        &geo_catalog(),
    )
    .unwrap();
    with_entry(&bytes, "view.json", &serde_json::to_vec(&entry).unwrap())
}

/// A pose entry for the free camera.
fn free_pose() -> serde_json::Value {
    json!({ "eye": [0, 1000, 2000], "target": [0, 0, 0], "up": [0, 1, 0], "pivot": [0, 0, 0],
        "projection": "perspective", "fov": std::f64::consts::FRAC_PI_4 })
}

/// The single warning of a load, which must be a discarded view state.
fn discarded(bytes: &[u8]) -> (crate::Loaded, crate::ReadError) {
    let mut loaded = native::read(bytes, &geo_catalog()).unwrap();
    assert!(loaded.view_state.is_none());
    assert_eq!(loaded.warnings.len(), 1);
    let Some(LoadWarning::ViewStateDiscarded { error }) = loaded.warnings.pop() else {
        panic!("expected a discarded view state");
    };
    (loaded, error)
}

#[test]
fn view_state_round_trips_through_the_native_format() {
    let editor = sample_editor();
    let state = sample_state();
    let bytes = native::write(editor.document(), None, Some(&state), &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.view_state, Some(state));
    assert!(loaded.warnings.is_empty());
}

#[test]
fn a_file_without_a_view_state_opens_with_none_and_no_warning() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), None, None, &geo_catalog()).unwrap();
    assert!(!entries_of(&bytes).contains_key("view.json"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&entries_of(&bytes)["manifest.json"]).unwrap();
    assert!(manifest.get("view").is_none());
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert!(loaded.view_state.is_none());
    assert!(loaded.warnings.is_empty());
}

#[test]
fn a_view_state_is_listed_in_the_manifest_by_its_entry() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        None,
        Some(&sample_state()),
        &geo_catalog(),
    )
    .unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&entries_of(&bytes)["manifest.json"]).unwrap();
    assert_eq!(manifest["view"], json!({ "entry": "view.json" }));
}

#[test]
fn a_faulty_view_state_entry_is_dropped_with_a_warning() {
    let editor = sample_editor();
    let bytes = with_view_entry(json!({ "active": "free" }));
    let (loaded, error) = discarded(&bytes);
    assert_eq!(loaded.document.content(), editor.document().content());
    assert_eq!(error.location.entry.as_deref(), Some("view.json"));
}

#[test]
fn a_view_state_whose_active_camera_has_no_pose_is_dropped_with_a_warning() {
    let bytes = with_view_entry(json!({
        "active": "top", "display": "lit", "cameras": { "free": free_pose() }
    }));
    let (_, error) = discarded(&bytes);
    assert_eq!(error.location.entry.as_deref(), Some("view.json"));
    assert_eq!(
        error.kind,
        ReadErrorKind::BadViewState(ViewStateError::MissingCamera(ViewCamera::Top))
    );
}

#[test]
fn a_side_camera_in_perspective_is_dropped_with_a_warning() {
    let bytes = with_view_entry(json!({
        "active": "free", "display": "lit",
        "cameras": { "free": free_pose(), "front": free_pose() }
    }));
    let (_, error) = discarded(&bytes);
    assert_eq!(
        error.kind,
        ReadErrorKind::BadViewState(ViewStateError::SideNotOrthographic(ViewCamera::Front))
    );
}

#[test]
fn a_view_state_with_an_unknown_display_is_dropped_with_a_warning() {
    let bytes = with_view_entry(json!({
        "active": "free", "display": "sketch", "cameras": { "free": free_pose() }
    }));
    let (_, error) = discarded(&bytes);
    assert_eq!(error.location.entry.as_deref(), Some("view.json"));
    assert_eq!(error.location.pointer.as_deref(), Some("/display"));
}

#[test]
fn a_view_entry_that_is_not_json_is_dropped_with_a_warning() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        None,
        Some(&sample_state()),
        &geo_catalog(),
    )
    .unwrap();
    let bytes = with_entry(&bytes, "view.json", b"{");
    let (_, error) = discarded(&bytes);
    assert!(matches!(error.kind, ReadErrorKind::Json { .. }));
}

#[test]
fn a_view_member_naming_another_entry_is_refused() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        None,
        Some(&sample_state()),
        &geo_catalog(),
    )
    .unwrap();
    let bytes = manifest_patched(&bytes, |manifest| {
        manifest["view"]["entry"] = "other.json".into();
    });
    let error = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert!(matches!(
        error.kind,
        ReadErrorKind::EntryNameMismatch { .. }
    ));
    assert_eq!(error.location.pointer.as_deref(), Some("/view/entry"));
}

#[test]
fn the_view_state_leaves_the_document_and_history_as_written() {
    let editor = sample_editor();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        Some(&sample_state()),
        &geo_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
    assert_eq!(loaded.history.redo_len(), editor.history().redo_len());
    let patched = section_patched(&bytes, "view.json", |view| {
        view["display"] = "sketch".into()
    });
    let (without_view, _) = discarded(&patched);
    assert_eq!(without_view.document.content(), editor.document().content());
    assert_eq!(without_view.history.undo_len(), editor.history().undo_len());
}
