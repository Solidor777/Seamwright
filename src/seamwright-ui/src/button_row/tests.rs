// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the grid of tool buttons along the edge of a panel's pane.

use seamwright_cmd::PanelId;

use crate::fixtures::Shell;

/// The window widths, in points, the grid is checked at: the pattern pane is three fifths of the
/// window less its side columns, so the narrowest, 200, leaves a pane of about 100 points, wider
/// than the grid's 72.
const WINDOW_WIDTHS: [f32; 6] = [1920.0, 1280.0, 900.0, 500.0, 300.0, 200.0];

/// The display scales the grid is checked at.
const SCALES: [f32; 2] = [1.0, 1.5];

/// The width in points of the strip at the right edge of the pattern pane in which a control
/// belongs to the tool grid, a little more than the grid's two columns.
const GRID_STRIP: f32 = 80.0;

/// The most a button of the grid is wide or high, in points; the top bar's wider lists in the
/// same strip are not buttons of the grid.
const BUTTON_AT_MOST: f32 = 40.0;

#[test]
fn both_columns_of_the_tool_grid_are_inside_the_pane() {
    let mut shell = Shell::start();
    let panel = PanelId::parse("canvas.pattern").unwrap();
    for scale in SCALES {
        shell.set_scale(scale);
        for width in WINDOW_WIDTHS {
            shell.resize(width, 720.0);
            let area = shell.app().dock().panel_rect(&panel).unwrap();
            let strip = area.with_min_x(area.max.x - GRID_STRIP);
            let buttons: Vec<_> = shell
                .placed_in(area.expand2(egui::vec2(40.0, 0.0)))
                .into_iter()
                .filter(|placed| strip.contains(placed.rect.center()))
                .filter(|placed| placed.rect.width() <= BUTTON_AT_MOST)
                .collect();
            assert!(
                buttons.len() > 10,
                "{} controls in a window {width} wide",
                buttons.len()
            );
            for button in buttons {
                assert!(
                    area.contains_rect(button.rect),
                    "`{}` {:?} is not inside the pane {area:?} in a window {width} wide at scale {scale}",
                    button.label,
                    button.rect,
                );
            }
        }
    }
}
