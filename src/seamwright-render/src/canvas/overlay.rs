// SPDX-License-Identifier: GPL-3.0-only
//! The overlay scene: selection and hover highlights, segment handles, the rubber band, tool
//! previews and snap markers, drawn above the document scene.
//!
//! Positions follow the same origin-cell convention as the document scene.

use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{ContourGeom, PatternGeometry};

use super::pick::{HandleEnd, PickTarget, edge_curves, flatten_curves, handle_point};
use super::scene::{CanvasScene, cell_origin, flatten_tolerance, origin_cell, rel, scaled};
use super::style::{CanvasPalette, FillVertex, LineInstance, PointInstance, PointShape, Rgba};
use super::viewport::Viewport;

#[cfg(test)]
mod tests;

/// The width in points of a selected piece or contour outline.
const SELECTED_OUTLINE_WIDTH: f32 = 2.5;

/// The width in points of a selected segment.
const SELECTED_SEGMENT_WIDTH: f32 = 3.0;

/// The width in points of the hover highlight.
const HOVER_WIDTH: f32 = 2.0;

/// The radius in points of a selected point.
const SELECTED_POINT_RADIUS: f32 = 4.0;

/// The radius in points of a handle marker.
const HANDLE_RADIUS: f32 = 3.5;

/// The width in points of a handle arm, a rubber band outline and a preview line.
const THIN_WIDTH: f32 = 1.0;

/// The radius in points of a preview point.
const PREVIEW_POINT_RADIUS: f32 = 3.0;

/// The radius in points of a snap marker.
const MARKER_RADIUS: f32 = 4.0;

/// The fraction of the rubber band colour's opacity that fills a box.
const BOX_FILL_OPACITY: f64 = 0.15;

/// The selection rectangle or lasso being dragged, in millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::RubberBand;
///
/// let band = RubberBand::Box { from: dvec2(0.0, 0.0), to: dvec2(5.0, 5.0) };
/// assert!(matches!(band, RubberBand::Box { .. }));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum RubberBand {
    /// A rectangle between two opposite corners.
    Box {
        /// The corner where the drag started.
        from: DVec2,
        /// The corner under the pointer.
        to: DVec2,
    },
    /// A freehand polygon through the sampled pointer positions.
    Lasso(Vec<DVec2>),
}

/// A snap marker.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::{Marker, PointShape};
///
/// let marker = Marker { at: dvec2(1.0, 2.0), shape: PointShape::Ring };
/// assert_eq!(marker.at, dvec2(1.0, 2.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    /// The position in millimetres.
    pub at: DVec2,
    /// The marker's shape.
    pub shape: PointShape,
}

/// What the overlay shows.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::OverlayInput;
///
/// let input = OverlayInput::default();
/// assert!(input.selection.is_empty() && input.hover.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayInput {
    /// The selected objects.
    pub selection: Vec<ObjectId>,
    /// The object under the pointer.
    pub hover: Option<PickTarget>,
    /// Whether selected Bezier and conic segments show their handles.
    pub show_handles: bool,
    /// The rubber band being dragged.
    pub rubber_band: Option<RubberBand>,
    /// Tool preview polylines in millimetres, each with whether it closes back to its first point.
    pub preview_lines: Vec<(Vec<DVec2>, bool)>,
    /// Tool preview points in millimetres.
    pub preview_points: Vec<DVec2>,
    /// Snap markers.
    pub markers: Vec<Marker>,
}

/// The scene being built, with the flattening tolerance in millimetres.
struct Overlay {
    /// The scene so far.
    scene: CanvasScene,
    /// The flattening tolerance in millimetres.
    tolerance: f64,
}

impl Overlay {
    /// Appends the polyline through `points` in millimetres, closed when `closed`.
    fn polyline(&mut self, points: &[DVec2], closed: bool, width: f32, colour: Rgba) {
        let origin = self.scene.origin;
        let closing = closed
            .then(|| points.first().zip(points.last()))
            .flatten()
            .filter(|_| points.len() > 2)
            .map(|(first, last)| (*last, *first));
        let pairs = points.windows(2).map(|w| (w[0], w[1])).chain(closing);
        for (a, b) in pairs {
            self.scene.lines.push(LineInstance {
                a: rel(a, origin),
                b: rel(b, origin),
                width,
                colour,
            });
        }
    }

    /// Appends a marker of `shape` at `at` in millimetres.
    fn marker(&mut self, at: DVec2, radius: f32, colour: Rgba, shape: PointShape) {
        self.scene.points.push(PointInstance {
            at: rel(at, self.scene.origin),
            radius,
            colour,
            shape,
        });
    }

    /// Appends the outline of `contour`.
    fn contour(&mut self, contour: &ContourGeom, width: f32, colour: Rgba) {
        let points = contour.path.flatten(self.tolerance);
        self.polyline(&points, contour.closed, width, colour);
    }

    /// Appends the highlight of the object `id`: a piece or contour outline, a segment, a point
    /// as a marker of `shape`, or a guide across `view`.
    fn object(
        &mut self,
        geom: &PatternGeometry,
        view: &Viewport,
        id: ObjectId,
        style: (f32, Rgba, PointShape),
        outline_width: f32,
    ) {
        let (width, colour, shape) = style;
        if let Some(piece) = geom.piece(id) {
            self.contour(&piece.outline, outline_width, colour);
        } else if let Some(contour) = geom.contour(id) {
            self.contour(contour, outline_width, colour);
        } else if let Some((contour, edge)) = geom
            .owner(id)
            .and_then(|o| o.contour)
            .and_then(|c| geom.contour(c))
            .zip(geom.edge(id))
        {
            let points = flatten_curves(edge_curves(contour, edge), self.tolerance);
            self.polyline(&points, false, width, colour);
        } else if let Some(at) = geom.point(id) {
            self.marker(at, SELECTED_POINT_RADIUS, colour, shape);
        } else if let Some(guide) = geom.guides().iter().find(|g| g.id == id) {
            let direction = dvec2(guide.angle.cos(), guide.angle.sin());
            let visible = view.visible();
            let foot = guide.origin + direction * direction.dot(visible.centre() - guide.origin);
            let reach = direction * visible.size().length();
            self.polyline(&[foot - reach, foot + reach], false, outline_width, colour);
        }
    }

    /// Appends the handle arms and markers of the segment `segment`.
    fn handles(&mut self, geom: &PatternGeometry, segment: ObjectId, colour: Rgba) {
        let Some(edge) = geom.edge(segment) else {
            return;
        };
        for (end, anchor) in [(HandleEnd::Start, edge.start), (HandleEnd::End, edge.end)] {
            if let Some((handle, from)) = handle_point(geom, segment, end).zip(geom.point(anchor)) {
                self.polyline(&[from, handle], false, THIN_WIDTH, colour);
                self.marker(handle, HANDLE_RADIUS, colour, PointShape::Disc);
            }
        }
    }

    /// Appends the rubber band: its outline, and a translucent fill for a box.
    fn rubber_band(&mut self, band: &RubberBand, colour: Rgba) {
        match band {
            RubberBand::Box { from, to } => {
                let corners = [*from, dvec2(to.x, from.y), *to, dvec2(from.x, to.y)];
                self.polyline(&corners, true, THIN_WIDTH, colour);
                let fill = scaled(colour, BOX_FILL_OPACITY);
                for index in [0, 1, 2, 0, 2, 3] {
                    self.scene.fills.push(FillVertex {
                        pos: rel(corners[index], self.scene.origin),
                        colour: fill,
                    });
                }
            }
            RubberBand::Lasso(points) => self.polyline(points, true, THIN_WIDTH, colour),
        }
    }
}

/// Builds the overlay scene for `view`: highlights for `input.selection` and `input.hover`,
/// handles of selected Bezier and conic segments when `input.show_handles`, the rubber band, the
/// tool preview and the snap markers.
///
/// A selected id that is not a kept piece, contour, segment, point or guide draws nothing. A
/// guide highlight spans the visible box of `view`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{CanvasPalette, OverlayInput, Viewport, build_overlay};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// let overlay = build_overlay(&geometry, &view, &OverlayInput::default(), &CanvasPalette::dark());
/// assert!(overlay.lines.is_empty() && overlay.points.is_empty());
/// ```
pub fn build_overlay(
    geom: &PatternGeometry,
    view: &Viewport,
    input: &OverlayInput,
    palette: &CanvasPalette,
) -> CanvasScene {
    let mut overlay = Overlay {
        scene: CanvasScene {
            origin: cell_origin(origin_cell(view)),
            ..CanvasScene::default()
        },
        tolerance: flatten_tolerance(view.zoom_band()),
    };
    for id in &input.selection {
        let style = (SELECTED_SEGMENT_WIDTH, palette.selection, PointShape::Disc);
        overlay.object(geom, view, *id, style, SELECTED_OUTLINE_WIDTH);
    }
    match input.hover {
        Some(PickTarget::Handle { segment, end }) => {
            if let Some(at) = handle_point(geom, segment, end) {
                overlay.marker(at, HANDLE_RADIUS, palette.hover, PointShape::Ring);
            }
        }
        Some(target) => {
            let style = (HOVER_WIDTH, palette.hover, PointShape::Ring);
            overlay.object(
                geom,
                view,
                super::pick::target_id(target),
                style,
                HOVER_WIDTH,
            );
        }
        None => {}
    }
    if input.show_handles {
        for id in &input.selection {
            overlay.handles(geom, *id, palette.handle);
        }
    }
    if let Some(band) = &input.rubber_band {
        overlay.rubber_band(band, palette.rubber_band);
    }
    for (points, closed) in &input.preview_lines {
        overlay.polyline(points, *closed, THIN_WIDTH, palette.preview);
    }
    for at in &input.preview_points {
        overlay.marker(*at, PREVIEW_POINT_RADIUS, palette.preview, PointShape::Disc);
    }
    for marker in &input.markers {
        overlay.marker(marker.at, MARKER_RADIUS, palette.snap, marker.shape);
    }
    overlay.scene
}
