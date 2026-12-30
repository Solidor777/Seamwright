// SPDX-License-Identifier: GPL-3.0-only
//! Tests of finding where a point of the pattern, the world or a piece's cloth shows in the
//! window.

use glam::{DVec3, dvec2};
use seamwright_cmd::control::{
    ControlAnswer, ControlError, ControlRequest, FindPlace, FoundPlace, FoundState, MouseAction,
    MouseButton, ObjectFilter, Place, WaitUntil,
};
use seamwright_doc::{KindId, ObjectId, Value};
use seamwright_render::view3d::Camera;
use seamwright_sim::CMD_SIMULATE;

use super::{answer, call, click, drag, mouse};
use crate::fixtures::{
    Shell, object_ids, piece_bounds, shell_first_edge, shell_rect, shell_sew, triple,
};
use crate::view3d::CMD_SELECT_TOOL;

/// The rectangle tool's button.
const RECTANGLE: &str = "Rectangle Piece";

/// The radius of the sphere a new sphere command adds, in millimetres.
const SPHERE_RADIUS_MM: f64 = 150.0;

/// The most seconds of input time a test waits for the cloth to settle.
const WAIT_LIMIT_S: f64 = 60.0;

/// Finds `place` through a call.
fn find(shell: &mut Shell, place: FindPlace) -> FoundPlace {
    match answer(shell, ControlRequest::FindPoint(place)) {
        ControlAnswer::Found(found) => found,
        other => panic!("{other:?}"),
    }
}

/// The window position of a found place, in points.
fn at(found: &FoundPlace) -> [f64; 2] {
    found.at.expect("the point projects")
}

/// Clicks where `found` shows in the window.
fn click_found(shell: &mut Shell, found: &FoundPlace) {
    let action = MouseAction::Click(Place::At(at(found)), MouseButton::Primary);
    call(shell, mouse(action)).unwrap();
}

/// The selection of the active project.
fn selection(shell: &mut Shell) -> Vec<ObjectId> {
    let read = ControlRequest::ReadProject {
        objects: ObjectFilter::Ids(Vec::new()),
    };
    match answer(shell, read) {
        ControlAnswer::Project(state) => state.selection,
        other => panic!("{other:?}"),
    }
}

/// A shell with a sphere in front of the default camera and the 3D view shown, and the points of
/// the sphere's surface nearest to and farthest from the camera, in world millimetres.
fn sphere_scene() -> (Shell, DVec3, DVec3) {
    let mut shell = Shell::start();
    shell.show_panel("view3d.main");
    shell.run_command("scene.add_sphere");
    let open = shell.app().session().active_document().unwrap();
    let eye = Camera::from_pose(open.view_state().active_pose()).eye;
    let id = object_ids(&shell)[0];
    let centre = triple(&shell, id, "position");
    let towards = (eye - centre).normalize() * SPHERE_RADIUS_MM;
    (shell, centre + towards, centre - towards)
}

/// A piece of side 200 mm lying level 400 mm above the ground with the 3D view shown, selected.
fn piece_scene() -> (Shell, ObjectId) {
    let mut shell = Shell::start();
    shell.show_panel("view3d.main");
    let piece = shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(-100.0, 400.0, 100.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(
                -std::f64::consts::FRAC_PI_2,
                0.0,
                0.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &placement);
    shell.select(&[]);
    (shell, piece)
}

/// A place on a seam is on the drawn line of the side, the ends at shares 0 and 1, and a click
/// there selects the seam.
#[test]
fn find_point_gives_a_place_on_a_seam() {
    let mut shell = Shell::start();
    let pieces = [0.0, 200.0].map(|x| shell_rect(&mut shell, dvec2(x, 0.0), dvec2(100.0, 100.0)));
    let sides = pieces.map(|piece| shell_first_edge(&shell, piece));
    let seam = shell_sew(&mut shell, sides);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let place = |at| FindPlace::Seam { seam, side: 0, at };
    let zoom = shell.app().canvas_status().unwrap().view.zoom;
    for (share, x) in [(0.0, 0.0), (1.0, 100.0)] {
        let found = find(&mut shell, place(share));
        let end = shell.canvas_screen_of(dvec2(x, 4.0 / zoom));
        let [found_x, found_y] = at(&found);
        assert!((found_x - f64::from(end.x)).abs() < 0.01, "{found:?}");
        assert!((found_y - f64::from(end.y)).abs() < 0.01, "{found:?}");
    }
    let middle = find(&mut shell, place(0.5));
    assert_eq!(middle.state, FoundState::Visible);
    click_found(&mut shell, &middle);
    assert_eq!(selection(&mut shell), vec![seam]);

    shell.run_command("canvas.toggle_seams");
    assert_eq!(find(&mut shell, place(0.5)).state, FoundState::Hidden);

    let request = ControlRequest::FindPoint(FindPlace::Seam {
        seam: pieces[0],
        side: 0,
        at: 0.5,
    });
    assert!(matches!(
        call(&mut shell, request),
        Err(ControlError::Refused(_))
    ));
}

/// A rectangle drawn with the rectangle tool between two found places has its corners where the
/// places are.
#[test]
fn a_pattern_place_found_and_clicked_hits_that_place() {
    let mut shell = Shell::start();
    call(&mut shell, click(RECTANGLE)).unwrap();
    let start = find(&mut shell, FindPlace::Pattern([0.0, 0.0]));
    let end = find(&mut shell, FindPlace::Pattern([40.0, 25.0]));
    assert_eq!(
        (start.state, end.state),
        (FoundState::Visible, FoundState::Visible)
    );
    let (from, to) = (at(&start), at(&end));
    let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
    call(&mut shell, drag(&[from, middle, to])).unwrap();
    let read = ControlRequest::ReadProject {
        objects: ObjectFilter::Kind(KindId::parse("pattern.piece").unwrap()),
    };
    let ControlAnswer::Project(state) = answer(&mut shell, read) else {
        panic!("no project answer");
    };
    let bounds = piece_bounds(&shell, state.objects[0].id());
    let drawn_point = bounds.max;
    assert!(
        (drawn_point - dvec2(40.0, 25.0)).length() < 0.5,
        "{bounds:?}"
    );
}

/// A point on the sphere's side that faces the camera is visible and one on the far side is
/// covered by the sphere.
#[test]
fn a_place_on_a_sphere_is_visible_in_front_and_covered_behind() {
    let (mut shell, front, back) = sphere_scene();
    let front = find(&mut shell, FindPlace::World(front.to_array()));
    let back = find(&mut shell, FindPlace::World(back.to_array()));
    assert_eq!(
        (front.state, back.state),
        (FoundState::Visible, FoundState::Covered)
    );
}

/// A place on a piece's cloth follows the running cloth, and a click there selects the piece.
#[test]
fn a_cloth_spot_follows_the_running_cloth() {
    let (mut shell, piece) = piece_scene();
    shell.run_command(CMD_SELECT_TOOL);
    let place = FindPlace::Cloth {
        piece,
        at: [100.0, 100.0],
    };
    let before = find(&mut shell, place.clone());
    shell.run_command(CMD_SIMULATE);
    let settle = ControlRequest::Wait {
        until: WaitUntil::ClothSettled,
        limit_s: WAIT_LIMIT_S,
    };
    assert_eq!(
        answer(&mut shell, settle),
        ControlAnswer::Waited { reached: true }
    );
    let after = find(&mut shell, place);
    click_found(&mut shell, &after);
    let clicked_piece = selection(&mut shell)[0];
    shell.run_command(CMD_SIMULATE);
    assert_ne!(before.at, after.at);
    assert_eq!(clicked_piece, piece);
}

/// A cloth spot with a pin's marker on it is covered, and a click there selects the pin.
#[test]
fn a_pinned_spot_is_covered_and_a_click_there_selects_the_pin() {
    let (mut shell, piece) = piece_scene();
    let place = FindPlace::Cloth {
        piece,
        at: [0.0, 0.0],
    };
    let free = find(&mut shell, place.clone());
    let before = object_ids(&shell);
    let pin = [
        ("piece", Value::Ref(Some(piece))),
        ("anchor", Value::Point(dvec2(0.0, 0.0))),
        ("at", Value::Point3(DVec3::new(-100.0, 400.0, 100.0))),
    ];
    shell.run_pattern("sim.add_pin", &pin);
    shell.select(&[]);
    let pinned = find(&mut shell, place);
    click_found(&mut shell, &pinned);
    let added = object_ids(&shell)
        .into_iter()
        .find(|id| !before.contains(id));
    assert_eq!(
        (free.state, pinned.state),
        (FoundState::Visible, FoundState::Covered)
    );
    assert_eq!(selection(&mut shell), [added.unwrap()]);
}

/// A cloth place at each corner and along each side of a piece is visible and a click there
/// selects the piece.
#[test]
fn a_click_at_a_found_place_on_the_edge_of_the_cloth_lands_on_the_piece() {
    let (mut shell, piece) = piece_scene();
    let edge = (0..10)
        .map(|step| f64::from(step) * 20.0)
        .flat_map(|along| {
            [
                [along, 0.0],
                [200.0, along],
                [200.0 - along, 200.0],
                [0.0, 200.0 - along],
            ]
        });
    for at in edge {
        shell.select(&[]);
        let found = find(&mut shell, FindPlace::Cloth { piece, at });
        click_found(&mut shell, &found);
        assert_eq!(
            (found.state, selection(&mut shell)),
            (FoundState::Visible, vec![piece]),
            "{at:?}"
        );
    }
}

/// A world place far to the side of the 3D view and one behind the camera are outside it, and
/// the one behind the camera has no window position.
#[test]
fn a_world_place_beside_the_view_or_behind_the_camera_is_outside() {
    let (mut shell, front, back) = sphere_scene();
    let behind = front + (front - back).normalize() * 1.0e6;
    let beside = find(&mut shell, FindPlace::World([1.0e6, 0.0, 0.0]));
    let behind = find(&mut shell, FindPlace::World(behind.to_array()));
    assert_eq!(
        (beside.state, behind.state, behind.at),
        (FoundState::Outside, FoundState::Outside, None)
    );
}

/// A place under an open menu is covered, a place far off the canvas is outside it and a place of
/// a canvas that another tab hides is hidden.
#[test]
fn a_place_under_an_open_menu_is_covered_off_the_canvas_is_outside_in_a_hidden_panel_is_hidden() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    call(&mut shell, click("Window")).unwrap();
    let last = shell.menu_labels().pop().unwrap();
    let entry = shell.rect_of(&last).center();
    let canvas = shell.app().canvas_status().unwrap();
    assert!(
        canvas.rect.contains(entry),
        "the menu entry lies over the canvas"
    );
    let local = canvas.view.to_world(dvec2(
        f64::from(entry.x - canvas.rect.min.x),
        f64::from(entry.y - canvas.rect.min.y),
    ));
    let menu = find(&mut shell, FindPlace::Pattern(local.to_array()));
    call(&mut shell, super::press("Escape")).unwrap();
    let off = find(&mut shell, FindPlace::Pattern([1.0e6, 1.0e6]));
    shell.show_panel("view3d.main");
    let hidden = find(&mut shell, FindPlace::Pattern([0.0, 0.0]));
    assert_eq!(
        [menu.state, off.state, hidden.state],
        [FoundState::Covered, FoundState::Outside, FoundState::Hidden]
    );
}

/// A cloth place of an object that is not a piece is refused.
#[test]
fn a_cloth_place_of_an_unknown_piece_is_refused() {
    let (mut shell, piece) = piece_scene();
    let other = ObjectId::from_raw(piece.raw() + 1000).unwrap();
    let place = FindPlace::Cloth {
        piece: other,
        at: [0.0, 0.0],
    };
    let reply = call(&mut shell, ControlRequest::FindPoint(place));
    assert!(matches!(reply, Err(ControlError::Refused(_))), "{reply:?}");
}
