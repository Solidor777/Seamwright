// SPDX-License-Identifier: GPL-3.0-only
//! Test fixtures shared by the interface crate's tests: a scratch folder, a small mod of
//! notes and pins, and a wrapper that drives the shell through its accessibility tree.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use glam::DVec2;
use seamwright_cmd::{
    CommandDef, CommandError, CommandId, DockSide, MessageDef, Mod, PanelContent, PanelDef,
    PanelId, PanelItem, PickKind, Preview, Prompt, Registrar, RegistryError, Selection, Session,
    Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep,
};
use seamwright_doc::{
    ChoiceOption, Document, KindId, KindSchema, Message, Object, ObjectId, ParamDef, ParamName,
    ParamSchema, ParamType, ParamValues, QualifiedName, Unit, Value,
};

use crate::{AppDirs, ShellApp, ShellConfig};

/// A fresh, empty folder under the workspace's temporary folder, for a test that writes files.
pub(crate) fn scratch_dir() -> PathBuf {
    /// The number of the next folder this process makes.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp")
        .join(format!("seamwright-ui-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

    fn preview(&self, _document: &Document, _cursor_mm: DVec2) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _document: &Document, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Point(point) => Ok(self.finish(Value::Point(point))),
            ToolInput::Value { value, .. } => Ok(self.finish(value)),
            ToolInput::Confirm => Ok(self.finish(Value::Point(DVec2::ZERO))),
            ToolInput::Object(_) => Err(ToolError::UnexpectedInput),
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
            params: note_params(),
        })?;
        let pin = KindId::parse("pad.pin").unwrap();
        registrar.kind(KindSchema {
            id: pin.clone(),
            label: "Pin".into(),
            params: ParamSchema::new(vec![width_def(50.0), short_text_def("label")]).unwrap(),
        })?;
        registrar.command(
            CommandDef::new(cmd("pad.add_note"), "Add Note", move |context, params| {
                context.edit_active(|tx| Ok(tx.insert(&note, params.clone())?))?;
                Ok(())
            })
            .with_params(ParamSchema::new(vec![anchor_def(), count_def(0, 99)]).unwrap())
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
            options: ParamSchema::new(vec![count_def(1, 9)]).unwrap(),
            command: cmd("pad.add_note"),
            create: Arc::new(|options| {
                let count = options.get(&pn("count")).cloned();
                Box::new(StampTool {
                    count: count.unwrap_or(Value::Int(1)),
                })
            }),
        })?;
        registrar.panel(PanelDef {
            id: PanelId::parse("pad.notes").unwrap(),
            label: "Notes".into(),
            default_dock: DockSide::Left,
            build: Arc::new(notes_panel),
        })
    }
}

/// The roles of the nodes a user acts on. A node of another role with the same label, such as
/// plain text, is not one a click is meant for.
const INTERACTIVE: [Role; 7] = [
    Role::Button,
    Role::CheckBox,
    Role::TextInput,
    Role::SpinButton,
    Role::ComboBox,
    Role::MenuItem,
    Role::Tab,
];

/// The shell in a window of 1280 by 800 logical pixels with no display, driven through its
/// accessibility tree.
pub(crate) struct Shell {
    /// The harness that runs the shell's frames.
    harness: Harness<'static, ShellApp>,
    /// The folder the shell's per-user folders are under.
    root: PathBuf,
}

impl Shell {
    /// A shell over a fresh scratch folder, with `PadMod` added.
    pub(crate) fn start() -> Shell {
        Shell::start_at(&scratch_dir(), |config| config)
    }

    /// A shell whose per-user folders are under `root`, with `PadMod` added and then whatever
    /// `configure` adds. Frames run until the shell is idle.
    pub(crate) fn start_at(
        root: &Path,
        configure: impl FnOnce(ShellConfig) -> ShellConfig,
    ) -> Shell {
        let config = ShellConfig::new(AppDirs::at(root)).with_mod(Box::new(PadMod));
        let app = ShellApp::new(configure(config)).unwrap();
        let harness = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .build_ui_state(|ui, app: &mut ShellApp| app.frame(ui), app);
        let mut shell = Shell {
            harness,
            root: root.to_path_buf(),
        };
        shell.step();
        shell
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

    /// Runs frames until the shell is idle.
    pub(crate) fn step(&mut self) {
        self.harness.run();
    }

    /// Asks the window to close, as its close button does, then runs frames until idle.
    pub(crate) fn request_close(&mut self) {
        let viewports = &mut self.harness.input_mut().viewports;
        let window = viewports.entry(egui::ViewportId::ROOT).or_default();
        window.events.push(egui::ViewportEvent::Close);
        self.step();
    }

    /// Whether any node has the label `label`.
    pub(crate) fn has(&self, label: &str) -> bool {
        self.harness.query_all_by_label(label).next().is_some()
    }

    /// The one interactive node with the label `label`. Fails the test when there are none or
    /// several.
    fn interactive<'a>(&'a self, label: &'a str) -> egui_kittest::Node<'a> {
        let labelled = self.harness.query_all_by_label(label);
        let mut found: Vec<_> = labelled
            .filter(|node| INTERACTIVE.contains(&node.accesskit_node().role()))
            .collect();
        assert_eq!(found.len(), 1, "interactive nodes labelled `{label}`");
        found.remove(0)
    }

    /// Clicks the one interactive node with the label `label`, then runs frames until idle.
    pub(crate) fn click(&mut self, label: &str) {
        self.interactive(label).click();
        self.step();
    }

    /// Clicks the one interactive node with the label `label` with the secondary button, then
    /// runs frames until idle.
    pub(crate) fn secondary_click(&mut self, label: &str) {
        self.interactive(label).click_secondary();
        self.step();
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
        self.harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.harness.event(Event::Text(text.to_owned()));
        self.harness.key_press(Key::Enter);
        self.step();
    }

    /// Clicks the field with the label `label` and presses Tab, then runs frames until idle.
    pub(crate) fn blur_after_focus(&mut self, label: &str) {
        self.click(label);
        self.harness.key_press(Key::Tab);
        self.step();
    }

    /// Presses the primary button on the field with the label `label`, moves right by `dx`
    /// logical pixels in `steps` equal moves with one frame each, and releases.
    pub(crate) fn drag(&mut self, label: &str, dx: f32, steps: usize) {
        self.drag_by(label, dx, 0.0, steps);
    }

    /// Like [`Shell::drag`], and also moves down by `dy` logical pixels. A drag field changes
    /// by `dx - dy`, so equal `dx` and `dy` start a real drag that leaves the value as it was.
    pub(crate) fn drag_by(&mut self, label: &str, dx: f32, dy: f32, steps: usize) {
        let start = self.interactive(label).rect().center();
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        self.harness.hover_at(start);
        self.harness.step();
        self.harness.event(button(start, true));
        self.harness.step();
        let mut at = start;
        for _ in 0..steps {
            at.x += dx / steps as f32;
            at.y += dy / steps as f32;
            self.harness.hover_at(at);
            self.harness.step();
        }
        self.harness.event(button(at, false));
        self.step();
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
}

/// The value of the parameter `param` of the object `id` in the active document. Fails the test
/// when there is no such object or parameter.
pub(crate) fn value_of(shell: &Shell, id: ObjectId, param: &str) -> Value {
    let open = shell.app().session().active_document().unwrap();
    let object = open.editor().document().object(id).unwrap();
    object.value(&pn(param)).unwrap().clone()
}

/// The number of steps the active document's undo history holds.
pub(crate) fn undo_len(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().history().undo_len()
}
