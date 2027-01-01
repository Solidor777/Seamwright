// SPDX-License-Identifier: GPL-3.0-only
//! Tests that cloth meshes and pins survive the native format and that a mesh that no longer fits
//! its piece is dropped on load.

use std::sync::Arc;

use glam::{DVec2, DVec3, dvec2};

use super::{manifest_patched, section_patched};
use crate::cloth::{self, ClothKinds, ClothView, DEFAULT_PIN_STRENGTH_N_M, PinView};
use crate::fixtures::{cloth_catalog, insert_rect_piece, msg, p, pattern_catalog, square_cloth};
use crate::pattern::{ContourPlace, ContourView, PieceView, SeamSide};
use crate::sewing::{self, SeamView, SewingKinds};
use crate::{
    Catalog, EditError, Editor, HistoryDiscardReason, KindSchema, LoadWarning, Namespace, ObjectId,
    ParamDef, ParamSchema, ParamType, ParamValues, SectionSchema, Transaction, Unit, Value, native,
};

/// An editor holding a square piece, its cloth and two pins, with the cloth's positions edited
/// once so the history touches the cloth. Returns the piece, the cloth and the pins.
fn draped_editor() -> (Editor, ObjectId, ObjectId, Vec<ObjectId>) {
    draped_editor_on(cloth_catalog())
}

/// [`draped_editor`] with the document built on `catalog`.
fn draped_editor_on(catalog: Arc<Catalog>) -> (Editor, ObjectId, ObjectId, Vec<ObjectId>) {
    let mut editor = Editor::new(catalog);
    let kinds = ClothKinds::new();
    let (piece, cloth, pins) = editor
        .edit(&msg("sim.edit"), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "Square");
            let cloth = tx.insert(
                &kinds.cloth,
                square_cloth(piece, DVec2::ZERO, 100.0).values(),
            )?;
            let mut pins = Vec::new();
            for (anchor, held) in [
                (DVec2::ZERO, DVec3::new(0.0, 0.0, 300.0)),
                (dvec2(100.0, 0.0), DVec3::new(100.0, 0.0, 250.0)),
            ] {
                let pin = PinView {
                    piece,
                    anchor,
                    to: None,
                    at: held,
                    strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
                    split_percent: 25.0,
                };
                pins.push(tx.insert(&kinds.pin, pin.values())?);
            }
            Ok::<_, EditError>((piece, cloth, pins))
        })
        .unwrap();
    let moved = vec![Value::Point3(DVec3::new(1.0, 2.0, 3.0)); 8];
    editor
        .edit(&msg("sim.edit"), None, |tx| {
            tx.set(cloth, &p("positions"), Value::List(moved))
        })
        .unwrap();
    (editor, piece, cloth, pins)
}

/// The bytes of `editor` with its history, and the same bytes with every stored mesh
/// vertex of the cloth moved 5 mm along x.
fn written(editor: &Editor) -> (Vec<u8>, Vec<u8>) {
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &cloth_catalog(),
    )
    .unwrap();
    let shifted = section_patched(&bytes, "sections/sim.json", |json| {
        for object in json["objects"].as_array_mut().unwrap() {
            if object["kind"] != "sim.cloth" {
                continue;
            }
            for vertex in object["values"]["vertices"]["list"].as_array_mut().unwrap() {
                let x = vertex["point_mm"][0].as_f64().unwrap();
                vertex["point_mm"][0] = serde_json::json!(x + 5.0);
            }
        }
    });
    (bytes, shifted)
}

/// Cloth and pins come back from a file equal to what was saved.
#[test]
fn cloth_and_pins_round_trip_through_the_native_format() {
    let (editor, piece, cloth, pins) = draped_editor();
    let (bytes, _) = written(&editor);
    let loaded = native::read(&bytes, &cloth_catalog()).unwrap();
    assert!(loaded.warnings.is_empty());
    assert_eq!(loaded.document.content(), editor.document().content());
    let stored = loaded.document.object(cloth).unwrap();
    let view = ClothView::read(stored).unwrap();
    assert_eq!(view.piece, piece);
    assert_eq!(view.positions[0], DVec3::new(1.0, 2.0, 3.0));
    assert_eq!(
        view.vertices,
        square_cloth(piece, DVec2::ZERO, 100.0).vertices
    );
    let held = PinView::read(loaded.document.object(pins[1]).unwrap()).unwrap();
    assert_eq!(held.at, DVec3::new(100.0, 0.0, 250.0));
    assert_eq!(held.split_percent, 25.0);
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
}

/// A mesh that no longer lies on its piece is removed with one warning; the piece and the pins stay.
#[test]
fn a_cloth_that_no_longer_fits_is_dropped_with_a_warning() {
    let (editor, piece, cloth, pins) = draped_editor();
    let (_, shifted) = written(&editor);
    let loaded = native::read(&shifted, &cloth_catalog()).unwrap();
    assert!(loaded.document.object(cloth).is_none());
    assert!(loaded.document.object(piece).is_some());
    assert!(
        pins.iter()
            .all(|pin| loaded.document.object(*pin).is_some())
    );
    assert!(
        loaded
            .warnings
            .contains(&LoadWarning::ClothDiscarded { cloth })
    );
    let discarded = loaded
        .warnings
        .iter()
        .filter(|w| matches!(w, LoadWarning::ClothDiscarded { .. }))
        .count();
    assert_eq!(discarded, 1);
    assert_eq!(loaded.document.revision(), 0);
}

/// A stored step that set the dropped cloth's positions no longer applies, so the history goes too.
#[test]
fn a_history_that_touches_a_dropped_cloth_is_discarded() {
    let (editor, _, cloth, _) = draped_editor();
    let (_, shifted) = written(&editor);
    let loaded = native::read(&shifted, &cloth_catalog()).unwrap();
    assert_eq!(
        loaded.warnings,
        vec![
            LoadWarning::ClothDiscarded { cloth },
            LoadWarning::HistoryDiscarded {
                reason: HistoryDiscardReason::Inconsistent
            },
        ]
    );
    assert_eq!(loaded.history.undo_len(), 0);
}

/// A file with no simulation section reads as before, with no warning, under a catalog that
/// defines the section.
#[test]
fn a_file_without_the_sim_section_opens_unchanged() {
    let mut editor = Editor::new(pattern_catalog());
    editor
        .edit(&msg("sim.edit"), None, |tx| {
            Ok::<_, EditError>(insert_rect_piece(
                tx,
                DVec2::ZERO,
                dvec2(100.0, 100.0),
                "Square",
            ))
        })
        .unwrap();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        &pattern_catalog(),
    )
    .unwrap();
    let loaded = native::read(&bytes, &cloth_catalog()).unwrap();
    assert!(loaded.warnings.is_empty());
    assert_eq!(loaded.document.content(), editor.document().content());
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
}

/// A catalog with the simulation section at version 1 and the earlier pin kind, whose pinned point
/// is the parameter `held`.
fn version_one_catalog() -> Arc<Catalog> {
    let mut catalog = (*pattern_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(cloth::NAMESPACE).unwrap(),
            1,
        ))
        .unwrap();
    let def = |name: &str, ty, default| ParamDef {
        name: p(name),
        label: name.to_owned(),
        tip: String::new(),
        ty,
        default,
    };
    let piece = ParamType::Ref {
        kinds: vec![crate::KindId::parse(crate::pattern::KIND_PIECE).unwrap()],
        optional: false,
    };
    let params = ParamSchema::new(vec![
        def("piece", piece, None),
        def("anchor", ParamType::Point, Some(Value::Point(DVec2::ZERO))),
        def("held", ParamType::Point3, Some(Value::Point3(DVec3::ZERO))),
    ])
    .unwrap();
    catalog
        .add_kind(KindSchema {
            id: ClothKinds::new().pin,
            label: "Pin".to_owned(),
            params,
        })
        .unwrap();
    Arc::new(catalog)
}

/// A catalog with the simulation section at version 2, whose pin kind holds a strength on each side.
fn version_two_catalog() -> Arc<Catalog> {
    let mut catalog = (*pattern_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(cloth::NAMESPACE).unwrap(),
            2,
        ))
        .unwrap();
    let def = |name: &str, ty, default| ParamDef {
        name: p(name),
        label: name.to_owned(),
        tip: String::new(),
        ty,
        default,
    };
    let piece = ParamType::Ref {
        kinds: vec![crate::KindId::parse(crate::pattern::KIND_PIECE).unwrap()],
        optional: false,
    };
    let strength = |name: &str| {
        let ty = ParamType::Number {
            unit: Unit::NewtonPerMetre,
            min: 0.0,
            max: 100_000.0,
        };
        let default = Value::Number {
            value: 1_000.0,
            unit: Unit::NewtonPerMetre,
        };
        def(name, ty, Some(default))
    };
    let params = ParamSchema::new(vec![
        def("piece", piece, None),
        strength("strength"),
        strength("target_strength"),
    ])
    .unwrap();
    catalog
        .add_kind(KindSchema {
            id: ClothKinds::new().pin,
            label: "Pin".to_owned(),
            params,
        })
        .unwrap();
    Arc::new(catalog)
}

/// A file of version 2 opens each pin with its strength on the piece and the default split.
#[test]
fn a_version_two_file_opens_each_pin_with_one_strength_and_a_split() {
    let old = version_two_catalog();
    // (strength, target_strength) stored and (strength_n_m, split_percent) opened.
    let cases = [(200.0, 600.0, 200.0, 50.0), (5.0, 1000.0, 5.0, 50.0)];
    for (stored, stored_target, strength, split) in cases {
        let mut editor = Editor::new(old.clone());
        let pin = editor
            .edit(&msg("sim.edit"), None, |tx| {
                let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "Square");
                let number = |value| Value::Number {
                    value,
                    unit: Unit::NewtonPerMetre,
                };
                let values = ParamValues::from([
                    (p("piece"), Value::Ref(Some(piece))),
                    (p("strength"), number(stored)),
                    (p("target_strength"), number(stored_target)),
                ]);
                tx.insert(&ClothKinds::new().pin, values)
            })
            .unwrap();
        let bytes = native::write(editor.document(), None, None, &old).unwrap();
        let loaded = native::read(&bytes, &cloth_catalog()).unwrap();
        let view = PinView::read(loaded.document.object(pin).unwrap()).unwrap();
        assert_eq!((view.strength_n_m, view.split_percent), (strength, split));
    }
}

/// A file saved with the earlier pin layout opens its pins as space pins at the default strengths,
/// and its history is dropped with the warning for a migrated section.
#[test]
fn a_version_one_file_opens_its_pins_as_space_pins_at_default_strength() {
    let old = version_one_catalog();
    let mut editor = Editor::new(old.clone());
    let pin = editor
        .edit(&msg("sim.edit"), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "Square");
            let values = ParamValues::from([
                (p("piece"), Value::Ref(Some(piece))),
                (p("held"), Value::Point3(DVec3::new(10.0, 20.0, 30.0))),
            ]);
            tx.insert(&ClothKinds::new().pin, values)
        })
        .unwrap();
    let bytes = native::write(editor.document(), Some(editor.history()), None, &old).unwrap();
    assert_eq!(editor.history().undo_len(), 1);
    let loaded = native::read(&bytes, &cloth_catalog()).unwrap();
    let view = PinView::read(loaded.document.object(pin).unwrap()).unwrap();
    assert_eq!(view.to, None);
    assert_eq!(view.at, DVec3::new(10.0, 20.0, 30.0));
    assert_eq!(view.strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    assert_eq!(view.split_percent, 50.0);
    assert_eq!(loaded.history.undo_len(), 0);
    assert_eq!(
        loaded.warnings,
        vec![LoadWarning::HistoryDiscarded {
            reason: HistoryDiscardReason::SectionMigrated {
                namespace: Namespace::new(cloth::NAMESPACE).unwrap()
            }
        }]
    );
}

/// A version-1 simulation section whose JSON is an array, a string or a number gives the reader's
/// error for a damaged section entry and does not panic.
#[test]
fn a_damaged_version_one_section_is_a_read_error() {
    let old = version_one_catalog();
    let mut editor = Editor::new(old.clone());
    editor
        .edit(&msg("sim.edit"), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "Square");
            let values = ParamValues::from([(p("piece"), Value::Ref(Some(piece)))]);
            tx.insert(&ClothKinds::new().pin, values)
        })
        .unwrap();
    let bytes = native::write(editor.document(), None, None, &old).unwrap();
    for damaged in [
        serde_json::json!([]),
        serde_json::json!("pins"),
        serde_json::json!(7),
    ] {
        let patched = section_patched(&bytes, "sections/sim.json", |json| *json = damaged.clone());
        let err = native::read(&patched, &cloth_catalog()).unwrap_err();
        assert_eq!(err.location.entry.as_deref(), Some("sections/sim.json"));
    }
}

/// A catalog whose cloth kind holds no start.
fn catalog_without_a_start() -> Arc<Catalog> {
    let mut catalog = (*pattern_catalog()).clone();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(cloth::NAMESPACE).unwrap(),
            cloth::SECTION_VERSION,
        ))
        .unwrap();
    let mut schemas = cloth::kind_schemas().into_iter();
    let stored = schemas.next().unwrap();
    let defs: Vec<ParamDef> = stored
        .params
        .defs()
        .iter()
        .filter(|def| !def.name.as_str().starts_with("start_"))
        .cloned()
        .collect();
    catalog
        .add_kind(KindSchema {
            id: stored.id,
            label: stored.label,
            params: ParamSchema::new(defs).unwrap(),
        })
        .unwrap();
    Arc::new(catalog)
}

/// A file whose cloth holds no start opens with its drape, no known start and its history.
#[test]
fn a_cloth_saved_without_a_start_opens_with_its_drape() {
    let old = catalog_without_a_start();
    let mut editor = Editor::new(old.clone());
    let cloth = editor
        .edit(&msg("sim.edit"), None, |tx| {
            let piece = insert_rect_piece(tx, DVec2::ZERO, dvec2(100.0, 100.0), "Square");
            let mut values = square_cloth(piece, DVec2::ZERO, 100.0).values();
            values.retain(|name, _| !name.as_str().starts_with("start_"));
            tx.insert(&ClothKinds::new().cloth, values)
        })
        .unwrap();
    let bytes = native::write(editor.document(), Some(editor.history()), None, &old).unwrap();
    let loaded = native::read(&bytes, &cloth_catalog()).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert_eq!(loaded.history.undo_len(), 1);
    let view = ClothView::read(loaded.document.object(cloth).unwrap()).unwrap();
    assert_eq!(view.start, None);
    assert!(!view.positions.is_empty());
}

/// [`cloth_catalog`] with the sewing section, its migration and the seam kind.
fn sewn_catalog() -> Arc<Catalog> {
    let mut catalog = (*cloth_catalog()).clone();
    catalog
        .add_section(SectionSchema {
            migrate: Some(Arc::new(sewing::migrate_section)),
            ..SectionSchema::new(
                Namespace::new(sewing::NAMESPACE).unwrap(),
                sewing::SECTION_VERSION,
            )
        })
        .unwrap();
    for kind in sewing::kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    Arc::new(catalog)
}

/// The side that walks the whole first outline segment of `piece`.
fn first_edge(tx: &Transaction<'_>, piece: ObjectId) -> SeamSide {
    let object = |id| tx.document().object(id).unwrap();
    let contour = PieceView::read(object(piece)).unwrap().outline;
    let segment = ContourView::read(object(contour)).unwrap().segments[0];
    let place = |fraction| ContourPlace { segment, fraction };
    SeamSide {
        contour,
        from: place(0.0),
        to: place(1.0),
        forward: true,
    }
}

/// A file whose pins and seams hold the pulls of a run opens with the same cloth, pins and seams,
/// and its history is dropped with the warning for a migrated section.
#[test]
fn a_file_with_stored_pulls_opens_with_its_cloth_pins_and_seams() {
    let catalog = sewn_catalog();
    let (mut editor, piece, _, _) = draped_editor_on(catalog.clone());
    editor
        .edit(&msg("sim.edit"), None, |tx| {
            let other =
                insert_rect_piece(tx, dvec2(200.0, 0.0), dvec2(100.0, 100.0), "Other square");
            let view = SeamView {
                sides: [first_edge(tx, piece), first_edge(tx, other)],
                locked: false,
            };
            tx.insert(&SewingKinds::new().seam, view.values())
        })
        .unwrap();
    let bytes = native::write(editor.document(), Some(editor.history()), None, &catalog).unwrap();
    let bytes = manifest_patched(&bytes, |manifest| {
        for section in manifest["sections"].as_array_mut().unwrap() {
            if section["namespace"] == cloth::NAMESPACE {
                section["version"] = 3.into();
            } else if section["namespace"] == sewing::NAMESPACE {
                section["version"] = 1.into();
            }
        }
    });
    let bytes = section_patched(&bytes, "sections/sim.json", |json| {
        for object in json["objects"].as_array_mut().unwrap() {
            if object["kind"] == "sim.pin" {
                object["values"]["pull"] = serde_json::json!({"n": 2.5});
            }
        }
    });
    let bytes = section_patched(&bytes, "sections/sewing.json", |json| {
        for object in json["objects"].as_array_mut().unwrap() {
            object["values"]["sewn"] = serde_json::json!({"bool": true});
            object["values"]["pulls"] = serde_json::json!({"list": [{"n": 1.5}]});
        }
    });
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(!loaded.warnings.is_empty());
    for warning in &loaded.warnings {
        assert!(
            matches!(
                warning,
                LoadWarning::HistoryDiscarded {
                    reason: HistoryDiscardReason::SectionMigrated { .. }
                }
            ),
            "{warning:?}"
        );
    }
}
