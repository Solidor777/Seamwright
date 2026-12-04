// SPDX-License-Identifier: GPL-3.0-only
//! Guides placed from the rulers, and the parameters of the commands a guide gesture runs.
//!
//! A drag that starts on the top strip places a horizontal guide, and one that starts on the left
//! strip a vertical one. The guide goes where the pointer is when the button comes up inside the
//! canvas; Shift moves it to the nearest ruler tick.

use std::f64::consts::FRAC_PI_2;

use egui::{Pos2, Rect};
use glam::{DVec2, dvec2};
use seamwright_doc::{ObjectId, ParamValues, Value};
use seamwright_render::canvas::Viewport;

use super::drag::params;
use super::rulers::snap_to_tick;
use super::select::world_of;
use crate::DisplayUnits;

/// What the canvas knows about the ruler gesture that places a guide.
pub(super) struct Placing<'a> {
    /// The canvas area on screen.
    pub rect: Rect,
    /// The part of the canvas that holds guides: the area inside the strips.
    pub inner: Rect,
    /// The part of the pattern plane shown.
    pub view: &'a Viewport,
    /// The pattern position the rulers count from, in millimetres.
    pub origin: DVec2,
    /// The units the rulers show.
    pub units: &'a DisplayUnits,
    /// Whether Shift is held.
    pub shift: bool,
}

impl Placing<'_> {
    /// Where a guide dragged from the left strip when `vertical` is set, else from the top strip,
    /// goes with the pointer at `pos`: its coordinate across the guide, in millimetres. `None`
    /// when the pointer is outside the part of the canvas that holds guides.
    pub(super) fn coordinate(&self, vertical: bool, pos: Pos2) -> Option<f64> {
        if !self.inner.contains(pos) {
            return None;
        }
        let world = world_of(self.view, self.rect, pos);
        let (at, origin) = if vertical {
            (world.x, self.origin.x)
        } else {
            (world.y, self.origin.y)
        };
        Some(if self.shift {
            snap_to_tick(at, origin, self.units, self.view.zoom)
        } else {
            at
        })
    }
}

/// The two end points, in millimetres, of the line that previews a guide at `at` across the
/// visible box of `view`.
pub(super) fn ghost(view: &Viewport, vertical: bool, at: f64) -> Vec<DVec2> {
    let visible = view.visible();
    if vertical {
        vec![dvec2(at, visible.min.y), dvec2(at, visible.max.y)]
    } else {
        vec![dvec2(visible.min.x, at), dvec2(visible.max.x, at)]
    }
}

/// The parameters of the `pattern.add_guide` run that places a guide at `at` millimetres.
pub(super) fn add_params(vertical: bool, at: f64) -> ParamValues {
    let (origin, angle) = if vertical {
        (dvec2(at, 0.0), FRAC_PI_2)
    } else {
        (dvec2(0.0, at), 0.0)
    };
    params(&[
        ("origin", Value::Point(origin)),
        ("angle", Value::rad(angle)),
    ])
}

/// The parameters of the `pattern.move_guide` run that moves `guide` by `distance` millimetres
/// along its left normal.
pub(super) fn move_params(guide: ObjectId, distance: f64) -> ParamValues {
    params(&[
        ("guide", Value::Ref(Some(guide))),
        ("distance", Value::mm(distance)),
    ])
}

/// The parameters of the `seamwright.delete` run that removes `guide`.
pub(super) fn delete_params(guide: ObjectId) -> ParamValues {
    params(&[("objects", Value::RefList(vec![guide]))])
}
