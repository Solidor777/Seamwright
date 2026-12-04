// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the checks the canvas commands carry in menus.

use seamwright_cmd::{CheckKind, CommandId};

use crate::canvas::CanvasSettings;
use crate::fixtures::Shell;

/// A toggle command's id and the setting its check reads.
type Toggle = (&'static str, fn(&CanvasSettings) -> bool);

/// Each toggle command with the setting its check reads.
const TOGGLES: [Toggle; 13] = [
    ("canvas.toggle_grid", |s| s.show_grid),
    ("canvas.toggle_grid_auto", |s| s.grid_auto),
    ("canvas.toggle_rulers", |s| s.show_rulers),
    ("canvas.toggle_guides", |s| s.show_guides),
    ("canvas.toggle_names", |s| s.show_names),
    ("canvas.toggle_lengths", |s| s.show_lengths),
    ("canvas.toggle_reference_outline", |s| {
        s.show_reference_outline
    }),
    ("canvas.toggle_autopan", |s| s.autopan),
    ("canvas.toggle_lasso", |s| s.lasso),
    ("canvas.toggle_snap", |s| s.snap_geometry),
    ("canvas.toggle_grid_snap", |s| s.snap_grid),
    ("canvas.toggle_smart_guides", |s| s.smart_guides),
    ("canvas.toggle_guide_snap", |s| s.snap_guides),
];

/// The five mode commands.
const MODES: [&str; 5] = [
    "canvas.mode_pieces",
    "canvas.mode_points",
    "canvas.mode_curvature",
    "canvas.mode_measure",
    "canvas.mode_walk",
];

/// The check of the command `id`.
fn check(shell: &Shell, id: &str) -> Option<(CheckKind, bool)> {
    shell
        .app()
        .session()
        .check_state(&CommandId::parse(id).unwrap())
}

/// A toggle's check follows its setting through a run of the command.
#[test]
fn each_canvas_toggle_reports_its_setting() {
    for (id, field) in TOGGLES {
        let mut shell = Shell::start();
        let before = field(&shell.app().canvas_settings());
        assert_eq!(check(&shell, id), Some((CheckKind::Toggle, before)), "{id}");
        shell.run_command(id);
        assert_eq!(
            check(&shell, id),
            Some((CheckKind::Toggle, !before)),
            "{id}"
        );
    }
}

/// Only the command of the current mode is on.
#[test]
fn the_mode_commands_mark_the_current_mode_only() {
    let mut shell = Shell::start();
    shell.run_command("canvas.mode_points");
    for id in MODES {
        let on = id == "canvas.mode_points";
        assert_eq!(check(&shell, id), Some((CheckKind::Choice, on)), "{id}");
    }
}

/// A running tool takes the mark from every mode.
#[test]
fn no_mode_is_marked_while_a_tool_runs() {
    let mut shell = Shell::start();
    shell.start_tool("pattern.polygon");
    for id in MODES {
        assert_eq!(check(&shell, id), Some((CheckKind::Choice, false)), "{id}");
    }
}

/// The walk toggles read the walk choices the canvas reported.
#[test]
fn the_walk_toggles_report_the_walk_choices() {
    let mut shell = Shell::start();
    assert_eq!(
        check(&shell, "canvas.walk_reverse"),
        Some((CheckKind::Toggle, false))
    );
    shell.run_command("canvas.walk_reverse");
    shell.run_command("canvas.walk_mirror");
    assert_eq!(
        check(&shell, "canvas.walk_reverse"),
        Some((CheckKind::Toggle, true))
    );
    assert_eq!(
        check(&shell, "canvas.walk_mirror"),
        Some((CheckKind::Toggle, true))
    );
}
