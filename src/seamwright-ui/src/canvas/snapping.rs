// SPDX-License-Identifier: GPL-3.0-only
//! Snapping on the canvas: the settings and modifier state a frame snaps with, the objects a
//! drag leaves out, and the markers, guide lines and label that show what a snap landed on.
//!
//! The candidates and the arbiter live in `seamwright_render::canvas::snap`. Tool inputs are
//! snapped before they are sent; a drag shows the live candidate for the grabbed point and
//! applies it on release.

use std::collections::BTreeSet;

use egui::Event;
use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_render::canvas::snap::{SnapKind, SnapOutcome, SnapSettings, snap};
use seamwright_render::canvas::{Marker, OverlayInput, PointShape, Viewport};

use super::settings::CanvasSettings;
use crate::{Strings, Text};

/// The distance from the pointer within which a snap candidate applies, in screen points.
pub(super) const TOLERANCE_POINTS: f64 = 8.0;

/// The snap settings that the canvas settings `settings` ask for.
fn snap_settings(settings: &CanvasSettings) -> SnapSettings {
    SnapSettings {
        geometry: settings.snap_geometry,
        grid: settings.snap_grid,
        grid_spacing: settings.grid_spacing,
        grid_auto: settings.grid_auto,
        smart_guides: settings.smart_guides,
        guides: settings.snap_guides,
        tolerance_px: TOLERANCE_POINTS,
    }
}

/// Whether Mod is held: the modifiers of the last button or key event of `events`, else
/// `held`, the state the toolkit reports for the frame.
pub(super) fn mod_held(events: &[Event], held: bool) -> bool {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::PointerButton { modifiers, .. } | Event::Key { modifiers, .. } => {
                Some(modifiers.command)
            }
            _ => None,
        })
        .unwrap_or(held)
}

/// Whether Shift is held: the modifiers of the last button or key event of `events`, else
/// `held`, the state the toolkit reports for the frame.
pub(super) fn shift_held(events: &[Event], held: bool) -> bool {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::PointerButton { modifiers, .. } | Event::Key { modifiers, .. } => {
                Some(modifiers.shift)
            }
            _ => None,
        })
        .unwrap_or(held)
}

/// Everything one frame needs to snap a pointer position.
#[derive(Clone, Copy)]
pub(super) struct Snapper<'a> {
    /// The geometry of the shown document, or `None` when there is none.
    geometry: Option<&'a PatternGeometry>,
    /// The part of the pattern plane shown.
    view: &'a Viewport,
    /// What snapping may land on.
    settings: SnapSettings,
    /// Whether snapping applies: Mod turns it off.
    enabled: bool,
}

impl<'a> Snapper<'a> {
    /// A snapper over `geometry` as seen through `view`. Snapping is off while `mod_held`.
    pub(super) fn new(
        geometry: Option<&'a PatternGeometry>,
        view: &'a Viewport,
        settings: &CanvasSettings,
        mod_held: bool,
    ) -> Snapper<'a> {
        Snapper {
            geometry,
            view,
            settings: snap_settings(settings),
            enabled: !mod_held,
        }
    }

    /// The same snapper with snapping off while `mod_held`, whatever it was before.
    pub(super) fn with_mod(self, mod_held: bool) -> Snapper<'a> {
        Snapper {
            enabled: !mod_held,
            ..self
        }
    }

    /// The snap of `point` in millimetres, leaving out the objects in `exclude`. With snapping
    /// off or no document the point itself comes back with no hit and no guide.
    pub(super) fn snap(&self, point: DVec2, exclude: &BTreeSet<ObjectId>) -> SnapOutcome {
        match self.geometry {
            Some(geometry) if self.enabled => {
                snap(geometry, point, self.view, &self.settings, exclude)
            }
            _ => SnapOutcome {
                point,
                hit: None,
                guides: Vec::new(),
            },
        }
    }
}

/// The ids that `objects` stand for in a drag: each of them and everything they own, plus every
/// segment that has a listed point as an end or via point, because that segment moves with the
/// point. A dragged object therefore snaps only to targets that stay where they are.
pub(super) fn excluded(geometry: &PatternGeometry, objects: &[ObjectId]) -> BTreeSet<ObjectId> {
    let mut owned: BTreeSet<ObjectId> = objects.iter().copied().collect();
    for piece in geometry.pieces() {
        let piece_listed = objects.contains(&piece.id);
        for contour in std::iter::once(&piece.outline).chain(piece.internals.iter()) {
            let whole = piece_listed || objects.contains(&contour.id);
            if whole {
                owned.insert(contour.id);
            }
            for edge in &contour.edges {
                if whole || objects.contains(&edge.segment) {
                    owned.insert(edge.segment);
                    owned.extend([edge.start, edge.end]);
                    owned.extend(edge.via.iter().copied());
                } else if [edge.start, edge.end]
                    .iter()
                    .chain(edge.via.iter())
                    .any(|point| objects.contains(point))
                {
                    owned.insert(edge.segment);
                }
            }
        }
    }
    owned
}

/// What the grabbed item of a snap is, for the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// A point or handle.
    Point,
    /// A piece or a contour.
    Piece,
    /// The pointer of a drawing tool.
    Cursor,
}

/// A snap shown while the pointer moves: its outcome and what is grabbed.
pub(super) struct Feedback {
    /// The snap outcome.
    pub(super) outcome: SnapOutcome,
    /// What is grabbed.
    pub(super) source: Source,
}

/// The marker shape of a snap of `kind`.
fn shape_of(kind: SnapKind) -> PointShape {
    match kind {
        SnapKind::Vertex => PointShape::Square,
        SnapKind::Midpoint | SnapKind::CurvePoint => PointShape::Ring,
        _ => PointShape::Disc,
    }
}

/// The text of the target of a snap of `kind`.
fn target_text(kind: SnapKind) -> Text {
    match kind {
        SnapKind::Vertex => Text::SnapVertex,
        SnapKind::Intersection => Text::SnapIntersection,
        SnapKind::Midpoint => Text::SnapMidpoint,
        SnapKind::CurvePoint => Text::SnapCurvePoint,
        SnapKind::GuideCrossing => Text::SnapGuideCrossing,
        SnapKind::Guide => Text::SnapGuide,
        SnapKind::OnSegment => Text::SnapOnSegment,
        SnapKind::Grid => Text::SnapGrid,
    }
}

impl Feedback {
    /// Adds the marker at the snapped point and the smart guides to `input`.
    pub(super) fn add_to(&self, input: &mut OverlayInput) {
        if let Some(hit) = self.outcome.hit {
            input.markers.push(Marker {
                at: self.outcome.point,
                shape: shape_of(hit.kind),
            });
        }
        for guide in &self.outcome.guides {
            input
                .preview_lines
                .push((vec![guide.from, guide.to], false));
        }
    }

    /// The snapped point and the label that names the snap, or `None` when nothing snapped.
    pub(super) fn label(&self, strings: &Strings) -> Option<(DVec2, String)> {
        let hit = self.outcome.hit?;
        let source = match self.source {
            Source::Point => Text::SnapSourcePoint,
            Source::Piece => Text::SnapSourcePiece,
            Source::Cursor => Text::SnapSourceCursor,
        };
        let args = [
            ("source", strings.text(source)),
            ("target", strings.text(target_text(hit.kind))),
        ];
        Some((self.outcome.point, strings.format(Text::SnapLabel, &args)))
    }
}
