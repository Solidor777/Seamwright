// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the primitive kinds.

use std::sync::Arc;

use glam::DVec3;
use seamwright_geom::{Solid, SolidShape};

use super::*;
use crate::fixtures::{geo_catalog, label, note, p};
use crate::{Catalog, EditError, Editor, Namespace, ObjectId, SectionSchema};

/// A catalog with the scene section and the four primitive kinds.
fn scene_catalog() -> Arc<Catalog> {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1))
        .unwrap();
    for kind in kind_schemas() {
        catalog.add_kind(kind).unwrap();
    }
    Arc::new(catalog)
}

/// Inserts an object of `kind` with `values` into a fresh document and returns the editor and id.
fn object_with(kind: &KindId, values: ParamValues) -> (Editor, ObjectId) {
    let mut editor = Editor::new(scene_catalog());
    let id = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(tx.insert(kind, values).unwrap())
        })
        .unwrap();
    (editor, id)
}

/// The names of a group's parameters as text.
fn names(group: &ParamGroup) -> Vec<String> {
    group.params.iter().map(|n| n.to_string()).collect()
}

/// Each kind has a transform group and a shape group with the listed parameters.
#[test]
fn every_kind_has_a_transform_and_a_shape_group() {
    let shapes: [&[&str]; 4] = [
        &["radius", "height"],
        &["width", "height", "depth"],
        &["radius", "height"],
        &["radius"],
    ];
    let schemas = kind_schemas();
    assert_eq!(schemas.len(), 4);
    for (schema, shape) in schemas.iter().zip(shapes) {
        let groups = schema.params.groups();
        let ids: Vec<String> = groups.iter().map(|g| g.id.to_string()).collect();
        assert_eq!(ids, [GROUP_TRANSFORM, GROUP_SHAPE], "{}", schema.id);
        assert_eq!(names(&groups[0]), ["position", "rotation", "scale"]);
        assert_eq!(names(&groups[1]), shape, "{}", schema.id);
    }
    let kinds = SceneKinds::new();
    let ids: Vec<&KindId> = schemas.iter().map(|s| &s.id).collect();
    assert_eq!(ids, kinds.all());
}

/// Each kind with its default values reads back as the matching shape with the table's sizes.
#[test]
fn solid_of_reads_each_kind() {
    let kinds = SceneKinds::new();
    let expected = [
        SolidShape::Cone {
            radius: 150.0,
            height: 300.0,
        },
        SolidShape::Cuboid {
            width: 200.0,
            height: 200.0,
            depth: 200.0,
        },
        SolidShape::Capsule {
            radius: 100.0,
            height: 400.0,
        },
        SolidShape::Sphere { radius: 150.0 },
    ];
    for (kind, shape) in kinds.all().into_iter().zip(expected) {
        let (editor, id) = object_with(kind, default_values(kind).unwrap());
        let solid = solid_of(editor.document().object(id).unwrap()).unwrap();
        assert_eq!(solid.shape(), shape, "{kind}");
        assert_eq!(solid.rotation(), DVec3::ZERO);
        assert_eq!(solid.scale(), 1.0);
    }
}

/// A new primitive rests on Y = 0 and is centred on the world X and Z axes.
#[test]
fn every_new_primitive_stands_on_the_ground_at_the_origin() {
    let kinds = SceneKinds::new();
    for kind in kinds.all() {
        let (editor, id) = object_with(kind, default_values(kind).unwrap());
        let bounds = solid_of(editor.document().object(id).unwrap())
            .unwrap()
            .bounds();
        assert!(bounds.min.y.abs() < 1e-9, "{kind}");
        assert!(bounds.centre().x.abs() < 1e-9, "{kind}");
        assert!(bounds.centre().z.abs() < 1e-9, "{kind}");
    }
}

/// Setting the placement values of a solid on an object gives an object that reads as that solid.
#[test]
fn placement_values_round_trip_through_solid_of() {
    let kinds = SceneKinds::new();
    let solid = Solid::new(
        SolidShape::Cuboid {
            width: 50.0,
            height: 60.0,
            depth: 70.0,
        },
        DVec3::new(10.0, 20.0, 30.0),
        DVec3::new(0.1, 0.2, 0.3),
        1.5,
    )
    .unwrap();
    let (mut editor, id) = object_with(&kinds.cube, default_values(&kinds.cube).unwrap());
    editor
        .edit(&label(), None, |tx| {
            for (param, value) in placement_values(&solid) {
                tx.set(id, &param, value)?;
            }
            Ok::<_, EditError>(())
        })
        .unwrap();
    assert_eq!(solid_of(editor.document().object(id).unwrap()), Some(solid));
}

/// Default values name every parameter of the schema, and only kinds of this module have any.
#[test]
fn default_values_cover_the_schema_of_each_kind() {
    for schema in kind_schemas() {
        let values = default_values(&schema.id).unwrap();
        let count: usize = schema.params.groups().iter().map(|g| g.params.len()).sum();
        assert_eq!(values.len(), count, "{}", schema.id);
        assert!(values.contains_key(&p("position")));
    }
    assert_eq!(default_values(&note()), None);
}

/// An object of a kind outside the scene module has no solid.
#[test]
fn solid_of_another_kind_is_none() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(tx.insert(&note(), ParamValues::new()).unwrap())
        })
        .unwrap();
    assert_eq!(solid_of(editor.document().object(id).unwrap()), None);
    assert!(!SceneKinds::new().contains(&note()));
}
