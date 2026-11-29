// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the canvas settings file body.

use serde_json::{Map, Value as Json};

use seamwright_doc::pattern::measure::DistanceMode;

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
    assert_eq!(settings.grid_spacing, 25.0);
    assert_eq!(
        settings,
        CanvasSettings {
            show_grid: false,
            ..CanvasSettings::default()
        }
    );
}

/// A fresh settings value has a grid spacing of 25 mm, and a file that holds a spacing keeps it.
#[test]
fn the_default_grid_spacing_is_25_mm_and_a_saved_spacing_is_kept() {
    assert_eq!(CanvasSettings::default().grid_spacing, 25.0);
    let body = object(r#"{"format": "seamwright-canvas", "version": 1, "grid_spacing": 10.0}"#);
    assert_eq!(CanvasSettings::from_json(&body).unwrap().grid_spacing, 10.0);
}

/// Every field survives a write and a read, for every piece style.
#[test]
fn settings_round_trip_through_json() {
    for style in PIECE_STYLES {
        let settings = CanvasSettings {
            grid_spacing: 25.5,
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
