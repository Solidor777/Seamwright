// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the pattern commands.

use seamwright_doc::pattern::PatternGeometry;

use super::{Before, Case};
use crate::fixtures::Shell;

/// The number of pieces in the geometry of the active document, or zero with no document open.
fn pieces(shell: &Shell) -> usize {
    shell.app().session().active_document().map_or(0, |open| {
        PatternGeometry::build(open.editor().document())
            .pieces()
            .len()
    })
}

/// Whether the command added one piece and one undo step to the snapshot's document, which held
/// no piece.
fn one_piece_added(shell: &Shell, before: &Before) -> bool {
    pieces(shell) == 1 && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The rows of the pattern commands.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("pattern.create_rectangle")
            .values(&[("Width", "100"), ("Height", "50")])
            .check(one_piece_added),
        Case::new("pattern.create_ellipse")
            .values(&[("Width", "100"), ("Height", "50")])
            .check(one_piece_added),
        Case::new("pattern.create_circle")
            .values(&[("Size", "100")])
            .check(one_piece_added),
        Case::new("pattern.create_polygon")
            .values(&[("Vertices", "0 0; 100 0; 50 80")])
            .check(one_piece_added),
        Case::new("pattern.create_spiral")
            .values(&[
                ("Width", "5"),
                ("Spacing between turns", "10"),
                ("Length", "300"),
            ])
            .check(one_piece_added),
        Case::new("pattern.create_freehand")
            .values(&[("Samples", "0 0; 100 0; 100 100; 0 100")])
            .check(one_piece_added),
    ]
}
