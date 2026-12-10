// SPDX-License-Identifier: GPL-3.0-only
//! Typed reads of pattern objects and the curves a segment draws.

use glam::{DVec2, DVec3};
use seamwright_geom::{Conic, CubicBez, Curve, GeomError, LineSeg, catmull_rom};

use crate::pattern::{
    ContourRole, KIND_CONTOUR, KIND_GUIDE, KIND_PIECE, KIND_POINT, KIND_SEGMENT, PatternError,
    Placement, SegmentShape,
};
use crate::{Object, ObjectId, ParamName, Value};

#[cfg(test)]
mod tests;

/// The error for the parameter `param` of `object` holding no value of the expected type.
fn bad_value(object: &Object, param: &'static str) -> PatternError {
    PatternError::BadValue {
        object: object.id(),
        param,
    }
}

/// Checks that `object` has the kind `kind`, whose short name is `expected`.
fn check_kind(object: &Object, kind: &str, expected: &'static str) -> Result<(), PatternError> {
    if object.kind().to_string() == kind {
        Ok(())
    } else {
        Err(PatternError::WrongKind {
            object: object.id(),
            expected,
        })
    }
}

/// The value of the parameter `param` of `object`.
fn value<'a>(object: &'a Object, param: &'static str) -> Result<&'a Value, PatternError> {
    ParamName::new(param)
        .ok()
        .and_then(|name| object.value(&name))
        .ok_or_else(|| bad_value(object, param))
}

/// The boolean parameter `param`.
fn flag(object: &Object, param: &'static str) -> Result<bool, PatternError> {
    match value(object, param)? {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(bad_value(object, param)),
    }
}

/// The number parameter `param`, in the unit its schema states.
fn number(object: &Object, param: &'static str) -> Result<f64, PatternError> {
    match value(object, param)? {
        Value::Number { value, .. } => Ok(*value),
        _ => Err(bad_value(object, param)),
    }
}

/// The point parameter `param`, in millimetres.
fn point(object: &Object, param: &'static str) -> Result<DVec2, PatternError> {
    match value(object, param)? {
        Value::Point(point) => Ok(*point),
        _ => Err(bad_value(object, param)),
    }
}

/// The 3D point parameter `param`, in millimetres.
fn point3(object: &Object, param: &'static str) -> Result<DVec3, PatternError> {
    match value(object, param)? {
        Value::Point3(point) => Ok(*point),
        _ => Err(bad_value(object, param)),
    }
}

/// The rotation parameter `param`, in radians about world X, then Y, then Z.
fn rotation(object: &Object, param: &'static str) -> Result<DVec3, PatternError> {
    match value(object, param)? {
        Value::Rotation(angles) => Ok(*angles),
        _ => Err(bad_value(object, param)),
    }
}

/// The text parameter `param`.
fn text(object: &Object, param: &'static str) -> Result<String, PatternError> {
    match value(object, param)? {
        Value::Text(text) => Ok(text.clone()),
        _ => Err(bad_value(object, param)),
    }
}

/// The choice parameter `param`, parsed by `parse`.
fn choice<T>(
    object: &Object,
    param: &'static str,
    parse: fn(&str) -> Option<T>,
) -> Result<T, PatternError> {
    match value(object, param)? {
        Value::Choice(id) => parse(id).ok_or_else(|| bad_value(object, param)),
        _ => Err(bad_value(object, param)),
    }
}

/// The reference parameter `param`, which must be set.
fn required_ref(object: &Object, param: &'static str) -> Result<ObjectId, PatternError> {
    match value(object, param)? {
        Value::Ref(Some(id)) => Ok(*id),
        _ => Err(bad_value(object, param)),
    }
}

/// The reference-list parameter `param`.
fn ref_list(object: &Object, param: &'static str) -> Result<Vec<ObjectId>, PatternError> {
    match value(object, param)? {
        Value::RefList(ids) => Ok(ids.clone()),
        _ => Err(bad_value(object, param)),
    }
}

/// A point object read into plain fields.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
/// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, PointView};
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
/// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
/// # let mut editor = Editor::new(Arc::new(catalog));
/// # let kinds = PatternKinds::new();
/// # let label = Message::parse("pattern.edit").unwrap();
/// # let name = |text: &str| ParamName::new(text).unwrap();
/// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.point, ParamValues::new())).unwrap();
/// let view = PointView::read(editor.document().object(id).unwrap()).unwrap();
/// assert!(!view.smooth && !view.locked);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PointView {
    /// The object's id.
    pub id: ObjectId,
    /// The position in millimetres, pattern plane, y up.
    pub at: DVec2,
    /// Whether the joined curves are smooth through the point.
    pub smooth: bool,
    /// Whether edits to the object are refused.
    pub locked: bool,
}

impl PointView {
    /// Reads a point object.
    ///
    /// # Errors
    ///
    /// [`PatternError::WrongKind`] for another kind of object and [`PatternError::BadValue`] for a
    /// parameter that holds no value of its type.
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, PointView};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.point, ParamValues::new())).unwrap();
    /// let view = PointView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert!(!view.smooth && !view.locked);
    /// ```
    pub fn read(object: &Object) -> Result<PointView, PatternError> {
        check_kind(object, KIND_POINT, "point")?;
        Ok(PointView {
            id: object.id(),
            at: point(object, "at")?,
            smooth: flag(object, "smooth")?,
            locked: flag(object, "locked")?,
        })
    }
}

/// A segment object read into plain fields.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
/// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, SegmentView, SegmentShape};
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
/// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
/// # let mut editor = Editor::new(Arc::new(catalog));
/// # let kinds = PatternKinds::new();
/// # let label = Message::parse("pattern.edit").unwrap();
/// # let name = |text: &str| ParamName::new(text).unwrap();
/// let ends = editor.edit(&label, None, |tx| {
///     let a = tx.insert(&kinds.point, ParamValues::new())?;
///     let b = tx.insert(&kinds.point, ParamValues::new())?;
///     Ok::<_, EditError>((a, b))
/// }).unwrap();
/// let values = ParamValues::from([
///     (name("start"), Value::Ref(Some(ends.0))),
///     (name("end"), Value::Ref(Some(ends.1))),
/// ]);
/// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.segment, values)).unwrap();
/// let view = SegmentView::read(editor.document().object(id).unwrap()).unwrap();
/// assert_eq!((view.start, view.end, view.shape), (ends.0, ends.1, SegmentShape::Line));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentView {
    /// The object's id.
    pub id: ObjectId,
    /// The point the segment starts at.
    pub start: ObjectId,
    /// The point the segment ends at.
    pub end: ObjectId,
    /// The shape drawn between the end points.
    pub shape: SegmentShape,
    /// The first handle as an offset from the start point, in millimetres.
    pub handle_start: DVec2,
    /// The second handle as an offset from the end point, in millimetres.
    pub handle_end: DVec2,
    /// The weight of a conic's control point; one makes a parabola.
    pub weight: f64,
    /// The points a spline passes through between the end points.
    pub via: Vec<ObjectId>,
    /// Whether edits to the object are refused.
    pub locked: bool,
}

impl SegmentView {
    /// Reads a segment object.
    ///
    /// # Errors
    ///
    /// [`PatternError::WrongKind`] for another kind of object and [`PatternError::BadValue`] for a
    /// parameter that holds no value of its type, an unset end point or an unknown shape.
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, SegmentView, SegmentShape};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let ends = editor.edit(&label, None, |tx| {
    ///     let a = tx.insert(&kinds.point, ParamValues::new())?;
    ///     let b = tx.insert(&kinds.point, ParamValues::new())?;
    ///     Ok::<_, EditError>((a, b))
    /// }).unwrap();
    /// let values = ParamValues::from([
    ///     (name("start"), Value::Ref(Some(ends.0))),
    ///     (name("end"), Value::Ref(Some(ends.1))),
    /// ]);
    /// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.segment, values)).unwrap();
    /// let view = SegmentView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert_eq!((view.start, view.end, view.shape), (ends.0, ends.1, SegmentShape::Line));
    /// ```
    pub fn read(object: &Object) -> Result<SegmentView, PatternError> {
        check_kind(object, KIND_SEGMENT, "segment")?;
        Ok(SegmentView {
            id: object.id(),
            start: required_ref(object, "start")?,
            end: required_ref(object, "end")?,
            shape: choice(object, "shape", SegmentShape::parse)?,
            handle_start: point(object, "handle_start")?,
            handle_end: point(object, "handle_end")?,
            weight: number(object, "weight")?,
            via: ref_list(object, "via")?,
            locked: flag(object, "locked")?,
        })
    }
}

/// A contour object read into plain fields.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
/// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, ContourView, ContourRole};
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
/// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
/// # let mut editor = Editor::new(Arc::new(catalog));
/// # let kinds = PatternKinds::new();
/// # let label = Message::parse("pattern.edit").unwrap();
/// # let name = |text: &str| ParamName::new(text).unwrap();
/// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.contour, ParamValues::new())).unwrap();
/// let view = ContourView::read(editor.document().object(id).unwrap()).unwrap();
/// assert!(view.closed && view.segments.is_empty() && view.role == ContourRole::Outline);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ContourView {
    /// The object's id.
    pub id: ObjectId,
    /// The segments in travel order.
    pub segments: Vec<ObjectId>,
    /// Whether the last segment joins back to the first.
    pub closed: bool,
    /// The part the contour plays in its piece.
    pub role: ContourRole,
    /// Whether edits to the object are refused.
    pub locked: bool,
}

impl ContourView {
    /// Reads a contour object.
    ///
    /// # Errors
    ///
    /// [`PatternError::WrongKind`] for another kind of object and [`PatternError::BadValue`] for a
    /// parameter that holds no value of its type or an unknown role.
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, ContourView, ContourRole};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.contour, ParamValues::new())).unwrap();
    /// let view = ContourView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert!(view.closed && view.segments.is_empty() && view.role == ContourRole::Outline);
    /// ```
    pub fn read(object: &Object) -> Result<ContourView, PatternError> {
        check_kind(object, KIND_CONTOUR, "contour")?;
        Ok(ContourView {
            id: object.id(),
            segments: ref_list(object, "segments")?,
            closed: flag(object, "closed")?,
            role: choice(object, "role", ContourRole::parse)?,
            locked: flag(object, "locked")?,
        })
    }
}

/// A piece object read into plain fields.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
/// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, PieceView};
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
/// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
/// # let mut editor = Editor::new(Arc::new(catalog));
/// # let kinds = PatternKinds::new();
/// # let label = Message::parse("pattern.edit").unwrap();
/// # let name = |text: &str| ParamName::new(text).unwrap();
/// let outline = editor.edit(&label, None, |tx| tx.insert(&kinds.contour, ParamValues::new())).unwrap();
/// let values = ParamValues::from([(name("outline"), Value::Ref(Some(outline)))]);
/// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.piece, values)).unwrap();
/// let view = PieceView::read(editor.document().object(id).unwrap()).unwrap();
/// assert_eq!((view.outline, view.name.as_str()), (outline, ""));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PieceView {
    /// The object's id.
    pub id: ObjectId,
    /// The piece's name.
    pub name: String,
    /// The contour that bounds the piece.
    pub outline: ObjectId,
    /// The contours drawn inside the piece.
    pub internals: Vec<ObjectId>,
    /// Where the flat pattern stands in the world.
    pub placement: Placement,
    /// The target edge length of the piece's simulation mesh, in millimetres.
    pub particle_distance_mm: f64,
    /// Whether edits to the object are refused.
    pub locked: bool,
}

impl PieceView {
    /// Reads a piece object.
    ///
    /// # Errors
    ///
    /// [`PatternError::WrongKind`] for another kind of object and [`PatternError::BadValue`] for a
    /// parameter that holds no value of its type or an unset outline.
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, PieceView};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let outline = editor.edit(&label, None, |tx| tx.insert(&kinds.contour, ParamValues::new())).unwrap();
    /// let values = ParamValues::from([(name("outline"), Value::Ref(Some(outline)))]);
    /// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.piece, values)).unwrap();
    /// let view = PieceView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert_eq!((view.outline, view.name.as_str()), (outline, ""));
    /// ```
    pub fn read(object: &Object) -> Result<PieceView, PatternError> {
        check_kind(object, KIND_PIECE, "piece")?;
        Ok(PieceView {
            id: object.id(),
            name: text(object, "name")?,
            outline: required_ref(object, "outline")?,
            internals: ref_list(object, "internals")?,
            placement: Placement::new(point3(object, "position")?, rotation(object, "rotation")?),
            particle_distance_mm: number(object, "particle_distance")?,
            locked: flag(object, "locked")?,
        })
    }
}

/// A guide object read into plain fields.
///
/// # Examples
///
/// ```
/// # use std::sync::Arc;
/// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
/// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, GuideView};
/// # let mut catalog = Catalog::new();
/// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
/// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
/// # let mut editor = Editor::new(Arc::new(catalog));
/// # let kinds = PatternKinds::new();
/// # let label = Message::parse("pattern.edit").unwrap();
/// # let name = |text: &str| ParamName::new(text).unwrap();
/// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.guide, ParamValues::new())).unwrap();
/// let view = GuideView::read(editor.document().object(id).unwrap()).unwrap();
/// assert_eq!(view.angle, 0.0);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct GuideView {
    /// The object's id.
    pub id: ObjectId,
    /// A point on the guide line, in millimetres.
    pub origin: DVec2,
    /// The direction of the line in radians, counter-clockwise from the +x axis.
    pub angle: f64,
    /// Whether edits to the object are refused.
    pub locked: bool,
}

impl GuideView {
    /// Reads a guide object.
    ///
    /// # Errors
    ///
    /// [`PatternError::WrongKind`] for another kind of object and [`PatternError::BadValue`] for a
    /// parameter that holds no value of its type.
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, kind_schemas, GuideView};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let id = editor.edit(&label, None, |tx| tx.insert(&kinds.guide, ParamValues::new())).unwrap();
    /// let view = GuideView::read(editor.document().object(id).unwrap()).unwrap();
    /// assert_eq!(view.angle, 0.0);
    /// ```
    pub fn read(object: &Object) -> Result<GuideView, PatternError> {
        check_kind(object, KIND_GUIDE, "guide")?;
        Ok(GuideView {
            id: object.id(),
            origin: point(object, "origin")?,
            angle: number(object, "angle")?,
            locked: flag(object, "locked")?,
        })
    }
}

/// A handle that is exactly zero stands for an automatic handle.
fn explicit_handle(handle: DVec2) -> Option<DVec2> {
    (handle != DVec2::ZERO).then_some(handle)
}

/// The curves a segment draws from `start` to `end`, in millimetres.
///
/// A line ignores the handles. A Bezier is the cubic through `start`, `start + handle_start`,
/// `end + handle_end` and `end`. A conic is the rational quadratic from `start` through the
/// control point `start + handle_start` to `end` with the segment's weight. A spline is the
/// centripetal Catmull-Rom chain through `start`, `vias` and `end`, one cubic per consecutive
/// pair, where a zero handle lets the spline choose that end tangent.
///
/// # Errors
///
/// The error of the geometry constructor, unchanged: for example
/// [`GeomError::Degenerate`] with `zero_length` for a line whose ends coincide.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{SegmentShape, SegmentView, segment_curves};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let segment = SegmentView {
///     id: id(3),
///     start: id(1),
///     end: id(2),
///     shape: SegmentShape::Line,
///     handle_start: dvec2(0.0, 0.0),
///     handle_end: dvec2(0.0, 0.0),
///     weight: 1.0,
///     via: vec![],
///     locked: false,
/// };
/// let curves = segment_curves(&segment, dvec2(0.0, 0.0), dvec2(30.0, 40.0), &[]).unwrap();
/// assert_eq!(curves.len(), 1);
/// assert_eq!(curves[0].length(), 50.0);
/// ```
pub fn segment_curves(
    segment: &SegmentView,
    start: DVec2,
    end: DVec2,
    vias: &[DVec2],
) -> Result<Vec<Curve>, GeomError> {
    match segment.shape {
        SegmentShape::Line => Ok(vec![Curve::Line(LineSeg::new(start, end)?)]),
        SegmentShape::Bezier => Ok(vec![Curve::Cubic(CubicBez::new(
            start,
            start + segment.handle_start,
            end + segment.handle_end,
            end,
        )?)]),
        SegmentShape::Conic => Ok(vec![Curve::Conic(Conic::new(
            start,
            start + segment.handle_start,
            end,
            segment.weight,
        )?)]),
        SegmentShape::Spline => {
            let mut points = Vec::with_capacity(vias.len() + 2);
            points.push(start);
            points.extend_from_slice(vias);
            points.push(end);
            let cubics = catmull_rom(
                &points,
                explicit_handle(segment.handle_start),
                explicit_handle(segment.handle_end),
            )?;
            Ok(cubics.into_iter().map(Curve::Cubic).collect())
        }
    }
}
