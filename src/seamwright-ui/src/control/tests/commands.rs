// SPDX-License-Identifier: GPL-3.0-only
//! Tests of listing and running commands and of listing and switching tools.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use seamwright_cmd::control::{
    CommandInfo, CommandRan, ControlAnswer, ControlError, ControlRequest, ToolInfo,
};
use seamwright_cmd::{CheckKind, CommandDef, CommandId, Mod, Registrar, RegistryError};
use seamwright_doc::{ParamName, ParamValues, Value};

use super::{answer, call};
use crate::fixtures::Shell;

/// A request to run `command` with no values.
fn run(command: &str) -> ControlRequest {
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
/// off after they are stopped.
#[test]
fn tools_and_view_modes_are_listed_started_and_stopped() {
    let mut shell = Shell::start_owned(|config| config.with_mod(Box::new(ModeMod)));
    for id in ["pattern.polygon", "view3d.pin_tool", "mode.sketch"] {
        switch(&mut shell, id, true);
        let on_after_start = on(&mut shell);
        switch(&mut shell, id, false);
        let on_after_stop = on(&mut shell);
        assert_eq!(on_after_start, [id], "{id}");
        assert!(on_after_stop.is_empty(), "{id}");
    }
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
