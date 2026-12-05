// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the 3D view commands.

use seamwright_cmd::{CheckKind, CommandId};

use super::Case;
use crate::fixtures::Shell;
use crate::view3d::{CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE, CMD_TRANSFORM_TOOL};

/// The check state the session reports for `command`.
fn state_of(shell: &Shell, command: &str) -> Option<(CheckKind, bool)> {
    let command = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&command)
}

/// Whether the session marks the mode command `command` and no other mode command, and the
/// Transform tool is on.
fn only_marked(shell: &Shell, command: &str) -> bool {
    let modes = [CMD_GIZMO_MOVE, CMD_GIZMO_ROTATE, CMD_GIZMO_SCALE];
    let marks = modes
        .into_iter()
        .all(|id| state_of(shell, id) == Some((CheckKind::Choice, id == command)));
    marks && state_of(shell, CMD_TRANSFORM_TOOL) == Some((CheckKind::Toggle, true))
}

/// The rows of the 3D view commands that are not internal, in registry order. Each mode row starts
/// from a mode other than its own, with the Transform tool off.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new(CMD_TRANSFORM_TOOL).check(|shell, _| {
            state_of(shell, CMD_TRANSFORM_TOOL) == Some((CheckKind::Toggle, true))
        }),
        Case::new(CMD_GIZMO_MOVE)
            .setup(|shell, _| {
                shell.run_command(CMD_GIZMO_ROTATE);
                shell.run_command(CMD_TRANSFORM_TOOL);
            })
            .check(|shell, _| only_marked(shell, CMD_GIZMO_MOVE)),
        Case::new(CMD_GIZMO_ROTATE)
            .setup(|shell, _| {
                shell.run_command(CMD_GIZMO_SCALE);
                shell.run_command(CMD_TRANSFORM_TOOL);
            })
            .check(|shell, _| only_marked(shell, CMD_GIZMO_ROTATE)),
        Case::new(CMD_GIZMO_SCALE).check(|shell, _| only_marked(shell, CMD_GIZMO_SCALE)),
    ]
}
