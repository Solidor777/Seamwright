// SPDX-License-Identifier: GPL-3.0-only
//! The failures the pattern code reports, as typed errors that become translatable messages.

use seamwright_geom::GeomError;

use crate::pattern::NAMESPACE;
use crate::{Message, Namespace, ObjectId, ParamName, QualifiedName, Value};

#[cfg(test)]
mod tests;

/// The message key of every [`PatternError`] variant, without the namespace prefix, in variant
/// order. Each is the key of [`PatternError::key`] and a key of [`PatternError::english`].
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::{ERROR_KEYS, PatternError};
///
/// assert!(ERROR_KEYS.contains(&PatternError::NoPiece.key()));
/// ```
pub const ERROR_KEYS: &[&str] = &[
    "error_wrong_kind",
    "error_missing_object",
    "error_bad_value",
    "error_broken_chain",
    "error_empty_contour",
    "error_open_outline",
    "error_not_an_outline",
    "error_owned_twice",
    "error_open_hole",
    "error_outside_outline",
    "error_geometry",
    "error_too_few_points",
    "error_list_length_mismatch",
    "error_locked",
    "error_nothing_selected",
    "error_no_piece",
    "error_no_intersection",
    "error_out_of_range",
    "error_convert_first",
    "error_not_curved",
    "error_spiral_overlap",
    "error_not_on_contour",
    "error_would_degenerate",
    "error_clipboard_empty",
];

/// Why a pattern operation or a typed read refused.
///
/// The fields hold ids, counts and tokens from closed lists, never prose; [`PatternError::message`]
/// turns an error into a [`Message`] whose arguments are named after the fields.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::PatternError;
///
/// let id = ObjectId::from_raw(3).unwrap();
/// assert_eq!(PatternError::Locked(id).key(), "error_locked");
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PatternError {
    /// An object is not of the kind an operation needs.
    #[error("object {object} is not a {expected}")]
    WrongKind {
        /// The object that has the wrong kind.
        object: ObjectId,
        /// The expected kind: point, segment, contour, piece or guide.
        expected: &'static str,
    },
    /// An object refers to an object that is not in the document.
    #[error("object {0} does not exist")]
    MissingObject(ObjectId),
    /// A parameter of an object holds a value of the wrong type or an unknown choice.
    #[error("parameter {param} of object {object} holds an invalid value")]
    BadValue {
        /// The object that holds the value.
        object: ObjectId,
        /// The name of the parameter.
        param: &'static str,
    },
    /// The end of the segment at a position of a contour does not meet the start of the next
    /// segment; for the last position of a closed contour, the next segment is the first.
    #[error("segment {index} of contour {contour} does not end where the next one starts")]
    BrokenChain {
        /// The contour with the break.
        contour: ObjectId,
        /// The position in the contour of the segment whose end does not meet the next start.
        index: usize,
    },
    /// A contour has no segments.
    #[error("contour {0} has no segments")]
    EmptyContour(ObjectId),
    /// A piece outline is not closed.
    #[error("outline {0} is not closed")]
    OpenOutline(ObjectId),
    /// A contour used as an outline has another role.
    #[error("contour {0} is not an outline")]
    NotAnOutline(ObjectId),
    /// An object is owned by more than one parent.
    #[error("object {0} has more than one owner")]
    OwnedTwice(ObjectId),
    /// A hole contour is not closed.
    #[error("hole {0} is not closed")]
    OpenHole(ObjectId),
    /// An internal contour lies outside its piece outline.
    #[error("contour {0} lies outside the outline")]
    OutsideOutline(ObjectId),
    /// A geometry constructor refused the values of an object.
    #[error("object {object} has invalid geometry: {error}")]
    Geometry {
        /// The object whose values were refused.
        object: ObjectId,
        /// The refusal from the geometry crate.
        error: GeomError,
    },
    /// An operation needs more points than were given.
    #[error("{found} points given, {needed} needed")]
    TooFewPoints {
        /// The fewest points the operation needs.
        needed: usize,
        /// The points given.
        found: usize,
    },
    /// Two lists that must match in length differ.
    #[error("the lists of {param} differ in length")]
    ListLengthMismatch {
        /// The name of the list parameters that differ.
        param: &'static str,
    },
    /// An object is locked against edits.
    #[error("object {0} is locked")]
    Locked(ObjectId),
    /// An operation needs a selection and there is none.
    #[error("nothing is selected")]
    NothingSelected,
    /// An operation needs a piece and none applies.
    #[error("there is no piece")]
    NoPiece,
    /// Two curves do not cross.
    #[error("the curves do not cross")]
    NoIntersection,
    /// A value lies outside the range the operation covers.
    #[error("{what} is out of range")]
    OutOfRange {
        /// A fixed identifier of the quantity.
        what: &'static str,
    },
    /// An object must be converted to editable curves before the operation applies.
    #[error("object {0} must be converted first")]
    ConvertFirst(ObjectId),
    /// A segment is straight and the operation needs a curve.
    #[error("segment {0} is not curved")]
    NotCurved(ObjectId),
    /// A spiral strip is as wide as or wider than the spacing between its turns.
    #[error("the spiral strip overlaps itself")]
    SpiralOverlap,
    /// A point does not lie on a contour.
    #[error("point {0} is not on a contour")]
    NotOnContour(ObjectId),
    /// The change would leave an object with no usable geometry.
    #[error("the change would collapse object {0}")]
    WouldDegenerate(ObjectId),
    /// There is nothing to paste.
    #[error("the clipboard is empty")]
    ClipboardEmpty,
}

/// The namespace of the message keys.
fn namespace() -> Namespace {
    Namespace::new(NAMESPACE).expect("the pattern namespace is a valid name")
}

/// The message argument `name`, which is one of the field names of [`PatternError`].
fn arg(message: Message, name: &str, value: Value) -> Message {
    let name = ParamName::new(name).expect("the message argument names are valid");
    message.with_arg(name, value)
}

/// A reference to `id`.
fn object(id: ObjectId) -> Value {
    Value::Ref(Some(id))
}

/// A count as an integer; a count beyond the integer range saturates.
fn count(n: usize) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

/// A token from a closed list as text.
fn token(text: &str) -> Value {
    Value::Text(text.to_owned())
}

impl PatternError {
    /// The message key of this error without the namespace prefix; it is an entry of [`ERROR_KEYS`].
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::PatternError;
    ///
    /// assert_eq!(PatternError::NothingSelected.key(), "error_nothing_selected");
    /// ```
    pub fn key(&self) -> &'static str {
        match self {
            PatternError::WrongKind { .. } => "error_wrong_kind",
            PatternError::MissingObject(_) => "error_missing_object",
            PatternError::BadValue { .. } => "error_bad_value",
            PatternError::BrokenChain { .. } => "error_broken_chain",
            PatternError::EmptyContour(_) => "error_empty_contour",
            PatternError::OpenOutline(_) => "error_open_outline",
            PatternError::NotAnOutline(_) => "error_not_an_outline",
            PatternError::OwnedTwice(_) => "error_owned_twice",
            PatternError::OpenHole(_) => "error_open_hole",
            PatternError::OutsideOutline(_) => "error_outside_outline",
            PatternError::Geometry { .. } => "error_geometry",
            PatternError::TooFewPoints { .. } => "error_too_few_points",
            PatternError::ListLengthMismatch { .. } => "error_list_length_mismatch",
            PatternError::Locked(_) => "error_locked",
            PatternError::NothingSelected => "error_nothing_selected",
            PatternError::NoPiece => "error_no_piece",
            PatternError::NoIntersection => "error_no_intersection",
            PatternError::OutOfRange { .. } => "error_out_of_range",
            PatternError::ConvertFirst(_) => "error_convert_first",
            PatternError::NotCurved(_) => "error_not_curved",
            PatternError::SpiralOverlap => "error_spiral_overlap",
            PatternError::NotOnContour(_) => "error_not_on_contour",
            PatternError::WouldDegenerate(_) => "error_would_degenerate",
            PatternError::ClipboardEmpty => "error_clipboard_empty",
        }
    }

    /// The message that reports this error. Its key is the namespace plus [`PatternError::key`] and
    /// its arguments are named after the fields: an object id is a reference, a count is an
    /// integer, a token is text, and a geometry error is its display text under `detail`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::PatternError;
    ///
    /// let message = PatternError::TooFewPoints { needed: 3, found: 2 }.message();
    /// assert_eq!(message.key().to_string(), "pattern.error_too_few_points");
    /// assert_eq!(message.args().len(), 2);
    /// ```
    pub fn message(&self) -> Message {
        let key = QualifiedName::new(&namespace(), self.key())
            .expect("the error keys are valid name parts");
        let base = Message::new(key);
        match self {
            PatternError::WrongKind {
                object: id,
                expected,
            } => arg(
                arg(base, "object", object(*id)),
                "expected",
                token(expected),
            ),
            PatternError::MissingObject(id)
            | PatternError::EmptyContour(id)
            | PatternError::OpenOutline(id)
            | PatternError::NotAnOutline(id)
            | PatternError::OwnedTwice(id)
            | PatternError::OpenHole(id)
            | PatternError::OutsideOutline(id)
            | PatternError::Locked(id)
            | PatternError::ConvertFirst(id)
            | PatternError::NotCurved(id)
            | PatternError::NotOnContour(id)
            | PatternError::WouldDegenerate(id) => arg(base, "object", object(*id)),
            PatternError::BadValue { object: id, param } => {
                arg(arg(base, "object", object(*id)), "param", token(param))
            }
            PatternError::BrokenChain { contour, index } => arg(
                arg(base, "contour", object(*contour)),
                "index",
                count(*index),
            ),
            PatternError::Geometry { object: id, error } => arg(
                arg(base, "object", object(*id)),
                "detail",
                Value::Text(error.to_string()),
            ),
            PatternError::TooFewPoints { needed, found } => {
                arg(arg(base, "needed", count(*needed)), "found", count(*found))
            }
            PatternError::ListLengthMismatch { param } => arg(base, "param", token(param)),
            PatternError::OutOfRange { what } => arg(base, "what", token(what)),
            PatternError::NothingSelected
            | PatternError::NoPiece
            | PatternError::NoIntersection
            | PatternError::SpiralOverlap
            | PatternError::ClipboardEmpty => base,
        }
    }

    /// The English text of the message with the key `key`, one plain sentence, or [`None`] when
    /// `key` is not an entry of [`ERROR_KEYS`]. The caller registers it as the message's text.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_doc::pattern::PatternError;
    ///
    /// assert_eq!(PatternError::english("error_locked"), Some("This object is locked."));
    /// assert_eq!(PatternError::english("locked"), None);
    /// ```
    pub fn english(key: &str) -> Option<&'static str> {
        Some(match key {
            "error_wrong_kind" => "The object is not the kind of object this needs.",
            "error_missing_object" => "An object this refers to does not exist.",
            "error_bad_value" => "An object holds a value that is not valid.",
            "error_broken_chain" => "The segments of this contour do not join end to start.",
            "error_empty_contour" => "A contour has no segments.",
            "error_open_outline" => "A piece outline must be closed.",
            "error_not_an_outline" => "The contour is not an outline.",
            "error_owned_twice" => "The object belongs to more than one owner.",
            "error_open_hole" => "A hole must be closed.",
            "error_outside_outline" => "An internal shape lies outside the outline.",
            "error_geometry" => "The shape cannot be built from these values.",
            "error_too_few_points" => "There are too few points.",
            "error_list_length_mismatch" => "The lists must have the same length.",
            "error_locked" => "This object is locked.",
            "error_nothing_selected" => "Select something first.",
            "error_no_piece" => "There is no piece to work on.",
            "error_no_intersection" => "The curves do not cross.",
            "error_out_of_range" => "A value is outside its allowed range.",
            "error_convert_first" => "Convert this object to editable curves first.",
            "error_not_curved" => "This segment is not curved.",
            "error_spiral_overlap" => {
                "The strip width must be smaller than the spacing between turns."
            }
            "error_not_on_contour" => "The point is not on the contour.",
            "error_would_degenerate" => "This change would collapse the shape.",
            "error_clipboard_empty" => "The clipboard is empty.",
            _ => return None,
        })
    }
}

/// How serious an issue found in a document is.
///
/// # Examples
///
/// ```
/// use seamwright_doc::pattern::Severity;
///
/// assert_ne!(Severity::Error, Severity::Warning);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// The object cannot be drawn or edited.
    Error,
    /// The object works, but something about it is wrong.
    Warning,
}

/// A problem found in one object of a document.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_doc::pattern::{PatternError, PatternIssue, Severity};
///
/// let object = ObjectId::from_raw(5).unwrap();
/// let issue = PatternIssue { object, error: PatternError::EmptyContour(object), severity: Severity::Error };
/// assert_eq!(issue.error.key(), "error_empty_contour");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PatternIssue {
    /// The object the problem belongs to.
    pub object: ObjectId,
    /// What is wrong.
    pub error: PatternError,
    /// How serious it is.
    pub severity: Severity,
}
