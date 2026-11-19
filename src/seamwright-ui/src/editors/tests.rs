// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the schema field editors and their helpers.

use glam::DVec2;
use seamwright_doc::{Object, ObjectId, ParamName, Unit, Value};

use super::{FieldValue, ParamEdit, common_params, number_text, set_param_args};
use crate::fixtures::Shell;
use crate::{AngleUnit, DisplayUnits, LengthUnit, Strings, builtin_tables};

#[test]
fn field_values_report_agreement_and_mixture() {
    let (a, b) = (Value::mm(1.0), Value::mm(2.0));
    assert_eq!(FieldValue::from_values(&[]), FieldValue::Missing);
    assert_eq!(
        FieldValue::from_values(&[&a, &a]),
        FieldValue::Single(a.clone())
    );
    assert_eq!(FieldValue::from_values(&[&a, &b]), FieldValue::Mixed);
    let (p, q) = (
        Value::Point(DVec2::new(1.0, 2.0)),
        Value::Point(DVec2::new(1.0, 3.0)),
    );
    assert_eq!(
        FieldValue::from_values(&[&p, &q]),
        FieldValue::MixedPoint {
            x: Some(1.0),
            y: None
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
