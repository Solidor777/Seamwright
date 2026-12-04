// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the unit overrides: storage, units and the JSON form.

use serde_json::json;

use super::*;
use crate::AngleUnit;

/// Overrides of two scopes and three properties.
fn sample() -> UnitOverrides {
    let mut overrides = UnitOverrides::default();
    overrides.set(
        "shell.properties",
        "scene.shape",
        Some(LengthUnit::Centimetre),
    );
    overrides.set("shell.properties", "scene.position", Some(LengthUnit::Inch));
    overrides.set(
        "prompt.seamwright.pad",
        "seamwright.options",
        Some(LengthUnit::Millimetre),
    );
    overrides
}

/// What is stored comes back from `to_json`, and removing an override leaves none behind.
#[test]
fn overrides_round_trip_through_json() {
    let overrides = sample();
    let json = overrides.to_json();
    assert_eq!(
        json,
        json!({
            "shell.properties": {"scene.position": "in", "scene.shape": "cm"},
            "prompt.seamwright.pad": {"seamwright.options": "mm"},
        })
    );
    assert_eq!(UnitOverrides::from_json(&json), Ok(overrides.clone()));
    let mut removed = overrides;
    removed.set("shell.properties", "scene.shape", None);
    removed.set("shell.properties", "scene.position", None);
    assert_eq!(removed.get("shell.properties", "scene.shape"), None);
    assert_eq!(removed.to_json().as_object().unwrap().len(), 1);
    removed.set("prompt.seamwright.pad", "seamwright.options", None);
    assert_eq!(removed, UnitOverrides::default());
}

/// JSON that is not an object of objects of unit ids is refused.
#[test]
fn malformed_override_json_is_refused() {
    for bad in [
        json!([]),
        json!("cm"),
        json!({"scope": "cm"}),
        json!({"scope": {"property": "furlong"}}),
        json!({"scope": {"property": 3}}),
        json!({"scope": {"property": {"nested": "cm"}}}),
    ] {
        assert!(UnitOverrides::from_json(&bad).is_err(), "{bad}");
    }
}

/// The override replaces the length unit of the preference and nothing else.
#[test]
fn units_replace_only_the_length_unit() {
    let preference = DisplayUnits {
        length: LengthUnit::Millimetre,
        angle: AngleUnit::Degree,
    };
    let overrides = sample();
    let units = overrides.units("shell.properties", "scene.shape", &preference);
    assert_eq!(units.length, LengthUnit::Centimetre);
    assert_eq!(units.angle, AngleUnit::Degree);
    let other = overrides.units("shell.properties", "scene.other", &preference);
    assert_eq!(other, preference);
}

/// The scope texts name the prompt's command and the tool.
#[test]
fn prompt_and_tool_scopes_carry_the_id() {
    let command = CommandId::parse("pad.label_file").unwrap();
    assert_eq!(prompt_scope(&command), "prompt.pad.label_file");
    let tool = ToolId::parse("pad.stamp").unwrap();
    assert_eq!(tool_scope(&tool), "tool.pad.stamp");
}
