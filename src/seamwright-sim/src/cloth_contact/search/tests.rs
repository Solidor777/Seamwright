// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pair search against a search of every element pair.

use std::collections::BTreeSet;

use glam::{DMat3, DVec2, DVec3, EulerRot, dvec2, dvec3};

use super::super::accd::{CcdParams, edge_edge_ccd, point_triangle_ccd};
use super::super::distance::{
    edge_edge_distance_coeff_unclassified, point_triangle_distance_coeff_unclassified,
};
use super::super::grid::Aabb;
use super::super::proximity::{Around, edge_edge, point_edge, point_face, point_point};
use super::super::{
    ClothContact, ContactPair, GAP_FLOOR_M, GAP_REDUCTION, LOOK_AHEAD, SWEEP_MAX_ITERATIONS,
};
use super::{ELEMENTS_PER_TASK, SWEEP_ROUNDING_M, edge_crosses_triangle};
use crate::fixtures::in_pools;
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};

/// The collision thickness used by the tests, metres.
const THICKNESS_M: f64 = 0.002;

/// The mesh of a rectangle with a corner at the origin, millimetres.
fn rectangle(width_mm: f64, height_mm: f64, particle_mm: f64) -> PieceMesh {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(width_mm, 0.0),
            dvec2(width_mm, height_mm),
            dvec2(0.0, height_mm),
        ],
        holes: vec![],
        lines: vec![],
    };
    mesh_rings(&rings, particle_mm).unwrap()
}

/// The contact data and the positions of pieces meshed from `meshes`, each vertex placed by the
/// function next to its mesh (millimetres to metres), every piece a piece of its own.
fn scene(meshes: &[(&PieceMesh, &dyn Fn(DVec2) -> DVec3)]) -> (ClothContact, Vec<DVec3>) {
    let mut triangles = Vec::new();
    let mut rest = Vec::new();
    let mut piece_of = Vec::new();
    let mut x = Vec::new();
    for (piece, (mesh, place)) in meshes.iter().enumerate() {
        let shift = rest.len() as u32;
        triangles.extend(mesh.triangles.iter().map(|t| t.map(|v| v + shift)));
        rest.extend(mesh.vertices.iter().map(|p| dvec3(p.x, p.y, 0.0) * 1e-3));
        piece_of.extend(mesh.vertices.iter().map(|_| piece as u32));
        x.extend(mesh.vertices.iter().map(|&p| place(p) * 1e-3));
    }
    let mut edge_set = BTreeSet::new();
    for t in &triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge_set.insert([a.min(b), a.max(b)]);
        }
    }
    let edges = edge_set.into_iter().collect();
    (
        ClothContact::new(triangles, edges, rest, piece_of, THICKNESS_M),
        x,
    )
}

/// The pair as numbers that compare exactly: vertices, count, the bits of the weights and of the
/// multiplicity.
type Key = ([u32; 4], usize, [u64; 4], u64);

/// The exact-comparison form of `pair`.
fn key(pair: &ContactPair) -> Key {
    (
        pair.vertices,
        pair.count,
        pair.weights.map(f64::to_bits),
        pair.multiplicity.to_bits(),
    )
}

/// Every pair of elements tested in the order of the search, with no grid.
fn every_pair(contact: &ClothContact, x: &[DVec3]) -> Vec<ContactPair> {
    let (offset, width) = (contact.closest_m(), contact.barrier_width_m());
    let mut out = Vec::new();
    let none: &[u32] = &[];
    for v in 0..x.len() as u32 {
        for triangle in &contact.triangles {
            if !contact.excluded(&[v], triangle) {
                out.extend(point_face(v, *triangle, x, offset, width));
            }
        }
        for (e, edge) in contact.edges.iter().enumerate() {
            if !contact.excluded(&[v], edge) {
                out.extend(point_edge(
                    v,
                    *edge,
                    &contact.edge_triangles[e],
                    &contact.triangles,
                    x,
                    offset,
                    width,
                ));
            }
        }
        for u in 0..v {
            if !contact.excluded(&[v], &[u]) {
                let around = Around {
                    edges: contact.vertex_edges.get(u as usize).map_or(none, |l| l),
                    faces: contact.vertex_triangles.get(u as usize).map_or(none, |l| l),
                    all_edges: &contact.edges,
                    all_faces: &contact.triangles,
                };
                out.extend(point_point(v, u, &around, x, offset, width));
            }
        }
    }
    for (e, edge) in contact.edges.iter().enumerate() {
        for other in &contact.edges[e + 1..] {
            if !contact.excluded(edge, other) {
                out.extend(edge_edge(*edge, *other, x, offset, width));
            }
        }
    }
    out
}

/// The kind of a pair, from its vertex count and weights: a vertex pair has two, a vertex and an
/// edge three, a vertex and a triangle four with the first weight 1, and two edges four with the
/// first weight below 1.
fn kind_of(pair: &ContactPair) -> &'static str {
    match (pair.count, pair.weights[0] == 1.0) {
        (2, _) => "vertex-vertex",
        (3, _) => "vertex-edge",
        (4, true) => "vertex-triangle",
        _ => "edge-edge",
    }
}

/// The two squares of the first two scenes: a lower one flat and an upper one `shift_mm` to the
/// side, 1.5 mm higher.
fn two_squares(shift_mm: f64) -> (ClothContact, Vec<DVec3>) {
    let mesh = rectangle(60.0, 60.0, 10.0);
    scene(&[
        (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
        (&mesh, &move |p| dvec3(p.x + shift_mm, 1.5, p.y)),
    ])
}

#[test]
fn find_pairs_matches_a_search_of_every_element_pair() {
    // Pass: in each of three scenes (two squares 1.5 mm apart, the same with the upper one shifted
    // 3 mm sideways, and one strip folded so its halves lie 1.5 mm apart) the pairs found equal,
    // element for element and bit for bit, those of a loop over every combination, every scene
    // holds pairs, and the four kinds (vertex-vertex, vertex-edge, vertex-triangle, edge-edge)
    // all occur across the scenes.
    let strip = rectangle(20.0, 60.0, 10.0);
    let folded = scene(&[(&strip, &|p| {
        if p.y > 30.0 {
            dvec3(p.x, 1.5, 60.0 - p.y)
        } else {
            dvec3(p.x, 0.0, p.y)
        }
    })]);
    let scenes = [two_squares(0.0), two_squares(3.0), folded];
    let mut kinds = BTreeSet::new();
    for (i, (contact, x)) in scenes.iter().enumerate() {
        let found: Vec<Key> = contact.find_pairs(x).iter().map(key).collect();
        let want: Vec<Key> = every_pair(contact, x).iter().map(key).collect();
        assert_eq!(found, want, "scene {i}");
        assert!(!found.is_empty(), "scene {i}");
        for pair in contact.find_pairs(x) {
            kinds.insert(kind_of(&pair));
        }
    }
    assert_eq!(
        kinds,
        BTreeSet::from([
            "edge-edge",
            "vertex-edge",
            "vertex-triangle",
            "vertex-vertex"
        ])
    );
}

#[test]
fn find_pairs_skips_elements_with_non_finite_positions() {
    // Pass: with one vertex of the first scene at NaN, the search does not panic, finds pairs, and
    // none of them holds that vertex.
    let (contact, mut x) = two_squares(0.0);
    let bad = 20;
    x[bad] = DVec3::NAN;
    let pairs = contact.find_pairs(&x);
    assert!(!pairs.is_empty());
    assert!(
        pairs
            .iter()
            .all(|p| !p.vertices[..p.count].contains(&(bad as u32)))
    );
}

#[test]
fn flat_cloth_within_one_piece_finds_no_pair() {
    // Pass: one flat 60 mm square meshed at 5 mm gives an empty list.
    let mesh = rectangle(60.0, 60.0, 5.0);
    let (contact, x) = scene(&[(&mesh, &|p| dvec3(p.x, p.y, 0.0))]);
    assert!(contact.find_pairs(&x).is_empty());
}

/// The smallest vertex-triangle and edge-edge distance at `x` (metres) between elements of
/// different pieces, by a loop over every such pair, metres.
fn smallest_gap_between_pieces(contact: &ClothContact, x: &[DVec3]) -> f64 {
    let piece = |v: u32| contact.piece_of[v as usize];
    let mut smallest = f64::INFINITY;
    for (v, &p) in x.iter().enumerate() {
        for t in &contact.triangles {
            if piece(v as u32) != piece(t[0]) {
                let [t0, t1, t2] = t.map(|i| x[i as usize]);
                let c = point_triangle_distance_coeff_unclassified(p, t0, t1, t2);
                smallest = smallest.min(p.distance(t0 * c.x + t1 * c.y + t2 * c.z));
            }
        }
    }
    for (e, a) in contact.edges.iter().enumerate() {
        for b in &contact.edges[e + 1..] {
            if piece(a[0]) != piece(b[0]) {
                let [a0, a1, b0, b1] = [a[0], a[1], b[0], b[1]].map(|i| x[i as usize]);
                let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
                smallest = smallest.min((a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w));
            }
        }
    }
    smallest
}

/// Two 60 mm squares meshed at 10 mm, the lower flat at height 0 and the upper `gap_mm` above
/// it, with the move `upper_move_mm` of every upper vertex (the lower ones stay); metres.
fn stacked_squares(gap_mm: f64, upper_move_mm: DVec3) -> (ClothContact, Vec<DVec3>, Vec<DVec3>) {
    let mesh = rectangle(60.0, 60.0, 10.0);
    let (contact, x) = scene(&[
        (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
        (&mesh, &move |p| dvec3(p.x, gap_mm, p.y)),
    ]);
    let dx = (0..x.len())
        .map(|v| {
            if v < mesh.vertices.len() {
                DVec3::ZERO
            } else {
                upper_move_mm * 1e-3
            }
        })
        .collect();
    (contact, x, dx)
}

#[test]
fn the_fraction_keeps_every_pair_farther_than_closest() {
    // Pass: two 60 mm squares 5 mm apart, the upper moving 12 mm down, give a fraction above 0;
    // after moving by it, every vertex-triangle and edge-edge distance between the squares is
    // above `closest_m`.
    let (contact, x, dx) = stacked_squares(5.0, dvec3(0.0, -12.0, 0.0));
    let fraction = contact.sweep_fraction(&x, &dx);
    assert!(fraction > 0.0, "fraction {fraction}");
    let moved: Vec<DVec3> = x.iter().zip(&dx).map(|(p, d)| *p + fraction * *d).collect();
    let gap = smallest_gap_between_pieces(&contact, &moved);
    assert!(
        gap > contact.closest_m(),
        "fraction {fraction}, gap {gap} m"
    );
}

#[test]
fn a_move_with_no_pair_nearby_gives_exactly_one() {
    // Pass: the two squares 100 mm apart, the upper moving 12 mm down, give exactly 1.0.
    let (contact, x, dx) = stacked_squares(100.0, dvec3(0.0, -12.0, 0.0));
    assert_eq!(contact.sweep_fraction(&x, &dx), 1.0);
}

#[test]
fn a_pair_already_within_closest_gives_zero() {
    // Pass: the two squares 0.8 mm apart, the upper moving 0.1 mm sideways, give 0.0.
    let (contact, x, dx) = stacked_squares(0.8, dvec3(0.1, 0.0, 0.0));
    assert_eq!(contact.sweep_fraction(&x, &dx), 0.0);
}

#[test]
fn squeezed_cloth_stays_above_the_closest_distance_and_can_part() {
    // Pass: two parallel 60 mm squares, turned, about 3 m from the origin and 10 um more than the
    // closest distance apart, the upper one moved 1 mm towards the lower 40 times, each by the
    // share the swept check allows from where the last ended: after each, every vertex-triangle and
    // edge-edge distance between them is above the closest distance, and a move of 1 mm apart is
    // allowed in full.
    let mesh = rectangle(60.0, 60.0, 10.0);
    let turn = DMat3::from_euler(EulerRot::XYZ, 0.3, 0.4, 0.2);
    let place =
        |p: DVec2, up_mm: f64| turn * dvec3(p.x, up_mm, p.y) + dvec3(3000.0, 2000.0, 1000.0);
    let apart_mm = THICKNESS_M / 2.0 * 1e3 + 0.01;
    let (contact, mut x) = scene(&[
        (&mesh, &|p| place(p, 0.0)),
        (&mesh, &|p| place(p, apart_mm)),
    ]);
    let press: Vec<DVec3> = (0..x.len())
        .map(|v| {
            if v < mesh.vertices.len() {
                DVec3::ZERO
            } else {
                turn * dvec3(0.0, -0.001, 0.0)
            }
        })
        .collect();
    let part: Vec<DVec3> = press.iter().map(|&d| -d).collect();
    for n in 0..40 {
        let share = contact.sweep_fraction(&x, &press);
        for (x, d) in x.iter_mut().zip(&press) {
            *x += share * *d;
        }
        let above = smallest_gap_between_pieces(&contact, &x) - contact.closest_m();
        assert!(above > 0.0, "press {n}: {above} m above the closest");
        assert_eq!(contact.sweep_fraction(&x, &part), 1.0, "press {n}: parting");
    }
}

#[test]
fn a_segment_through_a_triangle_crosses_and_one_beside_it_does_not() {
    // Pass: a segment through the inside of a triangle crosses it; a parallel segment beside the
    // triangle does not; a segment lying in the triangle's plane, from its inside to past an edge,
    // does not.
    let triangle = [
        dvec3(0.0, 0.0, 0.0),
        dvec3(0.01, 0.0, 0.0),
        dvec3(0.0, 0.0, 0.01),
    ];
    let through = (dvec3(0.002, 0.001, 0.002), dvec3(0.002, -0.001, 0.002));
    let beside = (dvec3(0.02, 0.001, 0.002), dvec3(0.02, -0.001, 0.002));
    let in_plane = (dvec3(0.002, 0.0, 0.002), dvec3(0.02, 0.0, 0.002));
    assert!(edge_crosses_triangle(through.0, through.1, triangle));
    assert!(!edge_crosses_triangle(beside.0, beside.1, triangle));
    assert!(!edge_crosses_triangle(in_plane.0, in_plane.1, triangle));
}

#[test]
fn crossing_count_finds_a_piece_pushed_through_another() {
    // Pass: the upper square moved to 5 mm below the lower one, with its far corner pulled up
    // through the lower one to 5.3 mm above it, gives a count above 0; the two flat squares 1.5 mm
    // apart give 0.
    let mesh = rectangle(60.0, 60.0, 10.0);
    let (contact, x) = scene(&[
        (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
        (&mesh, &|p| {
            let rise = (p.x + p.y - 80.0).max(0.0) * 0.26;
            dvec3(p.x, -5.1 + rise, p.y)
        }),
    ]);
    assert!(contact.crossing_count(&x) > 0);
    let (contact, x) = two_squares(0.0);
    assert_eq!(contact.crossing_count(&x), 0);
}

#[test]
fn two_pieces_in_one_plane_are_linked_where_they_overlap() {
    // Pass: two 60 mm squares in one plane, overlapping by half, have linked vertices after the
    // scan, and no pair found afterwards holds two vertices linked with each other.
    let mesh = rectangle(60.0, 60.0, 10.0);
    let (mut contact, x) = scene(&[
        (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
        (&mesh, &|p| dvec3(p.x + 30.0, 0.0, p.y)),
    ]);
    contact.scan_start(&x);
    assert!(contact.link_count() > 0);
    for pair in contact.find_pairs(&x) {
        let vertices = &pair.vertices[..pair.count];
        for (k, &a) in vertices.iter().enumerate() {
            for &b in &vertices[k + 1..] {
                let link = (a.min(b), a.max(b));
                assert!(contact.links.binary_search(&link).is_err(), "{vertices:?}");
            }
        }
    }
}

#[test]
fn a_strip_folded_through_itself_is_linked_where_it_crosses() {
    // Pass: a strip whose far half runs down through its near half has crossing edges before the
    // scan and none after it, since the crossing elements are then left out of contact.
    let strip = rectangle(20.0, 60.0, 10.0);
    let (mut contact, x) = scene(&[(&strip, &|p| {
        if p.y > 30.0 {
            dvec3(p.x, 4.5 - (p.y - 30.0) / 3.0, 60.0 - p.y)
        } else {
            dvec3(p.x, 0.0, p.y)
        }
    })]);
    assert!(contact.crossing_count(&x) > 0);
    contact.scan_start(&x);
    assert_eq!(contact.crossing_count(&x), 0);
}

#[test]
fn pieces_farther_apart_than_closest_are_not_linked() {
    // Pass: two parallel squares 1.5 mm apart, farther than the barrier's offset of 1 mm, give no
    // linked vertices.
    let (mut contact, x) = two_squares(0.0);
    contact.scan_start(&x);
    assert_eq!(contact.link_count(), 0);
}

/// The swept check's share of the move `dx` from `x` (metres) by a loop over every
/// vertex-triangle and edge-edge pair the pair rules keep, taking those whose boxes over the move,
/// grown by half the floored offset on each side, overlap.
fn every_sweep(contact: &ClothContact, x: &[DVec3], dx: &[DVec3]) -> f64 {
    let closest = contact.closest_m();
    let margin = closest + GAP_FLOOR_M;
    let next: Vec<DVec3> = x.iter().zip(dx).map(|(p, d)| *p + *d).collect();
    let bounds = |element: &[u32]| {
        let points: Vec<DVec3> = element
            .iter()
            .map(|&v| v as usize)
            .flat_map(|v| [x[v], x[v] + LOOK_AHEAD * dx[v]])
            .collect();
        Aabb::around(&points, margin)
    };
    let params = CcdParams {
        line_search_max_t: LOOK_AHEAD,
        ccd_reduction: GAP_REDUCTION,
        ccd_max_iter: SWEEP_MAX_ITERATIONS,
    };
    // None for a pair within the offset, which allows no move.
    let offset = |d0: f64| (d0 > closest).then(|| (d0 - SWEEP_ROUNDING_M).clamp(closest, margin));
    let mut toi = LOOK_AHEAD;
    for v in 0..x.len() {
        for t in &contact.triangles {
            if contact.excluded(&[v as u32], t) || !bounds(&[v as u32]).overlaps(&bounds(t)) {
                continue;
            }
            let [t0, t1, t2] = t.map(|i| x[i as usize]);
            let c = point_triangle_distance_coeff_unclassified(x[v], t0, t1, t2);
            toi = toi.min(point_triangle_ccd(
                [x[v], next[v]],
                [t0, t1, t2],
                t.map(|i| next[i as usize]),
                match offset(x[v].distance(t0 * c.x + t1 * c.y + t2 * c.z)) {
                    Some(offset) => offset,
                    None => return 0.0,
                },
                &params,
            ));
        }
    }
    for (e, a) in contact.edges.iter().enumerate() {
        for b in &contact.edges[e + 1..] {
            if contact.excluded(a, b) || !bounds(a).overlaps(&bounds(b)) {
                continue;
            }
            let ends = [a[0], a[1], b[0], b[1]];
            let [a0, a1, b0, b1] = ends.map(|i| x[i as usize]);
            let c = edge_edge_distance_coeff_unclassified(a0, a1, b0, b1);
            toi = toi.min(edge_edge_ccd(
                [a0, a1, b0, b1],
                ends.map(|i| next[i as usize]),
                match offset((a0 * c.x + a1 * c.y).distance(b0 * c.z + b1 * c.w)) {
                    Some(offset) => offset,
                    None => return 0.0,
                },
                &params,
            ));
        }
    }
    (toi / LOOK_AHEAD).min(1.0)
}

/// The lower corner of the first vertex's box in the candidate set at hand, which changes only
/// when a set is built from other positions.
fn built_from(contact: &ClothContact) -> DVec3 {
    let set = contact.candidates.lock().unwrap();
    set.as_ref().unwrap().reach.vertices[0].min
}

#[test]
fn a_candidate_set_in_use_gives_the_results_of_a_search_of_every_pair() {
    // Pass: on a folded strip with a square 1.5 mm above it, the pairs found and the swept share
    // of a downward move of the square equal, bit for bit, those of loops over every element pair:
    // at the start, after one vertex moves 1 mm and after all move 200 mm together (both with the
    // candidate set built at the start), and after one vertex moves 30 mm up (with a new one). At
    // each of them pairs are found and the move is cut.
    let strip = rectangle(40.0, 120.0, 10.0);
    let square = rectangle(40.0, 40.0, 10.0);
    let (mut contact, start) = scene(&[
        (&strip, &|p| {
            if p.y > 60.0 {
                dvec3(p.x, 1.5, 120.0 - p.y)
            } else {
                dvec3(p.x, 0.0, p.y)
            }
        }),
        (&square, &|p| dvec3(p.x + 3.0, 3.0, p.y + 3.0)),
    ]);
    // The fold brings elements within the offset at its crease; the scan leaves them out.
    contact.scan_start(&start);
    let dx: Vec<DVec3> = (0..start.len())
        .map(|v| {
            if v < strip.vertices.len() {
                DVec3::ZERO
            } else {
                dvec3(0.0, -0.001, 0.0)
            }
        })
        .collect();
    let mut x = start.clone();
    let check = |x: &[DVec3], call: &str| {
        let found: Vec<Key> = contact.find_pairs(x).iter().map(key).collect();
        let want: Vec<Key> = every_pair(&contact, x).iter().map(key).collect();
        assert_eq!(found, want, "{call}");
        assert!(!found.is_empty(), "{call}");
        let fraction = contact.sweep_fraction(x, &dx);
        assert_eq!(
            fraction.to_bits(),
            every_sweep(&contact, x, &dx).to_bits(),
            "{call}"
        );
        assert!(
            fraction > 0.0 && fraction < 1.0,
            "{call}: fraction {fraction}"
        );
    };
    check(&x, "start");
    let first = built_from(&contact);
    let last = x.len() - 1;
    x[last] += dvec3(0.001, 0.0, 0.0);
    check(&x, "one vertex 1 mm");
    for p in &mut x {
        *p += dvec3(0.1, 0.2, 0.0);
    }
    check(&x, "all 200 mm");
    assert_eq!(built_from(&contact), first);
    x[last] += dvec3(0.0, 0.03, 0.0);
    check(&x, "one vertex 30 mm");
    assert_ne!(built_from(&contact), first);
}

#[test]
fn the_search_and_the_swept_check_do_not_depend_on_the_worker_count() {
    // Pass: two squares 1.5 mm apart with vertices for two tasks and more, the upper moving 1 mm
    // down, give the same pairs and the same share, bit for bit, in pools of one, two and seven
    // threads; there are pairs and the move is cut.
    let runs = in_pools(|| {
        let mesh = rectangle(460.0, 460.0, 10.0);
        let (contact, x) = scene(&[
            (&mesh, &|p| dvec3(p.x, 0.0, p.y)),
            (&mesh, &|p| dvec3(p.x + 3.0, 1.5, p.y)),
        ]);
        assert!(x.len() >= 2 * ELEMENTS_PER_TASK, "{} vertices", x.len());
        let dx: Vec<DVec3> = (0..x.len())
            .map(|v| {
                if v < mesh.vertices.len() {
                    DVec3::ZERO
                } else {
                    dvec3(0.0, -0.001, 0.0)
                }
            })
            .collect();
        let pairs: Vec<Key> = contact.find_pairs(&x).iter().map(key).collect();
        (pairs, contact.sweep_fraction(&x, &dx).to_bits())
    });
    assert!(!runs[0].0.is_empty());
    assert!(f64::from_bits(runs[0].1) < 1.0);
    assert!(runs.iter().all(|run| *run == runs[0]));
}
