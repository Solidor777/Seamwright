// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the pin tool of the 3D view through the window: the two clicks of the tool and what
//! each pins to, cancelling a started pin, how a pin is drawn, a pin added while the cloth runs,
//! and the two strengths typed in the property panel.

use std::time::{Duration, Instant};

use glam::{DVec2, DVec3, dvec3};
use seamwright_cmd::CommandId;
use seamwright_cmd::Selection;
use seamwright_doc::cloth::{ClothKinds, DEFAULT_PIN_STRENGTH_N_M, PinView};
use seamwright_doc::scene::solid_of;
use seamwright_doc::{KindId, ObjectId, ParamValues, Value};
use seamwright_render::view3d::{Camera, SceneLine};
use seamwright_sim::{CMD_SIMULATE, COTTON};

use super::cloth::{centre_of, drawn_cloths, in_front_of, lock_piece, shell_with_piece, the_piece};
use super::picking::{add, selected};
use crate::fixtures::{Shell, piece_bounds, undo_len, value_of};
use crate::view3d::cloth::ClothLayer;
use crate::view3d::pins::{second_click, space_point};
use crate::view3d::{CMD_PIN_TOOL, CMD_TRANSFORM_TOOL};
use seamwright_doc::view::ViewCamera;
use seamwright_geom::Ray3;
use seamwright_sim::Snapshot;

/// The pins of the active document.
fn pins_of(shell: &Shell) -> Vec<PinView> {
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let kinds = ClothKinds::new();
    let objects = document.objects_of_kind(&kinds.pin);
    objects
        .filter_map(|object| PinView::read(object).ok())
        .collect()
}

/// Whether `command` is marked as on.
fn is_on(shell: &Shell, command: &str) -> bool {
    let id = CommandId::parse(command).unwrap();
    shell.app().session().check_state(&id).unwrap().1
}

/// Adds a pin on the piece at its flat vertex 0, pinned at `at`.
fn add_pin_at(shell: &mut Shell, at: DVec3) {
    let piece = the_piece(shell);
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("at", Value::Point3(at)),
    ];
    shell.run_pattern("sim.add_pin", &params);
}

/// With the pin tool on, a click on a locked piece adds no pin.
#[test]
fn the_pin_tool_skips_a_locked_piece() {
    let mut shell = shell_with_piece();
    let piece = the_piece(&shell);
    lock_piece(&mut shell, piece);
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
}

/// With the pin tool on, a click where a sphere hides the cloth starts no pin, and two clicks on
/// cloth nothing hides add one.
#[test]
fn a_primitive_in_front_of_the_cloth_blocks_the_pin_click() {
    let mut shell = shell_with_piece();
    let hidden = DVec3::new(300.0, 300.0, 300.0);
    let blocker = in_front_of(&shell, hidden, 200.0);
    add(&mut shell, "sphere", blocker, Some(50.0));
    shell.run_command(CMD_PIN_TOOL);
    let steps = undo_len(&shell);
    shell.click_view3d(shell.view3d_point(hidden), false);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
    shell.click_view3d(shell.view3d_point(DVec3::new(500.0, 100.0, 300.0)), false);
    assert!(pins_of(&shell).is_empty());
    shell.click_view3d(shell.view3d_point(DVec3::new(100.0, 100.0, 300.0)), false);
    assert_eq!(pins_of(&shell).len(), 1);
}

/// Turning one of the pin tool and the Transform tool on turns the other off.
#[test]
fn the_pin_tool_and_the_transform_tool_are_exclusive() {
    let mut shell = shell_with_piece();
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
    shell.run_command(CMD_PIN_TOOL);
    assert!(is_on(&shell, CMD_PIN_TOOL) && !is_on(&shell, CMD_TRANSFORM_TOOL));
    shell.run_command(CMD_TRANSFORM_TOOL);
    assert!(is_on(&shell, CMD_TRANSFORM_TOOL) && !is_on(&shell, CMD_PIN_TOOL));
}

/// A click with the Transform tool selects a pin, and Delete removes it in one undo step.
#[test]
fn delete_removes_a_selected_pin() {
    let mut shell = shell_with_piece();
    let held = centre_of(&drawn_cloths(&shell)[0]) + DVec3::Z * 20.0;
    add_pin_at(&mut shell, held);
    shell.run_command(CMD_TRANSFORM_TOOL);
    shell.click_view3d(shell.view3d_point(held), false);
    assert_eq!(selected(&shell).len(), 1);
    let steps = undo_len(&shell);
    shell.press("Delete");
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps + 1);
}

/// A pin started in one document is not finished by a click in another document that has a piece
/// of the same id.
#[test]
fn a_started_pin_is_dropped_when_another_document_is_active() {
    let mut shell = shell_with_piece();
    let first = shell.app().session().active().unwrap();
    let first_piece = the_piece(&shell);
    shell.run_command("seamwright.new");
    let size = [("width", Value::mm(600.0)), ("height", Value::mm(600.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command(crate::view3d::camera_command(ViewCamera::Front));
    let second = shell.app().session().active().unwrap();
    assert_eq!(the_piece(&shell), first_piece);
    assert!(shell.app_mut().session_mut().set_active(first));
    shell.run_command(CMD_PIN_TOOL);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    assert!(shell.app_mut().session_mut().set_active(second));
    shell.click_view3d(at, false);
    assert!(pins_of(&shell).is_empty());
    assert!(shell.app_mut().session_mut().set_active(first));
    assert!(pins_of(&shell).is_empty());
}

/// A started pin whose piece is deleted draws no line, and one more click on another piece's cloth
/// starts a new pin, which the next click finishes.
#[test]
fn a_started_pin_is_dropped_when_its_piece_is_gone() {
    let mut shell = pin_shell();
    let piece = the_piece(&shell);
    let other = add_second_piece(&mut shell);
    shell.run_command(CMD_PIN_TOOL);
    let at = shell.view3d_point(centre_of(&drawn_cloths(&shell)[0]));
    shell.click_view3d(at, false);
    shell.select(&[piece]);
    shell.run_command("seamwright.delete");
    assert!(is_on(&shell, CMD_PIN_TOOL), "tool on after delete");
    let middle = centre_of(&drawn_cloths(&shell)[0]);
    shell.move_view3d(shell.view3d_point(middle));
    shell.step();
    assert!(drawn_lines(&shell).is_empty());
    click_world(&mut shell, middle);
    assert!(pins_of(&shell).is_empty());
    assert_eq!(drawn_lines(&shell).len(), 1);
    click_world(&mut shell, middle + dvec3(100.0, 100.0, 0.0));
    let pin = the_pin(&shell);
    assert_eq!((pin.piece, pin.to), (other, Some(other)));
}

/// The spot of a started pin is where its vertex is drawn now, and a point in space lies on the
/// plane through that spot.
#[test]
fn a_started_pin_follows_the_moved_cloth() {
    let shell = shell_with_piece();
    let piece = the_piece(&shell);
    let open = shell.app().session().active_document().unwrap();
    let document = open.editor().document();
    let nobody = Selection::from_ids(Vec::<seamwright_doc::ObjectId>::new());
    let mut layer = ClothLayer::new();
    layer.build(document, &nobody, None);
    let flat_spot = layer.spot(piece, DVec2::ZERO).unwrap();
    let lift = DVec3::new(0.0, 40.0, 0.0);
    let (flat, ..) = layer.build(document, &nobody, None);
    let moved: Vec<DVec3> = flat[0].positions.iter().map(|p| *p + lift).collect();
    let snapshot = Snapshot {
        pieces: vec![(piece, moved)],
        settled: false,
        time_s: 0.0,
        steps: 1,
    };
    layer.build(document, &nobody, Some(&snapshot));
    let spot = layer.spot(piece, DVec2::ZERO).unwrap();
    assert_eq!(spot, flat_spot + lift);
    let view_direction = DVec3::Z;
    let ray = Ray3 {
        origin: DVec3::new(3000.0, 700.0, 3000.0),
        dir: DVec3::new(-0.1, -0.05, -1.0).normalize(),
    };
    let end = second_click(&layer, &[], spot, view_direction, &ray);
    assert!(end.to.is_none());
    assert!((end.world - spot).dot(view_direction).abs() < 1e-6);
    assert_eq!(end.world, space_point(&ray, spot, view_direction));
}

/// The longest a test waits for the worker, in seconds of wall time.
const WAIT_BOUND_S: u64 = 60;

/// The largest distance from a clicked cloth point to the vertex a pin holds, in millimetres: the
/// mesh vertices lie about one particle distance (20 mm) apart.
const VERTEX_REACH_MM: f64 = 30.0;

/// The distance a settled spot may keep from its pin's place, in millimetres.
const PULL_REACH_MM: f64 = 1.0;

/// Clicks the pixel where the active camera shows the world point `world`.
fn click_world(shell: &mut Shell, world: DVec3) {
    let at = shell.view3d_point(world);
    shell.click_view3d(at, false);
}

/// A shell with one 600 mm square piece, zoomed out so that a second piece beside it, a sphere
/// beside them and the empty space above them are all inside the view.
fn pin_shell() -> Shell {
    let mut shell = shell_with_piece();
    let middle = shell.app().view3d_rect().unwrap().center();
    shell.wheel_view3d(middle, -300.0);
    shell
}

/// The world point 400 mm above `point`: over empty space when `point` is on the piece's middle.
fn above(point: DVec3) -> DVec3 {
    point + DVec3::Y * 400.0
}

/// Clicks the middle of the `index`th drawn cloth and returns that point.
fn click_cloth(shell: &mut Shell, index: usize) -> DVec3 {
    let middle = centre_of(&drawn_cloths(shell)[index]);
    click_world(shell, middle);
    middle
}

/// The lines of the last scene the view built.
fn drawn_lines(shell: &Shell) -> Vec<SceneLine> {
    shell.app().view3d_drawn().unwrap().0.lines.clone()
}

/// The pin markers of the last scene the view built.
fn drawn_pins(shell: &Shell) -> Vec<DVec3> {
    let (scene, _) = shell.app().view3d_drawn().unwrap();
    scene.pins.iter().map(|pin| pin.at).collect()
}

/// The active camera's looking direction, as a unit vector.
fn view_direction(shell: &Shell) -> DVec3 {
    let open = shell.app().session().active_document().unwrap();
    let camera = Camera::from_pose(open.view_state().active_pose());
    (camera.target - camera.eye).normalize()
}

/// Adds a second 600 mm square piece, moved 700 mm to the right of the first, and returns it.
fn add_second_piece(shell: &mut Shell) -> ObjectId {
    let size = [("width", Value::mm(600.0)), ("height", Value::mm(600.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let kind = KindId::parse("pattern.piece").unwrap();
    let open = shell.app().session().active_document().unwrap();
    let second = open
        .editor()
        .document()
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id();
    let Value::Point3(position) = value_of(shell, second, "position") else {
        panic!("a piece's position is a 3D point");
    };
    let moved = [
        ("objects", Value::RefList(vec![second])),
        (
            "position",
            Value::List(vec![Value::Point3(position + DVec3::X * 700.0)]),
        ),
    ];
    shell.run_pattern("scene.transform", &moved);
    second
}

/// The world position, in millimetres, of the pattern point `at` of the flat piece `piece`, whose
/// cloth is the `index`th one drawn: the cloth is the pattern moved without turning.
fn world_of(shell: &Shell, piece: ObjectId, index: usize, at: DVec2) -> DVec3 {
    let bounds = piece_bounds(shell, piece);
    let offset =
        centre_of(&drawn_cloths(shell)[index]) - ((bounds.min + bounds.max) / 2.0).extend(0.0);
    at.extend(0.0) + offset
}

/// The pattern point that the world point `world` of the flat piece `piece` shows.
fn pattern_of(shell: &Shell, piece: ObjectId, index: usize, world: DVec3) -> DVec2 {
    (world - world_of(shell, piece, index, DVec2::ZERO)).truncate()
}

/// Whether the pattern point `at` lies inside the bounds of `piece`.
fn inside_piece(shell: &Shell, piece: ObjectId, at: DVec2) -> bool {
    let bounds = piece_bounds(shell, piece);
    at.cmpge(bounds.min).all() && at.cmple(bounds.max).all()
}

/// Adds a pin of `piece` held at its flat vertex 0, pinned to `to` at `at` in the frame of `to`,
/// and returns the pin.
fn add_pin_to(shell: &mut Shell, piece: ObjectId, to: Option<ObjectId>, at: DVec3) -> ObjectId {
    let params = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(DVec2::ZERO)),
        ("to", Value::Ref(to)),
        ("at", Value::Point3(at)),
    ];
    shell.run_pattern("sim.add_pin", &params);
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().objects().last().unwrap().id()
}

/// A shell with the pin tool on, a piece, and the pin started on the middle of the piece.
fn started_shell() -> (Shell, DVec3) {
    let mut shell = pin_shell();
    shell.run_command(CMD_PIN_TOOL);
    let middle = click_cloth(&mut shell, 0);
    shell.move_view3d(shell.view3d_point(middle));
    (shell, middle)
}

/// A radius-100 sphere whose centre is `at`, and the point of its surface nearest the camera
/// straight in front.
fn add_sphere(shell: &mut Shell, at: DVec3) -> (ObjectId, DVec3) {
    let sphere = add(shell, "sphere", at, Some(100.0));
    (sphere, at + DVec3::Z * 100.0)
}

/// The only pin of the active document.
fn the_pin(shell: &Shell) -> PinView {
    let mut pins = pins_of(shell);
    assert_eq!(pins.len(), 1, "one pin was added");
    pins.remove(0)
}

/// The first click starts a pin on the cloth and adds nothing: no pin, no undo step, the
/// selection as it was, and a line from the held vertex follows the pointer.
#[test]
fn the_first_click_on_cloth_starts_a_pin_and_adds_nothing() {
    let mut shell = pin_shell();
    shell.run_command(CMD_PIN_TOOL);
    let (steps, chosen) = (undo_len(&shell), selected(&shell));
    let middle = click_cloth(&mut shell, 0);
    shell.move_view3d(shell.view3d_point(middle));
    assert!(pins_of(&shell).is_empty());
    assert_eq!(undo_len(&shell), steps);
    assert_eq!(selected(&shell), chosen);
    let lines = drawn_lines(&shell);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].from.distance(middle) <= VERTEX_REACH_MM);
}

/// A second click on a sphere pins the held vertex to the sphere at the clicked point of its
/// surface, held in the sphere's own frame, with the default strengths and in one undo step.
#[test]
fn a_second_click_on_a_sphere_pins_the_spot_to_the_sphere() {
    let (mut shell, middle) = started_shell();
    let piece = the_piece(&shell);
    let (sphere, front) = add_sphere(&mut shell, middle + DVec3::X * 600.0);
    let steps = undo_len(&shell);
    click_world(&mut shell, front);
    let pin = the_pin(&shell);
    assert_eq!(pin.piece, piece);
    assert_eq!(pin.to, Some(sphere));
    assert_eq!(pin.strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    assert_eq!(pin.target_strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    let open = shell.app().session().active_document().unwrap();
    let solid = solid_of(open.editor().document().object(sphere).unwrap()).unwrap();
    let held = solid.to_world().transform_point3(pin.at);
    assert!(held.distance(front) < 0.5, "{held:?} against {front:?}");
    assert_eq!(undo_len(&shell), steps + 1);
    shell.press("Mod+Z");
    assert!(pins_of(&shell).is_empty());
}

/// A second click on another piece pins the held vertex to the pattern point of that piece under
/// the pointer.
#[test]
fn a_second_click_on_another_piece_pins_to_its_pattern_point() {
    let mut shell = pin_shell();
    let first = the_piece(&shell);
    let second = add_second_piece(&mut shell);
    shell.run_command(CMD_PIN_TOOL);
    click_cloth(&mut shell, 0);
    let clicked = centre_of(&drawn_cloths(&shell)[1]) + dvec3(100.0, 50.0, 0.0);
    click_world(&mut shell, clicked);
    let pin = the_pin(&shell);
    assert_eq!(pin.piece, first);
    assert_eq!(pin.to, Some(second));
    assert_eq!(pin.at.z, 0.0);
    assert!(inside_piece(&shell, second, pin.at.truncate()));
    let expected = pattern_of(&shell, second, 1, clicked);
    assert!(pin.at.truncate().distance(expected) < 1.0);
}

/// A second click on the piece the pin holds pins it to a pattern point of the same piece.
#[test]
fn a_second_click_on_the_same_piece_pins_it_to_itself() {
    let (mut shell, middle) = started_shell();
    let piece = the_piece(&shell);
    let clicked = middle + dvec3(150.0, -100.0, 0.0);
    click_world(&mut shell, clicked);
    let pin = the_pin(&shell);
    assert_eq!(pin.piece, piece);
    assert_eq!(pin.to, Some(piece));
    assert_eq!(pin.at.z, 0.0);
    let expected = pattern_of(&shell, piece, 0, clicked);
    assert!(pin.at.truncate().distance(expected) < 1.0);
}

/// A second click on empty space pins to a point of the plane through the held spot that faces
/// the camera, at the pixel clicked.
#[test]
fn a_second_click_on_empty_space_pins_to_the_plane_through_the_spot() {
    let (mut shell, middle) = started_shell();
    let spot = drawn_lines(&shell)[0].from;
    let empty = above(middle);
    let at = shell.view3d_point(empty);
    shell.click_view3d(at, false);
    let pin = the_pin(&shell);
    assert_eq!(pin.to, None);
    assert!((pin.at - spot).dot(view_direction(&shell)).abs() < 1e-6);
    assert!(shell.view3d_point(pin.at).distance(at) < 0.5);
}

/// A second click where a sphere hides the cloth pins to the sphere, not to the cloth behind it.
#[test]
fn a_second_click_on_a_sphere_in_front_of_cloth_takes_the_sphere_as_the_target() {
    let mut shell = pin_shell();
    let second = add_second_piece(&mut shell);
    shell.run_command(CMD_PIN_TOOL);
    click_cloth(&mut shell, 0);
    let behind = centre_of(&drawn_cloths(&shell)[1]);
    let (sphere, front) = add_sphere(&mut shell, behind);
    click_world(&mut shell, front);
    let pin = the_pin(&shell);
    assert_ne!(pin.to, Some(second));
    assert_eq!(pin.to, Some(sphere));
}

/// Escape drops a started pin and leaves the tool on, so the next click on empty space adds no
/// pin.
#[test]
fn escape_cancels_a_started_pin_and_keeps_the_tool_on() {
    let (mut shell, middle) = started_shell();
    shell.press("Escape");
    assert!(is_on(&shell, CMD_PIN_TOOL));
    assert!(drawn_lines(&shell).is_empty());
    click_world(&mut shell, above(middle));
    assert!(pins_of(&shell).is_empty());
}

/// Turning the tool off drops a started pin: after it is turned on again, a click on empty space
/// adds no pin.
#[test]
fn turning_the_tool_off_cancels_a_started_pin() {
    let (mut shell, middle) = started_shell();
    shell.click("Pin Tool");
    assert!(!is_on(&shell, CMD_PIN_TOOL));
    shell.click("Pin Tool");
    assert!(is_on(&shell, CMD_PIN_TOOL));
    click_world(&mut shell, above(middle));
    assert!(pins_of(&shell).is_empty());
}

/// With the pin tool on, a click on a pin selects it, and the property panel shows both of its
/// strengths in newtons per metre.
#[test]
fn clicking_a_pin_with_the_pin_tool_selects_it() {
    let mut shell = pin_shell();
    let piece = the_piece(&shell);
    let held = centre_of(&drawn_cloths(&shell)[0]) + DVec3::Z * 20.0;
    let pin = add_pin_to(&mut shell, piece, None, held);
    shell.run_command(CMD_PIN_TOOL);
    click_world(&mut shell, held);
    assert_eq!(selected(&shell), vec![pin]);
    shell.step();
    for label in ["Strength on piece", "Strength on target"] {
        let text = shell.field_text(label).unwrap_or_default();
        assert!(
            text.contains("1000") && text.contains("N/m"),
            "{label}: {text:?}"
        );
    }
}

/// A pin to cloth is drawn as a marker one cloth thickness off the front of the cloth it pulls
/// to, joined by a line to the vertex it holds.
#[test]
fn a_pin_is_drawn_at_its_place_joined_to_its_spot() {
    let mut shell = pin_shell();
    let first = the_piece(&shell);
    let second = add_second_piece(&mut shell);
    let aim = pattern_of(&shell, second, 1, centre_of(&drawn_cloths(&shell)[1]));
    add_pin_to(&mut shell, first, Some(second), aim.extend(0.0));
    shell.step();
    let cloths = drawn_cloths(&shell);
    let [a, b, c] = cloths[1].triangles[0].map(|corner| cloths[1].positions[corner as usize]);
    let front = (b - a).cross(c - a).normalize();
    let thickness_mm = COTTON.thickness_m * 1000.0;
    let place = centre_of(&cloths[1]) + front * thickness_mm;
    let held = world_of(&shell, first, 0, DVec2::ZERO);
    let pins = drawn_pins(&shell);
    assert_eq!(pins.len(), 1);
    assert!(
        pins[0].distance(place) < 1e-6,
        "{:?} against {place:?}",
        pins[0]
    );
    let lines = drawn_lines(&shell);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].to.distance(pins[0]) < 1e-6);
    assert!(lines[0].from.distance(held) < 1e-6);
}

/// While a pin is started, a line from the held vertex ends at the point a second click would
/// pin to: on the plane through the vertex under the pointer over empty space, and on the
/// surface under the pointer over a sphere.
#[test]
fn a_started_pin_draws_a_line_to_the_pointer() {
    let (mut shell, middle) = started_shell();
    let spot = drawn_lines(&shell)[0].from;
    let (_, front) = add_sphere(&mut shell, middle + DVec3::X * 600.0);
    let empty = shell.view3d_point(above(middle));
    shell.move_view3d(empty);
    shell.step();
    let line = drawn_lines(&shell)[0];
    assert_eq!(line.from, spot);
    assert!((line.to - spot).dot(view_direction(&shell)).abs() < 1e-6);
    assert!(shell.view3d_point(line.to).distance(empty) < 0.5);
    let over = shell.view3d_point(front);
    shell.move_view3d(over);
    shell.step();
    assert!(drawn_lines(&shell)[0].to.distance(front) < 0.5);
}

/// The latest snapshot the view read once it holds a step; waits at most the bound.
fn wait_for_steps(shell: &mut Shell) {
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        if let Some(snapshot) = shell.app().view3d_drawn().unwrap().1
            && snapshot.steps > 0
        {
            return;
        }
        assert!(Instant::now() < bound, "no step was drawn within the bound");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A shell with the pin tool on and a 600 mm square piece hanging from two pins at its top corners,
/// running.
fn hanging_shell() -> Shell {
    let mut shell = pin_shell();
    let piece = the_piece(&shell);
    // The coarsest mesh settles in a small part of the wait bound, also on a busy machine.
    shell.run_pattern(
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![piece])),
            ("param", Value::Text("particle_distance".to_owned())),
            ("value", Value::mm(50.0)),
        ],
    );
    for (anchor, at) in [
        (DVec2::new(0.0, 600.0), dvec3(0.0, 600.0, 300.0)),
        (DVec2::new(600.0, 600.0), dvec3(600.0, 600.0, 300.0)),
    ] {
        let params = [
            ("piece", Value::Ref(Some(piece))),
            ("anchor", Value::Point(anchor)),
            ("at", Value::Point3(at)),
        ];
        shell.run_pattern("sim.add_pin", &params);
    }
    shell.run_command(CMD_PIN_TOOL);
    shell.run(CMD_SIMULATE, ParamValues::new());
    shell
}

/// A pin added in the middle of a run pulls the held vertex to its place: within the bound the
/// run settles with the vertex within `PULL_REACH_MM` of the place, from 190 mm away. The place
/// lies beside the cloth and no farther from the two top pins than the cloth reaches flat, so
/// nothing has to stretch.
#[test]
fn a_pin_added_while_simulating_pulls_its_spot_to_the_pin() {
    let mut shell = hanging_shell();
    wait_for_steps(&mut shell);
    let low = drawn_cloths(&shell)[0]
        .positions
        .iter()
        .fold(DVec3::MAX, |a, b| a.min(*b));
    click_world(&mut shell, low + dvec3(30.0, 100.0, 0.0));
    shell.step();
    let spot = drawn_lines(&shell).last().unwrap().from;
    click_world(&mut shell, spot + dvec3(-90.0, 170.0, 0.0));
    let added = pins_of(&shell);
    assert_eq!(added.len(), 3);
    let pin = &added[2];
    assert_eq!(pin.to, None);
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        let settled = shell
            .app()
            .view3d_drawn()
            .unwrap()
            .1
            .is_some_and(|snapshot| snapshot.settled);
        if settled {
            break;
        }
        assert!(
            Instant::now() < bound,
            "the cloth did not settle within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let line = *drawn_lines(&shell).last().unwrap();
    assert!(
        line.to.distance(pin.at) < 1e-6,
        "{line:?} against {:?}",
        pin.at
    );
    let reached = line.from.distance(pin.at);
    assert!(reached < PULL_REACH_MM, "{reached} mm from the place");
    shell.run(CMD_SIMULATE, ParamValues::new());
}

/// Typing a new position for a sphere moves the places of the pins on it by the same offset.
#[test]
fn moving_the_sphere_by_typing_carries_its_pins() {
    let (mut shell, middle) = started_shell();
    let (sphere, front) = add_sphere(&mut shell, middle + DVec3::X * 600.0);
    click_world(&mut shell, front);
    let before = drawn_pins(&shell);
    assert_eq!(before.len(), 1);
    shell.run_command(CMD_PIN_TOOL);
    shell.select(&[sphere]);
    shell.step();
    let x = middle.x + 600.0 + 40.0;
    shell.enter_value("Position X", &x.to_string());
    let after = drawn_pins(&shell);
    assert_eq!(after.len(), 1);
    assert!((after[0] - before[0] - DVec3::X * 40.0).length() < 1e-6);
}

/// A shell with a piece, a second piece and a pin from the first to the second, selected.
fn shell_with_selected_pin() -> (Shell, ObjectId) {
    let mut shell = pin_shell();
    let first = the_piece(&shell);
    let second = add_second_piece(&mut shell);
    let pin = add_pin_to(&mut shell, first, Some(second), dvec3(300.0, 300.0, 0.0));
    shell.select(&[pin]);
    shell.step();
    (shell, pin)
}

/// Typing the strength on the piece changes that side alone, in one undo step.
#[test]
fn the_strength_on_the_piece_is_typed_in_the_property_panel() {
    let (mut shell, _) = shell_with_selected_pin();
    let steps = undo_len(&shell);
    shell.enter_value("Strength on piece", "500");
    let pin = the_pin(&shell);
    assert_eq!(pin.strength_n_m, 500.0);
    assert_eq!(pin.target_strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    assert_eq!(undo_len(&shell), steps + 1);
}

/// Typing the strength on the target changes that side alone, in one undo step.
#[test]
fn the_strength_on_the_target_is_typed_in_the_property_panel() {
    let (mut shell, _) = shell_with_selected_pin();
    let steps = undo_len(&shell);
    shell.enter_value("Strength on target", "250");
    let pin = the_pin(&shell);
    assert_eq!(pin.target_strength_n_m, 250.0);
    assert_eq!(pin.strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
    assert_eq!(undo_len(&shell), steps + 1);
}

/// Typing 0 in either strength is accepted: 0 is the lowest strength, which leaves that side
/// unpulled.
#[test]
fn typing_a_strength_of_zero_sets_it_in_one_undo_step() {
    let (mut shell, _) = shell_with_selected_pin();
    for (label, other) in [
        ("Strength on piece", "Strength on target"),
        ("Strength on target", "Strength on piece"),
    ] {
        let steps = undo_len(&shell);
        shell.enter_value(label, "0");
        let pin = the_pin(&shell);
        let (typed, kept) = if label == "Strength on piece" {
            (pin.strength_n_m, pin.target_strength_n_m)
        } else {
            (pin.target_strength_n_m, pin.strength_n_m)
        };
        assert_eq!(typed, 0.0, "{label}");
        assert_eq!(undo_len(&shell), steps + 1, "{label}");
        assert_ne!(kept, 0.0, "{other} stays");
        shell.press("Mod+Z");
        assert_eq!(the_pin(&shell).strength_n_m, DEFAULT_PIN_STRENGTH_N_M);
        assert_eq!(
            the_pin(&shell).target_strength_n_m,
            DEFAULT_PIN_STRENGTH_N_M
        );
    }
}

/// A strength typed below 0 or above 100,000 N/m is held to the range, as any typed number is.
#[test]
fn a_typed_strength_outside_the_range_is_held_to_the_range() {
    let (mut shell, _) = shell_with_selected_pin();
    shell.enter_value("Strength on piece", "-1");
    assert_eq!(the_pin(&shell).strength_n_m, 0.0);
    shell.enter_value("Strength on piece", "200000");
    assert_eq!(the_pin(&shell).strength_n_m, 100_000.0);
    shell.enter_value("Strength on target", "-1");
    assert_eq!(the_pin(&shell).target_strength_n_m, 0.0);
    shell.enter_value("Strength on target", "200000");
    assert_eq!(the_pin(&shell).target_strength_n_m, 100_000.0);
}
