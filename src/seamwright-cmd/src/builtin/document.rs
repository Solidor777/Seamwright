// SPDX-License-Identifier: GPL-3.0-only
//! The document mod: new, open, save, save as, close, undo and redo, the native file format, and
//! two commands the interface runs itself: set a property, and open a recovered copy.
//!
//! Only the set-property command adds an undo step. Saving writes the undo history into the
//! file, so undo still works after the file is reopened.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::DVec3;
use seamwright_doc::native::{self, FILE_EXTENSION};
use seamwright_doc::view::ViewState;
use seamwright_doc::{
    ChoiceOption, EditError, Editor, Message, ParamDef, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, SchemaError, Unit, Value,
};

use crate::retire::write_replacing;
use crate::{
    CommandContext, CommandDef, CommandError, CommandId, DocumentHandle, FormatDef,
    FormatDirection, FormatId, Key, KeyChord, MessageDef, Mod, Modifiers, OpenDocument, Registrar,
    Registry, RegistryError, Session, WriteFn,
};

#[cfg(test)]
mod tests;

/// The id of the command that adds an empty document.
pub const CMD_NEW: &str = "seamwright.new";
/// The id of the command that opens a file as a new document.
pub const CMD_OPEN: &str = "seamwright.open";
/// The id of the command that saves the active document to its file.
pub const CMD_SAVE: &str = "seamwright.save";
/// The id of the command that saves the active document to a chosen file.
pub const CMD_SAVE_AS: &str = "seamwright.save_as";
/// The id of the command that closes the active document.
pub const CMD_CLOSE: &str = "seamwright.close";
/// The id of the command that undoes the last step of the active document.
pub const CMD_UNDO: &str = "seamwright.undo";
/// The id of the command that redoes the last undone step of the active document.
pub const CMD_REDO: &str = "seamwright.redo";
/// The id of the internal command that sets one parameter on a list of objects.
pub const CMD_SET_PARAM: &str = "seamwright.set_param";
/// The id of the internal command that opens a recovered copy of a document.
pub const CMD_OPEN_RECOVERED: &str = "seamwright.open_recovered";
/// The id of the native file format.
pub const FORMAT_NATIVE: &str = "seamwright.native";

/// The name of the file path parameter of the open, save-as and open-recovered commands.
const PATH: &str = "path";
/// The name of the close command's parameter that allows unsaved changes to be lost.
const DISCARD: &str = "discard";
/// The name of the set-property command's parameter that lists the objects to change.
const OBJECTS: &str = "objects";
/// The name of the set-property command's parameter that holds the name of the parameter to
/// set.
const PARAM: &str = "param";
/// The name of the set-property command's parameter that holds the new value.
const VALUE: &str = "value";
/// The name of the set-property command's parameter that says which part of the value to set.
const COMPONENT: &str = "component";
/// The component choice that replaces the whole value.
const WHOLE: &str = "whole";
/// The component choice that replaces the x coordinate of a point or the x angle of a rotation.
const X: &str = "x";
/// The component choice that replaces the y coordinate of a point or the y angle of a rotation.
const Y: &str = "y";
/// The component choice that replaces the z coordinate of a 3D point or the z angle of a rotation.
const Z: &str = "z";
/// The name of the open-recovered command's parameter that holds the path the document gets.
const ORIGINAL: &str = "original";
/// The key of the reason given while no document is open.
const MSG_NO_DOCUMENT: &str = "seamwright.no_document";

/// The key of the reason given while the active document has nothing to undo.
const MSG_NOTHING_TO_UNDO: &str = "seamwright.nothing_to_undo";

/// The key of the reason given while the active document has nothing to redo.
const MSG_NOTHING_TO_REDO: &str = "seamwright.nothing_to_redo";
/// The key of the reason given while the active document can redo but holds a pending edit.
const MSG_REDO_WHILE_PENDING: &str = "seamwright.redo_while_pending";
/// The key of the message for a parameter name that is not a valid name.
const MSG_BAD_NAME: &str = "seamwright.set_param_bad_name";
/// The key of the message for a coordinate edit whose value is not a length.
const MSG_NEEDS_LENGTH: &str = "seamwright.set_param_needs_length";
/// The key of the message for a component edit of a parameter that holds no point or rotation.
const MSG_NEEDS_POINT: &str = "seamwright.set_param_needs_point";
/// The key of the message for a z component edit of a 2D point.
const MSG_NO_Z: &str = "seamwright.set_param_no_z";
/// The key of the message for a component edit of a rotation whose value is not an angle.
const MSG_NEEDS_ANGLE: &str = "seamwright.set_param_needs_angle";

/// The built-in mod of the document commands and the native file format.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::builtin::{CMD_NEW, DocumentMod};
/// use seamwright_cmd::{CommandId, Mod, Registry};
///
/// let registry = Registry::from_mods([&DocumentMod as &dyn Mod]).unwrap();
/// let new = registry.command(&CommandId::parse(CMD_NEW).unwrap()).unwrap();
/// assert_eq!(new.label, "New");
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct DocumentMod;

/// The id `text` of this module as a command id.
fn id(text: &str) -> CommandId {
    CommandId::parse(text).expect("the id constants of this module are qualified names")
}

/// The parameter name `text` of this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter name constants of this module are valid names")
}

/// The chord of `key` with the main shortcut key, and with Shift if `shift`.
fn chord(key: Key, shift: bool) -> KeyChord {
    let modifiers = Modifiers {
        command: true,
        shift,
        ..Modifiers::default()
    };
    KeyChord { key, modifiers }
}

/// A schema of the one parameter `def`.
fn one_param(def: ParamDef) -> ParamSchema {
    ParamSchema::new(vec![def])
        .expect("a single well-formed parameter is a valid schema")
        .grouped_as_options()
}

/// The schema of a required path to a native file, for saving if `save`.
fn path_params(save: bool) -> ParamSchema {
    one_param(ParamDef {
        name: name(PATH),
        label: "File".into(),
        tip: String::new(),
        ty: ParamType::FilePath {
            save,
            extensions: vec![FILE_EXTENSION.to_owned()],
        },
        default: None,
    })
}

/// The error for a run that lacks the parameter `text` in the form its schema gives it.
fn missing(text: &str) -> CommandError {
    CommandError::Params(SchemaError::MissingParam { name: name(text) })
}

/// The path a run was given. The schema makes it required, so its absence is reported as a
/// missing parameter.
fn path_of(params: &ParamValues) -> Result<&Path, CommandError> {
    match params.get(&name(PATH)) {
        Some(Value::Path(path)) => Ok(path),
        _ => Err(missing(PATH)),
    }
}

/// The message of this module with the key `key` and no arguments.
fn message(key: &str) -> Message {
    Message::new(message_key(key))
}

/// The key `key` of this module as a qualified name.
fn message_key(key: &str) -> QualifiedName {
    QualifiedName::parse(key).expect("the message key constants of this module are qualified names")
}

/// The schema of the set-property command.
fn set_param_params() -> ParamSchema {
    let option = |id: &str, label: &str| ChoiceOption {
        id: id.into(),
        label: label.into(),
        tip: String::new(),
    };
    let def = |text: &str, label: &str, ty: ParamType, default: Option<Value>| ParamDef {
        name: name(text),
        label: label.into(),
        tip: String::new(),
        ty,
        default,
    };
    let text = ParamType::Text {
        multiline: false,
        max_chars: 64,
    };
    let components = ParamType::Choice {
        options: vec![
            option(WHOLE, "Whole value"),
            option(X, "X"),
            option(Y, "Y"),
            option(Z, "Z"),
        ],
    };
    ParamSchema::new(vec![
        def(
            OBJECTS,
            "Objects",
            ParamType::RefList { kinds: Vec::new() },
            None,
        ),
        def(PARAM, "Property", text, None),
        def(VALUE, "Value", ParamType::Any, None),
        def(
            COMPONENT,
            "Component",
            components,
            Some(Value::Choice(WHOLE.into())),
        ),
    ])
    .expect("the set-property parameters have distinct names and a default among the choices")
    .grouped_as_options()
}

/// The schema of the open-recovered command: the copy to read, and the path the document gets.
fn open_recovered_params() -> ParamSchema {
    let file = |save| ParamType::FilePath {
        save,
        extensions: vec![FILE_EXTENSION.to_owned()],
    };
    ParamSchema::new(vec![
        ParamDef {
            name: name(PATH),
            label: "Recovered copy".into(),
            tip: String::new(),
            ty: file(false),
            default: None,
        },
        ParamDef {
            name: name(ORIGINAL),
            label: "Original file".into(),
            tip: String::new(),
            ty: file(true),
            default: Some(Value::Path(PathBuf::new())),
        },
    ])
    .expect("the open-recovered parameters have distinct names")
    .grouped_as_options()
}

/// A number given to a component edit.
#[derive(Clone, Copy)]
enum Component {
    /// A length in millimetres.
    Length(f64),
    /// An angle in radians.
    Angle(f64),
}

/// Sets component `axis` (0 for x, 1 for y, 2 for z) of `vector` to `number`.
fn set_axis(vector: &mut DVec3, axis: usize, number: f64) {
    match axis {
        0 => vector.x = number,
        1 => vector.y = number,
        _ => vector.z = number,
    }
}

/// Sets one parameter, or one component of a point or rotation parameter, on every listed object
/// as one recorded edit. A component edit keeps each object's other components: the other
/// coordinate of a 2D point, the other two of a 3D point, the other two angles of a rotation.
fn set_param(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let Some(Value::RefList(objects)) = params.get(&name(OBJECTS)) else {
        return Err(missing(OBJECTS));
    };
    let Some(Value::Text(text)) = params.get(&name(PARAM)) else {
        return Err(missing(PARAM));
    };
    let Some(value) = params.get(&name(VALUE)) else {
        return Err(missing(VALUE));
    };
    let Some(Value::Choice(component)) = params.get(&name(COMPONENT)) else {
        return Err(missing(COMPONENT));
    };
    let Ok(param) = ParamName::new(text) else {
        let bad_name = message(MSG_BAD_NAME).with_arg(name("name"), Value::Text(text.clone()));
        return Err(CommandError::Failed(bad_name));
    };
    if objects.is_empty() {
        return Ok(());
    }
    // The axis index and the number of a component edit. `None` for an edit of the whole value.
    let edit = match (component.as_str(), value) {
        (WHOLE, _) => None,
        (
            axis,
            Value::Number {
                value: number,
                unit: Unit::Millimetre,
            },
        ) => Some((axis, Component::Length(*number))),
        (
            axis,
            Value::Number {
                value: number,
                unit: Unit::Radian,
            },
        ) => Some((axis, Component::Angle(*number))),
        _ => return Err(CommandError::Failed(message(MSG_NEEDS_LENGTH))),
    };
    context.edit_active(|tx| {
        for &object in objects {
            let Some((axis, number)) = edit else {
                tx.set(object, &param, value.clone())?;
                continue;
            };
            let index = match axis {
                X => 0,
                Y => 1,
                _ => 2,
            };
            let current = tx
                .document()
                .object(object)
                .ok_or(EditError::UnknownObject(object))?;
            let refused = |key| Err(CommandError::Failed(message(key)));
            let next = match (current.value(&param), number) {
                (Some(&Value::Point(_)), Component::Length(_)) if index == 2 => {
                    return refused(MSG_NO_Z);
                }
                (Some(&Value::Point(mut point)), Component::Length(mm)) => {
                    if index == 0 {
                        point.x = mm;
                    } else {
                        point.y = mm;
                    }
                    Value::Point(point)
                }
                (Some(&Value::Point3(mut point)), Component::Length(mm)) => {
                    set_axis(&mut point, index, mm);
                    Value::Point3(point)
                }
                (Some(&Value::Rotation(mut angles)), Component::Angle(rad)) => {
                    set_axis(&mut angles, index, rad);
                    Value::Rotation(angles)
                }
                (Some(Value::Rotation(_)), Component::Length(_)) => {
                    return refused(MSG_NEEDS_ANGLE);
                }
                (Some(Value::Point(_) | Value::Point3(_)), Component::Angle(_)) => {
                    return refused(MSG_NEEDS_LENGTH);
                }
                _ => return refused(MSG_NEEDS_POINT),
            };
            tx.set(object, &param, next)?;
        }
        Ok(())
    })
}

/// An operating system refusal of a file operation on `path`.
fn io_error(path: &Path, error: &io::Error) -> CommandError {
    CommandError::Io {
        path: path.to_owned(),
        message: error.to_string(),
    }
}

/// Whether a document is active.
fn has_active(session: &Session) -> bool {
    session.active().is_some()
}

/// Whether the active document holds a pending edit.
fn has_pending_edit(session: &Session) -> bool {
    session
        .active_document()
        .is_some_and(OpenDocument::has_pending_edit)
}

/// Whether the active document's editor passes `test`.
fn active_editor_is(session: &Session, test: fn(&Editor) -> bool) -> bool {
    session
        .active_document()
        .is_some_and(|open| test(open.editor()))
}

/// Reads the file at `path` with the format registered for its extension, and adds it as the
/// active document, saved in `saved_in`.
fn open(
    context: &mut CommandContext<'_>,
    path: &Path,
    saved_in: Option<PathBuf>,
) -> Result<(), CommandError> {
    let registry = Arc::clone(context.session().registry());
    let reader = registry
        .format_for_path(path, FormatDirection::Read)
        .and_then(|format| format.reader.as_ref())
        .ok_or_else(|| CommandError::NoFormat {
            path: path.to_owned(),
        })?;
    let bytes = fs::read(path).map_err(|error| io_error(path, &error))?;
    let loaded = reader(&bytes, registry.catalog()).map_err(|error| CommandError::Read {
        path: path.to_owned(),
        error,
    })?;
    for warning in &loaded.warnings {
        tracing::warn!(path = %path.display(), ?warning, "the file was opened with a warning");
    }
    let catalog = Arc::clone(registry.catalog());
    let editor = Editor::from_parts(loaded.document, loaded.history, catalog);
    context.add_document(editor, saved_in, loaded.warnings);
    context.set_view_state(loaded.view_state.unwrap_or_default());
    Ok(())
}

/// Opens the recovered copy a run names as a modified document. The document gets the path of
/// the file the copy stands in for, or none when that path is empty, and keeps the copy's undo
/// history.
fn open_recovered(
    context: &mut CommandContext<'_>,
    params: &ParamValues,
) -> Result<(), CommandError> {
    let Some(Value::Path(original)) = params.get(&name(ORIGINAL)) else {
        return Err(missing(ORIGINAL));
    };
    let saved_in = (!original.as_os_str().is_empty()).then(|| original.clone());
    open(context, path_of(params)?, saved_in)?;
    context.active_editor_mut()?.mark_unsaved();
    Ok(())
}

/// The writer of the format registered for the extension of `path`.
fn writer_for(registry: &Registry, path: &Path) -> Result<WriteFn, CommandError> {
    registry
        .format_for_path(path, FormatDirection::Write)
        .and_then(|format| format.writer.clone())
        .ok_or_else(|| CommandError::NoFormat {
            path: path.to_owned(),
        })
}

/// Writes `editor`'s document and undo history to `path` by way of `<file name>.tmp` beside
/// it, so a failure leaves any file already at `path` as it was.
fn write_file(
    writer: &WriteFn,
    editor: &Editor,
    view_state: &ViewState,
    path: &Path,
) -> Result<(), CommandError> {
    let mut temporary_name = path
        .file_name()
        .ok_or_else(|| CommandError::NoFormat {
            path: path.to_owned(),
        })?
        .to_owned();
    temporary_name.push(".tmp");
    let written = writer(
        editor.document(),
        Some(editor.history()),
        Some(view_state),
        editor.catalog(),
    );
    let bytes = written.map_err(|error| CommandError::Write {
        path: path.to_owned(),
        error,
    })?;
    write_replacing(path, &path.with_file_name(temporary_name), &bytes)
        .map_err(|error| io_error(path, &error))
}

/// A copy of one open document as it is now, with the file it is saved in, that another thread
/// can write while the session goes on editing.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
/// use std::sync::Arc;
///
/// use seamwright_cmd::Session;
/// use seamwright_cmd::builtin::{DocumentSnapshot, builtin_registry};
///
/// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
/// let path = PathBuf::from("example.seamwright");
/// let handle = session.add_document(session.new_editor(), Some(path.clone()), Vec::new());
/// let snapshot = DocumentSnapshot::of(&session, handle).unwrap().unwrap();
/// assert_eq!(snapshot.path(), path);
/// ```
pub struct DocumentSnapshot {
    /// The document, its history and its catalog as they were.
    editor: Editor,
    /// The view as it was.
    view_state: ViewState,
    /// The file the document is saved in.
    path: PathBuf,
    /// The writer of the format of `path`.
    writer: WriteFn,
}

impl DocumentSnapshot {
    /// The snapshot of the document `handle`, or `None` when no open document has the handle
    /// or the document never was saved. A pending edit is not written first, so the snapshot
    /// holds what the document holds.
    ///
    /// # Errors
    ///
    /// Fails when no format writes the file's extension.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::{DocumentSnapshot, builtin_registry};
    ///
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// let never_saved = session.add_document(session.new_editor(), None, Vec::new());
    /// assert!(DocumentSnapshot::of(&session, never_saved).unwrap().is_none());
    /// ```
    pub fn of(
        session: &Session,
        handle: DocumentHandle,
    ) -> Result<Option<DocumentSnapshot>, CommandError> {
        let Some(open) = session.document(handle) else {
            return Ok(None);
        };
        let Some(path) = open.path() else {
            return Ok(None);
        };
        Ok(Some(DocumentSnapshot {
            writer: writer_for(session.registry(), path)?,
            editor: open.editor().clone(),
            view_state: open.view_state().clone(),
            path: path.to_owned(),
        }))
    }

    /// The file the document is saved in.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::PathBuf;
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::{DocumentSnapshot, builtin_registry};
    ///
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// let path = PathBuf::from("example.seamwright");
    /// let handle = session.add_document(session.new_editor(), Some(path.clone()), Vec::new());
    /// let snapshot = DocumentSnapshot::of(&session, handle).unwrap().unwrap();
    /// assert_eq!(snapshot.path(), path);
    /// ```
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes the document and its undo history to `path`, in the format of the document's own
    /// file, by way of a temporary file beside it.
    ///
    /// # Errors
    ///
    /// Fails when the document cannot be written in the format or the file system refuses.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use std::sync::Arc;
    ///
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::{DocumentSnapshot, builtin_registry};
    ///
    /// let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp");
    /// std::fs::create_dir_all(&temp).unwrap();
    /// let path = temp.join(format!("seamwright-cmd-doc-{}-copy.seamwright", std::process::id()));
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// let handle = session.add_document(session.new_editor(), Some(path.clone()), Vec::new());
    /// let snapshot = DocumentSnapshot::of(&session, handle).unwrap().unwrap();
    /// snapshot.write_to(&path).unwrap();
    /// assert!(path.is_file());
    /// # seamwright_cmd::recycle(&path);
    /// ```
    pub fn write_to(&self, path: &Path) -> Result<(), CommandError> {
        write_file(&self.writer, &self.editor, &self.view_state, path)
    }
}

/// Writes the active document and its undo history to `path` with the format registered for
/// its extension, then marks the document saved.
fn save_to(context: &mut CommandContext<'_>, path: &Path) -> Result<(), CommandError> {
    let writer = writer_for(context.session().registry(), path)?;
    context.write_pending_edit()?;
    let open = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)?;
    write_file(&writer, open.editor(), open.view_state(), path)?;
    context.active_editor_mut()?.mark_saved();
    Ok(())
}

/// Closes the active document, unless it has unsaved changes and `params` does not allow
/// losing them.
fn close(context: &mut CommandContext<'_>, params: &ParamValues) -> Result<(), CommandError> {
    let discard = params.get(&name(DISCARD)) == Some(&Value::Bool(true));
    if context.active_editor_mut()?.is_modified() && !discard {
        return Err(CommandError::UnsavedChanges);
    }
    context.close_active()
}

impl Mod for DocumentMod {
    fn namespace(&self) -> &str {
        "seamwright"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(
            CommandDef::new(id(CMD_NEW), "New", |context, _params| {
                let editor = context.session().new_editor();
                context.add_document(editor, None, Vec::new());
                Ok(())
            })
            .with_shortcut(chord(Key::N, false)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_OPEN), "Open…", |context, params| {
                let path = path_of(params)?;
                open(context, path, Some(path.to_owned()))
            })
            .with_shortcut(chord(Key::O, false))
            .with_params(path_params(false)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_SAVE), "Save", |context, _params| {
                let path: PathBuf = context
                    .active_path()
                    .ok_or(CommandError::NoPath)?
                    .to_owned();
                save_to(context, &path)
            })
            .with_shortcut(chord(Key::S, false))
            .with_enabled_because(has_active, message_key(MSG_NO_DOCUMENT)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_SAVE_AS), "Save As…", |context, params| {
                let path = path_of(params)?;
                save_to(context, path)?;
                context.set_active_path(path.to_owned())
            })
            .with_shortcut(chord(Key::S, true))
            .with_params(path_params(true))
            .with_enabled_because(has_active, message_key(MSG_NO_DOCUMENT)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_CLOSE), "Close", close)
                .with_shortcut(chord(Key::W, false))
                .with_params(one_param(ParamDef {
                    name: name(DISCARD),
                    label: "Discard changes".into(),
                    tip: String::new(),
                    ty: ParamType::Bool,
                    default: Some(Value::Bool(false)),
                }))
                .with_enabled_because(has_active, message_key(MSG_NO_DOCUMENT)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_UNDO), "Undo", |context, _params| {
                context.active_editor_mut()?.undo()?;
                Ok(())
            })
            .with_shortcut(chord(Key::Z, false))
            .with_enabled_because(
                |session| active_editor_is(session, Editor::can_undo),
                message_key(MSG_NOTHING_TO_UNDO),
            ),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_REDO), "Redo", |context, _params| {
                context.active_editor_mut()?.redo()?;
                Ok(())
            })
            .with_shortcut(chord(Key::Z, true))
            .with_enabled_because(
                |session| active_editor_is(session, Editor::can_redo) && !has_pending_edit(session),
                message_key(MSG_NOTHING_TO_REDO),
            )
            .with_reason_when(has_pending_edit, message_key(MSG_REDO_WHILE_PENDING)),
        )?;
        registrar.command(
            CommandDef::new(id(CMD_SET_PARAM), "Set property", set_param)
                .with_params(set_param_params())
                .with_enabled(has_active)
                .internal(),
        )?;
        registrar.command(
            CommandDef::new(
                id(CMD_OPEN_RECOVERED),
                "Open recovered copy",
                open_recovered,
            )
            .with_params(open_recovered_params())
            .internal(),
        )?;
        registrar.message(MessageDef::new(
            message_key(MSG_NO_DOCUMENT),
            "No document is open.",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NOTHING_TO_UNDO),
            "Nothing to undo.",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NOTHING_TO_REDO),
            "Nothing to redo.",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_REDO_WHILE_PENDING),
            "Redo is unavailable while the simulation runs.",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_BAD_NAME),
            "{name} is not a parameter name",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NEEDS_LENGTH),
            "A coordinate edit needs a length in millimetres",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NEEDS_POINT),
            "A component edit needs a point or rotation parameter",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NO_Z),
            "A 2D point has no z coordinate",
        ))?;
        registrar.message(MessageDef::new(
            message_key(MSG_NEEDS_ANGLE),
            "A rotation component edit needs an angle in radians",
        ))?;
        super::delete::register(registrar)?;
        registrar.format(FormatDef {
            id: FormatId::parse(FORMAT_NATIVE)
                .expect("the id constants of this module are qualified names"),
            label: "Seamwright document".into(),
            extensions: vec![FILE_EXTENSION.to_owned()],
            reader: Some(Arc::new(native::read)),
            writer: Some(Arc::new(native::write)),
        })
    }
}
