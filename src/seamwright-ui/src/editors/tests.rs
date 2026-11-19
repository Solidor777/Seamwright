// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the schema field editors and their helpers.

use egui_kittest::kittest::{NodeT, Queryable};
use glam::DVec2;
use seamwright_doc::{
    Blob, GestureId, KindId, Object, ObjectId, ParamDef, ParamName, ParamType, Unit, Value,
};

use super::{
    EditorEnv, FieldValue, ParamChange, ParamEdit, common_params, number_text, param_field,
    set_param_args, track_gesture,
};
use crate::fixtures::Shell;
use crate::{AngleUnit, DisplayUnits, LengthUnit, SchemaOwner, Strings, builtin_tables};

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
}

/// A harness that draws `def` with `value` in `units` through `param_field`.
fn field_harness(
    def: ParamDef,
    value: FieldValue,
    units: DisplayUnits,
) -> egui_kittest::Harness<'static, FieldState> {
    let state = FieldState {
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
