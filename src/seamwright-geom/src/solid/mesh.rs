// SPDX-License-Identifier: GPL-3.0-only
//! Triangle meshes of the exact solids.

use super::{Solid, SolidShape, TriMesh, capsule_half_axis, rotation_matrix};
use crate::tolerance::LENGTH_TOLERANCE;
use glam::DVec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// Fewest segments around any circle.
const MIN_SEGMENTS: usize = 8;

/// The largest gap, in millimetres, between a circle of `radius` cut into `n` equal arcs and
/// its chords (the chord sagitta). It bounds the distance to the surface of every point of a
/// triangle on a singly curved surface (cone side, capsule cylinder).
fn edge_deviation(radius: f64, n: usize) -> f64 {
    radius * (1.0 - (PI / n as f64).cos())
}

/// The largest distance, in millimetres, from a sphere of `radius` to a triangle whose legs span
/// the angle 2 pi / `n` on the sphere (the equatorial triangle of a mesh with `n` segments around
/// and the same angular step in latitude): the triangle's circumcentre sits at
/// `radius * (1 - sqrt(cos(2 pi / n)))` from the surface.
fn triangle_deviation(radius: f64, n: usize) -> f64 {
    radius * (1.0 - (TAU / n as f64).cos().sqrt())
}

/// The smallest `n >= 8` for which `deviation(radius, n)` is at most `tolerance`, with
/// `radius` in world millimetres. The deviation functions are never below `edge_deviation`, so
/// the search starts at the closed-form count for `edge_deviation`.
fn segments(radius: f64, tolerance: f64, deviation: fn(f64, usize) -> f64) -> usize {
    let tolerance = tolerance.max(LENGTH_TOLERANCE);
    let cosine = (1.0 - tolerance / radius).clamp(-1.0, 1.0);
    let estimate = (PI / cosine.acos()).ceil() as usize;
    let mut n = estimate.saturating_sub(1).max(MIN_SEGMENTS);
    while deviation(radius, n) > tolerance {
        n += 1;
    }
    n
}

/// One circle of a surface of revolution about the y axis, in local millimetres.
struct Row {
    /// Distance from the axis; exactly 0 for a pole.
    rho: f64,
    /// Height along the axis.
    y: f64,
    /// Component of the unit surface normal away from the axis.
    n_rho: f64,
    /// Component of the unit surface normal along the axis.
    n_y: f64,
}

/// Appends the surface through `rows` (listed bottom to top) cut into `n` segments around the
/// axis. A pole row gets one coincident vertex per segment, its normal taken at the middle of the
/// segment.
fn revolve(rows: &[Row], n: usize, out: &mut TriMesh) {
    let mut starts = Vec::with_capacity(rows.len());
    for row in rows {
        starts.push(out.positions.len());
        for j in 0..n {
            let pole = row.rho == 0.0;
            let theta = (j as f64 + if pole { 0.5 } else { 0.0 }) * TAU / n as f64;
            let (s, c) = theta.sin_cos();
            out.positions
                .push(DVec3::new(row.rho * c, row.y, row.rho * s));
            out.normals
                .push(DVec3::new(row.n_rho * c, row.n_y, row.n_rho * s));
        }
    }
    for (w, pair) in rows.windows(2).enumerate() {
        let (a_pole, b_pole) = (pair[0].rho == 0.0, pair[1].rho == 0.0);
        let at = |row: usize, j: usize| (starts[row] + j % n) as u32;
        for j in 0..n {
            let a = at(w, j);
            let b = if a_pole { a } else { at(w, j + 1) };
            let d = at(w + 1, j);
            let c = if b_pole { d } else { at(w + 1, j + 1) };
            if !b_pole {
                out.indices.extend([a, d, c]);
            }
            if !a_pole {
                out.indices.extend([a, c, b]);
            }
        }
    }
}

/// The row of a sphere of `radius` at polar elevation `phi` (radians from the equator), centred
/// at height `centre_y`.
fn sphere_row(radius: f64, centre_y: f64, phi: f64, pole: bool) -> Row {
    Row {
        rho: if pole { 0.0 } else { radius * phi.cos() },
        y: centre_y + radius * phi.sin(),
        n_rho: phi.cos(),
        n_y: phi.sin(),
    }
}

/// The rows of a capsule of `radius` whose cylinder spans y in [-`half`, `half`]; each end
/// hemisphere has `steps` rows above its pole. A zero `half` gives a sphere.
fn capsule_rows(radius: f64, half: f64, steps: usize) -> Vec<Row> {
    let phi = |k: usize| k as f64 * FRAC_PI_2 / steps as f64;
    let mut rows: Vec<Row> = (0..=steps)
        .map(|k| sphere_row(radius, -half, phi(k) - FRAC_PI_2, k == 0))
        .collect();
    let first = usize::from(half <= 0.0);
    rows.extend((first..=steps).map(|k| sphere_row(radius, half, phi(k), k == steps)));
    rows
}

/// The cone in local space.
fn cone_mesh(radius: f64, height: f64, n: usize) -> TriMesh {
    let slant = radius.hypot(height);
    let (n_rho, n_y) = (height / slant, radius / slant);
    let rows = [
        Row {
            rho: radius,
            y: 0.0,
            n_rho,
            n_y,
        },
        Row {
            rho: 0.0,
            y: height,
            n_rho,
            n_y,
        },
    ];
    let mut mesh = TriMesh::default();
    revolve(&rows, n, &mut mesh);
    let centre = mesh.positions.len() as u32;
    mesh.positions.push(DVec3::ZERO);
    mesh.normals.push(DVec3::NEG_Y);
    for j in 0..n {
        let (s, c) = (j as f64 * TAU / n as f64).sin_cos();
        mesh.positions.push(DVec3::new(radius * c, 0.0, radius * s));
        mesh.normals.push(DVec3::NEG_Y);
    }
    for j in 0..n {
        mesh.indices.extend([
            centre,
            centre + 1 + j as u32,
            centre + 1 + ((j + 1) % n) as u32,
        ]);
    }
    mesh
}

/// The box in local space: four vertices and two triangles per face, so each face has its own
/// flat normal.
fn cuboid_mesh(width: f64, height: f64, depth: f64) -> TriMesh {
    let half = DVec3::new(width / 2.0, height / 2.0, depth / 2.0);
    let centre = DVec3::new(0.0, height / 2.0, 0.0);
    // Axis indices (normal, u, v) with u x v = normal.
    const FACES: [(usize, usize, usize, f64); 6] = [
        (0, 1, 2, 1.0),
        (0, 2, 1, -1.0),
        (1, 2, 0, 1.0),
        (1, 0, 2, -1.0),
        (2, 0, 1, 1.0),
        (2, 1, 0, -1.0),
    ];
    let mut mesh = TriMesh::default();
    for (axis, u, v, sign) in FACES {
        let mut normal = DVec3::ZERO;
        normal[axis] = sign;
        let base = mesh.positions.len() as u32;
        for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut p = centre;
            p[axis] += sign * half[axis];
            p[u] += su * half[u];
            p[v] += sv * half[v];
            mesh.positions.push(p);
            mesh.normals.push(normal);
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    mesh
}

/// See `Solid::mesh`.
pub(super) fn build(solid: &Solid, tolerance: f64) -> TriMesh {
    let scale = solid.scale;
    let mut mesh = match solid.shape {
        SolidShape::Cone { radius, height } => cone_mesh(
            radius,
            height,
            segments(radius * scale, tolerance, edge_deviation),
        ),
        SolidShape::Cuboid {
            width,
            height,
            depth,
        } => cuboid_mesh(width, height, depth),
        SolidShape::Capsule { radius, height } => {
            let n = segments(radius * scale, tolerance, triangle_deviation);
            let mut mesh = TriMesh::default();
            let rows = capsule_rows(radius, capsule_half_axis(radius, height), n.div_ceil(4));
            revolve(&rows, n, &mut mesh);
            mesh
        }
        SolidShape::Sphere { radius } => {
            let n = segments(radius * scale, tolerance, triangle_deviation);
            let mut mesh = TriMesh::default();
            revolve(&capsule_rows(radius, 0.0, n.div_ceil(4)), n, &mut mesh);
            mesh
        }
    };
    let world = solid.to_world();
    let rotation = rotation_matrix(solid.rotation);
    for p in &mut mesh.positions {
        *p = world.transform_point3(*p);
    }
    for n in &mut mesh.normals {
        *n = rotation * *n;
    }
    mesh
}
