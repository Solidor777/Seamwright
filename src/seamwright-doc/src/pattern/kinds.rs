// SPDX-License-Identifier: GPL-3.0-only
//! The five pattern kinds and the closed choice lists their parameters use.

use std::f64::consts::PI;

use glam::{DVec2, DVec3};

use super::placement::{DEFAULT_PLACEMENT_DISTANCE_MM, GROUP_PLACEMENT};
use crate::{
    ChoiceOption, KindId, KindSchema, ParamDef, ParamGroup, ParamName, ParamSchema, ParamType,
    QualifiedName, Unit, Value,
};

#[cfg(test)]
mod tests;

/// The namespace of the pattern section and of every pattern kind and message key.
pub const NAMESPACE: &str = "pattern";

/// The version of the pattern section as stored in a file.
pub const SECTION_VERSION: u32 = 1;

/// The id of the property group that holds the simulation settings of a piece.
pub const GROUP_SIMULATION: &str = "pattern.simulation";

/// The particle distance of a piece that stores none, in millimetres.
pub const DEFAULT_PARTICLE_DISTANCE_MM: f64 = 20.0;

/// The smallest particle distance a piece accepts, in millimetres.
pub const MIN_PARTICLE_DISTANCE_MM: f64 = 5.0;

/// The largest particle distance a piece accepts, in millimetres.
pub const MAX_PARTICLE_DISTANCE_MM: f64 = 50.0;

/// The id of the point kind.
pub const KIND_POINT: &str = "pattern.point";

/// The id of the segment kind.
pub const KIND_SEGMENT: &str = "pattern.segment";

/// The id of the contour kind.
pub const KIND_CONTOUR: &str = "pattern.contour";

/// The id of the piece kind.
pub const KIND_PIECE: &str = "pattern.piece";

/// The id of the guide kind.
pub const KIND_GUIDE: &str = "pattern.guide";

/// The ids of the five pattern kinds.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::PatternKinds;
///
/// let kinds = PatternKinds::new();
/// assert_eq!(kinds.piece.to_string(), "pattern.piece");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternKinds {
    /// The id of the point kind.
    pub point: KindId,
    /// The id of the segment kind.
    pub segment: KindId,
    /// The id of the contour kind.
    pub contour: KindId,
    /// The id of the piece kind.
    pub piece: KindId,
    /// The id of the guide kind.
    pub guide: KindId,
}

/// The kind id with the given text, which is one of the constants of this module.
fn kind_id(text: &str) -> KindId {
    KindId::parse(text).expect("the kind id constants of this module are qualified names")
}

impl PatternKinds {
    /// The ids of the five kinds.
    ///
    /// # Examples
    ///
    /// ```
    /// let kinds = seamwright_doc::pattern::PatternKinds::new();
    /// assert_eq!(kinds.point.to_string(), "pattern.point");
    /// ```
    pub fn new() -> PatternKinds {
        PatternKinds {
            point: kind_id(KIND_POINT),
            segment: kind_id(KIND_SEGMENT),
            contour: kind_id(KIND_CONTOUR),
            piece: kind_id(KIND_PIECE),
            guide: kind_id(KIND_GUIDE),
        }
    }
}

impl Default for PatternKinds {
    /// The same ids as [`PatternKinds::new`].
    fn default() -> PatternKinds {
        PatternKinds::new()
    }
}

/// The shape a segment draws between its end points.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::SegmentShape;
///
/// assert_eq!(SegmentShape::Bezier.as_str(), "bezier");
/// assert_eq!(SegmentShape::parse("spline"), Some(SegmentShape::Spline));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentShape {
    /// A straight line; handles are ignored.
    Line,
    /// A cubic Bezier curve with a handle at each end.
    Bezier,
    /// A rational quadratic curve with one control point and a weight.
    Conic,
    /// A Catmull-Rom spline through the segment's curve points.
    Spline,
}

impl SegmentShape {
    /// Every shape, in display order.
    const ALL: [SegmentShape; 4] = [
        SegmentShape::Line,
        SegmentShape::Bezier,
        SegmentShape::Conic,
        SegmentShape::Spline,
    ];

    /// The choice id stored in the document.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::pattern::SegmentShape::Line.as_str(), "line");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            SegmentShape::Line => "line",
            SegmentShape::Bezier => "bezier",
            SegmentShape::Conic => "conic",
            SegmentShape::Spline => "spline",
        }
    }

    /// The shape with the choice id `text`, or [`None`] for any other text.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::SegmentShape;
    ///
    /// assert_eq!(SegmentShape::parse("conic"), Some(SegmentShape::Conic));
    /// assert_eq!(SegmentShape::parse("arc"), None);
    /// ```
    pub fn parse(text: &str) -> Option<SegmentShape> {
        SegmentShape::ALL
            .into_iter()
            .find(|shape| shape.as_str() == text)
    }
}

/// The part a contour plays in its piece.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::ContourRole;
///
/// assert_eq!(ContourRole::Hole.as_str(), "hole");
/// assert_eq!(ContourRole::parse("outline"), Some(ContourRole::Outline));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContourRole {
    /// The boundary of the piece.
    Outline,
    /// A line or shape drawn inside the piece.
    Internal,
    /// A closed shape cut out of the piece.
    Hole,
}

impl ContourRole {
    /// Every role, in display order.
    const ALL: [ContourRole; 3] = [
        ContourRole::Outline,
        ContourRole::Internal,
        ContourRole::Hole,
    ];

    /// The choice id stored in the document.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(seamwright_doc::pattern::ContourRole::Internal.as_str(), "internal");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            ContourRole::Outline => "outline",
            ContourRole::Internal => "internal",
            ContourRole::Hole => "hole",
        }
    }

    /// The role with the choice id `text`, or [`None`] for any other text.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::ContourRole;
    ///
    /// assert_eq!(ContourRole::parse("hole"), Some(ContourRole::Hole));
    /// assert_eq!(ContourRole::parse("edge"), None);
    /// ```
    pub fn parse(text: &str) -> Option<ContourRole> {
        ContourRole::ALL
            .into_iter()
            .find(|role| role.as_str() == text)
    }
}

/// A parameter definition with the label `label` and the default `default`.
fn def(name: &str, label: &str, ty: ParamType, default: Option<Value>) -> ParamDef {
    ParamDef {
        name: ParamName::new(name).expect("the pattern parameter names are valid"),
        label: label.to_owned(),
        tip: String::new(),
        ty,
        default,
    }
}

/// The locked flag every pattern kind carries.
fn locked_def() -> ParamDef {
    def(
        "locked",
        "Locked",
        ParamType::Bool,
        Some(Value::Bool(false)),
    )
}

/// The choice option with the id `id`, labelled with the id's first letter capitalised.
fn option(id: &str) -> ChoiceOption {
    let mut chars = id.chars();
    let label = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    ChoiceOption {
        id: id.to_owned(),
        label,
        tip: String::new(),
    }
}

/// A required reference to one object of the kind `kind`.
fn required_ref(kind: &str) -> ParamType {
    ParamType::Ref {
        kinds: vec![kind_id(kind)],
        optional: false,
    }
}

/// A list of references to objects of the kind `kind`.
fn ref_list(kind: &str) -> ParamType {
    ParamType::RefList {
        kinds: vec![kind_id(kind)],
    }
}

/// A point parameter that defaults to the origin.
fn point_def(name: &str, label: &str) -> ParamDef {
    def(
        name,
        label,
        ParamType::Point,
        Some(Value::Point(DVec2::ZERO)),
    )
}

/// The property group with the id `id` and label `label` over the parameters `params`.
fn group(id: &str, label: &str, params: &[&str]) -> ParamGroup {
    ParamGroup {
        id: QualifiedName::parse(id).expect("the pattern group ids are qualified names"),
        label: label.to_owned(),
        params: params
            .iter()
            .map(|name| ParamName::new(name).expect("the pattern parameter names are valid"))
            .collect(),
    }
}

/// The group every pattern kind ends with: its `locked` flag.
fn lock_group() -> ParamGroup {
    group("pattern.lock", "Lock", &["locked"])
}

/// A parameter table from its definitions and property groups, which are fixed in this module.
fn schema(defs: Vec<ParamDef>, groups: Vec<ParamGroup>) -> ParamSchema {
    ParamSchema::new(defs)
        .and_then(|schema| schema.with_groups(groups))
        .expect("the pattern parameter tables are valid")
}

/// The schemas of the five pattern kinds: point, segment, contour, piece and guide.
///
/// A handle is an offset in millimetres from its own end point. A reference that must be set has
/// no default.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::kind_schemas;
///
/// assert_eq!(kind_schemas().len(), 5);
/// ```
pub fn kind_schemas() -> Vec<KindSchema> {
    let kinds = PatternKinds::new();
    vec![
        KindSchema {
            id: kinds.point,
            label: "Point".to_owned(),
            params: schema(
                vec![
                    point_def("at", "Position"),
                    def(
                        "smooth",
                        "Smooth",
                        ParamType::Bool,
                        Some(Value::Bool(false)),
                    ),
                    locked_def(),
                ],
                vec![
                    group("pattern.point", "Point", &["at", "smooth"]),
                    lock_group(),
                ],
            ),
        },
        KindSchema {
            id: kinds.segment,
            label: "Segment".to_owned(),
            params: schema(
                vec![
                    def("start", "Start", required_ref(KIND_POINT), None),
                    def("end", "End", required_ref(KIND_POINT), None),
                    def(
                        "shape",
                        "Shape",
                        ParamType::Choice {
                            options: SegmentShape::ALL
                                .map(|shape| option(shape.as_str()))
                                .to_vec(),
                        },
                        Some(Value::Choice(SegmentShape::Line.as_str().to_owned())),
                    ),
                    point_def("handle_start", "Handle start"),
                    point_def("handle_end", "Handle end"),
                    def(
                        "weight",
                        "Weight",
                        ParamType::Number {
                            unit: Unit::Dimensionless,
                            min: 1e-6,
                            max: 1e3,
                        },
                        Some(Value::number(1.0)),
                    ),
                    def(
                        "via",
                        "Curve points",
                        ref_list(KIND_POINT),
                        Some(Value::RefList(Vec::new())),
                    ),
                    locked_def(),
                ],
                vec![
                    group(
                        "pattern.segment",
                        "Segment",
                        &[
                            "start",
                            "end",
                            "shape",
                            "handle_start",
                            "handle_end",
                            "weight",
                            "via",
                        ],
                    ),
                    lock_group(),
                ],
            ),
        },
        KindSchema {
            id: kinds.contour,
            label: "Contour".to_owned(),
            params: schema(
                vec![
                    def(
                        "segments",
                        "Segments",
                        ref_list(KIND_SEGMENT),
                        Some(Value::RefList(Vec::new())),
                    ),
                    def("closed", "Closed", ParamType::Bool, Some(Value::Bool(true))),
                    def(
                        "role",
                        "Role",
                        ParamType::Choice {
                            options: ContourRole::ALL.map(|role| option(role.as_str())).to_vec(),
                        },
                        Some(Value::Choice(ContourRole::Outline.as_str().to_owned())),
                    ),
                    locked_def(),
                ],
                vec![
                    group(
                        "pattern.contour",
                        "Contour",
                        &["segments", "closed", "role"],
                    ),
                    lock_group(),
                ],
            ),
        },
        KindSchema {
            id: kinds.piece,
            label: "Piece".to_owned(),
            params: schema(
                vec![
                    def(
                        "name",
                        "Name",
                        ParamType::Text {
                            multiline: false,
                            max_chars: 64,
                        },
                        Some(Value::Text(String::new())),
                    ),
                    def("outline", "Outline", required_ref(KIND_CONTOUR), None),
                    def(
                        "internals",
                        "Internal shapes",
                        ref_list(KIND_CONTOUR),
                        Some(Value::RefList(Vec::new())),
                    ),
                    def(
                        "position",
                        "Position",
                        ParamType::Point3,
                        Some(Value::Point3(DVec3::new(
                            0.0,
                            0.0,
                            DEFAULT_PLACEMENT_DISTANCE_MM,
                        ))),
                    ),
                    def(
                        "rotation",
                        "Rotation",
                        ParamType::Rotation,
                        Some(Value::Rotation(DVec3::ZERO)),
                    ),
                    def(
                        "particle_distance",
                        "Particle distance",
                        ParamType::Number {
                            unit: Unit::Millimetre,
                            min: MIN_PARTICLE_DISTANCE_MM,
                            max: MAX_PARTICLE_DISTANCE_MM,
                        },
                        Some(Value::mm(DEFAULT_PARTICLE_DISTANCE_MM)),
                    ),
                    locked_def(),
                ],
                vec![
                    group("pattern.piece", "Piece", &["name", "outline", "internals"]),
                    group(GROUP_PLACEMENT, "3D placement", &["position", "rotation"]),
                    group(GROUP_SIMULATION, "Simulation", &["particle_distance"]),
                    lock_group(),
                ],
            ),
        },
        KindSchema {
            id: kinds.guide,
            label: "Guide".to_owned(),
            params: schema(
                vec![
                    point_def("origin", "Origin"),
                    def(
                        "angle",
                        "Angle",
                        ParamType::Number {
                            unit: Unit::Radian,
                            min: 0.0,
                            max: PI,
                        },
                        Some(Value::rad(0.0)),
                    ),
                    locked_def(),
                ],
                vec![
                    group("pattern.guide", "Guide", &["origin", "angle"]),
                    lock_group(),
                ],
            ),
        },
    ]
}
