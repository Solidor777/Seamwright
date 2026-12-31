// SPDX-License-Identifier: GPL-3.0-only
//! The cloth and pin kinds: a draped mesh and the positions that hold it, stored in the document.
//!
//! A `sim.cloth` object stores the mesh of one piece: the 2D vertices in pattern millimetres,
//! the triangles as vertex indices, the number of leading vertices that lie on the piece's outline
//! and internal contours, the draped world positions in millimetres and the start: the piece's
//! placement before it was first draped, when it is known. A `sim.pin` object
//! stores the held spot (the anchor on the piece in pattern millimetres), what the pin is pinned
//! to (a primitive, another piece or nothing for a point in space), the pinned point in the frame of
//! that target in millimetres, one strength in newtons per metre, the split (the share of the pull
//! that goes to the held piece, in percent) and the pull in newtons. Typed views read both
//! kinds, [`migrate_section`] reads the layout of an older file, and [`cloth_fits`] decides whether
//! a stored mesh still lies on its piece, which the file reader uses to drop a stale mesh.

use glam::{DVec2, DVec3};

use crate::pattern::{KIND_PIECE, PatternGeometry, Placement};
use crate::scene::SceneKinds;
use crate::{
    KindId, KindSchema, Message, Object, ObjectId, ParamDef, ParamGroup, ParamName, ParamSchema,
    ParamType, ParamValues, QualifiedName, Unit, Value,
};

#[cfg(test)]
mod tests;

/// The namespace of the simulation section and of every simulation kind.
pub const NAMESPACE: &str = "sim";

/// The version of the simulation section as stored in a file.
pub const SECTION_VERSION: u32 = 3;

/// The strength a new pin pulls with, in newtons per metre.
pub const DEFAULT_PIN_STRENGTH_N_M: f64 = 1_000.0;

/// The smallest strength a pin may store, in newtons per metre.
pub const MIN_PIN_STRENGTH_N_M: f64 = 0.0;

/// The largest strength a pin may store, in newtons per metre.
pub const MAX_PIN_STRENGTH_N_M: f64 = 100_000.0;

/// The split a new pin has: the share of the pull that goes to the held piece, in percent.
pub const DEFAULT_PIN_SPLIT_PERCENT: f64 = 50.0;

/// The largest split a pin may store, in percent.
pub const MAX_PIN_SPLIT_PERCENT: f64 = 100.0;

/// The id of the cloth kind.
pub const KIND_CLOTH: &str = "sim.cloth";

/// The id of the pin kind.
pub const KIND_PIN: &str = "sim.pin";

/// The most items a list of a cloth object may hold.
pub const MAX_MESH_ITEMS: usize = 1_000_000;

/// How far a stored boundary vertex may lie from its piece's contours, and a contour vertex from the
/// stored boundary, for the mesh to fit the piece, in millimetres.
pub const FIT_TOLERANCE_MM: f64 = 0.01;

/// The ids of the two simulation kinds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::cloth::ClothKinds;
///
/// assert_eq!(ClothKinds::new().pin.to_string(), "sim.pin");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClothKinds {
    /// The id of the cloth kind.
    pub cloth: KindId,
    /// The id of the pin kind.
    pub pin: KindId,
}

/// The kind id with the given text, which is one of the constants of this module.
fn kind_id(text: &str) -> KindId {
    KindId::parse(text).expect("the kind id constants of this module are qualified names")
}

/// The parameter name with the given text, which is fixed in this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the cloth parameter names are valid")
}

impl ClothKinds {
    /// The ids of the two kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::cloth::ClothKinds::new().cloth.to_string(), "sim.cloth");
    /// ```
    pub fn new() -> ClothKinds {
        ClothKinds {
            cloth: kind_id(KIND_CLOTH),
            pin: kind_id(KIND_PIN),
        }
    }
}

impl Default for ClothKinds {
    /// The same ids as [`ClothKinds::new`].
    fn default() -> ClothKinds {
        ClothKinds::new()
    }
}

/// A parameter definition with the label `label` and the default `default`.
fn def(param: &str, label: &str, ty: ParamType, default: Option<Value>) -> ParamDef {
    ParamDef {
        name: name(param),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default,
    }
}

/// A required reference to a piece.
fn piece_ref() -> ParamType {
    ParamType::Ref {
        kinds: vec![kind_id(KIND_PIECE)],
        optional: false,
    }
}

/// An optional reference to a primitive or a piece: what a pin is pinned to.
fn pin_target() -> ParamType {
    let mut kinds: Vec<KindId> = SceneKinds::new().all().into_iter().cloned().collect();
    kinds.push(kind_id(KIND_PIECE));
    ParamType::Ref {
        kinds,
        optional: true,
    }
}

/// A list of `item` values with up to [`MAX_MESH_ITEMS`] items.
fn list(item: ParamType) -> ParamType {
    ParamType::List {
        item: Box::new(item),
        min_len: 0,
        max_len: MAX_MESH_ITEMS,
    }
}

/// A list that holds one `item` value or none.
fn at_most_one(item: ParamType) -> ParamType {
    ParamType::List {
        item: Box::new(item),
        min_len: 0,
        max_len: 1,
    }
}

/// The one property group of a kind.
fn group(id: &str, label: &str, params: &[&str]) -> ParamGroup {
    ParamGroup {
        id: QualifiedName::parse(id).expect("the cloth group ids are qualified names"),
        label: label.to_owned(),
        params: params.iter().map(|param| name(param)).collect(),
    }
}

/// A parameter table from its definitions and its one group, which are fixed in this module.
fn schema(defs: Vec<ParamDef>, group: ParamGroup) -> ParamSchema {
    ParamSchema::new(defs)
        .and_then(|schema| schema.with_groups(vec![group]))
        .expect("the cloth parameter tables are valid")
}

/// Marks `param` of `schema` as applying only while `reference` refers to a piece.
fn applies_to_piece(schema: ParamSchema, param: &str, reference: &str) -> ParamSchema {
    schema
        .with_applies_to(name(param), name(reference), vec![kind_id(KIND_PIECE)])
        .expect("the cloth parameter tables are valid")
}

/// The type of a pin strength: newtons per metre from [`MIN_PIN_STRENGTH_N_M`] to
/// [`MAX_PIN_STRENGTH_N_M`].
fn strength_type() -> ParamType {
    ParamType::Number {
        unit: Unit::NewtonPerMetre,
        min: MIN_PIN_STRENGTH_N_M,
        max: MAX_PIN_STRENGTH_N_M,
    }
}

/// A strength of `value` newtons per metre as a stored number.
fn strength_value(value: f64) -> Value {
    Value::Number {
        value,
        unit: Unit::NewtonPerMetre,
    }
}

/// A pull of `value` newtons as a stored number.
fn pull_value(value: f64) -> Value {
    Value::Number {
        value,
        unit: Unit::Newton,
    }
}

/// The schemas of the cloth kind and the pin kind, in that order.
///
/// The cloth lists hold at most [`MAX_MESH_ITEMS`] items; a reference to a piece has no default.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_doc::cloth::kind_schemas().len(), 2);
/// ```
pub fn kind_schemas() -> Vec<KindSchema> {
    let empty = || Some(Value::List(Vec::new()));
    let cloth = schema(
        vec![
            def("piece", "Piece", piece_ref(), None),
            def("vertices", "Vertices", list(ParamType::Point), empty()),
            def(
                "triangles",
                "Triangles",
                list(ParamType::Int {
                    min: 0,
                    max: i64::from(u32::MAX),
                }),
                empty(),
            ),
            def(
                "boundary",
                "Boundary vertices",
                ParamType::Int {
                    min: 0,
                    max: i64::from(u32::MAX),
                },
                Some(Value::Int(0)),
            ),
            def("positions", "Positions", list(ParamType::Point3), empty()),
            // The start is a list so that a cloth with no known start holds no value.
            def(
                "start_position",
                "Start position",
                at_most_one(ParamType::Point3),
                empty(),
            ),
            def(
                "start_rotation",
                "Start rotation",
                at_most_one(ParamType::Rotation),
                empty(),
            ),
        ],
        group(
            KIND_CLOTH,
            "Cloth",
            &[
                "piece",
                "vertices",
                "triangles",
                "boundary",
                "positions",
                "start_position",
                "start_rotation",
            ],
        ),
    );
    let pin = applies_to_piece(
        schema(
            vec![
                def("piece", "Piece", piece_ref(), None),
                def(
                    "anchor",
                    "Anchor",
                    ParamType::Point,
                    Some(Value::Point(DVec2::ZERO)),
                ),
                def("to", "Pinned to", pin_target(), Some(Value::Ref(None))),
                def(
                    "at",
                    "Pinned at",
                    ParamType::Point3,
                    Some(Value::Point3(DVec3::ZERO)),
                ),
                def(
                    "strength",
                    "Strength",
                    strength_type(),
                    Some(strength_value(DEFAULT_PIN_STRENGTH_N_M)),
                ),
                ParamDef {
                    tip: "Share of the pull that goes to the held piece.".to_owned(),
                    ..def(
                        "split",
                        "Split (%)",
                        ParamType::Number {
                            unit: Unit::Dimensionless,
                            min: 0.0,
                            max: MAX_PIN_SPLIT_PERCENT,
                        },
                        Some(Value::number(DEFAULT_PIN_SPLIT_PERCENT)),
                    )
                },
                // Any type keeps the pull out of the property panel, which lists editable types only.
                def("pull", "Pull", ParamType::Any, Some(pull_value(0.0))),
            ],
            group(
                KIND_PIN,
                "Pin",
                &["piece", "anchor", "to", "at", "strength", "split", "pull"],
            ),
        ),
        "split",
        "to",
    );
    vec![
        KindSchema {
            id: kind_id(KIND_CLOTH),
            label: "Cloth".to_owned(),
            params: cloth,
        },
        KindSchema {
            id: kind_id(KIND_PIN),
            label: "Pin".to_owned(),
            params: pin,
        },
    ]
}

/// Why an object does not read as a cloth or a pin.
///
/// # Examples
///
/// ```
/// use seamwright_doc::cloth::ClothError;
///
/// assert_ne!(ClothError::WrongKind, ClothError::Inconsistent);
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ClothError {
    /// The object has another kind.
    #[error("the object is not of the expected simulation kind")]
    WrongKind,
    /// A parameter is missing or holds a value of the wrong type or range.
    #[error("parameter `{param}` holds no usable value")]
    BadValue {
        /// The parameter name.
        param: &'static str,
    },
    /// The lists of a cloth do not describe one mesh.
    #[error("the cloth lists do not describe one mesh")]
    Inconsistent,
}

/// The value of the parameter `param` of `object`, or the bad-value error.
fn value<'a>(object: &'a Object, param: &'static str) -> Result<&'a Value, ClothError> {
    object
        .value(&name(param))
        .ok_or(ClothError::BadValue { param })
}

/// Checks that `object` has the kind `kind`.
fn check_kind(object: &Object, kind: &str) -> Result<(), ClothError> {
    if object.kind().to_string() == kind {
        Ok(())
    } else {
        Err(ClothError::WrongKind)
    }
}

/// The reference parameter `piece`, which must be set.
fn piece_of(object: &Object) -> Result<ObjectId, ClothError> {
    match value(object, "piece")? {
        Value::Ref(Some(id)) => Ok(*id),
        _ => Err(ClothError::BadValue { param: "piece" }),
    }
}

/// The items of the list parameter `param`, each read by `item`.
fn items<T>(
    object: &Object,
    param: &'static str,
    item: impl Fn(&Value) -> Option<T>,
) -> Result<Vec<T>, ClothError> {
    match value(object, param)? {
        Value::List(values) => values
            .iter()
            .map(|v| item(v).ok_or(ClothError::BadValue { param }))
            .collect(),
        _ => Err(ClothError::BadValue { param }),
    }
}

/// The mesh of one piece, its draped positions and the placement it was draped from.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::cloth::ClothView;
/// use seamwright_doc::pattern::Placement;
///
/// let cloth = ClothView {
///     piece: ObjectId::from_raw(1).unwrap(),
///     vertices: vec![DVec2::ZERO, DVec2::X, DVec2::Y],
///     triangles: vec![[0, 1, 2]],
///     boundary: 3,
///     positions: vec![DVec3::ZERO, DVec3::X, DVec3::Y],
///     start: Some(Placement::default()),
/// };
/// assert_eq!(cloth.values().len(), 7);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ClothView {
    /// The piece the mesh covers.
    pub piece: ObjectId,
    /// The mesh vertices in the piece's pattern plane, millimetres. The first `boundary` lie on the
    /// piece's outline and internal contours.
    pub vertices: Vec<DVec2>,
    /// The triangles as indices into `vertices`.
    pub triangles: Vec<[u32; 3]>,
    /// The number of leading vertices that lie on the outline and internal contours.
    pub boundary: usize,
    /// The world position of each vertex, millimetres.
    pub positions: Vec<DVec3>,
    /// The placement the piece had before it was first draped, in the world of now; `None` when
    /// the file that stored the cloth holds none.
    pub start: Option<Placement>,
}

impl ClothView {
    /// Reads a cloth object.
    ///
    /// # Errors
    ///
    /// [`ClothError::WrongKind`] for another kind, [`ClothError::BadValue`] for a missing or mistyped
    /// value, and [`ClothError::Inconsistent`] when the triangle list is not a multiple of three, an index
    /// is not below the vertex count, the position count differs from the vertex count, or
    /// `boundary` exceeds the vertex count.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # use seamwright_doc::{cloth, pattern};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(pattern::NAMESPACE).unwrap(), pattern::SECTION_VERSION)).unwrap();
    /// # for kind in pattern::kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # catalog.add_section(SectionSchema::new(Namespace::new(cloth::NAMESPACE).unwrap(), cloth::SECTION_VERSION)).unwrap();
    /// # for kind in cloth::kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let label = Message::parse("sim.edit").unwrap();
    /// # let kinds = pattern::PatternKinds::new();
    /// let mut editor = Editor::new(Arc::new(catalog));
    /// let id = editor
    ///     .edit(&label, None, |tx| {
    ///         let contour = tx.insert(&kinds.contour, ParamValues::new())?;
    ///         let outline = ParamValues::from([(ParamName::new("outline").unwrap(), Value::Ref(Some(contour)))]);
    ///         let piece = tx.insert(&kinds.piece, outline)?;
    ///         let piece = ParamValues::from([(ParamName::new("piece").unwrap(), Value::Ref(Some(piece)))]);
    ///         tx.insert(&cloth::ClothKinds::new().cloth, piece)
    ///     })
    ///     .unwrap();
    /// let view = cloth::ClothView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert!(view.vertices.is_empty() && view.boundary == 0);
    /// ```
    pub fn read(object: &Object) -> Result<ClothView, ClothError> {
        check_kind(object, KIND_CLOTH)?;
        let piece = piece_of(object)?;
        let vertices = items(object, "vertices", |v| match v {
            Value::Point(point) => Some(*point),
            _ => None,
        })?;
        let indices = items(object, "triangles", |v| match v {
            Value::Int(index) => u32::try_from(*index).ok(),
            _ => None,
        })?;
        let boundary = match value(object, "boundary")? {
            Value::Int(count) => {
                usize::try_from(*count).map_err(|_| ClothError::BadValue { param: "boundary" })?
            }
            _ => return Err(ClothError::BadValue { param: "boundary" }),
        };
        let positions = items(object, "positions", |v| match v {
            Value::Point3(point) => Some(*point),
            _ => None,
        })?;
        let count = vertices.len();
        let (triangles, rest) = indices.as_chunks::<3>();
        let consistent = rest.is_empty()
            && triangles.iter().flatten().all(|&i| (i as usize) < count)
            && positions.len() == count
            && boundary <= count;
        if !consistent {
            return Err(ClothError::Inconsistent);
        }
        let start_position = items(object, "start_position", |v| match v {
            Value::Point3(point) => Some(*point),
            _ => None,
        })?;
        let start_rotation = items(object, "start_rotation", |v| match v {
            Value::Rotation(angles) => Some(*angles),
            _ => None,
        })?;
        let start = start_position
            .first()
            .zip(start_rotation.first())
            .map(|(&position, &rotation)| Placement::new(position, rotation));
        Ok(ClothView {
            piece,
            vertices,
            triangles: triangles.to_vec(),
            boundary,
            positions,
            start,
        })
    }

    /// The parameter values that store this cloth, for inserting or replacing the object.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::ObjectId;
    /// use seamwright_doc::cloth::ClothView;
    ///
    /// let cloth = ClothView {
    ///     piece: ObjectId::from_raw(1).unwrap(),
    ///     vertices: vec![],
    ///     triangles: vec![],
    ///     boundary: 0,
    ///     positions: vec![],
    ///     start: None,
    /// };
    /// assert_eq!(cloth.values().len(), 7);
    /// ```
    pub fn values(&self) -> ParamValues {
        let indices = self.triangles.iter().flatten();
        ParamValues::from([
            (name("piece"), Value::Ref(Some(self.piece))),
            (
                name("vertices"),
                Value::List(self.vertices.iter().map(|v| Value::Point(*v)).collect()),
            ),
            (
                name("triangles"),
                Value::List(indices.map(|&i| Value::Int(i64::from(i))).collect()),
            ),
            (
                name("boundary"),
                Value::Int(i64::try_from(self.boundary).unwrap_or(i64::MAX)),
            ),
            (
                name("positions"),
                Value::List(self.positions.iter().map(|v| Value::Point3(*v)).collect()),
            ),
            (
                name("start_position"),
                Value::List(
                    self.start
                        .iter()
                        .map(|p| Value::Point3(p.position))
                        .collect(),
                ),
            ),
            (
                name("start_rotation"),
                Value::List(
                    self.start
                        .iter()
                        .map(|p| Value::Rotation(p.rotation))
                        .collect(),
                ),
            ),
        ])
    }
}

/// A point of a piece pulled toward a place: a primitive, another piece or a point in space.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::cloth::{DEFAULT_PIN_SPLIT_PERCENT, DEFAULT_PIN_STRENGTH_N_M, PinView};
///
/// let pin = PinView {
///     piece: ObjectId::from_raw(1).unwrap(),
///     anchor: DVec2::ZERO,
///     to: None,
///     at: DVec3::Z,
///     strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
///     split_percent: DEFAULT_PIN_SPLIT_PERCENT,
///     pull_n: 0.0,
/// };
/// assert_eq!(pin.at.z, 1.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinView {
    /// The piece the pin holds.
    pub piece: ObjectId,
    /// The held spot in the piece's pattern plane, millimetres.
    pub anchor: DVec2,
    /// The primitive or piece the pin is pinned to; `None` pins to a point in space.
    pub to: Option<ObjectId>,
    /// The pinned point in millimetres, in the frame of the target: the world for no target, the
    /// primitive's own frame for a primitive, the target piece's pattern plane (z is 0) for a piece.
    pub at: DVec3,
    /// The one strength of the pin, in newtons per metre.
    pub strength_n_m: f64,
    /// The share of the pull that goes to the held piece, in percent. It applies to a pin pinned
    /// to a piece.
    pub split_percent: f64,
    /// The pull stored with the pin, in newtons.
    pub pull_n: f64,
}

impl PinView {
    /// Reads a pin object.
    ///
    /// # Errors
    ///
    /// [`ClothError::WrongKind`] for another kind and [`ClothError::BadValue`] for a missing
    /// or mistyped value.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::*;
    /// # use seamwright_doc::{cloth, pattern};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(pattern::NAMESPACE).unwrap(), pattern::SECTION_VERSION)).unwrap();
    /// # for kind in pattern::kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # catalog.add_section(SectionSchema::new(Namespace::new(cloth::NAMESPACE).unwrap(), cloth::SECTION_VERSION)).unwrap();
    /// # for kind in cloth::kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let label = Message::parse("sim.edit").unwrap();
    /// # let kinds = pattern::PatternKinds::new();
    /// let mut editor = Editor::new(Arc::new(catalog));
    /// let id = editor
    ///     .edit(&label, None, |tx| {
    ///         let contour = tx.insert(&kinds.contour, ParamValues::new())?;
    ///         let outline = ParamValues::from([(ParamName::new("outline").unwrap(), Value::Ref(Some(contour)))]);
    ///         let piece = tx.insert(&kinds.piece, outline)?;
    ///         let piece = ParamValues::from([(ParamName::new("piece").unwrap(), Value::Ref(Some(piece)))]);
    ///         tx.insert(&cloth::ClothKinds::new().pin, piece)
    ///     })
    ///     .unwrap();
    /// let view = cloth::PinView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert_eq!(view.at, glam::DVec3::ZERO);
    /// assert_eq!(view.to, None);
    /// assert_eq!(view.strength_n_m, cloth::DEFAULT_PIN_STRENGTH_N_M);
    /// assert_eq!(view.split_percent, cloth::DEFAULT_PIN_SPLIT_PERCENT);
    /// assert_eq!(view.pull_n, 0.0);
    /// ```
    pub fn read(object: &Object) -> Result<PinView, ClothError> {
        check_kind(object, KIND_PIN)?;
        let piece = piece_of(object)?;
        let anchor = match value(object, "anchor")? {
            Value::Point(point) => *point,
            _ => return Err(ClothError::BadValue { param: "anchor" }),
        };
        let to = match value(object, "to")? {
            Value::Ref(target) => *target,
            _ => return Err(ClothError::BadValue { param: "to" }),
        };
        let at = match value(object, "at")? {
            Value::Point3(point) => *point,
            _ => return Err(ClothError::BadValue { param: "at" }),
        };
        let number_in = |param: &'static str, expected: Unit| match value(object, param)? {
            Value::Number { value, unit } if *unit == expected => Ok(*value),
            _ => Err(ClothError::BadValue { param }),
        };
        let strength_n_m = number_in("strength", Unit::NewtonPerMetre)?;
        let split_percent = number_in("split", Unit::Dimensionless)?;
        let pull_n = number_in("pull", Unit::Newton)?;
        Ok(PinView {
            piece,
            anchor,
            to,
            at,
            strength_n_m,
            split_percent,
            pull_n,
        })
    }

    /// The parameter values that store this pin, for inserting or replacing the object.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, DVec3};
    /// use seamwright_doc::ObjectId;
    /// use seamwright_doc::cloth::{DEFAULT_PIN_SPLIT_PERCENT, DEFAULT_PIN_STRENGTH_N_M, PinView};
    ///
    /// let pin = PinView {
    ///     piece: ObjectId::from_raw(1).unwrap(),
    ///     anchor: DVec2::ZERO,
    ///     to: None,
    ///     at: DVec3::Z,
    ///     strength_n_m: DEFAULT_PIN_STRENGTH_N_M,
    ///     split_percent: DEFAULT_PIN_SPLIT_PERCENT,
    ///     pull_n: 0.0,
    /// };
    /// assert_eq!(pin.values().len(), 7);
    /// ```
    pub fn values(&self) -> ParamValues {
        ParamValues::from([
            (name("piece"), Value::Ref(Some(self.piece))),
            (name("anchor"), Value::Point(self.anchor)),
            (name("to"), Value::Ref(self.to)),
            (name("at"), Value::Point3(self.at)),
            (name("strength"), strength_value(self.strength_n_m)),
            (name("split"), Value::number(self.split_percent)),
            (name("pull"), pull_value(self.pull_n)),
        ])
    }
}

/// Brings the stored simulation section of an older file up to the current layout.
///
/// A section of version 1 stores a pin's pinned point as `held`, and a section of version 2 stores a
/// second strength, `target_strength`. In the values of every stored `sim.pin` object this renames
/// `held` to `at`, removes `target_strength` and leaves the rest of the entry unchanged. A member the
/// stored pin lacks takes its default: a version-1 pin reads as a space pin at the default strength,
/// and every older pin has the default split and no pull.
///
/// # Errors
///
/// None: a section that does not have this layout is left as stored for the reader to refuse.
///
/// # Examples
///
/// ```
/// use seamwright_doc::cloth::migrate_section;
///
/// let old = serde_json::json!({"objects": [
///     {"id": 1, "kind": "sim.pin", "values": {"held": {"point3_mm": [1.0, 2.0, 3.0]}}}
/// ]});
/// let new = migrate_section(1, old).unwrap();
/// assert_eq!(new["objects"][0]["values"]["at"], serde_json::json!({"point3_mm": [1.0, 2.0, 3.0]}));
/// ```
pub fn migrate_section(
    _stored_version: u32,
    mut json: serde_json::Value,
) -> Result<serde_json::Value, Message> {
    for object in json
        .get_mut("objects")
        .and_then(serde_json::Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if object.get("kind") != Some(&serde_json::Value::from(KIND_PIN)) {
            continue;
        }
        let Some(values) = object
            .get_mut("values")
            .and_then(serde_json::Value::as_object_mut)
        else {
            continue;
        };
        values.remove("target_strength");
        if let Some(held) = values.remove("held") {
            values.insert("at".to_owned(), held);
        }
    }
    Ok(json)
}

/// Whether the mesh `cloth` still lies on its piece in `geometry`.
///
/// True when the geometry keeps the piece, each of the first `boundary` vertices lies within
/// [`FIT_TOLERANCE_MM`] of the outline or of a kept internal contour, and each vertex point of those
/// contours lies within [`FIT_TOLERANCE_MM`] of one of those boundary vertices. The second test catches
/// a piece that gained a point the mesh does not sample.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::{Document, ObjectId};
/// use seamwright_doc::cloth::{ClothView, cloth_fits};
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let cloth = ClothView {
///     piece: ObjectId::from_raw(1).unwrap(),
///     vertices: vec![DVec2::ZERO],
///     triangles: vec![],
///     boundary: 1,
///     positions: vec![DVec3::ZERO],
///     start: None,
/// };
/// assert!(!cloth_fits(&PatternGeometry::build(&Document::new()), &cloth));
/// ```
pub fn cloth_fits(geometry: &PatternGeometry, cloth: &ClothView) -> bool {
    let Some(piece) = geometry.piece(cloth.piece) else {
        return false;
    };
    let contours: Vec<_> = std::iter::once(&piece.outline)
        .chain(&piece.internals)
        .collect();
    let boundary = &cloth.vertices[..cloth.boundary.min(cloth.vertices.len())];
    let on_contour = |vertex: &DVec2| {
        contours
            .iter()
            .any(|contour| contour.path.closest(*vertex).distance <= FIT_TOLERANCE_MM)
    };
    if !boundary.iter().all(on_contour) {
        return false;
    }
    contours
        .iter()
        .flat_map(|contour| contour.vertices())
        .filter_map(|id| geometry.point(id))
        .all(|point| {
            boundary
                .iter()
                .any(|vertex| vertex.distance(point) <= FIT_TOLERANCE_MM)
        })
}
