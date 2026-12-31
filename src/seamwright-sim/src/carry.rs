// SPDX-License-Identifier: GPL-3.0-only
//! Carries the drape of a piece over to its edited pattern.
//!
//! The 2D points of the stored mesh move with the outline and the 3D positions stay, so the drape
//! does not move at the edit and the cloth is then too long or too short for its pattern, which a
//! run settles. A mesh that cannot serve the new outline is replaced by a new one laid on the old
//! drape. Source of the idea: Umetani, Kaufman, Igarashi and Grinspun 2011, "Sensitive Couture
//! for Interactive Garment Modeling and Editing".

use glam::{DVec2, DVec3};
use seamwright_doc::Document;
use seamwright_doc::cloth::{ClothView, cloth_fits};
use seamwright_doc::pattern::{ContourGeom, PatternGeometry, PieceGeom, nearest_place};

use crate::mesh::{PieceMesh, mesh_rings, sampled_rings};
use crate::{edge_samples, locate};

mod smooth;
#[cfg(test)]
mod tests;

/// The least angle of a kept mesh, degrees: half the least angle of a fresh mesh of a rectangle,
/// a circle, a square with a hole and a square with a 5 mm edge.
const MIN_ANGLE_DEG_KEPT: f64 = 7.0;

/// The longest edge of a kept mesh, in particle distances: one and a half times the longest edge
/// of the same fresh meshes, rounded up.
const MAX_EDGE_KEPT: f64 = 2.5;

/// The least mean triangle area of a kept mesh, as a share of the area of the equilateral
/// triangle of the particle distance: a quarter of the least mean area of the same fresh meshes,
/// rounded down.
const MIN_AREA_KEPT: f64 = 0.23;

/// A worn mesh is replaced only by one whose wear score is at most this share of its own. A
/// pattern with a sharp corner scores as worn when freshly meshed, and replacing its mesh at
/// every step of a drag would smooth the drape.
const REPLACE_SCORE_SHARE: f64 = 0.75;

/// How far a new vertex may lie from the old mesh, in particle distances, and still take the old
/// drape's position. New samples on a curved edge lie a little outside the old chords; taken as
/// outside, a sewn edge would be pulled inward and its seam would open.
const ON_OLD_MESH_PARTICLES: f64 = 0.25;

/// A cloth brought to an edited pattern, and where the old mesh's points went on the way.
pub(crate) struct Carried {
    /// The cloth on the edited piece.
    pub cloth: ClothView,
    /// The old mesh with its 2D points moved to the new outline; None when the segments changed.
    pub moved: Option<PieceMesh>,
}

/// The cloth of the piece `was` on the edited piece `is` of `geometry`. `particle_mm` is the
/// particle distance in millimetres before and after. None when the piece is to be laid out flat:
/// it was turned over, or a new mesh is needed and its new outline cannot be meshed.
pub(crate) fn carry_cloth(
    document: &Document,
    geometry: &PatternGeometry,
    was: &PieceGeom,
    is: &PieceGeom,
    particle_mm: [f64; 2],
    cloth: &ClothView,
) -> Option<Carried> {
    seamwright_prof::scope!(crate::prof::SIM, "sim.carry");
    let [was_mm, is_mm] = particle_mm;
    let old = PieceMesh {
        vertices: cloth.vertices.clone(),
        triangles: cloth.triangles.clone(),
        boundary: cloth.boundary,
    };
    let again = |mesh: &PieceMesh| {
        let new = mesh_again(document, geometry, is, is_mm, mesh, &cloth.positions)?;
        Some(ClothView {
            start: cloth.start,
            ..new
        })
    };
    if !keeps_segments(was, is) {
        return Some(Carried {
            cloth: again(&old)?,
            moved: None,
        });
    }
    let moved = move_mesh(was, is, &old);
    let worn = wear(&moved, is_mm);
    if worn.all_turned {
        return None;
    }
    let mut carried = ClothView {
        piece: cloth.piece,
        vertices: moved.vertices.clone(),
        triangles: moved.triangles.clone(),
        boundary: moved.boundary,
        positions: cloth.positions.clone(),
        start: cloth.start,
    };
    if was_mm != is_mm || worn.any_turned || !cloth_fits(geometry, &carried) {
        carried = again(&moved)?;
    } else if worn.score() > 1.0 {
        let better = again(&moved).filter(|new| {
            let mesh = PieceMesh {
                vertices: new.vertices.clone(),
                triangles: new.triangles.clone(),
                boundary: new.boundary,
            };
            wear(&mesh, is_mm).score() <= REPLACE_SCORE_SHARE * worn.score()
        });
        if let Some(new) = better {
            carried = new;
        }
    }
    Some(Carried {
        cloth: carried,
        moved: Some(moved),
    })
}

/// The point of `to` at the triangle and weights `point` has in `from`; both have the same triangles.
pub(crate) fn carry_point(from: &PieceMesh, to: &PieceMesh, point: DVec2) -> DVec2 {
    let (corners, weights) = locate(from, point);
    let [a, b, c] = corners.map(|i| to.vertices[i as usize]);
    a * weights.x + b * weights.y + c * weights.z
}

/// The outline of `piece`, then its internal contours in order.
fn contours(piece: &PieceGeom) -> impl Iterator<Item = &ContourGeom> {
    std::iter::once(&piece.outline).chain(&piece.internals)
}

/// Whether both pieces have the same contours in the same order, each with the same role, closed
/// flag and segment ids.
pub(crate) fn keeps_segments(was: &PieceGeom, is: &PieceGeom) -> bool {
    let shape = |contour: &ContourGeom| {
        (
            contour.id,
            contour.role,
            contour.closed,
            contour
                .edges
                .iter()
                .map(|edge| edge.segment)
                .collect::<Vec<_>>(),
        )
    };
    contours(was).map(shape).eq(contours(is).map(shape))
}

/// `mesh`, a mesh of the piece `was`, with its 2D points moved to the piece `is`, which keeps the
/// segments of `was`. A boundary vertex keeps its contour, its segment and its share of that
/// segment's length; the other vertices move by the smooth fill of the boundary's displacements.
fn move_mesh(was: &PieceGeom, is: &PieceGeom, mesh: &PieceMesh) -> PieceMesh {
    let targets: Vec<&ContourGeom> = contours(is).collect();
    let mut displacements = vec![DVec3::ZERO; mesh.vertices.len()];
    let known: Vec<bool> = (0..mesh.vertices.len())
        .map(|i| i < mesh.boundary)
        .collect();
    for (i, &vertex) in mesh.vertices.iter().take(mesh.boundary).enumerate() {
        // The first of equal distances wins: the outline, then the internals in order.
        let nearest = contours(was)
            .map(|contour| nearest_place(contour, vertex))
            .enumerate()
            .min_by(|(_, a), (_, b)| a.1.total_cmp(&b.1));
        let Some((index, (place, _))) = nearest else {
            continue;
        };
        let target = targets[index];
        let moved = target
            .edges
            .iter()
            .find(|edge| edge.segment == place.segment)
            .and_then(|edge| {
                let start = target.path.length_at(edge.curves.start, 0.0);
                target
                    .path
                    .point_at_length(start + edge.length * place.fraction)
                    .ok()
            });
        // A place the path cannot give (a cusp with no tangent) leaves the vertex, and the mesh
        // then does not fit the piece and is made again.
        if let Some(found) = moved {
            displacements[i] = (found.point - vertex).extend(0.0);
        }
    }
    smooth::fill(mesh, &mut displacements, &known);
    PieceMesh {
        vertices: mesh
            .vertices
            .iter()
            .zip(&displacements)
            .map(|(&vertex, displacement)| vertex + displacement.truncate())
            .collect(),
        triangles: mesh.triangles.clone(),
        boundary: mesh.boundary,
    }
}

/// How far a mesh is from what the mesher makes at a particle distance.
struct Wear {
    /// Whether every triangle has an area of zero or less.
    all_turned: bool,
    /// Whether any triangle has an area of zero or less.
    any_turned: bool,
    /// The least angle of any triangle, degrees.
    least_angle_deg: f64,
    /// The longest edge, in particle distances.
    longest: f64,
    /// The mean triangle area as a share of the area of the equilateral triangle of the particle
    /// distance.
    mean_area: f64,
}

/// The wear of `mesh` at the particle distance `particle_mm`, millimetres.
fn wear(mesh: &PieceMesh, particle_mm: f64) -> Wear {
    let (mut turned, mut least_angle_deg, mut longest_mm, mut area_mm2) =
        (0, 180.0_f64, 0.0_f64, 0.0);
    for triangle in &mesh.triangles {
        let corners = triangle.map(|i| mesh.vertices[i as usize]);
        for k in 0..3 {
            let a = corners[(k + 1) % 3] - corners[k];
            let b = corners[(k + 2) % 3] - corners[k];
            least_angle_deg = least_angle_deg.min(a.angle_to(b).abs().to_degrees());
            longest_mm = longest_mm.max(a.length());
        }
        let area = 0.5 * (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]);
        if area <= 0.0 {
            turned += 1;
        }
        area_mm2 += area;
    }
    let count = mesh.triangles.len();
    let equilateral_mm2 = 3.0_f64.sqrt() / 4.0 * particle_mm * particle_mm;
    Wear {
        all_turned: turned == count,
        any_turned: turned > 0,
        least_angle_deg,
        longest: longest_mm / particle_mm,
        mean_area: area_mm2 / count as f64 / equilateral_mm2,
    }
}

impl Wear {
    /// Above 1 the mesh is worn.
    fn score(&self) -> f64 {
        if self.any_turned {
            return f64::INFINITY;
        }
        (MIN_ANGLE_DEG_KEPT / self.least_angle_deg)
            .max(self.longest / MAX_EDGE_KEPT)
            .max(MIN_AREA_KEPT / self.mean_area)
    }
}

/// A new mesh of the piece `is` at `particle_mm` millimetres, laid on the drape of `old`, whose
/// vertices are at `positions`. A new vertex on the old mesh, or near it, takes the drape's
/// position there; the others take the smooth fill of their neighbours. None when the piece
/// cannot be meshed.
fn mesh_again(
    document: &Document,
    geometry: &PatternGeometry,
    is: &PieceGeom,
    particle_mm: f64,
    old: &PieceMesh,
    positions: &[DVec3],
) -> Option<ClothView> {
    seamwright_prof::scope!(crate::prof::SIM, "sim.carry_mesh");
    let rings = sampled_rings(is, particle_mm, &edge_samples(document, geometry));
    let mesh = mesh_rings(&rings, particle_mm).ok()?;
    let (mut laid, known): (Vec<DVec3>, Vec<bool>) = mesh
        .vertices
        .iter()
        .map(|&vertex| {
            let (corners, weights) = locate(old, vertex);
            let [a, b, c] = corners.map(|i| old.vertices[i as usize]);
            let nearest = a * weights.x + b * weights.y + c * weights.z;
            let [a, b, c] = corners.map(|i| positions[i as usize]);
            (
                a * weights.x + b * weights.y + c * weights.z,
                vertex.distance(nearest) <= ON_OLD_MESH_PARTICLES * particle_mm,
            )
        })
        .unzip();
    smooth::fill(&mesh, &mut laid, &known);
    Some(ClothView {
        piece: is.id,
        vertices: mesh.vertices,
        triangles: mesh.triangles,
        boundary: mesh.boundary,
        positions: laid,
        start: None,
    })
}
