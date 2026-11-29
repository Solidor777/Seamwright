// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the document scene and the grid.

use glam::{DVec2, dvec2};
use seamwright_doc::ObjectId;

use super::{LabelKind, build_scene, grid_lines, guide_lines, scene_key};
use crate::canvas::{CanvasPalette, DisplayOptions, PieceStyle, PointShape, Rgba, Viewport};
use crate::fixtures::{
    assert_close, fill_area, geometry_and, geometry_of, guide, polygon_piece, rect_hole, rect_piece,
};

/// A light scene of `geometry` at the default view.
fn light_scene(
    geometry: &seamwright_doc::pattern::PatternGeometry,
    view: &Viewport,
    options: &DisplayOptions,
) -> super::CanvasScene {
    build_scene(geometry, view, options, &CanvasPalette::light())
}

/// A piece with a hole fills its area minus the hole and draws both outlines.
#[test]
fn scene_builds_fills_outlines_and_holes() {
    let g = geometry_of(|tx| {
        let p = rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0));
        rect_hole(tx, p, dvec2(40.0, 40.0), dvec2(20.0, 20.0));
    });
    let v = Viewport {
        centre: dvec2(50.0, 50.0),
        zoom: 2.0,
        size: dvec2(400.0, 400.0),
    };
    let scene = light_scene(&g, &v, &DisplayOptions::default());
    assert_close(fill_area(&scene), 9600.0, 1e-2);
    assert_eq!(scene.lines.len(), 8);
}

/// A figure-eight outline draws its lines and has no fill.
#[test]
fn self_intersecting_piece_gets_outline_but_no_fill() {
    let g = geometry_of(|tx| {
        polygon_piece(
            tx,
            &[
                dvec2(0.0, 0.0),
                dvec2(100.0, 100.0),
                dvec2(100.0, 0.0),
                dvec2(0.0, 100.0),
            ],
        );
    });
    let scene = light_scene(
        &g,
        &Viewport::new(dvec2(400.0, 400.0)),
        &DisplayOptions::default(),
    );
    assert!(scene.fills.is_empty());
    assert_eq!(scene.lines.len(), 4);
}

/// A piece 10 km from the origin keeps its position to well under half a point.
#[test]
fn scene_positions_stay_precise_far_from_the_origin() {
    let far = dvec2(1.0e7 + 123.456, 1.0e7 - 77.7);
    let g = geometry_of(|tx| {
        rect_piece(tx, far, dvec2(100.0, 100.0));
    });
    let v = Viewport {
        centre: far + dvec2(50.0, 50.0),
        zoom: 100.0,
        size: dvec2(800.0, 800.0),
    };
    let scene = light_scene(&g, &v, &DisplayOptions::default());
    let a = scene.lines[0].a;
    let back = dvec2(f64::from(a[0]), f64::from(a[1])) + scene.origin;
    assert!(back.distance(far) < 0.005);
}

/// A zoomed-out grid thins to a coarser spacing; a fixed grid that is too dense is left out.
#[test]
fn grid_spacing_thins_out_when_zoomed_out() {
    let v = Viewport {
        centre: DVec2::ZERO,
        zoom: 0.1,
        size: dvec2(1000.0, 1000.0),
    };
    let lines = grid_lines(&v, 10.0, true, DVec2::ZERO, &CanvasPalette::light());
    assert_eq!(lines.len(), 202);
    assert!(grid_lines(&v, 10.0, false, DVec2::ZERO, &CanvasPalette::light()).is_empty());
}

/// Every tenth line from zero is major.
#[test]
fn every_tenth_grid_line_is_major() {
    let palette = CanvasPalette::light();
    let v = Viewport::new(dvec2(1000.0, 1000.0));
    let lines = grid_lines(&v, 10.0, true, DVec2::ZERO, &palette);
    let majors: Vec<f32> = lines
        .iter()
        .filter(|l| l.colour == palette.grid_major && l.a[1] != l.b[1])
        .map(|l| l.a[0])
        .collect();
    let expected: Vec<f32> = (-5..=5).map(|i| i as f32 * 100.0).collect();
    assert_eq!(majors, expected);
}

/// A grid line is placed relative to the origin it is given.
#[test]
fn grid_lines_are_relative_to_the_origin() {
    let v = Viewport::new(dvec2(100.0, 100.0));
    let lines = grid_lines(&v, 10.0, true, dvec2(10.0, 0.0), &CanvasPalette::light());
    assert_eq!(lines[0].a, [-60.0, -50.0]);
}

/// Style, zoom band and origin cell change the key; a 1 mm pan does not.
#[test]
fn display_options_change_the_scene_key() {
    let view = Viewport::new(dvec2(800.0, 600.0));
    let options = DisplayOptions::default();
    let key = scene_key(1, &view, &options);
    let styled = DisplayOptions {
        style: PieceStyle::Monochrome,
        ..options
    };
    assert_ne!(scene_key(1, &view, &styled), key);
    assert_ne!(scene_key(2, &view, &options), key);
    let mut zoomed = view;
    zoomed.zoom = 2.0;
    assert_ne!(scene_key(1, &zoomed, &options), key);
    let mut moved = view;
    moved.centre = dvec2(1500.0, 0.0);
    assert_ne!(scene_key(1, &moved, &options), key);
    let mut panned = view;
    panned.centre = dvec2(1.0, 0.0);
    assert_eq!(scene_key(1, &panned, &options), key);
}

/// Each piece style picks its fill colour.
#[test]
fn piece_styles_pick_fill_colours() {
    let g = geometry_of(|tx| {
        rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
    });
    let view = Viewport::new(dvec2(400.0, 400.0));
    let palette = CanvasPalette::light();
    let colour = |style| {
        let options = DisplayOptions {
            style,
            ..DisplayOptions::default()
        };
        light_scene(&g, &view, &options).fills[0].colour
    };
    assert_eq!(colour(PieceStyle::Opaque), palette.piece_fill);
    assert_eq!(colour(PieceStyle::Monochrome), palette.mono_fill);
    let transparent = colour(PieceStyle::Transparent);
    assert_eq!(transparent.0[3], 89);
    let random = colour(PieceStyle::RandomColour);
    assert_eq!(random.0[3], 255);
    assert_ne!(random, palette.piece_fill);
    assert_eq!(random, colour(PieceStyle::RandomColour));
}

/// Vertex markers, names and lengths appear only when asked for.
#[test]
fn markers_and_labels_follow_the_options() {
    let g = geometry_of(|tx| {
        rect_piece(tx, DVec2::ZERO, dvec2(100.0, 50.0));
    });
    let view = Viewport::new(dvec2(400.0, 400.0));
    let plain = light_scene(&g, &view, &DisplayOptions::default());
    assert!(plain.points.is_empty());
    assert_eq!(plain.labels.len(), 1);
    assert!(matches!(
        &plain.labels[0].kind,
        LabelKind::PieceName { name, .. } if name.is_empty()
    ));
    assert_eq!(plain.labels[0].at, dvec2(50.0, 25.0));
    let options = DisplayOptions {
        show_vertices: true,
        show_names: false,
        show_lengths: true,
        ..DisplayOptions::default()
    };
    let rich = light_scene(&g, &view, &options);
    assert_eq!(rich.points.len(), 4);
    assert!(
        rich.points
            .iter()
            .all(|p| p.shape == PointShape::Square && p.radius == 3.0)
    );
    assert_eq!(rich.labels.len(), 4);
    assert_eq!(rich.labels[0].at, dvec2(50.0, 0.0));
    assert!(matches!(
        rich.labels[0].kind,
        LabelKind::SegmentLength { length, .. } if (length - 100.0).abs() < 1e-9
    ));
}

/// A locked piece draws in the locked colour with the outline width.
#[test]
fn locked_objects_use_the_locked_colour() {
    let g = geometry_of(|tx| {
        let piece = rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        tx.set(
            piece,
            &seamwright_doc::ParamName::new("locked").unwrap(),
            seamwright_doc::Value::Bool(true),
        )
        .unwrap();
    });
    let scene = light_scene(
        &g,
        &Viewport::new(dvec2(400.0, 400.0)),
        &DisplayOptions::default(),
    );
    let locked: Rgba = CanvasPalette::light().locked;
    assert!(
        scene
            .lines
            .iter()
            .all(|l| l.colour == locked && l.width == 1.5)
    );
}

/// Sets the `locked` flag of `id`.
fn lock(tx: &mut seamwright_doc::Transaction<'_>, id: ObjectId) {
    tx.set(
        id,
        &seamwright_doc::ParamName::new("locked").unwrap(),
        seamwright_doc::Value::Bool(true),
    )
    .unwrap();
}

/// A locked segment draws only its own line in the locked colour; its unlocked neighbours keep the
/// outline colour.
#[test]
fn a_locked_segment_draws_in_the_locked_colour() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)));
    let segment = g.piece(piece).unwrap().outline.edges[0].segment;
    let g = geometry_of(|tx| {
        rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        lock(tx, segment);
    });
    let scene = light_scene(
        &g,
        &Viewport::new(dvec2(400.0, 400.0)),
        &DisplayOptions::default(),
    );
    let palette = CanvasPalette::light();
    let locked = scene.lines.iter().filter(|l| l.colour == palette.locked);
    let others = scene.lines.iter().filter(|l| l.colour == palette.outline);
    assert_eq!(locked.count(), 1);
    assert_eq!(others.count(), 3);
}

/// A locked vertex draws its marker in the locked colour; an unlocked vertex does not.
#[test]
fn a_locked_vertex_marker_draws_in_the_locked_colour() {
    let (g, piece) = geometry_and(|tx| rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0)));
    let vertex = g.piece(piece).unwrap().outline.edges[0].start;
    let g = geometry_of(|tx| {
        rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        lock(tx, vertex);
    });
    let options = DisplayOptions {
        show_vertices: true,
        ..DisplayOptions::default()
    };
    let scene = light_scene(&g, &Viewport::new(dvec2(400.0, 400.0)), &options);
    let palette = CanvasPalette::light();
    let locked = scene.points.iter().filter(|p| p.colour == palette.locked);
    let others = scene.points.iter().filter(|p| p.colour == palette.outline);
    assert_eq!(locked.count(), 1);
    assert_eq!(others.count(), 3);
}

/// Pieces draw in ascending id order.
#[test]
fn pieces_are_drawn_in_id_order() {
    let g = geometry_of(|tx| {
        rect_piece(tx, DVec2::ZERO, dvec2(10.0, 10.0));
        rect_piece(tx, dvec2(50.0, 0.0), dvec2(10.0, 10.0));
    });
    let options = DisplayOptions::default();
    let scene = light_scene(&g, &Viewport::new(dvec2(400.0, 400.0)), &options);
    let ids: Vec<ObjectId> = scene
        .labels
        .iter()
        .filter_map(|l| match &l.kind {
            LabelKind::PieceName { piece, .. } => Some(*piece),
            LabelKind::SegmentLength { .. } => None,
        })
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids[0] < ids[1]);
}

/// A guide is one line through its origin that reaches past both ends of the visible box, in the
/// guide colour; a locked guide takes the locked colour.
#[test]
fn guides_span_the_visible_box() {
    let (g, ids) = geometry_and(|tx| {
        let free = guide(tx, dvec2(0.0, 10.0), 0.0);
        let held = guide(tx, dvec2(5.0, 0.0), std::f64::consts::FRAC_PI_2);
        lock(tx, held);
        (free, held)
    });
    let view = Viewport::new(dvec2(200.0, 100.0));
    let palette = CanvasPalette::light();
    let lines = guide_lines(&g, &view, &DisplayOptions::default(), DVec2::ZERO, &palette);
    assert_eq!(lines.len(), 2);
    let visible = view.visible();
    let (horizontal, vertical) = (&lines[0], &lines[1]);
    assert_eq!(horizontal.colour, palette.guide);
    assert_eq!(vertical.colour, palette.locked);
    assert_close(f64::from(horizontal.a[1]), 10.0, 1e-4);
    assert_close(f64::from(horizontal.b[1]), 10.0, 1e-4);
    assert!(f64::from(horizontal.a[0]) <= visible.min.x);
    assert!(f64::from(horizontal.b[0]) >= visible.max.x);
    assert_close(f64::from(vertical.a[0]), 5.0, 1e-4);
    assert!(f64::from(vertical.a[1]).min(f64::from(vertical.b[1])) <= visible.min.y);
    assert!(f64::from(vertical.a[1]).max(f64::from(vertical.b[1])) >= visible.max.y);
    assert_ne!(ids.0, ids.1);
}

/// Guides follow the visible box: the same guide reaches a panned view.
#[test]
fn guide_lines_follow_the_view() {
    let (g, _) = geometry_and(|tx| guide(tx, dvec2(0.0, 0.0), 0.0));
    let mut view = Viewport::new(dvec2(100.0, 100.0));
    view.centre = dvec2(5000.0, 0.0);
    let lines = guide_lines(
        &g,
        &view,
        &DisplayOptions::default(),
        DVec2::ZERO,
        &CanvasPalette::light(),
    );
    assert!(f64::from(lines[0].a[0]) <= view.visible().min.x);
    assert!(f64::from(lines[0].b[0]) >= view.visible().max.x);
}

/// With guides hidden no line is drawn.
#[test]
fn hidden_guides_draw_nothing() {
    let (g, _) = geometry_and(|tx| guide(tx, dvec2(0.0, 0.0), 0.0));
    let options = DisplayOptions {
        show_guides: false,
        ..DisplayOptions::default()
    };
    let view = Viewport::new(dvec2(100.0, 100.0));
    assert!(guide_lines(&g, &view, &options, DVec2::ZERO, &CanvasPalette::light()).is_empty());
}
