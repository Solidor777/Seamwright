// SPDX-License-Identifier: GPL-3.0-only
//! The named-view kind: a saved camera and its pose, kept in the document.
//!
//! A named view is not drawn and is not listed with the primitives. It stores the camera it was
//! saved from (`camera`) and that camera's pose: `eye`, `target`, `up` and `pivot` in millimetres,
//! and the projection's own value, `fov` in radians for a perspective camera or `height` in
//! millimetres for an orthographic one. The parameter of the other projection keeps its default.

use std::f64::consts::FRAC_PI_4;

use super::{GROUP_CAMERA, KIND_VIEW, def, group, kind_id, name, number, vector};
use crate::view::{CameraPose, Projection, ViewCamera};
use crate::{ChoiceOption, KindSchema, Object, ParamName, ParamSchema, ParamType, Unit, Value};

/// The longest name of a named view, in characters.
const MAX_NAME_CHARS: usize = 200;

/// The smallest orthographic height of a named view, in millimetres.
const MIN_HEIGHT_MM: f64 = 1.0;

/// The largest orthographic height of a named view, in millimetres.
const MAX_HEIGHT_MM: f64 = 1_000_000.0;

/// The orthographic height a perspective view keeps, in millimetres.
const DEFAULT_HEIGHT_MM: f64 = 2000.0;

/// The smallest vertical field of view of a named view, in degrees.
const MIN_FOV_DEGREES: f64 = 1.0;

/// The largest vertical field of view of a named view, in degrees.
const MAX_FOV_DEGREES: f64 = 179.0;

/// The id of the perspective projection option.
const PERSPECTIVE: &str = "perspective";

/// The id of the orthographic projection option.
const ORTHOGRAPHIC: &str = "orthographic";

/// A saved camera: its name, which of the seven cameras it was saved from and that camera's pose.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::scene::NamedView;
/// use seamwright_doc::view::{CameraPose, Projection, ViewCamera};
///
/// let pose = CameraPose {
///     eye: DVec3::new(0.0, 5000.0, 0.0),
///     target: DVec3::ZERO,
///     up: DVec3::NEG_Z,
///     pivot: DVec3::ZERO,
///     projection: Projection::Orthographic { height: 3000.0 },
/// };
/// let view = NamedView { name: "Plan".to_owned(), camera: ViewCamera::Top, pose };
/// assert_eq!(view.camera, ViewCamera::Top);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct NamedView {
    /// The name the user gave the view.
    pub name: String,
    /// The camera the view was saved from, which applying the view makes active.
    pub camera: ViewCamera,
    /// The pose of that camera, in millimetres and radians.
    pub pose: CameraPose,
}

/// A choice option whose id and English label are given.
fn option(id: &str, label: &str) -> ChoiceOption {
    ChoiceOption {
        id: id.to_owned(),
        label: label.to_owned(),
        tip: String::new(),
    }
}

/// The schema of the named-view kind.
pub(super) fn schema() -> KindSchema {
    let start = CameraPose::free_default();
    let cameras = ViewCamera::ALL
        .into_iter()
        .map(|camera| {
            let id = camera.id();
            let label = id[..1].to_uppercase() + &id[1..];
            option(id, &label)
        })
        .collect();
    let length = |min: f64, max: f64| ParamType::Number {
        unit: Unit::Millimetre,
        min,
        max,
    };
    let defs = vec![
        def(
            "name",
            "Name",
            ParamType::Text {
                multiline: false,
                max_chars: MAX_NAME_CHARS,
            },
            Value::Text("View".to_owned()),
        ),
        def(
            "camera",
            "Camera",
            ParamType::Choice { options: cameras },
            Value::Choice(ViewCamera::Free.id().to_owned()),
        ),
        def("eye", "Eye", ParamType::Point3, Value::Point3(start.eye)),
        def(
            "target",
            "Target",
            ParamType::Point3,
            Value::Point3(start.target),
        ),
        def("up", "Up", ParamType::Point3, Value::Point3(start.up)),
        def(
            "pivot",
            "Pivot",
            ParamType::Point3,
            Value::Point3(start.pivot),
        ),
        def(
            "projection",
            "Projection",
            ParamType::Choice {
                options: vec![
                    option(PERSPECTIVE, "Perspective"),
                    option(ORTHOGRAPHIC, "Orthographic"),
                ],
            },
            Value::Choice(PERSPECTIVE.to_owned()),
        ),
        def(
            "height",
            "Height",
            length(MIN_HEIGHT_MM, MAX_HEIGHT_MM),
            Value::mm(DEFAULT_HEIGHT_MM),
        ),
        def(
            "fov",
            "Field of view",
            ParamType::Number {
                unit: Unit::Radian,
                min: MIN_FOV_DEGREES.to_radians(),
                max: MAX_FOV_DEGREES.to_radians(),
            },
            Value::rad(FRAC_PI_4),
        ),
    ];
    let groups = vec![group(
        GROUP_CAMERA,
        "Camera",
        vec![
            "name",
            "camera",
            "eye",
            "target",
            "up",
            "pivot",
            "projection",
            "height",
            "fov",
        ],
    )];
    let params = ParamSchema::new(defs)
        .and_then(|schema| schema.with_groups(groups))
        .expect("the named-view parameter table is valid");
    KindSchema {
        id: kind_id(KIND_VIEW),
        label: "View".to_owned(),
        params,
    }
}

/// The text stored in the parameter `param` of `object`.
fn text(object: &Object, param: &str) -> Option<String> {
    match object.value(&name(param))? {
        Value::Text(text) => Some(text.clone()),
        _ => None,
    }
}

/// The option id stored in the choice parameter `param` of `object`.
fn choice<'a>(object: &'a Object, param: &str) -> Option<&'a str> {
    match object.value(&name(param))? {
        Value::Choice(id) => Some(id),
        _ => None,
    }
}

/// The named view that `object` stores.
///
/// The result is [`None`] for an object of another kind, for a missing or mistyped value, for a
/// pose that [`CameraPose::check`] refuses and for a side camera in perspective.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use seamwright_doc::{Catalog, Editor, Message, Namespace, SectionSchema};
/// use seamwright_doc::scene::{KIND_VIEW, NamedView, kind_schemas, view_of, view_values};
/// use seamwright_doc::view::{CameraPose, ViewCamera};
/// use seamwright_doc::KindId;
///
/// let mut catalog = Catalog::new();
/// catalog.add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1)).unwrap();
/// for kind in kind_schemas() {
///     catalog.add_kind(kind).unwrap();
/// }
/// let mut editor = Editor::new(Arc::new(catalog));
/// let saved = NamedView {
///     name: "Start".to_owned(),
///     camera: ViewCamera::Free,
///     pose: CameraPose::free_default(),
/// };
/// let kind = KindId::parse(KIND_VIEW).unwrap();
/// let id = editor
///     .edit(&Message::parse("scene.save_view").unwrap(), None, |tx| {
///         tx.insert(&kind, view_values(&saved).into_iter().collect())
///     })
///     .unwrap();
/// assert_eq!(view_of(editor.document().object(id).unwrap()), Some(saved));
/// ```
pub fn view_of(object: &Object) -> Option<NamedView> {
    if *object.kind() != kind_id(KIND_VIEW) {
        return None;
    }
    let camera = ViewCamera::from_id(choice(object, "camera")?)?;
    let projection = match choice(object, "projection")? {
        PERSPECTIVE => Projection::Perspective {
            fov_y: number(object, "fov")?,
        },
        ORTHOGRAPHIC => Projection::Orthographic {
            height: number(object, "height")?,
        },
        _ => return None,
    };
    if camera.is_side() && matches!(projection, Projection::Perspective { .. }) {
        return None;
    }
    let pose = CameraPose {
        eye: vector(object, "eye")?,
        target: vector(object, "target")?,
        up: vector(object, "up")?,
        pivot: vector(object, "pivot")?,
        projection,
    };
    pose.check().ok()?;
    Some(NamedView {
        name: text(object, "name")?,
        camera,
        pose,
    })
}

/// The values of every parameter of the named-view kind for `view`.
///
/// The projection's own value is written and the other one keeps its default.
///
/// # Examples
///
/// ```
/// use seamwright_doc::scene::{NamedView, view_values};
/// use seamwright_doc::view::{CameraPose, ViewCamera};
///
/// let view = NamedView {
///     name: "Start".to_owned(),
///     camera: ViewCamera::Free,
///     pose: CameraPose::free_default(),
/// };
/// assert_eq!(view_values(&view).len(), 9);
/// ```
pub fn view_values(view: &NamedView) -> Vec<(ParamName, Value)> {
    let (projection, height, fov) = match view.pose.projection {
        Projection::Perspective { fov_y } => (PERSPECTIVE, DEFAULT_HEIGHT_MM, fov_y),
        Projection::Orthographic { height } => (ORTHOGRAPHIC, height, FRAC_PI_4),
    };
    vec![
        (name("name"), Value::Text(view.name.clone())),
        (name("camera"), Value::Choice(view.camera.id().to_owned())),
        (name("eye"), Value::Point3(view.pose.eye)),
        (name("target"), Value::Point3(view.pose.target)),
        (name("up"), Value::Point3(view.pose.up)),
        (name("pivot"), Value::Point3(view.pose.pivot)),
        (name("projection"), Value::Choice(projection.to_owned())),
        (name("height"), Value::mm(height)),
        (name("fov"), Value::rad(fov)),
    ]
}
