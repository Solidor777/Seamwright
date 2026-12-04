// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the delete command: dependents, merged segments, internal contour splits, curve
//! treatment, locks and the references left behind.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{
    ContourRole, PatternError, PatternGeometry, SegmentShape, SegmentView, Severity,
};
use seamwright_doc::{ObjectId, ParamName, ParamType, Value};
use seamwright_geom::Path;

use crate::builtin::CMD_DELETE;
use crate::builtin::pattern::fixtures::{
    assert_close, assert_point_close, bodice_like_document, corner, dangling_references,
    deletable_targets, document, edge_curves, geometry, internal, internals_len, lock,
    pattern_session, piece_of, polygon, rect, run, selected, set_selected, snapshot, undo,
    undo_len, vertex,
};
use crate::builtin::pattern::ops::{EdgeDesc, NodeDesc};
use crate::builtin::pattern::points::SPLIT_MARGIN_MM;
use crate::{CommandError, CommandId, PromptLayout, Session};

/// Runs the delete command on `objects`.
fn delete(session: &mut Session, objects: Vec<ObjectId>) -> Result<(), CommandError> {
    run(session, CMD_DELETE, &[("objects", Value::RefList(objects))])
}

/// Runs the delete command on `objects` with the curve treatment `curves`.
fn delete_with(
    session: &mut Session,
    objects: Vec<ObjectId>,
    curves: &str,
) -> Result<(), CommandError> {
    let params = [
        ("objects", Value::RefList(objects)),
        ("curves", Value::Choice(curves.to_owned())),
    ];
    run(session, CMD_DELETE, &params)
}

/// The typed values of the segment `id`.
fn segment(session: &Session, id: ObjectId) -> SegmentView {
    SegmentView::read(document(session).object(id).unwrap()).unwrap()
}

/// The outline path of edge `index` of `piece` as one path.
fn edge_path(session: &Session, piece: ObjectId, index: usize) -> Path {
    Path::new(edge_curves(session, piece, index), false).unwrap()
}

/// A spline node at `(x, y)` whose edge runs through `via`.
fn spline_node(x: f64, y: f64, via: &[(f64, f64)]) -> NodeDesc {
    NodeDesc {
        at: dvec2(x, y),
        smooth: false,
        edge: EdgeDesc::Spline {
            via: via.iter().map(|(x, y)| dvec2(*x, *y)).collect(),
            start_handle: DVec2::ZERO,
            end_handle: DVec2::ZERO,
        },
    }
}

/// The largest distance in millimetres from a sample of `candidate` to `original`.
fn deviation(candidate: &Path, original: &Path) -> f64 {
    let samples = 400;
    (0..=samples)
        .map(|i| {
            let at = candidate.length() * f64::from(i) / f64::from(samples);
            let point = candidate.point_at_length(at).unwrap().point;
            original.closest(point).point.distance(point)
        })
        .fold(0.0, f64::max)
}

/// Deleting a piece takes its internal shape, outline, segments and points, and undo restores it.
#[test]
fn deleting_a_piece_takes_everything_it_owns() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(100.0, 50.0));
    let params = [
        ("size", Value::mm(10.0)),
        ("piece", Value::Ref(Some(piece))),
    ];
    run(&mut s, "pattern.add_internal_circle", &params).unwrap();
    let before = snapshot(&s);
    delete(&mut s, vec![piece]).unwrap();
    assert!(document(&s).is_empty());
    assert!(selected(&s).is_empty());
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A deleted vertex joins its two lines into one line.
#[test]
fn deleting_a_vertex_merges_its_segments() {
    let mut s = pattern_session();
    let corners = [
        (0.0, 0.0),
        (50.0, 0.0),
        (100.0, 0.0),
        (100.0, 50.0),
        (0.0, 50.0),
    ];
    let piece = polygon(&mut s, &corners);
    let mid = vertex(&s, piece, 1);
    let before = snapshot(&s);
    delete(&mut s, vec![mid]).unwrap();
    let g = geometry(&s);
    let outline = &g.piece(piece).unwrap().outline;
    assert_eq!(outline.vertices().len(), 4);
    assert_eq!(outline.edges[0].shape, SegmentShape::Line);
    assert_close(outline.edges[0].length, 100.0, 1e-9);
    assert!(document(&s).object(mid).is_none());
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A triangle keeps its three vertices.
#[test]
fn deleting_a_triangle_vertex_is_refused() {
    let mut s = pattern_session();
    let piece = polygon(&mut s, &[(0.0, 0.0), (50.0, 0.0), (0.0, 50.0)]);
    let v = vertex(&s, piece, 0);
    let before = snapshot(&s);
    let error = delete(&mut s, vec![v]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::WouldDegenerate(v).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(undo_len(&s), 1);
}

/// A hole opens into an internal line, and an open line splits in two.
#[test]
fn deleting_internal_segments_opens_or_splits() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let params = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("piece", Value::Ref(Some(piece))),
        ("role", Value::Choice("hole".into())),
    ];
    run(&mut s, "pattern.add_internal_rectangle", &params).unwrap();
    let hole = internal(&s, piece, 0);
    delete(&mut s, vec![hole.edges[0].segment]).unwrap();
    let opened = internal(&s, piece, 0);
    assert!(!opened.closed);
    assert_eq!(opened.role, ContourRole::Internal);
    assert_eq!(opened.edges.len(), 3);
    assert_eq!(opened.edges[0].segment, hole.edges[1].segment);
    delete(&mut s, vec![opened.edges[1].segment]).unwrap();
    assert_eq!(internals_len(&s, piece), 2);
    assert_eq!(internal(&s, piece, 0).edges.len(), 1);
    assert_eq!(internal(&s, piece, 1).edges.len(), 1);
    assert!(dangling_references(document(&s)).is_empty());
}

/// An open line loses an end, then its last segment takes the whole line with it.
#[test]
fn deleting_the_end_of_an_open_line_shortens_and_then_removes_it() {
    let mut s = pattern_session();
    let ids = bodice_like_document(&mut s);
    delete(&mut s, vec![ids.line_points[2]]).unwrap();
    assert_eq!(internal(&s, ids.piece, 0).edges.len(), 1);
    assert!(document(&s).object(ids.line_points[2]).is_none());
    assert!(document(&s).object(ids.line_segments[1]).is_none());
    delete(&mut s, vec![ids.line_points[0]]).unwrap();
    assert_eq!(internals_len(&s, ids.piece), 2);
    assert!(document(&s).object(ids.line).is_none());
    assert!(dangling_references(document(&s)).is_empty());
}

/// A closed internal shape of three vertices is deleted whole by a vertex delete.
#[test]
fn a_closed_internal_triangle_is_deleted_with_its_vertex() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(200.0, 100.0));
    let params = [
        (
            "vertices",
            Value::List(vec![
                Value::Point(dvec2(20.0, 20.0)),
                Value::Point(dvec2(60.0, 20.0)),
                Value::Point(dvec2(40.0, 60.0)),
            ]),
        ),
        ("piece", Value::Ref(Some(piece))),
    ];
    run(&mut s, "pattern.add_internal_polygon", &params).unwrap();
    let triangle = internal(&s, piece, 0);
    delete(&mut s, vec![triangle.edges[0].start]).unwrap();
    assert_eq!(internals_len(&s, piece), 0);
    assert!(document(&s).object(triangle.id).is_none());
    // Piece, outline contour, four points and four segments remain.
    assert_eq!(document(&s).len(), 10);
}

/// Every kind of target leaves the document with no reference to a missing object and no piece
/// the build rejects, whether the delete runs or is refused.
#[test]
fn every_delete_leaves_no_dangling_reference() {
    for (n, target) in deletable_targets().into_iter().enumerate() {
        let mut s = pattern_session();
        let ids = bodice_like_document(&mut s);
        let objects = target(&s, &ids);
        let before = snapshot(&s);
        let result = delete(&mut s, objects);
        assert!(dangling_references(document(&s)).is_empty(), "target {n}");
        let errors = geometry(&s)
            .issues()
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
            .count();
        assert_eq!(errors, 0, "target {n}");
        match result {
            Ok(()) => {
                assert!(selected(&s).is_empty(), "target {n}");
                undo(&mut s);
                assert_eq!(snapshot(&s).content(), before.content(), "target {n}");
            }
            Err(_) => assert_eq!(snapshot(&s).content(), before.content(), "target {n}"),
        }
    }
}

/// A spline loses its last curve point and becomes a line with automatic handles or a Bezier with
/// explicit ones.
#[test]
fn deleting_the_last_via_makes_a_bezier_or_line() {
    let mut s = pattern_session();
    let nodes = vec![
        spline_node(0.0, 0.0, &[(50.0, 20.0)]),
        NodeDesc {
            at: dvec2(100.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(100.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(0.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
    ];
    let piece = piece_of(&mut s, nodes);
    let edge = geometry(&s).piece(piece).unwrap().outline.edges[0].clone();
    delete(&mut s, vec![edge.via[0]]).unwrap();
    assert_eq!(segment(&s, edge.segment).shape, SegmentShape::Line);
    assert!(document(&s).object(edge.via[0]).is_none());

    let mut s = pattern_session();
    let nodes = vec![
        NodeDesc {
            at: dvec2(0.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Spline {
                via: vec![dvec2(50.0, 20.0)],
                start_handle: dvec2(10.0, 15.0),
                end_handle: dvec2(-10.0, 15.0),
            },
        },
        NodeDesc {
            at: dvec2(100.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(100.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(0.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
    ];
    let piece = piece_of(&mut s, nodes);
    let edge = geometry(&s).piece(piece).unwrap().outline.edges[0].clone();
    delete(&mut s, vec![edge.via[0]]).unwrap();
    let after = segment(&s, edge.segment);
    assert_eq!(after.shape, SegmentShape::Bezier);
    assert_point_close(after.handle_start, dvec2(10.0, 15.0), 1e-12);
    assert_point_close(after.handle_end, dvec2(-10.0, 15.0), 1e-12);
}

/// A spline with several curve points keeps the others when one is deleted.
#[test]
fn deleting_one_of_several_vias_keeps_the_spline() {
    let mut s = pattern_session();
    let nodes = vec![
        spline_node(0.0, 0.0, &[(30.0, 20.0), (70.0, 20.0)]),
        NodeDesc {
            at: dvec2(100.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(100.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(0.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
    ];
    let piece = piece_of(&mut s, nodes);
    let edge = geometry(&s).piece(piece).unwrap().outline.edges[0].clone();
    delete(&mut s, vec![edge.via[0]]).unwrap();
    let after = segment(&s, edge.segment);
    assert_eq!(after.shape, SegmentShape::Spline);
    assert_eq!(after.via, vec![edge.via[1]]);
}

/// Deleting a vertex between a line and a Bezier gives a Bezier with the cubic-form outer
/// handles, and between a conic and a line a Bezier with the conic's scaled handle.
#[test]
fn a_vertex_between_mixed_segments_gives_a_bezier() {
    let mut s = pattern_session();
    let ids = bodice_like_document(&mut s);
    delete(&mut s, vec![ids.vertices[1]]).unwrap();
    let merged = segment(&s, ids.outline_segments[0]);
    assert_eq!(merged.shape, SegmentShape::Bezier);
    assert_eq!(merged.end, ids.vertices[2]);
    assert_point_close(merged.handle_start, dvec2(200.0 / 3.0, 0.0), 1e-12);
    assert_point_close(merged.handle_end, dvec2(-20.0, 10.0), 1e-12);

    let mut s = pattern_session();
    let conic = NodeDesc {
        at: dvec2(0.0, 0.0),
        smooth: false,
        edge: EdgeDesc::Conic {
            control: dvec2(50.0, 30.0),
            weight: 2.0,
        },
    };
    let nodes = vec![
        conic,
        NodeDesc {
            at: dvec2(100.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(100.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(0.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
    ];
    let piece = piece_of(&mut s, nodes);
    let edges = geometry(&s).piece(piece).unwrap().outline.edges.clone();
    delete(&mut s, vec![edges[0].end]).unwrap();
    let merged = segment(&s, edges[0].segment);
    assert_eq!(merged.shape, SegmentShape::Bezier);
    assert_point_close(merged.handle_start, dvec2(50.0, 30.0) * (4.0 / 3.0), 1e-12);
    assert_point_close(
        merged.handle_end,
        dvec2(-100.0, 0.0) / 3.0 * 0.0
            + dvec2(0.0, -50.0) / 3.0 * 0.0
            + (dvec2(100.0, 0.0) - dvec2(100.0, -50.0)) / 3.0,
        1e-12,
    );
}

/// Two splines join into one spline that holds both lists of curve points in order.
#[test]
fn two_splines_merge_their_curve_points() {
    let mut s = pattern_session();
    let nodes = vec![
        spline_node(0.0, 0.0, &[(25.0, 20.0)]),
        spline_node(50.0, 0.0, &[(75.0, 20.0)]),
        NodeDesc {
            at: dvec2(100.0, 0.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
        NodeDesc {
            at: dvec2(50.0, -50.0),
            smooth: false,
            edge: EdgeDesc::Line,
        },
    ];
    let piece = piece_of(&mut s, nodes);
    let edges = geometry(&s).piece(piece).unwrap().outline.edges.clone();
    delete(&mut s, vec![edges[0].end]).unwrap();
    let merged = segment(&s, edges[0].segment);
    assert_eq!(merged.shape, SegmentShape::Spline);
    assert_eq!(merged.via, vec![edges[0].via[0], edges[1].via[0]]);
}

/// With keep_shape a deleted curve point leaves the curve within the margin of the original.
#[test]
fn keeping_the_shape_of_a_deleted_via_stays_within_the_margin() {
    let build = |s: &mut Session| {
        let nodes = vec![
            spline_node(0.0, 0.0, &[(30.0, 40.0), (70.0, 40.0)]),
            NodeDesc {
                at: dvec2(100.0, 0.0),
                smooth: false,
                edge: EdgeDesc::Line,
            },
            NodeDesc {
                at: dvec2(100.0, -50.0),
                smooth: false,
                edge: EdgeDesc::Line,
            },
            NodeDesc {
                at: dvec2(0.0, -50.0),
                smooth: false,
                edge: EdgeDesc::Line,
            },
        ];
        piece_of(s, nodes)
    };
    let mut s = pattern_session();
    let piece = build(&mut s);
    let original = edge_path(&s, piece, 0);
    let via = geometry(&s).piece(piece).unwrap().outline.edges[0].via[0];
    let before = snapshot(&s);
    delete_with(&mut s, vec![via], "keep_shape").unwrap();
    let kept = edge_path(&s, piece, 0);
    assert!(deviation(&kept, &original) <= SPLIT_MARGIN_MM + 1e-6);
    assert!((kept.length() - original.length()).abs() <= SPLIT_MARGIN_MM + 1e-6);
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());

    let mut s = pattern_session();
    let piece = build(&mut s);
    let via = geometry(&s).piece(piece).unwrap().outline.edges[0].via[0];
    delete_with(&mut s, vec![via], "change").unwrap();
    let changed = edge_path(&s, piece, 0);
    assert!(deviation(&changed, &original) > SPLIT_MARGIN_MM);
}

/// With keep_shape a deleted smooth vertex between two Beziers leaves the path within the margin.
#[test]
fn keeping_the_shape_of_a_deleted_vertex_stays_within_the_margin() {
    let mut s = pattern_session();
    let bezier = |x: f64, y: f64, hs: DVec2, he: DVec2| NodeDesc {
        at: dvec2(x, y),
        smooth: false,
        edge: EdgeDesc::Bezier {
            handle_start: hs,
            handle_end: he,
        },
    };
    let line = |x: f64, y: f64| NodeDesc {
        at: dvec2(x, y),
        smooth: false,
        edge: EdgeDesc::Line,
    };
    let nodes = vec![
        bezier(0.0, 0.0, dvec2(30.0, 30.0), dvec2(-30.0, 30.0)),
        bezier(100.0, 0.0, dvec2(30.0, -30.0), dvec2(20.0, 20.0)),
        line(60.0, -100.0),
        line(0.0, -80.0),
    ];
    let piece = piece_of(&mut s, nodes);
    let mut curves = edge_curves(&s, piece, 0);
    curves.extend(edge_curves(&s, piece, 1));
    let original = Path::new(curves, false).unwrap();
    let edges = geometry(&s).piece(piece).unwrap().outline.edges.clone();
    delete_with(&mut s, vec![edges[0].end], "keep_shape").unwrap();
    let merged = segment(&s, edges[0].segment);
    assert_eq!(merged.shape, SegmentShape::Spline);
    assert_eq!(merged.end, edges[1].end);
    let kept = edge_path(&s, piece, 0);
    assert!(deviation(&kept, &original) <= SPLIT_MARGIN_MM + 1e-6);
    assert!((kept.length() - original.length()).abs() <= SPLIT_MARGIN_MM + 1e-6);
}

/// The prompt layout the registered delete command asks for in the session's current selection.
fn prompt_layout(session: &Session) -> Option<PromptLayout> {
    let id = CommandId::parse(CMD_DELETE).unwrap();
    let decide = session.registry().command(&id).unwrap().prompt.unwrap();
    decide(session)
}

/// Selects `objects` and returns the choices the delete prompt offers for `curves`: `None` when
/// no prompt opens, `Some(None)` when it offers every option and `Some(Some(ids))` when it offers
/// only `ids`.
fn curve_choices(session: &mut Session, objects: &[ObjectId]) -> Option<Option<Vec<String>>> {
    set_selected(session, objects);
    prompt_layout(session).map(|layout| {
        assert_eq!(layout.fields.len(), 1);
        assert_eq!(layout.fields[0].name, "curves");
        layout.fields[0].choices.clone()
    })
}

/// The ids of a vertex of the outline of a piece with a smooth and a sharp curve vertex: the sharp
/// one where a line meets a Bezier, the smooth one where the Bezier meets a line.
fn sharp_and_smooth_vertices(session: &mut Session) -> (ObjectId, ObjectId) {
    let node = |x: f64, y: f64, smooth: bool, edge: EdgeDesc| NodeDesc {
        at: dvec2(x, y),
        smooth,
        edge,
    };
    let bezier = EdgeDesc::Bezier {
        handle_start: dvec2(20.0, 10.0),
        handle_end: dvec2(-20.0, 10.0),
    };
    let nodes = vec![
        node(0.0, 0.0, false, EdgeDesc::Line),
        node(100.0, 0.0, false, bezier),
        node(100.0, 50.0, true, EdgeDesc::Line),
        node(0.0, 50.0, false, EdgeDesc::Line),
    ];
    let piece = piece_of(session, nodes);
    (vertex(session, piece, 1), vertex(session, piece, 2))
}

/// The delete prompt opens only when a curve changes.
#[test]
fn only_a_curve_change_opens_the_delete_prompt() {
    let mut s = pattern_session();
    assert!(prompt_layout(&s).is_none());
    let ids = bodice_like_document(&mut s);
    assert!(curve_choices(&mut s, &[ids.via]).is_some());
    assert!(curve_choices(&mut s, &[ids.vertices[1]]).is_some());
    assert!(curve_choices(&mut s, &[ids.vertices[2]]).is_some());
    assert!(curve_choices(&mut s, &[ids.vertices[0]]).is_none());
    assert!(curve_choices(&mut s, &[ids.line_points[1]]).is_none());
    assert!(curve_choices(&mut s, &[ids.piece]).is_none());
    assert!(curve_choices(&mut s, &[ids.piece, ids.via]).is_none());
    assert!(curve_choices(&mut s, &[ids.guide]).is_none());
}

/// A vertex whose point is not smooth is a sharp corner: only changing the curve is offered.
#[test]
fn a_sharp_corner_offers_only_changing_the_curve() {
    let mut s = pattern_session();
    let (sharp, _) = sharp_and_smooth_vertices(&mut s);
    let only = Some(Some(vec!["change".to_owned()]));
    assert_eq!(curve_choices(&mut s, &[sharp]), only);
}

/// A smooth vertex and a curve point offer both answers.
#[test]
fn a_smooth_vertex_and_a_curve_point_offer_both_answers() {
    let mut s = pattern_session();
    let (_, smooth) = sharp_and_smooth_vertices(&mut s);
    assert_eq!(curve_choices(&mut s, &[smooth]), Some(None));
    let ids = bodice_like_document(&mut s);
    assert_eq!(curve_choices(&mut s, &[ids.via]), Some(None));
}

/// One answer applies to every curve a delete changes, so a sharp corner among smooth vertices
/// and curve points leaves only changing the curve; a sharp corner between two lines changes no
/// curve and does not count.
#[test]
fn one_sharp_corner_in_a_delete_offers_only_changing_the_curve() {
    let mut s = pattern_session();
    let (sharp, smooth) = sharp_and_smooth_vertices(&mut s);
    let only = Some(Some(vec!["change".to_owned()]));
    assert_eq!(curve_choices(&mut s, &[smooth, sharp]), only);
    let piece = piece_of(
        &mut s,
        vec![
            corner(0.0, 0.0),
            corner(100.0, 0.0),
            corner(100.0, 50.0),
            corner(0.0, 50.0),
        ],
    );
    let line_corner = vertex(&s, piece, 1);
    assert_eq!(curve_choices(&mut s, &[line_corner]), None);
}

/// The prompt layout leaves the command's parameter alone, so a script can still send
/// `keep_shape` for any vertex.
#[test]
fn the_curves_parameter_keeps_both_choices() {
    let s = pattern_session();
    let id = CommandId::parse(CMD_DELETE).unwrap();
    let def = s.registry().command(&id).unwrap();
    let curves = def.params.get(&ParamName::new("curves").unwrap()).unwrap();
    let ParamType::Choice { options } = &curves.ty else {
        panic!("curves is a choice");
    };
    let ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
    assert_eq!(ids, ["change", "keep_shape"]);
}

/// An outline segment cannot be deleted.
#[test]
fn deleting_an_outline_segment_is_refused() {
    let mut s = pattern_session();
    let ids = bodice_like_document(&mut s);
    let target = ids.outline_segments[0];
    let before = snapshot(&s);
    let error = delete(&mut s, vec![target]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::WouldDegenerate(target).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// An outline contour cannot be deleted without its piece.
#[test]
fn deleting_an_outline_contour_is_refused() {
    let mut s = pattern_session();
    let ids = bodice_like_document(&mut s);
    let outline = geometry(&s).piece(ids.piece).unwrap().outline.id;
    let before = snapshot(&s);
    let error = delete(&mut s, vec![outline]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::WouldDegenerate(outline).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A locked piece in the selection refuses the whole delete.
#[test]
fn a_locked_target_refuses_the_whole_delete() {
    let mut s = pattern_session();
    let open = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let fixed = rect(&mut s, dvec2(50.0, 0.0), dvec2(10.0, 10.0));
    lock(&mut s, fixed);
    let before = snapshot(&s);
    let steps = undo_len(&s);
    let error = delete(&mut s, vec![open, fixed]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::Locked(fixed).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
    assert_eq!(undo_len(&s), steps);
}

/// A locked segment next to a deleted vertex refuses the delete.
#[test]
fn a_locked_neighbour_segment_refuses_a_vertex_delete() {
    let mut s = pattern_session();
    let piece = polygon(
        &mut s,
        &[
            (0.0, 0.0),
            (50.0, 0.0),
            (100.0, 0.0),
            (100.0, 50.0),
            (0.0, 50.0),
        ],
    );
    let edges = geometry(&s).piece(piece).unwrap().outline.edges.clone();
    lock(&mut s, edges[1].segment);
    let before = snapshot(&s);
    let error = delete(&mut s, vec![edges[0].end]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::Locked(edges[1].segment).message())
    );
    assert_eq!(snapshot(&s).content(), before.content());
}

/// With nothing listed and nothing selected the command refuses.
#[test]
fn deleting_with_no_selection_is_refused() {
    let mut s = pattern_session();
    let error = run(&mut s, CMD_DELETE, &[]).unwrap_err();
    assert_eq!(
        error,
        CommandError::Failed(PatternError::NothingSelected.message())
    );
}

/// With no list the command deletes the selection, and nothing stays selected.
#[test]
fn an_empty_list_deletes_the_selection() {
    let mut s = pattern_session();
    let piece = rect(&mut s, DVec2::ZERO, dvec2(10.0, 10.0));
    let other = rect(&mut s, dvec2(50.0, 0.0), dvec2(10.0, 10.0));
    set_selected(&mut s, &[piece]);
    let before = snapshot(&s);
    run(&mut s, CMD_DELETE, &[]).unwrap();
    assert!(document(&s).object(piece).is_none());
    assert!(document(&s).object(other).is_some());
    assert!(selected(&s).is_empty());
    assert_eq!(PatternGeometry::build(document(&s)).pieces().len(), 1);
    undo(&mut s);
    assert_eq!(snapshot(&s).content(), before.content());
}

/// A piece listed with its own points deletes once and leaves nothing behind.
#[test]
fn a_piece_with_its_own_points_deletes_cleanly() {
    let mut s = pattern_session();
    let ids = bodice_like_document(&mut s);
    let mut objects = vec![ids.piece, ids.via, ids.hole];
    objects.extend(&ids.vertices);
    delete(&mut s, objects).unwrap();
    assert_eq!(document(&s).len(), 1);
    assert!(document(&s).object(ids.guide).is_some());
}
