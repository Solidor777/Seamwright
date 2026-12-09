// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the piece placement.

use std::f64::consts::FRAC_PI_2;
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use glam::{DMat3, DVec2, DVec3};

use super::*;
use crate::fixtures::{insert_rect_piece, label, p, pattern_catalog};
use crate::pattern::PieceView;
use crate::{EditError, Editor, Value, native};

/// Whether two world points, in millimetres, agree within `tolerance`.
fn near(a: DVec3, b: DVec3, tolerance: f64) -> bool {
    (a - b).length() <= tolerance
}

/// The default placement stands the pattern plane upright, 300 mm toward +Z.
#[test]
fn default_placement_stands_upright_300_mm_toward_plus_z() {
    let placement = Placement::default();
    assert_eq!(
        placement.to_world(DVec2::new(10.0, 20.0)),
        DVec3::new(10.0, 20.0, 300.0)
    );
}

/// The rotation applies before the position.
#[test]
fn to_world_applies_the_rotation_then_the_position() {
    let placement = Placement::new(
        DVec3::new(0.0, 300.0, 0.0),
        DVec3::new(-FRAC_PI_2, 0.0, 0.0),
    );
    let world = placement.to_world(DVec2::new(10.0, 20.0));
    assert!(
        near(world, DVec3::new(10.0, 300.0, -20.0), 1e-12),
        "{world}"
    );
}

/// A rigid 2D motion keeps every point where it was in 3D.
#[test]
fn after_rigid_2d_keeps_every_point_where_it_was_in_3d() {
    let old = Placement::new(DVec3::new(5.0, 6.0, 7.0), DVec3::new(0.3, -0.2, 0.1));
    let (angle, offset) = (0.7, DVec2::new(40.0, -15.0));
    let new = old.after_rigid_2d(angle, offset);
    let turn = DMat3::from_rotation_z(angle);
    for point in [
        DVec2::new(0.0, 0.0),
        DVec2::new(10.0, 0.0),
        DVec2::new(-30.0, 25.0),
        DVec2::new(120.5, -80.0),
        DVec2::new(3.0, 99.0),
    ] {
        let moved = (turn * point.extend(0.0)).truncate() + offset;
        let was = old.to_world(point);
        let now = new.to_world(moved);
        assert!(near(was, now, 1e-9), "{point}: {was} against {now}");
    }
}

/// A point off the plane keeps its offset in the placement frame.
#[test]
fn carry_moves_a_point_with_the_placement() {
    let from = Placement::new(DVec3::new(1.0, 2.0, 3.0), DVec3::new(0.2, 0.4, -0.1));
    let to = Placement::new(DVec3::new(-50.0, 10.0, 80.0), DVec3::new(-0.3, 0.1, 0.6));
    let local = DVec3::new(12.0, -7.0, 25.0);
    let world = from.position + rotation_matrix(from.rotation) * local;
    let carried = from.carry(&to, world);
    let expected = to.position + rotation_matrix(to.rotation) * local;
    assert!(
        near(carried, expected, 1e-9),
        "{carried} against {expected}"
    );
}

/// A stored piece without placement values reads the default and raises no warning.
#[test]
fn a_stored_piece_without_placement_values_reads_the_default() {
    let catalog = pattern_catalog();
    let mut editor = Editor::new(Arc::clone(&catalog));
    let piece = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(
                tx,
                DVec2::ZERO,
                DVec2::new(10.0, 5.0),
                "Back",
            ))
        })
        .unwrap();
    let bytes = native::write(editor.document(), None, None, &catalog).unwrap();
    let stripped = strip_placement(&bytes);
    let loaded = native::read(&stripped, &catalog).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    let view = PieceView::read(loaded.document.object(piece).unwrap()).unwrap();
    assert_eq!(view.placement, Placement::default());
    assert_eq!(
        loaded.document.object(piece).unwrap().value(&p("position")),
        Some(&Value::Point3(Placement::default().position))
    );
}

/// The zip `bytes` with the `position` and `rotation` values removed from every object of the
/// pattern section, as a file saved before pieces had a placement stores them.
fn strip_placement(bytes: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for at in 0..archive.len() {
        let mut entry = archive.by_index(at).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        if name == "sections/pattern.json" {
            let mut json: serde_json::Value = serde_json::from_slice(&content).unwrap();
            for object in json["objects"].as_array_mut().unwrap() {
                let values = object["values"].as_object_mut().unwrap();
                values.remove("position");
                values.remove("rotation");
            }
            content = serde_json::to_vec(&json).unwrap();
        }
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}
