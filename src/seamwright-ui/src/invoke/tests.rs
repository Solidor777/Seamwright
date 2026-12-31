// SPDX-License-Identifier: GPL-3.0-only
//! Tests of command invocation: the pickers, the parameter prompt and what follows a run.

use std::sync::Mutex;

use seamwright_cmd::{
    CommandDef, CommandId, InterfaceSettings, Mod, PromptField, PromptLayout, Registrar,
    RegistryError, Session,
};
use seamwright_doc::{
    ChoiceOption, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, Value,
};

use crate::SchemaOwner;
use crate::fixtures::{DialogCall, Shell};

/// The label the prompt gives the parameter `param` of the command `command`.
fn param_text(shell: &Shell, command: &str, param: &str) -> String {
    let id = CommandId::parse(command).unwrap();
    let name = ParamName::new(param).unwrap();
    let registry = shell.app().session().registry();
    let def = registry.command(&id).unwrap().params.get(&name).unwrap();
    shell
        .app()
        .strings()
        .param_label(SchemaOwner::Command(&id), def)
}

#[test]
fn a_command_missing_only_a_file_path_opens_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.click("File");
    shell.click("Save As…");
    assert!(path.is_file());
    assert_eq!(
        dialogs.calls(),
        [DialogCall::Save {
            title: "Save As…".into(),
            extensions: vec!["seamwright".into()],
            suggested: "Untitled.seamwright".into()
        }]
    );
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.path(), Some(path.as_path()));
}

#[test]
fn cancelling_the_picker_runs_nothing() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(None);
    shell.click("File");
    shell.click("Save As…");
    let open = shell.app().session().active_document().unwrap();
    assert_eq!(open.path(), None);
    assert_eq!(shell.status(), "");
}

#[test]
fn save_without_a_path_continues_as_save_as() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    assert!(path.is_file());
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Save { .. }]));
}

#[test]
fn a_save_path_without_an_extension_gets_the_first_one() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_save(Some(shell.root().join("front")));
    shell.press("Mod+Shift+S");
    assert!(shell.root().join("front.seamwright").is_file());
}

#[test]
fn without_a_picker_the_prompt_asks_for_the_path() {
    let mut shell = Shell::start();
    let path = shell.root().join("front.seamwright");
    let given = ParamValues::from([(ParamName::new("path").unwrap(), Value::Path(path.clone()))]);
    shell.run("seamwright.save_as", given);
    shell.click("File");
    shell.click("Open…");
    let label = param_text(&shell, "seamwright.open", "path");
    shell.type_into(&label, path.to_str().unwrap());
    shell.click("Run");
    assert_eq!(shell.app().session().documents().count(), 2);
    assert!(!shell.has("Run"));
}

#[test]
fn the_prompt_asks_for_missing_text_and_runs_on_enter() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Enter");
    assert!(shell.status().contains("Cutting"));
    assert!(!shell.has("Run"));
}

#[test]
fn run_with_a_required_value_missing_explains_inside_the_prompt() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.click("Run");
    assert!(shell.has("Name is required"));
    assert!(shell.has("Run"));
}

#[test]
fn escape_closes_the_prompt_without_running() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.press("Escape");
    assert!(!shell.has("Run"));
    assert_eq!(shell.status(), "");
}

#[test]
fn a_click_outside_the_prompt_leaves_it_open_with_its_text() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    let outside = egui::pos2(2.0, 2.0);
    shell.send(egui::Event::PointerMoved(outside));
    for pressed in [true, false] {
        shell.send(egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    assert!(shell.has("Run"));
    assert_eq!(shell.status(), "");
    shell.click("Run");
    assert!(shell.status().contains("Cutting"));
}

#[test]
fn cancel_closes_the_prompt_without_running() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    shell.type_into("Name", "Cutting");
    shell.click("Cancel");
    assert!(!shell.has("Run"));
    assert_eq!(shell.status(), "");
}

#[test]
fn enter_on_the_browse_button_browses_and_does_not_run() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.focus("Browse…");
    shell.press("Enter");
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Open { .. }]));
    assert!(shell.has("Run"));
    let document = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document();
    assert_eq!(document.objects().count(), 0);
}

#[test]
fn enter_reaches_run_when_the_first_parameter_is_a_checkbox() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Style Note…");
    shell.press("Enter");
    assert!(shell.has("Style is required"));
}

#[test]
fn the_prompt_keeps_working_while_a_browse_picker_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    dialogs.hold();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    shell.click("Browse…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.click("Run");
    assert!(shell.has("Run"), "the path is still missing");
    dialogs.release();
    shell.step();
    shell.click("Run");
    assert!(!shell.has("Run"));
    assert_eq!(dialogs.calls().len(), 1);
}

#[test]
fn the_window_keeps_working_while_a_picker_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    dialogs.hold();
    shell.click("File");
    shell.click("Save As…");
    assert!(!path.exists());
    shell.click("File");
    assert!(shell.has("Quit"));
    dialogs.release();
    shell.step();
    assert!(path.is_file());
}

#[test]
fn a_second_picker_is_refused_while_one_is_open() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.hold();
    shell.click("File");
    shell.click("Save As…");
    shell.click("File");
    shell.click("Open…");
    assert_eq!(shell.status(), "A file picker is already open");
    assert_eq!(dialogs.calls().len(), 1);
}

#[test]
fn the_answer_reaches_the_document_the_picker_was_opened_for() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    let path = shell.root().join("front.seamwright");
    dialogs.answer_save(Some(path.clone()));
    dialogs.hold();
    let first = shell.app().session().active().unwrap();
    shell.click("File");
    shell.click("Save As…");
    shell.click("File");
    shell.click("New");
    let second = shell.app().session().active().unwrap();
    assert_ne!(first, second);
    dialogs.release();
    shell.step();
    let session = shell.app().session();
    assert_eq!(
        session.document(first).unwrap().path(),
        Some(path.as_path())
    );
    assert_eq!(session.document(second).unwrap().path(), None);
}

#[test]
fn browse_fills_a_path_row_from_the_picker() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    dialogs.answer_open(Some(shell.root().join("notes.txt")));
    shell.click("Tools");
    shell.click("pad");
    shell.click("Label File…");
    shell.click("Browse…");
    let label = param_text(&shell, "pad.label_file", "label");
    shell.type_into(&label, "Hem");
    shell.click("Run");
    let document = shell
        .app()
        .session()
        .active_document()
        .unwrap()
        .editor()
        .document();
    let title = ParamName::new("title").unwrap();
    assert_eq!(
        document.objects().next().unwrap().value(&title),
        Some(&Value::Text("Hem".into()))
    );
    assert!(matches!(&dialogs.calls()[..], [DialogCall::Open { .. }]));
}

/// Opens the prompt of the command `id` from the palette on a shell whose only piece, a
/// 200 mm by 100 mm rectangle, is selected.
fn open_shape_prompt(id: &str) -> Shell {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(200.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let label = shell.palette_label(id);
    shell.press("Mod+Shift+P");
    shell.type_text(&label);
    shell.press("Enter");
    assert!(shell.prompt_open());
    shell
}

/// With Keep proportions on, a new width scales the height by the same factor, and the command
/// then receives both values.
#[test]
fn keep_proportions_scales_the_partner_field() {
    let mut shell = open_shape_prompt("pattern.add_internal_rectangle");
    assert_eq!(shell.is_checked("Keep proportions"), Some(false));
    shell.type_into("Width", "20");
    shell.press("Tab");
    shell.type_into("Height", "10");
    shell.press("Tab");
    shell.click("Keep proportions");
    assert_eq!(shell.is_checked("Keep proportions"), Some(true));
    shell.type_into("Width", "40");
    shell.press("Tab");
    assert_eq!(shell.field_number("Width"), Some(40.0));
    assert_eq!(shell.field_number("Height"), Some(20.0));
    shell.click("Run");
    let geometry = crate::fixtures::pattern_geometry(&shell);
    let internal = &geometry.pieces()[0].internals[0];
    let bounds = internal.path.bounds();
    assert!((bounds.max.x - bounds.min.x - 40.0).abs() < 1e-9);
    assert!((bounds.max.y - bounds.min.y - 20.0).abs() < 1e-9);
}

/// With Keep proportions off, editing one field leaves the other as typed.
#[test]
fn proportions_are_not_kept_unless_asked() {
    let mut shell = open_shape_prompt("pattern.add_internal_ellipse");
    shell.type_into("Width", "20");
    shell.press("Tab");
    shell.type_into("Height", "10");
    shell.press("Tab");
    shell.type_into("Width", "40");
    shell.press("Tab");
    assert_eq!(shell.field_number("Height"), Some(10.0));
}

/// A partner whose old edited value is 0, or that is unset, is left alone.
#[test]
fn keep_proportions_leaves_the_partner_when_the_old_value_is_zero_or_unset() {
    use crate::FieldValue;
    let single = |value: f64| FieldValue::Single(Value::mm(value));
    assert_eq!(
        super::scaled_partner(&single(10.0), &single(30.0), &Value::mm(20.0)),
        Some(Value::mm(60.0))
    );
    assert_eq!(
        super::scaled_partner(&single(0.0), &single(30.0), &Value::mm(20.0)),
        None
    );
    assert_eq!(
        super::scaled_partner(&FieldValue::Missing, &single(30.0), &Value::mm(20.0)),
        None
    );
    assert_eq!(
        super::scaled_partner(&single(10.0), &FieldValue::Missing, &Value::mm(20.0)),
        None
    );
}

/// The style each run of `ask.restyle` received, in order.
static RESTYLED: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// The prompt of `ask.restyle`: none while the active document holds no object, otherwise the
/// style field offering only plain and bold.
fn restyle_prompt(session: &Session) -> Option<PromptLayout> {
    let open = session.active_document()?;
    open.editor().document().objects().next()?;
    Some(PromptLayout::new(vec![
        PromptField::new("style").with_choices(&["plain", "bold"]),
    ]))
}

/// A mod whose one command decides from the document whether its prompt opens.
struct AskMod;

impl Mod for AskMod {
    /// The namespace of the mod.
    fn namespace(&self) -> &str {
        "ask"
    }

    /// Registers `ask.restyle`, which has a bool, a three-option choice and a prompt function.
    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let option = |id: &str, label: &str| ChoiceOption {
            id: id.into(),
            label: label.into(),
            tip: String::new(),
        };
        let params = ParamSchema::new(vec![
            ParamDef {
                name: ParamName::new("pinned").unwrap(),
                label: "Pinned".into(),
                tip: String::new(),
                ty: ParamType::Bool,
                default: Some(Value::Bool(false)),
            },
            ParamDef {
                name: ParamName::new("style").unwrap(),
                label: "Style".into(),
                tip: String::new(),
                ty: ParamType::Choice {
                    options: vec![
                        option("plain", "Plain"),
                        option("bold", "Bold"),
                        option("loud", "Loud"),
                    ],
                },
                default: Some(Value::Choice("plain".into())),
            },
        ])
        .unwrap()
        .grouped_as_options();
        let id = CommandId::parse("ask.restyle").unwrap();
        registrar.command(
            CommandDef::new(id, "Restyle", |_context, params| {
                let style = params.get(&ParamName::new("style").unwrap()).cloned();
                RESTYLED.lock().unwrap().extend(style);
                Ok(())
            })
            .with_params(params)
            .with_prompt(restyle_prompt),
        )
    }
}

/// A command with a prompt function runs at once with its defaults when the function returns
/// nothing, and opens a prompt with only the fields and options it returns when it returns a
/// layout.
#[test]
fn a_prompt_function_decides_whether_the_prompt_opens_and_what_it_shows() {
    let mut shell = Shell::start_owned(|config| config.with_mod(Box::new(AskMod)));
    let label = shell.palette_label("ask.restyle");
    shell.press("Mod+Shift+P");
    shell.type_text(&label);
    shell.press("Enter");
    assert!(!shell.prompt_open());
    assert_eq!(
        *RESTYLED.lock().unwrap(),
        vec![Value::Choice("plain".into())]
    );
    shell.run("pad.add_pin", ParamValues::new());
    shell.press("Mod+Shift+P");
    shell.type_text(&label);
    shell.press("Enter");
    assert!(shell.prompt_open());
    assert!(!shell.has("Pinned"));
    shell.click("Style");
    assert!(shell.has("Plain") && shell.has("Bold"));
    assert!(!shell.has("Loud"));
    shell.click("Bold");
    shell.click("Run");
    assert_eq!(RESTYLED.lock().unwrap().len(), 2);
    assert_eq!(RESTYLED.lock().unwrap()[1], Value::Choice("bold".into()));
}

/// The prompt of `show.label` opens with the canvas snap step, which its start function reads
/// from the interface settings.
fn step_start(_session: &Session, interface: &InterfaceSettings) -> ParamValues {
    let mut values = ParamValues::new();
    if let Some(Value::Number { value, .. }) = interface.get("canvas.snap_step") {
        values.insert(
            ParamName::new("label").unwrap(),
            Value::Text(format!("step {value}")),
        );
    }
    values
}

/// A mod whose one command prefills its text field from the canvas settings.
struct ShowMod;

impl Mod for ShowMod {
    /// The namespace of the mod.
    fn namespace(&self) -> &str {
        "show"
    }

    /// Registers `show.label`, which has a required text parameter and a start function.
    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let params = ParamSchema::new(vec![ParamDef {
            name: ParamName::new("label").unwrap(),
            label: "Label".into(),
            tip: String::new(),
            ty: ParamType::Text {
                multiline: false,
                max_chars: 64,
            },
            default: None,
        }])
        .unwrap()
        .grouped_as_options();
        let id = CommandId::parse("show.label").unwrap();
        registrar.command(
            CommandDef::new(id, "Show label", |_context, _params| Ok(()))
                .with_params(params)
                .with_start(step_start),
        )
    }
}

/// A command from a mod can prefill a prompt field from the canvas settings through its start
/// function.
#[test]
fn a_start_function_prefills_a_field_from_the_canvas_settings() {
    let mut shell = Shell::start_owned(|config| config.with_mod(Box::new(ShowMod)));
    shell.run_from_palette("show.label");
    assert_eq!(shell.field_text("Label").as_deref(), Some("step 25"));
}

#[test]
fn a_prompt_shows_its_fields_under_the_options_heading() {
    let mut shell = Shell::start();
    shell.click("Window");
    shell.click("Layouts");
    shell.click("Save Layout…");
    assert!(shell.has("Options"));
    assert!(shell.has("Name"));
}
