// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin spring against central finite differences.

use glam::{DVec3, dvec3};

use super::PinSpring;

/// The finite difference step, metres.
const H: f64 = 1.0e-6;

#[test]
fn pin_spring_gradient_and_hessian_match_finite_differences() {
    let spring = PinSpring {
        strength_n_m: 1000.0,
    };
    let place = dvec3(0.1, 0.2, -0.3);
    // 0.5 mm and 300 mm from the place.
    for offset in [dvec3(0.0003, -0.0004, 0.0), dvec3(0.18, 0.24, 0.0)] {
        let x = place + offset;
        let g = spring.gradient(x, place);
        let mut numeric = DVec3::ZERO;
        let mut hessian = glam::DMat3::ZERO;
        for axis in 0..3 {
            let mut step = DVec3::ZERO;
            step[axis] = H;
            numeric[axis] =
                (spring.energy(x + step, place) - spring.energy(x - step, place)) / (2.0 * H);
            *hessian.col_mut(axis) =
                (spring.gradient(x + step, place) - spring.gradient(x - step, place)) / (2.0 * H);
        }
        assert!(
            (numeric - g).length() < 1e-6 * (1.0 + g.length()),
            "{numeric} vs {g}"
        );
        let diff = (hessian - spring.hessian()).to_cols_array();
        assert!(diff.iter().all(|e| e.abs() < 1e-5 * spring.strength_n_m));
    }
}

#[test]
fn the_pin_energy_is_half_the_strength_times_the_squared_distance() {
    let spring = PinSpring {
        strength_n_m: 200.0,
    };
    let e = spring.energy(dvec3(0.0, 0.0, 0.1), DVec3::ZERO);
    assert!((e - 1.0).abs() < 1e-12);
}
