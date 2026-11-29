// SPDX-License-Identifier: GPL-3.0-only
//! The document scene: fills, outlines, markers and labels built from the assembled pattern
//! geometry, and the grid.
//!
//! Every position in a scene is stored relative to the origin of the view's origin cell, as a
//! 32-bit float, so a piece far from the pattern origin keeps sub-pixel precision. A label
//! position is an absolute pattern position in millimetres.

use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{ContourGeom, ContourRole, PatternGeometry, PieceGeom, Severity};
use seamwright_geom::{ParamCurve, triangulate};

use super::style::{
    CanvasPalette, DisplayOptions, FillVertex, LineInstance, PieceStyle, PointInstance, PointShape,
    Rgba,
};
use super::viewport::Viewport;

#[cfg(test)]
mod tests;

/// The side of an origin cell in millimetres.
const ORIGIN_CELL_MM: f64 = 1000.0;

/// The flattening tolerance in points at the largest zoom of a zoom band.
const FLATTEN_POINTS: f64 = 0.25;

/// The opacity of the transparent piece style.
const TRANSPARENT_ALPHA: f64 = 0.35;

/// The outline line width in points.
const OUTLINE_WIDTH: f32 = 1.5;

/// The internal and hole line width in points.
const INNER_WIDTH: f32 = 1.0;

/// The grid line width in points.
const GRID_WIDTH: f32 = 1.0;

/// The guide line width in points.
const GUIDE_WIDTH: f32 = 1.0;

/// The radius in points of a vertex marker.
const VERTEX_RADIUS: f32 = 3.0;

/// The radius in points of a via point marker.
const VIA_RADIUS: f32 = 2.5;

/// The fewest points between auto-adjusted grid lines.
const GRID_MIN_AUTO_POINTS: f64 = 8.0;

/// The fewest points between fixed grid lines before the grid is left out.
const GRID_MIN_FIXED_POINTS: f64 = 4.0;

/// How many grid lines apart the major lines are.
const GRID_MAJOR_EVERY: i64 = 10;

/// A drawable scene: triangles, lines, markers and labels.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{CanvasPalette, DisplayOptions, Viewport, build_scene};
/// use glam::dvec2;
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// let scene = build_scene(&geometry, &view, &DisplayOptions::default(), &CanvasPalette::light());
/// assert!(scene.fills.is_empty() && scene.lines.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CanvasScene {
    /// The pattern position in millimetres that scene positions are relative to.
    pub origin: DVec2,
    /// Fill triangles, three vertices each.
    pub fills: Vec<FillVertex>,
    /// Lines.
    pub lines: Vec<LineInstance>,
    /// Markers.
    pub points: Vec<PointInstance>,
    /// Text labels for the interface to draw.
    pub labels: Vec<SceneLabel>,
}

/// A text label at a pattern position.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::{LabelKind, SceneLabel};
///
/// let id = ObjectId::from_raw(1).unwrap();
/// let label = SceneLabel { at: dvec2(5.0, 5.0), kind: LabelKind::SegmentLength { segment: id, length: 12.5 } };
/// assert_eq!(label.at, dvec2(5.0, 5.0));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SceneLabel {
    /// The label position in millimetres, absolute in pattern space.
    pub at: DVec2,
    /// What the label says.
    pub kind: LabelKind,
}

/// What a label says; the interface turns it into text in the display units.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::LabelKind;
///
/// let kind = LabelKind::PieceName { piece: ObjectId::from_raw(1).unwrap(), name: "Front".to_owned() };
/// assert!(matches!(kind, LabelKind::PieceName { .. }));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum LabelKind {
    /// The name of a piece.
    PieceName {
        /// The piece.
        piece: ObjectId,
        /// Its name.
        name: String,
    },
    /// The length of one edge.
    SegmentLength {
        /// The segment.
        segment: ObjectId,
        /// Its length in millimetres.
        length: f64,
    },
}

/// What a built scene depends on: a scene built for one key is valid for every view with an equal
/// key.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::{DisplayOptions, Viewport, scene_key};
///
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// let key = scene_key(3, &view, &DisplayOptions::default());
/// assert_eq!(key.revision, 3);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneKey {
    /// The document revision.
    pub revision: u64,
    /// The zoom band of the view.
    pub zoom_band: i32,
    /// The origin cell of the view.
    pub origin_cell: (i64, i64),
    /// The display options.
    pub options: DisplayOptions,
}

/// The key of the scene for the document revision `revision`, `view` and `options`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::{DisplayOptions, Viewport, scene_key};
///
/// let mut view = Viewport::new(dvec2(800.0, 600.0));
/// let before = scene_key(1, &view, &DisplayOptions::default());
/// view.pan_pixels(dvec2(1.0, 0.0));
/// assert_eq!(scene_key(1, &view, &DisplayOptions::default()), before);
/// ```
pub fn scene_key(revision: u64, view: &Viewport, options: &DisplayOptions) -> SceneKey {
    SceneKey {
        revision,
        zoom_band: view.zoom_band(),
        origin_cell: origin_cell(view),
        options: *options,
    }
}

/// The origin cell of `view`: its centre in millimetres divided by the cell side, rounded.
pub(super) fn origin_cell(view: &Viewport) -> (i64, i64) {
    (
        (view.centre.x / ORIGIN_CELL_MM).round() as i64,
        (view.centre.y / ORIGIN_CELL_MM).round() as i64,
    )
}

/// The pattern position in millimetres of the origin of `cell`.
pub(super) fn cell_origin(cell: (i64, i64)) -> DVec2 {
    dvec2(cell.0 as f64, cell.1 as f64) * ORIGIN_CELL_MM
}

/// The scene position of the pattern point `p` relative to `origin`.
pub(super) fn rel(p: DVec2, origin: DVec2) -> [f32; 2] {
    let d = p - origin;
    [d.x as f32, d.y as f32]
}

/// The flattening tolerance in millimetres for the zoom band `band`: a quarter of a point at the
/// largest zoom the band covers, 2^((band + 1) / 2) points per millimetre.
pub(super) fn flatten_tolerance(band: i32) -> f64 {
    FLATTEN_POINTS / 2f64.powf(f64::from(band + 1) / 2.0)
}

/// The colour `colour` with every channel scaled by `factor`, which scales a premultiplied colour's
/// opacity.
pub(super) fn scaled(colour: Rgba, factor: f64) -> Rgba {
    Rgba(colour.0.map(|c| (f64::from(c) * factor).round() as u8))
}

/// The colour with hue `hue` (0 to 1), saturation `s` and value `v`, fully opaque.
fn hsv(hue: f64, s: f64, v: f64) -> Rgba {
    let h = hue.rem_euclid(1.0) * 6.0;
    let sector = h.floor();
    let f = h - sector;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match sector as u8 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    let byte = |c: f64| (c * 255.0).round() as u8;
    Rgba([byte(r), byte(g), byte(b), 255])
}

/// The FNV-1a hash of the little-endian bytes of the piece id.
fn fnv1a(id: ObjectId) -> u64 {
    id.raw()
        .to_le_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}

/// The fill colour of `piece` in the style `style`.
fn fill_colour(style: PieceStyle, piece: ObjectId, palette: &CanvasPalette) -> Rgba {
    match style {
        PieceStyle::Opaque => palette.piece_fill,
        PieceStyle::Transparent => scaled(palette.piece_fill, TRANSPARENT_ALPHA),
        PieceStyle::Monochrome => palette.mono_fill,
        PieceStyle::RandomColour => hsv((fnv1a(piece) % 360) as f64 / 360.0, 0.45, 0.95),
    }
}

/// Appends the fill triangles of `piece`: its outline minus its hole contours. A piece whose
/// outline cannot be triangulated (a self-intersecting outline, for example) gets no fill.
fn add_fill(scene: &mut CanvasScene, piece: &PieceGeom, tolerance: f64, colour: Rgba) {
    let mut rings = vec![piece.outline.path.flatten(tolerance)];
    rings.extend(
        piece
            .internals
            .iter()
            .filter(|c| c.role == ContourRole::Hole)
            .map(|c| c.path.flatten(tolerance)),
    );
    match triangulate(&rings) {
        Ok(mesh) => {
            for corner in mesh.triangles.iter().flatten() {
                if let Some(p) = mesh.vertices.get(*corner as usize) {
                    scene.fills.push(FillVertex {
                        pos: rel(*p, scene.origin),
                        colour,
                    });
                }
            }
        }
        Err(error) => {
            tracing::debug!(piece = piece.id.raw(), %error, "piece has no fill");
        }
    }
}

/// The line colour and width in points of `contour` in `piece`.
fn line_style(
    geom: &PatternGeometry,
    piece: &PieceGeom,
    contour: &ContourGeom,
    palette: &CanvasPalette,
) -> (Rgba, f32) {
    let (role_colour, width) = match contour.role {
        ContourRole::Outline => (palette.outline, OUTLINE_WIDTH),
        ContourRole::Internal => (palette.internal, INNER_WIDTH),
        ContourRole::Hole => (palette.hole, INNER_WIDTH),
    };
    let warned = geom
        .issues_for(piece.id)
        .any(|i| i.object == contour.id && i.severity == Severity::Warning);
    let colour = if warned { palette.warning } else { role_colour };
    (colour, width)
}

/// The colour an object draws in: the locked colour when `PatternGeometry::is_locked` holds for
/// `id`, otherwise `base`. A locked object draws in the locked colour ahead of the warning colour.
fn lock_colour(geom: &PatternGeometry, id: ObjectId, base: Rgba, palette: &CanvasPalette) -> Rgba {
    if geom.is_locked(id) {
        palette.locked
    } else {
        base
    }
}

/// Appends the lines, markers and edge labels of `contour`.
fn add_contour(
    scene: &mut CanvasScene,
    geom: &PatternGeometry,
    contour: &ContourGeom,
    tolerance: f64,
    (colour, width): (Rgba, f32),
    options: &DisplayOptions,
    palette: &CanvasPalette,
) {
    // Each edge is flattened on its own so a locked segment takes the locked colour; the edges
    // join end to start, so a closed contour needs no closing line.
    for edge in &contour.edges {
        let edge_colour = lock_colour(geom, edge.segment, colour, palette);
        let curves = contour
            .path
            .curves()
            .get(edge.curves.clone())
            .unwrap_or(&[]);
        let mut points: Vec<DVec2> = curves.first().map(|c| c.start()).into_iter().collect();
        for curve in curves {
            curve.flatten_into(tolerance, &mut points);
        }
        for w in points.windows(2) {
            scene.lines.push(LineInstance {
                a: rel(w[0], scene.origin),
                b: rel(w[1], scene.origin),
                width,
                colour: edge_colour,
            });
        }
    }
    if options.show_vertices {
        for vertex in contour.vertices() {
            if let Some(at) = geom.point(vertex) {
                scene.points.push(PointInstance {
                    at: rel(at, scene.origin),
                    radius: VERTEX_RADIUS,
                    colour: lock_colour(geom, vertex, colour, palette),
                    shape: PointShape::Square,
                });
            }
        }
        for via in contour.edges.iter().flat_map(|e| &e.via) {
            if let Some(at) = geom.point(*via) {
                scene.points.push(PointInstance {
                    at: rel(at, scene.origin),
                    radius: VIA_RADIUS,
                    colour: lock_colour(geom, *via, colour, palette),
                    shape: PointShape::Disc,
                });
            }
        }
    }
    if options.show_lengths {
        for edge in &contour.edges {
            let start = contour.path.length_at(edge.curves.start, 0.0);
            if let Ok(mid) = contour.path.point_at_length(start + edge.length / 2.0) {
                scene.labels.push(SceneLabel {
                    at: mid.point,
                    kind: LabelKind::SegmentLength {
                        segment: edge.segment,
                        length: edge.length,
                    },
                });
            }
        }
    }
}

/// Builds the document scene of `geom` for `view`: fills, outlines, internal and hole contours,
/// optional vertex markers and labels, for every piece in ascending id order.
///
/// Curves flatten at a tolerance that follows the zoom band of the view; positions are relative
/// to the origin cell of the view.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{CanvasPalette, DisplayOptions, Viewport, build_scene};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// let scene = build_scene(&geometry, &view, &DisplayOptions::default(), &CanvasPalette::dark());
/// assert!(scene.labels.is_empty());
/// ```
pub fn build_scene(
    geom: &PatternGeometry,
    view: &Viewport,
    options: &DisplayOptions,
    palette: &CanvasPalette,
) -> CanvasScene {
    let mut scene = CanvasScene {
        origin: cell_origin(origin_cell(view)),
        ..CanvasScene::default()
    };
    let tolerance = flatten_tolerance(view.zoom_band());
    for piece in geom.pieces() {
        add_fill(
            &mut scene,
            piece,
            tolerance,
            fill_colour(options.style, piece.id, palette),
        );
        for contour in std::iter::once(&piece.outline).chain(&piece.internals) {
            let style = line_style(geom, piece, contour, palette);
            add_contour(
                &mut scene, geom, contour, tolerance, style, options, palette,
            );
        }
        if options.show_names {
            scene.labels.push(SceneLabel {
                at: piece.bounds.centre(),
                kind: LabelKind::PieceName {
                    piece: piece.id,
                    name: piece.name.clone(),
                },
            });
        }
    }
    scene
}

/// The guide lines across the visible box of `view`, positions relative to `origin`, or no lines
/// when `options.show_guides` is off.
///
/// Each guide is one line through its origin along its direction that reaches past every corner
/// of the visible box. A locked guide takes the locked colour, any other the guide colour. The
/// lines depend on the visible box, so a caller rebuilds them with the overlay scene, not with the
/// document scene.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_render::canvas::{CanvasPalette, DisplayOptions, Viewport, guide_lines};
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let view = Viewport::new(dvec2(100.0, 100.0));
/// let geometry = PatternGeometry::build(&Document::new());
/// let lines = guide_lines(&geometry, &view, &DisplayOptions::default(), DVec2::ZERO, &CanvasPalette::light());
/// assert!(lines.is_empty());
/// ```
pub fn guide_lines(
    geom: &PatternGeometry,
    view: &Viewport,
    options: &DisplayOptions,
    origin: DVec2,
    palette: &CanvasPalette,
) -> Vec<LineInstance> {
    if !options.show_guides {
        return Vec::new();
    }
    let visible = view.visible();
    let reach = visible.size().length();
    geom.guides()
        .iter()
        .map(|guide| {
            let direction = dvec2(guide.angle.cos(), guide.angle.sin());
            let foot = guide.origin + direction * direction.dot(visible.centre() - guide.origin);
            LineInstance {
                a: rel(foot - direction * reach, origin),
                b: rel(foot + direction * reach, origin),
                width: GUIDE_WIDTH,
                colour: lock_colour(geom, guide.id, palette.guide, palette),
            }
        })
        .collect()
}

/// The distance in millimetres between the grid lines drawn for `spacing` at the zoom of `view`,
/// or [`None`] when no lines are drawn.
///
/// With `auto_adjust` the step is `spacing` times the smallest power of ten that puts the lines
/// at least 8 points apart; without it the step is `spacing` and no lines are drawn when they
/// would be under 4 points apart. A spacing that is not finite and positive draws no lines.
/// `grid_lines` and grid snapping both take their step from here, so a snap lands on a drawn
/// line's node.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_render::canvas::{Viewport, grid_step};
///
/// let mut view = Viewport::new(dvec2(100.0, 100.0));
/// view.zoom = 0.1;
/// assert_eq!(grid_step(&view, 10.0, true), Some(100.0));
/// assert_eq!(grid_step(&view, 10.0, false), None);
/// ```
pub fn grid_step(view: &Viewport, spacing: f64, auto_adjust: bool) -> Option<f64> {
    if !spacing.is_finite() || spacing <= 0.0 {
        return None;
    }
    if auto_adjust {
        let mut step = spacing;
        while step * view.zoom < GRID_MIN_AUTO_POINTS && step.is_finite() {
            step *= 10.0;
        }
        Some(step)
    } else {
        (spacing * view.zoom >= GRID_MIN_FIXED_POINTS).then_some(spacing)
    }
}

/// The grid lines that cross the visible box of `view`, positions relative to `origin`.
///
/// There is one line at every multiple of the step `grid_step` gives along each axis, and none
/// when it gives none. Every tenth line counted from 0 mm uses the major colour.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_render::canvas::{CanvasPalette, Viewport, grid_lines};
///
/// let view = Viewport::new(dvec2(100.0, 100.0));
/// let lines = grid_lines(&view, 10.0, true, DVec2::ZERO, &CanvasPalette::light());
/// assert_eq!(lines.len(), 22);
/// ```
pub fn grid_lines(
    view: &Viewport,
    spacing: f64,
    auto_adjust: bool,
    origin: DVec2,
    palette: &CanvasPalette,
) -> Vec<LineInstance> {
    let Some(step) = grid_step(view, spacing, auto_adjust) else {
        return Vec::new();
    };
    let visible = view.visible();
    let colour = |index: i64| {
        if index.rem_euclid(GRID_MAJOR_EVERY) == 0 {
            palette.grid_major
        } else {
            palette.grid_minor
        }
    };
    let range = |lo: f64, hi: f64| (lo / step).ceil() as i64..=(hi / step).floor() as i64;
    let mut lines = Vec::new();
    for index in range(visible.min.x, visible.max.x) {
        let x = index as f64 * step;
        lines.push(LineInstance {
            a: rel(dvec2(x, visible.min.y), origin),
            b: rel(dvec2(x, visible.max.y), origin),
            width: GRID_WIDTH,
            colour: colour(index),
        });
    }
    for index in range(visible.min.y, visible.max.y) {
        let y = index as f64 * step;
        lines.push(LineInstance {
            a: rel(dvec2(visible.min.x, y), origin),
            b: rel(dvec2(visible.max.x, y), origin),
            width: GRID_WIDTH,
            colour: colour(index),
        });
    }
    lines
}
