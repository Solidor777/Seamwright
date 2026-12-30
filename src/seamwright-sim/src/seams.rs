// SPDX-License-Identifier: GPL-3.0-only
//! The seams of a document laid along its cloth: the ties of each seam, the finer sampling a
//! longer side needs, and the ripple a flat piece starts its sewing with.
//!
//! A tie joins the points at one share of the length of both sides. Sides are nearly equal when
//! their lengths differ by at most `NEARLY_EQUAL` of the shorter. The ties then sit at the mesh
//! vertices of the side that has more of them; otherwise they sit at the mesh vertices of the
//! shorter side, and each edge of the longer side is sampled finely enough for
//! `SAMPLES_PER_TIE` of its parts to lie between two ties. A tie also sits at both ends.

use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, DVec3};
use seamwright_doc::pattern::{PatternGeometry, SideGeom};
use seamwright_doc::sewing::{SeamView, SewingKinds};
use seamwright_doc::{Document, ObjectId};

use crate::cloth::PieceCloth;
use crate::mesh::sample_contour;
use crate::place::locate;
use crate::rule::particle_distance_of;
use crate::solver::{SimPiece, SimSeam, SimTie, TieEnd, group_labels};

#[cfg(test)]
mod tests;

/// The most that the lengths of two nearly equal sides differ by, as a share of the shorter.
const NEARLY_EQUAL: f64 = 0.02;

/// The distance within which a mesh vertex lies on a side, and within which of an end of a side it
/// gets no tie of its own, millimetres.
const ON_SIDE_MM: f64 = 0.01;

/// The number of parts of a longer side's edge between two ties, which leaves two free vertices.
const SAMPLES_PER_TIE: usize = 3;

/// The distance from one plane within which every vertex of a flat piece lies, millimetres.
const FLAT_MM: f64 = 0.001;

/// The height of the ripple of a flat piece, millimetres.
const RIPPLE_MM: f64 = 1.0;

/// The distance along the first axis of the plane over which the ripple turns by one radian,
/// millimetres.
const RIPPLE_U_MM: f64 = 50.0;

/// The distance along the second axis of the plane over which the ripple turns by one radian,
/// millimetres.
const RIPPLE_V_MM: f64 = 70.0;

/// A point of a piece's cloth: a triangle of its mesh and the barycentric weights in it.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::ObjectId;
/// use seamwright_sim::ClothSpotOn;
///
/// let piece = ObjectId::from_raw(1).unwrap();
/// let spot = ClothSpotOn { piece, corners: [0, 1, 2], weights: DVec3::X };
/// assert_eq!(spot.weights.element_sum(), 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothSpotOn {
    /// The piece the cloth belongs to.
    pub piece: ObjectId,
    /// The vertices of the triangle of the piece's mesh.
    pub corners: [u32; 3],
    /// The barycentric weights of the point in those corners.
    pub weights: DVec3,
}

/// The places of the ties of one seam on the cloth.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_sim::SeamPlaces;
///
/// let seam = ObjectId::from_raw(3).unwrap();
/// let places = SeamPlaces { seam, sides: [Vec::new(), Vec::new()] };
/// assert_eq!(places.sides[0].len(), places.sides[1].len());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SeamPlaces {
    /// The seam object.
    pub seam: ObjectId,
    /// The place of each tie on side 0 and on side 1, in walking order.
    pub sides: [Vec<ClothSpotOn>; 2],
}

/// A seam of a document with both sides read.
struct ReadSeam<'a> {
    /// The seam object.
    seam: ObjectId,
    /// The seam's values.
    view: SeamView,
    /// Its sides.
    sides: [SideGeom<'a>; 2],
    /// The piece of each side.
    pieces: [ObjectId; 2],
}

/// Every seam of `document` whose two sides read against `geometry`, in object order.
fn read_seams<'a>(document: &Document, geometry: &'a PatternGeometry) -> Vec<ReadSeam<'a>> {
    document
        .objects_of_kind(&SewingKinds::new().seam)
        .filter_map(|object| {
            let view = SeamView::read(object).ok()?;
            let [a, b] = view.sides;
            let pieces = [
                geometry.owner(a.contour)?.piece,
                geometry.owner(b.contour)?.piece,
            ];
            let sides = [SideGeom::read(geometry, &a)?, SideGeom::read(geometry, &b)?];
            Some(ReadSeam {
                seam: object.id(),
                view,
                sides,
                pieces,
            })
        })
        .collect()
}

/// Whether the lengths of `sides` are nearly equal.
fn nearly_equal(sides: &[SideGeom<'_>; 2]) -> bool {
    let [a, b] = sides.map(|side| side.length_mm());
    (a - b).abs() <= NEARLY_EQUAL * a.min(b)
}

/// The shares of `side`'s length, ascending, of those of `points` that lie on it more than
/// `ON_SIDE_MM` from both its ends.
fn inner_shares(side: &SideGeom<'_>, points: &[DVec2]) -> Vec<f64> {
    let length_mm = side.length_mm();
    let mut shares: Vec<f64> = points
        .iter()
        .filter_map(|&point| {
            let (share, distance_mm) = side.closest(point);
            let from_end_mm = share.min(1.0 - share) * length_mm;
            (distance_mm <= ON_SIDE_MM && from_end_mm > ON_SIDE_MM).then_some(share)
        })
        .collect();
    shares.sort_by(f64::total_cmp);
    shares
}

/// The largest sample distance of each edge that is finer than its piece, millimetres.
///
/// An edge of the longer side of a seam whose sides are not nearly equal gets the longer length
/// over three times the number of parts that the sampling of the shorter side's piece cuts the
/// shorter side into. An edge in several seams takes the smallest. Only the particle distances of
/// the pieces are read, so the order of the seams does not matter.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::edge_samples;
///
/// let document = Document::new();
/// assert!(edge_samples(&document, &PatternGeometry::build(&document)).is_empty());
/// ```
pub fn edge_samples(document: &Document, geometry: &PatternGeometry) -> BTreeMap<ObjectId, f64> {
    let mut finer: BTreeMap<ObjectId, f64> = BTreeMap::new();
    for seam in read_seams(document, geometry) {
        if nearly_equal(&seam.sides) {
            continue;
        }
        let [a, b] = seam.sides.map(|side| side.length_mm());
        let (long, short) = if a > b { (0, 1) } else { (1, 0) };
        let distances = seam
            .pieces
            .map(|piece| particle_distance_of(document, piece));
        let (Some(long_mm), Some(short_mm)) = (distances[long], distances[short]) else {
            continue;
        };
        let short = seam.sides[short];
        let samples = sample_contour(short.contour(), short_mm, &BTreeMap::new());
        let parts = inner_shares(&short, &samples).len() + 1;
        let long = seam.sides[long];
        let spacing_mm = long.length_mm() / (SAMPLES_PER_TIE * parts) as f64;
        if spacing_mm >= long_mm {
            continue;
        }
        for segment in long.segments() {
            let least = finer.entry(segment).or_insert(spacing_mm);
            *least = least.min(spacing_mm);
        }
    }
    finer
}

/// The seams of `document` as a run takes them, in object order, with the index in `cloths` of
/// each end's piece. A seam with a piece that has no cloth in `cloths` is left out.
///
/// A tie's length is half the way to each of its neighbours along the shorter side.
pub(crate) fn sim_seams(
    document: &Document,
    geometry: &PatternGeometry,
    cloths: &[PieceCloth],
) -> Vec<SimSeam> {
    read_seams(document, geometry)
        .into_iter()
        .filter_map(|seam| {
            let index_of = |piece| cloths.iter().position(|cloth| cloth.piece == piece);
            let pieces = [index_of(seam.pieces[0])?, index_of(seam.pieces[1])?];
            let meshes = pieces.map(|piece| &cloths[piece].mesh);
            let [a, b] = [0, 1].map(|side| {
                let mesh = meshes[side];
                inner_shares(&seam.sides[side], &mesh.vertices[..mesh.boundary])
            });
            let [a_mm, b_mm] = seam.sides.map(|side| side.length_mm());
            let takes_a = if nearly_equal(&seam.sides) {
                a.len() >= b.len()
            } else {
                a_mm < b_mm
            };
            let mut shares = vec![0.0];
            shares.extend(if takes_a { a } else { b });
            shares.push(1.0);
            let shorter_mm = a_mm.min(b_mm);
            let ties = (0..shares.len())
                .map(|i| {
                    let before = shares[i.saturating_sub(1)];
                    let after = shares[(i + 1).min(shares.len() - 1)];
                    let ends = [0, 1].map(|side| {
                        let point = seam.sides[side].at(shares[i]).point;
                        let (corners, weights) = locate(meshes[side], point);
                        TieEnd {
                            piece: pieces[side],
                            corners,
                            weights,
                        }
                    });
                    SimTie {
                        ends,
                        length_mm: 0.5 * (after - before) * shorter_mm,
                    }
                })
                .collect();
            Some(SimSeam {
                seam: seam.seam,
                ties,
                sewn: seam.view.sewn,
                pulls_n: seam.view.pulls_n,
            })
        })
        .collect()
}

/// One place per tie on each side of each seam of `document`, in walking order, the seams in object
/// order. A seam with a piece that has no cloth in `cloths` is left out.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::seam_places;
///
/// let document = Document::new();
/// assert!(seam_places(&document, &PatternGeometry::build(&document), &[]).is_empty());
/// ```
pub fn seam_places(
    document: &Document,
    geometry: &PatternGeometry,
    cloths: &[PieceCloth],
) -> Vec<SeamPlaces> {
    sim_seams(document, geometry, cloths)
        .into_iter()
        .map(|seam| SeamPlaces {
            seam: seam.seam,
            sides: [0, 1].map(|side| {
                seam.ties
                    .iter()
                    .map(|tie| {
                        let end = tie.ends[side];
                        ClothSpotOn {
                            piece: cloths[end.piece].piece,
                            corners: end.corners,
                            weights: end.weights,
                        }
                    })
                    .collect()
            }),
        })
        .collect()
}

/// The unit normal of the one plane that every vertex of `piece` lies within `FLAT_MM` of,
/// pointing to the positive side of its largest component; [`None`] for a piece that is not flat.
fn plane_of(piece: &SimPiece) -> Option<DVec3> {
    // The largest triangle gives the normal with the least round-off.
    let cross = piece
        .triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|v| piece.positions[v as usize]);
            (b - a).cross(c - a)
        })
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
    let normal = cross.try_normalize()?;
    let first = *piece.positions.first()?;
    let flat = piece
        .positions
        .iter()
        .all(|&p| (p - first).dot(normal).abs() <= FLAT_MM);
    flat.then(|| normal * normal[largest_axis(normal)].signum())
}

/// The first axis along which `normal` has its largest component, so that components that differ by
/// round-off alone give one answer.
fn largest_axis(normal: DVec3) -> usize {
    let most = normal.abs().max_element();
    (0..3)
        .find(|&axis| normal[axis].abs() >= most - 1e-9)
        .expect("a component is the largest")
}

/// Ripples each flat piece of a group of seamed pieces that has a seam not yet sewn: cloth in one
/// exact plane cannot buckle.
///
/// Each vertex moves along the plane's normal by `RIPPLE_MM` times sin(u / `RIPPLE_U_MM`) times
/// cos(v / `RIPPLE_V_MM`), where u and v are its world position along two axes of the plane that
/// depend on the normal alone, so parallel layers ripple alike and do not meet.
pub(crate) fn ripple(pieces: &mut [SimPiece], seams: &[SimSeam]) {
    let label = group_labels(seams, pieces.len());
    let unsewn: BTreeSet<usize> = seams
        .iter()
        .filter(|seam| !seam.sewn)
        .filter_map(|seam| seam.ties.first())
        .map(|tie| label[tie.ends[0].piece])
        .collect();
    for (index, piece) in pieces.iter_mut().enumerate() {
        if !unsewn.contains(&label[index]) {
            continue;
        }
        let Some(normal) = plane_of(piece) else {
            continue;
        };
        let along = DVec3::AXES[(largest_axis(normal) + 1) % 3];
        let u_axis = (along - normal * along.dot(normal)).normalize();
        let v_axis = normal.cross(u_axis);
        for position in &mut piece.positions {
            let u = position.dot(u_axis) / RIPPLE_U_MM;
            let v = position.dot(v_axis) / RIPPLE_V_MM;
            *position += normal * (RIPPLE_MM * u.sin() * v.cos());
        }
    }
}
