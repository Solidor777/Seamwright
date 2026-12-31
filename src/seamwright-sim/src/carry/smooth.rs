// SPDX-License-Identifier: GPL-3.0-only
//! The smooth fill of values over a mesh: the solution of Laplace's equation with some values
//! given.
//!
//! Linear finite elements on the flat mesh, whose stiffness matrix holds the cotangent weights.
//! Source of the weights: Pinkall and Polthier 1993, "Computing discrete minimal surfaces and
//! their conjugates". They reproduce a linear function of the flat position exactly, so boundary
//! displacements that are linear in the position give the inner vertices the same linear
//! displacement: a rectangle stretched or widened keeps an even mesh.

use std::sync::Arc;

use glam::{DMat3, DVec3};

use crate::linear::{BlockMatrix, BlockPattern, pcg, sorted_pairs};
use crate::mesh::PieceMesh;

/// The residual at which the solve stops, as a share of the norm of the right side.
const TOLERANCE: f64 = 1e-10;

/// The most iterations of the solve for each unknown value.
const ITERATIONS_PER_UNKNOWN: usize = 10;

/// The iterations the solve may take however few the unknowns are.
const MIN_ITERATIONS: usize = 100;

/// Replaces the values whose `known` is false by the solution of Laplace's equation on `mesh`.
///
/// `values` and `known` hold one entry for each vertex of the mesh. An unknown value is read as
/// the start of the solve. A vertex in no triangle keeps the value it came with. Each triangle
/// counts with its absolute area, so a turned triangle weighs as an unturned one.
pub(super) fn fill(mesh: &PieceMesh, values: &mut [DVec3], known: &[bool]) {
    let mut rows: Vec<Option<u32>> = vec![None; mesh.vertices.len()];
    let mut unknown = Vec::new();
    for &vertex in mesh.triangles.iter().flatten() {
        let vertex = vertex as usize;
        if !known[vertex] && rows[vertex].is_none() {
            rows[vertex] = Some(unknown.len() as u32);
            unknown.push(vertex);
        }
    }
    if unknown.is_empty() {
        return;
    }
    // Each edge of each triangle with its weight: half the cotangent of the angle facing it.
    let edges: Vec<(usize, usize, f64)> = mesh
        .triangles
        .iter()
        .flat_map(|triangle| {
            [0, 1, 2].map(|k| {
                let [o, i, j] = [0, 1, 2].map(|n| triangle[(k + n) % 3] as usize);
                let (a, b) = (
                    mesh.vertices[i] - mesh.vertices[o],
                    mesh.vertices[j] - mesh.vertices[o],
                );
                (i, j, 0.5 * a.dot(b) / a.perp_dot(b).abs())
            })
        })
        .collect();
    let pairs: Vec<(u32, u32)> = edges
        .iter()
        .filter_map(|&(i, j, _)| Some((rows[i]?, rows[j]?)))
        .collect();
    let pattern = BlockPattern::new(unknown.len(), sorted_pairs(&pairs));
    let mut matrix = BlockMatrix::zeroed(&Arc::new(pattern));
    let mut rhs = vec![DVec3::ZERO; unknown.len()];
    for &(i, j, weight) in &edges {
        for (vertex, neighbour) in [(i, j), (j, i)] {
            let Some(row) = rows[vertex] else {
                continue;
            };
            matrix.add(row, row, DMat3::from_diagonal(DVec3::splat(weight)));
            if rows[neighbour].is_none() {
                rhs[row as usize] += weight * values[neighbour];
            }
        }
        if let (Some(row), Some(column)) = (rows[i], rows[j]) {
            matrix.add(row, column, DMat3::from_diagonal(DVec3::splat(-weight)));
        }
    }
    let mut solution: Vec<DVec3> = unknown.iter().map(|&vertex| values[vertex]).collect();
    let body = 0..unknown.len();
    pcg(
        &matrix,
        &rhs,
        &mut solution,
        std::slice::from_ref(&body),
        TOLERANCE,
        (ITERATIONS_PER_UNKNOWN * unknown.len()).max(MIN_ITERATIONS),
    );
    for (&vertex, value) in unknown.iter().zip(solution) {
        values[vertex] = value;
    }
}
