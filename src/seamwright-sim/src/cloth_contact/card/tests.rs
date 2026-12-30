// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pair search and the swept check on a graphics card.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DMat3, DVec2, DVec3, dvec2, dvec3};

use super::super::accd::{edge_edge_squared_dist, point_triangle_squared_dist};
use super::super::{ClothContact, ContactPair};
use super::{CardContact, near_lists};
use crate::fixtures::in_pools;
use crate::linear::card::tests::shared_device;
use crate::linear::card::{CardRun, GraphicsCard};
use crate::mesh::{PieceMesh, PieceRings, mesh_rings};
use crate::solver::ContactGeometry;

/// The collision thickness used by the tests, metres.
const THICKNESS_M: f64 = 0.002;

/// A pair as numbers that compare exactly: the used vertices and the bits of their weights, the
/// bits of the multiplicity and the friction flag.
pub(crate) fn pair_key(pair: &ContactPair) -> (Vec<u32>, Vec<u64>, u64, bool) {
    (
        pair.vertices[..pair.count].to_vec(),
        pair.weights[..pair.count]
            .iter()
            .map(|w| w.to_bits())
            .collect(),
        pair.multiplicity.to_bits(),
        pair.friction,
    )
}

/// A run on the tests' shared device.
pub(crate) fn shared_run() -> Arc<CardRun> {
    let card = Arc::new(GraphicsCard::of(shared_device()));
    Arc::new(CardRun::new(card))
}

/// The mesh of a square of side `side_mm` at a particle distance of 20 mm.
fn square(side_mm: f64) -> PieceMesh {
    let rings = PieceRings {
        outline: vec![
            dvec2(0.0, 0.0),
            dvec2(side_mm, 0.0),
            dvec2(side_mm, side_mm),
            dvec2(0.0, side_mm),
        ],
        holes: vec![],
        lines: vec![],
    };
    mesh_rings(&rings, 20.0).unwrap()
}

/// The contact data of one piece per entry of `places`, each a copy of `mesh`, with the vertex
/// positions (metres) that the entry gives for the pattern points (millimetres).
fn scene(mesh: &PieceMesh, places: &[&dyn Fn(DVec2) -> DVec3]) -> (ClothContact, Vec<DVec3>) {
    let mut triangles = Vec::new();
    let mut rest = Vec::new();
    let mut piece_of = Vec::new();
    let mut x = Vec::new();
    for (piece, place) in places.iter().enumerate() {
        let shift = rest.len() as u32;
        triangles.extend(mesh.triangles.iter().map(|t| t.map(|v| v + shift)));
        rest.extend(mesh.vertices.iter().map(|p| dvec3(p.x, p.y, 0.0) * 1e-3));
        piece_of.extend(mesh.vertices.iter().map(|_| piece as u32));
        x.extend(mesh.vertices.iter().map(|&p| place(p)));
    }
    let mut edges = BTreeSet::new();
    for t in &triangles {
        for k in 0..3 {
            let (a, b): (u32, u32) = (t[k], t[(k + 1) % 3]);
            edges.insert([a.min(b), a.max(b)]);
        }
    }
    let edges = edges.into_iter().collect();
    (
        ClothContact::new(triangles, edges, rest, piece_of, THICKNESS_M),
        x,
    )
}

/// The turn of 30 degrees about each axis.
fn turn() -> DMat3 {
    let angle = 30.0_f64.to_radians();
    DMat3::from_rotation_z(angle) * DMat3::from_rotation_y(angle) * DMat3::from_rotation_x(angle)
}

/// The point of the turned plane for the pattern point `p` (millimetres), `height_m` above it
/// along its normal, metres.
fn turned(p: DVec2, height_m: f64) -> DVec3 {
    turn() * dvec3(p.x * 1e-3, height_m, p.y * 1e-3)
}

#[test]
fn pairs_at_the_edge_of_the_reach_are_found_far_from_the_middle() {
    // Pass: two parallel 200 mm squares 10 nm less than the reach apart, turned 30 degrees about
    // each axis, with a third 6 m away so that coordinates from the middle are about 3 m, give on
    // the card the pairs of the processor's search, and at least one.
    let mesh = square(200.0);
    let apart = THICKNESS_M - 10.0e-9;
    let (contact, x) = scene(
        &mesh,
        &[&|p| turned(p, 0.0), &move |p| turned(p, apart), &|p| {
            turned(p, 0.0) + dvec3(6.0, 0.0, 0.0)
        }],
    );
    let run = shared_run();
    let found = CardContact::new(Arc::clone(&run)).pairs(&contact, &x);
    assert!(run.failure().is_none(), "{:?}", run.failure());
    let want: Vec<_> = contact.find_pairs(&x).iter().map(pair_key).collect();
    assert!(!want.is_empty());
    assert_eq!(found.iter().map(pair_key).collect::<Vec<_>>(), want);
}

#[test]
fn a_list_longer_than_its_buffer_gives_the_same_pairs() {
    // Pass: two parallel 200 mm squares 1.5 mm apart, searched again after the pair list is cut
    // to one pair, give the pairs of the processor's search, and more than one.
    let mesh = square(200.0);
    let (contact, x) = scene(&mesh, &[&|p| turned(p, 0.0), &|p| turned(p, 1.5e-3)]);
    let run = shared_run();
    let mut card = CardContact::new(Arc::clone(&run));
    // The buffers are built by the first search.
    card.pairs(&contact, &x);
    card.set_pair_capacity(1);
    let found = card.pairs(&contact, &x);
    assert!(run.failure().is_none(), "{:?}", run.failure());
    let want: Vec<_> = contact.find_pairs(&x).iter().map(pair_key).collect();
    assert!(want.len() > 1);
    assert_eq!(found.iter().map(pair_key).collect::<Vec<_>>(), want);
}

/// The smallest vertex-triangle and edge-edge distance between the first two pieces of
/// `contact` at `x`, metres, each of them holding `sheet` vertices.
fn smallest_distance(contact: &ClothContact, x: &[DVec3], sheet: usize) -> f64 {
    let lower = |v: u32| (v as usize) < sheet;
    let other_sheet = |v: u32, w: u32| lower(v) != lower(w) && (w as usize) < 2 * sheet;
    let mut smallest = f64::INFINITY;
    for v in 0..2 * sheet as u32 {
        for t in contact.triangles.iter().filter(|t| other_sheet(v, t[0])) {
            let [a, b, c] = t.map(|i| x[i as usize]);
            let squared = point_triangle_squared_dist(&[x[v as usize], a, b, c]);
            smallest = smallest.min(squared.sqrt());
        }
    }
    for edge in contact.edges.iter().filter(|e| lower(e[0])) {
        for other in contact.edges.iter().filter(|e| other_sheet(edge[0], e[0])) {
            let [a, b] = edge.map(|i| x[i as usize]);
            let [c, d] = other.map(|i| x[i as usize]);
            smallest = smallest.min(edge_edge_squared_dist(&[a, b, c, d]).sqrt());
        }
    }
    smallest
}

/// Two 200 mm squares of `mesh` turned by `turn`, the second `apart` metres above the first, and a
/// third 6 m away, so that the two lie about 3 m from the middle of the cloth; with the move that
/// takes the second square `up` metres along the first one's normal.
fn sheets_far_from_the_middle(
    mesh: &PieceMesh,
    apart: f64,
    up: f64,
) -> (ClothContact, Vec<DVec3>, Vec<DVec3>) {
    let (contact, x) = scene(
        mesh,
        &[&|p| turned(p, 0.0), &move |p| turned(p, apart), &|p| {
            turned(p, 0.0) + dvec3(6.0, 0.0, 0.0)
        }],
    );
    let sheet = mesh.vertices.len();
    let along = turn() * dvec3(0.0, up, 0.0);
    let dx = (0..x.len())
        .map(|v| {
            if (sheet..2 * sheet).contains(&v) {
                along
            } else {
                DVec3::ZERO
            }
        })
        .collect();
    (contact, x, dx)
}

#[test]
fn two_sheets_pressed_together_keep_the_smallest_gap() {
    // Pass: two parallel 200 mm squares 10 um more than the closest distance apart, about 3 m from
    // the middle of the cloth, the upper one moved 1 mm towards the lower 20 times, each from where
    // the last ended: after the first safe share every vertex-triangle and edge-edge distance
    // between them is more than 2 um above the closest distance, after each it is above the
    // closest distance and no edge crosses a triangle, and then a move of 1 mm apart is allowed in
    // full.
    let mesh = square(200.0);
    let sheet = mesh.vertices.len();
    let apart = THICKNESS_M / 2.0 + 10.0e-6;
    let (contact, mut x, press) = sheets_far_from_the_middle(&mesh, apart, -1.0e-3);
    let run = shared_run();
    let mut card = CardContact::new(Arc::clone(&run));
    for n in 0..20 {
        let share = card.safe_share(&contact, &x, &press);
        assert!(run.failure().is_none(), "{:?}", run.failure());
        for (x, d) in x.iter_mut().zip(&press) {
            *x += share * *d;
        }
        let above = smallest_distance(&contact, &x, sheet) - contact.closest_m();
        let least = if n == 0 { 2.0e-6 } else { 0.0 };
        assert!(above > least, "press {n}: {above} m above the closest");
        assert_eq!(contact.crossing_count(&x), 0, "press {n}");
    }
    let part: Vec<DVec3> = press.iter().map(|&d| -d).collect();
    assert_eq!(card.safe_share(&contact, &x, &part), 1.0);
    assert!(run.failure().is_none(), "{:?}", run.failure());
}

#[test]
fn a_pair_as_close_as_the_processor_leaves_it_can_part() {
    // Pass: two parallel 200 mm squares 1 nm more than the closest distance apart, about 3 m from
    // the middle of the cloth, are allowed the whole of a move of 1 mm apart.
    let mesh = square(200.0);
    let apart = THICKNESS_M / 2.0 + 1.0e-9;
    let (contact, x, part) = sheets_far_from_the_middle(&mesh, apart, 1.0e-3);
    assert!(smallest_distance(&contact, &x, mesh.vertices.len()) > contact.closest_m());
    let run = shared_run();
    let share = CardContact::new(Arc::clone(&run)).safe_share(&contact, &x, &part);
    assert!(run.failure().is_none(), "{:?}", run.failure());
    assert_eq!(share, 1.0);
}

#[test]
fn after_a_failure_the_contact_work_lets_go_of_the_card() {
    // Pass: once the run's card has failed, the next call drops the buffers, which hold the
    // device, and the table, and a search and a swept check give the processor's answers and
    // build neither.
    let mesh = square(100.0);
    let (contact, x) = scene(&mesh, &[&|p| turned(p, 0.0), &|p| turned(p, 1.5e-3)]);
    let dx = vec![DVec3::ZERO; x.len()];
    let run = shared_run();
    let mut card = CardContact::new(Arc::clone(&run));
    card.pairs(&contact, &x);
    card.safe_share(&contact, &x, &dx);
    assert!(run.failure().is_none(), "{:?}", run.failure());
    assert!(card.buffers.is_some() && card.table.is_some());
    run.fail("lost".to_owned());
    let found = card.pairs(&contact, &x);
    assert!(card.buffers.is_none() && card.table.is_none());
    let want: Vec<_> = contact.find_pairs(&x).iter().map(pair_key).collect();
    assert_eq!(found.iter().map(pair_key).collect::<Vec<_>>(), want);
    assert_eq!(card.safe_share(&contact, &x, &dx), 1.0);
    assert!(card.buffers.is_none() && card.table.is_none());
}

#[test]
fn the_cards_list_is_ordered_the_same_in_pools_of_one_two_and_seven_threads() {
    // Pass: a fixed shuffled list of pair words of all four kinds, over a mesh with more rows than
    // two tasks take, gives equal lists in every pool.
    let mesh = square(400.0);
    let (contact, x) = scene(&mesh, &[&|p| turned(p, 0.0)]);
    let (vertices, edges) = (x.len() as u32, contact.edges.len() as u32);
    let triangles = contact.triangles.len() as u32;
    let mut pairs = Vec::new();
    for first in 0..vertices {
        for k in 0..5 {
            pairs.push([first, (first * 7 + k * 31) % triangles]);
            pairs.push([(1 << 30) | first, (first * 11 + k * 37) % edges]);
            pairs.push([(2 << 30) | first, (first * 13 + k * 41) % vertices]);
            pairs.push([(3 << 30) | first, (first * 17 + k * 43) % edges]);
        }
    }
    // A step coprime to the length visits every entry once, far from the last.
    let step = 7919;
    assert_ne!(pairs.len() % step, 0);
    let words: Vec<u32> = (0..pairs.len())
        .flat_map(|i| pairs[i * step % pairs.len()])
        .collect();
    let lists = in_pools(|| near_lists(&contact, &words, x.len()));
    assert!(lists.windows(2).all(|pair| pair[0] == pair[1]));
}
