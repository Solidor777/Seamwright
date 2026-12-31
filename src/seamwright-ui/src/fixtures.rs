// SPDX-License-Identifier: GPL-3.0-only
//! Test fixtures shared by the interface crate's tests: a scratch folder, a small mod of
//! notes and pins, and a wrapper that drives the shell through its accessibility tree.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use glam::{DVec2, DVec3};
use seamwright_cmd::builtin::pattern::ops::objects_bounds;
use seamwright_cmd::control::{
    ControlAnswer, ControlReply, ControlRequest, KeysAction, MouseAction, MouseButton, Place,
};
use seamwright_cmd::{
    CommandDef, CommandError, CommandId, DockSide, Key as ChordKey, KeyChord, MessageDef, Mod,
    PanelContent, PanelDef, PanelId, PanelItem, PickKind, Platform, PointerInput, Preview,
    PreviewShape, Prompt, Registrar, RegistryError, Selection, Session, Tool, ToolDef, ToolError,
    ToolId, ToolInput, ToolStep, ToolView,
};
use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide};
use seamwright_doc::scene::solid_of;
use seamwright_doc::sewing::side_values;
use seamwright_doc::{
    ChoiceOption, Document, KindId, KindSchema, Message, Object, ObjectId, ParamDef, ParamGroup,
    ParamName, ParamSchema, ParamType, ParamValues, QualifiedName, Unit, Value,
};
use seamwright_geom::Aabb;
use seamwright_render::view3d::{Camera, selection_centre};

use seamwright_doc::native;

use crate::{AppDirs, FileDialogs, PendingPick, PickReply, ShellApp, ShellConfig};

/// A fresh, empty folder under the workspace's temporary folder, for a test that writes files.
///
/// The name holds the process id, the time this process made its first folder (in nanoseconds
/// since the Unix epoch) and a counter, so a later process that gets the same process id never
/// meets this process's files. The folder is made with `create_dir`, which fails when the name
/// exists, so a reused folder fails the test instead of leaking its files into it.
pub(crate) fn scratch_dir() -> ScratchDir {
    /// The number of the next folder this process makes.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    /// The time this process made its first folder.
    static STARTED: OnceLock<u128> = OnceLock::new();
    let started = *STARTED.get_or_init(|| {
        let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        since_epoch.map_or(0, |elapsed| elapsed.as_nanos())
    });
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let dir = temp.join(format!(
        "seamwright-ui-{}-{started}-{n}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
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
        seamwright_cmd::recycle(&self.0);
    }
}

/// The parameter name `text`.
fn pn(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// The message with the key `key` and no arguments.
fn msg(key: &str) -> Message {
    Message::parse(key).unwrap()
}

/// The command `id`.
fn cmd(id: &str) -> CommandId {
    CommandId::parse(id).unwrap()
}

/// The definition of the parameter `name` of the type `ty` with the default `default`. Its
/// label is the name with the first letter capitalised.
fn def(name: &str, ty: ParamType, default: Value) -> ParamDef {
    let mut letters = name.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    ParamDef {
        name: pn(name),
        label: first.into_iter().chain(letters).collect(),
        tip: String::new(),
        ty,
        default: Some(default),
    }
}

/// A width in millimetres from 0 to 10 000, with the default `default_mm`.
fn width_def(default_mm: f64) -> ParamDef {
    let ty = ParamType::Number {
        unit: Unit::Millimetre,
        min: 0.0,
        max: 10_000.0,
    };
    def("width", ty, Value::mm(default_mm))
}

/// A single-line text of at most 32 characters named `name`, empty by default.
fn short_text_def(name: &str) -> ParamDef {
    let ty = ParamType::Text {
        multiline: false,
        max_chars: 32,
    };
    def(name, ty, Value::Text(String::new()))
}

/// A position named `anchor`, the origin by default.
fn anchor_def() -> ParamDef {
    def("anchor", ParamType::Point, Value::Point(DVec2::ZERO))
}

/// A whole number named `count` from `min` to `max`, 1 by default.
fn count_def(min: i64, max: i64) -> ParamDef {
    def("count", ParamType::Int { min, max }, Value::Int(1))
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

/// The parameters of a note.
fn note_params() -> ParamSchema {
    let angle = ParamType::Number {
        unit: Unit::Radian,
        min: -TAU,
        max: TAU,
    };
    let option = |id: &str, label: &str| ChoiceOption {
        id: id.into(),
        label: label.into(),
        tip: String::new(),
    };
    let style = ParamType::Choice {
        options: vec![option("plain", "Plain"), option("bold", "Bold")],
    };
    ParamSchema::new(vec![
        width_def(100.0),
        def("angle", angle, Value::rad(0.0)),
        short_text_def("title"),
        def("pinned", ParamType::Bool, Value::Bool(false)),
        def("style", style, Value::Choice("plain".into())),
        anchor_def(),
        count_def(0, 99),
    ])
    .unwrap()
    .grouped_as_options()
}

/// Stamps one note where the user picks, types or confirms.
struct StampTool {
    /// The count every stamped note gets.
    count: Value,
}

impl StampTool {
    /// The step that ends the tool with a note anchored at `anchor`.
    fn finish(&self, anchor: Value) -> ToolStep {
        let values = [(pn("anchor"), anchor), (pn("count"), self.count.clone())];
        ToolStep::Finish(ParamValues::from(values))
    }
}

impl Tool for StampTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: msg("pad.stamp_prompt"),
            accepts: vec![
                PickKind::Point,
                PickKind::Value { name: pn("anchor") },
                PickKind::Confirm,
            ],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Point(point) => Ok(self.finish(Value::Point(point))),
            ToolInput::Value { value, .. } => Ok(self.finish(value)),
            ToolInput::Confirm => Ok(self.finish(Value::Point(DVec2::ZERO))),
            ToolInput::Object(_) | ToolInput::Pointer(_) | ToolInput::Back => {
                Err(ToolError::UnexpectedInput)
            }
        }
    }
}

/// Collects the release points of pointer gestures; Back drops the last one and Confirm ends the
/// tool. Its preview is a polyline through the points.
struct TraceTool {
    /// The release point of each gesture received and not taken back, in millimetres.
    points: Vec<DVec2>,
}

impl Tool for TraceTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: msg("pad.trace_prompt"),
            accepts: vec![
                PickKind::Pointer {
                    stream: false,
                    anchor: self.points.last().copied(),
                    snap: true,
                },
                PickKind::Back,
                PickKind::Confirm,
            ],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview {
            shapes: vec![PreviewShape::Polyline {
                points: self.points.clone(),
                closed: false,
            }],
            ..Preview::default()
        }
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
            ToolInput::Confirm => Ok(ToolStep::Finish(ParamValues::new())),
            _ => Err(ToolError::UnexpectedInput),
        }
    }
}

/// The content of the notes panel: a heading, the number of objects in the active document,
/// and a button that adds a pin.
fn notes_panel(session: &Session) -> PanelContent {
    let open = session.active_document();
    let objects = open.map_or(0, |open| open.editor().document().len());
    let count = Value::Int(i64::try_from(objects).unwrap());
    PanelContent {
        items: vec![
            PanelItem::Heading(msg("pad.note_list")),
            PanelItem::Text(msg("pad.object_count").with_arg(pn("count"), count)),
            PanelItem::CommandButton {
                command: cmd("pad.add_pin"),
            },
        ],
    }
}

/// A mod of notes and pins, with a parameter of every simple type, commands that succeed and
/// fail, a tool and a panel. It has no line in the built-in tables, so its texts show the
/// English it registers.
pub(crate) struct PadMod;

impl Mod for PadMod {
    fn namespace(&self) -> &str {
        "pad"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let note = KindId::parse("pad.note").unwrap();
        registrar.kind(KindSchema {
            id: note.clone(),
            label: "Note".into(),
            params: kind_grouped(note_params(), &note, "Note"),
        })?;
        let pin = KindId::parse("pad.pin").unwrap();
        registrar.kind(KindSchema {
            id: pin.clone(),
            label: "Pin".into(),
            params: kind_grouped(
                ParamSchema::new(vec![width_def(50.0), short_text_def("label")]).unwrap(),
                &pin,
                "Pin",
            ),
        })?;
        let labelled = note.clone();
        registrar.command(
            CommandDef::new(cmd("pad.add_note"), "Add Note", move |context, params| {
                context.edit_active(|tx| Ok(tx.insert(&note, params.clone())?))?;
                Ok(())
            })
            .with_params(
                ParamSchema::new(vec![anchor_def(), count_def(0, 99)])
                    .unwrap()
                    .grouped_as_options(),
            )
            .with_enabled(|session| session.active().is_some()),
        )?;
        let path = ParamDef {
            name: pn("path"),
            label: "File".into(),
            tip: String::new(),
            ty: ParamType::FilePath {
                save: false,
                extensions: vec!["txt".into()],
            },
            default: None,
        };
        let label = ParamDef {
            name: pn("label"),
            label: "Label".into(),
            tip: String::new(),
            ty: ParamType::Text {
                multiline: false,
                max_chars: 32,
            },
            default: None,
        };
        registrar.command(
            CommandDef::new(
                cmd("pad.label_file"),
                "Label File…",
                move |context, params| {
                    let title = params.get(&pn("label")).cloned();
                    let values = ParamValues::from_iter(title.map(|title| (pn("title"), title)));
                    context.edit_active(|tx| Ok(tx.insert(&labelled, values)?))?;
                    Ok(())
                },
            )
            .with_params(
                ParamSchema::new(vec![path, label])
                    .unwrap()
                    .grouped_as_options(),
            )
            .with_enabled(|session| session.active().is_some()),
        )?;
        let styled = KindId::parse("pad.note").unwrap();
        let flag = def("pinned", ParamType::Bool, Value::Bool(false));
        let style = ParamDef {
            default: None,
            ..def(
                "style",
                ParamType::Choice {
                    options: vec![
                        ChoiceOption {
                            id: "plain".into(),
                            label: "Plain".into(),
                            tip: String::new(),
                        },
                        ChoiceOption {
                            id: "bold".into(),
                            label: "Bold".into(),
                            tip: String::new(),
                        },
                    ],
                },
                Value::Choice("plain".into()),
            )
        };
        registrar.command(
            CommandDef::new(
                cmd("pad.style_note"),
                "Style Note…",
                move |context, params| {
                    let style = params.get(&pn("style")).cloned();
                    let values = ParamValues::from_iter(style.map(|style| (pn("style"), style)));
                    context.edit_active(|tx| Ok(tx.insert(&styled, values)?))?;
                    Ok(())
                },
            )
            .with_params(
                ParamSchema::new(vec![flag, style])
                    .unwrap()
                    .grouped_as_options(),
            )
            .with_enabled(|session| session.active().is_some()),
        )?;
        registrar.command(CommandDef::new(
            cmd("pad.add_pin"),
            "Add Pin",
            move |context, _params| {
                context.edit_active(|tx| Ok(tx.insert(&pin, ParamValues::new())?))?;
                Ok(())
            },
        ))?;
        registrar.command(CommandDef::new(
            cmd("pad.fail"),
            "Fail",
            |_context, _params| Err(CommandError::Failed(msg("pad.refused"))),
        ))?;
        for (key, english) in [
            ("pad.refused", "The pad refused this"),
            ("pad.stamp_prompt", "Pick a point or confirm"),
            ("pad.trace_prompt", "Click the next point"),
            ("pad.note_list", "Note list"),
            ("pad.object_count", "Objects: {count}"),
        ] {
            let key = QualifiedName::parse(key).unwrap();
            registrar.message(MessageDef::new(key, english))?;
        }
        registrar.tool(ToolDef {
            id: ToolId::parse("pad.stamp").unwrap(),
            label: "Stamp".into(),
            default_shortcut: None,
            options: ParamSchema::new(vec![count_def(1, 9)])
                .unwrap()
                .grouped_as_options(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: cmd("pad.add_note"),
            create: Arc::new(|options| {
                let count = options.get(&pn("count")).cloned();
                Box::new(StampTool {
                    count: count.unwrap_or(Value::Int(1)),
                })
            }),
        })?;
        registrar.tool(ToolDef {
            id: ToolId::parse("pad.trace").unwrap(),
            label: "Trace".into(),
            default_shortcut: None,
            options: ParamSchema::empty(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: cmd("pad.add_pin"),
            create: Arc::new(|_options| Box::new(TraceTool { points: Vec::new() })),
        })?;
        registrar.panel(PanelDef {
            id: PanelId::parse("pad.notes").unwrap(),
            label: "Notes".into(),
            tip: String::new(),
            default_dock: DockSide::Left,
            build: Arc::new(notes_panel),
        })
    }
}

/// A mod with a panel and a command whose shortcut W acts only over that panel, in namespace
/// `limited`. A run of `limited.act` adds one to `runs`.
#[derive(Default)]
pub(crate) struct LimitedMod {
    /// How many times `limited.act` has run.
    pub(crate) runs: Arc<AtomicUsize>,
}

impl Mod for LimitedMod {
    fn namespace(&self) -> &str {
        "limited"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let view = PanelId::parse("limited.view").unwrap();
        let runs = self.runs.clone();
        registrar.command(
            CommandDef::new(
                cmd("limited.act"),
                "Limited Act",
                move |_context, _params| {
                    runs.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                },
            )
            .with_shortcut(KeyChord::parse("W").unwrap())
            .with_shortcut_panel(view.clone()),
        )?;
        registrar.command(
            CommandDef::new(
                cmd("limited.other"),
                "Limited Other",
                |_context, _params| Ok(()),
            )
            .with_shortcut_panel(view.clone()),
        )?;
        registrar.panel(PanelDef {
            id: view,
            label: "Limited View".into(),
            tip: String::new(),
            default_dock: DockSide::Left,
            build: Arc::new(|_session| PanelContent { items: Vec::new() }),
        })
    }
}

/// A mod whose one command has the same default shortcut, the command key with N, as the
/// built-in new command, so that the shortcut is a conflict between defaults.
pub(crate) struct ClashMod;

impl Mod for ClashMod {
    fn namespace(&self) -> &str {
        "clash"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let again = CommandDef::new(cmd("clash.again"), "Again", |_context, _params| Ok(()));
        registrar.command(again.with_shortcut(KeyChord::parse("Mod+N").unwrap()))
    }
}

/// The roles of the nodes a user acts on: the input roles the built-in surfaces draw, plus the
/// multiline, slider, colour, link, switch and splitter roles a mod may add. A node of another
/// role with the same label, such as plain text, is not one a click is meant for. `Shell::click` finds its node among these roles, so a control of any of
/// them is both checked for a name and clickable by label.
pub(crate) const INTERACTIVE: [Role; 14] = [
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::TextInput,
    Role::MultilineTextInput,
    Role::SpinButton,
    Role::Slider,
    Role::ColorWell,
    Role::ComboBox,
    Role::MenuItem,
    Role::Tab,
    Role::Link,
    Role::Switch,
    Role::Splitter,
];

/// Whether `label` can name a control to a person using a screen reader: it holds at least one
/// letter or digit. An empty text, blanks, a private-use icon glyph and punctuation or symbols
/// alone are not names.
fn is_a_name(label: &str) -> bool {
    label.chars().any(char::is_alphanumeric)
}

/// The role and position of every interactive node under `root` whose accessible name is empty,
/// missing or only icon glyphs, symbols or punctuation, in tree order.
pub(crate) fn unnamed_under(root: &egui_kittest::Node<'_>) -> Vec<String> {
    interactive_under(root)
        .iter()
        .filter(|node| {
            let label = node.accesskit_node().label();
            !label.is_some_and(|label| is_a_name(&label))
        })
        .map(|node| {
            let at = node.rect().min;
            let role = node.accesskit_node().role();
            format!("{role:?} at ({:.0}, {:.0})", at.x, at.y)
        })
        .collect()
}

/// Every interactive node under `root`, in tree order.
fn interactive_under<'a>(root: &egui_kittest::Node<'a>) -> Vec<egui_kittest::Node<'a>> {
    root.children_recursive()
        .filter(|node| INTERACTIVE.contains(&node.accesskit_node().role()))
        .collect()
}

/// Whether a click at the centre of `node` could not hit the whole of it: the node is not wholly
/// inside the window, or its centre is under a layer above the panels.
fn out_of_reach(ctx: &egui::Context, node: &egui_kittest::Node<'_>) -> bool {
    let rect = node.rect();
    let top = ctx.layer_id_at(rect.center());
    !ctx.content_rect().contains_rect(rect) || top != Some(egui::LayerId::background())
}

/// The label, role and position of a node, for a failure message.
fn describe(node: &egui_kittest::Node<'_>) -> String {
    let role = node.accesskit_node().role();
    let label = node.accesskit_node().label().unwrap_or_default();
    format!("{role:?} `{label}` at {:?}", node.rect())
}

/// The label, role and position of every interactive node under `root` that a click of the
/// primary button could not reach, as `Shell::controls_out_of_reach` reports for the shell.
pub(crate) fn out_of_reach_under(
    ctx: &egui::Context,
    root: &egui_kittest::Node<'_>,
) -> Vec<String> {
    interactive_under(root)
        .iter()
        .filter(|node| out_of_reach(ctx, node))
        .map(describe)
        .collect()
}

/// A control or piece of text the accessibility tree places on screen.
pub(crate) struct Placed {
    /// The accessible name of the node, empty when it has none.
    pub(crate) label: String,
    /// The node's rectangle, in points from the content's top left.
    pub(crate) rect: egui::Rect,
}

/// The roles of the nodes the user types into.
const FIELDS: [Role; 2] = [Role::TextInput, Role::SpinButton];

/// One request a `FakeDialogs` received.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DialogCall {
    /// A request for a file to read.
    Open {
        /// The title the picker was given.
        title: String,
        /// The extensions the picker was given.
        extensions: Vec<String>,
    },
    /// A request for a file to write.
    Save {
        /// The title the picker was given.
        title: String,
        /// The extensions the picker was given.
        extensions: Vec<String>,
        /// The file name the picker was given to start with.
        suggested: String,
    },
}

/// What the clones of one `FakeDialogs` share: the answers still to give and the requests seen.
#[derive(Default)]
struct DialogState {
    /// The answers to the next open requests, first first.
    open: VecDeque<Option<PathBuf>>,
    /// The answers to the next save requests, first first.
    save: VecDeque<Option<PathBuf>>,
    /// Every request so far, in order.
    calls: Vec<DialogCall>,
    /// Whether the next requests stay open until `release` answers them.
    holding: bool,
    /// The requests that stay open, with the answer each would have given.
    held: Vec<(PickReply, Option<PathBuf>)>,
}

impl DialogState {
    /// The pick for a request whose queued answer is `answer`: answered now, or held open.
    fn pick(&mut self, answer: Option<PathBuf>) -> PendingPick {
        if !self.holding {
            return PendingPick::answered(answer);
        }
        let (reply, pending) = PendingPick::channel();
        self.held.push((reply, answer));
        pending
    }
}

/// File pickers that answer from a queue and record what they were asked. Clones share their
/// state, so a test keeps one while the shell holds another. An empty queue answers `None`, as a
/// cancelled picker does.
#[derive(Clone, Default)]
pub(crate) struct FakeDialogs {
    /// The queues and the record.
    state: Arc<Mutex<DialogState>>,
}

impl FakeDialogs {
    /// Queues `answer` for the next open request that has no answer queued before it.
    pub(crate) fn answer_open(&self, answer: Option<PathBuf>) {
        self.state.lock().unwrap().open.push_back(answer);
    }

    /// Queues `answer` for the next save request that has no answer queued before it.
    pub(crate) fn answer_save(&self, answer: Option<PathBuf>) {
        self.state.lock().unwrap().save.push_back(answer);
    }

    /// The requests so far, in order.
    pub(crate) fn calls(&self) -> Vec<DialogCall> {
        self.state.lock().unwrap().calls.clone()
    }

    /// Keeps the next requests open, as a picker the user has not answered yet, until `release`.
    pub(crate) fn hold(&self) {
        self.state.lock().unwrap().holding = true;
    }

    /// Answers every request kept open with the answer that was queued for it.
    pub(crate) fn release(&self) {
        let mut state = self.state.lock().unwrap();
        state.holding = false;
        for (reply, answer) in state.held.drain(..) {
            reply.send(answer);
        }
    }
}

impl FileDialogs for FakeDialogs {
    fn pick_open(&self, title: &str, extensions: &[String]) -> PendingPick {
        let mut state = self.state.lock().unwrap();
        state.calls.push(DialogCall::Open {
            title: title.to_owned(),
            extensions: extensions.to_vec(),
        });
        let answer = state.open.pop_front().flatten();
        state.pick(answer)
    }

    fn pick_save(&self, title: &str, extensions: &[String], suggested_name: &str) -> PendingPick {
        let mut state = self.state.lock().unwrap();
        state.calls.push(DialogCall::Save {
            title: title.to_owned(),
            extensions: extensions.to_vec(),
            suggested: suggested_name.to_owned(),
        });
        let answer = state.save.pop_front().flatten();
        state.pick(answer)
    }
}

/// Every key of the keymap, with the function keys 1 to 24.
pub(crate) fn all_keys() -> Vec<ChordKey> {
    use ChordKey as K;
    let mut keys = vec![
        K::A,
        K::B,
        K::C,
        K::D,
        K::E,
        K::F,
        K::G,
        K::H,
        K::I,
        K::J,
        K::K,
        K::L,
        K::M,
        K::N,
        K::O,
        K::P,
        K::Q,
        K::R,
        K::S,
        K::T,
        K::U,
        K::V,
        K::W,
        K::X,
        K::Y,
        K::Z,
        K::Num0,
        K::Num1,
        K::Num2,
        K::Num3,
        K::Num4,
        K::Num5,
        K::Num6,
        K::Num7,
        K::Num8,
        K::Num9,
        K::Enter,
        K::Escape,
        K::Tab,
        K::Space,
        K::Backspace,
        K::Delete,
        K::Insert,
        K::Home,
        K::End,
        K::PageUp,
        K::PageDown,
        K::ArrowUp,
        K::ArrowDown,
        K::ArrowLeft,
        K::ArrowRight,
        K::Minus,
        K::Equals,
        K::Plus,
        K::Comma,
        K::Period,
        K::Slash,
        K::Backslash,
        K::Semicolon,
        K::Quote,
        K::OpenBracket,
        K::CloseBracket,
        K::Backtick,
    ];
    keys.extend((1..=24).map(K::Function));
    keys
}

/// The toolkit key that stands for `key`; the reverse of the shell's reading of key events.
pub(crate) fn egui_key(key: ChordKey) -> Key {
    use ChordKey as K;
    match key {
        K::A => Key::A,
        K::B => Key::B,
        K::C => Key::C,
        K::D => Key::D,
        K::E => Key::E,
        K::F => Key::F,
        K::G => Key::G,
        K::H => Key::H,
        K::I => Key::I,
        K::J => Key::J,
        K::K => Key::K,
        K::L => Key::L,
        K::M => Key::M,
        K::N => Key::N,
        K::O => Key::O,
        K::P => Key::P,
        K::Q => Key::Q,
        K::R => Key::R,
        K::S => Key::S,
        K::T => Key::T,
        K::U => Key::U,
        K::V => Key::V,
        K::W => Key::W,
        K::X => Key::X,
        K::Y => Key::Y,
        K::Z => Key::Z,
        K::Num0 => Key::Num0,
        K::Num1 => Key::Num1,
        K::Num2 => Key::Num2,
        K::Num3 => Key::Num3,
        K::Num4 => Key::Num4,
        K::Num5 => Key::Num5,
        K::Num6 => Key::Num6,
        K::Num7 => Key::Num7,
        K::Num8 => Key::Num8,
        K::Num9 => Key::Num9,
        K::Function(number) => Key::from_name(&format!("F{number}"))
            .expect("the toolkit names the function keys 1 to 24"),
        K::Enter => Key::Enter,
        K::Escape => Key::Escape,
        K::Tab => Key::Tab,
        K::Space => Key::Space,
        K::Backspace => Key::Backspace,
        K::Delete => Key::Delete,
        K::Insert => Key::Insert,
        K::Home => Key::Home,
        K::End => Key::End,
        K::PageUp => Key::PageUp,
        K::PageDown => Key::PageDown,
        K::ArrowUp => Key::ArrowUp,
        K::ArrowDown => Key::ArrowDown,
        K::ArrowLeft => Key::ArrowLeft,
        K::ArrowRight => Key::ArrowRight,
        K::Minus => Key::Minus,
        K::Equals => Key::Equals,
        K::Plus => Key::Plus,
        K::Comma => Key::Comma,
        K::Period => Key::Period,
        K::Slash => Key::Slash,
        K::Backslash => Key::Backslash,
        K::Semicolon => Key::Semicolon,
        K::Quote => Key::Quote,
        K::OpenBracket => Key::OpenBracket,
        K::CloseBracket => Key::CloseBracket,
        K::Backtick => Key::Backtick,
    }
}

/// The toolkit key and modifiers of the chord text `chord`, as the keyboard of the platform the
/// tests run on sends it. `Mod` is the Cmd key on macOS and the Control key elsewhere, and the
/// toolkit's `command` flag is set for it on both. `Ctrl` is the Control key everywhere.
fn press_parts(chord: &str) -> (Key, Modifiers) {
    let chord = KeyChord::parse(chord).unwrap();
    let mac = Platform::current() == Platform::MacOs;
    let held = chord.modifiers;
    let modifiers = Modifiers {
        alt: held.alt,
        shift: held.shift,
        ctrl: held.control || (held.command && !mac),
        mac_cmd: held.command && mac,
        command: held.command || (held.control && !mac),
    };
    (egui_key(chord.key), modifiers)
}

/// Whether `node` lies inside an open menu.
fn in_menu(node: &egui_kittest::Node<'_>) -> bool {
    let mut at = node.parent();
    while let Some(parent) = at {
        if parent.accesskit_node().role() == Role::Menu {
            return true;
        }
        at = parent.parent();
    }
    false
}

/// The accessibility id of the closest menu above `node`, if any.
fn nearest_menu(node: &egui_kittest::Node<'_>) -> Option<String> {
    let mut at = node.parent();
    while let Some(parent) = at {
        if parent.accesskit_node().role() == Role::Menu {
            return Some(format!("{:?}", parent.accesskit_node().id()));
        }
        at = parent.parent();
    }
    None
}

/// Whether `node` lies inside a menu that is open: below a menu inside the menu bar, which is
/// itself a menu node, so a bar's own title buttons do not count.
fn in_open_menu(node: &egui_kittest::Node<'_>) -> bool {
    let mut menus = 0;
    let mut at = node.parent();
    while let Some(parent) = at {
        if parent.accesskit_node().role() == Role::Menu {
            menus += 1;
        }
        at = parent.parent();
    }
    menus >= 2
}

/// The most frames a call of the control layer may take before the test gives up.
const CONTROL_FRAME_LIMIT: usize = 2000;

/// The control layer's modifiers for the toolkit's `modifiers`: the command flag is the main
/// shortcut key, Ctrl alone is the Control key.
fn control_modifiers(modifiers: Modifiers) -> seamwright_cmd::Modifiers {
    seamwright_cmd::Modifiers {
        alt: modifiers.alt,
        shift: modifiers.shift,
        control: modifiers.ctrl && !modifiers.command,
        command: modifiers.command,
    }
}

/// The control layer's button for the toolkit's `button`. Fails the test for a button the control
/// layer does not simulate.
fn control_button(button: egui::PointerButton) -> MouseButton {
    match button {
        egui::PointerButton::Primary => MouseButton::Primary,
        egui::PointerButton::Middle => MouseButton::Middle,
        egui::PointerButton::Secondary => MouseButton::Secondary,
        other => panic!("the control layer does not simulate the {other:?} button"),
    }
}

/// The window position `at`, in points, as a place of a control call.
fn place(at: egui::Pos2) -> Place {
    Place::At([f64::from(at.x), f64::from(at.y)])
}

/// The `steps` + 1 positions from `from` to `to` in `steps` equal moves, both ends included.
fn along(from: egui::Pos2, to: egui::Pos2, steps: usize) -> Vec<egui::Pos2> {
    (0..=steps)
        .map(|step| from + (to - from) * (step as f32 / steps as f32))
        .collect()
}

/// The frames the harness holds a pasted text after the frame that asked for it, on top of the one
/// it takes to reach the next frame. A real window delivers the system clipboard's text a frame
/// or two after the request, never in the next frame's own input at once.
const PASTE_DELAY_FRAMES: u8 = 1;

/// The shell in a window of 1280 by 800 logical pixels with no display, driven through its
/// accessibility tree.
pub(crate) struct Shell {
    /// The harness that runs the shell's frames.
    harness: Harness<'static, ShellApp>,
    /// The folder the shell's per-user folders are under.
    root: PathBuf,
    /// The scratch folder the shell made for itself, recycled after the harness is dropped.
    owned: Option<ScratchDir>,
    /// The text of the latest copy-text output of any frame.
    copied: Rc<RefCell<Option<String>>>,
    /// Whether the 3D view press in progress holds Ctrl and so goes on as real events.
    view3d_ctrl: bool,
}

impl Shell {
    /// A shell over a fresh scratch folder, with `PadMod` added.
    pub(crate) fn start() -> Shell {
        Shell::start_owned(|config| config)
    }

    /// A shell over a fresh scratch folder that it recycles when it is dropped, with `PadMod`
    /// added and then whatever `configure` adds.
    pub(crate) fn start_owned(configure: impl FnOnce(ShellConfig) -> ShellConfig) -> Shell {
        let scratch = scratch_dir();
        let mut shell = Shell::start_at(&scratch, configure);
        shell.owned = Some(scratch);
        shell
    }

    /// A shell whose per-user folders are under `root`, with `PadMod` added and then whatever
    /// `configure` adds. Frames run until the shell is idle.
    pub(crate) fn start_at(
        root: &Path,
        configure: impl FnOnce(ShellConfig) -> ShellConfig,
    ) -> Shell {
        Shell::start_at_rate(root, configure, 1.0 / 4.0)
    }

    /// A shell over a fresh scratch folder whose frames last 1/60 s, the frame rate of a window
    /// on a 60 Hz display, with `PadMod` added.
    pub(crate) fn start_real_rate() -> Shell {
        Shell::start_with_frames_of(1.0 / 60.0)
    }

    /// A shell over a fresh scratch folder whose frames last `step_dt` seconds of input time,
    /// with `PadMod` added. Long frames pass much input time in little real time.
    pub(crate) fn start_with_frames_of(step_dt: f32) -> Shell {
        let scratch = scratch_dir();
        let mut shell = Shell::start_at_rate(&scratch, |config| config, step_dt);
        shell.owned = Some(scratch);
        shell
    }

    /// A shell like [`Shell::start_at`] whose frames last `step_dt` seconds.
    fn start_at_rate(
        root: &Path,
        configure: impl FnOnce(ShellConfig) -> ShellConfig,
        step_dt: f32,
    ) -> Shell {
        let config = ShellConfig::new(AppDirs::at(root)).with_mod(Box::new(PadMod));
        let app = ShellApp::new(configure(config)).unwrap();
        let copied = Rc::new(RefCell::new(None));
        let sink = Rc::clone(&copied);
        let clipboard = Rc::clone(&copied);
        let answer = Rc::new(RefCell::new(None));
        let held = Rc::clone(&answer);
        let harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .with_step_dt(step_dt)
            .build_ui_state(
                move |ui, app: &mut ShellApp| {
                    let due = held.borrow_mut().take();
                    if let Some((text, frames_left)) = due {
                        if frames_left == 0 {
                            ui.ctx()
                                .input_mut(|input| input.events.push(Event::Paste(text)));
                        } else {
                            *held.borrow_mut() = Some((text, frames_left - 1));
                        }
                    }
                    app.frame(ui);
                    let asked = ui.ctx().viewport(|viewport| {
                        let paste = |command: &egui::ViewportCommand| {
                            matches!(command, egui::ViewportCommand::RequestPaste)
                        };
                        viewport.commands.iter().any(paste)
                    });
                    if asked {
                        let text = clipboard.borrow().clone();
                        *held.borrow_mut() = text.map(|text| (text, PASTE_DELAY_FRAMES));
                    }
                    ui.ctx().output(|output| {
                        for command in &output.commands {
                            if let egui::OutputCommand::CopyText(text) = command {
                                *sink.borrow_mut() = Some(text.clone());
                            }
                        }
                    });
                },
                app,
            );
        let mut shell = Shell {
            harness,
            root: root.to_path_buf(),
            owned: None,
            copied,
            view3d_ctrl: false,
        };
        shell.step();
        shell
    }

    /// A shell whose per-user folders are under `root`, with `PadMod` added and a crash copy
    /// interval of 1 second.
    pub(crate) fn start_quick_at(root: &Path) -> Shell {
        let one_second = Duration::from_secs(1);
        Shell::start_at(root, |config| config.with_crash_copy_interval(one_second))
    }

    /// The shell, now responsible for recycling `scratch` after the shell is dropped. For a shell
    /// that keeps files open in a folder a test made.
    pub(crate) fn keeping(mut self, scratch: ScratchDir) -> Shell {
        self.owned = Some(scratch);
        self
    }

    /// A shell like [`Shell::start`] that has file pickers, and those pickers.
    pub(crate) fn start_with_dialogs() -> (Shell, FakeDialogs) {
        let dialogs = FakeDialogs::default();
        let given = dialogs.clone();
        let shell = Shell::start_owned(|config| config.with_file_dialogs(Box::new(given)));
        (shell, dialogs)
    }

    /// The folder the shell's per-user folders are under.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// The shell.
    pub(crate) fn app(&self) -> &ShellApp {
        self.harness.state()
    }

    /// The shell, for changes.
    pub(crate) fn app_mut(&mut self) -> &mut ShellApp {
        self.harness.state_mut()
    }

    /// Runs frames until the harness clock has moved by `seconds`.
    pub(crate) fn advance(&mut self, seconds: f64) {
        let now = |harness: &Harness<'static, ShellApp>| harness.ctx.input(|input| input.time);
        let start = now(&self.harness);
        while now(&self.harness) - start < seconds {
            self.harness.step();
        }
        self.app_mut().finish_writes();
    }

    /// Drops the shell without quitting, as a crash leaves it, and returns the root of its
    /// per-user folders.
    pub(crate) fn crash(self) -> PathBuf {
        self.root
    }

    /// Runs the quit command, answers the question to quit without saving if one is asked, and
    /// returns the root of the shell's per-user folders.
    pub(crate) fn quit(mut self) -> PathBuf {
        self.run("shell.quit", ParamValues::new());
        if self.app().quit_asked() {
            self.click("Quit Without Saving");
        }
        self.root
    }

    /// Whether the window is drawn with the dark look, as the harness's context reports it.
    pub(crate) fn is_dark(&self) -> bool {
        self.harness.ctx.global_style().visuals.dark_mode
    }

    /// The context the shell's frames run in.
    pub(crate) fn context(&self) -> egui::Context {
        self.harness.ctx.clone()
    }

    /// Runs exactly one frame.
    pub(crate) fn frame(&mut self) {
        self.harness.step();
    }

    /// Sends `events` with the next frame and runs exactly that one frame.
    pub(crate) fn frame_with(&mut self, events: Vec<Event>) {
        for event in events {
            self.harness.event(event);
        }
        self.harness.step();
    }

    /// Runs frames until the shell is idle.
    pub(crate) fn step(&mut self) {
        self.harness.run();
    }

    /// Gives the window the focus or takes it away, as the operating system reports it, then
    /// runs one frame.
    pub(crate) fn set_window_focus(&mut self, focused: bool) {
        self.harness.input_mut().focused = focused;
        self.frame();
    }

    /// Asks the window to close, as the operating system's close button does, then runs frames
    /// until idle. The close button is not a simulated input, so it is sent as a real window event.
    pub(crate) fn request_close(&mut self) {
        let viewports = &mut self.harness.input_mut().viewports;
        let window = viewports.entry(egui::ViewportId::ROOT).or_default();
        window.events.push(egui::ViewportEvent::Close);
        self.step();
    }

    /// Sends `request` through the control layer, runs frames until it is answered and returns the
    /// answer. Fails the test with the refusal's text when the call is refused.
    pub(crate) fn control(&mut self, request: ControlRequest) -> ControlAnswer {
        let slot: Arc<Mutex<Option<ControlReply>>> = Arc::default();
        let put = Arc::clone(&slot);
        self.app().control().send(request, move |reply| {
            *put.lock().unwrap() = Some(reply);
        });
        for _ in 0..CONTROL_FRAME_LIMIT {
            let reply = slot.lock().unwrap().take();
            if let Some(reply) = reply {
                return reply.unwrap_or_else(|error| panic!("the call was refused: {error}"));
            }
            self.harness.step();
        }
        panic!("the call was not answered within {CONTROL_FRAME_LIMIT} frames");
    }

    /// Sends the mouse input `action` with `modifiers` held through the control layer, then runs
    /// frames until idle.
    fn mouse(&mut self, action: MouseAction, modifiers: Modifiers) {
        let modifiers = control_modifiers(modifiers);
        self.control(ControlRequest::Mouse { action, modifiers });
        self.step();
    }

    /// Sends the keyboard input `action` through the control layer, then runs frames until idle.
    fn keys(&mut self, action: KeysAction) {
        self.control(ControlRequest::Keys(action));
        self.step();
    }

    /// Clicks `button` at the screen position `at` with `modifiers` held, then runs frames until
    /// idle.
    fn click_at(&mut self, at: egui::Pos2, button: egui::PointerButton, modifiers: Modifiers) {
        let action = MouseAction::Click(place(at), control_button(button));
        self.mouse(action, modifiers);
    }

    /// Moves the pointer to the screen position `at` with `modifiers` held, then runs frames until
    /// idle.
    fn move_to(&mut self, at: egui::Pos2, modifiers: Modifiers) {
        self.mouse(MouseAction::Move(place(at)), modifiers);
    }

    /// Presses `button` at the screen position `at` with `modifiers` held, then runs frames until
    /// idle. The button stays down.
    fn press_at(&mut self, at: egui::Pos2, button: egui::PointerButton, modifiers: Modifiers) {
        let action = MouseAction::Press(place(at), control_button(button));
        self.mouse(action, modifiers);
    }

    /// Lets go of `button` at the screen position `at` with `modifiers` held, then runs frames
    /// until idle.
    fn release_at(&mut self, at: egui::Pos2, button: egui::PointerButton, modifiers: Modifiers) {
        let action = MouseAction::Release(place(at), control_button(button));
        self.mouse(action, modifiers);
    }

    /// Drags `button` through the screen positions `points` with `modifiers` held, one frame per
    /// position, then runs frames until idle.
    fn drag_through(
        &mut self,
        points: &[egui::Pos2],
        button: egui::PointerButton,
        modifiers: Modifiers,
    ) {
        let action = MouseAction::Drag {
            points: points
                .iter()
                .map(|at| [f64::from(at.x), f64::from(at.y)])
                .collect(),
            button: control_button(button),
        };
        self.mouse(action, modifiers);
    }

    /// Turns the wheel by `by` points, sideways and up or down (positive up zooms in), with the
    /// pointer at the screen position `at`, then runs frames until idle.
    pub(crate) fn wheel_at(&mut self, at: egui::Pos2, by: egui::Vec2) {
        let action = MouseAction::Wheel {
            at: place(at),
            by: [f64::from(by.x), f64::from(by.y)],
        };
        self.mouse(action, Modifiers::default());
    }

    /// Resizes the window to `width` by `height` logical pixels, then runs frames until idle.
    pub(crate) fn resize(&mut self, width: f32, height: f32) {
        self.harness.set_size(egui::vec2(width, height));
        self.step();
    }

    /// Every interactive node of the current accessibility tree, in tree order.
    fn interactive_nodes(&self) -> Vec<egui_kittest::Node<'_>> {
        interactive_under(&self.harness.root())
    }

    /// The role and position of every interactive node whose accessible name is empty, missing
    /// or only icon glyphs or symbols.
    pub(crate) fn unnamed_controls(&self) -> Vec<String> {
        unnamed_under(&self.harness.root())
    }

    /// Whether the node that has the keyboard focus lies inside an open menu.
    pub(crate) fn focused_in_menu(&self) -> bool {
        let mut nodes = self.harness.root().children_recursive();
        nodes.any(|node| node.accesskit_node().is_focused() && in_menu(&node))
    }

    /// The label of the node that has the keyboard focus, or `None` when no node has it or the
    /// node has no label.
    pub(crate) fn focused_label(&self) -> Option<String> {
        self.focused_control().map(|(_, label)| label)
    }

    /// The identity and label of the node that has the keyboard focus, or `None` when no node
    /// has it or the node has no label. Two controls with the same label have different
    /// identities.
    pub(crate) fn focused_control(&self) -> Option<(u128, String)> {
        let mut nodes = self.harness.root().children_recursive();
        let focused = nodes.find(|node| node.accesskit_node().is_focused())?;
        let label = focused.accesskit_node().label()?;
        Some((focused.accesskit_node().id().into(), label))
    }

    /// The labels of every interactive node of the current accessibility tree that can be acted
    /// on. A greyed-out control takes no keyboard focus, so it is left out.
    pub(crate) fn interactive_labels(&self) -> BTreeSet<String> {
        self.interactive_controls().into_values().collect()
    }

    /// The identity and label of every interactive node of the current accessibility tree that
    /// can be acted on, so that two controls with one label stay two entries. A greyed-out
    /// control takes no keyboard focus, so it is left out.
    pub(crate) fn interactive_controls(&self) -> BTreeMap<u128, String> {
        self.interactive_nodes()
            .iter()
            .filter(|node| !node.accesskit_node().is_disabled())
            .filter_map(|node| {
                let label = node.accesskit_node().label()?;
                Some((node.accesskit_node().id().into(), label))
            })
            .collect()
    }

    /// The label, role and position of every interactive node that a click of the primary
    /// button could not reach: one that is not wholly inside the window, or whose centre is
    /// under a layer above the panels. Meant for the main window with no menu, dialog or
    /// window open.
    pub(crate) fn controls_out_of_reach(&self) -> Vec<String> {
        out_of_reach_under(&self.harness.ctx, &self.harness.root())
    }

    /// The label, role and position of the node that has the keyboard focus when a click could
    /// not hit all of it (not wholly inside the window, or under a layer above the panels), or
    /// `None` when no node has the focus or the focused node can be hit.
    pub(crate) fn focused_out_of_reach(&self) -> Option<String> {
        let mut nodes = self.harness.root().children_recursive();
        let focused = nodes.find(|node| node.accesskit_node().is_focused())?;
        out_of_reach(&self.harness.ctx, &focused).then(|| describe(&focused))
    }

    /// Presses Escape until no interactive node lies in an open menu (the bar's own title
    /// buttons are not in one). A menu held open by a click on a marked entry stays open until
    /// then.
    pub(crate) fn close_menus(&mut self) {
        while self.interactive_nodes().iter().any(in_open_menu) {
            self.press("Escape");
        }
    }

    /// Whether any node with the label `label` lies inside an open menu. A toolbar button and a
    /// menu entry can share a label; this is true only for an interactive node in the menu.
    pub(crate) fn has_in_menu(&self, label: &str) -> bool {
        self.harness
            .query_all_by_label(label)
            .any(|node| INTERACTIVE.contains(&node.accesskit_node().role()) && in_menu(&node))
    }

    /// The labels of the interactive nodes inside open menus, top to bottom by the top edge of
    /// each node's bounds. The menu bar's own title buttons are left out.
    pub(crate) fn menu_labels(&self) -> Vec<String> {
        let bar = self
            .harness
            .query_all_by_label("File")
            .find_map(|node| nearest_menu(&node));
        let mut nodes: Vec<_> = self
            .interactive_nodes()
            .into_iter()
            .filter(|node| in_menu(node) && nearest_menu(node) != bar)
            .collect();
        nodes.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
        nodes
            .iter()
            .map(|node| node.accesskit_node().label().unwrap_or_default().to_owned())
            .collect()
    }

    /// Whether any node has the label `label`.
    pub(crate) fn has(&self, label: &str) -> bool {
        self.harness.query_all_by_label(label).next().is_some()
    }

    /// The one interactive node with the label `label`. Fails the test when there are none or
    /// several. A toolbar button and an open menu's entry can share a label; then the entry
    /// is the one.
    fn interactive<'a>(&'a self, label: &'a str) -> egui_kittest::Node<'a> {
        let labelled = self.harness.query_all_by_label(label);
        let mut found: Vec<_> = labelled
            .filter(|node| INTERACTIVE.contains(&node.accesskit_node().role()))
            .collect();
        if found.len() > 1 {
            found.retain(in_menu);
        }
        assert_eq!(found.len(), 1, "interactive nodes labelled `{label}`");
        found.remove(0)
    }

    /// The one text or number field with the label `label`. Unlike `interactive`, a button with
    /// the same label, such as a menu title, does not count. Fails the test when there are none or
    /// several.
    fn field<'a>(&'a self, label: &'a str) -> egui_kittest::Node<'a> {
        let labelled = self.harness.query_all_by_label(label);
        let mut found: Vec<_> = labelled
            .filter(|node| FIELDS.contains(&node.accesskit_node().role()))
            .collect();
        assert_eq!(found.len(), 1, "fields labelled `{label}`");
        found.remove(0)
    }

    /// The rectangle on screen, in points, of the one button labelled `label` of the 3D view that
    /// lies in its top bar when `in_bar` is set, else beside or below the bar. For a command with
    /// a button in both places.
    pub(crate) fn view3d_button(&self, label: &str, in_bar: bool) -> egui::Rect {
        let view = self.app().view3d_rect().expect("the 3D view has drawn");
        let mut found: Vec<egui::Rect> = self
            .harness
            .query_all_by_label(label)
            .filter(|node| INTERACTIVE.contains(&node.accesskit_node().role()))
            .map(|node| node.rect())
            .filter(|rect| (rect.max.y <= view.min.y) == in_bar)
            .collect();
        assert_eq!(found.len(), 1, "3D view buttons labelled `{label}`");
        found.remove(0)
    }

    /// The rectangle on screen of the one interactive node with the label `label`, in points.
    pub(crate) fn rect_of(&self, label: &str) -> egui::Rect {
        self.interactive(label).rect()
    }

    /// Gives the keyboard focus to the one interactive node with the label `label` by sending an
    /// accessibility focus action, not by pressing Tab, then runs frames until idle.
    pub(crate) fn focus(&mut self, label: &str) {
        self.interactive(label).focus();
        self.step();
    }

    /// Whether the one interactive node with the label `label` has the keyboard focus.
    pub(crate) fn is_focused(&self, label: &str) -> bool {
        self.interactive(label).accesskit_node().is_focused()
    }

    /// Clicks the one interactive node with the label `label` through the control layer, then
    /// runs frames until idle.
    pub(crate) fn click(&mut self, label: &str) {
        self.click_with(label, Modifiers::default());
    }

    /// Clicks the one interactive node with the label `label` while `modifiers` are held, then
    /// runs frames until idle.
    pub(crate) fn click_with(&mut self, label: &str, modifiers: Modifiers) {
        let at = self.interactive(label).rect().center();
        self.click_at(at, egui::PointerButton::Primary, modifiers);
    }

    /// Whether the node labelled `label` inside the open menu is a checked radio button. A slot's
    /// face and its menu row share a label, so `is_selected` cannot tell them apart.
    pub(crate) fn is_marked_in_menu(&self, label: &str) -> bool {
        self.harness.query_all_by_label(label).any(|node| {
            let data = node.accesskit_node();
            in_menu(&node)
                && data.role() == Role::RadioButton
                && data.toggled() == Some(Toggled::True)
        })
    }

    /// The keyboard shortcut that the node labelled `label` inside the open menu reports, or
    /// `None` when no such node reports one.
    pub(crate) fn menu_shortcut(&self, label: &str) -> Option<String> {
        self.harness.query_all_by_label(label).find_map(|node| {
            let data = node.accesskit_node();
            data.data()
                .keyboard_shortcut()
                .filter(|_| in_menu(&node))
                .map(str::to_owned)
        })
    }

    /// Whether the one interactive node with the label `label` shows as selected.
    pub(crate) fn is_selected(&self, label: &str) -> bool {
        self.interactive(label).accesskit_node().toggled() == Some(Toggled::True)
    }

    /// Every control and piece of text the accessibility tree places inside `area`, with its
    /// rectangle in points. A node whose rectangle has no area is left out.
    pub(crate) fn placed_in(&self, area: egui::Rect) -> Vec<Placed> {
        const SHOWN: [Role; 8] = [
            Role::Label,
            Role::Heading,
            Role::TextInput,
            Role::SpinButton,
            Role::ComboBox,
            Role::CheckBox,
            Role::Button,
            Role::MultilineTextInput,
        ];
        self.harness
            .root()
            .children_recursive()
            .filter(|node| SHOWN.contains(&node.accesskit_node().role()))
            .filter(|node| node.rect().area() > 0.0 && node.rect().intersects(area))
            .map(|node| Placed {
                label: node.accesskit_node().label().unwrap_or_default(),
                rect: node.rect(),
            })
            .collect()
    }

    /// Sets the display scale of the window to `pixels_per_point`, then runs frames until idle.
    /// The window keeps its size in points.
    pub(crate) fn set_scale(&mut self, pixels_per_point: f32) {
        self.harness.set_pixels_per_point(pixels_per_point);
        self.step();
    }

    /// The top edge in logical pixels of the one node with the label `label`.
    pub(crate) fn top_of(&self, label: &str) -> f32 {
        self.harness.get_by_label(label).rect().min.y
    }

    /// Clicks the one interactive node with the label `label` with the secondary button, then
    /// runs frames until idle.
    pub(crate) fn secondary_click(&mut self, label: &str) {
        let at = self.interactive(label).rect().center();
        self.click_at(at, egui::PointerButton::Secondary, Modifiers::default());
    }

    /// Presses and releases the secondary button at the centre of the node labelled "Pattern canvas", whatever its role, then runs frames until idle.
    pub(crate) fn secondary_click_document_area(&mut self) {
        let middle = |rect: egui::Rect| rect.center();
        self.click_document_area(egui::PointerButton::Secondary, middle);
    }

    /// Presses and releases the primary button 40 logical pixels inside the top left corner of
    /// the node labelled "Pattern canvas", which is clear of the rulers and the command palette,
    /// then runs frames until idle.
    pub(crate) fn primary_click_document_area(&mut self) {
        let corner = |rect: egui::Rect| rect.left_top() + egui::vec2(40.0, 40.0);
        self.click_document_area(egui::PointerButton::Primary, corner);
    }

    /// Presses and releases `pointer_button` at the point `at` picks from the rectangle of the
    /// node labelled "Pattern canvas", whatever its role, then runs frames until idle.
    fn click_document_area(
        &mut self,
        pointer_button: egui::PointerButton,
        at: fn(egui::Rect) -> egui::Pos2,
    ) {
        let center = at(self.harness.get_by_label("Pattern canvas").rect());
        self.click_at(center, pointer_button, Modifiers::default());
    }

    /// Whether the one interactive node with the label `label` can be acted on.
    pub(crate) fn is_enabled(&self, label: &str) -> bool {
        !self.interactive(label).accesskit_node().is_disabled()
    }

    /// Runs the command `command` with `params` on the shell's session, then runs frames until
    /// idle. Fails the test when the command fails.
    pub(crate) fn run(&mut self, command: &str, params: ParamValues) {
        let session = self.app_mut().session_mut();
        session.run(&cmd(command), &params, None).unwrap();
        self.step();
    }

    /// The shell's status message, or the empty text when there is none.
    pub(crate) fn status(&self) -> String {
        self.app().status_message().unwrap_or_default().to_owned()
    }

    /// Selects every object of the active document in id order, then runs frames until idle.
    /// Returns the ids. Fails the test when no document is active.
    pub(crate) fn select_all(&mut self) -> Vec<ObjectId> {
        let session = self.app_mut().session_mut();
        let handle = session.active().expect("a document is active");
        let open = session.active_document().expect("a document is active");
        let ids: Vec<ObjectId> = open.editor().document().objects().map(Object::id).collect();
        session.set_selection(handle, Selection::from_ids(ids.clone()));
        self.step();
        ids
    }

    /// Clicks the field with the label `label`, selects its whole text, types `text` and
    /// presses Enter, then runs frames until idle.
    pub(crate) fn enter_value(&mut self, label: &str, text: &str) {
        self.click(label);
        self.press("Mod+A");
        self.type_text(text);
        self.press("Enter");
    }

    /// Moves the pointer to the screen position `at` through the control layer, then runs frames
    /// until idle.
    pub(crate) fn hover(&mut self, at: egui::Pos2) {
        self.move_to(at, Modifiers::default());
    }

    /// Moves the pointer to the centre of the pane of the panel `panel`, as the dock recorded it
    /// in the last frame. Fails the test when the panel has no pane on screen.
    pub(crate) fn hover_panel(&mut self, panel: &str) {
        let id = PanelId::parse(panel).unwrap();
        let rect = self.app().pane_rect(&id);
        let rect = rect.unwrap_or_else(|| panic!("no pane on screen shows {panel}"));
        self.hover(rect.center());
    }

    /// Clicks the centre of the pane of the panel `panel`, which gives the panel the panel focus.
    pub(crate) fn click_panel(&mut self, panel: &str) {
        let id = PanelId::parse(panel).unwrap();
        let rect = self.app().pane_rect(&id);
        let rect = rect.unwrap_or_else(|| panic!("no pane on screen shows {panel}"));
        self.click_at(
            rect.center(),
            egui::PointerButton::Primary,
            Modifiers::default(),
        );
    }

    /// Hovers the pane of `panel`, then presses the chord `chord`.
    pub(crate) fn press_over(&mut self, panel: &str, chord: &str) {
        self.hover_panel(panel);
        self.press(chord);
    }

    /// Presses and releases the chord `chord`, written as in a keymap, through the control layer
    /// with the modifiers the keyboard of this platform sends, then runs frames until idle.
    pub(crate) fn press(&mut self, chord: &str) {
        self.keys(KeysAction::Press(KeyChord::parse(chord).unwrap()));
    }

    /// Holds the chord `chord` down, sends `repeats` repeats of the press as a held key does, and
    /// lets it go, then runs frames until idle. The repeats are real key events in a frame of their
    /// own, before the release, as a held key sends them: the control layer has no key repeat.
    pub(crate) fn press_held(&mut self, chord: &str, repeats: usize) {
        let (key, modifiers) = press_parts(chord);
        let parsed = KeyChord::parse(chord).unwrap();
        self.keys(KeysAction::Down(parsed));
        for _ in 0..repeats {
            self.harness.event(Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: true,
                modifiers,
            });
        }
        self.harness.step();
        self.keys(KeysAction::Up(parsed));
    }

    /// Starts the tool `tool` on the shell's session with its default options, then runs frames
    /// until idle. Fails the test when the tool does not start.
    pub(crate) fn start_tool(&mut self, tool: &str) {
        let id = ToolId::parse(tool).unwrap();
        let session = self.app_mut().session_mut();
        session.start_tool(&id, &ParamValues::new()).unwrap();
        self.step();
    }

    /// Gives the running tool `input`, then runs frames until idle. Fails the test when the tool
    /// refuses it.
    pub(crate) fn send_tool_input(&mut self, input: ToolInput) {
        self.app_mut().session_mut().tool_input(input).unwrap();
        self.step();
    }

    /// Sends the event `event`, then runs frames until idle.
    pub(crate) fn send(&mut self, event: Event) {
        self.harness.event(event);
        self.step();
    }

    /// Sends `text` as a paste event of the system clipboard, then runs frames until idle.
    pub(crate) fn paste_text(&mut self, text: &str) {
        self.send(Event::Paste(text.to_owned()));
    }

    /// Puts `text` on the system clipboard the shell reads when it asks the toolkit for a paste.
    pub(crate) fn set_system_clipboard(&mut self, text: &str) {
        *self.copied.borrow_mut() = Some(text.to_owned());
    }

    /// The text of the latest copy-text output the shell produced, or `None` when it has
    /// produced none.
    pub(crate) fn copied_text(&self) -> Option<String> {
        self.copied.borrow().clone()
    }

    /// Types `text` into the widget that has the keyboard focus through the control layer, then
    /// runs frames until idle.
    pub(crate) fn type_text(&mut self, text: &str) {
        self.keys(KeysAction::Type(text.to_owned()));
    }

    /// Clicks the field with the label `label`, selects its whole text and types `text` over it,
    /// without pressing Enter, then runs frames until idle.
    pub(crate) fn type_into(&mut self, label: &str, text: &str) {
        let at = self.field(label).rect().center();
        self.click_at(at, egui::PointerButton::Primary, Modifiers::default());
        self.press("Mod+A");
        self.type_text(text);
    }

    /// Clicks the field with the label `label` and presses Tab, then runs frames until idle.
    pub(crate) fn blur_after_focus(&mut self, label: &str) {
        self.click(label);
        self.press("Tab");
    }

    /// Presses the primary button on the field with the label `label`, moves right by `dx`
    /// logical pixels in `steps` equal moves with one frame each, and releases.
    pub(crate) fn drag(&mut self, label: &str, dx: f32, steps: usize) {
        self.drag_by(label, dx, 0.0, steps);
    }

    /// Presses the primary button on the field with the label `label` and moves right by `dx`
    /// logical pixels in `steps` equal moves with one frame each. The button stays down; the
    /// position returned is where [`Shell::let_go`] lets it go.
    pub(crate) fn hold_drag(&mut self, label: &str, dx: f32, steps: usize) -> egui::Pos2 {
        let start = self.interactive(label).rect().center();
        let end = start + egui::vec2(dx, 0.0);
        self.press_at(start, egui::PointerButton::Primary, Modifiers::default());
        for at in along(start, end, steps).into_iter().skip(1) {
            self.move_to(at, Modifiers::default());
        }
        end
    }

    /// Lets go of the primary button at the screen position `at`, then runs frames until idle.
    pub(crate) fn let_go(&mut self, at: egui::Pos2) {
        self.release_at(at, egui::PointerButton::Primary, Modifiers::default());
    }

    /// Like [`Shell::drag`], and also moves down by `dy` logical pixels. A drag field changes
    /// by `dx - dy`, so equal `dx` and `dy` start a real drag that leaves the value as it was.
    pub(crate) fn drag_by(&mut self, label: &str, dx: f32, dy: f32, steps: usize) {
        let start = self.interactive(label).rect().center();
        let end = start + egui::vec2(dx, dy);
        let points = along(start, end, steps);
        self.drag_through(&points, egui::PointerButton::Primary, Modifiers::default());
    }

    /// The labels to click, from the menu bar down, to reach the entry of the command `command`
    /// as the menu bar draws them: the menu, its submenus, then the entry.
    pub(crate) fn menu_path(&self, command: &str) -> Vec<String> {
        self.app().menu_path(&cmd(command))
    }

    /// The name of the command `command` as the command palette shows it.
    pub(crate) fn palette_label(&self, command: &str) -> String {
        self.app().command_name(&cmd(command))
    }

    /// Whether the parameter prompt is open.
    pub(crate) fn prompt_open(&self) -> bool {
        self.app().prompt_open()
    }

    /// Whether a combo box has the label `label`.
    fn is_combo(&self, label: &str) -> bool {
        let mut labelled = self.harness.query_all_by_label(label);
        labelled.any(|node| node.accesskit_node().role() == Role::ComboBox)
    }

    /// Answers the open parameter prompt: for each pair of a parameter's label and a value,
    /// chooses the option with that label in the parameter's combo box, or clicks the parameter's
    /// field and types the value over its text. Then clicks Run. Every action is a pointer click
    /// or a key event.
    pub(crate) fn answer_prompt(&mut self, values: &[(&str, &str)]) {
        for (label, value) in values {
            if self.is_combo(label) {
                self.choose(label, value);
            } else {
                self.type_into(label, value);
            }
        }
        self.click("Run");
    }

    /// The number the drag field with the label `label` holds, or `None` when it holds none.
    pub(crate) fn field_number(&self, label: &str) -> Option<f64> {
        self.field(label).accesskit_node().numeric_value()
    }

    /// Whether the checkbox with the label `label` is checked, or `None` while it is
    /// indeterminate.
    pub(crate) fn is_checked(&self, label: &str) -> Option<bool> {
        match self.interactive(label).accesskit_node().toggled() {
            Some(Toggled::True) => Some(true),
            Some(Toggled::False) => Some(false),
            Some(Toggled::Mixed) | None => None,
        }
    }

    /// Opens the combo box with the label `combo` and chooses the option labelled `option`.
    pub(crate) fn choose(&mut self, combo: &str, option: &str) {
        self.click(combo);
        self.click(option);
    }

    /// A shell whose active document is the native file `bytes`, opened through the file
    /// picker of a shell that has file pickers.
    pub(crate) fn start_with_document(bytes: Vec<u8>) -> Shell {
        let (mut shell, dialogs) = Shell::start_with_dialogs();
        let path = shell.root().join("opened.seamwright");
        std::fs::write(&path, bytes).unwrap();
        dialogs.answer_open(Some(path));
        shell.press("Mod+O");
        shell
    }

    /// Whether a pane shows the panel `id`.
    pub(crate) fn has_panel(&self, id: &str) -> bool {
        self.app()
            .visible_panels()
            .contains(&PanelId::parse(id).unwrap())
    }

    /// Shows the panel `id`: runs its toggle command when no pane shows it, then clicks its tab
    /// so that it is the tab in front.
    pub(crate) fn show_panel(&mut self, id: &str) {
        let panel = PanelId::parse(id).unwrap();
        if !self.has_panel(id) {
            let toggle = crate::shell_mod::toggle_panel_command(&panel);
            self.run_command(&toggle.to_string());
        }
        let session = self.app().session();
        let label = session
            .registry()
            .panel(&panel)
            .map(|def| self.app().strings().panel_label(def))
            .unwrap();
        self.click(&label);
    }

    /// Runs the command `id`, which takes no parameter, on the session, then runs frames until
    /// idle.
    pub(crate) fn run_command(&mut self, id: &str) {
        self.run(id, ParamValues::new());
    }

    /// Runs the command `command` with the parameters `params` on the session, then runs
    /// frames until idle.
    pub(crate) fn run_pattern(&mut self, command: &str, params: &[(&str, Value)]) {
        let params = params
            .iter()
            .map(|(name, value)| (pn(name), value.clone()))
            .collect();
        self.run(command, params);
    }

    /// Runs the command `id` from the command palette, types `values` into the prompt it opens
    /// and runs it.
    pub(crate) fn answer_command(&mut self, id: &str, values: &[(&str, &str)]) {
        self.run_from_palette(id);
        self.answer_prompt(values);
    }

    /// Chooses the command `id` in the command palette, then runs frames until idle. Its parameter
    /// prompt, if it opens one, stays open.
    pub(crate) fn run_from_palette(&mut self, id: &str) {
        let label = self.palette_label(id);
        self.press("Mod+Shift+P");
        self.type_text(&label);
        self.press("Enter");
    }

    /// Clicks the menu entry of the command `id`, opening each menu and submenu on the way, then
    /// runs frames until idle.
    pub(crate) fn click_menu_entry(&mut self, id: &str) {
        self.close_menus();
        for label in self.menu_path(id) {
            self.click(&label);
        }
    }

    /// The text the field labelled `label` holds, or `None` when it holds none.
    pub(crate) fn field_text(&self, label: &str) -> Option<String> {
        self.field(label).accesskit_node().value()
    }

    /// The value text of the one interactive node with the label `label`, such as the entry a
    /// dropdown button shows.
    pub(crate) fn control_value(&self, label: &str) -> Option<String> {
        self.interactive(label).accesskit_node().value()
    }

    /// For each accessibility node of role Menu below the menu bar's own, the number of distinct
    /// left edges (whole points) among the interactive nodes whose nearest Menu ancestor is that
    /// node, in tree order. One column of entries has one left edge.
    pub(crate) fn open_menu_columns(&self) -> Vec<usize> {
        let nearest_menu = |node: &egui_kittest::Node<'_>| {
            let mut at = node.parent();
            while let Some(parent) = at {
                if parent.accesskit_node().role() == Role::Menu {
                    return Some(parent.accesskit_node().id());
                }
                at = parent.parent();
            }
            None
        };
        let interactive = self.interactive_nodes();
        self.harness
            .root()
            .children_recursive()
            .filter(|node| {
                node.accesskit_node().role() == Role::Menu && nearest_menu(node).is_some()
            })
            .map(|menu| {
                let id = menu.accesskit_node().id();
                let edges: BTreeSet<i32> = interactive
                    .iter()
                    .filter(|node| nearest_menu(node) == Some(id))
                    .map(|node| node.rect().min.x.round() as i32)
                    .collect();
                edges.len()
            })
            .collect()
    }

    /// The left edge on screen of the text drawn as `label` in the last frame, in points. Fails
    /// the test when no text shape reads `label`.
    pub(crate) fn text_left_of(&self, label: &str) -> f32 {
        self.harness
            .output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == label => Some(text.pos.x),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text {label} was drawn"))
    }

    /// How many texts of the last frame read `label`, the ones painted on a canvas included.
    pub(crate) fn texts_drawn(&self, label: &str) -> usize {
        self.harness
            .output()
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(&clipped.shape, egui::epaint::Shape::Text(text)
                    if text.galley.text() == label)
            })
            .count()
    }

    /// How many line segments of the last frame are stroked in one of `colours`.
    pub(crate) fn lines_drawn_in(&self, colours: &[egui::Color32]) -> usize {
        self.harness
            .output()
            .shapes
            .iter()
            .filter(|clipped| {
                matches!(&clipped.shape, egui::epaint::Shape::LineSegment { stroke, .. }
                    if colours.contains(&stroke.color))
            })
            .count()
    }

    /// The rectangles of the texts of the last frame that read `label`, in points, the ones painted
    /// on a canvas included.
    pub(crate) fn text_rects_of(&self, label: &str) -> Vec<egui::Rect> {
        self.harness
            .output()
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .collect()
    }

    /// The right edge on screen of the node labelled `label`, in points.
    pub(crate) fn right_edge_of(&self, label: &str) -> f32 {
        self.harness.get_by_label(label).rect().max.x
    }

    /// The position on screen of the pattern point `at` in millimetres, by the view the canvas
    /// last reported.
    pub(crate) fn canvas_screen_of(&self, at: DVec2) -> egui::Pos2 {
        let view = self.app().canvas_status().unwrap().view;
        let local = view.to_screen(at);
        let origin = self.harness.get_by_label("Pattern canvas").rect().min;
        origin + egui::vec2(local.x as f32, local.y as f32)
    }

    /// Moves the pointer over the pattern point `at` and scrolls the wheel by `points` points
    /// through the control layer, then runs frames until idle.
    pub(crate) fn canvas_wheel(&mut self, at: DVec2, points: f32) {
        let pos = self.canvas_screen_of(at);
        self.wheel_at(pos, egui::vec2(0.0, points));
    }

    /// Clicks the primary button at the pattern point `at` in millimetres with `modifiers` held,
    /// then runs frames until idle.
    pub(crate) fn canvas_click_with(&mut self, at: DVec2, modifiers: Modifiers) {
        let pos = self.canvas_screen_of(at);
        self.click_at(pos, egui::PointerButton::Primary, modifiers);
    }

    /// Clicks the primary button at the pattern point `at` in millimetres, then runs frames until
    /// idle.
    pub(crate) fn canvas_click(&mut self, at: DVec2) {
        self.canvas_click_with(at, Modifiers::default());
    }

    /// The position on screen where the active document's active camera puts the world point
    /// `world` in millimetres, inside the rectangle the 3D view drew in last.
    pub(crate) fn view3d_point(&self, world: glam::DVec3) -> egui::Pos2 {
        let rect = self
            .app()
            .view3d_rect()
            .expect("the 3D view has drawn a frame");
        let viewport = glam::dvec2(f64::from(rect.width()), f64::from(rect.height()));
        let camera = seamwright_render::view3d::Camera::from_pose(
            self.app()
                .session()
                .active_document()
                .expect("a document is active")
                .view_state()
                .active_pose(),
        );
        let local = camera
            .project(world, viewport)
            .expect("the point is in front of the camera");
        rect.min + egui::vec2(local.x as f32, local.y as f32)
    }

    /// Clicks the primary button at the screen position `at` in the 3D view, with Shift held
    /// when `shift` is set, then runs frames until idle.
    pub(crate) fn click_view3d(&mut self, at: egui::Pos2, shift: bool) {
        let modifiers = Modifiers {
            shift,
            ..Modifiers::default()
        };
        self.click_at(at, egui::PointerButton::Primary, modifiers);
    }

    /// Presses the primary button at the screen position `at` in the 3D view, with Ctrl held when
    /// `ctrl` is set, then runs frames until idle. The button stays down. A control call lets go
    /// of its modifiers when it ends, so a press that keeps Ctrl through the moves and the
    /// release that follow is sent as real events; without Ctrl it goes through the control layer.
    pub(crate) fn press_view3d(&mut self, at: egui::Pos2, ctrl: bool) {
        self.view3d_ctrl = ctrl;
        if ctrl {
            self.harness.hover_at(at);
            self.harness.step();
            self.harness
                .event(Event::ModifiersChanged(Modifiers::COMMAND));
            self.harness.event(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::COMMAND,
            });
            self.harness.step();
        } else {
            self.press_at(at, egui::PointerButton::Primary, Modifiers::default());
        }
    }

    /// Moves the pointer to the screen position `to`, then runs frames until idle. Real events
    /// while a Ctrl press from `press_view3d` is held.
    pub(crate) fn move_view3d(&mut self, to: egui::Pos2) {
        if self.view3d_ctrl {
            self.harness.hover_at(to);
            self.harness.step();
        } else {
            self.move_to(to, Modifiers::default());
        }
    }

    /// Lets go of the primary button at the screen position `at` and of every modifier, then runs
    /// frames until idle.
    pub(crate) fn release_view3d(&mut self, at: egui::Pos2) {
        self.release_button_view3d(at, egui::PointerButton::Primary);
    }

    /// Moves the held pointer to the screen position `to` and lets go of the primary button there
    /// in the same frame, with Ctrl held, then runs frames until idle. The same-frame move and
    /// release is a real event pair: a control release moves and releases in two frames.
    pub(crate) fn move_and_release_view3d(&mut self, to: egui::Pos2) {
        let release = Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::COMMAND,
        };
        self.harness
            .input_mut()
            .events
            .extend([Event::PointerMoved(to), release]);
        self.step();
        self.harness
            .event(Event::ModifiersChanged(Modifiers::default()));
        self.step();
        self.view3d_ctrl = false;
    }

    /// Drags the primary button in the 3D view from the screen position `from` to `to` in
    /// `steps` equal moves with one frame each, with Ctrl held when `ctrl` is set, then releases
    /// and runs frames until idle.
    pub(crate) fn drag_view3d(
        &mut self,
        from: egui::Pos2,
        to: egui::Pos2,
        ctrl: bool,
        steps: usize,
    ) {
        let modifiers = if ctrl {
            Modifiers::COMMAND
        } else {
            Modifiers::default()
        };
        let points = along(from, to, steps);
        self.drag_through(&points, egui::PointerButton::Primary, modifiers);
    }

    /// Drags the primary button in the 3D view from the screen position `from` to `to` in
    /// `steps` equal moves with one frame each and Shift held, then releases and runs frames
    /// until idle.
    pub(crate) fn drag_view3d_shift(&mut self, from: egui::Pos2, to: egui::Pos2, steps: usize) {
        let modifiers = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        let points = along(from, to, steps);
        self.drag_through(&points, egui::PointerButton::Primary, modifiers);
    }

    /// Drags `button` in the 3D view from the screen position `from` to `to` in `steps` equal
    /// moves with one frame each, then releases and runs frames until idle. With no steps the
    /// drag is a click.
    pub(crate) fn drag_button_view3d(
        &mut self,
        button: egui::PointerButton,
        from: egui::Pos2,
        to: egui::Pos2,
        steps: usize,
    ) {
        if steps == 0 {
            self.click_at(from, button, Modifiers::default());
            return;
        }
        let points = along(from, to, steps);
        self.drag_through(&points, button, Modifiers::default());
    }

    /// Presses `button` at the screen position `at` in the 3D view, then runs frames until idle.
    /// The button stays down.
    pub(crate) fn press_button_view3d(&mut self, at: egui::Pos2, button: egui::PointerButton) {
        self.view3d_ctrl = false;
        self.press_at(at, button, Modifiers::default());
    }

    /// Lets go of `button` at the screen position `at` in the 3D view, then runs frames until
    /// idle.
    pub(crate) fn release_button_view3d(&mut self, at: egui::Pos2, button: egui::PointerButton) {
        if std::mem::take(&mut self.view3d_ctrl) {
            self.harness.event(Event::PointerButton {
                pos: at,
                button,
                pressed: false,
                modifiers: Modifiers::default(),
            });
            self.harness
                .event(Event::ModifiersChanged(Modifiers::default()));
            self.step();
        } else {
            self.release_at(at, button, Modifiers::default());
        }
    }

    /// Drags the secondary button in the 3D view from `from` to `to` (see
    /// `drag_button_view3d`).
    pub(crate) fn right_drag_view3d(&mut self, from: egui::Pos2, to: egui::Pos2, steps: usize) {
        self.drag_button_view3d(egui::PointerButton::Secondary, from, to, steps);
    }

    /// Drags the middle button in the 3D view from `from` to `to` (see `drag_button_view3d`).
    pub(crate) fn middle_drag_view3d(&mut self, from: egui::Pos2, to: egui::Pos2, steps: usize) {
        self.drag_button_view3d(egui::PointerButton::Middle, from, to, steps);
    }

    /// Presses and releases the secondary button at the screen position `at` in the 3D view, then
    /// runs frames until idle.
    pub(crate) fn right_click_view3d(&mut self, at: egui::Pos2) {
        self.click_at(at, egui::PointerButton::Secondary, Modifiers::default());
    }

    /// Moves the pointer to the screen position `at` in the 3D view and scrolls the wheel by
    /// `points` points through the control layer, then runs frames until idle.
    pub(crate) fn wheel_view3d(&mut self, at: egui::Pos2, points: f32) {
        self.wheel_at(at, egui::vec2(0.0, points));
    }

    /// Clicks the primary button twice in a row at the pattern point `at` in millimetres, as one
    /// double click, then runs frames until idle.
    pub(crate) fn canvas_double_click(&mut self, at: DVec2) {
        let pos = self.canvas_screen_of(at);
        let action = MouseAction::DoubleClick(place(pos), MouseButton::Primary);
        self.mouse(action, Modifiers::default());
    }

    /// Clicks the secondary button at the pattern point `at` in millimetres, then runs frames until
    /// idle.
    pub(crate) fn canvas_right_click(&mut self, at: DVec2) {
        let pos = self.canvas_screen_of(at);
        self.click_at(pos, egui::PointerButton::Secondary, Modifiers::default());
    }

    /// Moves the pointer to the pattern point `at` in millimetres without pressing, then runs
    /// frames until idle.
    pub(crate) fn canvas_hover(&mut self, at: DVec2) {
        let pos = self.canvas_screen_of(at);
        self.move_to(pos, Modifiers::default());
    }

    /// Drags the primary button from the pattern point `from` to `to` in millimetres with
    /// `modifiers` held, in ten equal moves with one frame each, then runs frames until idle.
    pub(crate) fn canvas_drag(&mut self, from: DVec2, to: DVec2, modifiers: Modifiers) {
        self.canvas_drag_holding(from, to, modifiers, 0);
    }

    /// Drags like `canvas_drag`, then holds the button at `to` for `held` more frames before
    /// the release. Both positions are converted to screen points by the view before the drag
    /// starts, so a view that pans during the hold does not move them.
    pub(crate) fn canvas_drag_holding(
        &mut self,
        from: DVec2,
        to: DVec2,
        modifiers: Modifiers,
        held: usize,
    ) {
        let start = self.canvas_screen_of(from);
        let end = self.canvas_screen_of(to);
        let mut points = along(start, end, 10);
        points.extend(std::iter::repeat_n(end, held));
        self.drag_through(&points, egui::PointerButton::Primary, modifiers);
    }

    /// Drags the primary button from the pattern point `from` to `to` in millimetres in `steps`
    /// equal moves with one frame each, then releases and runs frames until idle.
    pub(crate) fn canvas_drag_steps(&mut self, from: DVec2, to: DVec2, steps: usize) {
        let start = self.canvas_screen_of(from);
        let end = self.canvas_screen_of(to);
        let points = along(start, end, steps);
        self.drag_through(&points, egui::PointerButton::Primary, Modifiers::default());
    }

    /// Drags the secondary button from the pattern point `from` to `to` in millimetres in
    /// `steps` equal moves with one frame each, then releases and runs frames until idle.
    pub(crate) fn canvas_right_drag(&mut self, from: DVec2, to: DVec2, steps: usize) {
        let start = self.canvas_screen_of(from);
        let end = self.canvas_screen_of(to);
        let points = along(start, end, steps);
        self.drag_through(
            &points,
            egui::PointerButton::Secondary,
            Modifiers::default(),
        );
    }

    /// Makes `ids` the selection of the active document, then runs frames until idle. Fails the
    /// test when no document is active.
    pub(crate) fn select(&mut self, ids: &[ObjectId]) {
        let session = self.app_mut().session_mut();
        let handle = session.active().expect("a document is active");
        session.set_selection(handle, Selection::from_ids(ids.iter().copied()));
        self.step();
    }

    /// Drags the primary button from the pattern point `from` to `to` in millimetres in ten equal
    /// moves with one frame each, calls `inspect` while the button is still held at `to`, then
    /// releases and runs frames until idle. Returns what `inspect` returned.
    pub(crate) fn canvas_drag_inspect<R>(
        &mut self,
        from: DVec2,
        to: DVec2,
        inspect: impl FnOnce(&Shell) -> R,
    ) -> R {
        let start = self.canvas_screen_of(from);
        let end = self.canvas_screen_of(to);
        self.hold_and_move(&along(start, end, 10));
        let seen = inspect(self);
        self.release_at(end, egui::PointerButton::Primary, Modifiers::default());
        seen
    }

    /// Drags the primary button from the pattern point `from` to `to` in millimetres in ten equal
    /// moves with one frame each, calls `before_release` while the button is still held at `to`,
    /// moves the pointer halfway back and on to `to` again, then releases and runs frames until
    /// idle.
    pub(crate) fn canvas_drag_then(
        &mut self,
        from: DVec2,
        to: DVec2,
        before_release: impl FnOnce(&mut Shell),
    ) {
        let start = self.canvas_screen_of(from);
        let end = self.canvas_screen_of(to);
        self.hold_and_move(&along(start, end, 10));
        before_release(self);
        self.move_to(start + (end - start) * 0.5, Modifiers::default());
        self.move_to(end, Modifiers::default());
        self.release_at(end, egui::PointerButton::Primary, Modifiers::default());
    }

    /// Presses the primary button at the first of `points` and moves the pointer to each of the
    /// others in turn with one call each, so that the button stays down afterwards.
    fn hold_and_move(&mut self, points: &[egui::Pos2]) {
        let Some((&start, rest)) = points.split_first() else {
            return;
        };
        self.press_at(start, egui::PointerButton::Primary, Modifiers::default());
        for &at in rest {
            self.move_to(at, Modifiers::default());
        }
    }

    /// Drags the rotate handle of the selected pieces' transform frame so that the pointer turns
    /// `radians` about the pivot, with `modifiers` held: presses on the handle, moves along the
    /// arc in ten equal steps with one frame each and releases, then runs frames until idle.
    pub(crate) fn canvas_drag_rotate_handle(&mut self, radians: f64, modifiers: Modifiers) {
        let geometry = pattern_geometry(self);
        let selection = self
            .app()
            .session()
            .active_document()
            .unwrap()
            .selection()
            .ids()
            .to_vec();
        let bounds = objects_bounds(&geometry, &selection).unwrap();
        let zoom = self.app().canvas_status().unwrap().view.zoom;
        let pivot = bounds.centre();
        let arm = crate::canvas::rotate_handle(bounds, zoom) - pivot;
        let mut points = vec![self.canvas_screen_of(pivot + arm)];
        for step in 1..=10 {
            let turned = DVec2::from_angle(radians * f64::from(step) / 10.0).rotate(arm);
            points.push(self.canvas_screen_of(pivot + turned));
        }
        self.drag_through(&points, egui::PointerButton::Primary, modifiers);
    }

    /// Drags the primary button through the pattern points `path` in millimetres with `modifiers`
    /// held: presses at the first, moves to each next point in ten equal moves with one frame
    /// each, and releases at the last, then runs frames until idle.
    pub(crate) fn canvas_drag_path(&mut self, path: &[DVec2], modifiers: Modifiers) {
        let screen: Vec<egui::Pos2> = path.iter().map(|at| self.canvas_screen_of(*at)).collect();
        let Some((&start, rest)) = screen.split_first() else {
            return;
        };
        let mut points = vec![start];
        let mut from = start;
        for &to in rest {
            points.extend(along(from, to, 10).into_iter().skip(1));
            from = to;
        }
        self.drag_through(&points, egui::PointerButton::Primary, modifiers);
    }

    /// Drags like `canvas_drag_path`. The control layer holds `modifiers` through the whole call,
    /// so that the frame logic reads them as held.
    pub(crate) fn canvas_drag_path_keys(&mut self, path: &[DVec2], modifiers: Modifiers) {
        self.canvas_drag_path(path, modifiers);
    }

    /// Presses the middle button at the centre of the canvas, moves by `delta` logical pixels
    /// in ten equal moves with one frame each, and releases.
    pub(crate) fn canvas_pan_drag(&mut self, delta: egui::Vec2) {
        let start = self.harness.get_by_label("Pattern canvas").rect().center();
        let points = along(start, start + delta, 10);
        self.drag_through(&points, egui::PointerButton::Middle, Modifiers::default());
    }
}

/// A native file of two pieces: a rectangle, and a second rectangle whose outline lists its
/// segments out of order, so that its chain is broken.
pub(crate) fn broken_and_good_pieces_file() -> Vec<u8> {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(10.0)), ("height", Value::mm(10.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_pattern("pattern.create_rectangle", &size);
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let outline = &geometry.pieces()[1].outline;
    let s: Vec<ObjectId> = outline.edges.iter().map(|edge| edge.segment).collect();
    let params = ParamValues::from([
        (pn("objects"), Value::RefList(vec![outline.id])),
        (pn("param"), Value::Text("segments".to_owned())),
        (pn("value"), Value::RefList(vec![s[0], s[2], s[1], s[3]])),
        (pn("component"), Value::Choice("whole".to_owned())),
    ]);
    shell.run("seamwright.set_param", params);
    let open = shell.app().session().active_document().unwrap();
    let editor = open.editor();
    native::write(
        editor.document(),
        Some(editor.history()),
        None,
        editor.catalog(),
    )
    .unwrap()
}

/// The points the running `pad.trace` tool holds, in millimetres, read from its preview polyline.
pub(crate) fn pad_trace_points(shell: &Shell) -> Vec<DVec2> {
    let preview = shell
        .app()
        .session()
        .tool_preview(&PointerInput::click(DVec2::ZERO, 0.5));
    let shapes = preview.map(|preview| preview.shapes).unwrap_or_default();
    shapes
        .into_iter()
        .flat_map(|shape| match shape {
            PreviewShape::Polyline { points, .. } => points,
            PreviewShape::Point(_) => Vec::new(),
        })
        .collect()
}

/// The value of the parameter `param` of the object `id` in the active document. Fails the test
/// when there is no such object or parameter.
pub(crate) fn value_of(shell: &Shell, id: ObjectId, param: &str) -> Value {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(id).unwrap();
    object.value(&pn(param)).unwrap().clone()
}

/// The ids of the active document's objects in id order.
pub(crate) fn object_ids(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().objects().map(|o| o.id()).collect()
}

/// The point or rotation parameter `name` of the object `id`, in millimetres or radians.
pub(crate) fn triple(shell: &Shell, id: ObjectId, name: &str) -> DVec3 {
    match value_of(shell, id, name) {
        Value::Point3(v) | Value::Rotation(v) => v,
        other => panic!("{name} is {other:?}"),
    }
}

/// The length parameter `name` of the object `id`, in millimetres.
pub(crate) fn length(shell: &Shell, id: ObjectId, name: &str) -> f64 {
    match value_of(shell, id, name) {
        Value::Number { value, .. } => value,
        other => panic!("{name} is {other:?}"),
    }
}

/// The gizmo centre of the primitive `id` in millimetres and the millimetres one point of the
/// 3D view stands for there. Both come from the camera the view draws with, so a test that aims
/// at a handle follows a change of camera.
pub(crate) fn centre_and_unit(shell: &Shell, id: ObjectId) -> (DVec3, f64) {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(id).unwrap();
    let centre = selection_centre(&[solid_of(object).unwrap()]).unwrap();
    let rect = shell.app().view3d_rect().unwrap();
    let viewport = DVec2::new(f64::from(rect.width()), f64::from(rect.height()));
    let camera = Camera::from_pose(open.view_state().active_pose());
    (centre, camera.pixel_size_at(centre, viewport))
}

/// The number of steps the active document's undo history holds.
pub(crate) fn undo_len(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().history().undo_len()
}

/// Creates a rectangle piece with its lower-left corner at `corner` and the size `size`, both in
/// millimetres, in the active document and returns its id. The creation selects the piece.
pub(crate) fn shell_rect(shell: &mut Shell, corner: DVec2, size: DVec2) -> ObjectId {
    let params = [
        ("width", Value::mm(size.x)),
        ("height", Value::mm(size.y)),
        ("corner", Value::Point(corner)),
    ];
    shell.run_pattern("pattern.create_rectangle", &params);
    *pattern_geometry(shell)
        .pieces()
        .iter()
        .map(|piece| &piece.id)
        .max()
        .unwrap()
}

/// Sews `sides` with `sewing.sew`, which leaves the new seam selected, and returns the seam.
pub(crate) fn shell_sew(shell: &mut Shell, sides: [SeamSide; 2]) -> ObjectId {
    let params: ParamValues = sides
        .iter()
        .enumerate()
        .flat_map(|(index, side)| side_values(index, side))
        .collect();
    shell.run("sewing.sew", params);
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids()[0]
}

/// The whole first edge of the outline of `piece`, walked in the order of the contour.
pub(crate) fn shell_first_edge(shell: &Shell, piece: ObjectId) -> SeamSide {
    let geometry = pattern_geometry(shell);
    let outline = &geometry.piece(piece).unwrap().outline;
    let place = |fraction| ContourPlace {
        segment: outline.edges[0].segment,
        fraction,
    };
    SeamSide {
        contour: outline.id,
        from: place(0.0),
        to: place(1.0),
        forward: true,
    }
}

/// The position in millimetres of the outline vertex of `piece` nearest to `at`.
pub(crate) fn shell_vertex_near(shell: &Shell, piece: ObjectId, at: DVec2) -> DVec2 {
    let geometry = pattern_geometry(shell);
    geometry
        .piece(piece)
        .unwrap()
        .outline
        .vertices()
        .into_iter()
        .map(|v| geometry.point(v).unwrap())
        .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
        .unwrap()
}

/// The outline segment of `piece` whose chord between its end points passes nearest to `at`, in
/// millimetres.
pub(crate) fn shell_segment_near(shell: &Shell, piece: ObjectId, at: DVec2) -> ObjectId {
    let geometry = pattern_geometry(shell);
    let distance = |edge: &seamwright_doc::pattern::EdgeGeom| {
        let a = geometry.point(edge.start).unwrap();
        let b = geometry.point(edge.end).unwrap();
        let along = ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        (a + (b - a) * along).distance(at)
    };
    geometry
        .piece(piece)
        .unwrap()
        .outline
        .edges
        .iter()
        .min_by(|x, y| distance(x).total_cmp(&distance(y)))
        .unwrap()
        .segment
}

/// The bounds of the piece `piece` in the active document, in millimetres.
pub(crate) fn piece_bounds(shell: &Shell, piece: ObjectId) -> Aabb {
    objects_bounds(&pattern_geometry(shell), &[piece]).unwrap()
}

/// The angle in radians of the first edge of the outline of `piece`, from its start to its end.
pub(crate) fn piece_rotation(shell: &Shell, piece: ObjectId) -> f64 {
    let geometry = pattern_geometry(shell);
    let outline = &geometry.piece(piece).unwrap().outline;
    let edge = &outline.edges[0];
    let start = geometry.point(edge.start).unwrap();
    let end = geometry.point(edge.end).unwrap();
    (end - start).to_angle()
}

/// A copy of the active document.
pub(crate) fn active_document(shell: &Shell) -> Document {
    let open = shell.app().session().active_document().unwrap();
    open.editor().document().clone()
}

/// The number of steps the active document's redo history holds.
pub(crate) fn redo_len(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().history().redo_len()
}

/// Creates a closed piece of three vertices whose first segment is a cubic Bezier from (0, 0) to
/// (100, 0) with handles, in the active document, and returns the piece and that segment.
pub(crate) fn shell_bezier_triangle(shell: &mut Shell) -> (ObjectId, ObjectId) {
    let points = Value::List(
        [(0.0, 0.0), (100.0, 0.0), (50.0, -80.0)]
            .iter()
            .map(|(x, y)| Value::Point(glam::dvec2(*x, *y)))
            .collect(),
    );
    let handles = Value::List(
        [(20.0, 40.0), (20.0, -40.0), (0.0, 0.0)]
            .iter()
            .map(|(x, y)| Value::Point(glam::dvec2(*x, *y)))
            .collect(),
    );
    let kinds = Value::List(
        ["bezier", "bezier", "corner"]
            .iter()
            .map(|id| Value::Choice((*id).to_owned()))
            .collect(),
    );
    let params = [("vertices", points), ("kinds", kinds), ("handles", handles)];
    shell.run_pattern("pattern.create_polygon", &params);
    let geometry = pattern_geometry(shell);
    let piece = geometry
        .pieces()
        .iter()
        .map(|piece| piece.id)
        .max()
        .unwrap();
    let segment = geometry.piece(piece).unwrap().outline.edges[0].segment;
    (piece, segment)
}

/// The position in millimetres of the start handle of the Bezier segment `segment`.
pub(crate) fn handle_world(shell: &Shell, segment: ObjectId) -> DVec2 {
    let geometry = pattern_geometry(shell);
    let contour = geometry
        .contour(geometry.owner(segment).unwrap().contour.unwrap())
        .unwrap();
    let edge = geometry.edge(segment).unwrap();
    match &contour.path.curves()[edge.curves.start] {
        seamwright_geom::Curve::Cubic(cubic) => cubic.p1,
        other => panic!("the segment is not a Bezier: {other:?}"),
    }
}

/// Whether the active document has the piece `piece`.
pub(crate) fn piece_exists(shell: &Shell, piece: ObjectId) -> bool {
    pattern_geometry(shell).piece(piece).is_some()
}

/// The number of vertices of the outline of `piece` in the active document.
pub(crate) fn vertex_count(shell: &Shell, piece: ObjectId) -> usize {
    pattern_geometry(shell)
        .piece(piece)
        .unwrap()
        .outline
        .vertices()
        .len()
}

/// The number of lines in the overlay the canvas drew last. Fails the test before its first frame.
pub(crate) fn canvas_overlay_lines(shell: &Shell) -> usize {
    shell.app().canvas_status().unwrap().overlay_lines
}

/// The number of pieces in the active document. Fails the test when no document is active.
pub(crate) fn piece_count(shell: &Shell) -> usize {
    pattern_geometry(shell).pieces().len()
}

/// The pattern geometry of the active document. Fails the test when no document is active.
///
/// # Examples
///
/// ```ignore
/// let shell = Shell::start();
/// assert!(pattern_geometry(&shell).pieces().is_empty());
/// ```
pub(crate) fn pattern_geometry(shell: &Shell) -> PatternGeometry {
    let open = shell.app().session().active_document().unwrap();
    PatternGeometry::build(open.editor().document())
}

/// The window position of the middle of the pattern canvas's view of the piece made by
/// `shell_rect` at the origin with sides of 200 mm, after the canvas is fitted around it.
///
/// # Examples
///
/// ```ignore
/// let mut shell = Shell::start();
/// shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
/// shell.run_command("canvas.zoom_fit");
/// let at = piece_centre(&shell);
/// ```
pub(crate) fn piece_centre(shell: &Shell) -> [f64; 2] {
    let at = shell.canvas_screen_of(glam::dvec2(100.0, 100.0));
    [f64::from(at.x), f64::from(at.y)]
}

/// The corner points of the first piece of the active project, in millimetres.
///
/// # Examples
///
/// ```ignore
/// let mut shell = Shell::start();
/// shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(200.0, 200.0));
/// assert_eq!(corners(&shell).len(), 4);
/// ```
pub(crate) fn corners(shell: &Shell) -> Vec<glam::DVec2> {
    let geometry = pattern_geometry(shell);
    let outline = &geometry.pieces()[0].outline;
    let point = |vertex: &_| geometry.point(*vertex).expect("a corner is a point");
    outline.vertices().iter().map(point).collect()
}

/// How many steps the active project's history can undo.
///
/// # Examples
///
/// ```ignore
/// let shell = Shell::start();
/// assert_eq!(undo_depth(&shell), 0);
/// ```
pub(crate) fn undo_depth(shell: &Shell) -> usize {
    let open = shell.app().session().active_document();
    open.expect("a project is open")
        .editor()
        .history()
        .undo_len()
}
