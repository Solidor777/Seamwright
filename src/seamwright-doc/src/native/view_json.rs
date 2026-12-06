// SPDX-License-Identifier: GPL-3.0-only
//! The view entry: the saved camera and display state to and from JSON.
//!
//! The entry is `{"active": "top", "display": "wireframe", "cameras": {"free": POSE, ...}}`. A
//! pose is `{"eye": [x, y, z], "target": [x, y, z], "up": [x, y, z], "pivot": [x, y, z],
//! "projection": "perspective", "fov": 0.78}` or the same with `"projection": "orthographic"` and
//! `"height": 2000`. Points are millimetres, `fov` is radians and `height` is millimetres.

use std::collections::BTreeMap;

use glam::DVec3;
use serde_json::{Map, Value as Json, json};

use super::values::{At, as_f64, as_object, as_str, member, number, vec3_in};
use crate::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState};
use crate::{Location, ReadError, ReadErrorKind};

/// The name of the view entry.
pub(super) const ENTRY: &str = "view.json";

/// A point as a three-number array, or `None` when a coordinate is not finite.
fn point(point: DVec3) -> Option<Json> {
    Some(Json::Array(vec![
        number(point.x).ok()?,
        number(point.y).ok()?,
        number(point.z).ok()?,
    ]))
}

/// The JSON form of one pose, or `None` when a number in it is not finite.
fn pose_to_json(pose: &CameraPose) -> Option<Json> {
    let mut form = Map::new();
    form.insert("eye".to_owned(), point(pose.eye)?);
    form.insert("target".to_owned(), point(pose.target)?);
    form.insert("up".to_owned(), point(pose.up)?);
    form.insert("pivot".to_owned(), point(pose.pivot)?);
    match pose.projection {
        Projection::Perspective { fov_y } => {
            form.insert("projection".to_owned(), json!("perspective"));
            form.insert("fov".to_owned(), number(fov_y).ok()?);
        }
        Projection::Orthographic { height } => {
            form.insert("projection".to_owned(), json!("orthographic"));
            form.insert("height".to_owned(), number(height).ok()?);
        }
    }
    Some(Json::Object(form))
}

/// The JSON form of `state`, or `None` when a number in it is not finite.
pub(super) fn to_json(state: &ViewState) -> Option<Json> {
    let mut cameras = Map::new();
    for (camera, pose) in state.cameras() {
        cameras.insert(camera.id().to_owned(), pose_to_json(pose)?);
    }
    Some(json!({
        "active": state.active().id(),
        "display": state.display().id(),
        "cameras": cameras,
    }))
}

/// Reads a point: an array of three numbers.
fn point_from_json(form: &Map<String, Json>, key: &str, at: &At<'_>) -> Result<DVec3, ReadError> {
    let (json, at) = member(form, key, at);
    vec3_in(json, &at, "point3")
}

/// Reads one pose.
fn pose_from_json(json: &Json, at: &At<'_>) -> Result<CameraPose, ReadError> {
    let form = as_object(json, at)?;
    let eye = point_from_json(form, "eye", at)?;
    let target = point_from_json(form, "target", at)?;
    let up = point_from_json(form, "up", at)?;
    let pivot = point_from_json(form, "pivot", at)?;
    let (kind, kind_at) = member(form, "projection", at);
    let projection = match as_str(kind, &kind_at)? {
        "perspective" => {
            let (fov, fov_at) = member(form, "fov", at);
            Projection::Perspective {
                fov_y: as_f64(fov, &fov_at)?,
            }
        }
        "orthographic" => {
            let (height, height_at) = member(form, "height", at);
            Projection::Orthographic {
                height: as_f64(height, &height_at)?,
            }
        }
        _ => return Err(kind_at.shape("projection")),
    };
    Ok(CameraPose {
        eye,
        target,
        up,
        pivot,
        projection,
    })
}

/// Reads the view entry. A state `ViewState::from_parts` refuses is located at the entry as a
/// whole.
pub(super) fn from_json(json: &Json) -> Result<ViewState, ReadError> {
    let root = At::root(ENTRY);
    let form = as_object(json, &root)?;
    let (active, active_at) = member(form, "active", &root);
    let active = ViewCamera::from_id(as_str(active, &active_at)?)
        .ok_or_else(|| active_at.shape("camera"))?;
    let (display, display_at) = member(form, "display", &root);
    let display = DisplayMode::from_id(as_str(display, &display_at)?)
        .ok_or_else(|| display_at.shape("display"))?;
    let (listed, cameras_at) = member(form, "cameras", &root);
    let mut cameras = BTreeMap::new();
    for (id, pose) in as_object(listed, &cameras_at)? {
        let at = cameras_at.key(id);
        let camera = ViewCamera::from_id(id).ok_or_else(|| at.shape("camera"))?;
        cameras.insert(camera, pose_from_json(pose, &at)?);
    }
    ViewState::from_parts(active, cameras, display)
        .map_err(|error| Location::entry(ENTRY).error(ReadErrorKind::BadViewState(error)))
}
