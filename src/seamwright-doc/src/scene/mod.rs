// SPDX-License-Identifier: GPL-3.0-only
//! The cone, cube, capsule and sphere kinds, the named-view kind, and the map between the
//! primitives' objects and `Solid`s.

use glam::DVec3;
use seamwright_geom::{Solid, SolidShape};

use crate::{
    KindId, KindSchema, Object, ParamDef, ParamGroup, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, Unit, Value,
};

mod view;

pub use view::{NamedView, view_of, view_values};

#[cfg(test)]
mod tests;

/// The id of the cone kind.
pub const KIND_CONE: &str = "scene.cone";

/// The id of the cube kind.
pub const KIND_CUBE: &str = "scene.cube";

/// The id of the capsule kind.
pub const KIND_CAPSULE: &str = "scene.capsule";

/// The id of the sphere kind.
pub const KIND_SPHERE: &str = "scene.sphere";

/// The id of the named-view kind.
pub const KIND_VIEW: &str = "scene.view";

/// The id of the property group that holds position, rotation and scale.
pub const GROUP_TRANSFORM: &str = "scene.transform";

/// The id of the property group that holds the sizes of the shape.
pub const GROUP_SHAPE: &str = "scene.shape";

/// The id of the property group that holds a primitive's locked flag.
pub const GROUP_LOCK: &str = "scene.lock";

/// The id of the one property group of the named-view kind.
pub const GROUP_CAMERA: &str = "scene.camera";

/// The smallest length of a size parameter, in millimetres.
const MIN_LENGTH_MM: f64 = 1.0;

/// The largest length of a size parameter, in millimetres.
const MAX_LENGTH_MM: f64 = 100_000.0;

/// The smallest scale ratio.
const MIN_SCALE: f64 = 0.01;

/// The largest scale ratio.
const MAX_SCALE: f64 = 100.0;

/// The ids of the four primitive kinds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::scene::SceneKinds;
///
/// let kinds = SceneKinds::new();
/// assert_eq!(kinds.capsule.to_string(), "scene.capsule");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneKinds {
    /// The id of the cone kind.
    pub cone: KindId,
    /// The id of the cube kind.
    pub cube: KindId,
    /// The id of the capsule kind.
    pub capsule: KindId,
    /// The id of the sphere kind.
    pub sphere: KindId,
}

/// The kind id with the given text, which is one of the constants of this module.
fn kind_id(text: &str) -> KindId {
    KindId::parse(text).expect("the kind id constants of this module are qualified names")
}

/// A parameter name from the fixed names of this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the scene parameter names are valid")
}

impl SceneKinds {
    /// The ids of the four kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// let kinds = seamwright_doc::scene::SceneKinds::new();
    /// assert_eq!(kinds.cone.to_string(), "scene.cone");
    /// ```
    pub fn new() -> SceneKinds {
        SceneKinds {
            cone: kind_id(KIND_CONE),
            cube: kind_id(KIND_CUBE),
            capsule: kind_id(KIND_CAPSULE),
            sphere: kind_id(KIND_SPHERE),
        }
    }

    /// The four ids in the order cone, cube, capsule, sphere.
    ///
    /// # Examples
    ///
    /// ```
    /// let kinds = seamwright_doc::scene::SceneKinds::new();
    /// assert_eq!(kinds.all()[3].to_string(), "scene.sphere");
    /// ```
    pub fn all(&self) -> [&KindId; 4] {
        [&self.cone, &self.cube, &self.capsule, &self.sphere]
    }

    /// Whether `kind` is one of the four.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::scene::SceneKinds;
    ///
    /// let kinds = SceneKinds::new();
    /// assert!(kinds.contains(&kinds.cube));
    /// ```
    pub fn contains(&self, kind: &KindId) -> bool {
        self.all().contains(&kind)
    }
}

impl Default for SceneKinds {
    /// The same ids as [`SceneKinds::new`].
    fn default() -> SceneKinds {
        SceneKinds::new()
    }
}

/// One size parameter of a shape: its name, English label and the default of a new primitive, in
/// millimetres.
type SizeDef = (&'static str, &'static str, f64);

/// What distinguishes one primitive kind from the others.
struct PrimitiveDef {
    /// The kind id text.
    id: &'static str,
    /// The English label of the kind.
    label: &'static str,
    /// The size parameters, in display order.
    sizes: &'static [SizeDef],
    /// The default position height, in millimetres, that makes a new primitive stand on the ground.
    ground_y: f64,
}

/// The four primitive kinds in the order of [`SceneKinds::all`].
const PRIMITIVES: [PrimitiveDef; 4] = [
    PrimitiveDef {
        id: KIND_CONE,
        label: "Cone",
        sizes: &[("radius", "Radius", 150.0), ("height", "Height", 300.0)],
        ground_y: 0.0,
    },
    PrimitiveDef {
        id: KIND_CUBE,
        label: "Cube",
        sizes: &[
            ("width", "Width", 200.0),
            ("height", "Height", 200.0),
            ("depth", "Depth", 200.0),
        ],
        ground_y: 0.0,
    },
    PrimitiveDef {
        id: KIND_CAPSULE,
        label: "Capsule",
        sizes: &[("radius", "Radius", 100.0), ("height", "Height", 400.0)],
        ground_y: 200.0,
    },
    PrimitiveDef {
        id: KIND_SPHERE,
        label: "Sphere",
        sizes: &[("radius", "Radius", 150.0)],
        ground_y: 150.0,
    },
];

/// The definition of the kind with the id `kind`, or [`None`] for another kind.
fn primitive_of(kind: &KindId) -> Option<&'static PrimitiveDef> {
    PRIMITIVES.iter().find(|p| kind.to_string() == p.id)
}

/// A parameter definition with a default.
fn def(name_text: &str, label: &str, ty: ParamType, default: Value) -> ParamDef {
    ParamDef {
        name: name(name_text),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default: Some(default),
    }
}

/// The property group with the id `id` and label `label` over the parameters `params`.
fn group(id: &str, label: &str, params: Vec<&str>) -> ParamGroup {
    ParamGroup {
        id: QualifiedName::parse(id).expect("the scene group ids are qualified names"),
        label: label.to_owned(),
        params: params.into_iter().map(name).collect(),
    }
}

/// The parameter table of one primitive kind.
fn schema(primitive: &PrimitiveDef) -> ParamSchema {
    let mut defs = vec![
        def(
            "position",
            "Position",
            ParamType::Point3,
            Value::Point3(DVec3::new(0.0, primitive.ground_y, 0.0)),
        ),
        def(
            "rotation",
            "Rotation",
            ParamType::Rotation,
            Value::Rotation(DVec3::ZERO),
        ),
        def(
            "scale",
            "Scale",
            ParamType::Number {
                unit: Unit::Dimensionless,
                min: MIN_SCALE,
                max: MAX_SCALE,
            },
            Value::number(1.0),
        ),
    ];
    for (param, label, default) in primitive.sizes {
        defs.push(def(
            param,
            label,
            ParamType::Number {
                unit: Unit::Millimetre,
                min: MIN_LENGTH_MM,
                max: MAX_LENGTH_MM,
            },
            Value::mm(*default),
        ));
    }
    defs.push(def("locked", "Locked", ParamType::Bool, Value::Bool(false)));
    let groups = vec![
        group(
            GROUP_TRANSFORM,
            "Transform",
            vec!["position", "rotation", "scale"],
        ),
        group(
            GROUP_SHAPE,
            "Shape",
            primitive.sizes.iter().map(|(param, _, _)| *param).collect(),
        ),
        group(GROUP_LOCK, "Lock", vec!["locked"]),
    ];
    ParamSchema::new(defs)
        .and_then(|schema| schema.with_groups(groups))
        .expect("the scene parameter tables are valid")
}

/// The schemas of the four primitive kinds, in the order of [`SceneKinds::all`], then the schema
/// of the named-view kind.
///
/// Every length is in millimetres. The capsule height is the length end to end and is meant to
/// be at least twice the radius; the geometry treats a shorter one as a sphere of the radius.
///
/// # Examples
///
/// ```
/// use seamwright_doc::scene::kind_schemas;
///
/// assert_eq!(kind_schemas().len(), 5);
/// ```
pub fn kind_schemas() -> Vec<KindSchema> {
    let mut schemas: Vec<KindSchema> = PRIMITIVES
        .iter()
        .map(|primitive| KindSchema {
            id: kind_id(primitive.id),
            label: primitive.label.to_owned(),
            params: schema(primitive),
        })
        .collect();
    schemas.push(view::schema());
    schemas
}

/// The number stored in the parameter `param` of `object`.
fn number(object: &Object, param: &str) -> Option<f64> {
    match object.value(&name(param))? {
        Value::Number { value, .. } => Some(*value),
        _ => None,
    }
}

/// The 3D value stored in the parameter `param` of `object`, whether a point or a rotation.
fn vector(object: &Object, param: &str) -> Option<DVec3> {
    match object.value(&name(param))? {
        Value::Point3(v) | Value::Rotation(v) => Some(*v),
        _ => None,
    }
}

/// The placed solid that `object` describes.
///
/// The result is [`None`] for an object of another kind, for a missing or mistyped value, and for
/// values that do not make a solid.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use seamwright_doc::{Catalog, Editor, Message, Namespace, SectionSchema};
/// use seamwright_doc::scene::{SceneKinds, default_values, kind_schemas, solid_of};
///
/// let mut catalog = Catalog::new();
/// catalog.add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1)).unwrap();
/// for kind in kind_schemas() {
///     catalog.add_kind(kind).unwrap();
/// }
/// let mut editor = Editor::new(Arc::new(catalog));
/// let kind = SceneKinds::new().sphere;
/// let id = editor
///     .edit(&Message::parse("scene.add").unwrap(), None, |tx| {
///         tx.insert(&kind, default_values(&kind).unwrap())
///     })
///     .unwrap();
/// let solid = solid_of(editor.document().object(id).unwrap()).unwrap();
/// assert_eq!(solid.bounds().min.y, 0.0);
/// ```
pub fn solid_of(object: &Object) -> Option<Solid> {
    let kind = object.kind();
    let size = |param: &str| number(object, param);
    let shape = if *kind == kind_id(KIND_CONE) {
        SolidShape::Cone {
            radius: size("radius")?,
            height: size("height")?,
        }
    } else if *kind == kind_id(KIND_CUBE) {
        SolidShape::Cuboid {
            width: size("width")?,
            height: size("height")?,
            depth: size("depth")?,
        }
    } else if *kind == kind_id(KIND_CAPSULE) {
        SolidShape::Capsule {
            radius: size("radius")?,
            height: size("height")?,
        }
    } else if *kind == kind_id(KIND_SPHERE) {
        SolidShape::Sphere {
            radius: size("radius")?,
        }
    } else {
        return None;
    };
    Solid::new(
        shape,
        vector(object, "position")?,
        vector(object, "rotation")?,
        number(object, "scale")?,
    )
    .ok()
}

/// The values of a new primitive of the kind `kind`: every parameter of its schema, standing on
/// the ground at the world origin. [`None`] for a kind outside this module.
///
/// # Examples
///
/// ```
/// use seamwright_doc::scene::{SceneKinds, default_values};
///
/// let kinds = SceneKinds::new();
/// assert_eq!(default_values(&kinds.cone).unwrap().len(), 6);
/// ```
pub fn default_values(kind: &KindId) -> Option<ParamValues> {
    let schema = schema(primitive_of(kind)?);
    Some(
        schema
            .groups()
            .iter()
            .flat_map(|group| group.params.iter())
            .filter_map(|param| {
                let default = schema.get(param)?.default.clone()?;
                Some((param.clone(), default))
            })
            .collect(),
    )
}

/// Whether `object` is a cone, cube, capsule or sphere whose `locked` value is `Value::Bool(true)`.
///
/// False for every other kind, named views included, and for a primitive without the value.
///
/// # Examples
///
/// ```
/// use seamwright_doc::{Catalog, Editor, Message, Namespace, SectionSchema};
/// use seamwright_doc::scene::{SceneKinds, default_values, is_locked, kind_schemas};
///
/// let mut catalog = Catalog::new();
/// catalog.add_section(SectionSchema::new(Namespace::new("scene").unwrap(), 1)).unwrap();
/// for kind in kind_schemas() {
///     catalog.add_kind(kind).unwrap();
/// }
/// let mut editor = Editor::new(std::sync::Arc::new(catalog));
/// let kind = SceneKinds::new().cube;
/// let id = editor
///     .edit(&Message::parse("scene.add").unwrap(), None, |tx| {
///         tx.insert(&kind, default_values(&kind).unwrap())
///     })
///     .unwrap();
/// assert!(!is_locked(editor.document().object(id).unwrap()));
/// ```
pub fn is_locked(object: &Object) -> bool {
    SceneKinds::new().contains(object.kind())
        && object.value(&name("locked")) == Some(&Value::Bool(true))
}

/// The position, rotation, scale and the sizes of the shape of `solid`, by parameter name.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_doc::{ParamName, Value};
/// use seamwright_doc::scene::placement_values;
/// use seamwright_geom::{Solid, SolidShape};
///
/// let ball = Solid::new(SolidShape::Sphere { radius: 5.0 }, DVec3::ZERO, DVec3::ZERO, 2.0).unwrap();
/// let values = placement_values(&ball);
/// assert_eq!(values[&ParamName::new("radius").unwrap()], Value::mm(5.0));
/// ```
pub fn placement_values(solid: &Solid) -> ParamValues {
    let mut values = ParamValues::from([
        (name("position"), Value::Point3(solid.position())),
        (name("rotation"), Value::Rotation(solid.rotation())),
        (name("scale"), Value::number(solid.scale())),
    ]);
    let sizes: Vec<(&str, f64)> = match solid.shape() {
        SolidShape::Cone { radius, height } | SolidShape::Capsule { radius, height } => {
            vec![("radius", radius), ("height", height)]
        }
        SolidShape::Cuboid {
            width,
            height,
            depth,
        } => vec![("width", width), ("height", height), ("depth", depth)],
        SolidShape::Sphere { radius } => vec![("radius", radius)],
    };
    values.extend(
        sizes
            .into_iter()
            .map(|(param, size)| (name(param), Value::mm(size))),
    );
    values
}
