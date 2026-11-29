// SPDX-License-Identifier: GPL-3.0-only
use super::{RULER_POINTS, left_label, ruler_ticks, snap_to_tick, strips, tick_label};
use crate::DisplayUnits;
use egui::{Color32, Rect, pos2};

/// At 4 points per unit a major spacing of 20 units is the smallest that is 60 points apart, and
/// it is divided in two.
#[test]
fn ruler_ticks_pick_readable_spacing() {
    let ticks = ruler_ticks(0.0, 100.0, 4.0);
    let majors: Vec<f64> = ticks.iter().filter(|t| t.major).map(|t| t.at).collect();
    assert_eq!(majors, vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    assert_eq!(ticks.iter().filter(|t| !t.major).count(), 5);
}

/// Spacings of 1, 2 and 5 times a power of ten are chosen, and a major interval has five parts
/// except a spacing of 2, which has two.
#[test]
fn ruler_spacing_steps_through_one_two_and_five() {
    let spacing = |points_per_unit: f64| {
        let ticks = ruler_ticks(0.0, 1000.0, points_per_unit);
        let majors: Vec<f64> = ticks.iter().filter(|t| t.major).map(|t| t.at).collect();
        (majors[1] - majors[0], ticks.len() / (majors.len() - 1))
    };
    let close = |actual: (f64, usize), wanted: (f64, usize)| {
        assert!(
            (actual.0 - wanted.0).abs() < 1e-9,
            "{actual:?} vs {wanted:?}"
        );
        assert_eq!(actual.1, wanted.1);
    };
    close(spacing(60.0), (1.0, 5));
    close(spacing(30.0), (2.0, 2));
    close(spacing(12.0), (5.0, 5));
    close(spacing(6.0), (10.0, 5));
    close(spacing(600.0), (0.1, 5));
}

/// A range with no extent, or a scale that is not positive, has no ticks; negative ranges tick
/// through zero.
#[test]
fn ruler_ticks_handle_odd_ranges() {
    assert!(ruler_ticks(5.0, 5.0, 4.0).is_empty());
    assert!(ruler_ticks(0.0, 10.0, 0.0).is_empty());
    assert!(ruler_ticks(0.0, 10.0, f64::NAN).is_empty());
    let ticks = ruler_ticks(-50.0, 50.0, 4.0);
    assert!(ticks.iter().any(|t| t.major && t.at == 0.0));
    assert_eq!(ticks.first().map(|t| t.at), Some(-50.0));
}

/// A label has as many decimals as the major spacing needs.
#[test]
fn tick_labels_follow_the_spacing() {
    assert_eq!(tick_label(20.0, 20.0), "20");
    assert_eq!(tick_label(0.3, 0.1), "0.3");
    assert_eq!(tick_label(0.25, 0.05), "0.25");
}

/// The strips and the corner tile the top and left edges, leaving the rest as the inner area.
#[test]
fn strips_tile_the_edges() {
    let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(310.0, 220.0));
    let areas = strips(rect);
    assert_eq!(areas.corner.min, rect.min);
    assert_eq!(areas.top.min.x, areas.corner.max.x);
    assert_eq!(areas.left.min.y, areas.corner.max.y);
    assert_eq!(areas.inner.min, areas.corner.max);
    assert_eq!(areas.inner.max, rect.max);
}

/// With the rulers in millimetres a guide snaps to the nearest tick, major or minor.
#[test]
fn snapping_to_a_tick_uses_the_ruler_origin() {
    let units = DisplayUnits::default();
    assert_eq!(snap_to_tick(23.0, 0.0, &units, 4.0), 20.0);
    assert_eq!(snap_to_tick(26.0, 0.0, &units, 4.0), 30.0);
    assert_eq!(snap_to_tick(105.0, 100.0, &units, 4.0), 100.0);
}

/// A left-ruler label of up to five characters, negative or not, fits across the strip: its
/// laid-out box is no wider than `RULER_POINTS`.
#[test]
fn left_ruler_labels_fit_the_strip() {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for label in ["0", "-100", "1000", "-1000", "10000", "-10000"] {
            let shape = left_label(
                ui.painter(),
                label.to_owned(),
                pos2(1.0, 500.0),
                Color32::WHITE,
            );
            let bounds = shape.visual_bounding_rect();
            assert!(
                bounds.width() <= RULER_POINTS - 1.0,
                "{label} is {} points across",
                bounds.width()
            );
        }
    });
    output.textures_delta.clear();
}
