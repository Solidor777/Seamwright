// SPDX-License-Identifier: GPL-3.0-only
//! Walk mode: two clicks on outlines set a fixed and a moving contour, and the walk then
//! advances by a drag along the fixed outline or by the walk commands. The pose comes from
//! `seamwright_doc::pattern::measure::walk_pose`; the document never changes.

use std::collections::BTreeSet;

use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::pattern::measure::{
    ContourPosition, WalkPose, WalkSetup, contour_position, walk_pose,
};
use seamwright_render::canvas::{Marker, OverlayInput, PointShape};

use super::measure::{Gesture, PointerFrame, Tracker, escape_pressed};
use super::select::{tolerance_mm, world_of};
use super::snapping::TOLERANCE_POINTS;

/// The tolerance at which the moving outline is flattened for the overlay, in millimetres.
const FLATTEN_MM: f64 = 0.1;

/// The state of the walk that walk mode builds up.
#[derive(Default)]
pub(super) struct WalkState {
    /// The start on the contour that stays put.
    fixed: Option<ContourPosition>,
    /// The start on the contour that moves.
    moving: Option<ContourPosition>,
    /// Whether the moving contour is walked against its path direction.
    reverse: bool,
    /// Whether the moving contour is reflected.
    mirror: bool,
    /// The distance walked, in millimetres.
    walked: f64,
    /// The pointer gestures.
    tracker: Tracker,
}

/// The pose of a walk of the whole of the longer contour, which lists every vertex of both
/// contours with its walked distance.
fn every_mark(geometry: &PatternGeometry, setup: &WalkSetup) -> Option<WalkPose> {
    let fixed = geometry.contour(setup.fixed.contour)?.path.length();
    let moving = geometry.contour(setup.moving.contour)?.path.length();
    walk_pose(geometry, setup, fixed.max(moving)).ok()
}

impl WalkState {
    /// Forgets the walk, keeping the direction and mirror choices.
    pub(super) fn clear(&mut self) {
        self.fixed = None;
        self.moving = None;
        self.walked = 0.0;
    }

    /// The walk's setup, or `None` until both starts are set.
    pub(super) fn setup(&self) -> Option<WalkSetup> {
        Some(WalkSetup {
            fixed: self.fixed?,
            moving: self.moving?,
            reverse: self.reverse,
            mirror: self.mirror,
        })
    }

    /// Whether the moving contour is walked against its path direction.
    pub(super) fn reverse(&self) -> bool {
        self.reverse
    }

    /// Whether the moving contour is reflected.
    pub(super) fn mirror(&self) -> bool {
        self.mirror
    }

    /// The distance walked, in millimetres.
    pub(super) fn walked(&self) -> f64 {
        self.walked
    }

    /// Walks `delta` millimetres further, or back for a negative `delta`, once a walk is set up.
    pub(super) fn step(&mut self, delta: f64) {
        if self.setup().is_some() {
            self.walked += delta;
        }
    }

    /// Flips the walking direction of the moving contour.
    pub(super) fn toggle_reverse(&mut self) {
        self.reverse = !self.reverse;
    }

    /// Flips whether the moving contour is reflected.
    pub(super) fn toggle_mirror(&mut self) {
        self.mirror = !self.mirror;
    }

    /// Reads the events of `frame`. A click on an outline sets the fixed start, then the moving
    /// start on another outline, and a click after both starts again. A drag along the fixed
    /// outline sets the distance walked. Escape forgets the walk.
    pub(super) fn update(&mut self, frame: &PointerFrame<'_>) {
        let gestures = self.tracker.update(frame);
        if let Some(geometry) = frame.geometry {
            for gesture in gestures {
                match gesture {
                    Gesture::Click(pos) => self.click(frame, geometry, pos),
                    Gesture::Drag(pos) => self.drag(frame, geometry, pos),
                }
            }
        }
        if escape_pressed(frame.events) {
            self.clear();
        }
    }

    /// Sets the next start from a click at the screen position `pos`.
    fn click(&mut self, frame: &PointerFrame<'_>, geometry: &PatternGeometry, pos: egui::Pos2) {
        let at = world_of(frame.view, frame.rect, pos);
        let at = frame.snap.snap(at, &BTreeSet::new()).point;
        let tolerance = tolerance_mm(frame.view);
        let nearest = geometry
            .pieces()
            .iter()
            .map(|piece| (piece.outline.id, piece.outline.path.closest(at).distance))
            .filter(|(_, distance)| *distance <= tolerance)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some(position) = nearest.and_then(|(id, _)| contour_position(geometry, id, at)) else {
            return;
        };
        match (self.fixed, self.moving) {
            (Some(fixed), None) if fixed.contour == position.contour => {}
            (Some(_), None) => self.moving = Some(position),
            _ => {
                self.fixed = Some(position);
                self.moving = None;
                self.walked = 0.0;
            }
        }
    }

    /// Sets the distance walked to the length from the fixed start to the point of the fixed
    /// outline nearest the pointer at the screen position `pos`, snapped to a vertex of the fixed
    /// outline within the snap tolerance.
    fn drag(&mut self, frame: &PointerFrame<'_>, geometry: &PatternGeometry, pos: egui::Pos2) {
        let (Some(fixed), Some(setup)) = (self.fixed, self.setup()) else {
            return;
        };
        let Some(contour) = geometry.contour(fixed.contour) else {
            return;
        };
        let nearest = contour.path.closest(world_of(frame.view, frame.rect, pos));
        let at = contour.path.length_at(nearest.index, nearest.t);
        let mut walked = if contour.closed {
            (at - fixed.length).rem_euclid(contour.path.length())
        } else {
            (at - fixed.length).max(0.0)
        };
        let tolerance = TOLERANCE_POINTS / frame.view.zoom;
        let snapped = every_mark(geometry, &setup).and_then(|pose| {
            pose.fixed_marks
                .iter()
                .map(|mark| mark.1)
                .filter(|mark| (mark - walked).abs() <= tolerance)
                .min_by(|a, b| (a - walked).abs().total_cmp(&(b - walked).abs()))
        });
        if let Some(mark) = snapped {
            walked = mark;
        }
        self.walked = walked;
    }

    /// The pose after the distance walked, or `None` until a walk is set up.
    pub(super) fn pose(&self, geometry: &PatternGeometry) -> Option<WalkPose> {
        walk_pose(geometry, &self.setup()?, self.walked).ok()
    }

    /// The gap in millimetres of walked distance between the next vertex of the fixed outline
    /// ahead of the walk and the nearest vertex of the moving outline, or `None` when either
    /// outline has no such vertex.
    pub(super) fn gap(&self, geometry: &PatternGeometry) -> Option<f64> {
        let pose = every_mark(geometry, &self.setup()?)?;
        let next = pose
            .fixed_marks
            .iter()
            .map(|mark| mark.1)
            .filter(|mark| *mark > self.walked)
            .min_by(f64::total_cmp)?;
        pose.moving_marks
            .iter()
            .map(|mark| (mark.1 - next).abs())
            .min_by(f64::total_cmp)
    }

    /// Adds the walk to `input`: the moving outline under the pose's transform, the vertices
    /// passed on both outlines and the walking point. Before the walk has a moving start it adds
    /// the fixed start alone.
    pub(super) fn add_to(
        &self,
        input: &mut OverlayInput,
        geometry: &PatternGeometry,
        pose: Option<&WalkPose>,
    ) {
        let Some(pose) = pose else {
            let start = self.fixed.and_then(|fixed| {
                let contour = geometry.contour(fixed.contour)?;
                contour.path.point_at_length(fixed.length).ok()
            });
            if let Some(start) = start {
                input.markers.push(Marker {
                    at: start.point,
                    shape: PointShape::Disc,
                });
            }
            return;
        };
        if let Some(contour) = self
            .moving
            .and_then(|moving| geometry.contour(moving.contour))
        {
            let outline = contour
                .path
                .transformed(&pose.transform)
                .flatten(FLATTEN_MM);
            input.preview_lines.push((outline, contour.closed));
        }
        let fixed = pose
            .fixed_marks
            .iter()
            .filter_map(|mark| geometry.point(mark.0));
        for at in fixed.chain([pose.fixed_point]) {
            input.markers.push(Marker {
                at,
                shape: PointShape::Disc,
            });
        }
        let moving = pose
            .moving_marks
            .iter()
            .filter_map(|mark| geometry.point(mark.0))
            .map(|at| pose.transform.transform_point2(at));
        for at in moving {
            input.markers.push(Marker {
                at,
                shape: PointShape::Ring,
            });
        }
    }
}
