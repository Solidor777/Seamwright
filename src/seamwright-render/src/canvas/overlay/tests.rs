// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the overlay scene.

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{ObjectId, ParamName, Value};

use super::{Marker, OverlayInput, RubberBand, build_overlay};
use crate::canvas::{
    CanvasPalette, CanvasScene, HandleEnd, LineInstance, PickTarget, PointInstance, PointShape,
    Viewport,
};
use crate::fixtures::{bezier_piece, geometry_and, guide, rect_piece};

/// A 200 by 200 point viewport at zoom 1 centred on the pattern origin.
fn view() -> Viewport {
    Viewport::new(dvec2(200.0, 200.0))
}

/// The overlay of `input` over `g` with the light palette.
fn overlay(g: &PatternGeometry, input: &OverlayInput) -> CanvasScene {
    build_overlay(g, &view(), input, &CanvasPalette::light())
}

/// The lines of `scene` with the colour `colour`.
fn lines_of(scene: &CanvasScene, colour: crate::canvas::Rgba) -> Vec<LineInstance> {
    scene
        .lines
        .iter()
        .copied()
        .filter(|l| l.colour == colour)
        .collect()
}

/// The points of `scene` with the colour `colour`.
fn points_of(scene: &CanvasScene, colour: crate::canvas::Rgba) -> Vec<PointInstance> {
    scene
        .points
        .iter()
        .copied()
        .filter(|p| p.colour == colour)
        .collect()
}

/// A 10 mm square piece, with its first point and first segment.
fn square() -> (PatternGeometry, ObjectId, ObjectId, ObjectId) {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)));
    let outline = &g.piece(piece).unwrap().outline;
    let (point, segment) = (outline.vertices()[0], outline.edges[0].segment);
    (g, piece, point, segment)
}

/// A parameter name known to be valid.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// An empty input draws nothing.
#[test]
fn an_empty_input_draws_nothing() {
    let (g, ..) = square();
    let o = overlay(&g, &OverlayInput::default());
    assert!(o.lines.is_empty() && o.fills.is_empty() && o.points.is_empty());
}

/// A selected piece draws its four outline lines in the selection colour and width.
#[test]
fn a_selected_piece_draws_its_outline() {
    let (g, piece, ..) = square();
    let input = OverlayInput {
        selection: vec![piece],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    let palette = CanvasPalette::light();
    assert_eq!(o.lines.len(), 4);
    assert!(
        o.lines
            .iter()
            .all(|l| l.colour == palette.selection && l.width == 2.5)
    );
}

/// A box band draws its outline and two fill triangles; a lasso draws an outline and no fill.
#[test]
fn the_rubber_band_draws_a_box_with_fill_and_a_lasso_without() {
    let (g, ..) = square();
    let boxed = OverlayInput {
        rubber_band: Some(RubberBand::Box {
            from: DVec2::ZERO,
            to: dvec2(5.0, 5.0),
        }),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &boxed);
    assert_eq!(o.lines.len(), 4);
    assert_eq!(o.fills.len(), 6);
    assert!(o.lines.iter().all(|l| l.width == 1.0));
    let lasso = OverlayInput {
        rubber_band: Some(RubberBand::Lasso(vec![
            DVec2::ZERO,
            dvec2(5.0, 0.0),
            dvec2(5.0, 5.0),
        ])),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &lasso);
    assert_eq!(o.lines.len(), 3);
    assert!(o.fills.is_empty());
}

/// A hovered piece draws its outline in the hover colour at the hover width.
#[test]
fn a_hovered_piece_draws_its_outline_in_the_hover_colour() {
    let (g, piece, ..) = square();
    let input = OverlayInput {
        hover: Some(PickTarget::Piece(piece)),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    let hover = lines_of(&o, CanvasPalette::light().hover);
    assert_eq!(hover.len(), 4);
    assert!(hover.iter().all(|l| l.width == 2.0));
    assert_eq!(o.lines.len(), 4);
}

/// A hovered point draws a ring marker at the point.
#[test]
fn a_hovered_point_draws_a_ring() {
    let (g, _, point, _) = square();
    let input = OverlayInput {
        hover: Some(PickTarget::Point(point)),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.points.len(), 1);
    let ring = o.points[0];
    assert_eq!(ring.shape, PointShape::Ring);
    assert_eq!(ring.colour, CanvasPalette::light().hover);
    assert_eq!(ring.at, [0.0, 0.0]);
    assert_eq!(ring.radius, 4.0);
}

/// A hovered handle draws a small ring at the handle and no line.
#[test]
fn a_hovered_handle_draws_a_ring_at_the_handle() {
    let (g, seg) = geometry_and(bezier_piece);
    let input = OverlayInput {
        hover: Some(PickTarget::Handle {
            segment: seg,
            end: HandleEnd::Start,
        }),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert!(o.lines.is_empty());
    assert_eq!(o.points.len(), 1);
    assert_eq!(o.points[0].shape, PointShape::Ring);
    assert_eq!(o.points[0].at, [10.0, 20.0]);
    assert_eq!(o.points[0].radius, 3.5);
}

/// A hovered segment draws one line along it in the hover colour.
#[test]
fn a_hovered_segment_draws_one_hover_line() {
    let (g, _, _, segment) = square();
    let input = OverlayInput {
        hover: Some(PickTarget::Segment {
            segment,
            t: 0.5,
            at: dvec2(5.0, 0.0),
        }),
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.lines.len(), 1);
    let line = o.lines[0];
    assert_eq!((line.a, line.b), ([0.0, 0.0], [10.0, 0.0]));
    assert_eq!(
        (line.width, line.colour),
        (2.0, CanvasPalette::light().hover)
    );
}

/// A selected segment draws one thick line along it in the selection colour.
#[test]
fn a_selected_segment_draws_a_thick_line() {
    let (g, _, _, segment) = square();
    let input = OverlayInput {
        selection: vec![segment],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.lines.len(), 1);
    let line = o.lines[0];
    assert_eq!((line.a, line.b), ([0.0, 0.0], [10.0, 0.0]));
    assert_eq!(
        (line.width, line.colour),
        (3.0, CanvasPalette::light().selection)
    );
}

/// A selected point draws a disc marker at the point.
#[test]
fn a_selected_point_draws_a_disc() {
    let (g, _, point, _) = square();
    let input = OverlayInput {
        selection: vec![point],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert!(o.lines.is_empty());
    assert_eq!(o.points.len(), 1);
    let disc = o.points[0];
    assert_eq!(disc.shape, PointShape::Disc);
    assert_eq!(disc.colour, CanvasPalette::light().selection);
    assert_eq!((disc.at, disc.radius), ([0.0, 0.0], 4.0));
}

/// A selected guide draws one line through the guide that spans the visible area.
#[test]
fn a_selected_guide_spans_the_visible_area() {
    let (g, id) = geometry_and(|tx| guide(tx, dvec2(0.0, 5.0), 0.0));
    let input = OverlayInput {
        selection: vec![id],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.lines.len(), 1);
    let line = o.lines[0];
    assert_eq!((line.a[1], line.b[1]), (5.0, 5.0));
    assert!(line.a[0].min(line.b[0]) < -100.0 && line.a[0].max(line.b[0]) > 100.0);
    assert_eq!(
        (line.width, line.colour),
        (2.5, CanvasPalette::light().selection)
    );
}

/// Handles of a selected Bezier segment show as arms and markers only when handles are shown.
#[test]
fn selected_bezier_segments_show_both_handles() {
    let (g, seg) = geometry_and(|tx| {
        let seg = bezier_piece(tx);
        tx.set(seg, &pn("handle_end"), Value::Point(dvec2(-10.0, 20.0)))
            .unwrap();
        seg
    });
    let palette = CanvasPalette::light();
    let mut input = OverlayInput {
        selection: vec![seg],
        ..OverlayInput::default()
    };
    let hidden = overlay(&g, &input);
    assert!(lines_of(&hidden, palette.handle).is_empty());
    assert!(points_of(&hidden, palette.handle).is_empty());
    input.show_handles = true;
    let shown = overlay(&g, &input);
    let arms = lines_of(&shown, palette.handle);
    assert_eq!(arms.len(), 2);
    assert_eq!((arms[0].a, arms[0].b), ([0.0, 0.0], [10.0, 20.0]));
    assert_eq!((arms[1].a, arms[1].b), ([100.0, 0.0], [90.0, 20.0]));
    assert!(arms.iter().all(|l| l.width == 1.0));
    let markers = points_of(&shown, palette.handle);
    assert_eq!(markers.len(), 2);
    assert_eq!((markers[0].at, markers[1].at), ([10.0, 20.0], [90.0, 20.0]));
    assert!(
        markers
            .iter()
            .all(|m| m.radius == 3.5 && m.shape == PointShape::Disc)
    );
}

/// A preview polyline closes only when asked and when it has more than two points.
#[test]
fn preview_lines_close_only_with_three_points() {
    let (g, ..) = square();
    let triangle = vec![DVec2::ZERO, dvec2(4.0, 0.0), dvec2(4.0, 4.0)];
    let input = OverlayInput {
        preview_lines: vec![
            (triangle.clone(), false),
            (triangle, true),
            (vec![DVec2::ZERO, dvec2(4.0, 0.0)], true),
        ],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.lines.len(), 2 + 3 + 1);
    assert!(
        o.lines
            .iter()
            .all(|l| l.width == 1.0 && l.colour == CanvasPalette::light().preview)
    );
    assert_eq!(o.lines[5].b, [4.0, 0.0]);
}

/// A preview point draws a small disc in the preview colour.
#[test]
fn preview_points_draw_small_discs() {
    let (g, ..) = square();
    let input = OverlayInput {
        preview_points: vec![dvec2(3.0, 4.0)],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.points.len(), 1);
    let disc = o.points[0];
    assert_eq!((disc.at, disc.radius), ([3.0, 4.0], 3.0));
    assert_eq!(
        (disc.shape, disc.colour),
        (PointShape::Disc, CanvasPalette::light().preview)
    );
}

/// A snap marker draws its own shape in the snap colour.
#[test]
fn snap_markers_draw_their_shape() {
    let (g, ..) = square();
    let input = OverlayInput {
        markers: vec![Marker {
            at: dvec2(1.0, 2.0),
            shape: PointShape::Square,
        }],
        ..OverlayInput::default()
    };
    let o = overlay(&g, &input);
    assert_eq!(o.points.len(), 1);
    let marker = o.points[0];
    assert_eq!((marker.at, marker.radius), ([1.0, 2.0], 4.0));
    assert_eq!(
        (marker.shape, marker.colour),
        (PointShape::Square, CanvasPalette::light().snap)
    );
}
