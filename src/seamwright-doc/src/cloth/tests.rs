// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the cloth and pin kinds, their views and the fit check.

use glam::{DVec2, DVec3, dvec2};

use super::{ClothError, ClothKinds, ClothView, PinView, cloth_fits};
use crate::fixtures::{cloth_catalog, insert_polygon_piece, insert_rect_piece, msg, square_cloth};
use crate::pattern::PatternGeometry;
use crate::{EditError, Editor, ObjectId};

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
        held: DVec3::new(1.0, 2.0, 3.0),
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
