// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the pattern commands.

use seamwright_cmd::Selection;
use seamwright_doc::Value;
use seamwright_doc::pattern::{ContourRole, PatternGeometry};

use super::{Before, Case, click_menu, properties_toggle};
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

/// The roles of the internal contours of the first piece of the active document, in order.
fn internal_roles(shell: &Shell) -> Vec<ContourRole> {
    let Some(open) = shell.app().session().active_document() else {
        return Vec::new();
    };
    let geometry = PatternGeometry::build(open.editor().document());
    geometry
        .pieces()
        .first()
        .map(|piece| piece.internals.iter().map(|contour| contour.role).collect())
        .unwrap_or_default()
}

/// Creates a 200 mm by 100 mm rectangle piece, which stays selected.
fn big_rectangle(shell: &mut Shell) {
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
}

/// Creates the big rectangle and adds a 20 mm by 10 mm internal rectangle, which becomes the
/// selection. The properties panel is hidden: it shows the selected contour's own role field,
/// which would share its label with the prompt's.
fn rectangle_with_internal(shell: &mut Shell) {
    big_rectangle(shell);
    let size = [("width", Value::mm(20.0)), ("height", Value::mm(10.0))];
    shell.run_pattern("pattern.add_internal_rectangle", &size);
    click_menu(shell, &properties_toggle());
}

/// Whether the command added one plain internal contour to the piece and one undo step.
fn one_internal_added(shell: &Shell, before: &Before) -> bool {
    internal_roles(shell) == [ContourRole::Internal]
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// Creates the big rectangle and selects its bottom segment.
fn rectangle_with_bottom_selected(shell: &mut Shell) {
    big_rectangle(shell);
    let open = shell
        .app()
        .session()
        .active_document()
        .expect("a document is open");
    let geometry = PatternGeometry::build(open.editor().document());
    let bottom = geometry.pieces()[0].outline.edges[0].segment;
    let handle = shell.app().session().active().expect("a document is open");
    shell
        .app_mut()
        .session_mut()
        .set_selection(handle, Selection::from_ids([bottom]));
    shell.step();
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
        Case::new("pattern.add_internal_rectangle")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Width", "20"), ("Height", "10")])
            .check(one_internal_added),
        Case::new("pattern.add_internal_ellipse")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Width", "20"), ("Height", "10")])
            .check(one_internal_added),
        Case::new("pattern.add_internal_circle")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Size", "20")])
            .check(one_internal_added),
        Case::new("pattern.add_internal_polygon")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Vertices", "20 20; 60 20; 40 60")])
            .check(one_internal_added),
        Case::new("pattern.add_perpendicular_line")
            .setup(|shell, _| rectangle_with_bottom_selected(shell))
            .check(one_internal_added),
        Case::new("pattern.set_contour_role")
            .setup(|shell, _| rectangle_with_internal(shell))
            .values(&[("Role", "Hole")])
            .check(|shell, before| {
                internal_roles(shell) == [ContourRole::Hole]
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
    ]
}
