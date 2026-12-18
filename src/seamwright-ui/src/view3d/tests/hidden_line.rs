// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the status bar line that says why the 3D view shows no handles.

use glam::DVec3;
use seamwright_doc::ParamValues;
use seamwright_sim::CMD_SIMULATE;

use super::cloth::{shell_with_piece, the_piece};
use super::grab::snapshot_with_steps;
use super::picking::{add, lock, shell_with_view};
use crate::fixtures::Shell;
use crate::view3d::{
    CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_GIZMO_TRANSFORM, CMD_SELECT_TOOL,
};

/// The line shown while a simulation runs.
const RUNNING: &str = "Handles are hidden while the simulation runs.";

/// The line shown for Scale with only pieces selected.
const SCALE_PIECES: &str = "Scale has no handles for pieces. Set a piece's size in the 2D view.";

/// The line shown for a locked selection.
const LOCKED: &str = "The selection is locked.";

/// The hidden-handles lines the status bar shows now.
fn lines(shell: &Shell) -> Vec<&'static str> {
    [RUNNING, SCALE_PIECES, LOCKED]
        .into_iter()
        .filter(|line| shell.has(line))
        .collect()
}

/// A shell with the 3D view in front and one locked cube, selected.
fn locked_cube() -> Shell {
    let mut shell = shell_with_view();
    let cube = add(&mut shell, "cube", DVec3::ZERO, None);
    lock(&mut shell, cube);
    shell.select(&[cube]);
    shell
}

/// With Scale active and only a piece selected, the scale line shows.
#[test]
fn with_scale_and_only_a_piece_selected_the_scale_line_shows() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    shell.run_command(CMD_GIZMO_SCALE);
    assert_eq!(lines(&shell), vec![SCALE_PIECES]);
}

/// A locked selection shows the locked line.
#[test]
fn with_a_locked_selection_the_locked_line_shows() {
    let shell = locked_cube();
    assert_eq!(lines(&shell), vec![LOCKED]);
}

/// While a simulation runs and a piece is selected, the running line shows.
#[test]
fn timed_while_a_simulation_runs_the_running_line_shows() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    shell.select(&[piece]);
    shell.run(CMD_SIMULATE, ParamValues::new());
    snapshot_with_steps(&mut shell);
    assert_eq!(lines(&shell), vec![RUNNING]);
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// While the handles show, with each of the four tools, no line shows.
#[test]
fn no_line_shows_while_handles_show() {
    let mut shell = shell_with_view();
    add(&mut shell, "cube", DVec3::ZERO, None);
    for tool in [
        CMD_GIZMO_MOVE,
        CMD_GIZMO_ROTATE,
        CMD_GIZMO_SCALE,
        CMD_GIZMO_TRANSFORM,
    ] {
        shell.run_command(tool);
        assert!(lines(&shell).is_empty(), "{tool}");
    }
}

/// With Select active, which has no handles, no line shows.
#[test]
fn with_select_active_no_line_shows() {
    let mut shell = locked_cube();
    shell.run_command(CMD_SELECT_TOOL);
    assert!(lines(&shell).is_empty());
}

/// Behind another tab the 3D view draws nothing, and its last line is not shown.
#[test]
fn no_line_shows_while_the_3d_view_is_behind_another_tab() {
    let mut shell = locked_cube();
    assert_eq!(lines(&shell), vec![LOCKED]);
    shell.show_panel("canvas.pattern");
    assert!(lines(&shell).is_empty());
}
