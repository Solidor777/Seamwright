// SPDX-License-Identifier: GPL-3.0-only
//! Interactive tools: a tool asks for picks one at a time and ends by issuing one command.
//!
//! A tool never edits the document itself. It gathers input, shows a preview, and hands the
//! parameters it gathered to its command, so what a tool does is one undo step.

use std::fmt;
use std::sync::Arc;

use glam::DVec2;
use seamwright_doc::{
    Document, KindId, Message, ObjectId, ParamName, ParamSchema, ParamValues, SchemaError, Value,
};

use crate::{CommandError, CommandId, KeyChord, Modifiers, Selection, Session, ToolId};

#[cfg(test)]
mod tests;

/// One kind of input a tool can ask for.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::PickKind;
///
/// let any_object = PickKind::Object { kinds: Vec::new() };
/// assert_ne!(any_object, PickKind::Point);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum PickKind {
    /// A position on the canvas.
    Point,
    /// An object of the document.
    Object {
        /// The kinds the object may have. Empty means any kind.
        kinds: Vec<KindId>,
    },
    /// A typed value.
    Value {
        /// The name the value is given under.
        name: ParamName,
    },
    /// A confirmation that the input so far is complete.
    Confirm,
    /// One whole pointer gesture: a click, or a press, drag and release.
    Pointer {
        /// Whether the tool wants every sampled position of a drag, not only its ends.
        stream: bool,
        /// The position, in millimetres, that an interface constrains angles against when Shift
        /// is held.
        anchor: Option<DVec2>,
        /// Whether an interface may move the position onto geometry, guides or the grid before
        /// the tool gets it. A tool that picks what lies under the pointer asks for `false`.
        snap: bool,
    },
    /// A request to take back the last step.
    Back,
}

/// What a tool asks the user for now.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{PickKind, Prompt};
/// use seamwright_doc::Message;
///
/// let prompt = Prompt {
///     message: Message::parse("lines.pick_start").unwrap(),
///     accepts: vec![PickKind::Point],
/// };
/// assert_eq!(prompt.accepts, [PickKind::Point]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// What to tell the user.
    pub message: Message,
    /// The kinds of input the tool takes now.
    pub accepts: Vec<PickKind>,
}

impl Prompt {
    /// Whether `input` is of a kind this prompt takes. An object pick needs an object of
    /// `document` whose kind the prompt names.
    pub(crate) fn accepts(&self, input: &ToolInput, document: &Document) -> bool {
        self.accepts.iter().any(|pick| match (pick, input) {
            (PickKind::Point, ToolInput::Point(_))
            | (PickKind::Confirm, ToolInput::Confirm)
            | (PickKind::Pointer { .. }, ToolInput::Pointer(_))
            | (PickKind::Back, ToolInput::Back) => true,
            (PickKind::Object { kinds }, ToolInput::Object(id)) => document
                .object(*id)
                .is_some_and(|object| kinds.is_empty() || kinds.contains(object.kind())),
            (PickKind::Value { name: asked }, ToolInput::Value { name, .. }) => asked == name,
            _ => false,
        })
    }
}

/// One piece of input given to a tool.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::ToolInput;
///
/// let pick = ToolInput::Point(DVec2::new(10.0, 25.0));
/// assert_ne!(pick, ToolInput::Confirm);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ToolInput {
    /// A position on the canvas, in millimetres.
    Point(DVec2),
    /// An object of the document.
    Object(ObjectId),
    /// A typed value.
    Value {
        /// The name the value is given under.
        name: ParamName,
        /// The value.
        value: Value,
    },
    /// A confirmation that the input so far is complete.
    Confirm,
    /// One whole pointer gesture.
    Pointer(PointerInput),
    /// A request to take back the last step.
    Back,
}

/// One whole pointer gesture, in millimetres.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::PointerInput;
///
/// let click = PointerInput::click(DVec2::new(5.0, 6.0), 0.5);
/// assert!(!click.dragged);
/// assert_eq!(click.press, click.release);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PointerInput {
    /// Where the pointer went down, in millimetres.
    pub press: DVec2,
    /// Where the pointer came up, in millimetres.
    pub release: DVec2,
    /// Every sampled position from press to release inclusive, in millimetres. Empty unless the
    /// prompt asked for a stream.
    pub samples: Vec<DVec2>,
    /// Whether the pointer moved between press and release. False for a click.
    pub dragged: bool,
    /// The modifier keys held during the gesture.
    pub modifiers: Modifiers,
    /// The interface's pick distance at the current zoom, in millimetres.
    pub tolerance: f64,
}

impl PointerInput {
    /// A click at `at` (millimetres) with no modifiers, whose pick distance is `tolerance`
    /// (millimetres).
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::DVec2;
    /// use seamwright_cmd::{Modifiers, PointerInput};
    ///
    /// let click = PointerInput::click(DVec2::new(1.0, 2.0), 0.25);
    /// assert_eq!(click.modifiers, Modifiers::default());
    /// assert!(click.samples.is_empty());
    /// assert_eq!(click.tolerance, 0.25);
    /// ```
    pub fn click(at: DVec2, tolerance: f64) -> PointerInput {
        PointerInput {
            press: at,
            release: at,
            samples: Vec::new(),
            dragged: false,
            modifiers: Modifiers::default(),
            tolerance,
        }
    }
}

/// What a tool does after one piece of input.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::ToolStep;
/// use seamwright_doc::ParamValues;
///
/// assert_ne!(ToolStep::Finish(ParamValues::new()), ToolStep::Continue);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum ToolStep {
    /// The tool needs more input.
    Continue,
    /// The tool is done. The values are the parameters of its command.
    Finish(ParamValues),
}

/// One shape of a tool's preview. Positions are in millimetres.
///
/// # Examples
///
/// ```
/// use glam::DVec2;
/// use seamwright_cmd::PreviewShape;
///
/// let line = PreviewShape::Polyline {
///     points: vec![DVec2::ZERO, DVec2::new(50.0, 0.0)],
///     closed: false,
/// };
/// assert_ne!(line, PreviewShape::Point(DVec2::ZERO));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewShape {
    /// A marked position.
    Point(DVec2),
    /// Straight lines through the points in order.
    Polyline {
        /// The points.
        points: Vec<DVec2>,
        /// Whether a line joins the last point to the first.
        closed: bool,
    },
}

/// What a tool would draw if the user picked at the cursor now.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::Preview;
///
/// let preview = Preview::default();
/// assert!(preview.shapes.is_empty() && preview.note.is_none() && preview.refused.is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preview {
    /// The shapes, in drawing order.
    pub shapes: Vec<PreviewShape>,
    /// Text drawn beside a pattern point, the point in millimetres.
    pub note: Option<(DVec2, Message)>,
    /// Why a click here would be refused. The shapes are then drawn in the warning colour.
    pub refused: Option<Message>,
}

/// What a running tool can read: the active document and that document's selection. Both are
/// shared references, so a tool cannot change either.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{Selection, ToolView};
/// use seamwright_doc::Document;
///
/// let document = Document::new();
/// let selection = Selection::new();
/// let view = ToolView::new(&document, &selection);
/// assert!(view.selection().is_empty());
/// assert_eq!(view.document().objects().count(), 0);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ToolView<'a> {
    /// The active document.
    document: &'a Document,
    /// The active document's selection.
    selection: &'a Selection,
}

impl<'a> ToolView<'a> {
    /// A view of `document` and its `selection`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Selection, ToolView};
    /// use seamwright_doc::Document;
    ///
    /// let (document, selection) = (Document::new(), Selection::new());
    /// let view = ToolView::new(&document, &selection);
    /// assert!(view.selection().primary().is_none());
    /// ```
    pub fn new(document: &'a Document, selection: &'a Selection) -> ToolView<'a> {
        ToolView {
            document,
            selection,
        }
    }

    /// The active document.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Selection, ToolView};
    /// use seamwright_doc::Document;
    ///
    /// let (document, selection) = (Document::new(), Selection::new());
    /// let view = ToolView::new(&document, &selection);
    /// assert_eq!(view.document().objects().count(), 0);
    /// ```
    pub fn document(&self) -> &'a Document {
        self.document
    }

    /// The active document's selection.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{Selection, ToolView};
    /// use seamwright_doc::Document;
    ///
    /// let (document, selection) = (Document::new(), Selection::new());
    /// let view = ToolView::new(&document, &selection);
    /// assert!(view.selection().is_empty());
    /// ```
    pub fn selection(&self) -> &'a Selection {
        self.selection
    }
}

/// A running interactive tool.
///
/// The session checks every input against `prompt` before it reaches `input`. A tool reads the
/// document and the selection through the `ToolView` it is given and changes neither.
pub trait Tool: Send {
    /// What the tool asks for now.
    fn prompt(&self) -> Prompt;

    /// What the tool would create if the gesture `pointer` ended now.
    ///
    /// `pointer.release` is the cursor. While a button is held, `pointer.press` is where it went
    /// down, `pointer.samples` holds the stream sampled so far when the prompt asked for one,
    /// and `pointer.dragged` says whether the pointer has left the click distance. With no
    /// button held, the press and the release are both the cursor and `dragged` is false.
    /// `pointer.modifiers` holds the keys held now. The tool draws the result of its own
    /// `input` for the same `pointer`.
    fn preview(&self, view: &ToolView<'_>, pointer: &PointerInput) -> Preview;

    /// Takes one piece of input. An error leaves the tool running.
    fn input(&mut self, view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError>;
}

/// Makes a running tool from its resolved options.
pub type ToolFactory = Arc<dyn Fn(&ParamValues) -> Box<dyn Tool> + Send + Sync>;

/// Whether a tool can finish without a click right now, read from the session.
pub type FinishesWithoutClickFn = fn(&Session) -> bool;

/// The definition of one tool.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{
///     CommandId, PickKind, PointerInput, Preview, Prompt, Tool, ToolDef, ToolError, ToolId,
///     ToolInput, ToolStep, ToolView,
/// };
/// use seamwright_doc::{Message, ParamSchema, ParamValues};
///
/// struct Stamp;
///
/// impl Tool for Stamp {
///     fn prompt(&self) -> Prompt {
///         Prompt { message: Message::parse("marks.pick").unwrap(), accepts: vec![PickKind::Point] }
///     }
///
///     fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
///         Preview::default()
///     }
///
///     fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
///         Ok(ToolStep::Finish(ParamValues::new()))
///     }
/// }
///
/// let stamp = ToolDef {
///     id: ToolId::parse("marks.stamp").unwrap(),
///     label: "Stamp".into(),
///     default_shortcut: None,
///     options: ParamSchema::empty(),
///     values: ParamSchema::empty(),
///     places_at_pointer: false,
///     tip: String::new(),
///     escape_steps_back: false,
///     finishes_without_click: |_| false,
///     command: CommandId::parse("marks.add").unwrap(),
///     create: Arc::new(|_options| Box::new(Stamp)),
/// };
/// let running = (stamp.create)(&ParamValues::new());
/// assert_eq!(running.prompt().accepts, [PickKind::Point]);
/// ```
#[derive(Clone)]
pub struct ToolDef {
    /// The tool's id.
    pub id: ToolId,
    /// The tool's English text.
    pub label: String,
    /// The shortcut the tool has until the user changes it.
    pub default_shortcut: Option<KeyChord>,
    /// The options a tool is started with.
    pub options: ParamSchema,
    /// The typed values the tool's prompt can ask for that are not parameters of its command.
    /// The interface reads a `PickKind::Value` name from the command's parameters first, then
    /// from here.
    pub values: ParamSchema,
    /// Whether a start from a shortcut with the pointer over the canvas places at the pointer at
    /// once, as a click there would, instead of waiting for the user to click.
    pub places_at_pointer: bool,
    /// What the tool does, in English, for its tooltip; empty for none.
    pub tip: String,
    /// Whether Escape takes back a step while the prompt accepts `PickKind::Back`.
    pub escape_steps_back: bool,
    /// Whether the tool can finish without a click now, computed from the session by the tool's
    /// registrant. When it holds, the interface runs the tool's command at once instead of
    /// starting the tool.
    pub finishes_without_click: FinishesWithoutClickFn,
    /// The command the tool issues when it finishes. Any mod may have registered it.
    pub command: CommandId,
    /// Makes a running tool.
    pub create: ToolFactory,
}

impl fmt::Debug for ToolDef {
    /// Prints the id, the label and the command; the factory has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToolDef")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("command", &self.command)
            .finish_non_exhaustive()
    }
}

/// Where a tool stands after one piece of input.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::ToolProgress;
///
/// assert_ne!(ToolProgress::Continue, ToolProgress::Finished);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolProgress {
    /// The tool is still running.
    Continue,
    /// The tool ended and its command ran.
    Finished,
}

/// Why a tool did not start, or refused input.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{RegistryBuilder, Session, ToolError, ToolInput};
///
/// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
/// assert_eq!(session.tool_input(ToolInput::Confirm), Err(ToolError::NoActiveTool));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ToolError {
    /// No tool has the id.
    #[error("tool `{0}` is not registered")]
    UnknownTool(ToolId),
    /// Input was given with no tool running.
    #[error("no tool is running")]
    NoActiveTool,
    /// A tool needs an active document and there is none.
    #[error("no document is active")]
    NoActiveDocument,
    /// The options do not fit the tool's schema.
    #[error("{0}")]
    Options(SchemaError),
    /// The input is of a kind the tool does not take now.
    #[error("the tool does not take this input now")]
    UnexpectedInput,
    /// The tool itself refused the input. The message is in the namespace of the tool's mod.
    #[error("the tool refused the input: {}", .0.key())]
    Rejected(Message),
    /// The command the tool issued failed.
    #[error("{0}")]
    Command(CommandError),
}

/// The tool a session is running.
pub(crate) struct ActiveTool {
    /// The tool's id.
    pub(crate) id: ToolId,
    /// The command the tool issues when it finishes.
    pub(crate) command: CommandId,
    /// The running tool.
    pub(crate) tool: Box<dyn Tool>,
}

impl fmt::Debug for ActiveTool {
    /// Prints the id and the command; the running tool has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActiveTool")
            .field("id", &self.id)
            .field("command", &self.command)
            .finish_non_exhaustive()
    }
}
