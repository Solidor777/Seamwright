// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the scene commands.

use super::{Before, Case, added, objects_toggle, only_panel_toggled};
use crate::fixtures::Shell;

/// Whether the command added one object of the kind `kind` and one undo step, and left that
/// object as the whole selection.
fn one_primitive_added(shell: &Shell, before: &Before, kind: &str) -> bool {
    let open = shell.app().session().active_document().unwrap();
    let newest = open.editor().document().objects().last().map(|o| o.id());
    added(shell, before, kind, None)
        && open.selection().ids() == newest.as_slice()
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The rows of the scene commands that are not internal, in registry order.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("scene.add_cone").check(|s, b| one_primitive_added(s, b, "scene.cone")),
        Case::new("scene.add_cube").check(|s, b| one_primitive_added(s, b, "scene.cube")),
        Case::new("scene.add_capsule").check(|s, b| one_primitive_added(s, b, "scene.capsule")),
        Case::new("scene.add_sphere").check(|s, b| one_primitive_added(s, b, "scene.sphere")),
        Case::new(&objects_toggle()).check(|s, b| only_panel_toggled(s, b, "scene.objects")),
    ]
}
