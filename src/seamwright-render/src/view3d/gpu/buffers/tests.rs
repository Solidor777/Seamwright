// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the prepared scene buffers: the vertex and index bytes of an indexed cloth against the
//! bytes of the same cloth as a triangle list with a vertex per corner, and the recycling of sets.

use std::sync::Arc;

use glam::{DVec3, dvec3};
use seamwright_geom::{Solid, SolidShape, TriMesh};

use super::super::{
    CLOTH_COLOUR, DrawnMesh, SceneCloth, SceneLine, ScenePin, SceneSolid, View3dScene, solid_bytes,
};
use super::{
    ScenePreparer, cloth_vertex_bytes, edge_index_bytes, triangle_index_bytes, vertex_triangles,
};
use crate::fixtures::{gpu_device, in_pools};

/// A grid of `n` by `n` vertices 10 mm apart in x and z whose heights differ from vertex to
/// vertex, so no two vertex normals are alike, with two triangles per cell.
fn bumpy_grid(n: u32) -> (Vec<DVec3>, Vec<[u32; 3]>) {
    let positions = (0..n * n)
        .map(|v| {
            let (r, c) = (v / n, v % n);
            dvec3(
                10.0 * f64::from(c),
                f64::from((7 * v) % 13),
                10.0 * f64::from(r),
            )
        })
        .collect();
    let mut triangles = Vec::new();
    for r in 0..n - 1 {
        for c in 0..n - 1 {
            let v = r * n + c;
            triangles.push([v, v + 1, v + n + 1]);
            triangles.push([v, v + n + 1, v + n]);
        }
    }
    (positions, triangles)
}

/// The bytes of the cloth as a triangle list, 28 per corner: each vertex normal the normalised sum
/// of the unnormalised triangle normals around it, each corner written in full through
/// `solid_bytes`.
fn corner_bytes_oracle(positions: &[DVec3], triangles: &[[u32; 3]], colour: [f32; 3]) -> Vec<u8> {
    let mut normals = vec![DVec3::ZERO; positions.len()];
    let mut indices = Vec::with_capacity(triangles.len() * 3);
    for triangle in triangles {
        let [a, b, c] = triangle.map(|i| positions[i as usize]);
        let area_normal = (b - a).cross(c - a);
        for i in triangle {
            normals[*i as usize] += area_normal;
        }
        indices.extend_from_slice(triangle);
    }
    solid_bytes(&[DrawnMesh {
        mesh: TriMesh {
            positions: positions.to_vec(),
            normals: normals.into_iter().map(DVec3::normalize_or_zero).collect(),
            indices,
        },
        colour,
    }])
}

/// A 400 mm square cloth of two triangles with the change numbers `mesh` and `positions`.
fn cloth(mesh: u64, positions: u64, selected: bool) -> SceneCloth {
    SceneCloth {
        positions: Arc::new(vec![
            dvec3(-200.0, 0.0, 0.0),
            dvec3(200.0, 0.0, 0.0),
            dvec3(200.0, 400.0, 0.0),
            dvec3(-200.0, 400.0, 0.0),
        ]),
        positions_change: positions,
        triangles: Arc::new(vec![[0, 1, 2], [0, 2, 3]]),
        mesh_change: mesh,
        selected,
    }
}

/// A scene of one 200 mm cube with the change number `solids_change` and `cloths`.
fn scene(solids_change: u64, cloths: Vec<SceneCloth>) -> View3dScene {
    let shape = SolidShape::Cuboid {
        width: 200.0,
        height: 200.0,
        depth: 200.0,
    };
    View3dScene {
        solids: vec![SceneSolid {
            solid: Solid::new(shape, DVec3::ZERO, DVec3::ZERO, 1.0).expect("a valid cube"),
            selected: false,
        }],
        solids_change,
        cloths,
        ..View3dScene::default()
    }
}

/// Every corner of the triangle list reads the same 28 bytes through its index as the list with
/// a vertex per corner holds for it, and there is one vertex per mesh vertex.
#[test]
fn cloth_vertex_bytes_match_the_corner_bytes_of_the_triangle_list() {
    let (positions, triangles) = bumpy_grid(30);
    let around = vertex_triangles(positions.len(), &triangles);
    let vertices = cloth_vertex_bytes(&positions, &triangles, &around, CLOTH_COLOUR);
    let corners = corner_bytes_oracle(&positions, &triangles, CLOTH_COLOUR);
    assert_eq!(vertices.len(), positions.len() * 28);
    for (corner, index) in triangles.iter().flatten().enumerate() {
        let i = *index as usize;
        assert_eq!(
            vertices[i * 28..i * 28 + 28],
            corners[corner * 28..corner * 28 + 28],
            "corner {corner}"
        );
    }
}

/// A mesh of 40,000 vertices, which the loop splits into more chunks than seven threads, gives
/// the same bytes whatever the number of worker threads.
#[test]
fn cloth_vertex_bytes_are_the_same_in_pools_of_one_two_and_seven_threads() {
    let (positions, triangles) = bumpy_grid(200);
    let around = vertex_triangles(positions.len(), &triangles);
    let runs = in_pools(|| cloth_vertex_bytes(&positions, &triangles, &around, CLOTH_COLOUR));
    assert!(runs.iter().all(|run| *run == runs[0]));
}

/// The triangle indices are the corners in order; the edge indices are, per triangle, the pairs
/// of corners 0 and 1, 1 and 2, 2 and 0.
#[test]
fn the_index_lists_follow_the_triangles() {
    let triangles = [[0, 1, 2], [0, 2, 3]];
    let words = |bytes: Vec<u8>| -> Vec<u32> {
        bytes
            .chunks(4)
            .map(|b| u32::from_ne_bytes(b.try_into().unwrap()))
            .collect()
    };
    assert_eq!(words(triangle_index_bytes(&triangles)), [0, 1, 2, 0, 2, 3]);
    assert_eq!(
        words(edge_index_bytes(&triangles)),
        [0, 1, 1, 2, 2, 0, 0, 2, 2, 3, 3, 0]
    );
}

/// A scene whose lines and pins changed and whose numbers did not gets the set it had: the lines
/// and pins are not part of a set.
#[test]
fn a_scene_that_changes_only_small_things_keeps_its_set() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let first = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 1, false)]));
    let mut moved = scene(1, vec![cloth(1, 1, false)]);
    moved.lines.push(SceneLine {
        from: DVec3::ZERO,
        to: DVec3::X,
    });
    moved.pins.push(ScenePin {
        at: DVec3::Y,
        selected: false,
    });
    let second = preparer.prepare(&device, &queue, &moved);
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(preparer.set_count(), 1);
}

/// A set something still holds keeps what it was prepared for: the next scene goes to another
/// set.
#[test]
fn a_held_set_is_not_written_again() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let first = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 1, false)]));
    let second = preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, 2, false)]));
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(first.numbers(), (Some(1), vec![(Some(1), Some(1), false)]));
    assert_eq!(second.numbers(), (Some(1), vec![(Some(1), Some(2), false)]));
}

/// With every prepared set dropped before the next scene, one set serves every scene.
#[test]
fn a_set_nothing_holds_is_written_again() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    for positions in 1..=5 {
        drop(preparer.prepare(&device, &queue, &scene(1, vec![cloth(1, positions, false)])));
    }
    assert_eq!(preparer.set_count(), 1);
}

/// A set that sat out a scene is brought up to every part of the scene it is recycled for: the
/// solids, the number of cloths and each cloth's mesh, positions and selection.
#[test]
fn a_recycled_set_is_brought_up_to_every_part_of_the_scene() {
    let (device, queue) = gpu_device();
    let mut preparer = ScenePreparer::new();
    let held = preparer.prepare(
        &device,
        &queue,
        &scene(1, vec![cloth(1, 1, false), cloth(2, 1, false)]),
    );
    let newest = preparer.prepare(&device, &queue, &scene(2, vec![cloth(3, 2, true)]));
    drop(held);
    let third = preparer.prepare(&device, &queue, &scene(3, vec![cloth(4, 3, false)]));
    assert_eq!(preparer.set_count(), 2);
    assert!(!Arc::ptr_eq(&third, &newest));
    assert_eq!(third.numbers(), (Some(3), vec![(Some(4), Some(3), false)]));
}
