// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the canvas settings file body.

use serde_json::{Map, Value as Json};

use seamwright_doc::pattern::measure::DistanceMode;

use seamwright_render::view3d::{GizmoAxes, PivotMode};

use super::{CanvasSettings, PIECE_STYLES};

/// The object that the JSON text `text` holds.
fn object(text: &str) -> Map<String, Json> {
    match serde_json::from_str(text) {
        Ok(Json::Object(body)) => body,
        other => panic!("not an object: {other:?}"),
    }
}

/// A file that names only one field reads with the defaults for the rest.
#[test]
fn missing_fields_take_their_defaults() {
    let body = object(r#"{"format": "seamwright-canvas", "version": 1, "show_grid": false}"#);
    let settings = CanvasSettings::from_json(&body).unwrap();
    assert!(!settings.show_grid);
    assert_eq!(settings.grid_spacing, 10.0);
    assert_eq!(settings.snap_step, 25.0);
    assert_eq!(
        settings,
        CanvasSettings {
            show_grid: false,
            ..CanvasSettings::default()
        }
    );
}

/// A fresh settings value has a grid size of 10 mm, and a file that holds a spacing keeps it as
/// the grid size.
#[test]
fn the_default_grid_size_is_10_mm_and_a_saved_spacing_is_kept() {
    assert_eq!(CanvasSettings::default().grid_spacing, 10.0);
    let body = object(r#"{"format": "seamwright-canvas", "version": 1, "grid_spacing": 25.0}"#);
    let settings = CanvasSettings::from_json(&body).unwrap();
    assert_eq!(settings.grid_spacing, 25.0);
    assert_eq!(settings.snap_step, 25.0);
}

/// A fresh settings value has a snap step of 25 mm, a file without one reads that default, and a
/// file that holds one keeps it apart from the grid size.
#[test]
fn the_snap_step_defaults_to_25_mm_and_is_saved_apart_from_the_grid_size() {
    assert_eq!(CanvasSettings::default().snap_step, 25.0);
    let without = object(r#"{"format": "seamwright-canvas", "version": 1, "grid_spacing": 40.0}"#);
    assert_eq!(CanvasSettings::from_json(&without).unwrap().snap_step, 25.0);
    let with = object(r#"{"format": "seamwright-canvas", "version": 1, "snap_step": 6.35}"#);
    let settings = CanvasSettings::from_json(&with).unwrap();
    assert_eq!(settings.snap_step, 6.35);
    assert_eq!(settings.grid_spacing, 10.0);
}

/// A snap step that is not a positive number is refused with the field's name.
#[test]
fn a_bad_snap_step_is_refused_with_the_fields_name() {
    for bad in ["0", "-5", "\"wide\""] {
        let text = format!(r#"{{"snap_step": {bad}}}"#);
        let error = CanvasSettings::from_json(&object(&text)).unwrap_err();
        assert!(error.contains("snap_step"), "{error}");
    }
}

/// Every field survives a write and a read, for every piece style.
#[test]
fn settings_round_trip_through_json() {
    for style in PIECE_STYLES {
        let settings = CanvasSettings {
            grid_spacing: 25.5,
            snap_step: 0.25,
            grid_auto: false,
            show_grid: false,
            show_rulers: false,
            show_guides: false,
            show_names: false,
            show_lengths: true,
            show_reference_outline: false,
            piece_style: style,
            autopan: false,
            lasso: true,
            nudge_step: 0.5,
            nudge_large_step: 25.0,
            snap_geometry: false,
            snap_grid: true,
            smart_guides: false,
            snap_guides: false,
            distance_display: Some(DistanceMode::ToOutline),
            show_seams: false,
            check_seams: true,
            seam_difference_mm: 1.5,
            ..CanvasSettings::default()
        };
        assert_eq!(CanvasSettings::from_json(&settings.to_json()), Ok(settings));
    }
}

/// Each internal distance display survives a write and a read, and a name outside the three is
/// refused with the field's name.
#[test]
fn the_distance_display_round_trips_and_refuses_unknown_names() {
    for mode in [
        None,
        Some(DistanceMode::ToOutline),
        Some(DistanceMode::ToCentre),
    ] {
        let settings = CanvasSettings {
            distance_display: mode,
            ..CanvasSettings::default()
        };
        assert_eq!(CanvasSettings::from_json(&settings.to_json()), Ok(settings));
    }
    let body = object(r#"{"distance_display": "inside"}"#);
    let refused = CanvasSettings::from_json(&body).unwrap_err();
    assert!(refused.contains("distance_display"), "{refused}");
}

/// Seams show unchecked with a 3 mm difference until a file says otherwise, the check measures
/// with the difference only while it is on, and a difference that is not a positive number is
/// refused with the field's name.
#[test]
fn the_seam_settings_have_defaults_and_refuse_a_bad_difference() {
    let settings = CanvasSettings::from_json(&object("{}")).unwrap();
    assert!(settings.show_seams && !settings.check_seams);
    assert_eq!(settings.seam_difference_mm, 3.0);
    assert_eq!(settings.seam_check_mm(), None);
    let checked = CanvasSettings {
        check_seams: true,
        ..settings
    };
    assert_eq!(checked.seam_check_mm(), Some(3.0));
    let body = object(r#"{"seam_difference_mm": 0}"#);
    let refused = CanvasSettings::from_json(&body).unwrap_err();
    assert!(refused.contains("seam_difference_mm"), "{refused}");
}

/// A fresh settings value has the 3D view defaults.
#[test]
fn new_settings_have_the_view_defaults() {
    let settings = CanvasSettings::default();
    assert_eq!(settings.pivot_mode, PivotMode::Origin);
    assert_eq!(settings.gizmo_axes, GizmoAxes::World);
    assert!(!settings.move_snap && !settings.turn_snap && !settings.scale_snap);
    assert_eq!(settings.move_step, 10.0);
    assert_eq!(settings.turn_step, std::f64::consts::PI / 12.0);
    assert_eq!(settings.scale_step, 10.0);
}

/// Every 3D view field survives a write and a read.
#[test]
fn view_settings_round_trip_through_json() {
    for (pivot_mode, gizmo_axes) in [
        (PivotMode::Origin, GizmoAxes::World),
        (PivotMode::Selection, GizmoAxes::Relative),
        (PivotMode::Smart, GizmoAxes::World),
    ] {
        let settings = CanvasSettings {
            pivot_mode,
            gizmo_axes,
            move_snap: true,
            move_step: 2.5,
            turn_snap: true,
            turn_step: 0.125,
            scale_snap: true,
            scale_step: 5.0,
            ..CanvasSettings::default()
        };
        assert_eq!(CanvasSettings::from_json(&settings.to_json()), Ok(settings));
    }
}

/// A file with none of the 3D view fields reads their defaults.
#[test]
fn absent_view_settings_take_their_defaults() {
    let body = object(r#"{"format": "seamwright-canvas", "version": 1, "show_grid": false}"#);
    let settings = CanvasSettings::from_json(&body).unwrap();
    let defaults = CanvasSettings::default();
    assert_eq!(settings.pivot_mode, defaults.pivot_mode);
    assert_eq!(settings.gizmo_axes, defaults.gizmo_axes);
    assert_eq!(settings.move_step, defaults.move_step);
    assert_eq!(settings.turn_step, defaults.turn_step);
    assert_eq!(settings.scale_step, defaults.scale_step);
}

/// A 3D view field with a value it does not allow reads its default, and the other fields keep
/// what the file holds.
#[test]
fn bad_view_settings_take_their_defaults() {
    let body = object(
        r#"{"pivot_mode": "corner", "gizmo_axes": 3, "move_step": -1, "turn_step": 0,
            "scale_step": "ten", "move_snap": "yes", "turn_snap": true, "show_grid": false}"#,
    );
    let settings = CanvasSettings::from_json(&body).unwrap();
    assert_eq!(
        settings,
        CanvasSettings {
            turn_snap: true,
            show_grid: false,
            ..CanvasSettings::default()
        }
    );
}
