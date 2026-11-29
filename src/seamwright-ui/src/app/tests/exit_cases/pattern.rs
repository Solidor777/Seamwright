// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the pattern commands.

use glam::dvec2;
use seamwright_cmd::Selection;
use seamwright_doc::pattern::{
    ContourRole, GuideView, PatternGeometry, PieceGeom, SegmentShape, SegmentView,
};
use seamwright_doc::{ObjectId, Value};

use super::{Before, Case, click_menu, properties_toggle};
use crate::fixtures::{Shell, piece_bounds, piece_rotation};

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

/// Creates the big rectangle and copies it.
fn copied_rectangle(shell: &mut Shell) {
    big_rectangle(shell);
    shell.run_command("pattern.copy");
}

/// Whether the command added a second piece and one undo step.
fn one_piece_pasted(shell: &Shell, before: &Before) -> bool {
    pieces(shell) == 2 && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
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

/// The guides of the active document, in ascending id order.
fn guides(shell: &Shell) -> Vec<GuideView> {
    shell
        .app()
        .session()
        .active_document()
        .map_or_else(Vec::new, |open| {
            PatternGeometry::build(open.editor().document())
                .guides()
                .to_vec()
        })
}

/// Adds a horizontal guide at y = 10 mm, which becomes the selection, and hides the properties
/// panel.
fn guide_selected(shell: &mut Shell) {
    shell.run_pattern(
        "pattern.add_guide",
        &[("origin", Value::Point(dvec2(0.0, 10.0)))],
    );
    let selected = guides(shell)[0].id;
    select_and_hide_properties(shell, vec![selected]);
}

/// Creates the big rectangle and selects its first two vertices.
fn rectangle_with_two_vertices_selected(shell: &mut Shell) {
    big_rectangle(shell);
    let vertices = first_piece(shell).unwrap().outline.vertices();
    select_and_hide_properties(shell, vec![vertices[0], vertices[1]]);
}

/// Whether the command added one undo step to the snapshot's document.
fn one_step_added(shell: &Shell, before: &Before) -> bool {
    Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The number of segments of the freehand circle `freehand_circle_selected` draws.
const FREEHAND_EDGES: usize = 10;

/// Draws a freehand circle of radius 50 mm fitted to 360 samples at 0.01 mm, which leaves it
/// selected, and hides the properties panel.
fn freehand_circle_selected(shell: &mut Shell) {
    let samples: Vec<Value> = (0..360)
        .map(|i| {
            let angle = f64::from(i).to_radians();
            Value::Point(dvec2(50.0 * angle.cos(), 50.0 * angle.sin()))
        })
        .collect();
    let params = [
        ("samples", Value::List(samples)),
        ("tolerance", Value::mm(0.01)),
    ];
    shell.run_pattern("pattern.create_freehand", &params);
    click_menu(shell, &properties_toggle());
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

/// The start handle offset of the first outline segment of the first piece, in millimetres.
fn handle_start_of_first_segment(shell: &Shell) -> glam::DVec2 {
    let segment = first_piece(shell).unwrap().outline.edges[0].segment;
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(segment).unwrap();
    SegmentView::read(object).unwrap().handle_start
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

/// Creates three 10 mm squares named Sleeve, then clears the selection the creation commands set.
fn three_sleeves(shell: &mut Shell) {
    let params = [
        ("width", Value::mm(10.0)),
        ("height", Value::mm(10.0)),
        ("name", Value::Text("Sleeve".to_owned())),
    ];
    for _ in 0..3 {
        shell.run_pattern("pattern.create_rectangle", &params);
    }
    shell.run_command("canvas.clear_selection");
}

/// Creates three 10 mm squares with lower left corners at (0, 0), (30, 20) and (100, 5) and selects
/// the three pieces.
fn three_offset_squares(shell: &mut Shell) {
    for (x, y) in [(0.0, 0.0), (30.0, 20.0), (100.0, 5.0)] {
        let params = [
            ("corner", Value::Point(glam::dvec2(x, y))),
            ("width", Value::mm(10.0)),
            ("height", Value::mm(10.0)),
        ];
        shell.run_pattern("pattern.create_rectangle", &params);
    }
    shell.run_command("pattern.select_all_pieces");
}

/// The lower left corners of the pieces of the active document, in id order.
fn piece_corners(shell: &Shell) -> Vec<glam::DVec2> {
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    geometry
        .pieces()
        .iter()
        .map(|piece| piece_bounds(shell, piece.id).min)
        .collect()
}

/// Selects the first piece of the active document.
fn select_first_piece(shell: &mut Shell) {
    let first = PatternGeometry::build(
        shell
            .app()
            .session()
            .active_document()
            .expect("a document is open")
            .editor()
            .document(),
    )
    .pieces()[0]
        .id;
    let handle = shell.app().session().active().expect("a document is open");
    shell
        .app_mut()
        .session_mut()
        .set_selection(handle, Selection::from_ids([first]));
    shell.step();
}

/// The number of selected objects of the active document.
fn selected_count(shell: &Shell) -> usize {
    let open = shell.app().session().active_document();
    open.map_or(0, |open| open.selection().len())
}

/// Whether the first piece of the active document is locked.
fn first_piece_locked(shell: &Shell) -> bool {
    let open = shell
        .app()
        .session()
        .active_document()
        .expect("a document is open");
    let geometry = PatternGeometry::build(open.editor().document());
    geometry.is_locked(geometry.pieces()[0].id)
}

/// Whether the command changed the selection to `count` objects and left the undo log alone.
fn selection_only(shell: &Shell, before: &Before, count: usize) -> bool {
    selected_count(shell) == count && Before::of(shell).undo_len == before.undo_len
}

/// Whether the first piece is locked, the selection is empty and the command added one undo step.
fn locked_and_cleared(shell: &Shell, before: &Before) -> bool {
    first_piece_locked(shell)
        && selected_count(shell) == 0
        && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
}

/// The first piece of the active document.
fn first_piece_id(shell: &Shell) -> seamwright_doc::ObjectId {
    let open = shell
        .app()
        .session()
        .active_document()
        .expect("a document is open");
    PatternGeometry::build(open.editor().document()).pieces()[0].id
}

/// Whether the command added one undo step and `changed` holds for the first piece.
fn one_step_and(
    shell: &Shell,
    before: &Before,
    changed: impl FnOnce(&Shell, seamwright_doc::ObjectId) -> bool,
) -> bool {
    Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
        && changed(shell, first_piece_id(shell))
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
        Case::new("pattern.move")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Delta X", "5"), ("Delta Y", "0")])
            .check(|shell, before| {
                one_step_and(shell, before, |shell, piece| {
                    (piece_bounds(shell, piece).min.x - 5.0).abs() < 1e-9
                })
            }),
        Case::new("pattern.rotate")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Angle", "30")])
            .check(|shell, before| {
                one_step_and(shell, before, |shell, piece| {
                    (piece_rotation(shell, piece) - 30f64.to_radians()).abs() < 1e-9
                })
            }),
        Case::new("pattern.scale")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("X", "2"), ("Y", "2")])
            .check(|shell, before| {
                one_step_and(shell, before, |shell, piece| {
                    (piece_bounds(shell, piece).size().x - 400.0).abs() < 1e-9
                })
            }),
        Case::new("pattern.flip")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Axis", "Horizontal")])
            .check(|shell, before| {
                one_step_and(shell, before, |shell, piece| {
                    (piece_rotation(shell, piece).abs() - std::f64::consts::PI).abs() < 1e-9
                })
            }),
        Case::new("pattern.align")
            .setup(|shell, _| three_offset_squares(shell))
            .values(&[("Mode", "Left")])
            .check(|shell, before| {
                let corners = piece_corners(shell);
                corners.iter().all(|corner| corner.x.abs() < 1e-9)
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.distribute")
            .setup(|shell, _| three_offset_squares(shell))
            .values(&[("Axis", "X")])
            .check(|shell, before| {
                let corners = piece_corners(shell);
                (corners[1].x - 50.0).abs() < 1e-9
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.select_all_pieces")
            .setup(|shell, _| three_sleeves(shell))
            .check(|shell, before| selection_only(shell, before, 3)),
        Case::new("pattern.invert_selection")
            .setup(|shell, _| {
                three_sleeves(shell);
                select_first_piece(shell);
            })
            .check(|shell, before| selection_only(shell, before, 2)),
        Case::new("pattern.select_same")
            .setup(|shell, _| {
                three_sleeves(shell);
                select_first_piece(shell);
            })
            .values(&[("Param", "name")])
            .check(|shell, before| selection_only(shell, before, 3)),
        Case::new("pattern.lock_selection")
            .setup(|shell, _| big_rectangle(shell))
            .check(locked_and_cleared),
        Case::new("pattern.lock_all")
            .setup(|shell, _| big_rectangle(shell))
            .values(&[("Category", "Pieces")])
            .check(|shell, before| {
                first_piece_locked(shell)
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.unlock_all")
            .setup(|shell, _| {
                big_rectangle(shell);
                shell.run_command("pattern.lock_selection");
            })
            .check(|shell, before| {
                !first_piece_locked(shell)
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.copy")
            .setup(|shell, _| big_rectangle(shell))
            .check(|shell, before| {
                shell.app().session().clipboard_serial() == 1
                    && Before::of(shell).undo_len == before.undo_len
            }),
        Case::new("pattern.delete")
            .setup(|shell, _| big_rectangle(shell))
            .check(|shell, before| {
                pieces(shell) == 0 && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.paste")
            .setup(|shell, _| copied_rectangle(shell))
            .check(one_piece_pasted),
        Case::new("pattern.mirror_paste")
            .setup(|shell, _| copied_rectangle(shell))
            .check(one_piece_pasted),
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
        Case::new("pattern.set_handle")
            .setup(|shell, _| bezier_with_segment_selected(shell))
            .values(&[("End", "Start"), ("Offset X", "0"), ("Offset Y", "30")])
            .check(|shell, before| {
                handle_start_of_first_segment(shell) == dvec2(0.0, 30.0)
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.bend_segment")
            .setup(|shell, _| rectangle_with_segment_selected(shell))
            .values(&[("Length fraction", "0.5"), ("To X", "100"), ("To Y", "-30")])
            .check(|shell, before| {
                outline_shapes(shell)[0] == SegmentShape::Bezier
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.scale_curvature")
            .setup(|shell, _| bezier_with_segment_selected(shell))
            .values(&[("Factor", "2")])
            .check(|shell, before| {
                handle_start_of_first_segment(shell) == dvec2(40.0, 80.0)
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.smooth_corner")
            .setup(|shell, _| rectangle_with_vertex_selected(shell))
            .values(&[("Length", "20")])
            .check(|shell, before| outline_split(shell, before, 5)),
        Case::new("pattern.reduce_points")
            .setup(|shell, _| freehand_circle_selected(shell))
            .values(&[("Mode", "By tolerance"), ("Tolerance", "0.2")])
            .check(|shell, before| {
                outline_shapes(shell).len() < FREEHAND_EDGES
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("pattern.add_guide")
            .values(&[("Origin X", "0"), ("Origin Y", "10")])
            .check(|shell, before| {
                let all = guides(shell);
                all.len() == 1 && all[0].origin == dvec2(0.0, 10.0) && one_step_added(shell, before)
            }),
        Case::new("pattern.add_guide_along_segment")
            .setup(|shell, _| rectangle_with_segment_selected(shell))
            .check(|shell, before| guides(shell).len() == 1 && one_step_added(shell, before)),
        Case::new("pattern.add_guide_through_points")
            .setup(|shell, _| rectangle_with_two_vertices_selected(shell))
            .check(|shell, before| guides(shell).len() == 1 && one_step_added(shell, before)),
        Case::new("pattern.move_guide")
            .setup(|shell, _| guide_selected(shell))
            .values(&[("Distance", "5")])
            .check(|shell, before| {
                guides(shell)[0].origin == dvec2(0.0, 15.0) && one_step_added(shell, before)
            }),
        Case::new("pattern.flip_guide")
            .setup(|shell, _| guide_selected(shell))
            .check(|shell, before| {
                guides(shell)[0].angle == std::f64::consts::FRAC_PI_2
                    && one_step_added(shell, before)
            }),
        Case::new("pattern.offset_guides")
            .setup(|shell, _| guide_selected(shell))
            .values(&[("Interval", "10")])
            .check(|shell, before| guides(shell).len() == 2 && one_step_added(shell, before)),
        Case::new("pattern.delete_all_guides")
            .setup(|shell, _| guide_selected(shell))
            .check(|shell, before| guides(shell).is_empty() && one_step_added(shell, before)),
        Case::new("pattern.curve_to_curve_points")
            .setup(|shell, _| bezier_with_segment_selected(shell))
            .check(|shell, before| {
                outline_shapes(shell)[0] == SegmentShape::Spline
                    && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
    ]
}
