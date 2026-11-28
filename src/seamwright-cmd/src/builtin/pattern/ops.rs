// SPDX-License-Identifier: GPL-3.0-only
//! The shared way pattern commands build and read geometry: descriptions of contours and pieces,
//! insertion into and reading back from a document, the final validity check, and replication.
//!
//! A description is plain data in millimetres (y up, handles as offsets from their own end point).
//! Insertion never validates; a command calls [`check_pieces`] last, inside its edit, so a refusal
//! rolls the whole run back.

use std::collections::BTreeSet;

use glam::{DAffine2, DVec2};
use seamwright_doc::pattern::{
    ContourGeom, ContourRole, ContourView, EdgeGeom, PatternError, PatternGeometry, PatternKinds,
    PieceView, PointView, SegmentShape, SegmentView, Severity, segment_curves,
};
use seamwright_doc::{Document, ObjectId, ParamName, ParamValues, Transaction, Value};
use seamwright_geom::{ANGLE_TOLERANCE, Aabb, Curve, GeomError, ParamCurve, Path, rotation_about};

use crate::{CommandContext, CommandError};

#[cfg(test)]
mod tests;

impl From<PatternError> for CommandError {
    fn from(error: PatternError) -> CommandError {
        CommandError::Failed(error.message())
    }
}

/// How the edge that leaves a node reaches the next node.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::EdgeDesc;
///
/// let edge = EdgeDesc::Conic { control: DVec2::new(10.0, 0.0), weight: 0.5 };
/// assert_ne!(edge, EdgeDesc::Line);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum EdgeDesc {
    /// A straight line.
    Line,
    /// A cubic Bezier curve; each handle is an offset in millimetres from its own end point.
    Bezier {
        /// The offset of the first control point from the start node, in millimetres.
        handle_start: DVec2,
        /// The offset of the second control point from the end node, in millimetres.
        handle_end: DVec2,
    },
    /// A rational quadratic curve.
    Conic {
        /// The offset of the control point from the start node, in millimetres.
        control: DVec2,
        /// The weight of the control point; dimensionless.
        weight: f64,
    },
    /// A Catmull-Rom spline through the via points.
    Spline {
        /// The points the spline passes through between the two nodes, in millimetres.
        via: Vec<DVec2>,
        /// The start handle offset in millimetres; a zero handle is automatic.
        start_handle: DVec2,
        /// The end handle offset in millimetres; a zero handle is automatic.
        end_handle: DVec2,
    },
}

/// A node of a contour and the edge that leaves it.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::{EdgeDesc, NodeDesc};
///
/// let node = NodeDesc { at: DVec2::new(1.0, 2.0), smooth: false, edge: EdgeDesc::Line };
/// assert!(!node.smooth);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDesc {
    /// The position of the node in millimetres.
    pub at: DVec2,
    /// Whether the tangents on both sides of the node are continuous.
    pub smooth: bool,
    /// The edge from this node to the next. The last node of an open contour has no next node and
    /// its edge is ignored.
    pub edge: EdgeDesc,
}

/// A contour as plain data: its role, whether it is closed, and its nodes in order.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::{ContourDesc, EdgeDesc, NodeDesc};
/// use seamwright_doc::pattern::ContourRole;
///
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let triangle = ContourDesc {
///     role: ContourRole::Outline,
///     closed: true,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0), node(0.0, 10.0)],
/// };
/// assert_eq!(triangle.to_path().unwrap().curves().len(), 3);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct ContourDesc {
    /// The part the contour plays in its piece.
    pub role: ContourRole,
    /// Whether the last node joins the first.
    pub closed: bool,
    /// The nodes in travel order.
    pub nodes: Vec<NodeDesc>,
}

/// A piece as plain data: its name, its outline and its internal contours.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::{ContourDesc, EdgeDesc, NodeDesc, PieceDesc};
/// use seamwright_doc::pattern::ContourRole;
///
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let outline = ContourDesc {
///     role: ContourRole::Outline,
///     closed: true,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0), node(0.0, 10.0)],
/// };
/// let piece = PieceDesc { name: "Front".into(), outline, internals: Vec::new() };
/// assert_eq!(piece.name, "Front");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PieceDesc {
    /// The name of the piece.
    pub name: String,
    /// The boundary of the piece.
    pub outline: ContourDesc,
    /// The internal lines and holes.
    pub internals: Vec<ContourDesc>,
}

/// The linear part of `affine` applied to the offset `vector`.
fn map_vector(affine: &DAffine2, vector: DVec2) -> DVec2 {
    affine.transform_vector2(vector)
}

impl EdgeDesc {
    /// The edge under `affine`: positions move with it, offsets only turn and scale.
    fn transformed(&self, affine: &DAffine2) -> EdgeDesc {
        match self {
            EdgeDesc::Line => EdgeDesc::Line,
            EdgeDesc::Bezier {
                handle_start,
                handle_end,
            } => EdgeDesc::Bezier {
                handle_start: map_vector(affine, *handle_start),
                handle_end: map_vector(affine, *handle_end),
            },
            EdgeDesc::Conic { control, weight } => EdgeDesc::Conic {
                control: map_vector(affine, *control),
                weight: *weight,
            },
            EdgeDesc::Spline {
                via,
                start_handle,
                end_handle,
            } => EdgeDesc::Spline {
                via: via.iter().map(|p| affine.transform_point2(*p)).collect(),
                start_handle: map_vector(affine, *start_handle),
                end_handle: map_vector(affine, *end_handle),
            },
        }
    }
}

/// The edge that describes `curve`.
fn edge_of(curve: &Curve) -> EdgeDesc {
    match curve {
        Curve::Line(_) => EdgeDesc::Line,
        Curve::Conic(conic) => EdgeDesc::Conic {
            control: conic.p1 - conic.p0,
            weight: conic.w,
        },
        Curve::Cubic(cubic) => EdgeDesc::Bezier {
            handle_start: cubic.p1 - cubic.p0,
            handle_end: cubic.p2 - cubic.p3,
        },
    }
}

/// Whether the end tangent of `previous` and the start tangent of `next` differ by at most
/// `ANGLE_TOLERANCE` radians. A curve with no tangent is never smooth.
fn tangents_join(previous: &Curve, next: &Curve) -> bool {
    let (Some(a), Some(b)) = (previous.tangent(1.0), next.tangent(0.0)) else {
        return false;
    };
    a.perp_dot(b).atan2(a.dot(b)).abs() <= ANGLE_TOLERANCE
}

/// The id used for the fields of a segment view that curve construction does not read.
fn placeholder_id() -> ObjectId {
    ObjectId::from_raw(1).expect("1 is a valid object id")
}

/// The curves of the edge `edge` from `start` to `end`, through the one segment-to-curve rule.
fn edge_curves(start: DVec2, end: DVec2, edge: &EdgeDesc) -> Result<Vec<Curve>, GeomError> {
    let id = placeholder_id();
    let mut segment = SegmentView {
        id,
        start: id,
        end: id,
        shape: SegmentShape::Line,
        handle_start: DVec2::ZERO,
        handle_end: DVec2::ZERO,
        weight: 1.0,
        via: Vec::new(),
        locked: false,
    };
    let mut vias: &[DVec2] = &[];
    match edge {
        EdgeDesc::Line => {}
        EdgeDesc::Bezier {
            handle_start,
            handle_end,
        } => {
            segment.shape = SegmentShape::Bezier;
            segment.handle_start = *handle_start;
            segment.handle_end = *handle_end;
        }
        EdgeDesc::Conic { control, weight } => {
            segment.shape = SegmentShape::Conic;
            segment.handle_start = *control;
            segment.weight = *weight;
        }
        EdgeDesc::Spline {
            via,
            start_handle,
            end_handle,
        } => {
            segment.shape = SegmentShape::Spline;
            segment.handle_start = *start_handle;
            segment.handle_end = *end_handle;
            vias = via;
        }
    }
    segment_curves(&segment, start, end, vias)
}

impl ContourDesc {
    /// The description of the chain of `curves`: one node per curve start, and for an open
    /// contour a last node at the final end point. A node is smooth when the tangents of the two
    /// curves that meet there differ by at most `ANGLE_TOLERANCE` radians; the ends of an open
    /// contour are not smooth. For a closed contour the end of the last curve is the first node.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_cmd::builtin::pattern::ops::ContourDesc;
    /// use seamwright_doc::pattern::ContourRole;
    /// use seamwright_geom::{Curve, LineSeg};
    ///
    /// let line = |a: DVec2, b: DVec2| Curve::Line(LineSeg::new(a, b).unwrap());
    /// let (a, b, c) = (DVec2::ZERO, DVec2::new(10.0, 0.0), DVec2::new(0.0, 10.0));
    /// let desc = ContourDesc::from_curves(
    ///     ContourRole::Outline,
    ///     true,
    ///     &[line(a, b), line(b, c), line(c, a)],
    /// )
    /// .unwrap();
    /// assert_eq!(desc.nodes.len(), 3);
    /// assert!(desc.nodes.iter().all(|node| !node.smooth));
    /// ```
    pub fn from_curves(
        role: ContourRole,
        closed: bool,
        curves: &[Curve],
    ) -> Result<ContourDesc, GeomError> {
        if curves.is_empty() {
            return Err(GeomError::Degenerate {
                what: "too_few_points",
            });
        }
        let mut nodes = Vec::with_capacity(curves.len() + 1);
        for (index, curve) in curves.iter().enumerate() {
            let previous = if index == 0 {
                closed.then(|| curves.last()).flatten()
            } else {
                curves.get(index - 1)
            };
            nodes.push(NodeDesc {
                at: curve.start(),
                smooth: previous.is_some_and(|previous| tangents_join(previous, curve)),
                edge: edge_of(curve),
            });
        }
        if !closed && let Some(last) = curves.last() {
            nodes.push(NodeDesc {
                at: last.end(),
                smooth: false,
                edge: EdgeDesc::Line,
            });
        }
        Ok(ContourDesc {
            role,
            closed,
            nodes,
        })
    }

    /// The path the contour draws. A geometry refusal comes back unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_cmd::builtin::pattern::ops::{ContourDesc, EdgeDesc, NodeDesc};
    /// use seamwright_doc::pattern::ContourRole;
    ///
    /// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
    /// let open = ContourDesc {
    ///     role: ContourRole::Internal,
    ///     closed: false,
    ///     nodes: vec![node(0.0, 0.0), node(30.0, 40.0)],
    /// };
    /// assert!((open.to_path().unwrap().length() - 50.0).abs() < 1e-9);
    /// ```
    pub fn to_path(&self) -> Result<Path, GeomError> {
        let edge_count = if self.closed {
            self.nodes.len()
        } else {
            self.nodes.len().saturating_sub(1)
        };
        let ends = self.nodes.iter().cycle().skip(1);
        let mut curves = Vec::new();
        for (node, end) in self.nodes.iter().zip(ends).take(edge_count) {
            curves.extend(edge_curves(node.at, end.at, &node.edge)?);
        }
        Path::new(curves, self.closed)
    }

    /// The contour under `affine`.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DAffine2, DVec2};
    /// use seamwright_cmd::builtin::pattern::ops::{ContourDesc, EdgeDesc, NodeDesc};
    /// use seamwright_doc::pattern::ContourRole;
    ///
    /// let desc = ContourDesc {
    ///     role: ContourRole::Internal,
    ///     closed: false,
    ///     nodes: vec![NodeDesc { at: DVec2::ZERO, smooth: false, edge: EdgeDesc::Line }],
    /// };
    /// let moved = desc.transformed(&DAffine2::from_translation(DVec2::new(5.0, 0.0)));
    /// assert_eq!(moved.nodes[0].at, DVec2::new(5.0, 0.0));
    /// ```
    pub fn transformed(&self, affine: &DAffine2) -> ContourDesc {
        ContourDesc {
            role: self.role,
            closed: self.closed,
            nodes: self
                .nodes
                .iter()
                .map(|node| NodeDesc {
                    at: affine.transform_point2(node.at),
                    smooth: node.smooth,
                    edge: node.edge.transformed(affine),
                })
                .collect(),
        }
    }
}

/// The parameter name `text`, one of the fixed names of the pattern kinds.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).expect("the pattern parameter names are valid")
}

/// Inserts one point object at `at`.
pub(super) fn insert_point(
    tx: &mut Transaction<'_>,
    kinds: &PatternKinds,
    at: DVec2,
    smooth: bool,
) -> Result<ObjectId, CommandError> {
    let values = ParamValues::from([
        (pn("at"), Value::Point(at)),
        (pn("smooth"), Value::Bool(smooth)),
    ]);
    Ok(tx.insert(&kinds.point, values)?)
}

/// Inserts the points, segments and contour of `desc` and returns the contour. It inserts one
/// point per node and per spline via point, and one segment per edge: a closed contour of `n`
/// nodes has `n` edges, an open one `n - 1`. It does not validate the result.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::{ContourDesc, EdgeDesc, NodeDesc, insert_contour};
/// use seamwright_doc::pattern::ContourRole;
/// use seamwright_doc::{Editor, Message};
///
/// let registry = builtin_registry().unwrap();
/// let mut editor = Editor::new(registry.catalog().clone());
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let desc = ContourDesc {
///     role: ContourRole::Internal,
///     closed: false,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0)],
/// };
/// let label = Message::parse("pattern.create_rectangle").unwrap();
/// editor.edit(&label, None, |tx| insert_contour(tx, &desc)).unwrap();
/// assert_eq!(editor.document().len(), 4);
/// ```
pub fn insert_contour(
    tx: &mut Transaction<'_>,
    desc: &ContourDesc,
) -> Result<ObjectId, CommandError> {
    let kinds = PatternKinds::new();
    let mut points = Vec::with_capacity(desc.nodes.len());
    for node in &desc.nodes {
        points.push(insert_point(tx, &kinds, node.at, node.smooth)?);
    }
    let edge_count = if desc.closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    let ends = points.iter().cycle().skip(1);
    let mut segments = Vec::with_capacity(edge_count);
    for ((node, start), end) in desc.nodes.iter().zip(&points).zip(ends).take(edge_count) {
        let mut values = ParamValues::from([
            (pn("start"), Value::Ref(Some(*start))),
            (pn("end"), Value::Ref(Some(*end))),
        ]);
        let shape = match &node.edge {
            EdgeDesc::Line => SegmentShape::Line,
            EdgeDesc::Bezier {
                handle_start,
                handle_end,
            } => {
                values.insert(pn("handle_start"), Value::Point(*handle_start));
                values.insert(pn("handle_end"), Value::Point(*handle_end));
                SegmentShape::Bezier
            }
            EdgeDesc::Conic { control, weight } => {
                values.insert(pn("handle_start"), Value::Point(*control));
                values.insert(pn("weight"), Value::number(*weight));
                SegmentShape::Conic
            }
            EdgeDesc::Spline {
                via,
                start_handle,
                end_handle,
            } => {
                let mut via_ids = Vec::with_capacity(via.len());
                for point in via {
                    via_ids.push(insert_point(tx, &kinds, *point, false)?);
                }
                values.insert(pn("handle_start"), Value::Point(*start_handle));
                values.insert(pn("handle_end"), Value::Point(*end_handle));
                values.insert(pn("via"), Value::RefList(via_ids));
                SegmentShape::Spline
            }
        };
        values.insert(pn("shape"), Value::Choice(shape.as_str().to_owned()));
        segments.push(tx.insert(&kinds.segment, values)?);
    }
    let values = ParamValues::from([
        (pn("segments"), Value::RefList(segments)),
        (pn("closed"), Value::Bool(desc.closed)),
        (pn("role"), Value::Choice(desc.role.as_str().to_owned())),
    ]);
    Ok(tx.insert(&kinds.contour, values)?)
}

/// Inserts the outline (its role forced to outline and closed), each internal contour and the
/// piece, and returns the piece. It does not validate the result.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::{
///     ContourDesc, EdgeDesc, NodeDesc, PieceDesc, insert_piece,
/// };
/// use seamwright_doc::pattern::ContourRole;
/// use seamwright_doc::{Editor, Message};
///
/// let registry = builtin_registry().unwrap();
/// let mut editor = Editor::new(registry.catalog().clone());
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let outline = ContourDesc {
///     role: ContourRole::Outline,
///     closed: true,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0), node(0.0, 10.0)],
/// };
/// let piece = PieceDesc { name: "Front".into(), outline, internals: Vec::new() };
/// let label = Message::parse("pattern.create_rectangle").unwrap();
/// editor.edit(&label, None, |tx| insert_piece(tx, &piece)).unwrap();
/// assert_eq!(editor.document().len(), 8);
/// ```
pub fn insert_piece(tx: &mut Transaction<'_>, desc: &PieceDesc) -> Result<ObjectId, CommandError> {
    let kinds = PatternKinds::new();
    let outline = ContourDesc {
        role: ContourRole::Outline,
        closed: true,
        nodes: desc.outline.nodes.clone(),
    };
    let outline = insert_contour(tx, &outline)?;
    let mut internals = Vec::with_capacity(desc.internals.len());
    for internal in &desc.internals {
        internals.push(insert_contour(tx, internal)?);
    }
    let values = ParamValues::from([
        (pn("name"), Value::Text(desc.name.clone())),
        (pn("outline"), Value::Ref(Some(outline))),
        (pn("internals"), Value::RefList(internals)),
    ]);
    Ok(tx.insert(&kinds.piece, values)?)
}

/// The object `id` of `doc`, or the error for a reference to nothing.
pub(super) fn object(
    doc: &Document,
    id: ObjectId,
) -> Result<&seamwright_doc::Object, PatternError> {
    doc.object(id).ok_or(PatternError::MissingObject(id))
}

/// The position and smooth flag of the point object `id`.
pub(super) fn read_point(doc: &Document, id: ObjectId) -> Result<PointView, PatternError> {
    PointView::read(object(doc, id)?)
}

/// The edge that describes the segment `segment`.
fn read_edge(doc: &Document, segment: &SegmentView) -> Result<EdgeDesc, PatternError> {
    Ok(match segment.shape {
        SegmentShape::Line => EdgeDesc::Line,
        SegmentShape::Bezier => EdgeDesc::Bezier {
            handle_start: segment.handle_start,
            handle_end: segment.handle_end,
        },
        SegmentShape::Conic => EdgeDesc::Conic {
            control: segment.handle_start,
            weight: segment.weight,
        },
        SegmentShape::Spline => {
            let mut via = Vec::with_capacity(segment.via.len());
            for id in &segment.via {
                via.push(read_point(doc, *id)?.at);
            }
            EdgeDesc::Spline {
                via,
                start_handle: segment.handle_start,
                end_handle: segment.handle_end,
            }
        }
    })
}

/// The description of the contour `contour`: the inverse of [`insert_contour`]. A contour with
/// no segments, or whose segments do not join end to start, is an error.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::{
///     ContourDesc, EdgeDesc, NodeDesc, insert_contour, read_contour,
/// };
/// use seamwright_doc::pattern::ContourRole;
/// use seamwright_doc::{Editor, Message};
///
/// let registry = builtin_registry().unwrap();
/// let mut editor = Editor::new(registry.catalog().clone());
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let desc = ContourDesc {
///     role: ContourRole::Internal,
///     closed: false,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0)],
/// };
/// let label = Message::parse("pattern.create_rectangle").unwrap();
/// let id = editor.edit(&label, None, |tx| insert_contour(tx, &desc)).unwrap();
/// assert_eq!(read_contour(editor.document(), id).unwrap(), desc);
/// ```
pub fn read_contour(doc: &Document, contour: ObjectId) -> Result<ContourDesc, PatternError> {
    let view = ContourView::read(object(doc, contour)?)?;
    if view.segments.is_empty() {
        return Err(PatternError::EmptyContour(contour));
    }
    let mut segments = Vec::with_capacity(view.segments.len());
    for id in &view.segments {
        segments.push(SegmentView::read(object(doc, *id)?)?);
    }
    for (index, (previous, next)) in segments.iter().zip(segments.iter().skip(1)).enumerate() {
        if previous.end != next.start {
            return Err(PatternError::BrokenChain { contour, index });
        }
    }
    if let (true, Some(first), Some(last)) = (view.closed, segments.first(), segments.last())
        && last.end != first.start
    {
        return Err(PatternError::BrokenChain {
            contour,
            index: segments.len() - 1,
        });
    }
    let mut nodes = Vec::with_capacity(segments.len() + 1);
    for segment in &segments {
        let point = read_point(doc, segment.start)?;
        nodes.push(NodeDesc {
            at: point.at,
            smooth: point.smooth,
            edge: read_edge(doc, segment)?,
        });
    }
    if !view.closed
        && let Some(last) = segments.last()
    {
        let point = read_point(doc, last.end)?;
        nodes.push(NodeDesc {
            at: point.at,
            smooth: point.smooth,
            edge: EdgeDesc::Line,
        });
    }
    Ok(ContourDesc {
        role: view.role,
        closed: view.closed,
        nodes,
    })
}

/// The description of the piece `piece`: the inverse of [`insert_piece`]. Inserting the result
/// gives a piece whose geometry equals the original's up to object ids.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::{
///     ContourDesc, EdgeDesc, NodeDesc, PieceDesc, insert_piece, read_piece,
/// };
/// use seamwright_doc::pattern::ContourRole;
/// use seamwright_doc::{Editor, Message};
///
/// let registry = builtin_registry().unwrap();
/// let mut editor = Editor::new(registry.catalog().clone());
/// let node = |x, y| NodeDesc { at: DVec2::new(x, y), smooth: false, edge: EdgeDesc::Line };
/// let outline = ContourDesc {
///     role: ContourRole::Outline,
///     closed: true,
///     nodes: vec![node(0.0, 0.0), node(10.0, 0.0), node(0.0, 10.0)],
/// };
/// let desc = PieceDesc { name: "Front".into(), outline, internals: Vec::new() };
/// let label = Message::parse("pattern.create_rectangle").unwrap();
/// let id = editor.edit(&label, None, |tx| insert_piece(tx, &desc)).unwrap();
/// assert_eq!(read_piece(editor.document(), id).unwrap(), desc);
/// ```
pub fn read_piece(doc: &Document, piece: ObjectId) -> Result<PieceDesc, PatternError> {
    let view = PieceView::read(object(doc, piece)?)?;
    let outline = read_contour(doc, view.outline)?;
    let mut internals = Vec::with_capacity(view.internals.len());
    for id in &view.internals {
        internals.push(read_contour(doc, *id)?);
    }
    Ok(PieceDesc {
        name: view.name,
        outline,
        internals,
    })
}

/// Builds the geometry of `doc` and refuses with the first error issue of any piece in
/// `pieces`. A listed piece that is missing from the geometry with no issue gives
/// `PatternError::MissingObject`. Commands call this last, inside their edit, so a refusal rolls
/// the run back.
///
/// # Examples
///
/// ```
/// use std::collections::BTreeSet;
///
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::check_pieces;
/// use seamwright_doc::Editor;
///
/// let registry = builtin_registry().unwrap();
/// let editor = Editor::new(registry.catalog().clone());
/// let geometry = check_pieces(editor.document(), &BTreeSet::new()).unwrap();
/// assert!(geometry.pieces().is_empty());
/// ```
pub fn check_pieces(
    doc: &Document,
    pieces: &BTreeSet<ObjectId>,
) -> Result<PatternGeometry, CommandError> {
    let geometry = PatternGeometry::build(doc);
    for &piece in pieces {
        let refusal = geometry
            .issues_for(piece)
            .find(|issue| issue.severity == Severity::Error);
        if let Some(issue) = refusal {
            return Err(issue.error.clone().into());
        }
        if geometry.piece(piece).is_none() {
            return Err(PatternError::MissingObject(piece).into());
        }
    }
    Ok(geometry)
}

/// The offsets in millimetres of `count` copies of a piece that is `extent` mm wide along the
/// direction `angle` (radians, counter-clockwise from +x). Copy `k` sits at
/// `k × (extent + interval)` mm along that direction, so `interval` mm of space separates
/// neighbours.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::replica_offsets;
///
/// let offsets = replica_offsets(100.0, 3, 10.0, 0.0);
/// assert_eq!(offsets.len(), 3);
/// assert!((offsets[2].x - 220.0).abs() < 1e-9);
/// ```
pub fn replica_offsets(extent: f64, count: usize, interval: f64, angle: f64) -> Vec<DVec2> {
    let step = DVec2::from_angle(angle) * (extent + interval);
    (0..count).map(|k| step * k as f64).collect()
}

/// The exact width of `path` in millimetres, measured along the unit direction at `angle`
/// radians: the x extent of the path rotated by `-angle`, from exact curve bounds.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::extent_along;
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let line = |a: DVec2, b: DVec2| Curve::Line(LineSeg::new(a, b).unwrap());
/// let (a, b, c) = (DVec2::ZERO, DVec2::new(100.0, 0.0), DVec2::new(100.0, 50.0));
/// let path = Path::new(vec![line(a, b), line(b, c), line(c, a)], true).unwrap();
/// assert!((extent_along(&path, 0.0) - 100.0).abs() < 1e-9);
/// ```
pub fn extent_along(path: &Path, angle: f64) -> f64 {
    path.transformed(&rotation_about(DVec2::ZERO, -angle))
        .bounds()
        .size()
        .x
}

/// The geometry of the active document.
pub(super) fn active_geometry(
    context: &CommandContext<'_>,
) -> Result<PatternGeometry, CommandError> {
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    Ok(PatternGeometry::build(open.editor().document()))
}

/// The name of the parameter that names the piece a command works on.
const PIECE: &str = "piece";

/// The name of the locked flag every pattern kind carries.
const LOCKED: &str = "locked";

/// The distance in millimetres within which a point of a hole counts as on the outline, and the
/// flattening tolerance of the contour points that are tested.
const ON_OUTLINE_MM: f64 = 0.01;

/// The objects a command works on: the ids listed in the parameter `name` (a reference list or a
/// single reference), or the active selection when the parameter is empty or absent. With neither,
/// the result is `NothingSelected`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::targets;
/// use seamwright_cmd::{CommandDef, CommandId};
///
/// let id = CommandId::parse("pattern.example").unwrap();
/// let command = CommandDef::new(id, "Example", |context, params| {
///     let objects = targets(context, params, "objects")?;
///     assert!(!objects.is_empty());
///     Ok(())
/// });
/// assert_eq!(command.label, "Example");
/// ```
pub fn targets(
    cx: &CommandContext<'_>,
    params: &ParamValues,
    name: &str,
) -> Result<Vec<ObjectId>, CommandError> {
    let listed = match params.get(&pn(name)) {
        Some(Value::RefList(ids)) => ids.clone(),
        Some(Value::Ref(Some(id))) => vec![*id],
        _ => Vec::new(),
    };
    if !listed.is_empty() {
        return Ok(listed);
    }
    let selected = cx
        .session()
        .active_document()
        .map(|open| open.selection().ids().to_vec())
        .unwrap_or_default();
    if selected.is_empty() {
        return Err(PatternError::NothingSelected.into());
    }
    Ok(selected)
}

/// The piece a command adds to or edits: the `piece` parameter when it names a piece, else the
/// piece that owns the selection's primary object. A parameter that names no piece, a selection
/// that is empty or owned by no piece, gives `NoPiece`; a locked piece gives `Locked`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::target_piece;
/// use seamwright_cmd::{CommandDef, CommandId};
///
/// let id = CommandId::parse("pattern.example").unwrap();
/// let command = CommandDef::new(id, "Example", |context, params| {
///     let _piece = target_piece(context, params)?;
///     Ok(())
/// });
/// assert_eq!(command.label, "Example");
/// ```
pub fn target_piece(
    cx: &CommandContext<'_>,
    params: &ParamValues,
) -> Result<ObjectId, CommandError> {
    let open = cx
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    let geometry = PatternGeometry::build(open.editor().document());
    let piece = match params.get(&pn(PIECE)) {
        Some(Value::Ref(Some(id))) => *id,
        _ => {
            let primary = open.selection().primary().ok_or(PatternError::NoPiece)?;
            geometry.owner(primary).ok_or(PatternError::NoPiece)?.piece
        }
    };
    if geometry.piece(piece).is_none() {
        return Err(PatternError::NoPiece.into());
    }
    if geometry.is_locked(piece) {
        return Err(PatternError::Locked(piece).into());
    }
    Ok(piece)
}

/// Refuses with `Locked` for the first of `objects` that is locked or owned by a locked piece
/// or contour. An object the geometry does not hold counts as locked when its own `locked` flag
/// is set.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::ensure_unlocked;
/// use seamwright_doc::Editor;
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let registry = builtin_registry().unwrap();
/// let editor = Editor::new(registry.catalog().clone());
/// let geometry = PatternGeometry::build(editor.document());
/// assert!(ensure_unlocked(&geometry, editor.document(), &[]).is_ok());
/// ```
pub fn ensure_unlocked(
    geom: &PatternGeometry,
    doc: &Document,
    objects: &[ObjectId],
) -> Result<(), PatternError> {
    for &id in objects {
        let flagged = doc
            .object(id)
            .and_then(|object| object.value(&pn(LOCKED)))
            .is_some_and(|value| *value == Value::Bool(true));
        if flagged || geom.is_locked(id) {
            return Err(PatternError::Locked(id));
        }
    }
    Ok(())
}

/// The ids of the points that moving `objects` moves: a piece gives every vertex and via of its
/// outline and kept internal contours, a contour its vertices and vias, a segment its end points and
/// vias, and a point itself. A guide gives none, and an id the geometry does not hold gives none.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::resolve_points;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let geometry = PatternGeometry::build(&Document::new());
/// assert!(resolve_points(&geometry, &[]).is_empty());
/// ```
pub fn resolve_points(geom: &PatternGeometry, objects: &[ObjectId]) -> BTreeSet<ObjectId> {
    let mut points = BTreeSet::new();
    for &object in objects {
        if let Some(piece) = geom.piece(object) {
            contour_points(&piece.outline, &mut points);
            for internal in &piece.internals {
                contour_points(internal, &mut points);
            }
        } else if let Some(contour) = geom.contour(object) {
            contour_points(contour, &mut points);
        } else if let Some(edge) = geom.edge(object) {
            edge_points(edge, &mut points);
        } else if geom.point(object).is_some() {
            points.insert(object);
        }
    }
    points
}

/// Adds the end points and via points of every edge of `contour` to `points`.
fn contour_points(contour: &ContourGeom, points: &mut BTreeSet<ObjectId>) {
    for edge in &contour.edges {
        edge_points(edge, points);
    }
}

/// Adds the end points and via points of `edge` to `points`.
fn edge_points(edge: &EdgeGeom, points: &mut BTreeSet<ObjectId>) {
    points.extend([edge.start, edge.end]);
    points.extend(edge.via.iter().copied());
}

/// Maps the position of every point of `points` through `affine`, and the handles at the end
/// points of segments of the kept pieces that are in `points` through the linear part of
/// `affine`. A handle is an offset, so a translation changes no handle and a zero handle stays
/// zero. A value that does not change is not written.
///
/// # Errors
///
/// A point or segment that cannot be read gives the matching `PatternError`.
///
/// # Examples
///
/// ```
/// use std::collections::BTreeSet;
///
/// use glam::{DAffine2, DVec2};
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::transform_points;
/// use seamwright_cmd::CommandError;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::{Editor, Message};
///
/// let registry = builtin_registry().unwrap();
/// let mut editor = Editor::new(registry.catalog().clone());
/// let geometry = PatternGeometry::build(editor.document());
/// let label = Message::parse("pattern.move").unwrap();
/// let moved = editor.edit(&label, None, |tx| -> Result<(), CommandError> {
///     let shift = DAffine2::from_translation(DVec2::new(1.0, 0.0));
///     transform_points(tx, &geometry, &BTreeSet::new(), &shift)
/// });
/// assert!(moved.is_ok());
/// ```
pub fn transform_points(
    tx: &mut Transaction<'_>,
    geom: &PatternGeometry,
    points: &BTreeSet<ObjectId>,
    affine: &DAffine2,
) -> Result<(), CommandError> {
    let at = pn("at");
    for &id in points {
        let view = read_point(tx.document(), id)?;
        let moved = affine.transform_point2(view.at);
        if moved != view.at {
            tx.set(id, &at, Value::Point(moved))?;
        }
    }
    let (handle_start, handle_end) = (pn("handle_start"), pn("handle_end"));
    let contours = geom
        .pieces()
        .iter()
        .flat_map(|piece| std::iter::once(&piece.outline).chain(piece.internals.iter()));
    for edge in contours.flat_map(|contour| contour.edges.iter()) {
        let start = points.contains(&edge.start);
        let end = points.contains(&edge.end);
        if !start && !end {
            continue;
        }
        let view = SegmentView::read(object(tx.document(), edge.segment)?)?;
        if start {
            let turned = affine.matrix2 * view.handle_start;
            if turned != view.handle_start {
                tx.set(edge.segment, &handle_start, Value::Point(turned))?;
            }
        }
        if end {
            let turned = affine.matrix2 * view.handle_end;
            if turned != view.handle_end {
                tx.set(edge.segment, &handle_end, Value::Point(turned))?;
            }
        }
    }
    Ok(())
}

/// The union of the exact bounds of `objects` in millimetres: a piece's bounds, a contour's path
/// bounds, the bounds of the curves of a segment, a point's position and a guide's origin. An
/// id the geometry does not hold adds nothing; `None` when no object adds a box.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::objects_bounds;
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let geometry = PatternGeometry::build(&Document::new());
/// assert!(objects_bounds(&geometry, &[]).is_none());
/// ```
pub fn objects_bounds(geom: &PatternGeometry, objects: &[ObjectId]) -> Option<Aabb> {
    let boxes = objects
        .iter()
        .filter_map(|&object| object_bounds(geom, object));
    boxes.reduce(Aabb::union)
}

/// The exact bounds of the single object `object`, or `None` when the geometry holds no
/// position for it.
fn object_bounds(geom: &PatternGeometry, object: ObjectId) -> Option<Aabb> {
    if let Some(piece) = geom.piece(object) {
        return Some(piece.bounds);
    }
    if let Some(contour) = geom.contour(object) {
        return Some(contour.path.bounds());
    }
    if let Some(edge) = geom.edge(object) {
        let contour = geom
            .owner(object)?
            .contour
            .and_then(|id| geom.contour(id))?;
        let curves = contour.path.curves().get(edge.curves.clone())?;
        return curves
            .iter()
            .map(|curve| curve.bounds())
            .reduce(Aabb::union);
    }
    if let Some(at) = geom.point(object) {
        return Aabb::from_points([at]);
    }
    geom.guides()
        .iter()
        .find(|guide| guide.id == object)
        .and_then(|guide| Aabb::from_points([guide.origin]))
}

/// Which part of the outline's bounding box a distance is measured from, horizontally.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::HorizontalFrom;
///
/// assert_ne!(HorizontalFrom::Left, HorizontalFrom::Right);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalFrom {
    /// The left edge of the bounds.
    Left,
    /// The centre of the bounds.
    Centre,
    /// The right edge of the bounds.
    Right,
}

/// Which part of the outline's bounding box a distance is measured from, vertically.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::VerticalFrom;
///
/// assert_ne!(VerticalFrom::Top, VerticalFrom::Bottom);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalFrom {
    /// The top edge of the bounds (largest y).
    Top,
    /// The centre of the bounds.
    Centre,
    /// The bottom edge of the bounds (smallest y).
    Bottom,
}

/// Where a shape goes inside an outline: a distance in millimetres from a part of the outline's
/// bounds, in each direction.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::pattern::ops::{HorizontalFrom, Placement, VerticalFrom};
///
/// let placement = Placement {
///     horizontal_from: HorizontalFrom::Left,
///     horizontal_distance: 10.0,
///     vertical_from: VerticalFrom::Top,
///     vertical_distance: 10.0,
/// };
/// assert_eq!(placement.horizontal_distance, 10.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The part of the outline bounds the horizontal distance starts from.
    pub horizontal_from: HorizontalFrom,
    /// The horizontal distance in millimetres, positive toward +x for `Left` and `Centre` and
    /// toward -x for `Right`.
    pub horizontal_distance: f64,
    /// The part of the outline bounds the vertical distance starts from.
    pub vertical_from: VerticalFrom,
    /// The vertical distance in millimetres, positive toward -y for `Top` and toward +y for
    /// `Bottom` and `Centre`.
    pub vertical_distance: f64,
}

/// The translation in millimetres that moves `shape` to `placement` inside `outline`. `Left`
/// puts the shape's left edge at `outline.min.x + distance`, `Right` its right edge at
/// `outline.max.x - distance`, `Top` its top edge at `outline.max.y - distance`, `Bottom` its
/// bottom edge at `outline.min.y + distance`, and `Centre` its centre at the outline's centre plus
/// `distance` along the axis.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::builtin::pattern::ops::{HorizontalFrom, Placement, VerticalFrom, place_inside};
/// use seamwright_geom::Aabb;
///
/// let outline = Aabb { min: DVec2::ZERO, max: DVec2::new(200.0, 100.0) };
/// let shape = Aabb { min: DVec2::ZERO, max: DVec2::new(20.0, 10.0) };
/// let placement = Placement {
///     horizontal_from: HorizontalFrom::Left,
///     horizontal_distance: 10.0,
///     vertical_from: VerticalFrom::Top,
///     vertical_distance: 10.0,
/// };
/// assert_eq!(place_inside(&outline, &shape, &placement), DVec2::new(10.0, 80.0));
/// ```
pub fn place_inside(outline: &Aabb, shape: &Aabb, placement: &Placement) -> DVec2 {
    let x = match placement.horizontal_from {
        HorizontalFrom::Left => outline.min.x + placement.horizontal_distance - shape.min.x,
        HorizontalFrom::Centre => {
            outline.centre().x + placement.horizontal_distance - shape.centre().x
        }
        HorizontalFrom::Right => outline.max.x - placement.horizontal_distance - shape.max.x,
    };
    let y = match placement.vertical_from {
        VerticalFrom::Top => outline.max.y - placement.vertical_distance - shape.max.y,
        VerticalFrom::Centre => outline.centre().y + placement.vertical_distance - shape.centre().y,
        VerticalFrom::Bottom => outline.min.y + placement.vertical_distance - shape.min.y,
    };
    DVec2::new(x, y)
}

/// Refuses with `OutsideOutline(contour)` when the internal contour `contour` of `piece` has a
/// flattened point (0.01 mm tolerance) more than 0.01 mm outside the piece's closed outline. A
/// hole also fails when any such point lies within 0.01 mm of the outline. A contour the geometry
/// does not hold gives `MissingObject`.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::builtin_registry;
/// use seamwright_cmd::builtin::pattern::ops::check_inside;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_doc::{Editor, ObjectId};
///
/// let registry = builtin_registry().unwrap();
/// let editor = Editor::new(registry.catalog().clone());
/// let geometry = PatternGeometry::build(editor.document());
/// let nothing = ObjectId::from_raw(1).unwrap();
/// assert!(check_inside(&geometry, nothing, nothing).is_err());
/// ```
pub fn check_inside(
    geom: &PatternGeometry,
    piece: ObjectId,
    contour: ObjectId,
) -> Result<(), PatternError> {
    let outline = &geom
        .piece(piece)
        .ok_or(PatternError::MissingObject(piece))?
        .outline
        .path;
    let inner = geom
        .contour(contour)
        .ok_or(PatternError::MissingObject(contour))?;
    let pokes_out = geom.issues_for(piece).any(|issue| {
        issue.object == contour
            && issue.severity == Severity::Warning
            && matches!(issue.error, PatternError::OutsideOutline(_))
    });
    let touches = inner.role == ContourRole::Hole
        && inner
            .path
            .flatten(ON_OUTLINE_MM)
            .into_iter()
            .any(|p| outline.closest(p).distance <= ON_OUTLINE_MM);
    if pokes_out || touches {
        return Err(PatternError::OutsideOutline(contour));
    }
    Ok(())
}
