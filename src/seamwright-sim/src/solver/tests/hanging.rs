// SPDX-License-Identifier: GPL-3.0-only
//! The hanging sheet: a square of fabric held at its two top corners comes to rest unstretched.

use glam::{DVec3, dvec2, dvec3};

use super::{cotton_solver, piece, rectangle, steps_to_settle};

/// The side of the square, millimetres.
const SIDE_MM: f64 = 500.0;

/// The height of the square's bottom edge above the floor, millimetres.
const LIFT_MM: f64 = 100.0;

/// The warp normal, weft normal and largest principal Green strains of the triangle with rest
/// corners `rest` (millimetres) deformed to `now` (millimetres).
fn strains(rest: [glam::DVec2; 3], now: [DVec3; 3]) -> (f64, f64, f64) {
    let (e1, e2) = (rest[1] - rest[0], rest[2] - rest[0]);
    let det = e1.x * e2.y - e1.y * e2.x;
    let (d1, d2) = (now[1] - now[0], now[2] - now[0]);
    let f0 = (d1 * e2.y - d2 * e1.y) / det;
    let f1 = (d2 * e1.x - d1 * e2.x) / det;
    let a = 0.5 * (f0.dot(f0) - 1.0);
    let d = 0.5 * (f1.dot(f1) - 1.0);
    let b = 0.5 * f0.dot(f1);
    (
        a,
        d,
        0.5 * (a + d) + (0.25 * (a - d) * (a - d) + b * b).sqrt(),
    )
}

#[test]
fn hanging_sheet_settles_level_and_unstretched() {
    // Pass: settled within 2400 steps (10 s); the two bottom corners' y agree within 1 mm; the
    // warp (E11) and weft (E22) normal Green strains are each below 0.01 in absolute value for every
    // triangle with no vertex within 60 mm of a pin, and the largest principal Green strain is below
    // 0.05 for every triangle; no vertex is above the pins. The square hangs 100 mm above the floor so that the floor does not touch it. The principal strain is not bounded
    // tightly away from the pins because it includes shear, and the fabric's shear stiffness is a
    // hundredth of its stretch stiffness, so the sheet shears near its supports. Measured: largest
    // |E11| 0.00086 and |E22| 0.00340 away from the pins, largest principal strain 0.0215.
    let mesh = rectangle(SIDE_MM, SIDE_MM, 20.0);
    let corner = |p: glam::DVec2, x: f64, y: f64| p.distance(dvec2(x, y)) < 1e-6;
    let top = |p: glam::DVec2| corner(p, 0.0, SIDE_MM) || corner(p, SIDE_MM, SIDE_MM);
    let mut solver = cotton_solver(piece(&mesh, |p| dvec3(p.x, p.y + LIFT_MM, 0.0), top));
    let steps = steps_to_settle(&mut solver, 2400);
    assert!(steps.is_some(), "not settled in 2400 steps");
    let now = &solver.positions_mm()[0];
    let at = |x: f64, y: f64| {
        let i = (0..mesh.vertices.len())
            .find(|&i| corner(mesh.vertices[i], x, y))
            .unwrap();
        now[i]
    };
    let (left, right) = (at(0.0, 0.0), at(SIDE_MM, 0.0));
    assert!(
        (left.y - right.y).abs() < 1.0,
        "bottom corners {} and {}",
        left.y,
        right.y
    );
    let pins = [dvec2(0.0, SIDE_MM), dvec2(SIDE_MM, SIDE_MM)];
    let (mut worst, mut warp_away, mut weft_away) = (f64::MIN, 0.0_f64, 0.0_f64);
    for t in &mesh.triangles {
        let (e11, e22, strain) = strains(
            t.map(|i| mesh.vertices[i as usize]),
            t.map(|i| now[i as usize]),
        );
        worst = worst.max(strain);
        let near = t.iter().any(|&i| {
            pins.iter()
                .any(|pin| mesh.vertices[i as usize].distance(*pin) < 60.0)
        });
        if !near {
            warp_away = warp_away.max(e11.abs());
            weft_away = weft_away.max(e22.abs());
        }
    }
    assert!(worst < 0.05, "largest strain {worst}");
    assert!(
        warp_away < 0.01 && weft_away < 0.01,
        "largest warp strain {warp_away} and weft strain {weft_away} away from the pins (worst principal {worst})"
    );
    assert!(
        now.iter().all(|p| p.y <= SIDE_MM + LIFT_MM + 1e-6),
        "a vertex is above the pins"
    );
}
