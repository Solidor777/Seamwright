// SPDX-License-Identifier: GPL-3.0-only
//! Tests of what a tool shows about itself (a note, a refused target, a tooltip, a step taken
//! back with Escape) and of a tool slot that holds tools.

use std::sync::Arc;

use glam::dvec2;
use seamwright_cmd::control::ControlRequest;
use seamwright_cmd::{
    Action, CommandDef, CommandId, MessageDef, Mod, PanelId, PickKind, PointerInput, Preview,
    PreviewShape, Prompt, Registrar, RegistryError, Tool, ToolDef, ToolError, ToolId, ToolInput,
    ToolStep, ToolView,
};
use seamwright_doc::{Message, ParamSchema, ParamValues, QualifiedName};
use seamwright_render::canvas::CanvasPalette;

use crate::button_row::HOLD_SECONDS;
use crate::fixtures::{Shell, shell_rect};
use crate::{Icon, UiMod, UiRegistrar, UiRegistryError};

/// A tool that refuses a target right of x = 100 mm and accepts `Back` once a click was made.
struct ProbeTool {
    /// The clicks made and not taken back.
    clicks: u32,
}

impl Tool for ProbeTool {
    fn prompt(&self) -> Prompt {
        let mut accepts = vec![PickKind::Pointer {
            stream: false,
            anchor: None,
            snap: true,
        }];
        if self.clicks > 0 {
            accepts.push(PickKind::Back);
        }
        Prompt {
            message: Message::parse("probe.prompt").unwrap(),
            accepts,
        }
    }

    fn preview(&self, _view: &ToolView<'_>, pointer: &PointerInput) -> Preview {
        let at = pointer.release;
        Preview {
            shapes: vec![PreviewShape::Polyline {
                points: vec![at, at + dvec2(0.0, 20.0)],
                closed: false,
            }],
            note: Some((at, Message::parse("probe.note").unwrap())),
            refused: (at.x > 100.0).then(|| Message::parse("probe.far").unwrap()),
        }
    }

    fn input(&mut self, _view: &ToolView<'_>, input: ToolInput) -> Result<ToolStep, ToolError> {
        match input {
            ToolInput::Pointer(_) => self.clicks += 1,
            ToolInput::Back => self.clicks -= 1,
            _ => return Err(ToolError::UnexpectedInput),
        }
        Ok(ToolStep::Continue)
    }
}

/// The tools `probe.step`, whose Escape steps back and which has a tip, and `probe.plain`, which
/// has neither, together in one slot of the canvas grid.
struct ProbeMod;

impl Mod for ProbeMod {
    fn namespace(&self) -> &str {
        "probe"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let command = CommandId::parse("probe.done").unwrap();
        registrar.command(CommandDef::new(command.clone(), "Done", |_, _| Ok(())))?;
        for (key, english) in [
            ("probe.prompt", "Click a target"),
            ("probe.note", "A note"),
            ("probe.far", "Too far right"),
        ] {
            let key = QualifiedName::parse(key).unwrap();
            registrar.message(MessageDef::new(key, english))?;
        }
        for (id, label, tip, escape_steps_back) in [
            ("probe.step", "Step", "Clicks and takes back", true),
            ("probe.plain", "Plain", "", false),
        ] {
            registrar.tool(ToolDef {
                id: ToolId::parse(id).unwrap(),
                label: label.into(),
                default_shortcut: None,
                options: ParamSchema::empty(),
                values: ParamSchema::empty(),
                places_at_pointer: false,
                tip: tip.into(),
                escape_steps_back,
                finishes_without_click: |_| false,
                command: command.clone(),
                create: Arc::new(|_| Box::new(ProbeTool { clicks: 0 })),
            })?;
        }
        Ok(())
    }
}

impl UiMod for ProbeMod {
    fn namespace(&self) -> &str {
        "probe"
    }

    fn register_ui(&self, registrar: &mut UiRegistrar<'_>) -> Result<(), UiRegistryError> {
        registrar.panel_toolbar_slot(
            &PanelId::parse("canvas.pattern").unwrap(),
            &[
                (Action::Tool(tool_id("probe.step")), Icon::SHIRT),
                (Action::Tool(tool_id("probe.plain")), Icon::PERSON_WALKING),
            ],
        )
    }
}

/// The tool id `id`.
fn tool_id(id: &str) -> ToolId {
    ToolId::parse(id).unwrap()
}

/// A shell with the probe tools.
fn probe_shell() -> Shell {
    Shell::start_owned(|config| {
        config
            .with_mod(Box::new(ProbeMod))
            .with_ui_mod(Box::new(ProbeMod))
    })
}

/// The running tool.
fn running(shell: &Shell) -> Option<ToolId> {
    shell.app().session().active_tool().cloned()
}

/// Whether the running tool's prompt accepts `Back`, which the probe does while it holds a click.
fn holds_a_click(shell: &Shell) -> bool {
    let prompt = shell.app().session().tool_prompt().unwrap();
    prompt.accepts.contains(&PickKind::Back)
}

/// Whether the button labelled `label` shows `icon`.
fn shows_icon(shell: &Shell, label: &str, icon: Icon) -> bool {
    let button = shell.rect_of(label);
    let glyph = icon.0.to_string();
    let drawn = shell.text_rects_of(&glyph);
    drawn.iter().any(|rect| button.contains(rect.center()))
}

/// The number of lines of the last frame drawn in the warning colour of either theme.
fn warning_lines(shell: &Shell) -> usize {
    let colours = [CanvasPalette::dark(), CanvasPalette::light()].map(|palette| {
        let [r, g, b, a] = palette.warning.0;
        egui::Color32::from_rgba_premultiplied(r, g, b, a)
    });
    shell.lines_drawn_in(&colours)
}

/// A slot of two tools starts the one chosen in its hold menu, and then shows that tool's icon and
/// starts it with a click.
#[test]
fn a_slot_holds_tools_and_shows_the_one_started_last() {
    let mut shell = probe_shell();
    assert!(shows_icon(&shell, "Step", Icon::SHIRT));
    let at = shell.rect_of("Step").center();
    shell.press_view3d(at, false);
    shell.advance(HOLD_SECONDS + 0.1);
    shell.release_view3d(at);
    assert_eq!(
        running(&shell),
        None,
        "the release of the hold started nothing"
    );
    shell.click("Plain");
    assert_eq!(running(&shell), Some(tool_id("probe.plain")));
    assert!(shows_icon(&shell, "Plain", Icon::PERSON_WALKING));
    shell.press("Escape");
    assert_eq!(running(&shell), None);
    shell.click("Plain");
    assert_eq!(running(&shell), Some(tool_id("probe.plain")));
    shell.press("Escape");

    shell.control(ControlRequest::SetTool {
        tool: "probe.step".into(),
        on: true,
        options: ParamValues::new(),
    });
    assert_eq!(running(&shell), Some(tool_id("probe.step")));
    assert!(shows_icon(&shell, "Step", Icon::SHIRT));
}

/// Escape takes back a click of a tool that says so and ends it when no click is left; it ends any
/// other tool at once.
#[test]
fn escape_takes_back_a_step_when_the_tool_says_so() {
    let mut shell = probe_shell();
    shell.click("Step");
    shell.canvas_click(dvec2(20.0, 20.0));
    assert!(holds_a_click(&shell));
    shell.press("Escape");
    assert_eq!(running(&shell), Some(tool_id("probe.step")));
    assert!(!holds_a_click(&shell));
    shell.press("Escape");
    assert_eq!(running(&shell), None);

    shell.secondary_click("Step");
    shell.click("Plain");
    shell.canvas_click(dvec2(20.0, 20.0));
    assert!(holds_a_click(&shell));
    shell.press("Escape");
    assert_eq!(running(&shell), None);
}

/// Over a refused target the status bar gives the reason in place of the prompt and the preview is
/// drawn in the warning colour; the note is drawn beside its point.
#[test]
fn a_refused_target_is_named_in_the_status_bar() {
    let mut shell = probe_shell();
    shell.click("Step");
    shell.canvas_hover(dvec2(150.0, 0.0));
    assert!(shell.has("Too far right") && !shell.has("Click a target"));
    assert!(warning_lines(&shell) > 0);
    assert_eq!(shell.texts_drawn("A note"), 1);
    shell.canvas_hover(dvec2(50.0, 0.0));
    assert!(shell.has("Click a target") && !shell.has("Too far right"));
    assert_eq!(warning_lines(&shell), 0);
}

/// A tool's note and the snap label that hang from the same point are drawn apart.
#[test]
fn a_note_and_a_snap_label_on_one_point_can_both_be_read() {
    let mut shell = probe_shell();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(80.0, 40.0));
    shell.click("Step");
    shell.canvas_hover(dvec2(80.0, 40.0));
    let note = shell.text_rects_of("A note");
    let label = shell.text_rects_of("Cursor to point");
    assert_eq!((note.len(), label.len()), (1, 1));
    assert!(!note[0].intersects(label[0]), "{note:?} over {label:?}");
}

/// The tooltip of a tool's button is its name and, on a new line, its tip.
#[test]
fn a_tools_tip_follows_its_name_in_the_tooltip() {
    let mut shell = probe_shell();
    let button = shell.rect_of("Step").center();
    shell.hover(button);
    for _ in 0..8 {
        shell.step();
    }
    assert_eq!(shell.texts_drawn("Step\nClicks and takes back"), 1);
}
