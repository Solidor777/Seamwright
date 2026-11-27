// SPDX-License-Identifier: GPL-3.0-only
//! The assembled geometry of every piece in a document: curves, lengths, bounds, which piece owns
//! each object, and the problems found while reading.
//!
//! The build is lenient. A piece or internal contour that cannot be read is left out and reported
//! as a [`PatternIssue`]; the rest of the document still assembles. Lengths are millimetres.

use std::collections::{BTreeMap, BTreeSet};

use glam::DVec2;
use seamwright_geom::{Aabb, Curve, Path};

use crate::pattern::{
    ContourRole, ContourView, GuideView, PatternError, PatternIssue, PatternKinds, PieceView,
    PointView, SegmentShape, SegmentView, Severity, segment_curves,
};
use crate::{Document, Object, ObjectId};

#[cfg(test)]
mod tests;

/// Flattening tolerance in millimetres for the inside-the-outline test.
const OUTSIDE_FLATTEN_TOLERANCE: f64 = 0.01;

/// Distance in millimetres within which a point counts as on the outline.
const ON_OUTLINE_DISTANCE: f64 = 0.01;

/// The parent chain of an object of a kept piece.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::Owner;
///
/// let piece = ObjectId::from_raw(1).unwrap();
/// let owner = Owner { piece, contour: None, segment: None };
/// assert_eq!(owner.piece, piece);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    /// The piece the object belongs to.
    pub piece: ObjectId,
    /// The contour the object belongs to; [`None`] only for the piece itself.
    pub contour: Option<ObjectId>,
    /// The segment the object belongs to: set for a segment and for the via points of a segment.
    pub segment: Option<ObjectId>,
}

/// One segment of a contour with the curves it draws.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{EdgeGeom, SegmentShape};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let edge = EdgeGeom {
///     segment: id(3),
///     start: id(1),
///     end: id(2),
///     via: vec![],
///     shape: SegmentShape::Line,
///     curves: 0..1,
///     length: 50.0,
/// };
/// assert_eq!(edge.curves.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeGeom {
    /// The segment object.
    pub segment: ObjectId,
    /// The point the segment starts at.
    pub start: ObjectId,
    /// The point the segment ends at.
    pub end: ObjectId,
    /// The via points of the segment, in travel order.
    pub via: Vec<ObjectId>,
    /// The shape of the segment.
    pub shape: SegmentShape,
    /// The indices into the curves of the contour path that this segment produced.
    pub curves: std::ops::Range<usize>,
    /// The exact length of those curves in millimetres.
    pub length: f64,
}

/// A contour with its resolved edges and path.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourGeom, ContourRole, EdgeGeom, SegmentShape};
/// use seamwright_geom::{Curve, LineSeg, Path};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(30.0, 40.0)).unwrap();
/// let contour = ContourGeom {
///     id: id(4),
///     role: ContourRole::Internal,
///     closed: false,
///     locked: false,
///     edges: vec![EdgeGeom {
///         segment: id(3),
///         start: id(1),
///         end: id(2),
///         via: vec![],
///         shape: SegmentShape::Line,
///         curves: 0..1,
///         length: 50.0,
///     }],
///     path: Path::new(vec![Curve::Line(line)], false).unwrap(),
/// };
/// assert_eq!(contour.vertices(), vec![id(1), id(2)]);
/// ```
#[derive(Debug, Clone)]
pub struct ContourGeom {
    /// The contour object.
    pub id: ObjectId,
    /// The part the contour plays in its piece.
    pub role: ContourRole,
    /// Whether the last edge joins back to the first.
    pub closed: bool,
    /// Whether edits to the contour are refused.
    pub locked: bool,
    /// The edges in travel order.
    pub edges: Vec<EdgeGeom>,
    /// The curves of all edges joined in travel order.
    pub path: Path,
}

impl ContourGeom {
    /// The vertex points in travel order: the start of every edge, then the end of the last edge
    /// when the contour is open.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::dvec2;
    /// use seamwright_doc::ObjectId;
    /// use seamwright_doc::pattern::{ContourGeom, ContourRole, EdgeGeom, SegmentShape};
    /// use seamwright_geom::{Curve, LineSeg, Path};
    ///
    /// let id = |n| ObjectId::from_raw(n).unwrap();
    /// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
    /// let contour = ContourGeom {
    ///     id: id(4),
    ///     role: ContourRole::Internal,
    ///     closed: false,
    ///     locked: false,
    ///     edges: vec![EdgeGeom {
    ///         segment: id(3),
    ///         start: id(1),
    ///         end: id(2),
    ///         via: vec![],
    ///         shape: SegmentShape::Line,
    ///         curves: 0..1,
    ///         length: 10.0,
    ///     }],
    ///     path: Path::new(vec![Curve::Line(line)], false).unwrap(),
    /// };
    /// assert_eq!(contour.vertices().len(), 2);
    /// ```
    pub fn vertices(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.edges.iter().map(|e| e.start).collect();
        if !self.closed {
            out.extend(self.edges.last().map(|e| e.end));
        }
        out
    }
}

/// A piece with its outline and internal contours.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{ContourGeom, ContourRole, EdgeGeom, PieceGeom, SegmentShape};
/// use seamwright_geom::{Aabb, Curve, LineSeg, Path};
///
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// let line = LineSeg::new(dvec2(0.0, 0.0), dvec2(10.0, 0.0)).unwrap();
/// let path = Path::new(vec![Curve::Line(line)], false).unwrap();
/// let outline = ContourGeom {
///     id: id(4),
///     role: ContourRole::Outline,
///     closed: false,
///     locked: false,
///     edges: vec![EdgeGeom {
///         segment: id(3),
///         start: id(1),
///         end: id(2),
///         via: vec![],
///         shape: SegmentShape::Line,
///         curves: 0..1,
///         length: 10.0,
///     }],
///     path: path.clone(),
/// };
/// let piece = PieceGeom {
///     id: id(5),
///     name: "Front".to_owned(),
///     locked: false,
///     bounds: path.bounds(),
///     outline,
///     internals: vec![],
/// };
/// assert_eq!(piece.name, "Front");
/// ```
#[derive(Debug, Clone)]
pub struct PieceGeom {
    /// The piece object.
    pub id: ObjectId,
    /// The piece's name.
    pub name: String,
    /// Whether edits to the piece are refused.
    pub locked: bool,
    /// The closed contour that bounds the piece.
    pub outline: ContourGeom,
    /// The internal and hole contours that were read without error, in piece order.
    pub internals: Vec<ContourGeom>,
    /// The box that holds the outline and every internal contour, in millimetres.
    pub bounds: Aabb,
}

/// Where a contour sits in the piece list.
#[derive(Debug, Clone, Copy)]
struct Slot {
    /// The index into the piece list.
    piece: usize,
    /// The index into the piece's internal contours; [`None`] for the outline.
    internal: Option<usize>,
}

/// A contour read without error, with the objects it claims.
struct Built {
    /// The assembled contour.
    geom: ContourGeom,
    /// Every object the contour owns, with the segment it belongs to, if any.
    owners: BTreeMap<ObjectId, Option<ObjectId>>,
    /// The position in millimetres of every point of the contour.
    points: BTreeMap<ObjectId, DVec2>,
    /// The contour, segments and points of the contour that have `locked` set.
    locked: BTreeSet<ObjectId>,
}

/// The geometry of every readable piece of a document, with ownership and issues.
///
/// Built by [`PatternGeometry::build`], which never fails: what cannot be read is left out and
/// listed in [`PatternGeometry::issues`].
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
///
/// let geometry = PatternGeometry::build(&Document::new());
/// assert!(geometry.pieces().is_empty() && geometry.issues().is_empty());
/// ```
#[derive(Debug, Clone, Default)]
pub struct PatternGeometry {
    /// Kept pieces in ascending id order.
    pieces: Vec<PieceGeom>,
    /// Every guide that was read.
    guides: Vec<GuideView>,
    /// Every problem found.
    issues: Vec<PatternIssue>,
    /// The piece each issue belongs to, parallel to `issues`.
    issue_pieces: Vec<Option<ObjectId>>,
    /// The position of every point of a kept piece, in millimetres.
    points: BTreeMap<ObjectId, DVec2>,
    /// The owner of every object of a kept piece.
    owners: BTreeMap<ObjectId, Owner>,
    /// Where each kept contour sits.
    contours: BTreeMap<ObjectId, Slot>,
    /// Where each kept segment sits: its contour and its index in the contour's edges.
    edges: BTreeMap<ObjectId, (Slot, usize)>,
    /// Every kept piece, contour, segment and point, and every guide, that has `locked` set.
    locked: BTreeSet<ObjectId>,
}

/// Looks up `id` in `doc`.
fn object(doc: &Document, id: ObjectId) -> Result<&Object, PatternError> {
    doc.object(id).ok_or(PatternError::MissingObject(id))
}

/// Reads the point object `id`. A point that an earlier piece or contour claimed is refused.
fn read_point(
    doc: &Document,
    claimed: &BTreeSet<ObjectId>,
    id: ObjectId,
) -> Result<PointView, PatternError> {
    if claimed.contains(&id) {
        return Err(PatternError::OwnedTwice(id));
    }
    PointView::read(object(doc, id)?)
}

/// Assembles the contour `view` whose objects no earlier piece or contour claimed.
///
/// Checks run in this order: ownership of the contour, emptiness, readable and unshared
/// segments, the chain, readable points, then the curves and the path.
fn read_contour(
    doc: &Document,
    claimed: &BTreeSet<ObjectId>,
    view: &ContourView,
) -> Result<Built, PatternError> {
    let id = view.id;
    if claimed.contains(&id) {
        return Err(PatternError::OwnedTwice(id));
    }
    if view.segments.is_empty() {
        return Err(PatternError::EmptyContour(id));
    }
    let mut seen = BTreeSet::new();
    let mut segments = Vec::with_capacity(view.segments.len());
    for segment in &view.segments {
        if claimed.contains(segment) || !seen.insert(*segment) {
            return Err(PatternError::OwnedTwice(*segment));
        }
        segments.push(SegmentView::read(object(doc, *segment)?)?);
    }
    for (index, pair) in segments.windows(2).enumerate() {
        if pair[0].end != pair[1].start {
            return Err(PatternError::BrokenChain { contour: id, index });
        }
    }
    if let (true, Some(first), Some(last)) = (view.closed, segments.first(), segments.last())
        && last.end != first.start
    {
        return Err(PatternError::BrokenChain {
            contour: id,
            index: segments.len() - 1,
        });
    }
    let mut owners: BTreeMap<ObjectId, Option<ObjectId>> = BTreeMap::new();
    owners.insert(id, None);
    let mut points = BTreeMap::new();
    let mut locked = BTreeSet::new();
    if view.locked {
        locked.insert(id);
    }
    let mut curves: Vec<Curve> = Vec::new();
    let mut edges = Vec::with_capacity(segments.len());
    for segment in &segments {
        let start = read_point(doc, claimed, segment.start)?;
        let end = read_point(doc, claimed, segment.end)?;
        let mut vias = Vec::with_capacity(segment.via.len());
        for via in &segment.via {
            vias.push(read_point(doc, claimed, *via)?);
        }
        let ends = [(segment.start, &start), (segment.end, &end)];
        for (point, view) in ends
            .into_iter()
            .chain(segment.via.iter().copied().zip(&vias))
        {
            points.insert(point, view.at);
            if view.locked {
                locked.insert(point);
            }
        }
        if segment.locked {
            locked.insert(segment.id);
        }
        let (start, end) = (start.at, end.at);
        let vias: Vec<DVec2> = vias.iter().map(|v| v.at).collect();
        owners.insert(segment.id, Some(segment.id));
        for via in &segment.via {
            owners.entry(*via).or_insert(Some(segment.id));
        }
        owners.insert(segment.start, None);
        owners.insert(segment.end, None);
        let produced =
            segment_curves(segment, start, end, &vias).map_err(|error| PatternError::Geometry {
                object: segment.id,
                error,
            })?;
        let first = curves.len();
        curves.extend(produced);
        let range = first..curves.len();
        let length = curves[range.clone()].iter().map(Curve::length).sum();
        edges.push(EdgeGeom {
            segment: segment.id,
            start: segment.start,
            end: segment.end,
            via: segment.via.clone(),
            shape: segment.shape,
            curves: range,
            length,
        });
    }
    let path = Path::new(curves, view.closed)
        .map_err(|error| PatternError::Geometry { object: id, error })?;
    Ok(Built {
        geom: ContourGeom {
            id,
            role: view.role,
            closed: view.closed,
            locked: view.locked,
            edges,
            path,
        },
        owners,
        points,
        locked,
    })
}

/// Whether any flattened point of `inner` lies outside the closed path `outline`; a point within
/// `ON_OUTLINE_DISTANCE` of the outline counts as on it.
fn pokes_out(outline: &Path, inner: &Path) -> bool {
    inner
        .flatten(OUTSIDE_FLATTEN_TOLERANCE)
        .into_iter()
        .any(|p| !outline.contains(p) && outline.closest(p).distance > ON_OUTLINE_DISTANCE)
}

/// The state of one build.
struct Builder<'a> {
    /// The document being read.
    doc: &'a Document,
    /// The result so far.
    out: PatternGeometry,
    /// Every object owned by a kept piece or kept contour so far.
    claimed: BTreeSet<ObjectId>,
}

impl Builder<'_> {
    /// Records an issue for `object`, filed under `piece`.
    fn issue(
        &mut self,
        piece: Option<ObjectId>,
        object: ObjectId,
        error: PatternError,
        severity: Severity,
    ) {
        self.out.issues.push(PatternIssue {
            object,
            error,
            severity,
        });
        self.out.issue_pieces.push(piece);
    }

    /// Marks the objects of `built` as owned.
    fn claim(&mut self, built: &Built) {
        self.claimed.extend(built.owners.keys().copied());
    }

    /// Reads the internal contour `id`: the contour and whether it pokes out of `outline`.
    fn read_internal(&self, id: ObjectId, outline: &Path) -> Result<(Built, bool), PatternError> {
        let view = ContourView::read(object(self.doc, id)?)?;
        match view.role {
            ContourRole::Outline => {
                return Err(PatternError::BadValue {
                    object: id,
                    param: "role",
                });
            }
            ContourRole::Hole if !view.closed => return Err(PatternError::OpenHole(id)),
            ContourRole::Hole | ContourRole::Internal => {}
        }
        let built = read_contour(self.doc, &self.claimed, &view)?;
        let outside = pokes_out(outline, &built.geom.path);
        Ok((built, outside))
    }

    /// Adds the contour `built` of the piece `piece`, stored at the piece index `index` and the
    /// internal index `internal`, to the lookup tables and returns its geometry.
    fn register(
        &mut self,
        piece: ObjectId,
        index: usize,
        internal: Option<usize>,
        built: Built,
    ) -> ContourGeom {
        let slot = Slot {
            piece: index,
            internal,
        };
        let contour = built.geom.id;
        self.out.contours.insert(contour, slot);
        for (at, edge) in built.geom.edges.iter().enumerate() {
            self.out.edges.insert(edge.segment, (slot, at));
        }
        for (object, segment) in built.owners {
            self.out.owners.insert(
                object,
                Owner {
                    piece,
                    contour: Some(contour),
                    segment,
                },
            );
        }
        self.out.points.extend(built.points);
        self.out.locked.extend(built.locked);
        built.geom
    }

    /// Reads one piece and files it, or returns why it was left out.
    fn add_piece(&mut self, view: &PieceView) -> Result<(), PatternError> {
        let outline_view = ContourView::read(object(self.doc, view.outline)?)?;
        if outline_view.role != ContourRole::Outline {
            return Err(PatternError::NotAnOutline(outline_view.id));
        }
        if !outline_view.closed {
            return Err(PatternError::OpenOutline(outline_view.id));
        }
        let outline = read_contour(self.doc, &self.claimed, &outline_view)?;
        self.claim(&outline);
        let mut internals = Vec::new();
        for id in &view.internals {
            match self.read_internal(*id, &outline.geom.path) {
                Ok((built, outside)) => {
                    self.claim(&built);
                    if outside {
                        self.issue(
                            Some(view.id),
                            *id,
                            PatternError::OutsideOutline(*id),
                            Severity::Warning,
                        );
                    }
                    internals.push(built);
                }
                Err(error) => self.issue(Some(view.id), *id, error, Severity::Error),
            }
        }
        let bounds = internals.iter().fold(outline.geom.path.bounds(), |b, c| {
            b.union(c.geom.path.bounds())
        });
        let index = self.out.pieces.len();
        if view.locked {
            self.out.locked.insert(view.id);
        }
        self.out.owners.insert(
            view.id,
            Owner {
                piece: view.id,
                contour: None,
                segment: None,
            },
        );
        let outline = self.register(view.id, index, None, outline);
        let internals = internals
            .into_iter()
            .enumerate()
            .map(|(i, built)| self.register(view.id, index, Some(i), built))
            .collect();
        self.out.pieces.push(PieceGeom {
            id: view.id,
            name: view.name.clone(),
            locked: view.locked,
            outline,
            internals,
            bounds,
        });
        Ok(())
    }
}

impl PatternGeometry {
    /// Assembles every `pattern.piece` of `doc` in ascending id order and reads every
    /// `pattern.guide`.
    ///
    /// A piece with an unreadable outline, or whose objects another piece already owns, is left
    /// out with an error issue filed under its id. An internal contour with an error is left out
    /// with an error issue whose object is the contour. An internal contour that has a point
    /// outside the outline is kept with a warning.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::sync::Arc;
    /// # use glam::dvec2;
    /// # use seamwright_doc::{Catalog, EditError, Editor, Message, Namespace, ParamName, ParamValues, SectionSchema, Value};
    /// # use seamwright_doc::pattern::{NAMESPACE, SECTION_VERSION, PatternKinds, PatternGeometry, kind_schemas};
    /// # let mut catalog = Catalog::new();
    /// # catalog.add_section(SectionSchema::new(Namespace::new(NAMESPACE).unwrap(), SECTION_VERSION)).unwrap();
    /// # for kind in kind_schemas() { catalog.add_kind(kind).unwrap(); }
    /// # let mut editor = Editor::new(Arc::new(catalog));
    /// # let kinds = PatternKinds::new();
    /// # let label = Message::parse("pattern.edit").unwrap();
    /// # let name = |text: &str| ParamName::new(text).unwrap();
    /// let ids = editor.edit(&label, None, |tx| {
    ///     let a = tx.insert(&kinds.point, ParamValues::from([(name("at"), Value::Point(dvec2(0.0, 0.0)))]))?;
    ///     let b = tx.insert(&kinds.point, ParamValues::from([(name("at"), Value::Point(dvec2(30.0, 40.0)))]))?;
    ///     let edge = |from, to| ParamValues::from([
    ///         (name("start"), Value::Ref(Some(from))),
    ///         (name("end"), Value::Ref(Some(to))),
    ///     ]);
    ///     let s1 = tx.insert(&kinds.segment, edge(a, b))?;
    ///     let s2 = tx.insert(&kinds.segment, edge(b, a))?;
    ///     let contour = tx.insert(&kinds.contour, ParamValues::from([(name("segments"), Value::RefList(vec![s1, s2]))]))?;
    ///     let piece = tx.insert(&kinds.piece, ParamValues::from([(name("outline"), Value::Ref(Some(contour)))]))?;
    ///     Ok::<_, EditError>((piece, a))
    /// }).unwrap();
    /// let geometry = PatternGeometry::build(editor.document());
    /// assert!(geometry.issues().is_empty());
    /// assert_eq!(geometry.piece(ids.0).unwrap().outline.path.length(), 100.0);
    /// assert_eq!(geometry.point(ids.1), Some(dvec2(0.0, 0.0)));
    /// ```
    pub fn build(doc: &Document) -> PatternGeometry {
        let mut builder = Builder {
            doc,
            out: PatternGeometry::default(),
            claimed: BTreeSet::new(),
        };
        let kinds = PatternKinds::new();
        for object in doc.objects_of_kind(&kinds.guide) {
            match GuideView::read(object) {
                Ok(guide) => {
                    if guide.locked {
                        builder.out.locked.insert(guide.id);
                    }
                    builder.out.guides.push(guide);
                }
                Err(error) => builder.issue(None, object.id(), error, Severity::Error),
            }
        }
        for object in doc.objects_of_kind(&kinds.piece) {
            let id = object.id();
            let result = PieceView::read(object).and_then(|view| builder.add_piece(&view));
            if let Err(error) = result {
                builder.issue(Some(id), id, error, Severity::Error);
            }
        }
        builder.out
    }

    /// The kept pieces in ascending id order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Document;
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// assert!(PatternGeometry::build(&Document::new()).pieces().is_empty());
    /// ```
    pub fn pieces(&self) -> &[PieceGeom] {
        &self.pieces
    }

    /// The kept piece `id`, or [`None`] when it is not a kept piece.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(geometry.piece(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn piece(&self, id: ObjectId) -> Option<&PieceGeom> {
        self.pieces
            .binary_search_by_key(&id, |p| p.id)
            .ok()
            .map(|i| &self.pieces[i])
    }

    /// The kept contour `id`, outline or internal.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(geometry.contour(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn contour(&self, id: ObjectId) -> Option<&ContourGeom> {
        let slot = self.contours.get(&id)?;
        let piece = self.pieces.get(slot.piece)?;
        match slot.internal {
            None => Some(&piece.outline),
            Some(i) => piece.internals.get(i),
        }
    }

    /// The edge of the kept segment `segment`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(geometry.edge(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn edge(&self, segment: ObjectId) -> Option<&EdgeGeom> {
        let (slot, at) = self.edges.get(&segment)?;
        let piece = self.pieces.get(slot.piece)?;
        let contour = match slot.internal {
            None => &piece.outline,
            Some(i) => piece.internals.get(i)?,
        };
        contour.edges.get(*at)
    }

    /// The position in millimetres of a point of a kept piece.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(geometry.point(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn point(&self, id: ObjectId) -> Option<DVec2> {
        self.points.get(&id).copied()
    }

    /// The owner of a piece, contour, segment or point of a kept piece.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(geometry.owner(ObjectId::from_raw(1).unwrap()).is_none());
    /// ```
    pub fn owner(&self, id: ObjectId) -> Option<Owner> {
        self.owners.get(&id).copied()
    }

    /// Every guide that was read, in ascending id order.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Document;
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// assert!(PatternGeometry::build(&Document::new()).guides().is_empty());
    /// ```
    pub fn guides(&self) -> &[GuideView] {
        &self.guides
    }

    /// Every issue found, in the order found.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Document;
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// assert!(PatternGeometry::build(&Document::new()).issues().is_empty());
    /// ```
    pub fn issues(&self) -> &[PatternIssue] {
        &self.issues
    }

    /// The issues filed under the piece `piece`: its own and those of its internal contours.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert_eq!(geometry.issues_for(ObjectId::from_raw(1).unwrap()).count(), 0);
    /// ```
    pub fn issues_for(&self, piece: ObjectId) -> impl Iterator<Item = &PatternIssue> {
        self.issues
            .iter()
            .zip(&self.issue_pieces)
            .filter(move |(_, p)| **p == Some(piece))
            .map(|(issue, _)| issue)
    }

    /// Whether `id` is locked: the object has `locked` set, or a piece or contour that owns it
    /// does. False for an id the geometry does not hold.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::{Document, ObjectId};
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// let geometry = PatternGeometry::build(&Document::new());
    /// assert!(!geometry.is_locked(ObjectId::from_raw(1).unwrap()));
    /// ```
    pub fn is_locked(&self, id: ObjectId) -> bool {
        self.locked.contains(&id)
            || self.owner(id).is_some_and(|owner| {
                self.locked.contains(&owner.piece)
                    || owner.contour.is_some_and(|c| self.locked.contains(&c))
            })
    }

    /// The box that holds every kept piece in millimetres, or [`None`] when there is none.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::Document;
    /// use seamwright_doc::pattern::PatternGeometry;
    ///
    /// assert!(PatternGeometry::build(&Document::new()).bounds().is_none());
    /// ```
    pub fn bounds(&self) -> Option<Aabb> {
        self.pieces.iter().map(|p| p.bounds).reduce(Aabb::union)
    }
}
