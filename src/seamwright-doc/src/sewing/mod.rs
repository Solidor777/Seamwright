// SPDX-License-Identifier: GPL-3.0-only
//! The seam kind: two sides of contours that are sewn together.
//!
//! A `sewing.seam` object stores two sides, `a` and `b`. Each is a contour, the segments the walk
//! starts and ends on with the share of each segment's length there, and the direction of the
//! walk. The object also stores whether it is locked. [`SeamView`] reads and writes them.

use crate::pattern::{
    ContourPlace, KIND_CONTOUR, KIND_SEGMENT, PatternGeometry, SeamSide, SideGeom,
};
use crate::{
    KindId, KindSchema, Message, Object, ObjectId, ParamDef, ParamGroup, ParamName, ParamSchema,
    ParamType, ParamValues, QualifiedName, Unit, Value,
};

#[cfg(test)]
mod tests;

/// The namespace of the sewing section and of the seam kind.
pub const NAMESPACE: &str = "sewing";

/// The version of the sewing section as stored in a file.
pub const SECTION_VERSION: u32 = 2;

/// The kind id of a seam.
pub const KIND_SEAM: &str = "sewing.seam";

/// The parameter names of side 0 and of side 1, each in the order contour, from, to, the share at
/// from, the share at to and forward.
const SIDE_PARAMS: [[&str; 6]; 2] = [
    [
        "contour_a",
        "from_a",
        "to_a",
        "from_at_a",
        "to_at_a",
        "forward_a",
    ],
    [
        "contour_b",
        "from_b",
        "to_b",
        "from_at_b",
        "to_at_b",
        "forward_b",
    ],
];

/// The ids of the sewing kinds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::sewing::SewingKinds;
///
/// assert_eq!(SewingKinds::new().seam.to_string(), "sewing.seam");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SewingKinds {
    /// The id of the seam kind.
    pub seam: KindId,
}

/// The kind id with the given text, which is fixed in the crate.
fn kind_id(text: &str) -> KindId {
    KindId::parse(text).expect("the kind id constants are qualified names")
}

/// The parameter name with the given text, which is fixed in this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the seam parameter names are valid")
}

impl SewingKinds {
    /// The ids of the kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::sewing::SewingKinds::new().seam.to_string(), "sewing.seam");
    /// ```
    pub fn new() -> SewingKinds {
        SewingKinds {
            seam: kind_id(KIND_SEAM),
        }
    }
}

impl Default for SewingKinds {
    /// The same ids as [`SewingKinds::new`].
    fn default() -> SewingKinds {
        SewingKinds::new()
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

/// A required reference to an object of the kind `kind`.
fn required(kind: &str) -> ParamType {
    ParamType::Ref {
        kinds: vec![kind_id(kind)],
        optional: false,
    }
}

/// A property group with the parameters `params`.
fn group(id: &str, label: &str, params: Vec<ParamName>) -> ParamGroup {
    ParamGroup {
        id: QualifiedName::parse(id).expect("the seam group ids are qualified names"),
        label: label.to_owned(),
        params,
    }
}

/// The schema of the seam kind.
///
/// The shares and the directions have the any-type, which the property panel does not list;
/// [`SeamView::read`] checks them.
///
/// # Examples
///
/// ```
/// assert_eq!(seamwright_doc::sewing::kind_schemas().len(), 1);
/// ```
pub fn kind_schemas() -> Vec<KindSchema> {
    let mut defs = Vec::new();
    for (side, [contour, from, to, from_at, to_at, forward]) in
        ["A", "B"].into_iter().zip(SIDE_PARAMS)
    {
        let label = |text: &str| format!("{text} {side}");
        defs.extend([
            def(contour, &label("Contour"), required(KIND_CONTOUR), None),
            def(from, &label("From segment"), required(KIND_SEGMENT), None),
            def(to, &label("To segment"), required(KIND_SEGMENT), None),
            def(from_at, &label("From share"), ParamType::Any, None),
            def(to_at, &label("To share"), ParamType::Any, None),
            def(forward, &label("Forward"), ParamType::Any, None),
        ]);
    }
    defs.push(def(
        "locked",
        "Locked",
        ParamType::Bool,
        Some(Value::Bool(false)),
    ));
    let seam = defs
        .iter()
        .map(|def| def.name.clone())
        .filter(|param| *param != name("locked"))
        .collect();
    let groups = vec![
        group(KIND_SEAM, "Seam", seam),
        group("pattern.lock", "Lock", vec![name("locked")]),
    ];
    let params = ParamSchema::new(defs)
        .and_then(|schema| schema.with_groups(groups))
        .expect("the seam parameter table is valid");
    vec![KindSchema {
        id: kind_id(KIND_SEAM),
        label: "Seam".to_owned(),
        params,
    }]
}

/// One of the two ends of a seam's sides.
///
/// # Examples
///
/// ```
/// use seamwright_doc::sewing::SeamEnd;
///
/// assert_ne!(SeamEnd::From, SeamEnd::To);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamEnd {
    /// The place a side's walk starts at.
    From,
    /// The place a side's walk ends at.
    To,
}

/// Why an object does not read as a seam.
///
/// # Examples
///
/// ```
/// use seamwright_doc::sewing::SeamError;
///
/// assert_ne!(SeamError::WrongKind, SeamError::BadValue { param: "locked" });
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SeamError {
    /// The object has another kind.
    #[error("the object is not a seam")]
    WrongKind,
    /// A parameter is missing or holds a value of the wrong type or range.
    #[error("parameter `{param}` holds no usable value")]
    BadValue {
        /// The parameter name.
        param: &'static str,
    },
}

/// The value of the parameter `param` of `object`, read by `read`.
fn value<T>(
    object: &Object,
    param: &'static str,
    read: impl FnOnce(&Value) -> Option<T>,
) -> Result<T, SeamError> {
    object
        .value(&name(param))
        .and_then(read)
        .ok_or(SeamError::BadValue { param })
}

/// The set reference parameter `param`.
fn reference(object: &Object, param: &'static str) -> Result<ObjectId, SeamError> {
    value(object, param, |v| match v {
        Value::Ref(target) => *target,
        _ => None,
    })
}

/// The true-or-false parameter `param`.
fn flag(object: &Object, param: &'static str) -> Result<bool, SeamError> {
    value(object, param, |v| match v {
        Value::Bool(flag) => Some(*flag),
        _ => None,
    })
}

/// The share parameter `param`: a plain number from 0 to 1.
fn share(object: &Object, param: &'static str) -> Result<f64, SeamError> {
    value(object, param, |v| match v {
        Value::Number {
            value,
            unit: Unit::Dimensionless,
        } => (0.0..=1.0).contains(value).then_some(*value),
        _ => None,
    })
}

/// The side stored under the parameter names `params`.
fn side(object: &Object, params: [&'static str; 6]) -> Result<SeamSide, SeamError> {
    let [contour, from, to, from_at, to_at, forward] = params;
    Ok(SeamSide {
        contour: reference(object, contour)?,
        from: ContourPlace {
            segment: reference(object, from)?,
            fraction: share(object, from_at)?,
        },
        to: ContourPlace {
            segment: reference(object, to)?,
            fraction: share(object, to_at)?,
        },
        forward: flag(object, forward)?,
    })
}

/// The values of one side under the parameter names of side 0 or 1.
///
/// # Panics
///
/// When `index` is neither 0 nor 1.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourPlace, SeamSide};
/// use seamwright_doc::sewing::side_values;
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let place = |fraction| ContourPlace { segment: id(2), fraction };
/// let side = SeamSide { contour: id(1), from: place(0.0), to: place(1.0), forward: true };
/// assert_eq!(side_values(0, &side).len(), 6);
/// ```
pub fn side_values(index: usize, side: &SeamSide) -> ParamValues {
    let [contour, from, to, from_at, to_at, forward] = SIDE_PARAMS[index];
    ParamValues::from([
        (name(contour), Value::Ref(Some(side.contour))),
        (name(from), Value::Ref(Some(side.from.segment))),
        (name(to), Value::Ref(Some(side.to.segment))),
        (name(from_at), Value::number(side.from.fraction)),
        (name(to_at), Value::number(side.to.fraction)),
        (name(forward), Value::Bool(side.forward)),
    ])
}

/// Two sides that are sewn together.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourPlace, SeamSide};
/// use seamwright_doc::sewing::SeamView;
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let place = |fraction| ContourPlace { segment: id(2), fraction };
/// let side = SeamSide { contour: id(1), from: place(0.0), to: place(1.0), forward: true };
/// let seam = SeamView { sides: [side, side], locked: false };
/// assert_eq!(seam.values().len(), 13);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SeamView {
    /// Side 0, stored as `a`, and side 1, stored as `b`.
    pub sides: [SeamSide; 2],
    /// Whether edits to the seam are refused.
    pub locked: bool,
}

impl SeamView {
    /// Reads a seam object.
    ///
    /// # Errors
    ///
    /// [`SeamError::WrongKind`] for another kind and [`SeamError::BadValue`] for a missing or
    /// mistyped value, or a share outside 0 to 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Object;
    /// use seamwright_doc::sewing::SeamView;
    ///
    /// fn is_locked(object: &Object) -> bool {
    ///     SeamView::read(object).is_ok_and(|seam| seam.locked)
    /// }
    /// ```
    pub fn read(object: &Object) -> Result<SeamView, SeamError> {
        if object.kind().to_string() != KIND_SEAM {
            return Err(SeamError::WrongKind);
        }
        let [a, b] = SIDE_PARAMS;
        Ok(SeamView {
            sides: [side(object, a)?, side(object, b)?],
            locked: flag(object, "locked")?,
        })
    }

    /// The parameter values that store this seam, for inserting or replacing the object.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::sewing::SeamView;
    /// use seamwright_doc::{EditError, ObjectId, Transaction};
    /// use seamwright_doc::sewing::SewingKinds;
    ///
    /// fn insert(tx: &mut Transaction<'_>, seam: &SeamView) -> Result<ObjectId, EditError> {
    ///     tx.insert(&SewingKinds::new().seam, seam.values())
    /// }
    /// ```
    pub fn values(&self) -> ParamValues {
        let mut values = side_values(0, &self.sides[0]);
        values.extend(side_values(1, &self.sides[1]));
        values.insert(name("locked"), Value::Bool(self.locked));
        values
    }

    /// The lengths of side 0 and side 1, millimetres; [`None`] when a side cannot be read.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::PatternGeometry;
    /// use seamwright_doc::sewing::SeamView;
    ///
    /// fn difference_mm(seam: &SeamView, geometry: &PatternGeometry) -> Option<f64> {
    ///     seam.lengths_mm(geometry).map(|[a, b]| (a - b).abs())
    /// }
    /// ```
    pub fn lengths_mm(&self, geometry: &PatternGeometry) -> Option<[f64; 2]> {
        let [a, b] = &self.sides;
        Some([
            SideGeom::read(geometry, a)?.length_mm(),
            SideGeom::read(geometry, b)?.length_mm(),
        ])
    }
}

/// Brings the stored sewing section of an older file up to the current layout.
///
/// A section of version 1 stores with each seam whether it is sewn, `sewn`, and the pull of each of
/// its ties, `pulls`. This removes both from the values of every stored `sewing.seam` object and
/// leaves the rest of the entry unchanged.
///
/// # Errors
///
/// None: a section that does not have this layout is left as stored for the reader to refuse.
///
/// # Examples
///
/// ```
/// use seamwright_doc::sewing::migrate_section;
///
/// let old = serde_json::json!({"objects": [
///     {"id": 1, "kind": "sewing.seam", "values": {"sewn": {"bool": true}}}
/// ]});
/// let new = migrate_section(1, old).unwrap();
/// assert_eq!(new["objects"][0]["values"], serde_json::json!({}));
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
        if object.get("kind") != Some(&serde_json::Value::from(KIND_SEAM)) {
            continue;
        }
        let Some(values) = object
            .get_mut("values")
            .and_then(serde_json::Value::as_object_mut)
        else {
            continue;
        };
        values.remove("sewn");
        values.remove("pulls");
    }
    Ok(json)
}
