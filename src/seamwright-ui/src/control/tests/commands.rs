// SPDX-License-Identifier: GPL-3.0-only
//! Tests of listing and running commands and of listing and switching tools.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::dvec2;
use seamwright_cmd::control::{
    CommandInfo, CommandRan, ControlAnswer, ControlError, ControlRequest, ObjectFilter, ToolInfo,
    WaitUntil,
};
use seamwright_cmd::{CheckKind, CommandDef, CommandId, Mod, Registrar, RegistryError};
use seamwright_doc::{ParamName, ParamValues, Value};

use super::{answer, begin, call, finish};
use crate::fixtures::{Shell, piece_count, shell_rect};

/// A request to run `command` with no values.
pub(super) fn run(command: &str) -> ControlRequest {
    run_with(command, ParamValues::new())
}

/// A request to run `command` with `params`.
fn run_with(command: &str, params: ParamValues) -> ControlRequest {
    ControlRequest::RunCommand {
        command: CommandId::parse(command).unwrap(),
        params,
    }
}

/// The report of a command the shell ran for `request`.
fn ran(shell: &mut Shell, request: ControlRequest) -> CommandRan {
    match answer(shell, request) {
        ControlAnswer::Ran(ran) => ran,
        other => panic!("{other:?}"),
    }
}

/// The commands the shell lists.
fn commands(shell: &mut Shell) -> Vec<CommandInfo> {
    match answer(shell, ControlRequest::ListCommands) {
        ControlAnswer::Commands(commands) => commands,
        other => panic!("{other:?}"),
    }
}

/// The tools and tool modes the shell lists.
fn tools(shell: &mut Shell) -> Vec<ToolInfo> {
    match answer(shell, ControlRequest::ListTools) {
        ControlAnswer::Tools(tools) => tools,
        other => panic!("{other:?}"),
    }
}

/// The ids of the tools and modes that are on.
fn on(shell: &mut Shell) -> Vec<String> {
    let listed = tools(shell);
    listed
        .into_iter()
        .filter(|tool| tool.on)
        .map(|tool| tool.id)
        .collect()
}

/// Turns the tool or mode `tool` on or off.
fn switch(shell: &mut Shell, tool: &str, on: bool) {
    let request = ControlRequest::SetTool {
        tool: tool.to_owned(),
        on,
        options: ParamValues::new(),
    };
    assert_eq!(answer(shell, request), ControlAnswer::Done);
}

/// A mod with one tool mode, a command that flips a flag the mode's check mark shows.
struct ModeMod;

impl Mod for ModeMod {
    /// The namespace of the mode's command.
    fn namespace(&self) -> &str {
        "mode"
    }

    /// Registers the command `mode.sketch`.
    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let flag = Arc::new(AtomicBool::new(false));
        let reader = Arc::clone(&flag);
        let command = CommandDef::new(
            CommandId::parse("mode.sketch").unwrap(),
            "Sketch Mode",
            move |_context, _params| {
                flag.fetch_xor(true, Ordering::SeqCst);
                Ok(())
            },
        )
        .as_tool_mode()
        .with_checked(CheckKind::Toggle, move |_session| {
            reader.load(Ordering::SeqCst)
        });
        registrar.command(command)
    }
}

/// A command that adds an object answers the label of the undo step it added and the id of the
/// object.
#[test]
fn run_command_answers_its_undo_step_and_the_object_ids() {
    let mut shell = Shell::start();
    let ran = ran(&mut shell, run("scene.add_sphere"));
    assert_eq!((ran.undo.is_some(), ran.changes.added.len()), (true, 1));
    assert_eq!(ran.undo.as_deref(), Some("Add Sphere"));
}

/// A command run without a value it needs is refused with the reason, and the parameter prompt
/// the menus would open stays shut.
#[test]
fn a_missing_value_is_an_error_and_opens_no_prompt() {
    let mut shell = Shell::start();
    let refused = call(&mut shell, run("pattern.create_rectangle"));
    assert!(matches!(&refused, Err(ControlError::Refused(text)) if text.contains("width")));
    assert!(!shell.app().prompt_open());
}

/// A disabled command is listed with the text its menu entry shows as hover text.
#[test]
fn a_command_that_cannot_run_gives_the_reason_a_person_sees() {
    let mut shell = Shell::start();
    let undo = CommandId::parse("seamwright.undo").unwrap();
    let session = shell.app().session();
    let reason = session.disabled_reason(&undo).expect("nothing to undo");
    let tooltip = shell
        .app()
        .strings()
        .message(session.registry(), &reason, shell.app().units());
    let listed = commands(&mut shell);
    let info = listed
        .iter()
        .find(|info| info.id == "seamwright.undo")
        .unwrap();
    assert_eq!(info.reason, Some(tooltip));
    assert!(!info.can_run);
}

/// A command that reports only in the status bar answers that text.
#[test]
fn a_command_that_reports_in_the_status_bar_returns_that_text() {
    let mut shell = Shell::start();
    let name = ParamValues::from([(ParamName::new("name").unwrap(), Value::Text("Ghost".into()))]);
    let ran = ran(&mut shell, run_with("shell.use_layout", name));
    assert_eq!(ran.status, "No layout named Ghost");
}

/// A drawing tool, the pin tool and a mod's mode each show as on after they are started and as
/// off after they are stopped; the Move tool is active at the start and again after the pin tool stops.
#[test]
fn tools_and_view_modes_are_listed_started_and_stopped() {
    let mut shell = Shell::start_owned(|config| config.with_mod(Box::new(ModeMod)));
    let mover = "view3d.gizmo_move";
    assert_eq!(on(&mut shell), [mover]);
    for id in ["pattern.polygon", "mode.sketch"] {
        switch(&mut shell, id, true);
        let mut on_after_start = on(&mut shell);
        on_after_start.sort();
        switch(&mut shell, id, false);
        let on_after_stop = on(&mut shell);
        let mut expected = vec![id.to_owned(), mover.to_owned()];
        expected.sort();
        assert_eq!(on_after_start, expected, "{id}");
        assert_eq!(on_after_stop, [mover], "{id}");
    }
    switch(&mut shell, "view3d.pin_tool", true);
    assert_eq!(on(&mut shell), ["view3d.pin_tool"]);
    switch(&mut shell, "view3d.pin_tool", false);
    assert_eq!(on(&mut shell), [mover]);
}

/// Turning off the 3D tool that is on is refused with the reason and leaves that tool on.
#[test]
fn turning_off_the_tool_that_must_stay_on_is_refused() {
    let mut shell = Shell::start();
    let mover = "view3d.gizmo_move";
    let request = ControlRequest::SetTool {
        tool: mover.to_owned(),
        on: false,
        options: ParamValues::new(),
    };
    let refused = call(&mut shell, request);
    assert!(
        matches!(&refused, Err(ControlError::Refused(text))
            if text.contains(mover) && text.contains("cannot be turned off")
                && text.contains("another tool")),
        "{refused:?}"
    );
    assert_eq!(on(&mut shell), [mover]);
}

/// Turning off a mode that can go off, and turning off a tool that is already off, are answered Ok.
#[test]
fn turning_off_a_tool_that_can_go_off_or_is_off_is_answered_ok() {
    let mut shell = Shell::start_owned(|config| config.with_mod(Box::new(ModeMod)));
    switch(&mut shell, "mode.sketch", true);
    switch(&mut shell, "mode.sketch", false);
    switch(&mut shell, "view3d.pin_tool", false);
    assert_eq!(on(&mut shell), ["view3d.gizmo_move"]);
}

/// A tool that does not exist is refused by name.
#[test]
fn a_tool_that_does_not_exist_is_refused() {
    let mut shell = Shell::start();
    let request = ControlRequest::SetTool {
        tool: "pattern.nothing".to_owned(),
        on: true,
        options: ParamValues::new(),
    };
    let refused = call(&mut shell, request);
    assert!(
        matches!(&refused, Err(ControlError::Refused(text)) if text.contains("pattern.nothing"))
    );
}

/// The report of a command whose call `pending` answered.
fn report(reply: seamwright_cmd::control::ControlReply) -> CommandRan {
    match reply {
        Ok(ControlAnswer::Ran(ran)) => ran,
        other => panic!("{other:?}"),
    }
}

/// Two commands sent together each report their own undo step and their own changes.
#[test]
fn commands_sent_together_each_report_their_own_changes() {
    let mut shell = Shell::start();
    let sphere = begin(&shell, run("scene.add_sphere"));
    let cube = begin(&shell, run("scene.add_cube"));
    let sphere = report(finish(&mut shell, &sphere));
    let cube = report(finish(&mut shell, &cube));
    assert_eq!(
        (
            sphere.undo.as_deref(),
            sphere.changes.added.len(),
            cube.undo.as_deref(),
            cube.changes.added.len()
        ),
        (Some("Add Sphere"), 1, Some("Add Cube"), 1)
    );
}

/// A command sent right after "next project" acts on the project that call made the active one.
#[test]
fn a_command_sent_after_next_project_acts_on_that_project() {
    let mut shell = Shell::start();
    shell.run_command("seamwright.new");
    let session = shell.app().session();
    let handles: Vec<_> = session.documents().map(|(handle, _)| handle).collect();
    let (first, second) = (handles[0], handles[1]);
    assert_eq!(session.active(), Some(second));
    let next = begin(&shell, run("shell.next_document"));
    let sphere = begin(&shell, run("scene.add_sphere"));
    finish(&mut shell, &next).unwrap();
    finish(&mut shell, &sphere).unwrap();
    let count = |handle| {
        let session = shell.app().session();
        let open = session.document(handle).unwrap();
        open.editor().document().objects().count()
    };
    assert_eq!((count(first), count(second)), (1, 0));
}

/// A command run when the history already holds the most steps it keeps still names its step.
#[test]
fn undo_names_the_step_when_the_history_is_full() {
    let mut shell = Shell::start();
    let note = CommandId::parse("pad.add_note").unwrap();
    for _ in 0..256 {
        let session = shell.app_mut().session_mut();
        session.run(&note, &ParamValues::new(), None).unwrap();
    }
    let session = shell.app().session();
    let depth = session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len();
    assert_eq!(depth, 256);
    let ran = ran(&mut shell, run("scene.add_sphere"));
    assert_eq!(ran.undo.as_deref(), Some("Add Sphere"));
}

/// Undo while the cloth falls first writes the cloth as a step and takes that step back, so the
/// run adds none.
#[test]
fn undo_during_a_run_names_no_step() {
    let mut shell = Shell::start_owned(|config| config);
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 100.0));
    shell.run("sim.simulate", ParamValues::new());
    let wait = ControlRequest::Wait {
        until: WaitUntil::ClothSettled,
        limit_s: 0.05,
    };
    call(&mut shell, wait).unwrap();
    let ran = ran(&mut shell, run("seamwright.undo"));
    assert_eq!(ran.undo, None);
}

/// Quit with work that is not saved is refused with a reason, and no dialog opens.
#[test]
fn quit_with_unsaved_work_is_refused_and_opens_no_dialog() {
    let mut shell = Shell::start();
    shell.run_command("scene.add_sphere");
    let refused = call(&mut shell, run("shell.quit"));
    shell.step();
    assert!(
        matches!(&refused, Err(ControlError::Refused(text)) if text.contains("not saved")),
        "{refused:?}"
    );
    assert!(!shell.app().should_close());
    assert_eq!(shell.app().dialog_title(), None);
}

/// After a tool is switched on with options, the tool bar shows those options, with the defaults
/// for the ones left out, and the values typed for the tool before are gone, the text of a field
/// that still has the keyboard focus included.
#[test]
fn the_options_a_tool_starts_with_are_the_options_the_tool_bar_shows() {
    let mut shell = Shell::start();
    shell.click("Tools");
    shell.click("pad");
    shell.click("Stamp");
    let anchor_before = shell.field_text("Anchor X");
    shell.type_into("Anchor X", "9");
    shell.type_into("Count", "3");
    let count = ParamName::new("count").unwrap();
    let request = ControlRequest::SetTool {
        tool: "pad.stamp".to_owned(),
        on: true,
        options: ParamValues::from([(count, Value::Int(5))]),
    };
    assert_eq!(answer(&mut shell, request.clone()), ControlAnswer::Done);
    shell.step();
    assert_eq!(shell.field_text("Count").as_deref(), Some("5"));
    assert_eq!(shell.field_text("Anchor X"), anchor_before);
    shell.type_into("Anchor X", "9");
    assert_eq!(answer(&mut shell, request), ControlAnswer::Done);
    shell.step();
    assert_eq!(shell.field_text("Anchor X"), anchor_before);
    shell.press("Enter");
    let open = shell.app().session().active_document().unwrap();
    let count = ParamName::new("count").unwrap();
    let counts: Vec<_> = open
        .editor()
        .document()
        .objects()
        .map(|object| object.value(&count).cloned())
        .collect();
    assert_eq!(counts, [Some(Value::Int(5))]);
}

/// The text a shell puts on the system clipboard when it copies a piece.
pub(super) fn copied_piece_text() -> String {
    let mut source = Shell::start();
    shell_rect(&mut source, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    source.press("Mod+C");
    source
        .copied_text()
        .expect("the copy fills the system clipboard")
}

/// Running Paste takes the system clipboard's text, as a person's paste does, and answers after the
/// paste ran: a shell that never copied pastes the piece another shell copied.
#[test]
fn run_command_paste_pastes_the_system_clipboards_fragment() {
    let text = copied_piece_text();
    let mut shell = Shell::start();
    shell.set_system_clipboard(&text);
    assert_eq!(piece_count(&shell), 0);
    let ran = ran(&mut shell, run("pattern.paste"));
    assert_eq!(
        (ran.changes.added.is_empty(), ran.undo.is_some()),
        (false, true)
    );
    assert_eq!(piece_count(&shell), 1);
}

/// Text on the system clipboard that is no pattern fragment is refused with the message a person
/// sees, and the earlier in-app copy does not stand in for it.
#[test]
fn run_command_paste_refuses_text_that_is_no_fragment() {
    let mut shell = Shell::start();
    shell_rect(&mut shell, dvec2(0.0, 0.0), dvec2(100.0, 50.0));
    shell.press("Mod+C");
    shell.set_system_clipboard("plain words from a mail program");
    let refused = call(&mut shell, run("pattern.paste"));
    let message = "The clipboard holds no pattern pieces.";
    assert!(
        matches!(&refused, Err(ControlError::Refused(text)) if text == message),
        "{refused:?}"
    );
    assert_eq!(piece_count(&shell), 1);
    assert!(shell.has(message));
}

/// A call sent after a paste is answered once the paste ran, so it sees the pasted piece.
#[test]
fn a_call_after_run_command_paste_sees_the_pasted_piece() {
    let text = copied_piece_text();
    let mut shell = Shell::start();
    shell.set_system_clipboard(&text);
    let paste = begin(&shell, run("pattern.paste"));
    let read = begin(
        &shell,
        ControlRequest::ReadProject {
            objects: ObjectFilter::All,
        },
    );
    finish(&mut shell, &paste).unwrap();
    match finish(&mut shell, &read) {
        Ok(ControlAnswer::Project(project)) => assert!(project.objects.len() > 1),
        other => panic!("{other:?}"),
    }
}
