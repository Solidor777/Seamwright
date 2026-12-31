// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the tooltips of a mod's items in every place that shows one, and of a disabled
//! button's reason.

use std::sync::Arc;

use seamwright_cmd::{
    Action, CommandDef, CommandId, DockSide, MessageDef, Mod, PanelContent, PanelDef, PanelId,
    PanelItem, PickKind, PointerInput, Preview, Prompt, Registrar, RegistryError, Tool, ToolDef,
    ToolError, ToolId, ToolInput, ToolStep, ToolView,
};
use seamwright_doc::{
    ChoiceOption, KindId, KindSchema, Message, ParamDef, ParamName, ParamSchema, ParamType,
    ParamValues, QualifiedName, Value,
};

use crate::fixtures::{Shell, kind_grouped};
use crate::{Icon, Menu, UiMod, UiRegistrar, UiRegistryError};

/// The tooltip of the command `tips.mark`.
const COMMAND_TIP: &str = "Leaves a mark";
/// The tooltip of the tool `tips.poke`.
const TOOL_TIP: &str = "Pokes where you click";
/// The tooltip of the panel `tips.log`.
const PANEL_TIP: &str = "What was marked";
/// The tooltip of the parameter `depth`.
const PARAM_TIP: &str = "How far down the mark goes";
/// The tooltip of the choice `deep`.
const CHOICE_TIP: &str = "Through both layers";

/// A tool that waits for clicks and does nothing with them.
struct PokeTool;

impl Tool for PokeTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: Message::parse("tips.prompt").unwrap(),
            accepts: vec![PickKind::Pointer {
                stream: false,
                anchor: None,
                snap: true,
            }],
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview {
            shapes: Vec::new(),
            note: None,
            refused: None,
        }
    }

    fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
        Ok(ToolStep::Continue)
    }
}

/// The parameter `name`, a choice between `flat` and `deep`, of which `deep` has a tip.
fn depth(name: &str, default: Option<Value>) -> ParamDef {
    let option = |id: &str, label: &str, tip: &str| ChoiceOption {
        id: id.into(),
        label: label.into(),
        tip: tip.into(),
    };
    ParamDef {
        name: ParamName::new(name).unwrap(),
        label: "Depth".into(),
        tip: PARAM_TIP.into(),
        ty: ParamType::Choice {
            options: vec![
                option("flat", "Flat", ""),
                option("deep", "Deep", CHOICE_TIP),
            ],
        },
        default,
    }
}

/// A mod in namespace `tips` in which each sort of item has a tip.
struct TipMod;

impl Mod for TipMod {
    fn namespace(&self) -> &str {
        "tips"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let thing = KindId::parse("tips.thing").unwrap();
        let flat = Some(Value::Choice("flat".into()));
        registrar.kind(KindSchema {
            id: thing.clone(),
            label: "Thing".into(),
            params: kind_grouped(
                ParamSchema::new(vec![depth("depth", flat)]).unwrap(),
                &thing,
                "Thing",
            ),
        })?;
        for (key, english) in [
            ("tips.prompt", "Click a place"),
            ("tips.never_reason", "Not available here"),
        ] {
            let key = QualifiedName::parse(key).unwrap();
            registrar.message(MessageDef::new(key, english))?;
        }
        let put = CommandId::parse("tips.put").unwrap();
        registrar.command(CommandDef::new(put.clone(), "Put", move |context, _| {
            context.edit_active(|tx| Ok(tx.insert(&thing, ParamValues::new())?))?;
            Ok(())
        }))?;
        let params = ParamSchema::new(vec![depth("depth", None)]).unwrap();
        registrar.command(
            CommandDef::new(command("tips.mark"), "Mark…", |_, _| Ok(()))
                .with_params(params.grouped_as_options())
                .with_tip(COMMAND_TIP),
        )?;
        registrar.command(
            CommandDef::new(command("tips.ping"), "Ping", |_, _| Ok(())).with_tip(COMMAND_TIP),
        )?;
        let reason = QualifiedName::parse("tips.never_reason").unwrap();
        for (id, label) in [("tips.never", "Never"), ("tips.shut", "Shut")] {
            registrar.command(
                CommandDef::new(command(id), label, |_, _| Ok(()))
                    .with_tip(COMMAND_TIP)
                    .with_enabled_because(|_| false, reason.clone()),
            )?;
        }
        registrar.command(
            CommandDef::new(command("tips.knock"), "Knock", |_, _| Ok(())).with_tip(COMMAND_TIP),
        )?;
        registrar.tool(ToolDef {
            id: ToolId::parse("tips.poke").unwrap(),
            label: "Poke".into(),
            default_shortcut: None,
            options: ParamSchema::new(vec![depth("depth", Some(Value::Choice("flat".into())))])
                .unwrap()
                .grouped_as_options(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: TOOL_TIP.into(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: put,
            create: Arc::new(|_| Box::new(PokeTool)),
        })?;
        registrar.panel(PanelDef {
            id: PanelId::parse("tips.log").unwrap(),
            label: "Log".into(),
            tip: PANEL_TIP.into(),
            default_dock: DockSide::Left,
            build: Arc::new(|_| PanelContent {
                items: ["tips.knock", "tips.shut"]
                    .map(|id| PanelItem::CommandButton {
                        command: command(id),
                    })
                    .into(),
            }),
        })
    }
}

impl UiMod for TipMod {
    fn namespace(&self) -> &str {
        "tips"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        registrar.menu_item(Menu::Edit, &command("tips.mark"))?;
        registrar.toolbar_item(&command("tips.ping"), Icon::SHIRT)?;
        registrar.toolbar_item(&command("tips.never"), Icon::PERSON_WALKING)?;
        registrar.panel_toolbar_slot(
            &PanelId::parse("canvas.pattern").unwrap(),
            &[(
                Action::Tool(ToolId::parse("tips.poke").unwrap()),
                Icon::SHIRT,
            )],
        )
    }
}

/// The command id `id`.
fn command(id: &str) -> CommandId {
    CommandId::parse(id).unwrap()
}

/// A shell with the items of `TipMod`.
fn tip_shell() -> Shell {
    Shell::start_owned(|config| {
        config
            .with_mod(Box::new(TipMod))
            .with_ui_mod(Box::new(TipMod))
    })
}

/// The centre of the last drawn text `text`.
fn text_centre(shell: &Shell, text: &str) -> egui::Pos2 {
    let rects = shell.text_rects_of(text);
    assert!(!rects.is_empty(), "{text:?} is not drawn");
    rects[rects.len() - 1].center()
}

/// Brings a fresh shell to one place that shows a tip, and answers the screen position to
/// rest the pointer at.
type Place = fn(&mut Shell) -> egui::Pos2;

/// Opens the Keyboard page of the preferences, filtered to the rows that hold `label`, and
/// answers the centre of the row's name.
fn keyboard_row(shell: &mut Shell, label: &str) -> egui::Pos2 {
    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Keyboard");
    shell.type_into("Filter", label);
    text_centre(shell, label)
}

/// Each place that shows an item's tooltip shows the one the item was registered with.
#[test]
fn a_mods_tips_show_wherever_its_items_do() {
    let places: [(&str, Place, String); 13] = [
        (
            "menu entry",
            |shell| {
                shell.click("Edit");
                shell.rect_of("Mark…").center()
            },
            COMMAND_TIP.into(),
        ),
        (
            "palette row of a panel",
            |shell| {
                shell.press("Mod+Shift+P");
                shell.type_text("Show or Hide Log");
                text_centre(shell, "Show or Hide Log")
            },
            PANEL_TIP.into(),
        ),
        (
            "toolbar button",
            |shell| shell.rect_of("Ping").center(),
            format!("Ping\n{COMMAND_TIP}"),
        ),
        (
            "tool button",
            |shell| shell.rect_of("Poke").center(),
            format!("Poke\n{TOOL_TIP}"),
        ),
        (
            "prompt field",
            |shell| {
                shell.click("Edit");
                shell.click("Mark…");
                text_centre(shell, "Depth")
            },
            PARAM_TIP.into(),
        ),
        (
            "prompt choice",
            |shell| {
                shell.click("Edit");
                shell.click("Mark…");
                shell.click("Depth");
                text_centre(shell, "Deep")
            },
            CHOICE_TIP.into(),
        ),
        (
            "tool name in the status bar",
            |shell| {
                shell.start_tool("tips.poke");
                text_centre(shell, "Poke")
            },
            TOOL_TIP.into(),
        ),
        (
            "tool option",
            |shell| {
                shell.start_tool("tips.poke");
                text_centre(shell, "Depth")
            },
            PARAM_TIP.into(),
        ),
        (
            "tool option choice",
            |shell| {
                shell.start_tool("tips.poke");
                shell.click("Depth");
                text_centre(shell, "Deep")
            },
            CHOICE_TIP.into(),
        ),
        (
            "property row",
            |shell| {
                shell.press("Mod+N");
                shell.run("tips.put", ParamValues::new());
                shell.select_all();
                text_centre(shell, "Depth")
            },
            PARAM_TIP.into(),
        ),
        (
            "panel command button",
            |shell| {
                shell.show_panel("tips.log");
                shell.rect_of("Knock").center()
            },
            COMMAND_TIP.into(),
        ),
        (
            "keyboard page command row",
            |shell| keyboard_row(shell, "Ping"),
            COMMAND_TIP.into(),
        ),
        (
            "keyboard page tool row",
            |shell| keyboard_row(shell, "Poke"),
            TOOL_TIP.into(),
        ),
    ];
    for (place, reach, expected) in places {
        let mut shell = tip_shell();
        if place != "property row" {
            shell.press("Mod+N");
        }
        let at = reach(&mut shell);
        shell.hover(at);
        for _ in 0..8 {
            shell.step();
        }
        assert_eq!(shell.texts_drawn(&expected), 1, "{place}");
    }
}

/// Each disabled control says why it is off: a button on a new line under its name, an entry or a
/// palette row in place of its tip.
#[test]
fn a_disabled_control_says_why_it_is_off() {
    let places: [(&str, Place, &str); 5] = [
        (
            "toolbar button",
            |shell| shell.rect_of("Never").center(),
            "Never\nNot available here",
        ),
        (
            "panel command button",
            |shell| {
                shell.show_panel("tips.log");
                shell.rect_of("Shut").center()
            },
            "Not available here",
        ),
        (
            "palette row",
            |shell| {
                shell.press("Mod+Shift+P");
                shell.type_text("Never");
                text_centre(shell, "Never")
            },
            "Not available here",
        ),
        (
            "entry of a top bar list",
            |shell| {
                shell.show_panel("view3d.main");
                shell.click("Camera");
                shell.rect_of("Update View").center()
            },
            "Apply a named view first.",
        ),
        (
            "top bar list",
            |shell| {
                shell.show_panel("view3d.main");
                shell.run_command("view3d.camera_front");
                shell.rect_of("Projection").center()
            },
            "Projection\nProjection: Free camera only.",
        ),
    ];
    for (place, reach, expected) in places {
        let mut shell = tip_shell();
        shell.press("Mod+N");
        let at = reach(&mut shell);
        shell.hover(at);
        for _ in 0..8 {
            shell.step();
        }
        assert_eq!(shell.texts_drawn(expected), 1, "{place}");
    }
}
