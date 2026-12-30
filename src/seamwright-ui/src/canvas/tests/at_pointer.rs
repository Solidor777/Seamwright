// SPDX-License-Identifier: GPL-3.0-only
//! Tests of a mod's tool that declares it places at the pointer when a shortcut starts it.

use std::sync::{Arc, Mutex};

use glam::{DVec2, dvec2};
use seamwright_cmd::{
    CommandDef, CommandId, KeyChord, MessageDef, Mod, PickKind, PointerInput, Preview, Prompt,
    Registrar, RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput, ToolStep, ToolView,
};
use seamwright_doc::{Message, ParamSchema, ParamValues, QualifiedName};

use crate::fixtures::Shell;

/// A tool that finishes at the release point of the first pointer gesture and records it.
struct MarkTool {
    /// Where the points the tool received go, in millimetres.
    seen: Arc<Mutex<Vec<DVec2>>>,
}

impl Tool for MarkTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: Message::parse("marker.prompt").unwrap(),
            accepts: vec![PickKind::Pointer {
                stream: false,
                anchor: None,
                snap: true,
            }],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        let ToolInput::Pointer(pointer) = input else {
            return Err(ToolError::UnexpectedInput);
        };
        self.seen.lock().unwrap().push(pointer.release);
        Ok(ToolStep::Finish(ParamValues::new()))
    }
}

/// A mod with one tool, `marker.mark`, that sets `places_at_pointer` to `at_pointer`.
struct MarkerMod {
    /// Where the tool records the points it received.
    seen: Arc<Mutex<Vec<DVec2>>>,
    /// The value of `ToolDef::places_at_pointer`.
    at_pointer: bool,
}

impl Mod for MarkerMod {
    fn namespace(&self) -> &str {
        "marker"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let command = CommandId::parse("marker.done").unwrap();
        registrar.command(CommandDef::new(command.clone(), "Done", |_, _| Ok(())))?;
        let prompt = QualifiedName::parse("marker.prompt").unwrap();
        registrar.message(MessageDef::new(prompt, "Click where the mark goes"))?;
        let seen = Arc::clone(&self.seen);
        registrar.tool(ToolDef {
            id: ToolId::parse("marker.mark").unwrap(),
            label: "Mark".into(),
            default_shortcut: KeyChord::parse("Mod+Alt+U").ok(),
            options: ParamSchema::empty(),
            values: ParamSchema::empty(),
            places_at_pointer: self.at_pointer,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command,
            create: Arc::new(move |_| {
                Box::new(MarkTool {
                    seen: Arc::clone(&seen),
                })
            }),
        })
    }
}

/// A shell with the marker mod, and where its tool records points.
fn marker_shell(at_pointer: bool) -> (Shell, Arc<Mutex<Vec<DVec2>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let marker = MarkerMod {
        seen: Arc::clone(&seen),
        at_pointer,
    };
    let shell = Shell::start_owned(|config| config.with_mod(Box::new(marker)));
    (shell, seen)
}

/// A mod's tool that declares `places_at_pointer` gets a click at the pointer when its shortcut
/// starts it with the pointer over the canvas, and the tool ends.
#[test]
fn a_mod_tool_that_declares_it_places_at_the_pointer_on_its_shortcut() {
    let (mut shell, seen) = marker_shell(true);
    shell.canvas_hover(dvec2(120.0, 20.0));
    shell.press("Mod+Alt+U");
    let points = seen.lock().unwrap().clone();
    assert_eq!(points.len(), 1);
    assert!((points[0].x - 120.0).abs() < 1.0, "{}", points[0]);
    assert_eq!(shell.app().session().active_tool(), None);
}

/// The same tool without the declaration waits for a click.
#[test]
fn a_mod_tool_that_does_not_declare_it_waits_for_a_click() {
    let (mut shell, seen) = marker_shell(false);
    shell.canvas_hover(dvec2(120.0, 20.0));
    shell.press("Mod+Alt+U");
    assert!(seen.lock().unwrap().is_empty());
    assert!(shell.app().session().active_tool().is_some());
}
