// SPDX-License-Identifier: GPL-3.0-only
//! Reading the project and choosing what is selected.

use seamwright_cmd::Selection;
use seamwright_cmd::control::{
    ControlError, ObjectFilter, ProjectInfo, ProjectState, SimulationState, ToolOn,
};
use seamwright_doc::ObjectId;

use super::commands;
use crate::app::ShellApp;
use crate::status::file_title;
use crate::strings::Text;

/// The state of the program: the open projects, the objects of the active one that `filter`
/// lets through, its selection, the tool or tool mode that is on, the open dialog, the simulation
/// and the last report of the shell.
///
/// The tool is the first one `commands::tools` lists as on, so the state and the list agree. Only
/// a running tool has a prompt.
pub(super) fn project(app: &ShellApp, filter: &ObjectFilter) -> ProjectState {
    let session = app.session();
    let strings = app.strings();
    let active = session.active();
    let projects = session
        .documents()
        .map(|(handle, open)| ProjectInfo {
            project: handle.raw(),
            name: file_title(strings, open.path()),
            path: open.path().map(std::path::Path::to_path_buf),
            modified: open.editor().is_modified(),
            active: Some(handle) == active,
        })
        .collect();
    let open = session.active_document();
    let objects = open
        .map(|open| {
            open.editor()
                .document()
                .objects()
                .filter(|object| match filter {
                    ObjectFilter::All => true,
                    ObjectFilter::Kind(kind) => object.kind() == kind,
                    ObjectFilter::Ids(ids) => ids.contains(&object.id()),
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let selection = open
        .map(|open| open.selection().ids().to_vec())
        .unwrap_or_default();
    let tool = commands::tools(app)
        .into_iter()
        .find(|tool| tool.on)
        .map(|tool| ToolOn {
            id: tool.id,
            prompt: session
                .tool_prompt()
                .map(|prompt| strings.message(session.registry(), &prompt.message, app.units())),
        });
    let snapshot = active.and_then(|handle| app.sim().snapshot(handle));
    ProjectState {
        projects,
        objects,
        selection,
        tool,
        dialog: app.dialog_title(),
        simulation: SimulationState {
            running: active.is_some_and(|handle| app.sim().is_running(handle)),
            settled: snapshot.as_ref().is_some_and(|snapshot| snapshot.settled),
            time_s: snapshot.map_or(0.0, |snapshot| snapshot.time_s),
        },
        status: app.status_message().unwrap_or_default().to_owned(),
    }
}

/// Makes the project `project` the active one, or the active one stays when none is named, and
/// replaces its selection with `objects` when they are given. Refused, with nothing changed, when
/// an id names no object of that project.
pub(super) fn select(
    app: &mut ShellApp,
    project: Option<u64>,
    objects: Option<Vec<ObjectId>>,
) -> Result<(), ControlError> {
    let handle = match project {
        Some(number) => app
            .session()
            .documents()
            .map(|(handle, _)| handle)
            .find(|handle| handle.raw() == number)
            .ok_or_else(|| {
                let number = number.to_string();
                let text = app
                    .strings()
                    .format(Text::ControlNoProject, &[("number", number.as_str())]);
                ControlError::Refused(text)
            })?,
        None => app
            .session()
            .active()
            .ok_or_else(|| open_project_missing(app))?,
    };
    if let Some(ids) = &objects {
        let missing: Vec<String> = app
            .session()
            .document(handle)
            .map(|open| {
                let document = open.editor().document();
                ids.iter()
                    .filter(|id| document.object(**id).is_none())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if !missing.is_empty() {
            let list = missing.join(", ");
            let text = app
                .strings()
                .format(Text::ControlNoObjects, &[("ids", list.as_str())]);
            return Err(ControlError::Refused(text));
        }
    }
    let session = app.session_mut();
    session.set_active(handle);
    if let Some(ids) = objects {
        session.set_selection(handle, Selection::from_ids(ids));
    }
    Ok(())
}

/// The refusal that says no project is open.
fn open_project_missing(app: &ShellApp) -> ControlError {
    ControlError::Refused(app.strings().text(Text::ControlNoOpenProject).to_owned())
}
