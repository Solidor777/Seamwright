// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of a primitive scene: primitives added from the menu, placed with the
//! gizmo, typed into the property fields, saved and opened again.

use std::path::PathBuf;

use glam::{DVec2, DVec3};
use seamwright_doc::scene::solid_of;
use seamwright_doc::{Object, ObjectId, Value};
use seamwright_render::view3d::{Camera, selection_centre};

use super::exit_cases::click_menu;
use crate::fixtures::{FakeDialogs, Shell, undo_len, value_of};

/// The menu command that turns the Transform tool on and off.
const TRANSFORM_TOOL: &str = "view3d.transform_tool";

/// The objects of the active document, cloned.
fn objects(shell: &Shell) -> Vec<Object> {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().objects().cloned().collect()
}

/// The ids of the objects of the active document, in order.
fn ids(shell: &Shell) -> Vec<ObjectId> {
    objects(shell).iter().map(Object::id).collect()
}

/// The point parameter `name` of the object `id`, in millimetres or radians.
fn triple(shell: &Shell, id: ObjectId, name: &str) -> DVec3 {
    match value_of(shell, id, name) {
        Value::Point3(v) | Value::Rotation(v) => v,
        other => panic!("{name} is {other:?}"),
    }
}

/// The length parameter `name` of the object `id`, in millimetres.
fn length(shell: &Shell, id: ObjectId, name: &str) -> f64 {
    match value_of(shell, id, name) {
        Value::Number { value, .. } => value,
        other => panic!("{name} is {other:?}"),
    }
}

/// The gizmo centre of the object `id` in millimetres and the millimetres one point of the
/// view stands for there.
fn centre_and_unit(shell: &Shell, id: ObjectId) -> (DVec3, f64) {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(id).unwrap();
    let centre = selection_centre(&[solid_of(object).unwrap()]).unwrap();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = DVec2::new(f64::from(rect.width()), f64::from(rect.height()));
    (centre, Camera::fixed().pixel_size_at(centre, viewport))
}

/// Drags the Move arrow of the object `id` along world X by `distance` millimetres.
fn drag_x_arrow(shell: &mut Shell, id: ObjectId, distance: f64) {
    let (centre, unit) = centre_and_unit(shell, id);
    let from = shell.view3d_point(centre + DVec3::X * 60.0 * unit);
    let to = shell.view3d_point(centre + DVec3::X * (60.0 * unit + distance));
    shell.drag_view3d(from, to, false, 5);
}

/// Drags the world Y ring of the object `id` from 45 to 75 degrees.
fn drag_y_ring(shell: &mut Shell, id: ObjectId) {
    let (centre, unit) = centre_and_unit(shell, id);
    let on_ring = |angle: f64| {
        let turn = angle.to_radians();
        centre + (DVec3::Z * turn.cos() + DVec3::X * turn.sin()) * 80.0 * unit
    };
    let from = shell.view3d_point(on_ring(45.0));
    let to = shell.view3d_point(on_ring(75.0));
    shell.drag_view3d(from, to, false, 5);
}

/// Drags the Y box of the Scale gizmo of the object `id` to twice its distance from the centre.
fn drag_y_box(shell: &mut Shell, id: ObjectId) {
    let (centre, unit) = centre_and_unit(shell, id);
    let from = shell.view3d_point(centre + DVec3::Y * 90.0 * unit);
    let to = shell.view3d_point(centre + DVec3::Y * 180.0 * unit);
    shell.drag_view3d(from, to, false, 5);
}

/// Saves the active document as `name` in the shell's folder, closes it and opens the file
/// again, all through the File menu; returns the path.
fn save_close_open(shell: &mut Shell, dialogs: &FakeDialogs, name: &str) -> PathBuf {
    let path = shell.root().join(name);
    dialogs.answer_save(Some(path.clone()));
    click_menu(shell, "seamwright.save_as");
    assert!(path.is_file());
    click_menu(shell, "seamwright.close");
    assert_eq!(shell.app().session().documents().count(), 0);
    dialogs.answer_open(Some(path.clone()));
    click_menu(shell, "seamwright.open");
    assert_eq!(shell.app().session().documents().count(), 1);
    path
}

/// A cone added from the menu, given its height by typed arithmetic, shown in centimetres, moved
/// with the gizmo and undone once keeps every value through Save As, close and open.
#[test]
fn a_cone_from_the_menu_typed_and_moved_saves_and_reopens_the_same() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    click_menu(&mut shell, "scene.add_cone");
    let cone = ids(&shell)[0];
    shell.enter_value("Height", "300+300");
    assert_eq!(shell.field_number("Height"), Some(600.0));
    assert_eq!(length(&shell, cone, "height"), 600.0);
    shell.choose("Shape units", "cm");
    shell.step();
    assert_eq!(shell.field_number("Height"), Some(60.0));

    shell.show_panel("view3d.main");
    click_menu(&mut shell, TRANSFORM_TOOL);
    drag_x_arrow(&mut shell, cone, 100.0);
    let moved = triple(&shell, cone, "position");
    assert!((moved.x - 100.0).abs() < 0.5, "x is {}", moved.x);

    shell.run_command("seamwright.undo");
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(length(&shell, cone, "height"), 600.0);

    let saved = objects(&shell);
    save_close_open(&mut shell, &dialogs, "cone.seamwright");
    let reopened = objects(&shell);
    assert_eq!(reopened.len(), 1);
    let cone = reopened[0].id();
    assert_eq!(triple(&shell, cone, "position"), DVec3::ZERO);
    assert_eq!(triple(&shell, cone, "rotation"), DVec3::ZERO);
    assert_eq!(value_of(&shell, cone, "scale"), Value::number(1.0));
    assert_eq!(length(&shell, cone, "radius"), 150.0);
    assert_eq!(length(&shell, cone, "height"), 600.0);
    assert_eq!(reopened, saved);
}

/// One of each primitive, placed with the gizmo and typed into, comes back from a save and an
/// open with every parameter value equal.
#[test]
fn one_of_each_primitive_placed_with_the_gizmo_and_typed_fields_saves_and_reopens_unchanged() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    for command in [
        "scene.add_cone",
        "scene.add_cube",
        "scene.add_capsule",
        "scene.add_sphere",
    ] {
        click_menu(&mut shell, command);
    }
    shell.show_panel("view3d.main");
    click_menu(&mut shell, TRANSFORM_TOOL);
    let ids = ids(&shell);
    let rows = [
        ("Cone 1", -600.0, "Height", "200+100"),
        ("Cube 1", -200.0, "Width", "150*2"),
        ("Capsule 1", 200.0, "Radius", "40+10"),
        ("Sphere 1", 600.0, "Radius", "90"),
    ];
    for (at, ((label, distance, field, size), id)) in rows.into_iter().zip(&ids).enumerate() {
        shell.click(label);
        let steps = undo_len(&shell);
        shell.press("G");
        drag_x_arrow(&mut shell, *id, distance);
        assert_eq!(undo_len(&shell), steps + 1, "{label} move is one step");
        assert!((triple(&shell, *id, "position").x - distance).abs() < 1.0);
        if at < 2 {
            shell.press("T");
            drag_y_ring(&mut shell, *id);
            assert!(
                triple(&shell, *id, "rotation").y.abs() > 0.1,
                "{label} turned"
            );
            shell.press("S");
            let tall = length(&shell, *id, "height");
            drag_y_box(&mut shell, *id);
            assert!(length(&shell, *id, "height") > tall * 1.5, "{label} grew");
        }
        shell.enter_value("Position Z", "20+30");
        shell.enter_value("Rotation X", "10+5");
        shell.enter_value(field, size);
        assert_eq!(triple(&shell, *id, "position").z, 50.0);
        let turned = triple(&shell, *id, "rotation").x;
        assert!((turned - 15.0_f64.to_radians()).abs() < 1e-12, "{turned}");
    }
    let saved = objects(&shell);
    assert_eq!(saved.len(), 4);
    save_close_open(&mut shell, &dialogs, "scene.seamwright");
    let reopened = objects(&shell);
    assert_eq!(reopened.len(), saved.len());
    for (before, after) in saved.iter().zip(&reopened) {
        assert_eq!(before.kind(), after.kind());
        assert_eq!(before.values(), after.values(), "{}", before.kind());
    }
}
