// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the cloth and pin kinds, their views and the fit check.

use glam::{DVec2, DVec3, dvec2};

use super::{ClothError, ClothKinds, ClothView, PinView, cloth_fits, migrate_section};
use crate::fixtures::{cloth_catalog, insert_polygon_piece, insert_rect_piece, msg, square_cloth};
use crate::pattern::PatternGeometry;
use crate::scene::{SceneKinds, default_values};
use crate::{EditError, Editor, KindId, ObjectId, ParamName, ParamValues, Value};

/// An editor on the cloth catalog holding a 100 mm square piece at the corner `min`.
fn square_editor(min: DVec2) -> (Editor, ObjectId) {
    let mut editor = Editor::new(cloth_catalog());
    let piece = editor
        .edit(&msg("sim.edit"), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(tx, min, dvec2(100.0, 100.0), "Square"))
        })
        .unwrap();
    (editor, piece)
}

/// Stores `cloth` in `editor` and reads it back.
fn stored(editor: &mut Editor, cloth: &ClothView) -> Result<ClothView, ClothError> {
    let values = cloth.values();
    let id = editor
        .edit(&msg("sim.edit"), None, |tx| {
            tx.insert(&ClothKinds::new().cloth, values)
        })
        .unwrap();
    ClothView::read(editor.document().object(id).unwrap())
}

/// A cloth and a pin come back from the document equal to what was stored.
#[test]
fn cloth_and_pin_values_round_trip_through_their_views() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let cloth = square_cloth(piece, DVec2::ZERO, 100.0);
    assert_eq!(stored(&mut editor, &cloth), Ok(cloth));
    let pin = PinView {
        piece,
        anchor: dvec2(100.0, 50.0),
        to: None,
        at: DVec3::new(1.0, 2.0, 3.0),
        strength_n_m: 250.0,
        split_percent: 25.0,
        pull_n: 2.5,
    };
    let values = pin.values();
    let id = editor
        .edit(&msg("sim.edit"), None, |tx| {
            tx.insert(&ClothKinds::new().pin, values)
        })
        .unwrap();
    let object = editor.document().object(id).unwrap();
    assert_eq!(PinView::read(object), Ok(pin));
    assert_eq!(ClothView::read(object), Err(ClothError::WrongKind));
}

/// A mesh whose lists do not describe one mesh is refused.
#[test]
fn an_inconsistent_cloth_is_refused() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let good = square_cloth(piece, DVec2::ZERO, 100.0);
    let mut past_vertices = good.clone();
    past_vertices.triangles[0] = [0, 1, 8];
    let mut short_positions = good.clone();
    short_positions.positions.pop();
    let mut long_boundary = good.clone();
    long_boundary.boundary = 9;
    for bad in [past_vertices, short_positions, long_boundary] {
        assert_eq!(stored(&mut editor, &bad), Err(ClothError::Inconsistent));
    }
}

/// A triangle list that is not a multiple of three is refused.
#[test]
fn a_triangle_list_that_is_not_whole_triangles_is_refused() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let mut values = square_cloth(piece, DVec2::ZERO, 100.0).values();
    let name = crate::ParamName::new("triangles").unwrap();
    values.insert(
        name,
        crate::Value::List(vec![crate::Value::Int(0), crate::Value::Int(1)]),
    );
    let id = editor
        .edit(&msg("sim.edit"), None, |tx| {
            tx.insert(&ClothKinds::new().cloth, values)
        })
        .unwrap();
    let object = editor.document().object(id).unwrap();
    assert_eq!(ClothView::read(object), Err(ClothError::Inconsistent));
}

/// A mesh sampled at the corners and side midpoints fits its square.
#[test]
fn a_cloth_on_its_piece_fits() {
    let (editor, piece) = square_editor(DVec2::ZERO);
    let geometry = PatternGeometry::build(editor.document());
    assert!(cloth_fits(
        &geometry,
        &square_cloth(piece, DVec2::ZERO, 100.0)
    ));
}

/// Moving the piece's points and the mesh vertices by the same offset keeps the fit.
#[test]
fn a_cloth_fits_after_the_piece_and_cloth_move_together() {
    let offset = dvec2(30.0, 40.0);
    let (editor, piece) = square_editor(offset);
    let geometry = PatternGeometry::build(editor.document());
    assert!(cloth_fits(&geometry, &square_cloth(piece, offset, 100.0)));
}

/// A piece whose corner moved 1 mm no longer matches the mesh.
#[test]
fn a_cloth_does_not_fit_after_a_corner_moves() {
    let mut editor = Editor::new(cloth_catalog());
    let piece = editor
        .edit(&msg("sim.edit"), None, |tx| {
            let corners = [
                dvec2(0.0, 0.0),
                dvec2(100.0, 0.0),
                dvec2(101.0, 100.0),
                dvec2(0.0, 100.0),
            ];
            Ok::<_, EditError>(insert_polygon_piece(tx, &corners, "Skewed"))
        })
        .unwrap();
    let geometry = PatternGeometry::build(editor.document());
    assert!(!cloth_fits(
        &geometry,
        &square_cloth(piece, DVec2::ZERO, 100.0)
    ));
}

/// Inserts an object of `kind` with its default values and returns its id.
fn insert_default(editor: &mut Editor, kind: &KindId) -> ObjectId {
    let values = default_values(kind).unwrap_or_default();
    editor
        .edit(&msg("sim.edit"), None, |tx| tx.insert(kind, values))
        .unwrap()
}

/// A pin with the target `to` and the strength `strength_n_m` on `piece`, at a split of 50 percent
/// with no pull.
fn pin_on(piece: ObjectId, to: Option<ObjectId>, strength_n_m: f64) -> PinView {
    PinView {
        piece,
        anchor: DVec2::ZERO,
        to,
        at: DVec3::new(1.0, 2.0, 3.0),
        strength_n_m,
        split_percent: 50.0,
        pull_n: 0.0,
    }
}

/// Inserts `pin` and reads it back, or returns the edit error.
fn insert_pin(editor: &mut Editor, pin: &PinView) -> Result<PinView, EditError> {
    let values = pin.values();
    let id = editor.edit(&msg("sim.edit"), None, |tx| {
        tx.insert(&ClothKinds::new().pin, values)
    })?;
    Ok(PinView::read(editor.document().object(id).unwrap()).unwrap())
}

/// A pin stores the primitive it is pinned to, the point in that primitive's frame, its strength,
/// split and pull.
#[test]
fn a_pin_reads_its_target_point_strength_split_and_pull() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let cube = insert_default(&mut editor, &SceneKinds::new().cube);
    let mut pin = pin_on(piece, Some(cube), 250.0);
    pin.split_percent = 25.0;
    pin.pull_n = 2.5;
    let view = insert_pin(&mut editor, &pin).unwrap();
    assert_eq!((view.to, view.at), (Some(cube), DVec3::new(1.0, 2.0, 3.0)));
    assert_eq!(
        (view.strength_n_m, view.split_percent, view.pull_n),
        (250.0, 25.0, 2.5)
    );
}

/// A pin inserted with only its piece has no target, the default strength and split and no pull.
#[test]
fn a_pin_without_a_target_reads_as_a_space_pin_at_the_default_strength_and_split() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let values = ParamValues::from([(ParamName::new("piece").unwrap(), Value::Ref(Some(piece)))]);
    let id = editor
        .edit(&msg("sim.edit"), None, |tx| {
            tx.insert(&ClothKinds::new().pin, values)
        })
        .unwrap();
    let view = PinView::read(editor.document().object(id).unwrap()).unwrap();
    assert_eq!(view.to, None);
    assert_eq!(
        (view.strength_n_m, view.split_percent, view.pull_n),
        (1000.0, 50.0, 0.0)
    );
}

/// A strength of 0 and one of 100,000 newtons per metre are accepted, and a split of 0 and one of
/// 100 percent.
#[test]
fn a_pin_accepts_strength_and_split_at_both_ends_of_their_ranges() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    for strength in [0.0, 100_000.0] {
        let pin = pin_on(piece, None, strength);
        let read = insert_pin(&mut editor, &pin).unwrap();
        assert_eq!(read.strength_n_m, strength);
    }
    for split in [0.0, 100.0] {
        let mut pin = pin_on(piece, None, 1.0);
        pin.split_percent = split;
        let read = insert_pin(&mut editor, &pin).unwrap();
        assert_eq!(read.split_percent, split);
    }
}

/// A strength or a split outside its range is refused and leaves the document alone.
#[test]
fn a_pin_strength_or_split_outside_its_range_is_refused() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let before = editor.document().clone();
    for strength in [-1.0, 100_001.0] {
        let pin = pin_on(piece, None, strength);
        assert!(insert_pin(&mut editor, &pin).is_err());
    }
    for split in [-1.0, 101.0] {
        let mut pin = pin_on(piece, None, 1.0);
        pin.split_percent = split;
        assert!(insert_pin(&mut editor, &pin).is_err());
    }
    assert_eq!(editor.document().content(), before.content());
}

/// A named view is not a place a pin can be pinned to.
#[test]
fn a_pin_cannot_be_pinned_to_a_named_view() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let view = insert_default(
        &mut editor,
        &KindId::parse(crate::scene::KIND_VIEW).unwrap(),
    );
    let result = insert_pin(&mut editor, &pin_on(piece, Some(view), 250.0));
    assert!(matches!(result, Err(EditError::RefTarget { .. })));
}

/// The values of a pin read back as the same view, for a piece target too.
#[test]
fn pin_values_read_back_to_the_same_view() {
    let (mut editor, piece) = square_editor(DVec2::ZERO);
    let other = editor
        .edit(&msg("sim.edit"), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(
                tx,
                dvec2(500.0, 0.0),
                dvec2(10.0, 10.0),
                "B",
            ))
        })
        .unwrap();
    let pin = pin_on(piece, Some(other), 5_000.0);
    assert_eq!(insert_pin(&mut editor, &pin), Ok(pin));
}

/// A version-1 section entry has its pins' `held` renamed to `at`; the cloth entry is untouched.
#[test]
fn migrating_version_one_renames_held_to_at() {
    let cloth = serde_json::json!({
        "id": 2,
        "kind": "sim.cloth",
        "values": {"boundary": {"int": 0}, "positions": {"list": []}},
    });
    let json = serde_json::json!({"objects": [
        {"id": 1, "kind": "sim.pin", "values": {
            "anchor": {"point_mm": [0.0, 0.0]},
            "held": {"point3_mm": [4.0, 5.0, 6.0]},
        }},
        cloth.clone(),
    ]});
    let migrated = migrate_section(1, json).unwrap();
    let pin = &migrated["objects"][0]["values"];
    assert_eq!(pin["at"], serde_json::json!({"point3_mm": [4.0, 5.0, 6.0]}));
    assert!(pin.get("held").is_none());
    assert_eq!(pin["anchor"], serde_json::json!({"point_mm": [0.0, 0.0]}));
    assert_eq!(migrated["objects"][1], cloth);
}

/// The split of a pin applies only while the pin's `to` refers to a piece.
#[test]
fn the_split_applies_only_to_a_piece_target() {
    let pin = ClothKinds::new().pin;
    let catalog = cloth_catalog();
    let schema = &catalog.kind(&pin).unwrap().params;
    let name = |text: &str| ParamName::new(text).unwrap();
    let piece = KindId::parse("pattern.piece").unwrap();
    assert_eq!(
        schema.applies_to(&name("split")),
        Some((&name("to"), &[piece][..]))
    );
    assert!(schema.applies_to(&name("strength")).is_none());
}
