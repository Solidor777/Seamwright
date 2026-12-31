// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the property panel, driven through the shell's accessibility tree.

use glam::{DVec2, DVec3, dvec2};
use seamwright_cmd::{CommandId, PanelId};
use seamwright_doc::sewing::SeamView;
use seamwright_doc::{ObjectId, ParamName, ParamValues, Unit, Value};

use crate::LengthUnit;
use crate::editors::{ParamEdit, set_param_args};
use crate::fixtures::{
    Placed, Shell, active_document, object_ids, pattern_geometry, shell_first_edge, shell_rect,
    shell_sew, undo_len, value_of,
};
use crate::property_heading::rows_by_property;

/// A shell with `n` notes whose anchors are `(10 * i, 100 + i)` millimetres, all selected.
/// Returns the shell and the notes' ids.
fn notes_shell(n: usize) -> (Shell, Vec<ObjectId>) {
    let mut shell = Shell::start();
    let name = |text: &str| ParamName::new(text).unwrap();
    for i in 0..n {
        let anchor = Value::Point(DVec2::new(10.0 * i as f64, 100.0 + i as f64));
        let args = ParamValues::from([(name("anchor"), anchor)]);
        shell.run("pad.add_note", args);
    }
    let ids = shell.select_all();
    (shell, ids)
}

#[test]
fn the_panel_lists_the_parameters_of_the_selection() {
    let (shell, _) = notes_shell(1);
    for label in [
        "Width", "Angle", "Title", "Pinned", "Style", "Anchor X", "Anchor Y", "Count",
    ] {
        assert!(shell.has(label), "{label}");
    }
}

#[test]
fn nothing_selected_says_so() {
    assert!(Shell::start().has("Nothing selected"));
}

#[test]
fn typing_a_number_sets_it_on_every_selected_object_as_one_step() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Width", "25");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(25.0));
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn display_units_convert_typed_values() {
    let (mut shell, ids) = notes_shell(1);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    shell.step();
    shell.enter_value("Width", "2.5");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(25.0));
}

#[test]
fn editing_x_of_differing_points_keeps_each_y() {
    let (mut shell, ids) = notes_shell(3);
    let steps = undo_len(&shell);
    shell.enter_value("Anchor X", "5");
    for (i, id) in ids.iter().enumerate() {
        assert_eq!(
            value_of(&shell, *id, "anchor"),
            Value::Point(DVec2::new(5.0, 100.0 + i as f64))
        );
    }
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn untouched_fields_record_no_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    let width = ParamName::new("width").unwrap();
    let args = set_param_args(&ids, &width, &ParamEdit::Set(Value::mm(10.123456)));
    shell.run("seamwright.set_param", args);
    let steps = undo_len(&shell);
    shell.blur_after_focus("Width");
    shell.drag_by("Width", 12.0, 12.0, 2);
    shell.blur_after_focus("Title");
    assert_eq!(undo_len(&shell), steps);
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "width"), Value::mm(10.123456));
    }
}

#[test]
fn a_number_drag_is_one_undo_step() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.drag("Width", 40.0, 4);
    assert_eq!(undo_len(&shell), steps + 1);
    assert_ne!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
    assert_eq!(
        value_of(&shell, ids[0], "width"),
        value_of(&shell, ids[1], "width")
    );
}

#[test]
fn checkbox_choice_and_text_fields_write_through_commands() {
    let (mut shell, ids) = notes_shell(2);
    let steps = undo_len(&shell);
    shell.click("Pinned");
    shell.choose("Style", "Bold");
    shell.enter_value("Title", "Hem");
    for id in &ids {
        assert_eq!(value_of(&shell, *id, "pinned"), Value::Bool(true));
        assert_eq!(value_of(&shell, *id, "style"), Value::Choice("bold".into()));
        assert_eq!(value_of(&shell, *id, "title"), Value::Text("Hem".into()));
    }
    assert_eq!(undo_len(&shell), steps + 3);
}

#[test]
fn a_mixed_checkbox_is_indeterminate_and_a_click_sets_true() {
    let (mut shell, ids) = notes_shell(2);
    let pinned = ParamName::new("pinned").unwrap();
    let args = set_param_args(&ids[..1], &pinned, &ParamEdit::Set(Value::Bool(true)));
    shell.run("seamwright.set_param", args);
    assert_eq!(shell.is_checked("Pinned"), None);
    shell.click("Pinned");
    assert_eq!(value_of(&shell, ids[1], "pinned"), Value::Bool(true));
}

#[test]
fn reset_to_default_from_the_row_menu() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Width", "30");
    shell.secondary_click("Width");
    shell.click("Reset to Default");
    assert_eq!(value_of(&shell, ids[0], "width"), Value::mm(100.0));
}

#[test]
fn objects_of_different_kinds_show_only_shared_parameters() {
    let (mut shell, _) = notes_shell(1);
    shell.run("pad.add_pin", ParamValues::new());
    shell.select_all();
    assert!(shell.has("2 objects"));
    assert!(shell.has("Width"));
    assert!(!shell.has("Angle"));
}

#[test]
fn text_longer_than_the_limit_cannot_be_typed() {
    let (mut shell, ids) = notes_shell(1);
    shell.enter_value("Title", &"a".repeat(40));
    assert_eq!(
        value_of(&shell, ids[0], "title"),
        Value::Text("a".repeat(32))
    );
}

/// A shell with one primitive of each of the commands `scene.add_<name>` in `names`, all selected.
fn primitives_shell(names: &[&str]) -> (Shell, Vec<ObjectId>) {
    let mut shell = Shell::start();
    for name in names {
        shell.run(&format!("scene.add_{name}"), ParamValues::new());
    }
    let ids = shell.select_all();
    (shell, ids)
}

#[test]
fn the_panel_shows_each_property_under_its_heading() {
    let (shell, _) = primitives_shell(&["cone"]);
    for label in ["Transform", "Shape", "Position X", "Height"] {
        assert!(shell.has(label), "{label}");
    }
    let session = shell.app().session();
    let cone = seamwright_doc::KindId::parse("scene.cone").unwrap();
    let schema = &session.registry().catalog().kind(&cone).unwrap().params;
    let all: Vec<_> = schema.defs().iter().collect();
    let rows = rows_by_property(schema, &all);
    let names: Vec<(String, Vec<String>)> = rows
        .iter()
        .map(|(group, defs)| {
            let defs = defs.iter().map(|def| def.name.to_string()).collect();
            (group.id.to_string(), defs)
        })
        .collect();
    assert_eq!(
        names,
        [
            (
                "scene.transform".to_owned(),
                vec![
                    "position".to_owned(),
                    "rotation".to_owned(),
                    "scale".to_owned()
                ]
            ),
            (
                "scene.shape".to_owned(),
                vec!["radius".to_owned(), "height".to_owned()]
            ),
            ("scene.lock".to_owned(), vec!["locked".to_owned()]),
        ]
    );
}

#[test]
fn a_cone_and_a_sphere_share_radius_under_shape() {
    let (shell, _) = primitives_shell(&["cone", "sphere"]);
    assert!(shell.has("Transform"));
    assert!(shell.has("Shape"));
    assert!(shell.has("Radius"));
    assert!(!shell.has("Height"));
}

#[test]
fn typing_a_z_coordinate_moves_only_z() {
    let (mut shell, ids) = primitives_shell(&["cone"]);
    let before = value_of(&shell, ids[0], "position");
    let Value::Point3(start) = before else {
        panic!("a primitive's position is a 3D point");
    };
    let steps = undo_len(&shell);
    shell.enter_value("Position Z", "50");
    assert_eq!(
        value_of(&shell, ids[0], "position"),
        Value::Point3(DVec3::new(start.x, start.y, 50.0))
    );
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn typing_a_rotation_angle_in_degrees_rotates_about_that_axis() {
    let (mut shell, ids) = primitives_shell(&["cube"]);
    shell.enter_value("Rotation Y", "90");
    let Value::Rotation(angles) = value_of(&shell, ids[0], "rotation") else {
        panic!("a primitive's rotation is a rotation");
    };
    assert!((angles.y - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert_eq!((angles.x, angles.z), (0.0, 0.0));
}

/// Picking a unit in one property's heading changes how that property's lengths are shown and
/// read, and no other property's.
#[test]
fn an_override_changes_only_its_own_property() {
    let (mut shell, ids) = primitives_shell(&["cone"]);
    let height_mm = shell.field_number("Height").unwrap();
    let y_mm = shell.field_number("Position Y").unwrap();
    shell.choose("Shape units", "cm");
    shell.step();
    let height_cm = shell.field_number("Height").unwrap();
    assert!((height_cm - height_mm / 10.0).abs() < 1e-9, "{height_cm}");
    assert_eq!(shell.field_number("Position Y"), Some(y_mm));
    shell.enter_value("Height", "40");
    assert_eq!(value_of(&shell, ids[0], "height"), Value::mm(400.0));
    let overrides = shell.app().unit_overrides();
    assert_eq!(
        overrides.get("shell.properties", "scene.shape"),
        Some(LengthUnit::Centimetre)
    );
    shell.choose("Shape units", "Default (mm)");
    shell.step();
    assert_eq!(shell.field_number("Height"), Some(400.0));
    assert_eq!(
        shell
            .app()
            .unit_overrides()
            .get("shell.properties", "scene.shape"),
        None
    );
}

/// A property that holds no length has no unit list.
#[test]
fn a_property_without_a_length_has_no_unit_list() {
    let (shell, _) = notes_shell(1);
    assert!(!shell.has("Options units"));
    let (shell, _) = primitives_shell(&["cone"]);
    assert!(shell.has("Transform units"));
}

/// The same property id in a prompt has a choice of its own: the panel's choice does not reach
/// the prompt and the prompt's does not reach the panel.
#[test]
fn the_same_property_in_a_prompt_keeps_its_own_choice() {
    let (mut shell, _) = primitives_shell(&["cone"]);
    shell.choose("Shape units", "in");
    shell.step();
    shell.answer_command("pattern.create_circle", &[("Size", "100")]);
    let size = pattern_geometry(&shell).bounds().unwrap().size();
    assert!(
        (size.x - 100.0).abs() < 1e-6 && (size.y - 100.0).abs() < 1e-6,
        "{size}"
    );
    shell.run_from_palette("pattern.create_circle");
    assert!(shell.prompt_open());
    shell.type_into("Size", "100");
    shell.choose("Options units", "cm");
    shell.step();
    assert_eq!(shell.field_number("Size"), Some(10.0));
    let overrides = shell.app().unit_overrides();
    let scope = "prompt.pattern.create_circle";
    assert_eq!(
        overrides.get(scope, "seamwright.options"),
        Some(LengthUnit::Centimetre)
    );
    assert_eq!(
        overrides.get("shell.properties", "scene.shape"),
        Some(LengthUnit::Inch)
    );
    assert_eq!(
        overrides.get("shell.properties", "seamwright.options"),
        None
    );
}

/// A shell with one 100 by 60 millimetre piece, selected. Returns the shell and the piece.
fn piece_shell() -> (Shell, ObjectId) {
    let mut shell = Shell::start();
    let args = ParamValues::from([
        (ParamName::new("width").unwrap(), Value::mm(100.0)),
        (ParamName::new("height").unwrap(), Value::mm(60.0)),
    ]);
    shell.run("pattern.create_rectangle", args);
    let piece = pattern_geometry(&shell).pieces()[0].id;
    shell.select(&[piece]);
    shell.step();
    (shell, piece)
}

#[test]
fn a_piece_shows_its_particle_distance_under_the_simulation_heading() {
    let (shell, _) = piece_shell();
    assert!(shell.has("Simulation"));
    assert!(shell.has("Particle distance"));
    assert_eq!(shell.field_number("Particle distance"), Some(20.0));
}

#[test]
fn typing_a_particle_distance_sets_it_as_one_step() {
    let (mut shell, piece) = piece_shell();
    let steps = undo_len(&shell);
    shell.enter_value("Particle distance", "35");
    assert_eq!(
        value_of(&shell, piece, "particle_distance"),
        Value::mm(35.0)
    );
    assert_eq!(undo_len(&shell), steps + 1);
}

#[test]
fn typing_a_particle_distance_outside_5_to_50_mm_clamps_it_to_the_range() {
    let (mut shell, piece) = piece_shell();
    for (text, expected) in [("60", 50.0), ("4", 5.0)] {
        let steps = undo_len(&shell);
        shell.enter_value("Particle distance", text);
        assert_eq!(
            value_of(&shell, piece, "particle_distance"),
            Value::mm(expected)
        );
        assert_eq!(undo_len(&shell), steps + 1);
    }
}

#[test]
fn running_set_param_with_a_particle_distance_outside_5_to_50_mm_is_refused() {
    let (mut shell, piece) = piece_shell();
    let steps = undo_len(&shell);
    let name = ParamName::new("particle_distance").unwrap();
    for mm in [60.0, 4.0] {
        let args = set_param_args(&[piece], &name, &ParamEdit::Set(Value::mm(mm)));
        let id = CommandId::parse("seamwright.set_param").unwrap();
        let result = shell.app_mut().session_mut().run(&id, &args, None);
        assert!(result.is_err(), "{mm} mm");
        assert_eq!(
            value_of(&shell, piece, "particle_distance"),
            Value::mm(20.0)
        );
        assert_eq!(undo_len(&shell), steps);
    }
}

/// The label of the pin parameter that applies only to a pin on a piece.
const SPLIT: &str = "Split (%)";

/// A shell with a 100 mm square piece and, for each of `targets`, a pin of the piece pinned to a
/// new object of that kind (`"piece"` stands for a second piece, `"sphere"` for a sphere, `""`
/// for nothing). Returns the shell and the pins' ids in order.
fn pins_shell(targets: &[&str]) -> (Shell, Vec<ObjectId>) {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, DVec2::splat(100.0));
    let mut pins = Vec::new();
    for target in targets {
        let to = match *target {
            "piece" => Some(shell_rect(
                &mut shell,
                DVec2::splat(200.0),
                DVec2::splat(100.0),
            )),
            "sphere" => {
                shell.run("scene.add_sphere", ParamValues::new());
                Some(*object_ids(&shell).last().unwrap())
            }
            _ => None,
        };
        let params = [
            ("piece", Value::Ref(Some(piece))),
            ("anchor", Value::Point(DVec2::ZERO)),
            ("to", Value::Ref(to)),
            ("at", Value::Point3(DVec3::ZERO)),
        ];
        shell.run_pattern("sim.add_pin", &params);
        pins.push(*object_ids(&shell).last().unwrap());
    }
    (shell, pins)
}

/// A pin to a sphere and a pin in space show the split greyed out with its value.
#[test]
fn a_pin_not_on_a_piece_shows_its_split_greyed_out() {
    let (mut shell, pins) = pins_shell(&["sphere", ""]);
    for pin in pins {
        shell.select(&[pin]);
        shell.step();
        assert!(shell.has(SPLIT));
        assert!(!shell.is_enabled(SPLIT));
        assert_eq!(shell.field_number(SPLIT), Some(50.0));
        assert!(shell.is_enabled("Strength"));
    }
}

/// A pin to a piece shows it enabled, and typing a value changes it in one undo step.
#[test]
fn a_pin_on_a_piece_takes_a_typed_split() {
    let (mut shell, pins) = pins_shell(&["piece"]);
    shell.select(&pins);
    shell.step();
    assert!(shell.is_enabled(SPLIT));
    let steps = undo_len(&shell);
    shell.enter_value(SPLIT, "25");
    assert_eq!(
        value_of(&shell, pins[0], "split"),
        Value::Number {
            value: 25.0,
            unit: Unit::Dimensionless
        }
    );
    assert_eq!(undo_len(&shell), steps + 1);
}

/// With a pin on a piece and a pin on a sphere selected, the row is greyed out.
#[test]
fn a_mixed_selection_greys_out_the_row_unless_it_applies_to_all() {
    let (mut shell, pins) = pins_shell(&["piece", "sphere"]);
    shell.select(&pins);
    shell.step();
    assert!(!shell.is_enabled(SPLIT));
    shell.select(&pins[..1]);
    shell.step();
    assert!(shell.is_enabled(SPLIT));
}

/// The window widths, in points, the panel layout tests run at: the property panel is a fifth of
/// the window, so these give panels of about 377, 313, 249, 213, 193, 173, 153 and 133 points.
const WINDOW_WIDTHS: [f32; 8] = [1920.0, 1600.0, 1280.0, 1100.0, 1000.0, 900.0, 800.0, 700.0];

/// The display scales the layout tests run at.
const SCALES: [f32; 2] = [1.0, 1.5];

/// A shell with a piece, a sphere and a pin of the piece on the sphere. Returns the shell and the
/// three ids in that order.
fn piece_sphere_pin() -> (Shell, [ObjectId; 3]) {
    let mut shell = Shell::start();
    let piece = shell_rect(&mut shell, DVec2::ZERO, DVec2::new(300.0, 300.0));
    shell.run("scene.add_sphere", ParamValues::new());
    let sphere = *object_ids(&shell).last().unwrap();
    let name = |text: &str| ParamName::new(text).unwrap();
    let args = ParamValues::from([
        (name("piece"), Value::Ref(Some(piece))),
        (name("anchor"), Value::Point(DVec2::new(-150.0, 150.0))),
        (name("to"), Value::Ref(Some(sphere))),
        (name("at"), Value::Point3(DVec3::new(0.0, 100.0, 0.0))),
    ]);
    shell.run("sim.add_pin", args);
    let pin = *object_ids(&shell).last().unwrap();
    (shell, [piece, sphere, pin])
}

/// Runs `check` with the rectangle of the property panel and the controls and texts drawn in it,
/// once for each object of `piece_sphere_pin`, window width and display scale.
fn in_every_layout(check: impl Fn(&str, egui::Rect, &[Placed])) {
    let (mut shell, objects) = piece_sphere_pin();
    let panel = PanelId::parse("shell.properties").unwrap();
    for scale in SCALES {
        shell.set_scale(scale);
        for (name, id) in ["piece", "sphere", "pin"].into_iter().zip(objects) {
            shell.select(&[id]);
            for width in WINDOW_WIDTHS {
                shell.resize(width, 800.0);
                let area = shell.app().dock().panel_rect(&panel).unwrap();
                let inside: Vec<Placed> = shell
                    .placed_in(area)
                    .into_iter()
                    .filter(|placed| area.contains(placed.rect.center()))
                    .collect();
                check(
                    &format!("{name} in a window {width} wide at scale {scale}"),
                    area,
                    &inside,
                );
            }
        }
    }
}

#[test]
fn no_row_of_the_property_panel_is_drawn_over_another() {
    in_every_layout(|layout, _, placed| {
        for (index, first) in placed.iter().enumerate() {
            for second in &placed[index + 1..] {
                let both = first.rect.intersect(second.rect);
                assert!(
                    both.width() <= 0.5 || both.height() <= 0.5,
                    "{layout}: `{}` {:?} and `{}` {:?} overlap",
                    first.label,
                    first.rect,
                    second.label,
                    second.rect,
                );
            }
        }
    });
}

/// Scrolls the property panel sideways to its right end, then runs frames until idle.
fn scroll_panel_right(shell: &mut Shell, area: egui::Rect) {
    shell.wheel_at(area.center(), egui::vec2(-1000.0, 0.0));
}

/// In a panel too narrow for a pin's rows, scrolling sideways brings the end of the widest row
/// into view. In a panel that holds every row nothing moves sideways.
#[test]
fn a_narrow_property_panel_scrolls_sideways_to_the_end_of_its_rows() {
    let (mut shell, [_, _, pin]) = piece_sphere_pin();
    let panel = PanelId::parse("shell.properties").unwrap();
    shell.select(&[pin]);
    for (width, narrow) in [(700.0, true), (1600.0, false)] {
        shell.resize(width, 800.0);
        let area = shell.app().dock().panel_rect(&panel).unwrap();
        let before = shell.rect_of("Strength");
        assert_eq!(before.max.x > area.max.x, narrow, "{before:?} in {area:?}");
        scroll_panel_right(&mut shell, area);
        let after = shell.rect_of("Strength");
        // Half a point of slack, as for overlaps: the field's edge can sit that far past the
        // panel's rectangle.
        assert!(after.max.x <= area.max.x + 0.5, "{after:?} in {area:?}");
        assert_eq!(after.max.x < before.max.x, narrow);
    }
}

/// Sets the parameter `param` of `ids` to `value`.
fn set_param(shell: &mut Shell, ids: &[ObjectId], param: &str, value: Value) {
    let name = ParamName::new(param).unwrap();
    let args = set_param_args(ids, &name, &ParamEdit::Set(value));
    shell.run("seamwright.set_param", args);
}

#[test]
fn point_and_axis_fields_show_bare_numbers_and_still_read_a_typed_suffix() {
    let (mut shell, ids) = primitives_shell(&["sphere"]);
    set_param(
        &mut shell,
        &ids,
        "position",
        Value::Point3(DVec3::new(12.5, 0.0, 0.0)),
    );
    shell.step();
    assert_eq!(shell.control_value("Position X").as_deref(), Some("12.50"));
    shell.enter_value("Position Y", "30 mm");
    assert_eq!(
        value_of(&shell, ids[0], "position"),
        Value::Point3(DVec3::new(12.5, 30.0, 0.0))
    );
    assert!(shell.has("Rotation (°)"));
}

#[test]
fn a_notes_point_fields_show_bare_numbers() {
    let (shell, _) = notes_shell(1);
    assert_eq!(shell.control_value("Anchor X").as_deref(), Some("0.00"));
}

#[test]
fn the_unit_list_shows_the_unit_in_use_and_names_the_default_unit() {
    let (mut shell, _) = primitives_shell(&["cone"]);
    assert_eq!(shell.control_value("Shape units").as_deref(), Some("mm"));
    shell.choose("Shape units", "cm");
    shell.step();
    assert_eq!(shell.control_value("Shape units").as_deref(), Some("cm"));
    shell.choose("Shape units", "Default (mm)");
    shell.step();
    assert_eq!(shell.control_value("Shape units").as_deref(), Some("mm"));
    shell.app_mut().preferences_mut().units.length = LengthUnit::Inch;
    shell.step();
    assert_eq!(shell.control_value("Shape units").as_deref(), Some("in"));
    shell.click("Shape units");
    assert!(shell.has("Default (in)"));
}

#[test]
fn a_property_with_only_a_checkbox_has_no_heading() {
    let (shell, _) = primitives_shell(&["cone"]);
    assert!(!shell.has("Lock"));
    assert!(shell.has("Locked"));
    assert!(shell.has("Shape"));
}

#[test]
fn the_kinds_name_is_drawn_once_with_the_unit_list_on_its_line() {
    let (mut shell, [_, _, pin]) = piece_sphere_pin();
    shell.select(&[pin]);
    shell.step();
    let titles = shell.text_rects_of("Pin");
    assert_eq!(titles.len(), 1);
    let title = titles[0];
    let list = shell.rect_of("Pin units");
    assert!(
        (list.center().y - title.center().y).abs() < 2.0,
        "{title:?} {list:?}"
    );
    assert!(list.min.x >= title.max.x);
}

#[test]
fn rows_the_user_can_never_edit_are_not_shown() {
    let (mut shell, [_, _, pin]) = piece_sphere_pin();
    shell.select(&[pin]);
    shell.step();
    assert!(!shell.has("Pinned to"));
    assert!(shell.has("Strength"));
    assert!(!shell.has("Pull"));
    let (shell, _) = piece_shell();
    assert!(!shell.has("Internal shapes"));
    assert!(!shell.has("Outline"));
    assert!(shell.has("Particle distance"));
}

/// At the default window size the three fields of a position and of a rotation share a line, with
/// three digits before the decimal point in each.
#[test]
fn the_three_axis_fields_share_a_line_at_the_default_width() {
    let turn = 359.99_f64.to_radians();
    let (mut sphere, spheres) = primitives_shell(&["sphere"]);
    let (mut piece, piece_id) = piece_shell();
    for (shell, id, position, rotation) in [
        (&mut sphere, spheres[0], "Position", "Rotation"),
        (&mut piece, piece_id, "Position", "Rotation"),
    ] {
        set_param(
            shell,
            &[id],
            "position",
            Value::Point3(DVec3::splat(999.99)),
        );
        set_param(
            shell,
            &[id],
            "rotation",
            Value::Rotation(DVec3::splat(turn)),
        );
        shell.step();
        for row in [position, rotation] {
            let [x, y, z] = ["X", "Y", "Z"].map(|axis| shell.rect_of(&format!("{row} {axis}")));
            assert!(
                x.max.x < y.min.x && y.max.x < z.min.x,
                "{row}: {x:?} {y:?} {z:?}"
            );
            assert_eq!((x.min.y, y.min.y), (y.min.y, z.min.y), "{row}");
        }
    }
}

#[test]
fn the_properties_of_a_seam_show_both_lengths_and_reverse_it() {
    let mut shell = Shell::start();
    let pieces = [(0.0, 100.0), (200.0, 104.0)]
        .map(|(x, width)| shell_rect(&mut shell, dvec2(x, 0.0), dvec2(width, 100.0)));
    let sides = pieces.map(|piece| shell_first_edge(&shell, piece));
    let seam = shell_sew(&mut shell, sides);
    shell.app_mut().preferences_mut().units.length = LengthUnit::Centimetre;
    shell.select(&[seam]);
    assert!(shell.has("Length A: 10.000 cm"));
    assert!(shell.has("Length B: 10.400 cm"));
    assert!(shell.has("Difference: 0.400 cm"));

    let side_b = |shell: &Shell| {
        let document = active_document(shell);
        let object = document.object(seam).unwrap();
        SeamView::read(object).unwrap().sides[1]
    };
    let before = side_b(&shell);
    shell.click("Reverse");
    let after = side_b(&shell);
    assert_eq!((after.from, after.to), (before.to, before.from));
    assert_eq!(after.forward, !before.forward);

    assert!(shell.is_enabled("Reverse"));
    shell.click("Locked");
    assert!(!shell.is_enabled("Reverse"));
}
