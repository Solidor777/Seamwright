// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the primitive kinds.

use std::sync::Arc;

use glam::DVec3;
use seamwright_geom::{Solid, SolidShape};

use super::*;
use crate::fixtures::{geo_catalog, label, note, p};
use crate::native;
use crate::view::{CameraPose, Projection, ViewCamera};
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

/// Each primitive kind has a transform group, a shape group and a lock group with the listed
/// parameters.
#[test]
fn every_kind_has_a_transform_and_a_shape_group() {
    let shapes: [&[&str]; 4] = [
        &["radius", "height"],
        &["width", "height", "depth"],
        &["radius", "height"],
        &["radius"],
    ];
    let schemas = kind_schemas();
    assert_eq!(schemas.len(), 5);
    for (schema, shape) in schemas.iter().take(4).zip(shapes) {
        let groups = schema.params.groups();
        let ids: Vec<String> = groups.iter().map(|g| g.id.to_string()).collect();
        assert_eq!(
            ids,
            [GROUP_TRANSFORM, GROUP_SHAPE, GROUP_LOCK],
            "{}",
            schema.id
        );
        assert_eq!(names(&groups[0]), ["position", "rotation", "scale"]);
        assert_eq!(names(&groups[1]), shape, "{}", schema.id);
    }
    let kinds = SceneKinds::new();
    let ids: Vec<&KindId> = schemas[..4].iter().map(|s| &s.id).collect();
    assert_eq!(ids, kinds.all());
}

/// Each primitive has an unlocked flag alone in the lock group.
#[test]
fn every_primitive_has_an_unlocked_flag_in_the_lock_group() {
    for kind in SceneKinds::new().all() {
        let schema = kind_schemas().into_iter().find(|s| s.id == *kind).unwrap();
        let group = schema.params.groups().last().unwrap().clone();
        assert_eq!(group.id.to_string(), GROUP_LOCK);
        assert_eq!(group.label, "Lock");
        assert_eq!(names(&group), ["locked"]);
        let def = schema.params.get(&p("locked")).unwrap();
        assert_eq!(def.label, "Locked");
        assert_eq!(def.ty, ParamType::Bool);
        assert_eq!(def.default, Some(Value::Bool(false)));
    }
}

/// Only a primitive with the flag set is locked.
#[test]
fn is_locked_reads_the_flag_of_a_primitive_only() {
    let cube = SceneKinds::new().cube;
    let (editor, id) = object_with(&cube, default_values(&cube).unwrap());
    assert!(!is_locked(editor.document().object(id).unwrap()));
    let mut values = default_values(&cube).unwrap();
    values.insert(p("locked"), Value::Bool(true));
    let (editor, id) = object_with(&cube, values);
    assert!(is_locked(editor.document().object(id).unwrap()));
    let (editor, id) = stored(&top_view());
    assert!(!is_locked(editor.document().object(id).unwrap()));
    let mut editor = Editor::new(geo_catalog());
    let id = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(tx.insert(&note(), ParamValues::new()).unwrap())
        })
        .unwrap();
    assert!(!is_locked(editor.document().object(id).unwrap()));
}

/// A locked sphere stays locked and an unlocked cone stays unlocked through a save and a load.
#[test]
fn a_locked_primitive_keeps_its_flag_through_the_native_format() {
    let kinds = SceneKinds::new();
    let (mut editor, sphere) = object_with(&kinds.sphere, {
        let mut values = default_values(&kinds.sphere).unwrap();
        values.insert(p("locked"), Value::Bool(true));
        values
    });
    let cone = editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(
                tx.insert(&kinds.cone, default_values(&kinds.cone).unwrap())
                    .unwrap(),
            )
        })
        .unwrap();
    let catalog = scene_catalog();
    let bytes = native::write(editor.document(), None, None, &catalog).unwrap();
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert!(is_locked(loaded.document.object(sphere).unwrap()));
    assert!(!is_locked(loaded.document.object(cone).unwrap()));
}

/// A fragment of a locked cube carries the cube's values through its text form.
#[test]
fn a_fragment_of_a_locked_cube_keeps_its_values_through_its_text_form() {
    let cube = SceneKinds::new().cube;
    let mut values = default_values(&cube).unwrap();
    values.insert(
        p("position"),
        Value::Point3(DVec3::new(120.0, 100.0, -40.0)),
    );
    values.insert(p("rotation"), Value::Rotation(DVec3::new(0.0, 0.5, 0.0)));
    values.insert(p("locked"), Value::Bool(true));
    let (editor, id) = object_with(&cube, values.clone());
    let fragment = crate::Fragment::extract(editor.document(), &[id]).unwrap();
    let back = crate::Fragment::from_json(&fragment.to_json(), &scene_catalog()).unwrap();
    assert_eq!(back.objects().len(), 1);
    assert_eq!(back.objects()[0].kind, cube);
    assert_eq!(back.objects()[0].values, values);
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
    for schema in kind_schemas()
        .into_iter()
        .filter(|schema| SceneKinds::new().contains(&schema.id))
    {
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

/// The id of the named-view kind.
fn view_kind() -> KindId {
    KindId::parse(KIND_VIEW).unwrap()
}

/// A top view in orthographic projection.
fn top_view() -> NamedView {
    NamedView {
        name: "Plan".to_owned(),
        camera: ViewCamera::Top,
        pose: CameraPose {
            eye: DVec3::new(0.0, 5000.0, 0.0),
            target: DVec3::ZERO,
            up: DVec3::NEG_Z,
            pivot: DVec3::new(1.0, 2.0, 3.0),
            projection: Projection::Orthographic { height: 3000.0 },
        },
    }
}

/// A free view in perspective projection.
fn free_view() -> NamedView {
    NamedView {
        name: "Three quarter".to_owned(),
        camera: ViewCamera::Free,
        pose: CameraPose {
            eye: DVec3::new(900.0, 700.0, 1500.0),
            target: DVec3::new(0.0, 300.0, 0.0),
            up: DVec3::Y,
            pivot: DVec3::new(0.0, 300.0, 0.0),
            projection: Projection::Perspective { fov_y: 0.6 },
        },
    }
}

/// An object holding `view`.
fn stored(view: &NamedView) -> (Editor, ObjectId) {
    object_with(&view_kind(), view_values(view).into_iter().collect())
}

/// A top orthographic view and a free perspective view read back as they were written.
#[test]
fn view_values_and_view_of_round_trip() {
    for view in [top_view(), free_view()] {
        let (editor, id) = stored(&view);
        assert_eq!(view_of(editor.document().object(id).unwrap()), Some(view));
    }
}

/// The projection that is not in use keeps its default value.
#[test]
fn view_values_leave_the_unused_projection_value_at_its_default() {
    let find = |values: &[(ParamName, Value)], param: &str| {
        values
            .iter()
            .find(|(n, _)| *n == p(param))
            .unwrap()
            .1
            .clone()
    };
    let top = view_values(&top_view());
    assert_eq!(find(&top, "fov"), Value::rad(std::f64::consts::FRAC_PI_4));
    assert_eq!(find(&top, "height"), Value::mm(3000.0));
    let free = view_values(&free_view());
    assert_eq!(find(&free, "height"), Value::mm(2000.0));
    assert_eq!(find(&free, "fov"), Value::rad(0.6));
}

/// A side camera stored with a perspective projection is not a view.
#[test]
fn view_of_refuses_a_side_camera_in_perspective() {
    let mut view = free_view();
    view.camera = ViewCamera::Front;
    let (editor, id) = stored(&view);
    assert_eq!(view_of(editor.document().object(id).unwrap()), None);
}

/// A pose the camera maths cannot use is not a view.
#[test]
fn view_of_refuses_a_pose_that_does_not_check() {
    let mut view = free_view();
    view.pose.eye = view.pose.target;
    let (editor, id) = stored(&view);
    assert_eq!(view_of(editor.document().object(id).unwrap()), None);
}

/// A primitive and an object of another kind are not views.
#[test]
fn view_of_refuses_another_kind() {
    let kinds = SceneKinds::new();
    let (editor, id) = object_with(&kinds.cube, default_values(&kinds.cube).unwrap());
    assert_eq!(view_of(editor.document().object(id).unwrap()), None);
}

/// A view is not a primitive: it has no solid and is not among the primitive kinds.
#[test]
fn the_view_kind_is_not_a_primitive() {
    assert!(!SceneKinds::new().contains(&view_kind()));
    let (editor, id) = stored(&top_view());
    assert_eq!(solid_of(editor.document().object(id).unwrap()), None);
}

/// A view kind with its defaults reads as a free perspective view named "View".
#[test]
fn the_view_kind_defaults_make_a_free_perspective_view() {
    let schema = kind_schemas().pop().unwrap();
    assert_eq!(schema.id, view_kind());
    let ids: Vec<String> = schema
        .params
        .groups()
        .iter()
        .map(|g| g.id.to_string())
        .collect();
    assert_eq!(ids, [GROUP_CAMERA]);
    let (editor, id) = object_with(&view_kind(), ParamValues::new());
    let view = view_of(editor.document().object(id).unwrap()).unwrap();
    assert_eq!(view.name, "View");
    assert_eq!(view.camera, ViewCamera::Free);
    assert_eq!(view.pose, CameraPose::free_default());
}

/// Named views survive a save and a load.
#[test]
fn named_views_round_trip_through_the_native_format() {
    let (mut editor, _) = stored(&top_view());
    editor
        .edit(&label(), None, |tx| {
            Ok::<_, EditError>(
                tx.insert(
                    &view_kind(),
                    view_values(&free_view()).into_iter().collect(),
                )
                .unwrap(),
            )
        })
        .unwrap();
    let catalog = scene_catalog();
    let bytes = native::write(editor.document(), None, None, &catalog).unwrap();
    let loaded = native::read(&bytes, &catalog).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
    let views: Vec<NamedView> = loaded
        .document
        .objects_of_kind(&view_kind())
        .filter_map(view_of)
        .collect();
    assert_eq!(views, [top_view(), free_view()]);
}
