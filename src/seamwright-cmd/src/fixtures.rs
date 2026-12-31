// SPDX-License-Identifier: GPL-3.0-only
//! Test fixtures: a small mod of text notes, and helpers that parse names.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::DVec2;
use seamwright_doc::{
    Fragment, KindId, KindSchema, Location, Message, ParamDef, ParamGroup, ParamName, ParamSchema,
    ParamType, ParamValues, QualifiedName, ReadError, ReadErrorKind, Unit, Value,
};

use crate::{
    CommandContext, CommandDef, CommandError, CommandId, DockSide, FormatDef, FormatId, KeyChord,
    MessageDef, Mod, PanelContent, PanelDef, PanelId, PanelItem, PickKind, PointerInput, Preview,
    PreviewShape, Prompt, Registrar, Registry, RegistryError, Selection, Session, Tool, ToolDef,
    ToolError, ToolId, ToolInput, ToolStep, ToolView,
};

/// A fresh, empty folder under the workspace's temporary folder, for a test that writes files.
pub(crate) fn scratch_dir() -> ScratchDir {
    /// The number of the next folder this process makes.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp")
        .join(format!("seamwright-cmd-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).unwrap();
    ScratchDir(dir)
}

/// A scratch folder that moves itself to the recycle bin when it is dropped, so a test run leaves
/// nothing behind in the temporary folder. A folder the system cannot recycle (a file in it is
/// still open) stays where it is.
pub(crate) struct ScratchDir(PathBuf);

impl std::ops::Deref for ScratchDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for ScratchDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        crate::recycle(&self.0);
    }
}

/// The command id `text`.
pub(crate) fn cmd(text: &str) -> CommandId {
    CommandId::parse(text).unwrap()
}

/// The parameter name `text`.
pub(crate) fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// The qualified name `text`.
pub(crate) fn qn(text: &str) -> QualifiedName {
    QualifiedName::parse(text).unwrap()
}

/// The message with the key `key` and no arguments.
pub(crate) fn msg(key: &str) -> Message {
    Message::parse(key).unwrap()
}

/// The kind of a note.
fn note_kind() -> KindId {
    KindId::parse("geo.note").unwrap()
}

/// The definition of a note's text parameter, with the default `default`.
fn text_def(default: Option<&str>) -> ParamDef {
    ParamDef {
        name: pn("text"),
        label: "Text".into(),
        tip: String::new(),
        ty: ParamType::Text {
            multiline: false,
            max_chars: 200,
        },
        default: default.map(|text| Value::Text(text.into())),
    }
}

/// The values of a note with the text `text`.
fn note_values(text: &str) -> ParamValues {
    ParamValues::from([(pn("text"), Value::Text(text.into()))])
}

/// Inserts one note with the text `text` into the active document, as one recorded edit.
fn insert_note(context: &mut CommandContext<'_>, text: &str) -> Result<(), CommandError> {
    context.edit_active(|tx| Ok(tx.insert(&note_kind(), note_values(text))?))?;
    Ok(())
}

/// The definition of a required point parameter named `name`.
fn point_def(name: &str, label: &str) -> ParamDef {
    ParamDef {
        name: pn(name),
        label: label.into(),
        tip: String::new(),
        ty: ParamType::Point,
        default: None,
    }
}

/// The schema with all its parameters in one group named after the kind `id` and labelled `label`.
pub(crate) fn kind_grouped(schema: ParamSchema, id: &KindId, label: &str) -> ParamSchema {
    let params = schema.defs().iter().map(|def| def.name.clone()).collect();
    let group = ParamGroup {
        id: id.name().clone(),
        label: label.to_owned(),
        params,
    };
    schema
        .with_groups(vec![group])
        .expect("one group of every parameter is valid")
}

/// The parameters of a segment: its two end points, both required.
fn segment_params() -> ParamSchema {
    ParamSchema::new(vec![point_def("from", "From"), point_def("to", "To")])
        .unwrap()
        .grouped_as_options()
}

/// Draws a segment from two picked points.
struct SegmentTool {
    /// The first point picked, in millimetres.
    first: Option<DVec2>,
}

impl Tool for SegmentTool {
    fn prompt(&self) -> Prompt {
        let key = match self.first {
            None => "geo.pick_start",
            Some(_) => "geo.pick_end",
        };
        Prompt {
            message: msg(key),
            accepts: vec![PickKind::Point],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let shapes = self.first.map(|first| PreviewShape::Polyline {
            points: vec![first, pointer.release],
            closed: false,
        });
        Preview {
            shapes: shapes.into_iter().collect(),
            ..Preview::default()
        }
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Point(point) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        let Some(first) = self.first else {
            self.first = Some(point);
            return Ok(ToolStep::Continue);
        };
        Ok(ToolStep::Finish(ParamValues::from([
            (pn("from"), Value::Point(first)),
            (pn("to"), Value::Point(point)),
        ])))
    }
}

/// Collects the release points of pointer gestures and finishes with a marker at the last one.
struct TraceTool {
    /// The release point of each gesture received and not taken back, in millimetres.
    points: Vec<DVec2>,
}

impl Tool for TraceTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: msg("geo.pick_end"),
            accepts: vec![
                PickKind::Pointer {
                    stream: true,
                    anchor: None,
                    snap: true,
                },
                PickKind::Back,
                PickKind::Confirm,
            ],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(pointer) => {
                self.points.push(pointer.release);
                Ok(ToolStep::Continue)
            }
            ToolInput::Back => {
                self.points.pop();
                Ok(ToolStep::Continue)
            }
            ToolInput::Confirm => match self.points.last() {
                Some(last) => Ok(ToolStep::Finish(ParamValues::from([(
                    pn("at"),
                    Value::Point(*last),
                )]))),
                None => Err(ToolError::Rejected(msg("geo.refused"))),
            },
            _ => Err(ToolError::UnexpectedInput),
        }
    }
}

/// Inserts an object of the kind `kind` into the active document and asks for a fragment of it to
/// become the clipboard.
fn add_and_copy(context: &mut CommandContext<'_>, kind: &KindId) -> Result<(), CommandError> {
    let id = context.edit_active(|tx| Ok(tx.insert(kind, ParamValues::new())?))?;
    let fragment = context
        .session()
        .active_document()
        .ok_or(CommandError::NoActiveDocument)
        .and_then(|open| {
            Fragment::extract(open.editor().document(), &[id])
                .map_err(|_| CommandError::Failed(msg("geo.refused")))
        })?;
    context.set_clipboard(fragment);
    Ok(())
}

/// A mod of text notes, segments and markers, with commands that succeed, fail, and are
/// disabled, and a tool that draws a segment.
pub(crate) struct GeoMod;

impl Mod for GeoMod {
    fn namespace(&self) -> &str {
        "geo"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.kind(KindSchema {
            id: note_kind(),
            label: "Note".into(),
            params: kind_grouped(
                ParamSchema::new(vec![text_def(Some(""))]).unwrap(),
                &note_kind(),
                "Note",
            ),
        })?;
        registrar.command(
            CommandDef::new(cmd("geo.add_note"), "Add note", |context, params| {
                context.edit_active(|tx| Ok(tx.insert(&note_kind(), params.clone())?))?;
                Ok(())
            })
            .with_params(
                ParamSchema::new(vec![text_def(Some("note"))])
                    .unwrap()
                    .grouped_as_options(),
            )
            .with_shortcut(KeyChord::parse("Mod+Shift+N").unwrap()),
        )?;
        registrar.command(CommandDef::new(
            cmd("geo.add_two_notes"),
            "Add two notes",
            |context, _params| {
                insert_note(context, "first")?;
                insert_note(context, "second")
            },
        ))?;
        registrar.command(CommandDef::new(
            cmd("geo.fail_after_insert"),
            "Fail",
            |context, _params| {
                context.edit_active(|tx| {
                    tx.insert(&note_kind(), note_values("doomed"))?;
                    Err(CommandError::Failed(msg("geo.refused")))
                })
            },
        ))?;
        registrar.command(
            CommandDef::new(cmd("geo.never"), "Never", |_context, _params| Ok(()))
                .with_enabled(|_session| false),
        )?;
        let note_def = ParamDef {
            name: pn("note"),
            label: "Note".into(),
            tip: String::new(),
            ty: ParamType::Ref {
                kinds: vec![note_kind()],
                optional: false,
            },
            default: None,
        };
        registrar.command(
            CommandDef::new(cmd("geo.set_text"), "Set text", |context, params| {
                let (Some(Value::Ref(Some(note))), Some(text)) =
                    (params.get(&pn("note")), params.get(&pn("text")))
                else {
                    return Err(CommandError::Failed(msg("geo.refused")));
                };
                context.edit_active(|tx| Ok(tx.set(*note, &pn("text"), text.clone())?))
            })
            .with_params(
                ParamSchema::new(vec![note_def, text_def(None)])
                    .unwrap()
                    .grouped_as_options(),
            ),
        )?;
        registrar.message(MessageDef::new(qn("geo.refused"), "The note was refused."))?;
        let segment_kind = KindId::parse("geo.segment").unwrap();
        registrar.kind(KindSchema {
            id: segment_kind.clone(),
            label: "Segment".into(),
            params: kind_grouped(segment_params(), &segment_kind, "Segment"),
        })?;
        registrar.command(
            CommandDef::new(
                cmd("geo.add_segment"),
                "Add segment",
                move |context, params| {
                    context.edit_active(|tx| Ok(tx.insert(&segment_kind, params.clone())?))?;
                    Ok(())
                },
            )
            .with_params(segment_params()),
        )?;
        let closed = ParamDef {
            name: pn("closed"),
            label: "Closed".into(),
            tip: String::new(),
            ty: ParamType::Bool,
            default: Some(Value::Bool(false)),
        };
        registrar.tool(ToolDef {
            id: ToolId::parse("geo.segment").unwrap(),
            label: "Segment".into(),
            default_shortcut: None,
            options: ParamSchema::new(vec![closed]).unwrap().grouped_as_options(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: cmd("geo.add_segment"),
            create: Arc::new(|_options| Box::new(SegmentTool { first: None })),
        })?;
        registrar.message(MessageDef::new(
            qn("geo.pick_start"),
            "Pick the start point",
        ))?;
        registrar.message(MessageDef::new(qn("geo.pick_end"), "Pick the end point"))?;
        registrar.message(MessageDef::new(qn("geo.notes_heading"), "Notes"))?;
        registrar.panel(PanelDef {
            id: PanelId::parse("geo.notes").unwrap(),
            label: "Notes".into(),
            tip: String::new(),
            default_dock: DockSide::Right,
            build: Arc::new(notes_panel),
        })?;
        registrar.message(MessageDef::new(
            qn("geo.unsupported"),
            "This file is not supported.",
        ))?;
        registrar.format(FormatDef {
            id: FormatId::parse("geo.read_only").unwrap(),
            label: "Geo text".into(),
            extensions: vec!["geotxt".into()],
            reader: Some(Arc::new(|_bytes, _catalog| {
                Err(ReadError {
                    location: Box::new(Location {
                        entry: None,
                        pointer: None,
                        line: None,
                        column: None,
                    }),
                    kind: ReadErrorKind::Malformed {
                        message: msg("geo.unsupported"),
                    },
                })
            })),
            writer: None,
        })?;
        let marker_kind = KindId::parse("geo.marker").unwrap();
        registrar.kind(KindSchema {
            id: marker_kind.clone(),
            label: "Marker".into(),
            params: kind_grouped(marker_params(), &marker_kind, "Marker"),
        })?;
        let adding_kind = marker_kind.clone();
        registrar.command(
            CommandDef::new(
                cmd("geo.add_marker"),
                "Add marker",
                move |context, params| {
                    context.edit_active(|tx| Ok(tx.insert(&adding_kind, params.clone())?))?;
                    Ok(())
                },
            )
            .with_params(marker_params()),
        )?;
        let selecting_kind = marker_kind.clone();
        registrar.command(CommandDef::new(
            cmd("geo.add_marker_and_select"),
            "Add marker and select",
            move |context, _params| {
                let id = context
                    .edit_active(|tx| Ok(tx.insert(&selecting_kind, ParamValues::new())?))?;
                context.set_selection(Selection::from_ids([id]));
                Ok(())
            },
        ))?;
        let failing_kind = marker_kind.clone();
        registrar.command(CommandDef::new(
            cmd("geo.add_marker_select_and_fail"),
            "Add marker, select it and fail",
            move |context, _params| {
                let id =
                    context.edit_active(|tx| Ok(tx.insert(&failing_kind, ParamValues::new())?))?;
                context.set_selection(Selection::from_ids([id]));
                Err(CommandError::Failed(msg("geo.refused")))
            },
        ))?;
        let copying_kind = marker_kind.clone();
        registrar.command(CommandDef::new(
            cmd("geo.add_marker_and_copy"),
            "Add marker and copy it",
            move |context, _params| add_and_copy(context, &copying_kind),
        ))?;
        let copying_kind = marker_kind.clone();
        registrar.command(CommandDef::new(
            cmd("geo.copy_a_marker_and_fail"),
            "Copy a marker and fail",
            move |context, _params| {
                add_and_copy(context, &copying_kind)?;
                Err(CommandError::Failed(msg("geo.refused")))
            },
        ))?;
        let x = ParamDef {
            name: pn("x"),
            label: "X".into(),
            tip: String::new(),
            ty: ParamType::Number {
                unit: Unit::Millimetre,
                min: 0.0,
                max: 1000.0,
            },
            default: Some(Value::mm(0.0)),
        };
        registrar.command(
            CommandDef::new(
                cmd("geo.move_marker"),
                "Move marker",
                move |context, params| {
                    let Some(Value::Number { value: x, .. }) = params.get(&pn("x")) else {
                        return Err(CommandError::Failed(msg("geo.refused")));
                    };
                    let x = *x;
                    context.edit_active(|tx| {
                        let Some(marker) = tx.document().objects_of_kind(&marker_kind).next()
                        else {
                            return Err(CommandError::Failed(msg("geo.refused")));
                        };
                        let id = marker.id();
                        let y = match marker.value(&pn("at")) {
                            Some(Value::Point(at)) => at.y,
                            _ => 0.0,
                        };
                        Ok(tx.set(id, &pn("at"), Value::Point(DVec2::new(x, y)))?)
                    })
                },
            )
            .with_params(ParamSchema::new(vec![x]).unwrap().grouped_as_options()),
        )?;
        registrar.tool(ToolDef {
            id: ToolId::parse("geo.trace").unwrap(),
            label: "Trace".into(),
            default_shortcut: None,
            options: ParamSchema::empty(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: cmd("geo.add_marker"),
            create: Arc::new(|_options| Box::new(TraceTool { points: Vec::new() })),
        })
    }
}

/// The parameters of a marker: its position, and its size in millimetres.
fn marker_params() -> ParamSchema {
    let at = ParamDef {
        name: pn("at"),
        label: "At".into(),
        tip: String::new(),
        ty: ParamType::Point,
        default: Some(Value::Point(DVec2::ZERO)),
    };
    let size = ParamDef {
        name: pn("size"),
        label: "Size".into(),
        tip: String::new(),
        ty: ParamType::Number {
            unit: Unit::Millimetre,
            min: 0.0,
            max: 1000.0,
        },
        default: Some(Value::mm(10.0)),
    };
    ParamSchema::new(vec![at, size])
        .unwrap()
        .grouped_as_options()
}

/// The content of the notes panel: a heading, then the properties of each note of the active
/// document.
fn notes_panel(session: &Session) -> PanelContent {
    let kind = note_kind();
    let notes = session.active_document().into_iter().flat_map(|open| {
        let notes = open.editor().document().objects_of_kind(&kind);
        notes.map(|note| PanelItem::Properties { object: note.id() })
    });
    let heading = PanelItem::Heading(msg("geo.notes_heading"));
    PanelContent {
        items: std::iter::once(heading).chain(notes).collect(),
    }
}

/// A mod whose command has the default shortcut of `GeoMod`'s add-note command.
pub(crate) struct ClashMod;

impl Mod for ClashMod {
    fn namespace(&self) -> &str {
        "clash"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(
            CommandDef::new(cmd("clash.add"), "Clash add", |_context, _params| Ok(()))
                .with_shortcut(KeyChord::parse("Mod+Shift+N").unwrap()),
        )
    }
}

/// A session over `GeoMod` with one new, active document.
pub(crate) fn geo_session() -> Session {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let mut session = Session::new(Arc::new(registry));
    session.add_document(session.new_editor(), None, Vec::new());
    session
}
