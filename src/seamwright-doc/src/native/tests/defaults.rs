// SPDX-License-Identifier: GPL-3.0-only
//! Tests that a file saved before a parameter existed opens with its history kept.

use glam::{DVec2, DVec3, dvec2};

use super::{entries_of, section_patched};
use crate::fixtures::{insert_rect_piece, msg, p, pattern_catalog};
use crate::{EditError, Editor, ObjectId, Value, native};

/// Removes `position` and `rotation` from the values of one stored object.
fn strip_placement(object: &mut serde_json::Value) {
    let values = object["values"].as_object_mut().unwrap();
    assert!(values.remove("position").is_some());
    assert!(values.remove("rotation").is_some());
}

/// Whether the piece `id` of `editor` reads the default placement.
fn has_default_placement(editor: &Editor, id: ObjectId) -> bool {
    let values = editor.document().object(id).unwrap().values();
    values.get(&p("position")) == Some(&Value::Point3(DVec3::new(0.0, 0.0, 300.0)))
        && values.get(&p("rotation")) == Some(&Value::Rotation(DVec3::ZERO))
}

/// A history with a piece insert and a piece remove, stored without the placement, opens with the
/// history kept and no warning, and undo and redo give pieces with the default placement.
#[test]
fn a_history_stored_without_the_placement_is_kept_and_reads_the_defaults() {
    let mut editor = Editor::new(pattern_catalog());
    let kept = editor
        .edit(&msg("sim.edit"), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "A"))
        })
        .unwrap();
    let dropped = editor
        .edit(&msg("sim.edit"), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(tx, DVec2::ZERO, dvec2(50.0, 50.0), "B"))
        })
        .unwrap();
    editor
        .edit(&msg("sim.remove"), None, |tx| {
            tx.remove(dropped).map(|_| ())
        })
        .unwrap();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &pattern_catalog(),
    )
    .unwrap();

    let section = "sections/pattern.json";
    let history = "history.json";
    assert!(entries_of(&bytes).contains_key(section));
    let stripped = section_patched(&bytes, section, |json| {
        for object in json["objects"].as_array_mut().unwrap() {
            if object["kind"] == "pattern.piece" {
                strip_placement(object);
            }
        }
    });
    let mut stripped_ops = 0;
    let stripped = section_patched(&stripped, history, |json| {
        for step in json["undo"].as_array_mut().unwrap() {
            for op in step["ops"].as_array_mut().unwrap() {
                for key in ["insert", "remove"] {
                    if let Some(object) = op.get_mut(key)
                        && object["kind"] == "pattern.piece"
                    {
                        strip_placement(object);
                        stripped_ops += 1;
                    }
                }
            }
        }
    });
    assert!(stripped_ops >= 3);

    let loaded = native::read(&stripped, &pattern_catalog()).unwrap();
    assert_eq!(loaded.warnings, vec![]);
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, pattern_catalog());
    assert!(has_default_placement(&reopened, kept));

    assert!(reopened.undo().unwrap());
    assert!(has_default_placement(&reopened, dropped));
    assert!(reopened.undo().unwrap());
    assert!(reopened.document().object(dropped).is_none());
    assert!(reopened.redo().unwrap());
    assert!(has_default_placement(&reopened, dropped));
}
