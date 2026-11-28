// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the pattern commands.

use glam::dvec2;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::{ContourRole, PatternGeometry, PieceGeom, SegmentShape};
use seamwright_doc::{ObjectId, Value};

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

/// A list of points from `(x, y)` pairs in millimetres.
fn point_list(pairs: &[(f64, f64)]) -> Value {
    Value::List(
        pairs
            .iter()
            .map(|(x, y)| Value::Point(dvec2(*x, *y)))
            .collect(),
    )
}

/// A list of choices from option ids.
fn choice_list(ids: &[&str]) -> Value {
    Value::List(
        ids.iter()
            .map(|id| Value::Choice((*id).to_owned()))
            .collect(),
    )
}

/// The first piece of the active document, if it has one.
fn first_piece(shell: &Shell) -> Option<PieceGeom> {
    let open = shell.app().session().active_document()?;
    let geometry = PatternGeometry::build(open.editor().document());
    geometry.pieces().first().cloned()
}

/// The shapes of the outline segments of the first piece, in order.
fn outline_shapes(shell: &Shell) -> Vec<SegmentShape> {
    first_piece(shell)
        .map(|piece| piece.outline.edges.iter().map(|edge| edge.shape).collect())
        .unwrap_or_default()
}

/// The number of segments in each internal contour of the first piece, in order.
fn internal_edge_counts(shell: &Shell) -> Vec<usize> {
    first_piece(shell)
        .map(|piece| piece.internals.iter().map(|c| c.edges.len()).collect())
        .unwrap_or_default()
}

/// Makes `ids` the selection of the active document and hides the properties panel, which
/// would show a field that shares a label with the prompt's.
fn select_and_hide_properties(shell: &mut Shell, ids: Vec<ObjectId>) {
    let session = shell.app_mut().session_mut();
    let handle = session.active().unwrap();
    session.set_selection(handle, Selection::from_ids(ids));
    shell.step();
    click_menu(shell, &properties_toggle());
}

/// Creates the 200 mm by 100 mm rectangle and selects its bottom segment.
fn rectangle_with_segment_selected(shell: &mut Shell) {
    big_rectangle(shell);
    let bottom = first_piece(shell).unwrap().outline.edges[0].segment;
    select_and_hide_properties(shell, vec![bottom]);
}

/// Creates the 200 mm by 100 mm rectangle and selects its second vertex.
fn rectangle_with_vertex_selected(shell: &mut Shell) {
    big_rectangle(shell);
    let vertex = first_piece(shell).unwrap().outline.vertices()[1];
    select_and_hide_properties(shell, vec![vertex]);
}

/// Creates a piece whose first segment is a spline through two via points and selects that
/// segment.
fn spline_with_segment_selected(shell: &mut Shell) {
    let params = [
        (
            "vertices",
            point_list(&[
                (0.0, 0.0),
                (30.0, 40.0),
                (70.0, 40.0),
                (100.0, 0.0),
                (100.0, -50.0),
                (0.0, -50.0),
            ]),
        ),
        (
            "kinds",
            choice_list(&["corner", "curve", "curve", "corner", "corner", "corner"]),
        ),
    ];
    shell.run_pattern("pattern.create_polygon", &params);
    let first = first_piece(shell).unwrap().outline.edges[0].segment;
    select_and_hide_properties(shell, vec![first]);
}

/// Creates a piece whose first segment is a Bezier and selects that segment.
fn bezier_with_segment_selected(shell: &mut Shell) {
    let params = [
        (
            "vertices",
            point_list(&[(0.0, 0.0), (100.0, 0.0), (100.0, -50.0), (0.0, -50.0)]),
        ),
        (
            "kinds",
            choice_list(&["bezier", "bezier", "corner", "corner"]),
        ),
        (
            "handles",
            point_list(&[(20.0, 40.0), (20.0, -40.0), (0.0, 0.0), (0.0, 0.0)]),
        ),
    ];
    shell.run_pattern("pattern.create_polygon", &params);
    let first = first_piece(shell).unwrap().outline.edges[0].segment;
    select_and_hide_properties(shell, vec![first]);
}

/// Creates the big rectangle with two crossing internal lines and selects both lines' segments.
fn crossing_lines_selected(shell: &mut Shell) {
    big_rectangle(shell);
    for line in [
        [(50.0, 50.0), (150.0, 50.0)],
        [(100.0, 20.0), (100.0, 80.0)],
    ] {
        let params = [
            ("vertices", point_list(&line)),
            ("closed", Value::Bool(false)),
        ];
        shell.run_pattern("pattern.add_internal_polygon", &params);
    }
    let piece = first_piece(shell).unwrap();
    let segments = piece.internals.iter().map(|c| c.edges[0].segment).collect();
    select_and_hide_properties(shell, segments);
}

/// Whether the outline of the first piece has `edges` segments and the command added one undo
/// step.
fn outline_split(shell: &Shell, before: &Before, edges: usize) -> bool {
    outline_shapes(shell).len() == edges
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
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
        Case::new("pattern.set_contour_role")
            .setup(|shell, _| rectangle_with_internal(shell))
            .values(&[("Role", "Hole")])
            .check(|shell, before| {
                internal_roles(shell) == [ContourRole::Hole]
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.add_point")
            .setup(|shell, _| rectangle_with_segment_selected(shell))
            .values(&[("Distance", "30")])
            .check(|shell, before| outline_split(shell, before, 5)),
        Case::new("pattern.split_segment")
            .setup(|shell, _| rectangle_with_segment_selected(shell))
            .check(|shell, before| outline_split(shell, before, 5)),
        Case::new("pattern.add_point_at_intersection")
            .setup(|shell, _| crossing_lines_selected(shell))
            .check(|shell, before| {
                internal_edge_counts(shell) == [2, 2]
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.add_curve_point")
            .setup(|shell, _| rectangle_with_segment_selected(shell))
            .values(&[("At X", "100"), ("At Y", "5")])
            .check(|shell, before| {
                outline_shapes(shell)[0] == SegmentShape::Spline
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.straighten_segment")
            .setup(|shell, _| spline_with_segment_selected(shell))
            .check(|shell, before| {
                outline_shapes(shell)[0] == SegmentShape::Line
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.convert_point")
            .setup(|shell, _| rectangle_with_vertex_selected(shell))
            .values(&[("To", "Curve")])
            .check(|shell, before| outline_split(shell, before, 3)),
        Case::new("pattern.curve_to_curve_points")
            .setup(|shell, _| bezier_with_segment_selected(shell))
            .check(|shell, before| {
                outline_shapes(shell)[0] == SegmentShape::Spline
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
    ]
}
