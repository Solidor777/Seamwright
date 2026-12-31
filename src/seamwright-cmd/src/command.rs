// SPDX-License-Identifier: GPL-3.0-only
//! Commands: named actions that change a document through recorded edits.
//!
//! A command is the only way code outside this crate edits an open document. Everything one run
//! of a command edits becomes one undo step, labelled with the message keyed by the command's id.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use seamwright_doc::view::ViewState;
use seamwright_doc::{
    Document, EditError, Editor, Fragment, GestureId, LoadWarning, Message, ObjectId, ParamSchema,
    ParamValues, QualifiedName, ReadError, SchemaError, Transaction, Value, WriteError,
};

use crate::{CommandId, DocumentHandle, KeyChord, PanelId, Selection, Session};

/// Decides from the session whether a command can run now.
pub type EnabledFn = Arc<dyn Fn(&Session) -> bool + Send + Sync>;

/// The kind of mark a command's menu entry carries while its check holds.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::CheckKind;
///
/// assert_ne!(CheckKind::Toggle, CheckKind::Choice);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckKind {
    /// A check box: the command switches something on or off.
    Toggle,
    /// The radio mark of a group: the command picks one of several exclusive choices.
    Choice,
}

/// A rule the registry runs inside every command edit, after the command's own changes and in
/// registration order. Its changes join the command's undo step, and an error from it rolls the
/// whole edit back. Undo, redo and a pending edit do not run rules.
pub type AfterEditFn = Arc<dyn Fn(&mut Transaction<'_>) -> Result<(), CommandError> + Send + Sync>;

/// Work a document holds until its next edit: it is written as its own undo step with the active
/// editor and the gesture of the run that triggered it, before that run touches the document.
pub type PendingEditFn = Arc<dyn Fn(&mut Editor, GestureId) -> Result<(), EditError> + Send + Sync>;

/// Decides from the session whether a command's check is on.
pub type CheckedFn = Arc<dyn Fn(&Session) -> bool + Send + Sync>;

/// The body of a command. It gets the parameters resolved against the command's schema.
pub type RunFn =
    Arc<dyn Fn(&mut CommandContext<'_>, &ParamValues) -> Result<(), CommandError> + Send + Sync>;

/// Proposes values for some parameters of a command from the open document, the selection and the
/// values typed so far, or `None` when it has no proposal. A parameter prompt shows a button that
/// calls it and puts the returned values in their fields.
pub type SuggestFn = fn(&Document, &Selection, &ParamValues) -> Option<ParamValues>;

/// Interface settings a command's prompt can read before it opens: named values in stored units
/// (lengths in millimetres) and the length of the unit the interface shows lengths in.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::InterfaceSettings;
/// use seamwright_doc::Value;
///
/// let settings = InterfaceSettings::new(25.4).with("canvas.snap_step", Value::mm(50.8));
/// assert_eq!(settings.get("canvas.snap_step"), Some(&Value::mm(50.8)));
/// assert_eq!(settings.get("canvas.unknown"), None);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceSettings {
    /// The values by name.
    values: BTreeMap<String, Value>,
    /// The length of one display length unit, in millimetres.
    length_unit_mm: f64,
}

impl InterfaceSettings {
    /// Settings with no values, for an interface that shows lengths in a unit of
    /// `length_unit_mm` millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::InterfaceSettings;
    ///
    /// assert_eq!(InterfaceSettings::new(10.0).to_display_length(25.0), 2.5);
    /// ```
    pub fn new(length_unit_mm: f64) -> InterfaceSettings {
        InterfaceSettings {
            values: BTreeMap::new(),
            length_unit_mm,
        }
    }

    /// These settings with `value` stored under `name`, replacing an earlier value of that name.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::InterfaceSettings;
    /// use seamwright_doc::Value;
    ///
    /// let settings = InterfaceSettings::new(1.0).with("canvas.show_grid", Value::Bool(true));
    /// assert_eq!(settings.get("canvas.show_grid"), Some(&Value::Bool(true)));
    /// ```
    pub fn with(mut self, name: &str, value: Value) -> InterfaceSettings {
        self.values.insert(name.to_owned(), value);
        self
    }

    /// The value stored under `name`, if any.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::InterfaceSettings;
    ///
    /// assert_eq!(InterfaceSettings::new(1.0).get("canvas.snap_step"), None);
    /// ```
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    /// `millimetres` as a number of display length units.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::InterfaceSettings;
    ///
    /// assert_eq!(InterfaceSettings::new(25.4).to_display_length(50.8), 2.0);
    /// ```
    pub fn to_display_length(&self, millimetres: f64) -> f64 {
        millimetres / self.length_unit_mm
    }
}

/// Proposes the values a command's parameter prompt opens with in place of the parameters'
/// defaults, from the session and the interface settings. A parameter the returned map does not
/// name keeps its default.
pub type StartFn = fn(&Session, &InterfaceSettings) -> ParamValues;

/// One parameter a command's parameter prompt shows.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::PromptField;
///
/// let field = PromptField::new("mode").with_choices(&["fast"]);
/// assert_eq!(field.name, "mode");
/// assert_eq!(field.choices, Some(vec!["fast".to_owned()]));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptField {
    /// The name of the parameter.
    pub name: String,
    /// The ids of the choice options the prompt offers, in the schema's order, or `None` to offer
    /// every option. Ignored for a parameter that is not a choice, and for a list that names no
    /// option of the parameter.
    pub choices: Option<Vec<String>>,
}

impl PromptField {
    /// A field for the parameter `name` that offers every option it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PromptField;
    ///
    /// let field = PromptField::new("mode");
    /// assert!(field.choices.is_none());
    /// ```
    pub fn new(name: &str) -> PromptField {
        PromptField {
            name: name.to_owned(),
            choices: None,
        }
    }

    /// Limits the options the prompt offers to the ones with the ids `ids`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PromptField;
    ///
    /// let field = PromptField::new("mode").with_choices(&["fast", "slow"]);
    /// assert_eq!(field.choices.unwrap().len(), 2);
    /// ```
    pub fn with_choices(mut self, ids: &[&str]) -> PromptField {
        self.choices = Some(ids.iter().map(|id| (*id).to_owned()).collect());
        self
    }
}

/// The parameter prompt a command asks for before a run: the fields it shows. Every parameter
/// not listed takes its default.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{PromptField, PromptLayout};
///
/// let layout = PromptLayout::new(vec![PromptField::new("mode")]);
/// assert_eq!(layout.fields.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptLayout {
    /// The parameters the prompt shows, in the order the schema lists them.
    pub fields: Vec<PromptField>,
}

impl PromptLayout {
    /// A prompt that shows `fields`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::PromptLayout;
    ///
    /// assert!(PromptLayout::new(Vec::new()).fields.is_empty());
    /// ```
    pub fn new(fields: Vec<PromptField>) -> PromptLayout {
        PromptLayout { fields }
    }
}

/// Decides from the session whether a command's parameter prompt opens before a run, and what it
/// shows: `None` runs the command at once with every parameter at its default, and `Some` opens a
/// prompt with the returned fields.
pub type PromptFn = fn(&Session) -> Option<PromptLayout>;

/// The definition of one command.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{CommandDef, CommandId, KeyChord};
///
/// let id = CommandId::parse("notes.clear").unwrap();
/// let clear = CommandDef::new(id, "Clear notes", |_context, _params| Ok(()))
///     .with_shortcut(KeyChord::parse("Mod+Shift+K").unwrap());
/// assert_eq!(clear.label, "Clear notes");
/// assert!(clear.params.defs().is_empty());
/// ```
#[derive(Clone)]
pub struct CommandDef {
    /// The command's id. It is also the key of the message that holds the label.
    pub id: CommandId,
    /// The command's English text, shown in menus and as the undo label.
    pub label: String,
    /// What the command does, in English, for its tooltip; empty for none.
    pub tip: String,
    /// The shortcut the command has until the user changes it.
    pub default_shortcut: Option<KeyChord>,
    /// The panel the command's shortcuts are limited to, when it has one: a shortcut of the command
    /// acts only while that panel is the key panel, and there wins over an unlimited shortcut on the
    /// same chord. The limit belongs to the command, so rebinding a shortcut keeps it.
    pub shortcut_panel: Option<PanelId>,
    /// The parameters a run takes.
    pub params: ParamSchema,
    /// Whether the command can run now.
    pub enabled: EnabledFn,
    /// The body of the command.
    pub run: RunFn,
    /// Whether only interface code and scripts run the command. Menus, the command palette and
    /// the keymap editor leave an internal command out, since its parameters are ones a user
    /// cannot type.
    pub internal: bool,
    /// Whether the command turns a tool mode on or off: a state the program stays in until it is
    /// turned off, not a one-off action. A program driving the interface lists these as tools.
    pub tool_mode: bool,
    /// Proposes parameter values for the parameter prompt, when the command has a proposal.
    pub suggest: Option<SuggestFn>,
    /// Decides whether the parameter prompt opens and what it shows, when the command decides that
    /// itself. Without it the prompt opens when a parameter has no default or the command has a
    /// `suggest` function.
    pub prompt: Option<PromptFn>,
    /// Proposes the values the parameter prompt opens with, from the interface settings. It runs
    /// only when the parameter prompt opens; a command that runs without a prompt never calls it.
    pub start: Option<StartFn>,
    /// Whether the interface reads the system clipboard before it runs the command: text there
    /// that is a pattern fragment becomes the session clipboard and the command then runs. Empty
    /// or non-text clipboard content runs nothing and shows nothing; text that is not a pattern
    /// fragment runs nothing and shows a status message.
    pub reads_system_clipboard: bool,
    /// The kind of mark the command's entry carries and the test for whether it is on, when the
    /// command has a check.
    pub checked: Option<(CheckKind, CheckedFn)>,
    /// The key of the message that says why the command is disabled, when it declares one.
    pub disabled_reason: Option<QualifiedName>,
    /// A test and a reason key: while the command is disabled and the test holds, this reason
    /// replaces `disabled_reason`.
    pub(crate) reason_when: Option<(EnabledFn, QualifiedName)>,
}

impl CommandDef {
    /// A command that is always enabled, with no shortcut and no parameters, and not internal.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id.clone(), "Clear notes", |_context, _params| Ok(()));
    /// assert_eq!(clear.id, id);
    /// assert!(clear.default_shortcut.is_none());
    /// ```
    pub fn new(
        id: CommandId,
        label: &str,
        run: impl Fn(&mut CommandContext<'_>, &ParamValues) -> Result<(), CommandError>
        + Send
        + Sync
        + 'static,
    ) -> CommandDef {
        CommandDef {
            id,
            label: label.to_owned(),
            tip: String::new(),
            default_shortcut: None,
            shortcut_panel: None,
            params: ParamSchema::empty(),
            enabled: Arc::new(|_| true),
            run: Arc::new(run),
            internal: false,
            tool_mode: false,
            suggest: None,
            prompt: None,
            start: None,
            reads_system_clipboard: false,
            checked: None,
            disabled_reason: None,
            reason_when: None,
        }
    }

    /// Marks the command as internal: run by interface code and scripts, and left out of
    /// menus, the command palette and the keymap editor.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.set_colour").unwrap();
    /// let plain = CommandDef::new(id, "Set colour", |_, _| Ok(()));
    /// assert!(!plain.internal);
    /// assert!(plain.internal().internal);
    /// ```
    pub fn internal(mut self) -> CommandDef {
        self.internal = true;
        self
    }

    /// Marks the command as one that turns a tool mode on or off.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.stamp_tool").unwrap();
    /// let plain = CommandDef::new(id, "Stamp tool", |_, _| Ok(()));
    /// assert!(!plain.tool_mode);
    /// assert!(plain.as_tool_mode().tool_mode);
    /// ```
    pub fn as_tool_mode(mut self) -> CommandDef {
        self.tool_mode = true;
        self
    }

    /// Sets the function that proposes parameter values for the parameter prompt.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()));
    /// assert!(clear.suggest.is_none());
    /// let clear = clear.with_suggest(|_, _, _| None);
    /// assert!(clear.suggest.is_some());
    /// ```
    pub fn with_suggest(mut self, suggest: SuggestFn) -> CommandDef {
        self.suggest = Some(suggest);
        self
    }

    /// Sets the function that decides whether the parameter prompt opens before a run and which
    /// fields and choices it shows.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId, PromptField, PromptLayout};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()));
    /// assert!(clear.prompt.is_none());
    /// let clear = clear.with_prompt(|session| {
    ///     session
    ///         .active()
    ///         .map(|_| PromptLayout::new(vec![PromptField::new("all")]))
    /// });
    /// assert!(clear.prompt.is_some());
    /// ```
    pub fn with_prompt(mut self, prompt: PromptFn) -> CommandDef {
        self.prompt = Some(prompt);
        self
    }

    /// Sets the function that proposes the values the parameter prompt opens with. It runs only
    /// when the parameter prompt opens.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::ParamValues;
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()));
    /// assert!(clear.start.is_none());
    /// let clear = clear.with_start(|_, _| ParamValues::new());
    /// assert!(clear.start.is_some());
    /// ```
    pub fn with_start(mut self, start: StartFn) -> CommandDef {
        self.start = Some(start);
        self
    }

    /// Marks the command as one that needs the system clipboard read before it runs.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.paste").unwrap();
    /// let paste = CommandDef::new(id, "Paste notes", |_, _| Ok(()));
    /// assert!(!paste.reads_system_clipboard);
    /// assert!(paste.with_system_clipboard_read().reads_system_clipboard);
    /// ```
    pub fn with_system_clipboard_read(mut self) -> CommandDef {
        self.reads_system_clipboard = true;
        self
    }

    /// Sets the default shortcut.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId, KeyChord};
    ///
    /// let chord = KeyChord::parse("Mod+K").unwrap();
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(())).with_shortcut(chord);
    /// assert_eq!(clear.default_shortcut, Some(chord));
    /// ```
    pub fn with_shortcut(mut self, chord: KeyChord) -> CommandDef {
        self.default_shortcut = Some(chord);
        self
    }

    /// Sets what the command does, in English, for its tooltip.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()))
    ///     .with_tip("Remove every note.");
    /// assert_eq!(clear.tip, "Remove every note.");
    /// ```
    pub fn with_tip(mut self, tip: &str) -> CommandDef {
        self.tip = tip.to_owned();
        self
    }

    /// Limits the command's shortcuts to the panel `panel`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId, PanelId};
    ///
    /// let panel = PanelId::parse("notes.view").unwrap();
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()))
    ///     .with_shortcut_panel(panel.clone());
    /// assert_eq!(clear.shortcut_panel, Some(panel));
    /// ```
    pub fn with_shortcut_panel(mut self, panel: PanelId) -> CommandDef {
        self.shortcut_panel = Some(panel);
        self
    }

    /// Sets the parameters a run takes.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::{ParamDef, ParamName, ParamSchema, ParamType, Value};
    ///
    /// let all = ParamDef {
    ///     name: ParamName::new("all").unwrap(),
    ///     label: "All".into(),
    ///     tip: String::new(),
    ///     ty: ParamType::Bool,
    ///     default: Some(Value::Bool(false)),
    /// };
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()))
    ///     .with_params(ParamSchema::new(vec![all]).unwrap());
    /// assert_eq!(clear.params.defs().len(), 1);
    /// ```
    pub fn with_params(mut self, params: ParamSchema) -> CommandDef {
        self.params = params;
        self
    }

    /// Sets the test for whether the command can run now.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandDef, CommandId, RegistryBuilder, Session};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()))
    ///     .with_enabled(|session| session.active().is_some());
    /// let session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
    /// assert!(!(clear.enabled)(&session));
    /// ```
    pub fn with_enabled(
        mut self,
        enabled: impl Fn(&Session) -> bool + Send + Sync + 'static,
    ) -> CommandDef {
        self.enabled = Arc::new(enabled);
        self
    }

    /// Gives the command a check of kind `kind` that is on while `checked` returns true.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CheckKind, CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.show_ruler").unwrap();
    /// let show = CommandDef::new(id, "Show ruler", |_, _| Ok(()))
    ///     .with_checked(CheckKind::Toggle, |_| true);
    /// assert_eq!(show.checked.unwrap().0, CheckKind::Toggle);
    /// ```
    pub fn with_checked(
        mut self,
        kind: CheckKind,
        checked: impl Fn(&Session) -> bool + Send + Sync + 'static,
    ) -> CommandDef {
        self.checked = Some((kind, Arc::new(checked)));
        self
    }

    /// Sets the test for whether the command can run now, and the key of the message that says
    /// why it cannot while the test fails.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::QualifiedName;
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let reason = QualifiedName::parse("notes.needs_document").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |_, _| Ok(()))
    ///     .with_enabled_because(|session| session.active().is_some(), reason.clone());
    /// assert_eq!(clear.disabled_reason, Some(reason));
    /// ```
    pub fn with_enabled_because(
        mut self,
        enabled: impl Fn(&Session) -> bool + Send + Sync + 'static,
        reason: QualifiedName,
    ) -> CommandDef {
        self.enabled = Arc::new(enabled);
        self.disabled_reason = Some(reason);
        self
    }

    /// Gives the command a more specific reason: while it is disabled and `when` holds, the
    /// message keyed `reason` is the reason given, in place of the one `with_enabled_because`
    /// set.
    pub(crate) fn with_reason_when(
        mut self,
        when: impl Fn(&Session) -> bool + Send + Sync + 'static,
        reason: QualifiedName,
    ) -> CommandDef {
        self.reason_when = Some((Arc::new(when), reason));
        self
    }
}

impl fmt::Debug for CommandDef {
    /// Prints the id and the label; the closures have no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandDef")
            .field("id", &self.id)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// What a menu or palette shows for one command now.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::{CommandId, CommandStatus};
///
/// let status = CommandStatus {
///     id: CommandId::parse("notes.clear").unwrap(),
///     label: "Clear notes".into(),
///     shortcut: None,
///     enabled: true,
/// };
/// assert!(status.enabled);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandStatus {
    /// The command's id, which is also the key of its label's message.
    pub id: CommandId,
    /// The command's English text, for use when no translation has the key.
    pub label: String,
    /// A chord that runs the command, normalized for the session's platform.
    pub shortcut: Option<KeyChord>,
    /// Whether the command can run now.
    pub enabled: bool,
}

/// Why a command did not run, or failed.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{CommandError, CommandId, RegistryBuilder, Session};
/// use seamwright_doc::ParamValues;
///
/// let mut session = Session::new(Arc::new(RegistryBuilder::new().build().unwrap()));
/// let id = CommandId::parse("notes.clear").unwrap();
/// let error = session.run(&id, &ParamValues::new(), None).unwrap_err();
/// assert_eq!(error, CommandError::UnknownCommand(id));
/// ```
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CommandError {
    /// No command has the id.
    #[error("command `{0}` is not registered")]
    UnknownCommand(CommandId),
    /// The command cannot run now.
    #[error("command `{0}` is disabled")]
    Disabled(CommandId),
    /// The parameters do not fit the command's schema.
    #[error("{0}")]
    Params(SchemaError),
    /// The command needs an active document and there is none.
    #[error("no document is active")]
    NoActiveDocument,
    /// The command needs the document's file path and the document has none.
    #[error("the document has no file path")]
    NoPath,
    /// No registered format reads or writes the path's extension.
    #[error("no file format handles `{}`", .path.display())]
    NoFormat {
        /// The path given.
        path: PathBuf,
    },
    /// The document has changes that the command would lose, and the run did not allow that.
    #[error("the document has unsaved changes")]
    UnsavedChanges,
    /// An edit was refused.
    #[error("{0}")]
    Edit(EditError),
    /// A file could not be read as its format.
    #[error("cannot read `{}`: {error}", .path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// The located fault.
        error: ReadError,
    },
    /// A document could not be written as the file's format.
    #[error("cannot write `{}`: {error}", .path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// The fault.
        error: WriteError,
    },
    /// The operating system refused a file operation.
    #[error("file operation on `{}` failed: {message}", .path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The operating system's own error text.
        message: String,
    },
    /// The command itself refused. The message is in the namespace of the command's mod.
    #[error("the command failed: {}", .0.key())]
    Failed(Message),
}

impl From<EditError> for CommandError {
    fn from(error: EditError) -> CommandError {
        CommandError::Edit(error)
    }
}

/// What a running command works with: the session, and the undo label and gesture of this run.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, Registry, RegistryError, Session};
/// use seamwright_doc::{KindId, KindSchema, ParamSchema, ParamValues};
///
/// struct Notes;
///
/// impl Mod for Notes {
///     fn namespace(&self) -> &str {
///         "notes"
///     }
///
///     fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
///         let note = KindId::parse("notes.note").unwrap();
///         registrar.section(1, None)?;
///         registrar.kind(KindSchema { id: note.clone(), label: "Note".into(), params: ParamSchema::empty() })?;
///         let add = CommandId::parse("notes.add").unwrap();
///         registrar.command(CommandDef::new(add, "Add note", move |context, _params| {
///             context.edit_active(|tx| Ok(tx.insert(&note, ParamValues::new())?))?;
///             Ok(())
///         }))
///     }
/// }
///
/// let registry = Arc::new(Registry::from_mods([&Notes as &dyn Mod]).unwrap());
/// let mut session = Session::new(registry);
/// session.add_document(session.new_editor(), None, Vec::new());
/// let add = CommandId::parse("notes.add").unwrap();
/// session.run(&add, &ParamValues::new(), None).unwrap();
/// let editor = session.active_document().unwrap().editor();
/// assert_eq!(editor.document().len(), 1);
/// assert_eq!(editor.history().undo_label().map(|label| label.key().to_string()), Some("notes.add".into()));
/// ```
pub struct CommandContext<'a> {
    /// The session the command runs in.
    session: &'a mut Session,
    /// The undo label of this run.
    label: Message,
    /// The gesture every edit of this run is recorded with.
    gesture: GestureId,
    /// The selection the run asked for, applied by the session when the run succeeds.
    selection: Option<Selection>,
    /// The clipboard fragment the run asked for, applied by the session when the run succeeds.
    clipboard: Option<Fragment>,
    /// The view state the run asked for, applied by the session when the run succeeds.
    view_state: Option<ViewState>,
    /// The applied named view the run asked for, applied by the session when the run succeeds.
    applied_view: Option<Option<ObjectId>>,
    /// The pending edit the run asked for (`Some(None)` clears it), applied by the session when the
    /// run succeeds.
    pending_edit: Option<Option<PendingEditFn>>,
    /// Whether this run has already written the active document's pending edit.
    pending_written: bool,
}

impl fmt::Debug for CommandContext<'_> {
    /// Prints the run's label and gesture and which requests it holds; the pending edit shows as
    /// present or absent because a closure has no text form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandContext")
            .field("session", &self.session)
            .field("label", &self.label)
            .field("gesture", &self.gesture)
            .field("selection", &self.selection)
            .field("clipboard", &self.clipboard)
            .field("view_state", &self.view_state)
            .field("applied_view", &self.applied_view)
            .field(
                "pending_edit",
                &self.pending_edit.as_ref().map(|edit| edit.is_some()),
            )
            .field("pending_written", &self.pending_written)
            .finish()
    }
}

impl<'a> CommandContext<'a> {
    /// The context of one run of the command `id`. With no `gesture` the run gets a fresh one,
    /// so all its edits form one undo step.
    pub(crate) fn new(
        session: &'a mut Session,
        id: &CommandId,
        gesture: Option<GestureId>,
    ) -> CommandContext<'a> {
        CommandContext {
            session,
            label: Message::new(id.name().clone()),
            gesture: gesture.unwrap_or_else(GestureId::fresh),
            selection: None,
            clipboard: None,
            view_state: None,
            applied_view: None,
            pending_edit: None,
            pending_written: false,
        }
    }

    /// Takes the pending edit the run asked for, if any.
    pub(crate) fn take_pending_edit(&mut self) -> Option<Option<PendingEditFn>> {
        self.pending_edit.take()
    }

    /// Sets the pending edit of the active document after the run, or clears it with `None`. The
    /// session applies it only when the run succeeds and records no undo step. A later call
    /// replaces an earlier one.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.hold").unwrap();
    /// let hold = CommandDef::new(id, "Hold", |context, _params| {
    ///     context.set_pending_edit(Some(Arc::new(|_editor, _gesture| Ok(()))));
    ///     Ok(())
    /// });
    /// assert_eq!(hold.label, "Hold");
    /// ```
    pub fn set_pending_edit(&mut self, edit: Option<PendingEditFn>) {
        self.pending_edit = Some(edit);
    }

    /// Writes the active document's pending edit with the active editor and this run's gesture,
    /// at most once per run; a later call in the same run does nothing. The pending edit stays
    /// installed. Editing, undo, redo, save and close call it first. With no active document the
    /// result is `NoActiveDocument`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.save").unwrap();
    /// let save = CommandDef::new(id, "Save", |context, _params| context.write_pending_edit());
    /// assert_eq!(save.label, "Save");
    /// ```
    pub fn write_pending_edit(&mut self) -> Result<(), CommandError> {
        if self.pending_written {
            return Ok(());
        }
        let gesture = self.gesture;
        let document = self
            .session
            .active_document_mut()
            .ok_or(CommandError::NoActiveDocument)?;
        self.pending_written = true;
        if let Some(edit) = document.pending_edit() {
            seamwright_prof::scope!(crate::prof::CMD, "pending_edit");
            edit(document.editor_mut(), gesture)?;
        }
        Ok(())
    }

    /// Takes the clipboard fragment the run asked for, if any.
    pub(crate) fn take_clipboard(&mut self) -> Option<Fragment> {
        self.clipboard.take()
    }

    /// Asks for `fragment` to become the session's clipboard. The session stores it, as
    /// `Session::set_clipboard` does, only when the run succeeds. A later call replaces an earlier
    /// one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::{Document, Fragment};
    ///
    /// let id = CommandId::parse("notes.copy_nothing").unwrap();
    /// let copy = CommandDef::new(id, "Copy nothing", |context, _params| {
    ///     context.set_clipboard(Fragment::extract(&Document::new(), &[]).unwrap());
    ///     Ok(())
    /// });
    /// assert_eq!(copy.label, "Copy nothing");
    /// ```
    pub fn set_clipboard(&mut self, fragment: Fragment) {
        self.clipboard = Some(fragment);
    }

    /// Takes the view state the run asked for, if any.
    pub(crate) fn take_view_state(&mut self) -> Option<ViewState> {
        self.view_state.take()
    }

    /// Sets the view state of the active document after the run. The session applies it only when
    /// the run succeeds, records no undo step and does not mark the document modified. A later call
    /// replaces an earlier one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::view::ViewState;
    ///
    /// let id = CommandId::parse("notes.reset_view").unwrap();
    /// let reset = CommandDef::new(id, "Reset view", |context, _params| {
    ///     context.set_view_state(ViewState::new());
    ///     Ok(())
    /// });
    /// assert_eq!(reset.label, "Reset view");
    /// ```
    pub fn set_view_state(&mut self, state: ViewState) {
        self.view_state = Some(state);
    }

    /// Takes the applied view the run asked for, if any.
    pub(crate) fn take_applied_view(&mut self) -> Option<Option<ObjectId>> {
        self.applied_view.take()
    }

    /// Sets the named view the active document counts as applied last, or none, after the run. The
    /// session applies it only when the run succeeds and records no undo step. A later call
    /// replaces an earlier one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.forget_view").unwrap();
    /// let forget = CommandDef::new(id, "Forget view", |context, _params| {
    ///     context.set_applied_view(None);
    ///     Ok(())
    /// });
    /// assert_eq!(forget.label, "Forget view");
    /// ```
    pub fn set_applied_view(&mut self, view: Option<ObjectId>) {
        self.applied_view = Some(view);
    }

    /// Takes the selection the run asked for, if any.
    pub(crate) fn take_selection(&mut self) -> Option<Selection> {
        self.selection.take()
    }

    /// Sets the selection of the active document after the run. The session applies it before it
    /// drops ids of removed objects, and ignores it when the run fails. A later call replaces an
    /// earlier one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId, Selection};
    ///
    /// let id = CommandId::parse("notes.deselect").unwrap();
    /// let deselect = CommandDef::new(id, "Deselect", |context, _params| {
    ///     context.set_selection(Selection::new());
    ///     Ok(())
    /// });
    /// assert_eq!(deselect.label, "Deselect");
    /// ```
    pub fn set_selection(&mut self, selection: Selection) {
        self.selection = Some(selection);
    }

    /// The session the command runs in.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandError, CommandId};
    ///
    /// let id = CommandId::parse("notes.count").unwrap();
    /// let count = CommandDef::new(id, "Count", |context, _params| {
    ///     match context.session().active() {
    ///         Some(_) => Ok(()),
    ///         None => Err(CommandError::NoActiveDocument),
    ///     }
    /// });
    /// assert_eq!(count.label, "Count");
    /// ```
    pub fn session(&self) -> &Session {
        self.session
    }

    /// The undo label of this run: the message keyed by the command's id.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.clear").unwrap();
    /// let clear = CommandDef::new(id, "Clear notes", |context, _params| {
    ///     assert_eq!(context.label().key().to_string(), "notes.clear");
    ///     Ok(())
    /// });
    /// assert_eq!(clear.id.to_string(), "notes.clear");
    /// ```
    pub fn label(&self) -> &Message {
        &self.label
    }

    /// Writes the pending edit, then runs `f` and every registered after-edit rule as one recorded
    /// edit of the active document and returns the result of `f`.
    ///
    /// When `f` or a rule fails, everything the edit did is rolled back. Every edit of one run joins the same
    /// undo step. With no active document the result is `NoActiveDocument`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    /// use seamwright_doc::{KindId, ParamValues};
    ///
    /// let id = CommandId::parse("notes.add").unwrap();
    /// let add = CommandDef::new(id, "Add note", |context, _params| {
    ///     let note = KindId::parse("notes.note").unwrap();
    ///     context.edit_active(|tx| Ok(tx.insert(&note, ParamValues::new())?))?;
    ///     Ok(())
    /// });
    /// assert_eq!(add.label, "Add note");
    /// ```
    pub fn edit_active<R>(
        &mut self,
        f: impl FnOnce(&mut Transaction<'_>) -> Result<R, CommandError>,
    ) -> Result<R, CommandError> {
        self.write_pending_edit()?;
        let registry = Arc::clone(self.session.registry());
        let (label, gesture) = (&self.label, self.gesture);
        let document = self
            .session
            .active_document_mut()
            .ok_or(CommandError::NoActiveDocument)?;
        document
            .editor_mut()
            .edit(label, Some(gesture), |transaction| {
                let result = f(transaction)?;
                seamwright_prof::scope!(crate::prof::CMD, "after_edit");
                for rule in registry.after_edit_rules() {
                    rule(transaction)?;
                }
                Ok(result)
            })
    }

    /// The editor of the active document, for undo, redo and the saved mark, after the pending edit
    /// is written. With no active document the result is `NoActiveDocument`.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.undo").unwrap();
    /// let undo = CommandDef::new(id, "Undo", |context, _params| {
    ///     context.active_editor_mut()?.undo()?;
    ///     Ok(())
    /// });
    /// assert_eq!(undo.label, "Undo");
    /// ```
    pub fn active_editor_mut(&mut self) -> Result<&mut Editor, CommandError> {
        self.write_pending_edit()?;
        let document = self.session.active_document_mut();
        Ok(document.ok_or(CommandError::NoActiveDocument)?.editor_mut())
    }

    /// The file path of the active document, if there is an active document and it has one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandError, CommandId};
    ///
    /// let id = CommandId::parse("notes.reveal").unwrap();
    /// let reveal = CommandDef::new(id, "Reveal", |context, _params| {
    ///     context.active_path().map(|_| ()).ok_or(CommandError::NoPath)
    /// });
    /// assert_eq!(reveal.label, "Reveal");
    /// ```
    pub fn active_path(&self) -> Option<&Path> {
        self.session.active_document()?.path()
    }

    /// Sets the file path of the active document. With no active document the result is
    /// `NoActiveDocument`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.rename").unwrap();
    /// let rename = CommandDef::new(id, "Rename", |context, _params| {
    ///     context.set_active_path(PathBuf::from("notes.seamwright"))
    /// });
    /// assert_eq!(rename.label, "Rename");
    /// ```
    pub fn set_active_path(&mut self, path: PathBuf) -> Result<(), CommandError> {
        let document = self.session.active_document_mut();
        document
            .ok_or(CommandError::NoActiveDocument)?
            .set_path(path);
        Ok(())
    }

    /// Adds a document to the session and makes it the active one.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.new").unwrap();
    /// let new = CommandDef::new(id, "New", |context, _params| {
    ///     let editor = context.session().new_editor();
    ///     context.add_document(editor, None, Vec::new());
    ///     Ok(())
    /// });
    /// assert_eq!(new.label, "New");
    /// ```
    pub fn add_document(
        &mut self,
        editor: Editor,
        path: Option<PathBuf>,
        load_warnings: Vec<LoadWarning>,
    ) -> DocumentHandle {
        self.session.add_document(editor, path, load_warnings)
    }

    /// Closes the active document, whether or not it has unsaved changes, and ends a running
    /// tool. With no active document the result is `NoActiveDocument`.
    ///
    /// The document after the closed one in handle order becomes active, else the one before
    /// it, else none.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::{CommandDef, CommandId};
    ///
    /// let id = CommandId::parse("notes.drop").unwrap();
    /// let drop = CommandDef::new(id, "Drop", |context, _params| context.close_active());
    /// assert_eq!(drop.label, "Drop");
    /// ```
    pub fn close_active(&mut self) -> Result<(), CommandError> {
        self.write_pending_edit()?;
        if self.session.close_active() {
            Ok(())
        } else {
            Err(CommandError::NoActiveDocument)
        }
    }
}
