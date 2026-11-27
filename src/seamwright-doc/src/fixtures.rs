// SPDX-License-Identifier: GPL-3.0-only
//! Shared test fixtures: a catalog with one section and two kinds, and short constructors.

use std::f64::consts::TAU;
use std::sync::Arc;

use glam::DVec2;

use crate::{
    Blob, Catalog, ChoiceOption, KindId, KindSchema, Message, Namespace, ParamDef, ParamName,
    ParamSchema, ParamType, SectionSchema, Unit, Value,
};

/// A parameter name known to be valid.
pub(crate) fn p(name: &str) -> ParamName {
    ParamName::new(name).unwrap()
}

/// A message with the key `key` and no arguments.
pub(crate) fn msg(key: &str) -> Message {
    Message::parse(key).unwrap()
}

/// The id of the note kind.
pub(crate) fn note() -> KindId {
    KindId::parse("geo.note").unwrap()
}

/// The id of the shape kind.
pub(crate) fn shape() -> KindId {
    KindId::parse("geo.shape").unwrap()
}

/// A parameter definition with a default.
fn def(name: &str, ty: ParamType, default: Value) -> ParamDef {
    ParamDef {
        name: p(name),
        label: name.to_owned(),
        ty,
        default: Some(default),
    }
}

/// A choice option whose label is its id.
fn option(id: &str) -> ChoiceOption {
    ChoiceOption {
        id: id.to_owned(),
        label: id.to_owned(),
    }
}

/// The parameters of the note kind: a text, a width in millimetres and an optional reference to
/// another note.
fn note_params() -> ParamSchema {
    ParamSchema::new(vec![
        def(
            "text",
            ParamType::Text {
                multiline: false,
                max_chars: 200,
            },
            Value::Text(String::new()),
        ),
        def(
            "width",
            ParamType::Number {
                unit: Unit::Millimetre,
                min: 0.0,
                max: 10_000.0,
            },
            Value::mm(10.0),
        ),
        def(
            "anchor",
            ParamType::Ref {
                kinds: vec![note()],
                optional: true,
            },
            Value::Ref(None),
        ),
    ])
    .unwrap()
}

/// The parameters of the shape kind: one of every remaining value type, and a list of points.
fn shape_params() -> ParamSchema {
    ParamSchema::new(vec![
        def("closed", ParamType::Bool, Value::Bool(false)),
        def("count", ParamType::Int { min: 0, max: 1000 }, Value::Int(1)),
        def(
            "angle",
            ParamType::Number {
                unit: Unit::Radian,
                min: -TAU,
                max: TAU,
            },
            Value::rad(0.0),
        ),
        def(
            "scale",
            ParamType::Number {
                unit: Unit::Dimensionless,
                min: 0.0,
                max: 100.0,
            },
            Value::number(1.0),
        ),
        def(
            "style",
            ParamType::Choice {
                options: vec![option("solid"), option("dashed")],
            },
            Value::Choice("solid".to_owned()),
        ),
        def("origin", ParamType::Point, Value::Point(DVec2::ZERO)),
        def(
            "parts",
            ParamType::RefList { kinds: vec![] },
            Value::RefList(vec![]),
        ),
        def(
            "source",
            ParamType::FilePath {
                save: false,
                extensions: vec![],
            },
            Value::Path("".into()),
        ),
        def("mesh", ParamType::Blob, Value::Blob(Blob::new(Vec::new()))),
        def(
            "vertices",
            ParamType::List {
                item: Box::new(ParamType::Point),
                min_len: 0,
                max_len: 64,
            },
            Value::List(vec![]),
        ),
    ])
    .unwrap()
}

/// A catalog with the section `geo` at version 1 and the kinds `geo.note` and `geo.shape`.
pub(crate) fn geo_catalog() -> Arc<Catalog> {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(Namespace::new("geo").unwrap(), 1))
        .unwrap();
    for (id, label, params) in [
        ("geo.note", "Note", note_params()),
        ("geo.shape", "Shape", shape_params()),
    ] {
        catalog
            .add_kind(KindSchema {
                id: KindId::parse(id).unwrap(),
                label: label.to_owned(),
                params,
            })
            .unwrap();
    }
    Arc::new(catalog)
}
