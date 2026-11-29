// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the canvas settings file body.

use serde_json::{Map, Value as Json};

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
    assert_eq!(
        settings,
        CanvasSettings {
            show_grid: false,
            ..CanvasSettings::default()
        }
    );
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
        };
        assert_eq!(CanvasSettings::from_json(&settings.to_json()), Ok(settings));
    }
}
