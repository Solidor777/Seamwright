// SPDX-License-Identifier: GPL-3.0-only
//! Piece meshing: the triangle mesh of a flat piece in pattern millimetres.
//!
//! The mesh keeps the outline, the holes and the internal lines as edges and refines the whole piece,
//! internal lines and shapes included, towards the particle distance. Meshing is deterministic, and the boundary samples follow a rigid motion
//! of the piece because each edge is sampled at equal arc lengths.
//!
//! Algorithm: constrained Delaunay triangulation followed by Delaunay refinement with a minimum
//! angle and a maximum triangle area. Source: Shewchuk 2002, "Delaunay refinement algorithms for
//! triangular mesh generation", and the refinement of the spade crate, which follows Ruppert and
//! Chew. Triangles are kept by an even-odd test of their centroid against the outline and the
//! holes, so the result does not depend on how the library classifies outer faces.

use std::collections::BTreeMap;

use glam::DVec2;
use seamwright_doc::ObjectId;
use seamwright_doc::pattern::{ContourGeom, ContourRole, PieceGeom};
use spade::handles::FixedVertexHandle;
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation,
};

/// The smallest angle in degrees the refinement tries to keep in every triangle.
pub const MIN_ANGLE_DEG: f64 = 25.0;

/// Ratio of the refinement's maximum triangle area to the area of the equilateral triangle of the
/// particle distance. The refinement makes triangles smaller than its limit, so a limit of 1.0 gives
/// a mean interior edge of 16.5 mm (1172 vertices on a 500 mm square at 20 mm). A limit of 1.5 gives
/// 20.3 mm (792 vertices), which is the particle distance within 2 percent.
const MAX_AREA_FACTOR: f64 = 1.5;

/// Slack, in units of the particle distance, that stops an edge of exactly one particle distance
/// from counting as longer through rounding.
const LENGTH_SLACK: f64 = 1e-6;

/// The gap between the outline's bounding box and the frame, in particle distances.
const FRAME_MARGIN_PARTICLES: f64 = 2.0;

/// The distance in millimetres within which two points are the same vertex.
const MERGE_DISTANCE_MM: f64 = 1e-9;

/// A chain of points, in millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_sim::mesh::Polyline;
///
/// let line = Polyline {
///     points: vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(10.0, 10.0)],
///     closed: false,
/// };
/// assert_eq!(line.points.len(), 3);
/// assert!(!line.closed);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    /// The points in travel order. A closed chain lists each point once.
    pub points: Vec<DVec2>,
    /// Whether the last point joins back to the first.
    pub closed: bool,
}

/// The sampled boundary of a piece, in millimetres.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_sim::mesh::PieceRings;
///
/// let rings = PieceRings {
///     outline: vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(0.0, 10.0)],
///     holes: vec![],
///     lines: vec![],
/// };
/// assert_eq!(rings.outline.len(), 3);
/// assert!(rings.holes.is_empty() && rings.lines.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PieceRings {
    /// The outline, listing each point once.
    pub outline: Vec<DVec2>,
    /// The holes, each listing each point once.
    pub holes: Vec<Vec<DVec2>>,
    /// The internal lines and shapes that stay edges of the mesh.
    pub lines: Vec<Polyline>,
}

/// A triangle mesh of a flat piece.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_sim::mesh::{PieceMesh, PieceRings, mesh_rings};
///
/// let rings = PieceRings {
///     outline: vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(0.0, 10.0)],
///     holes: vec![],
///     lines: vec![],
/// };
/// let mesh: PieceMesh = mesh_rings(&rings, 20.0).unwrap();
/// assert_eq!(mesh.vertices.len(), 3);
/// assert_eq!(mesh.triangles.len(), 1);
/// assert_eq!(mesh.boundary, 3);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PieceMesh {
    /// The vertices in pattern millimetres: the sampled boundary first, then the refinement vertices.
    pub vertices: Vec<DVec2>,
    /// The triangles as vertex indices, counter-clockwise in the pattern plane.
    pub triangles: Vec<[u32; 3]>,
    /// The number of leading vertices that are the sampled outline, holes and internal lines.
    pub boundary: usize,
}

/// Why a piece could not be meshed.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_sim::mesh::{MeshError, PieceRings, mesh_rings};
///
/// let rings = PieceRings {
///     outline: vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0)],
///     holes: vec![],
///     lines: vec![],
/// };
/// assert_eq!(mesh_rings(&rings, 20.0), Err(MeshError::TooFewPoints));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MeshError {
    /// The outline holds too few points to enclose an area.
    #[error("the outline has fewer than three points")]
    TooFewPoints,
    /// A point or an edge was refused by the triangulation, for example crossing another edge.
    #[error("the triangulation refused a constraint")]
    Constraint,
}

/// The number of equal parts that a length in millimetres is cut into so that no part is longer
/// than `particle_mm`; at least 1.
fn parts(length_mm: f64, particle_mm: f64) -> usize {
    ((length_mm / particle_mm - LENGTH_SLACK).ceil().max(1.0)) as usize
}

/// Samples every edge of `contour` at equal arc lengths: each edge contributes its start and
/// the points that cut it into `parts` pieces no longer than its distance in `finer`, else than
/// `particle_mm`. An open contour also keeps its last end.
///
/// Equal arc lengths per edge make the samples move with a rigid motion of the contour. A sample
/// the path cannot place (a cusp with no tangent) is omitted.
pub(crate) fn sample_contour(
    contour: &ContourGeom,
    particle_mm: f64,
    finer: &BTreeMap<ObjectId, f64>,
) -> Vec<DVec2> {
    let path = &contour.path;
    let mut points = Vec::new();
    for edge in &contour.edges {
        let start = path.length_at(edge.curves.start, 0.0);
        let longest = finer.get(&edge.segment).copied().unwrap_or(particle_mm);
        let n = parts(edge.length, longest);
        for k in 0..n {
            let s = start + edge.length * k as f64 / n as f64;
            if let Ok(found) = path.point_at_length(s) {
                points.push(found.point);
            }
        }
    }
    if !contour.closed
        && let Ok(found) = path.point_at_length(path.length())
    {
        points.push(found.point);
    }
    points
}

/// Samples the boundary of `piece`: its outline, its holes and its internal lines.
///
/// Each edge is cut into ceil(length / `particle_mm` - 1e-6) parts of equal arc length. A contour
/// with the role hole gives a hole; one with the role internal gives a line, closed or open as the
/// contour is.
///
/// The sampling knows nothing of seams, so two calls of this function compare the shape of a piece
/// alone: a seam never reads as a changed outline. [`sampled_rings`] takes the finer sampling that a
/// seam asks of an edge.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::Session;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::mesh::piece_rings;
/// use std::sync::Arc;
///
/// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
/// session.add_document(session.new_editor(), None, Vec::new());
/// let params = [("width", seamwright_doc::Value::mm(100.0)), ("height", seamwright_doc::Value::mm(40.0))]
///     .into_iter()
///     .map(|(name, value)| (seamwright_doc::ParamName::new(name).unwrap(), value))
///     .collect();
/// let id = seamwright_cmd::CommandId::parse("pattern.create_rectangle").unwrap();
/// session.run(&id, &params, None).unwrap();
/// let geometry = PatternGeometry::build(session.active_document().unwrap().editor().document());
/// let rings = piece_rings(&geometry.pieces()[0], 20.0);
/// assert_eq!(rings.outline.len(), 14);
/// ```
pub fn piece_rings(piece: &PieceGeom, particle_mm: f64) -> PieceRings {
    sampled_rings(piece, particle_mm, &BTreeMap::new())
}

/// Samples the boundary of `piece` as [`piece_rings`] does, except that an edge whose segment is in
/// `finer` is cut into parts no longer than the distance there, millimetres.
///
/// # Examples
///
/// ```
/// use std::collections::BTreeMap;
/// use std::sync::Arc;
/// use seamwright_cmd::Session;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::mesh::sampled_rings;
///
/// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
/// session.add_document(session.new_editor(), None, Vec::new());
/// let params = [("width", seamwright_doc::Value::mm(100.0)), ("height", seamwright_doc::Value::mm(40.0))]
///     .into_iter()
///     .map(|(name, value)| (seamwright_doc::ParamName::new(name).unwrap(), value))
///     .collect();
/// let id = seamwright_cmd::CommandId::parse("pattern.create_rectangle").unwrap();
/// session.run(&id, &params, None).unwrap();
/// let geometry = PatternGeometry::build(session.active_document().unwrap().editor().document());
/// let piece = &geometry.pieces()[0];
/// let finer = BTreeMap::from([(piece.outline.edges[0].segment, 10.0)]);
/// assert!(sampled_rings(piece, 20.0, &finer).outline.len() > 14);
/// ```
pub fn sampled_rings(
    piece: &PieceGeom,
    particle_mm: f64,
    finer: &BTreeMap<ObjectId, f64>,
) -> PieceRings {
    let mut holes = Vec::new();
    let mut lines = Vec::new();
    for contour in &piece.internals {
        let points = sample_contour(contour, particle_mm, finer);
        match contour.role {
            ContourRole::Hole => holes.push(points),
            ContourRole::Internal => lines.push(Polyline {
                points,
                closed: contour.closed,
            }),
            ContourRole::Outline => {}
        }
    }
    PieceRings {
        outline: sample_contour(&piece.outline, particle_mm, finer),
        holes,
        lines,
    }
}

/// The index of the vertex within `MERGE_DISTANCE_MM` of `p`, added when there is none.
fn intern(vertices: &mut Vec<DVec2>, p: DVec2) -> usize {
    match vertices
        .iter()
        .position(|v| v.distance(p) <= MERGE_DISTANCE_MM)
    {
        Some(index) => index,
        None => {
            vertices.push(p);
            vertices.len() - 1
        }
    }
}

/// The vertex indices of `points`, interned in order.
fn intern_all(vertices: &mut Vec<DVec2>, points: &[DVec2]) -> Vec<usize> {
    points.iter().map(|&p| intern(vertices, p)).collect()
}

/// Whether `p` is inside the closed ring `ring` by the even-odd rule. A point on the ring may
/// fall either way.
fn inside_even_odd(ring: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// Adds a rectangular frame, as constraint edges, around the outline `ring` at `margin_mm` millimetres.
///
/// The frame is the convex hull of the triangulation, so the outline is never a hull edge. Every
/// face between the outline and the frame is refined like the faces inside the outline, and the
/// refinement does not classify faces by the parity of constraint crossings: that parity would
/// skip the inside of a closed internal shape and the two sides of an open internal line. Faces
/// outside the outline are discarded afterwards.
fn add_frame(
    cdt: &mut ConstrainedDelaunayTriangulation<Point2<f64>>,
    ring: &[DVec2],
    margin_mm: f64,
) -> Result<(), MeshError> {
    let low = ring.iter().fold(DVec2::INFINITY, |m, p| m.min(*p)) - DVec2::splat(margin_mm);
    let high = ring.iter().fold(DVec2::NEG_INFINITY, |m, p| m.max(*p)) + DVec2::splat(margin_mm);
    let corners = [
        low,
        DVec2::new(high.x, low.y),
        high,
        DVec2::new(low.x, high.y),
    ];
    let mut handles = Vec::with_capacity(4);
    for corner in corners {
        handles.push(
            cdt.insert(Point2::new(corner.x, corner.y))
                .map_err(|_| MeshError::Constraint)?,
        );
    }
    for i in 0..4 {
        cdt.add_constraint(handles[i], handles[(i + 1) % 4]);
    }
    Ok(())
}

/// The area in square millimetres of the axis-aligned box around `ring` grown by `margin_mm` on every
/// side, which bounds the area the refinement covers.
fn hull_box_area(ring: &[DVec2], margin_mm: f64) -> f64 {
    let low = ring.iter().fold(DVec2::INFINITY, |m, p| m.min(*p));
    let high = ring.iter().fold(DVec2::NEG_INFINITY, |m, p| m.max(*p));
    let size = high - low + DVec2::splat(2.0 * margin_mm);
    size.x * size.y
}

/// The constraint chains of `rings` as vertex index lists with a closed flag.
fn chains(rings: &PieceRings, indices: &[Vec<usize>]) -> Vec<(Vec<usize>, bool)> {
    let mut chains = vec![(indices[0].clone(), true)];
    for (k, _) in rings.holes.iter().enumerate() {
        chains.push((indices[1 + k].clone(), true));
    }
    for (k, line) in rings.lines.iter().enumerate() {
        chains.push((indices[1 + rings.holes.len() + k].clone(), line.closed));
    }
    chains
}

/// Meshes the boundary `rings`.
///
/// Vertices are the outline points, then each hole's, then each line's, in order, a point within
/// 1e-9 mm of an earlier one reusing it; `PieceMesh::boundary` counts them. A ring or line edge longer
/// than `particle_mm` is cut into ceil(length / `particle_mm` - 1e-6) equal parts, and the cut points
/// follow the boundary, so every constraint edge is at most the particle distance. Refinement
/// vertices come last, in the order the triangulation adds them. Refinement covers the whole piece, so
/// the inside of a closed internal shape and the two sides of an internal line are refined like the
/// rest. It keeps every constraint edge, tries to keep every angle at or above `MIN_ANGLE_DEG` (a
/// lower bound; an angle that the input geometry makes smaller stays) and limits the triangle area
/// to 1.5 * sqrt(3) / 4 * `particle_mm`^2 square millimetres: 1.5 times the equilateral triangle of
/// the particle distance, which makes the mean interior edge about the particle distance.
///
/// # Errors
///
/// `MeshError::TooFewPoints` when the outline has fewer than three points, and `MeshError::Constraint`
/// when the triangulation refuses a point or an edge.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_sim::mesh::{PieceRings, mesh_rings};
///
/// let rings = PieceRings {
///     outline: vec![dvec2(0.0, 0.0), dvec2(10.0, 0.0), dvec2(0.0, 10.0)],
///     holes: vec![],
///     lines: vec![],
/// };
/// let mesh = mesh_rings(&rings, 20.0).unwrap();
/// assert_eq!((mesh.boundary, mesh.triangles.len()), (3, 1));
/// ```
pub fn mesh_rings(rings: &PieceRings, particle_mm: f64) -> Result<PieceMesh, MeshError> {
    seamwright_prof::scope!(crate::prof::MESH, "mesh.piece");
    if rings.outline.len() < 3 {
        return Err(MeshError::TooFewPoints);
    }
    let mut vertices: Vec<DVec2> = Vec::new();
    let mut indices = vec![intern_all(&mut vertices, &rings.outline)];
    for hole in &rings.holes {
        indices.push(intern_all(&mut vertices, hole));
    }
    for line in &rings.lines {
        indices.push(intern_all(&mut vertices, &line.points));
    }
    let boundary = vertices.len();

    let mut constraints: Vec<(usize, usize)> = Vec::new();
    for (chain, closed) in chains(rings, &indices) {
        let count = if closed {
            chain.len()
        } else {
            chain.len().saturating_sub(1)
        };
        for i in 0..count {
            let (a, b) = (chain[i], chain[(i + 1) % chain.len()]);
            if a == b {
                continue;
            }
            let (pa, pb) = (vertices[a], vertices[b]);
            let n = parts(pa.distance(pb), particle_mm);
            let mut previous = a;
            for k in 1..n {
                let cut = intern(&mut vertices, pa.lerp(pb, k as f64 / n as f64));
                constraints.push((previous, cut));
                previous = cut;
            }
            constraints.push((previous, b));
        }
    }

    let mut cdt: ConstrainedDelaunayTriangulation<Point2<f64>> =
        ConstrainedDelaunayTriangulation::new();
    let mut handles: Vec<FixedVertexHandle> = Vec::with_capacity(vertices.len());
    for v in &vertices {
        let handle = cdt
            .insert(Point2::new(v.x, v.y))
            .map_err(|_| MeshError::Constraint)?;
        handles.push(handle);
    }
    for &(a, b) in &constraints {
        if !cdt.can_add_constraint(handles[a], handles[b]) {
            return Err(MeshError::Constraint);
        }
        cdt.add_constraint(handles[a], handles[b]);
    }
    add_frame(
        &mut cdt,
        &rings.outline,
        FRAME_MARGIN_PARTICLES * particle_mm,
    )?;

    let max_area = MAX_AREA_FACTOR * 3.0_f64.sqrt() / 4.0 * particle_mm * particle_mm;
    // Refinement stops when it has added this many vertices. It does not use `exclude_outer_faces`, so it
    // refines up to the frame, so the bound is a generous multiple of the vertex count that the area
    // limit over the frame calls for.
    let frame_area = hull_box_area(&rings.outline, FRAME_MARGIN_PARTICLES * particle_mm);
    let additional = 4 * (frame_area / max_area).ceil() as usize + 10 * vertices.len();
    let result = cdt.refine(
        RefinementParameters::<f64>::new()
            .with_angle_limit(AngleLimit::from_deg(MIN_ANGLE_DEG))
            .with_max_allowed_area(max_area)
            .with_max_additional_vertices(additional)
            .keep_constraint_edges(),
    );
    if !result.refinement_complete {
        tracing::warn!(
            additional,
            "piece refinement ran out of additional vertices"
        );
    }

    let positions: Vec<DVec2> = cdt
        .vertices()
        .map(|v| DVec2::new(v.position().x, v.position().y))
        .collect();
    let mut triangles: Vec<[usize; 3]> = Vec::new();
    for face in cdt.inner_faces() {
        let [a, b, c] = face.vertices().map(|v| v.fix().index());
        let centroid = (positions[a] + positions[b] + positions[c]) / 3.0;
        let inside = inside_even_odd(&rings.outline, centroid)
            && !rings
                .holes
                .iter()
                .any(|hole| inside_even_odd(hole, centroid));
        if inside {
            triangles.push([a, b, c]);
        }
    }

    let mut used = vec![false; positions.len()];
    for triangle in &triangles {
        for &v in triangle {
            used[v] = true;
        }
    }
    let mut remap = vec![u32::MAX; positions.len()];
    let mut kept = Vec::new();
    for (i, &p) in positions.iter().enumerate() {
        if i < boundary || used[i] {
            remap[i] = kept.len() as u32;
            kept.push(p);
        }
    }
    Ok(PieceMesh {
        vertices: kept,
        triangles: triangles.iter().map(|t| t.map(|v| remap[v])).collect(),
        boundary,
    })
}

/// Meshes `piece`: `mesh_rings` of `piece_rings`.
///
/// # Errors
///
/// The errors of `mesh_rings`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::Session;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::mesh::mesh_piece;
/// use std::sync::Arc;
///
/// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
/// session.add_document(session.new_editor(), None, Vec::new());
/// let params = [("width", seamwright_doc::Value::mm(60.0)), ("height", seamwright_doc::Value::mm(40.0))]
///     .into_iter()
///     .map(|(name, value)| (seamwright_doc::ParamName::new(name).unwrap(), value))
///     .collect();
/// let id = seamwright_cmd::CommandId::parse("pattern.create_rectangle").unwrap();
/// session.run(&id, &params, None).unwrap();
/// let geometry = PatternGeometry::build(session.active_document().unwrap().editor().document());
/// let mesh = mesh_piece(&geometry.pieces()[0], 20.0).unwrap();
/// assert!(!mesh.triangles.is_empty());
/// ```
pub fn mesh_piece(piece: &PieceGeom, particle_mm: f64) -> Result<PieceMesh, MeshError> {
    mesh_rings(&piece_rings(piece, particle_mm), particle_mm)
}

#[cfg(test)]
mod tests;
