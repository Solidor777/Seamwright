// SPDX-License-Identifier: GPL-3.0-only
//! Listing and running commands, and listing and switching tools.

use seamwright_cmd::control::{
    CommandInfo, CommandRan, ControlError, ObjectChanges, ToolInfo, object_changes,
};
use seamwright_cmd::{CommandId, DocumentHandle, ToolError, ToolId};
use seamwright_doc::{Document, ParamSchema, ParamValues};

use crate::app::ShellApp;
use crate::labels;
use crate::shell_mod::CMD_QUIT;
use crate::strings::Text;

/// Every command, in registration order, with what can be run and why not.
///
/// A disabled command carries the reason a person sees as the menu entry's hover text.
pub(super) fn list(app: &ShellApp) -> Vec<CommandInfo> {
    let session = app.session();
    let registry = session.registry();
    let platform = session.keymap().platform();
    session
        .command_statuses()
        .into_iter()
        .filter_map(|status| {
            let def = registry.command(&status.id)?;
            let reason = if status.enabled {
                None
            } else {
                session
                    .disabled_reason(&status.id)
                    .map(|message| app.strings().message(registry, &message, app.units()))
            };
            Some(CommandInfo {
                id: status.id.to_string(),
                label: app.command_name(&status.id),
                tip: app.command_tip(def),
                params: def.params.clone(),
                shortcut: status.shortcut.map(|chord| chord.label(platform)),
                can_run: status.enabled,
                reason,
            })
        })
        .collect()
}

/// What a command run changed in the active project, finished a frame after the run.
pub(super) struct Started {
    /// The active project before the run, its document and its undo depth.
    before: Option<(DocumentHandle, Document, usize)>,
}

impl Started {
    /// Runs `command` with `params` the way a script or a mod would: with exactly the values
    /// given, never through a parameter prompt, a file picker or a dialog. Refused with the text a
    /// person would see when the command is unknown, disabled or fails, which includes a missing
    /// value, and when it is the quit command while a project holds work that is not saved.
    pub(super) fn begin(
        app: &mut ShellApp,
        command: &CommandId,
        params: &ParamValues,
    ) -> Result<Started, ControlError> {
        Started::check(app, command)?;
        let session = app.session();
        let before = session.active().and_then(|handle| {
            let open = session.document(handle)?;
            let editor = open.editor();
            Some((
                handle,
                editor.document().clone(),
                editor.history().undo_len(),
            ))
        });
        app.take_status();
        let result = app.run_noting_recent(command, params, None);
        result.map_err(|error| {
            let registry = app.session().registry();
            let text = labels::command_error_text(app.strings(), registry, app.units(), &error);
            ControlError::Refused(text)
        })?;
        Ok(Started { before })
    }

    /// Refuses with the text a person would see when `command` is unknown or disabled, or is the
    /// quit command while a project holds work that is not saved.
    pub(super) fn check(app: &ShellApp, command: &CommandId) -> Result<(), ControlError> {
        let known = app.session().registry().command(command).is_some();
        if !known || !app.session().is_enabled(command) {
            let name = app.command_name(command);
            return Err(ControlError::Refused(app.unavailable_text(command, &name)));
        }
        if command.to_string() == CMD_QUIT && app.quit_asks() {
            let text = app.strings().text(Text::ControlQuitUnsaved).to_owned();
            return Err(ControlError::Refused(text));
        }
        Ok(())
    }

    /// What the run did: the label of the undo step it added, the objects it changed and the text
    /// the status bar shows now.
    pub(super) fn finish(self, app: &ShellApp) -> CommandRan {
        let status = app.status_message().unwrap_or_default().to_owned();
        let mut ran = CommandRan {
            undo: None,
            changes: ObjectChanges::default(),
            status,
        };
        let Some((handle, before, depth)) = self.before else {
            return ran;
        };
        let Some(open) = app.session().document(handle) else {
            return ran;
        };
        let editor = open.editor();
        ran.changes = object_changes(&before, editor.document());
        let history = editor.history();
        // A step added at the history's limit drops the oldest one, so the depth stays there; the
        // document's revision tells that the run edited it. Below the limit only a deeper history
        // holds a new step: an undo during a simulation adds the cloth's step and takes it back.
        let edited = editor.document().revision() != before.revision();
        let full = history.undo_len() == history.limit();
        if history.undo_len() > depth || (edited && full) {
            let registry = app.session().registry();
            ran.undo = history
                .undo_label()
                .map(|message| app.strings().message(registry, message, app.units()));
        }
        ran
    }
}

/// Every tool and tool mode, with whether it is on. A tool mode is a command whose check mark
/// says whether the mode is on.
pub(super) fn tools(app: &ShellApp) -> Vec<ToolInfo> {
    let session = app.session();
    let registry = session.registry();
    let tools = registry.tools().map(|def| ToolInfo {
        id: def.id.to_string(),
        label: labels::tool_name(app.strings(), registry, &def.id),
        tip: app.strings().tool_tip(def).to_owned(),
        options: def.options.clone(),
        on: session.active_tool() == Some(&def.id),
    });
    let modes = registry
        .commands()
        .filter(|def| def.tool_mode)
        .map(|def| ToolInfo {
            id: def.id.to_string(),
            label: app.command_name(&def.id),
            tip: app.command_tip(def),
            options: ParamSchema::empty(),
            on: session.check_state(&def.id).is_some_and(|(_, on)| on),
        });
    tools.chain(modes).collect()
}

/// Turns the tool or tool mode `tool` on or off. A tool starts with `options` and the defaults of
/// the options left out, which the tool bar then shows in place of what was typed for the tool
/// before; turning off a tool that is not the running one does nothing. A tool mode is switched by
/// running its command only when it is not in the state asked for. Turning off a mode that is still
/// on afterwards (one of an exclusive group is always on) is refused, and the tool that is on stays
/// on.
pub(super) fn set_tool(
    app: &mut ShellApp,
    tool: &str,
    on: bool,
    options: &ParamValues,
) -> Result<(), ControlError> {
    let registry = app.session().registry();
    let as_tool = ToolId::parse(tool).ok().and_then(|id| {
        let schema = registry.tool(&id)?.options.clone();
        Some((id, schema))
    });
    if let Some((id, schema)) = as_tool {
        if !on {
            if app.session().active_tool() == Some(&id) {
                app.session_mut().cancel_tool();
            }
            return Ok(());
        }
        let resolved = schema.resolve(options).map_err(ToolError::Options);
        let started = resolved.and_then(|resolved| {
            app.launch_tool(&id, &resolved)?;
            Ok(resolved)
        });
        return match started {
            Ok(resolved) => {
                app.remember_tool_options(&id, resolved);
                Ok(())
            }
            Err(error) => {
                let registry = app.session().registry();
                let text = labels::tool_error_text(app.strings(), registry, app.units(), &error);
                Err(ControlError::Refused(text))
            }
        };
    }
    let mode = CommandId::parse(tool)
        .ok()
        .filter(|id| registry.command(id).is_some_and(|def| def.tool_mode));
    let Some(command) = mode else {
        let text = app.strings().format(Text::ControlNoTool, &[("name", tool)]);
        return Err(ControlError::Refused(text));
    };
    let now = app
        .session()
        .check_state(&command)
        .is_some_and(|(_, state)| state);
    if now != on {
        Started::begin(app, &command, &ParamValues::new())?;
        let still_on = app
            .session()
            .check_state(&command)
            .is_some_and(|(_, state)| state);
        if !on && still_on {
            let text = app
                .strings()
                .format(Text::ControlToolStaysOn, &[("name", tool)]);
            return Err(ControlError::Refused(text));
        }
    }
    Ok(())
}
