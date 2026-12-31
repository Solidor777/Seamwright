// SPDX-License-Identifier: GPL-3.0-only
//! Invoking a command: the system file pickers and the prompt that asks for the parameters a
//! command lacks.
//!
//! One invocation path serves menus, the palette, toolbars, context menus and shortcuts. It
//! asks for a missing file path through a picker when there is one, and for any other missing
//! parameter through a prompt generated from the command's schema.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::task::Poll;

use egui::{Context, Response};
use glam::{DVec2, DVec3};
use seamwright_cmd::{
    CommandDef, CommandId, DocumentHandle, PromptField, PromptLayout, Session, SuggestFn,
};
use seamwright_doc::{
    ChoiceOption, ParamDef, ParamGroup, ParamName, ParamSchema, ParamType, ParamValues, Value,
};

use crate::editors::{names_its_axes, show_field};
use crate::panel_context::PanelEffect;
use crate::property_heading::{property_heading, rows_by_property};
use crate::unit_overrides::{UnitOverrides, holds_length, prompt_scope};
use crate::{
    DisplayUnits, EditorEnv, FieldValue, ParamChange, ParamEdit, SchemaOwner, Strings, Text, labels,
};

#[cfg(test)]
mod tests;

/// How long the window waits before it looks again at a file picker that is still open. Frames
/// stop when nothing changes, so the shell asks for the next one; 100 ms is the longest an answer
/// waits to be noticed.
pub(crate) const PICK_POLL: std::time::Duration = std::time::Duration::from_millis(100);

/// A file picker the shell opened for a command and is waiting on.
pub(crate) struct PickInFlight {
    /// The picker's answer, once it comes.
    pub(crate) pick: PendingPick,
    /// The command that gets the chosen path.
    pub(crate) command: CommandId,
    /// The name of the path parameter the answer fills.
    pub(crate) param: ParamName,
    /// The document that was active when the picker opened. The command runs on it, so an answer
    /// that comes after the user switched documents still reaches the right one.
    pub(crate) document: Option<DocumentHandle>,
}

/// The source of the interface id of the parameter prompt.
const PROMPT_ID: &str = "param_prompt";

/// The answer of a file picker that is still open.
///
/// The shell polls it once per frame, so the window keeps drawing and answering input while the
/// user chooses. It resolves to the chosen path, or to `None` when the user cancelled or the
/// picker could not open.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
/// use std::task::Poll;
///
/// use seamwright_ui::PendingPick;
///
/// let (reply, pending) = PendingPick::channel();
/// assert_eq!(pending.poll(), Poll::Pending);
/// reply.send(Some(PathBuf::from("front.seamwright")));
/// assert_eq!(pending.poll(), Poll::Ready(Some(PathBuf::from("front.seamwright"))));
/// ```
#[derive(Debug)]
pub struct PendingPick {
    /// Where the picker's answer arrives.
    answer: Receiver<Option<PathBuf>>,
}

/// The sending end of a [`PendingPick`], held by whatever runs the picker.
///
/// Dropping it without sending resolves the pick as cancelled.
///
/// # Examples
///
/// ```
/// use std::task::Poll;
///
/// use seamwright_ui::PendingPick;
///
/// let (reply, pending) = PendingPick::channel();
/// drop(reply);
/// assert_eq!(pending.poll(), Poll::Ready(None));
/// ```
#[derive(Debug)]
pub struct PickReply {
    /// Where the answer goes.
    sender: Sender<Option<PathBuf>>,
}

impl PendingPick {
    /// A pick with its sending end. The answer arrives from any thread.
    pub fn channel() -> (PickReply, PendingPick) {
        let (sender, answer) = mpsc::channel();
        (PickReply { sender }, PendingPick { answer })
    }

    /// A pick that has already been answered with `answer`.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use seamwright_ui::PendingPick;
    ///
    /// assert_eq!(PendingPick::answered(None).poll(), Poll::Ready(None));
    /// ```
    pub fn answered(answer: Option<PathBuf>) -> PendingPick {
        let (reply, pending) = PendingPick::channel();
        reply.send(answer);
        pending
    }

    /// The answer, once the picker has given it. A picker that vanished without answering counts
    /// as cancelled. The answer is given once: ask again after `Ready` and the pick is cancelled.
    pub fn poll(&self) -> Poll<Option<PathBuf>> {
        match self.answer.try_recv() {
            Ok(answer) => Poll::Ready(answer),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Ready(None),
        }
    }
}

impl PickReply {
    /// Gives the picker's answer: the chosen path, or `None` when the user cancelled.
    pub fn send(self, answer: Option<PathBuf>) {
        // A closed receiver means the shell no longer waits for this answer.
        self.sender.send(answer).ok();
    }
}

/// The system file pickers.
///
/// The shell calls a provider when the only parameter a command lacks is a file path, and when
/// the user presses the browse button of a path row in a parameter prompt. A call returns at once
/// with a [`PendingPick`] and never blocks the window; the shell polls the pick each frame. The
/// answer is `None` when the user cancelled.
///
/// # Examples
///
/// ```
/// use std::path::PathBuf;
/// use std::task::Poll;
///
/// use seamwright_ui::{FileDialogs, PendingPick};
///
/// struct Fixed;
///
/// impl FileDialogs for Fixed {
///     fn pick_open(&self, _title: &str, _extensions: &[String]) -> PendingPick {
///         PendingPick::answered(Some(PathBuf::from("front.seamwright")))
///     }
///
///     fn pick_save(
///         &self,
///         _title: &str,
///         _extensions: &[String],
///         suggested_name: &str,
///     ) -> PendingPick {
///         PendingPick::answered(Some(PathBuf::from(suggested_name)))
///     }
/// }
///
/// let pick = Fixed.pick_save("Save", &[], "Untitled");
/// assert_eq!(pick.poll(), Poll::Ready(Some(PathBuf::from("Untitled"))));
/// ```
pub trait FileDialogs {
    /// Starts asking the user for an existing file to read. `title` names the command, and
    /// `extensions` are the file extensions to offer, without the dot; none offers every file.
    fn pick_open(&self, title: &str, extensions: &[String]) -> PendingPick;

    /// Starts asking the user for a file to write. `suggested_name` is the file name the picker
    /// starts with.
    fn pick_save(&self, title: &str, extensions: &[String], suggested_name: &str) -> PendingPick;
}

/// Starts the picker a path parameter of type `ty` asks for, or `None` when `ty` is not a path.
pub(crate) fn start_pick(
    dialogs: &dyn FileDialogs,
    title: &str,
    ty: &ParamType,
    strings: &Strings,
    session: &Session,
) -> Option<PendingPick> {
    let ParamType::FilePath { save, extensions } = ty else {
        return None;
    };
    Some(if *save {
        let suggested = suggested_name(strings, session, extensions);
        dialogs.pick_save(title, extensions, &suggested)
    } else {
        dialogs.pick_open(title, extensions)
    })
}

/// The file name a save picker starts with: the active document's file name, or the untitled
/// text with the first of `extensions` when the document has no file.
pub(crate) fn suggested_name(
    strings: &Strings,
    session: &Session,
    extensions: &[String],
) -> String {
    let file_name = session
        .active_document()
        .and_then(|open| open.path())
        .and_then(Path::file_name);
    if let Some(name) = file_name {
        return name.to_string_lossy().into_owned();
    }
    let untitled = strings.text(Text::DocumentUntitled);
    match extensions.first() {
        Some(extension) => format!("{untitled}.{extension}"),
        None => untitled.to_owned(),
    }
}

/// Gives each path of `params` that `schema` declares as a file to write, and that has no
/// extension, the first extension the schema offers.
pub(crate) fn add_save_extensions(schema: &ParamSchema, params: &mut ParamValues) {
    for def in schema.defs() {
        let ParamType::FilePath {
            save: true,
            extensions,
        } = &def.ty
        else {
            continue;
        };
        let Some(first) = extensions.first() else {
            continue;
        };
        if let Some(Value::Path(path)) = params.get_mut(&def.name)
            && path.extension().is_none()
        {
            *path = path.with_extension(first);
        }
    }
}

/// The value that `edit` makes of `current`.
///
/// A coordinate edit replaces one coordinate, in millimetres, of the current point, which is a 3D
/// point when `ty` is a 3D point type. An angle edit replaces one angle, in radians, of the current
/// rotation. A point or rotation that is not set yet starts at zero.
pub(crate) fn edited(current: &FieldValue, ty: &ParamType, edit: &ParamEdit) -> Value {
    let point = match current {
        FieldValue::Single(Value::Point(point)) => *point,
        _ => DVec2::ZERO,
    };
    let triple = match current {
        FieldValue::Single(Value::Point3(vector) | Value::Rotation(vector)) => *vector,
        _ => DVec3::ZERO,
    };
    let with = |axis: usize, component: f64| {
        let mut vector = triple;
        vector[axis] = component;
        vector
    };
    let is_3d = matches!(ty, ParamType::Point3);
    match edit {
        ParamEdit::Set(value) => value.clone(),
        ParamEdit::PointX(x) if is_3d => Value::Point3(with(0, *x)),
        ParamEdit::PointY(y) if is_3d => Value::Point3(with(1, *y)),
        ParamEdit::PointX(x) => Value::Point(DVec2::new(*x, point.y)),
        ParamEdit::PointY(y) => Value::Point(DVec2::new(point.x, *y)),
        ParamEdit::PointZ(z) => Value::Point3(with(2, *z)),
        ParamEdit::AngleX(x) => Value::Rotation(with(0, *x)),
        ParamEdit::AngleY(y) => Value::Rotation(with(1, *y)),
        ParamEdit::AngleZ(z) => Value::Rotation(with(2, *z)),
    }
}

/// Names the editor `response` of the parameter `def` after its visible label `label`, as a
/// screen reader reads a row. The fields of a point, 3D point or rotation keep their own axis
/// names.
pub(crate) fn attach_label(response: &Response, label: &Response, name: &str, def: &ParamDef) {
    if !names_its_axes(&def.ty) {
        response.clone().labelled_by(label.id).accessible_name(name);
    }
}

/// Whether a parameter of type `ty` is drawn as a text-style field, the only kind that gives up
/// the keyboard focus on Enter. A prompt gives its initial focus only to such a field, so Enter
/// can still run it.
fn takes_text(ty: &ParamType) -> bool {
    matches!(
        ty,
        ParamType::Text { .. }
            | ParamType::Number { .. }
            | ParamType::Int { .. }
            | ParamType::Point
            | ParamType::Point3
            | ParamType::Rotation
            | ParamType::FilePath { .. }
    )
}

/// What a prompt reads besides the command: the string catalogue, the display units, the pickers
/// and the session.
#[derive(Clone, Copy)]
pub(crate) struct PromptEnv<'a> {
    /// The string catalogue.
    pub(crate) strings: &'a Strings,
    /// The units numbers are shown in.
    pub(crate) units: &'a DisplayUnits,
    /// The length unit the user picked for each property.
    pub(crate) overrides: &'a UnitOverrides,
    /// The system file pickers, when the program has them.
    pub(crate) dialogs: Option<&'a dyn FileDialogs>,
    /// The session, which names the document a save picker suggests a file name from.
    pub(crate) session: &'a Session,
}

/// What the user decided in one frame of a prompt.
#[derive(Debug, PartialEq)]
pub(crate) enum PromptAnswer {
    /// The prompt stays open.
    Open,
    /// The user closed the prompt without running the command.
    Cancel,
    /// The user asked to run the command with these parameters, which pass the schema.
    Run(ParamValues),
}

/// The prompt that asks for the parameters of one command.
pub(crate) struct ParamPrompt {
    /// The command the prompt runs.
    command: CommandId,
    /// The parameters of the command.
    schema: ParamSchema,
    /// The window's title: the command's name.
    title: String,
    /// The value of each parameter, in schema order. A required parameter starts missing.
    values: Vec<FieldValue>,
    /// What stops the command running, shown inside the prompt.
    problem: Option<String>,
    /// Whether the first field still has to take the keyboard focus.
    focus_first: bool,
    /// The picker opened by a browse button, with the index of the path parameter it fills.
    browsing: Option<(usize, PendingPick)>,
    /// The two parameter indices of each proportional pair of the schema, in the order of
    /// `ParamSchema::ratio_links`.
    links: Vec<(usize, usize)>,
    /// Whether each pair of `links` keeps its proportions while a field is edited. Every pair
    /// starts off.
    keep_ratio: Vec<bool>,
    /// The command's function that proposes parameter values, when it has one.
    suggest: Option<SuggestFn>,
}

/// `param` limited to the choice options `field` lists, when it is a choice with at least one of
/// them. Its default is dropped when no longer offered.
fn offered(param: &ParamDef, field: &PromptField) -> ParamDef {
    let (ParamType::Choice { options }, Some(ids)) = (&param.ty, &field.choices) else {
        return param.clone();
    };
    let kept: Vec<ChoiceOption> = options
        .iter()
        .filter(|option| ids.contains(&option.id))
        .cloned()
        .collect();
    if kept.is_empty() {
        return param.clone();
    }
    let default = param.default.clone().filter(
        |value| matches!(value, Value::Choice(id) if kept.iter().any(|option| &option.id == id)),
    );
    ParamDef {
        ty: ParamType::Choice { options: kept },
        default,
        ..param.clone()
    }
}

/// The value the partner field takes when its pair keeps proportions and the edited field goes
/// from `old` to `new`: `other × new / old`. `None` leaves the partner as it is, when either
/// value is not set or `old` is 0.
fn scaled_partner(old: &FieldValue, other: &FieldValue, new: &Value) -> Option<Value> {
    let (
        FieldValue::Single(Value::Number { value: old, .. }),
        FieldValue::Single(Value::Number { value: other, unit }),
        Value::Number { value: new, .. },
    ) = (old, other, new)
    else {
        return None;
    };
    (*old != 0.0).then(|| Value::Number {
        value: other * new / old,
        unit: *unit,
    })
}

impl ParamPrompt {
    /// The window's title: the command's name.
    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    /// A prompt for `def`, titled `title`. Every parameter starts from its default, or missing
    /// when it has none.
    pub(crate) fn new(def: &CommandDef, title: String) -> ParamPrompt {
        let start = |param: &ParamDef| {
            let default = param.default.clone();
            default.map_or(FieldValue::Missing, FieldValue::Single)
        };
        let index_of = |name: &ParamName| {
            def.params
                .defs()
                .iter()
                .position(|param| &param.name == name)
        };
        let links: Vec<(usize, usize)> = def
            .params
            .ratio_links()
            .iter()
            .filter_map(|(a, b)| Some((index_of(a)?, index_of(b)?)))
            .collect();
        ParamPrompt {
            keep_ratio: vec![false; links.len()],
            links,
            command: def.id.clone(),
            schema: def.params.clone(),
            title,
            values: def.params.defs().iter().map(start).collect(),
            problem: None,
            focus_first: true,
            browsing: None,
            suggest: def.suggest,
        }
    }

    /// Makes the field of the parameter `name` open with `value`. Does nothing for a name the prompt
    /// has no field for.
    pub(crate) fn start_with(&mut self, name: &ParamName, value: Value) {
        if let Some(index) = self
            .schema
            .defs()
            .iter()
            .position(|param| &param.name == name)
        {
            self.values[index] = FieldValue::Single(value);
        }
    }

    /// Replaces the fields the command's suggestion function returns, from the active document,
    /// its selection and the values the fields hold now. Does nothing without a suggestion.
    fn apply_suggestion(&mut self, session: &Session) {
        let (Some(suggest), Some(open)) = (self.suggest, session.active_document()) else {
            return;
        };
        let current: ParamValues = self
            .schema
            .defs()
            .iter()
            .zip(&self.values)
            .filter_map(|(param, value)| match value {
                FieldValue::Single(value) => Some((param.name.clone(), value.clone())),
                _ => None,
            })
            .collect();
        let Some(proposed) = suggest(open.editor().document(), open.selection(), &current) else {
            return;
        };
        for (name, value) in proposed {
            if let Some(index) = self
                .schema
                .defs()
                .iter()
                .position(|param| param.name == name)
            {
                self.values[index] = FieldValue::Single(value);
            }
        }
    }

    /// A prompt for the fields of `layout`, titled `title`, each starting from its default. The
    /// command runs with these values only, so every other parameter takes its default. A field
    /// that lists choices offers those options only, in the schema's order; a field that names no
    /// parameter is left out, and a list that names none of a parameter's options offers them all.
    /// A default that is no longer offered leaves the field missing.
    pub(crate) fn laid_out(def: &CommandDef, title: String, layout: &PromptLayout) -> ParamPrompt {
        let kept: Vec<ParamDef> = def
            .params
            .defs()
            .iter()
            .filter_map(|param| {
                let field = layout
                    .fields
                    .iter()
                    .find(|field| field.name == param.name.as_str())?;
                Some(offered(param, field))
            })
            .collect();
        let groups: Vec<ParamGroup> = def
            .params
            .groups()
            .iter()
            .filter_map(|group| {
                let params: Vec<ParamName> = group
                    .params
                    .iter()
                    .filter(|name| kept.iter().any(|param| &param.name == *name))
                    .cloned()
                    .collect();
                (!params.is_empty()).then(|| ParamGroup {
                    params,
                    ..group.clone()
                })
            })
            .collect();
        let schema = ParamSchema::new(kept)
            .and_then(|schema| schema.with_groups(groups))
            .expect("a subset of a valid grouped schema is valid");
        let mut subset = def.clone();
        subset.params = schema;
        ParamPrompt::new(&subset, title)
    }

    /// The command the prompt runs.
    pub(crate) fn command(&self) -> &CommandId {
        &self.command
    }

    /// The parameters the user gave, or the reason the command cannot run with them.
    ///
    /// A required parameter that is still missing is named first. Then a path to write gets its
    /// extension, and last the schema checks every value.
    fn collect(&self, strings: &Strings) -> Result<ParamValues, String> {
        let defs = self.schema.defs();
        let owner = SchemaOwner::Command(&self.command);
        let mut params = ParamValues::new();
        for (param, value) in defs.iter().zip(&self.values) {
            match value {
                FieldValue::Single(value) => {
                    params.insert(param.name.clone(), value.clone());
                }
                _ if param.default.is_none() => {
                    let name = strings.param_label(owner, param);
                    return Err(strings.format(Text::PromptMissing, &[("param", &name)]));
                }
                _ => {}
            }
        }
        add_save_extensions(&self.schema, &mut params);
        match self.schema.resolve(&params) {
            Ok(_) => Ok(params),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Draws the prompt as a modal window over `ctx` and returns what the user decided.
    ///
    /// One row per parameter, in schema order. A path row has a browse button when the program
    /// has file pickers. The first text-style parameter takes the keyboard focus when the prompt
    /// opens. Enter runs only when no widget has the focus, and a text-style field gives up its
    /// focus on Enter, so Enter in one runs too; a focused button, checkbox or choice keeps the
    /// Enter. Escape cancels. Neither acts while a multi-line text field has the focus. A click
    /// outside the window does nothing. Run first takes in the edit in progress, which an editor
    /// commits when it loses the focus, then names a required value still missing or the
    /// schema's refusal inside the prompt, which then stays open.
    ///
    /// A length unit the user picks in a property heading is added to `effects`, keyed by the
    /// prompt's scope.
    pub(crate) fn show(
        &mut self,
        ctx: &Context,
        env: &PromptEnv<'_>,
        effects: &mut Vec<PanelEffect>,
    ) -> PromptAnswer {
        let editor = EditorEnv {
            strings: env.strings,
            units: env.units,
            owner: SchemaOwner::Command(&self.command),
            enabled: true,
        };
        let mut edits: Vec<(usize, ParamChange)> = Vec::new();
        let mut multiline_focus = false;
        let (mut run, mut cancel, mut suggest) = (false, false, false);
        let mut focus_wanted = self.focus_first;
        let all: Vec<&ParamDef> = self.schema.defs().iter().collect();
        let properties = rows_by_property(&self.schema, &all);
        let scope = prompt_scope(&self.command);
        let modal = egui::Modal::new(egui::Id::unique(PROMPT_ID)).show(ctx, |ui| {
            ui.heading(&self.title);
            for (group, params) in properties {
                let property = group.id.to_string();
                let lengths = params.iter().any(|param| holds_length(param));
                let choice = env.overrides.get(&scope, &property);
                let label = env.strings.property_label(group);
                let picked = ui
                    .horizontal(|ui| {
                        property_heading(ui, &label, lengths, choice, env.units.length, env.strings)
                    })
                    .inner;
                if let Some(unit) = picked {
                    effects.push(PanelEffect::SetUnitOverride {
                        scope: scope.clone(),
                        property: property.clone(),
                        unit,
                    });
                }
                let units = env.overrides.units(&scope, &property, env.units);
                let editor = EditorEnv {
                    units: &units,
                    ..editor
                };
                for param in params {
                    let index = self
                        .schema
                        .defs()
                        .iter()
                        .position(|def| def.name == param.name)
                        .expect("a shown parameter belongs to the schema");
                    for (link, _) in self
                        .links
                        .iter()
                        .enumerate()
                        .filter(|(_, (a, b))| index == *a.max(b))
                    {
                        let keep = env.strings.text(Text::PromptKeepRatio);
                        ui.checkbox(&mut self.keep_ratio[link], keep);
                    }
                    let name = env.strings.param_label(editor.owner, param);
                    let tip = env.strings.param_tip(editor.owner, param);
                    let label = labels::tipped(ui.label(&name), tip);
                    let (change, response) = ui
                        .horizontal(|ui| {
                            let value = &self.values[index];
                            let shown = show_field(ui, param, value, &editor);
                            if matches!(param.ty, ParamType::FilePath { .. })
                                && let Some(dialogs) = env.dialogs
                            {
                                let idle = self.browsing.is_none();
                                let browse =
                                    egui::Button::new(env.strings.text(Text::PromptBrowse));
                                if ui.add_enabled(idle, browse).clicked() {
                                    let pick = start_pick(
                                        dialogs,
                                        &self.title,
                                        &param.ty,
                                        env.strings,
                                        env.session,
                                    );
                                    self.browsing = pick.map(|pick| (index, pick));
                                }
                            }
                            shown
                        })
                        .inner;
                    attach_label(&response, &label, &name, param);
                    if focus_wanted && takes_text(&param.ty) {
                        response.request_focus();
                        focus_wanted = false;
                    }
                    let multiline = matches!(
                        param.ty,
                        ParamType::Text {
                            multiline: true,
                            ..
                        }
                    );
                    multiline_focus |= multiline && response.has_focus();
                    edits.extend(change.map(|change| (index, change)));
                }
            }
            if let Some(problem) = &self.problem {
                let colour = ui.visuals().error_fg_color;
                ui.label(egui::RichText::new(problem).color(colour));
            }
            ui.horizontal(|ui| {
                run = ui.button(env.strings.text(Text::PromptRun)).clicked();
                cancel = ui.button(env.strings.text(Text::PromptCancel)).clicked();
                if self.suggest.is_some() {
                    suggest = ui.button(env.strings.text(Text::PromptSuggest)).clicked();
                }
            });
        });
        let closed = modal.should_close() && !modal.backdrop_response.clicked();
        let enter = ctx.input(|input| input.key_pressed(egui::Key::Enter))
            && ctx.memory(|memory| memory.focused().is_none());
        self.focus_first = false;
        for (index, change) in edits {
            let ty = &self.schema.defs()[index].ty;
            let value = edited(&self.values[index], ty, &change.edit);
            for (link, (a, b)) in self.links.iter().enumerate() {
                let partner = match index {
                    _ if !self.keep_ratio[link] => continue,
                    _ if index == *a => *b,
                    _ if index == *b => *a,
                    _ => continue,
                };
                if let Some(scaled) =
                    scaled_partner(&self.values[index], &self.values[partner], &value)
                {
                    self.values[partner] = FieldValue::Single(scaled);
                }
            }
            self.values[index] = FieldValue::Single(value);
        }
        if suggest {
            self.apply_suggestion(env.session);
        }
        if let Some((index, pick)) = self.browsing.take() {
            match pick.poll() {
                Poll::Pending => {
                    self.browsing = Some((index, pick));
                    ctx.request_repaint_after(PICK_POLL);
                }
                Poll::Ready(Some(path)) => {
                    self.values[index] = FieldValue::Single(Value::Path(path));
                }
                Poll::Ready(None) => {}
            }
        }
        if cancel || (closed && !multiline_focus) {
            return PromptAnswer::Cancel;
        }
        if !(run || (enter && !multiline_focus)) {
            return PromptAnswer::Open;
        }
        match self.collect(env.strings) {
            Ok(params) => PromptAnswer::Run(params),
            Err(problem) => {
                self.problem = Some(problem);
                PromptAnswer::Open
            }
        }
    }
}
