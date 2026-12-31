// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the schema field editors and their helpers.

use egui_kittest::kittest::{NodeT, Queryable};
use std::f64::consts::FRAC_PI_2;

use glam::{DVec2, DVec3};
use seamwright_doc::{
    Blob, GestureId, KindId, Object, ObjectId, ParamDef, ParamName, ParamType, Unit, Value,
};

use super::{
    EditorEnv, FieldValue, ParamChange, ParamEdit, common_params, list_text, number_text,
    param_field, set_param_args, track_gesture,
};
use crate::fixtures::Shell;
use crate::{AngleUnit, DisplayUnits, LengthUnit, SchemaOwner, Strings, Text, builtin_tables};

#[test]
fn field_values_report_agreement_and_mixture() {
    let (a, b) = (Value::mm(1.0), Value::mm(2.0));
    assert_eq!(FieldValue::from_values(&[]), FieldValue::Missing);
    assert_eq!(
        FieldValue::from_values(&[&a, &a]),
        FieldValue::Single(a.clone())
    );
    assert_eq!(
        FieldValue::from_values(&[&a, &b]),
        FieldValue::Mixed(a.clone())
    );
    let (p, q) = (
        Value::Point(DVec2::new(1.0, 2.0)),
        Value::Point(DVec2::new(1.0, 3.0)),
    );
    assert_eq!(
        FieldValue::from_values(&[&p, &q]),
        FieldValue::MixedPoint {
            x: Some(1.0),
            y: None,
            first: DVec2::new(1.0, 2.0)
        }
    );
    assert_eq!(
        FieldValue::from_values(&[&p, &p]),
        FieldValue::Single(p.clone())
    );
}

#[test]
fn number_text_uses_display_units_and_a_dash_for_mixed() {
    let strings = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let cm = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    assert_eq!(
        number_text(Some(123.4), Unit::Millimetre, &cm, &strings),
        "12.340 cm"
    );
    assert_eq!(
        number_text(Some(std::f64::consts::PI), Unit::Radian, &cm, &strings),
        "180.00 °"
    );
    assert_eq!(
        number_text(Some(0.5), Unit::Dimensionless, &cm, &strings),
        "0.500"
    );
    assert_eq!(number_text(None, Unit::Millimetre, &cm, &strings), "—");
}

#[test]
fn set_param_args_name_the_component() {
    let ids = [ObjectId::from_raw(1).unwrap()];
    let width = ParamName::new("width").unwrap();
    let args = set_param_args(&ids, &width, &ParamEdit::PointX(5.0));
    assert_eq!(
        args.get(&ParamName::new("component").unwrap()),
        Some(&Value::Choice("x".into()))
    );
    assert_eq!(
        args.get(&ParamName::new("value").unwrap()),
        Some(&Value::mm(5.0))
    );
    assert_eq!(
        args.get(&ParamName::new("objects").unwrap()),
        Some(&Value::RefList(ids.to_vec()))
    );
    assert_eq!(
        args.get(&ParamName::new("param").unwrap()),
        Some(&Value::Text("width".into()))
    );
    let whole = set_param_args(&ids, &width, &ParamEdit::Set(Value::Bool(true)));
    assert_eq!(
        whole.get(&ParamName::new("component").unwrap()),
        Some(&Value::Choice("whole".into()))
    );
}

#[test]
fn common_params_keep_shared_names_with_equal_types() {
    let mut shell = Shell::start();
    shell.run("pad.add_note", seamwright_doc::ParamValues::new());
    shell.run("pad.add_pin", seamwright_doc::ParamValues::new());
    let session = shell.app().session();
    let catalog = session.registry().catalog();
    let document = session.active_document().unwrap().editor().document();
    let objects: Vec<&Object> = document.objects().collect();
    let names = |objects: &[&Object]| -> Vec<String> {
        common_params(objects, catalog)
            .iter()
            .map(|def| def.name.to_string())
            .collect()
    };
    assert_eq!(names(&objects), ["width"]);
    assert_eq!(
        names(&objects[..1]),
        [
            "width", "angle", "title", "pinned", "style", "anchor", "count"
        ]
    );
}

/// The state of a one-field harness: what the field shows and what it reported.
struct FieldState {
    /// The English strings.
    strings: Strings,
    /// The display units.
    units: DisplayUnits,
    /// The definition of the field.
    def: ParamDef,
    /// The value the field shows.
    value: FieldValue,
    /// Every change the field reported, in order.
    changes: Vec<ParamChange>,
    /// Whether a reported change replaces the shown value, as a caller that applies it does.
    follow: bool,
}

/// A harness that draws `def` with `value` in `units` through `param_field`.
fn field_harness(
    def: ParamDef,
    value: FieldValue,
    units: DisplayUnits,
) -> egui_kittest::Harness<'static, FieldState> {
    harness_following(def, value, units, false)
}

/// Like `field_harness`; with `follow` set, a reported whole-value change becomes the shown value.
fn harness_following(
    def: ParamDef,
    value: FieldValue,
    units: DisplayUnits,
    follow: bool,
) -> egui_kittest::Harness<'static, FieldState> {
    let state = FieldState {
        follow,
        strings: Strings::new(builtin_tables().unwrap(), "en").unwrap(),
        units,
        def,
        value,
        changes: Vec::new(),
    };
    egui_kittest::Harness::new_ui_state(
        |ui, state| {
            let kind = KindId::parse("geo.note").unwrap();
            let env = EditorEnv {
                strings: &state.strings,
                units: &state.units,
                owner: SchemaOwner::Kind(&kind),
                enabled: true,
            };
            if let Some(change) = param_field(ui, &state.def, &state.value, &env) {
                if let (true, ParamEdit::Set(value)) = (state.follow, &change.edit) {
                    state.value = FieldValue::Single(value.clone());
                }
                state.changes.push(change);
            }
        },
        state,
    )
}

#[test]
fn a_value_beyond_a_bound_shown_in_inches_stays_within_the_bound() {
    let max = 1_000_000.0;
    let def = ParamDef {
        name: ParamName::new("width").unwrap(),
        label: "Width".into(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Millimetre,
            min: 0.0,
            max,
        },
        default: Some(Value::mm(1.0)),
    };
    let units = DisplayUnits {
        length: LengthUnit::Inch,
        angle: AngleUnit::Degree,
    };
    assert!(
        units.from_display(Unit::Millimetre, units.to_display(Unit::Millimetre, max)) > max,
        "the round trip must overshoot for this test to mean anything"
    );
    let mut harness = field_harness(def, FieldValue::Single(Value::mm(5.0)), units);
    harness.run();
    harness.get_by_label("Width").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("99999999".to_owned()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    let changes = &harness.state().changes;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].edit, ParamEdit::Set(Value::mm(max)));
}

#[test]
fn dragging_a_mixed_number_starts_from_the_first_objects_value() {
    let def = ParamDef {
        name: ParamName::new("width").unwrap(),
        label: "Width".into(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Millimetre,
            min: 0.0,
            max: 1000.0,
        },
        default: Some(Value::mm(1.0)),
    };
    let mut harness = field_harness(
        def,
        FieldValue::Mixed(Value::mm(40.0)),
        DisplayUnits::default(),
    );
    harness.run();
    let start = harness.get_by_label("Width").rect().center();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.hover_at(start);
    harness.step();
    harness.event(button(start, true));
    harness.step();
    let mut at = start;
    for _ in 0..4 {
        at.x += 5.0;
        harness.hover_at(at);
        harness.step();
    }
    harness.event(button(at, false));
    harness.run();
    let changes = &harness.state().changes;
    assert!(!changes.is_empty(), "the drag must report a change");
    for change in changes {
        let ParamEdit::Set(Value::Number { value, .. }) = &change.edit else {
            panic!("a number field sets a number");
        };
        assert!(
            (*value - 40.0).abs() < 10.0 && *value > 40.0,
            "the drag must start near 40 mm, got {value}"
        );
    }
}

#[test]
fn a_typed_change_carries_no_gesture_even_when_one_was_left_behind() {
    let ctx = egui::Context::default();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let response = ui.allocate_response(egui::vec2(10.0, 10.0), egui::Sense::drag());
        ui.data_mut(|data| data.insert_temp(response.id, GestureId::fresh()));
        assert_eq!(track_gesture(ui, &response), None);
        assert_eq!(
            ui.data(|data| data.get_temp::<GestureId>(response.id)),
            None
        );
    });
    output.drop_without_applying_deltas();
}

#[test]
fn a_read_only_row_keeps_its_value_text_and_has_the_parameter_name() {
    let def = ParamDef {
        name: ParamName::new("data").unwrap(),
        label: "Data".into(),
        tip: String::new(),
        ty: ParamType::Blob,
        default: None,
    };
    let value = FieldValue::Single(Value::Blob(Blob::new(vec![1, 2, 3])));
    let mut harness = field_harness(def, value, DisplayUnits::default());
    harness.run();
    let node = harness
        .query_all_by_value("3 bytes")
        .find(|node| node.accesskit_node().role() == egui::accesskit::Role::Label)
        .expect("the label node keeps the value text");
    assert_eq!(node.accesskit_node().label().as_deref(), Some("Data"));
}

/// A list parameter named `vertices` whose items have the type `item`.
fn list_def(item: ParamType) -> ParamDef {
    ParamDef {
        name: ParamName::new("vertices").unwrap(),
        label: "Vertices".into(),
        tip: String::new(),
        ty: ParamType::List {
            item: Box::new(item),
            min_len: 0,
            max_len: 8,
        },
        default: None,
    }
}

/// Draws `def` showing `value`, types `text` into it, presses Enter and returns the last change
/// the field reported.
fn type_into_field(
    def: &ParamDef,
    value: &FieldValue,
    units: &DisplayUnits,
    text: &str,
) -> Option<ParamChange> {
    let mut harness = field_harness(def.clone(), value.clone(), *units);
    harness.run();
    harness.get_by_label(&def.label).click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    if text.is_empty() {
        harness.key_press(egui::Key::Backspace);
    } else {
        harness.event(egui::Event::Text(text.to_owned()));
    }
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.state().changes.last().cloned()
}

/// A list of points is typed in the display unit and stored in millimetres.
#[test]
fn a_list_field_parses_points_in_display_units() {
    let def = list_def(ParamType::Point);
    let units = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    let change = type_into_field(
        &def,
        &FieldValue::Single(Value::List(vec![])),
        &units,
        "1 2; 3 4",
    );
    assert_eq!(
        change.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![
            Value::Point(DVec2::new(10.0, 20.0)),
            Value::Point(DVec2::new(30.0, 40.0)),
        ])))
    );
}

/// A list of 3D points shows and reads three numbers per item in the display length unit.
#[test]
fn a_list_field_reads_and_writes_point3_items_in_display_units() {
    let def = list_def(ParamType::Point3);
    let units = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    let s = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let items = [Value::Point3(DVec3::new(10.0, 20.0, 30.0))];
    assert_eq!(list_text(&items, &units, &s), "1 2 3");
    let change = type_into_field(
        &def,
        &FieldValue::Single(Value::List(vec![])),
        &units,
        "1 2 3; 4 5 6",
    );
    assert_eq!(
        change.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![
            Value::Point3(DVec3::new(10.0, 20.0, 30.0)),
            Value::Point3(DVec3::new(40.0, 50.0, 60.0)),
        ])))
    );
}

/// A list of rotations shows and reads three numbers per item in the display angle unit.
#[test]
fn a_list_field_reads_and_writes_rotation_items_in_display_units() {
    let def = list_def(ParamType::Rotation);
    let units = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    let s = Strings::new(builtin_tables().unwrap(), "en").unwrap();
    let items = [Value::Rotation(DVec3::new(FRAC_PI_2, 0.0, 0.0))];
    assert_eq!(list_text(&items, &units, &s), "90 0 0");
    let change = type_into_field(
        &def,
        &FieldValue::Single(Value::List(vec![])),
        &units,
        "90 0 180",
    );
    assert_eq!(
        change.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![Value::Rotation(
            DVec3::new(FRAC_PI_2, 0.0, std::f64::consts::PI)
        )])))
    );
}

/// Text that does not parse as the item type, or has an empty item, writes nothing.
#[test]
fn a_malformed_list_writes_nothing() {
    let def = list_def(ParamType::Point);
    for text in ["1 2; 3", "1 2;; 3 4", "a b", "1 2 3"] {
        let change = type_into_field(
            &def,
            &FieldValue::Single(Value::List(vec![])),
            &DisplayUnits::default(),
            text,
        );
        assert_eq!(change, None, "{text}");
    }
}

/// A list that parses but fails the parameter's own check writes nothing.
#[test]
fn a_list_beyond_the_length_limit_writes_nothing() {
    let def = list_def(ParamType::Bool);
    let nine = ["true"; 9].join("; ");
    let shown = FieldValue::Single(Value::List(vec![]));
    let change = type_into_field(&def, &shown, &DisplayUnits::default(), &nine);
    assert_eq!(change, None);
}

/// Booleans, numbers and choices are typed as their own text, and an empty text is an empty list.
#[test]
fn a_list_field_reads_other_item_types_and_an_empty_text() {
    let units = DisplayUnits::default();
    let shown = FieldValue::Single(Value::List(vec![Value::Bool(true)]));
    let bools = type_into_field(&list_def(ParamType::Bool), &shown, &units, "false; true");
    assert_eq!(
        bools.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![
            Value::Bool(false),
            Value::Bool(true)
        ])))
    );
    let empty = type_into_field(&list_def(ParamType::Bool), &shown, &units, "");
    assert_eq!(
        empty.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![])))
    );
    let lengths = ParamType::Number {
        unit: Unit::Millimetre,
        min: 0.0,
        max: 1000.0,
    };
    let typed = type_into_field(&list_def(lengths), &shown, &units, "12.5; 3");
    assert_eq!(
        typed.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![
            Value::mm(12.5),
            Value::mm(3.0)
        ])))
    );
}

/// A list shows as its items in the display unit, and an untouched field reports no change.
#[test]
fn an_untouched_list_field_shows_its_text_and_reports_nothing() {
    let def = list_def(ParamType::Point);
    let value = Value::List(vec![
        Value::Point(DVec2::new(1.5, 2.0)),
        Value::Point(DVec2::new(3.0, 4.0)),
    ]);
    let mut harness = field_harness(def, FieldValue::Single(value), DisplayUnits::default());
    harness.run();
    assert!(harness.query_all_by_value("1.5 2; 3 4").next().is_some());
    assert!(harness.state().changes.is_empty());
}

/// A list field over objects whose lists differ is read-only: it shows the mixed marker, offers no
/// text input, and reports no change.
#[test]
fn a_list_field_over_differing_lists_is_read_only() {
    let first = Value::List(vec![Value::Bool(true)]);
    let mixed_text = Strings::new(builtin_tables().unwrap(), "en")
        .unwrap()
        .text(Text::FieldMixed)
        .to_owned();
    let mut harness = field_harness(
        list_def(ParamType::Bool),
        FieldValue::Mixed(first),
        DisplayUnits::default(),
    );
    harness.run();
    assert!(harness.query_all_by_value(&mixed_text).next().is_some());
    assert!(
        harness
            .query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
            .next()
            .is_none()
    );
    assert!(harness.state().changes.is_empty());
}

/// A list field with no value yet is an editable empty list: typing items reports the list.
#[test]
fn a_list_field_with_no_value_yet_is_editable() {
    let def = list_def(ParamType::Point);
    let change = type_into_field(
        &def,
        &FieldValue::Missing,
        &DisplayUnits::default(),
        "1 2; 3 4",
    );
    assert_eq!(
        change.map(|c| c.edit),
        Some(ParamEdit::Set(Value::List(vec![
            Value::Point(DVec2::new(1.0, 2.0)),
            Value::Point(DVec2::new(3.0, 4.0)),
        ])))
    );
}

/// A length parameter of 0 to 1000 mm, labelled "Width".
fn width_def() -> ParamDef {
    ParamDef {
        name: ParamName::new("width").unwrap(),
        label: "Width".into(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Millimetre,
            min: 0.0,
            max: 1000.0,
        },
        default: Some(Value::mm(1.0)),
    }
}

/// Units that show lengths in `length` and angles in degrees.
fn shown_in(length: LengthUnit) -> DisplayUnits {
    DisplayUnits {
        length,
        angle: AngleUnit::Degree,
    }
}

/// Focuses the field labelled `label`, replaces its text with `text` and presses Enter.
fn enter_text(harness: &mut egui_kittest::Harness<'static, FieldState>, label: &str, text: &str) {
    harness.get_by_label(label).click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text(text.to_owned()));
    harness.key_press(egui::Key::Enter);
    harness.run();
}

/// The role and the value text of the field labelled `label`.
fn role_and_text(
    harness: &egui_kittest::Harness<'static, FieldState>,
    label: &str,
) -> (egui::accesskit::Role, String) {
    let node = harness.get_by_label(label);
    (
        node.accesskit_node().role(),
        node.accesskit_node().value().unwrap_or_default(),
    )
}

/// The colour that the painted text `text` has, if some text shape shows exactly it.
fn painted_colour(
    harness: &egui_kittest::Harness<'static, FieldState>,
    text: &str,
) -> Option<egui::Color32> {
    harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => shape
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color),
            _ => None,
        })
}

#[test]
fn typed_arithmetic_writes_the_result_read_in_the_display_unit() {
    let angle = ParamDef {
        name: ParamName::new("angle").unwrap(),
        label: "Angle".into(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Radian,
            min: 0.0,
            max: 7.0,
        },
        default: Some(Value::Number {
            value: 0.0,
            unit: Unit::Radian,
        }),
    };
    let start = FieldValue::Single(Value::mm(5.0));
    let cases = [
        (LengthUnit::Millimetre, "35+35", 70.0),
        (LengthUnit::Centimetre, "1+1", 20.0),
        (LengthUnit::Inch, "2 1/2", 63.5),
    ];
    for (length, text, millimetres) in cases {
        let change = type_into_field(&width_def(), &start, &shown_in(length), text);
        let Some(ParamChange {
            edit: ParamEdit::Set(Value::Number { value, .. }),
            ..
        }) = change
        else {
            panic!("{text} must write a number");
        };
        assert!((value - millimetres).abs() < 1e-9, "{text}: {value}");
    }
    let change = type_into_field(
        &angle,
        &FieldValue::Single(Value::Number {
            value: 0.5,
            unit: Unit::Radian,
        }),
        &DisplayUnits::default(),
        "45*2",
    );
    let Some(ParamChange {
        edit: ParamEdit::Set(Value::Number { value, .. }),
        ..
    }) = change
    else {
        panic!("45*2 must write a number");
    };
    assert!((value - FRAC_PI_2).abs() < 1e-12, "{value}");
}

#[test]
fn a_typed_result_is_shown_formatted_like_any_value() {
    let mut harness = harness_following(
        width_def(),
        FieldValue::Single(Value::mm(5.0)),
        DisplayUnits::default(),
        true,
    );
    harness.run();
    enter_text(&mut harness, "Width", "35+35");
    let (role, text) = role_and_text(&harness, "Width");
    assert_eq!(role, egui::accesskit::Role::SpinButton);
    assert!(text.starts_with("70") && !text.contains('+'), "{text}");
}

#[test]
fn invalid_arithmetic_stays_in_the_error_colour_and_writes_nothing() {
    let mut harness = harness_following(
        width_def(),
        FieldValue::Single(Value::mm(5.0)),
        DisplayUnits::default(),
        true,
    );
    harness.run();
    enter_text(&mut harness, "Width", "12+");
    assert!(harness.state().changes.is_empty());
    assert_eq!(
        role_and_text(&harness, "Width"),
        (egui::accesskit::Role::TextInput, "12+".to_owned())
    );
    assert_eq!(
        painted_colour(&harness, "12+"),
        Some(harness.ctx.global_style().visuals.error_fg_color)
    );
    enter_text(&mut harness, "Width", "12+3");
    let changes = &harness.state().changes;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].edit, ParamEdit::Set(Value::mm(15.0)));
    let (role, text) = role_and_text(&harness, "Width");
    assert_eq!(role, egui::accesskit::Role::SpinButton);
    assert!(text.starts_with("15"), "{text}");
}

#[test]
fn escape_drops_refused_text() {
    let mut harness = harness_following(
        width_def(),
        FieldValue::Single(Value::mm(5.0)),
        DisplayUnits::default(),
        true,
    );
    harness.run();
    enter_text(&mut harness, "Width", "12+");
    harness.get_by_label("Width").click();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    let (role, text) = role_and_text(&harness, "Width");
    assert_eq!(role, egui::accesskit::Role::SpinButton);
    assert!(text.starts_with('5'), "{text}");
    assert!(harness.state().changes.is_empty());
}

#[test]
fn leaving_a_mixed_field_untouched_keeps_the_dash() {
    let mut harness = harness_following(
        width_def(),
        FieldValue::Mixed(Value::mm(5.0)),
        DisplayUnits::default(),
        true,
    );
    harness.run();
    harness.get_by_label("Width").click();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    let (role, text) = role_and_text(&harness, "Width");
    assert_eq!(role, egui::accesskit::Role::SpinButton);
    assert_eq!(text, "—");
    assert!(harness.state().changes.is_empty());
}

#[test]
fn an_int_field_refuses_a_result_that_is_not_whole() {
    let def = ParamDef {
        name: ParamName::new("count").unwrap(),
        label: "Count".into(),
        tip: String::new(),
        ty: ParamType::Int { min: 0, max: 100 },
        default: Some(Value::Int(1)),
    };
    let start = FieldValue::Single(Value::Int(5));
    let units = DisplayUnits::default();
    let mut harness = field_harness(def.clone(), start.clone(), units);
    harness.run();
    enter_text(&mut harness, "Count", "7/2");
    assert!(harness.state().changes.is_empty());
    assert_eq!(
        role_and_text(&harness, "Count"),
        (egui::accesskit::Role::TextInput, "7/2".to_owned())
    );
    let change = type_into_field(&def, &start, &units, "6/3");
    assert_eq!(change.map(|c| c.edit), Some(ParamEdit::Set(Value::Int(2))));
}

#[test]
fn each_point_coordinate_is_its_own_expression() {
    let def = ParamDef {
        name: ParamName::new("anchor").unwrap(),
        label: "Anchor".into(),
        tip: String::new(),
        ty: ParamType::Point,
        default: Some(Value::Point(DVec2::ZERO)),
    };
    let start = FieldValue::Single(Value::Point(DVec2::new(1.0, 2.0)));
    let units = DisplayUnits::default();
    let mut harness = field_harness(def.clone(), start.clone(), units);
    harness.run();
    enter_text(&mut harness, "Anchor X", "10+5");
    assert_eq!(
        harness.state().changes.last().map(|c| c.edit.clone()),
        Some(ParamEdit::PointX(15.0))
    );
    let mut harness = field_harness(def, start, units);
    harness.run();
    enter_text(&mut harness, "Anchor Y", "2*4");
    assert_eq!(
        harness.state().changes.last().map(|c| c.edit.clone()),
        Some(ParamEdit::PointY(8.0))
    );
}

/// A 3D point parameter named `position`.
fn position_def() -> ParamDef {
    ParamDef {
        name: ParamName::new("position").unwrap(),
        label: "Position".into(),
        tip: String::new(),
        ty: ParamType::Point3,
        default: Some(Value::Point3(DVec3::ZERO)),
    }
}

/// A rotation parameter named `rotation`.
fn rotation_def() -> ParamDef {
    ParamDef {
        name: ParamName::new("rotation").unwrap(),
        label: "Rotation".into(),
        tip: String::new(),
        ty: ParamType::Rotation,
        default: Some(Value::Rotation(DVec3::ZERO)),
    }
}

#[test]
fn differing_3d_points_keep_their_shared_components() {
    let a = Value::Point3(DVec3::new(1.0, 2.0, 3.0));
    let b = Value::Point3(DVec3::new(1.0, 5.0, 3.0));
    assert_eq!(
        FieldValue::from_values(&[&a, &b]),
        FieldValue::MixedTriple {
            values: [Some(1.0), None, Some(3.0)],
            first: DVec3::new(1.0, 2.0, 3.0)
        }
    );
    assert_eq!(
        FieldValue::from_values(&[&a, &a]),
        FieldValue::Single(a.clone())
    );
    let (r, s) = (
        Value::Rotation(DVec3::new(0.0, 1.0, 2.0)),
        Value::Rotation(DVec3::new(0.5, 1.0, 2.0)),
    );
    assert_eq!(
        FieldValue::from_values(&[&r, &s]),
        FieldValue::MixedTriple {
            values: [None, Some(1.0), Some(2.0)],
            first: DVec3::new(0.0, 1.0, 2.0)
        }
    );
}

#[test]
fn a_typed_z_coordinate_reports_point_z() {
    let start = FieldValue::Single(Value::Point3(DVec3::new(1.0, 2.0, 3.0)));
    let mut harness = field_harness(position_def(), start, DisplayUnits::default());
    harness.run();
    enter_text(&mut harness, "Position Z", "30");
    assert_eq!(
        harness.state().changes.last().map(|c| c.edit.clone()),
        Some(ParamEdit::PointZ(30.0))
    );
    enter_text(&mut harness, "Position X", "10+5");
    assert_eq!(
        harness.state().changes.last().map(|c| c.edit.clone()),
        Some(ParamEdit::PointX(15.0))
    );
    enter_text(&mut harness, "Position Y", "7");
    assert_eq!(
        harness.state().changes.last().map(|c| c.edit.clone()),
        Some(ParamEdit::PointY(7.0))
    );
}

#[test]
fn a_rotation_angle_is_typed_in_degrees_and_reported_in_radians() {
    let start = FieldValue::Single(Value::Rotation(DVec3::ZERO));
    let units = DisplayUnits::default();
    assert_eq!(units.angle, AngleUnit::Degree);
    let mut harness = field_harness(rotation_def(), start, units);
    harness.run();
    enter_text(&mut harness, "Rotation Y", "90");
    let edit = harness.state().changes.last().map(|c| c.edit.clone());
    assert!(
        matches!(edit, Some(ParamEdit::AngleY(y)) if (y - FRAC_PI_2).abs() < 1e-12),
        "{edit:?}"
    );
    enter_text(&mut harness, "Rotation X", "45");
    let edit = harness.state().changes.last().map(|c| c.edit.clone());
    assert!(
        matches!(edit, Some(ParamEdit::AngleX(x)) if (x - FRAC_PI_2 / 2.0).abs() < 1e-12),
        "{edit:?}"
    );
    enter_text(&mut harness, "Rotation Z", "180");
    let edit = harness.state().changes.last().map(|c| c.edit.clone());
    assert!(
        matches!(edit, Some(ParamEdit::AngleZ(z)) if (z - std::f64::consts::PI).abs() < 1e-12),
        "{edit:?}"
    );
}

#[test]
fn a_mixed_3d_point_shows_a_dash_only_where_the_objects_differ() {
    let start = FieldValue::MixedTriple {
        values: [Some(1.0), None, Some(3.0)],
        first: DVec3::new(1.0, 2.0, 3.0),
    };
    let mut harness = field_harness(position_def(), start, DisplayUnits::default());
    harness.run();
    let (_, y) = role_and_text(&harness, "Position Y");
    assert_eq!(y, "—");
    let (_, x) = role_and_text(&harness, "Position X");
    assert!(x.starts_with('1'), "{x}");
}

#[test]
fn set_param_args_name_the_z_and_angle_components() {
    let ids = [ObjectId::from_raw(1).unwrap()];
    let name = ParamName::new("position").unwrap();
    let component = ParamName::new("component").unwrap();
    let value = ParamName::new("value").unwrap();
    let args = set_param_args(&ids, &name, &ParamEdit::PointZ(5.0));
    assert_eq!(args.get(&component), Some(&Value::Choice("z".into())));
    assert_eq!(args.get(&value), Some(&Value::mm(5.0)));
    let args = set_param_args(&ids, &name, &ParamEdit::AngleX(1.0));
    assert_eq!(args.get(&component), Some(&Value::Choice("x".into())));
    assert_eq!(args.get(&value), Some(&Value::rad(1.0)));
    let args = set_param_args(&ids, &name, &ParamEdit::AngleY(1.0));
    assert_eq!(args.get(&component), Some(&Value::Choice("y".into())));
    let args = set_param_args(&ids, &name, &ParamEdit::AngleZ(1.0));
    assert_eq!(args.get(&component), Some(&Value::Choice("z".into())));
}
