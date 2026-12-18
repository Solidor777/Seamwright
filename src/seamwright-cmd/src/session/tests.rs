// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the session: running commands, undo steps, refusals and document tracking.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use seamwright_doc::view::{CameraPose, DisplayMode, Projection, ViewCamera, ViewState};
use seamwright_doc::{KindId, ObjectId, QualifiedName, SchemaError, Value};

use super::*;
use crate::builtin::DocumentMod;
use crate::fixtures::{ClashMod, GeoMod, cmd, geo_session, msg, pn};
use crate::{
    AfterEditFn, CheckKind, CommandDef, KeyChord, Mod, PanelItem, PendingEditFn, PointerInput,
    Registrar, RegistryError, ToolId,
};

/// A session over the document commands and `GeoMod`, with one new, active document.
fn doc_session() -> Session {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod]).unwrap();
    let mut session = Session::new(Arc::new(registry));
    session.add_document(session.new_editor(), None, Vec::new());
    session
}

/// The id of the first object of the active document.
fn first_object(session: &Session) -> ObjectId {
    let document = session.active_document().unwrap().editor().document();
    document.objects().next().unwrap().id()
}

/// Setting a selection drops ids the document has no object for, and records no undo step.
#[test]
fn set_selection_keeps_only_objects_of_that_document() {
    let mut s = doc_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let note = first_object(&s);
    let doc = s.active().unwrap();
    assert!(s.set_selection(
        doc,
        Selection::from_ids([ObjectId::from_raw(9_999).unwrap(), note])
    ));
    assert_eq!(s.active_document().unwrap().selection().ids(), &[note]);
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        1
    );
}

/// A handle no open document has is refused.
#[test]
fn set_selection_on_an_unknown_document_is_refused() {
    let mut s = doc_session();
    let mut other = doc_session();
    let unknown = other.add_document(other.new_editor(), None, Vec::new());
    assert!(!s.set_selection(unknown, Selection::new()));
}

/// An object that a run removes leaves the selection.
#[test]
fn undo_that_removes_a_selected_object_drops_it_from_the_selection() {
    let mut s = doc_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let doc = s.active().unwrap();
    s.set_selection(doc, Selection::from_ids([first_object(&s)]));
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None)
        .unwrap();
    assert!(s.active_document().unwrap().selection().is_empty());
}

/// A later document has a larger handle number.
#[test]
fn document_handles_have_increasing_numbers() {
    let mut s = doc_session();
    let first = s.active().unwrap();
    let second = s.add_document(s.new_editor(), None, Vec::new());
    assert!(second.raw() > first.raw());
}

/// A command's status carries its label, a chord the keymap binds to it, and whether it can run.
#[test]
fn command_statuses_list_label_shortcut_and_enabled_state() {
    let mut s = geo_session();
    let statuses = s.command_statuses();
    let add = statuses
        .iter()
        .find(|c| c.id == cmd("geo.add_note"))
        .unwrap();
    assert_eq!(
        (add.label.as_str(), add.shortcut, add.enabled),
        (
            "Add note",
            Some(KeyChord::parse("Mod+Shift+N").unwrap()),
            true
        )
    );
    let never = statuses.iter().find(|c| c.id == cmd("geo.never")).unwrap();
    assert!(!never.enabled);
    let ids: Vec<_> = statuses.iter().map(|c| c.id.clone()).collect();
    let registered: Vec<_> = s.registry().commands().map(|c| c.id.clone()).collect();
    assert_eq!(ids, registered);
    s.keymap_mut().unbind(
        &KeyChord::parse("Mod+Shift+N").unwrap(),
        &Action::Command(cmd("geo.add_note")),
    );
    let shortcut_of_add = |s: &Session| {
        let statuses = s.command_statuses();
        let add = statuses.iter().find(|c| c.id == cmd("geo.add_note"));
        add.unwrap().shortcut
    };
    assert_eq!(shortcut_of_add(&s), None);
    let other = KeyChord::parse("Alt+N").unwrap();
    s.keymap_mut()
        .bind(other, Action::Command(cmd("geo.add_note")));
    assert_eq!(shortcut_of_add(&s), Some(other));
}

/// A session keeps the conflicts found when its keymap was built.
#[test]
fn session_reports_keymap_conflicts() {
    let s = Session::new(Arc::new(
        Registry::from_mods([&GeoMod as &dyn Mod, &ClashMod]).unwrap(),
    ));
    assert_eq!(s.keymap_conflicts().len(), 1);
}

/// A panel's content is built from the session's active document.
#[test]
fn panel_content_is_built_from_the_session() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let document = s.active_document().unwrap().editor().document();
    let note = document.objects().next().unwrap().id();
    let content = s
        .panel_content(&PanelId::parse("geo.notes").unwrap())
        .unwrap();
    assert_eq!(
        content.items,
        vec![
            PanelItem::Heading(msg("geo.notes_heading")),
            PanelItem::Properties { object: note }
        ]
    );
    assert!(
        s.panel_content(&PanelId::parse("geo.none").unwrap())
            .is_none()
    );
}

/// One run is one undo step, labelled by the command, and undo restores the document.
#[test]
fn run_records_one_labelled_step_that_undo_reverts() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().len(), 1);
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.add_note")));
    s.active_document_mut()
        .unwrap()
        .editor_mut()
        .undo()
        .unwrap();
    assert_eq!(
        s.active_document().unwrap().editor().document().content(),
        original.content()
    );
}

/// Two edits made by one run undo together.
#[test]
fn two_edits_in_one_run_are_one_undo_step() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.run(&cmd("geo.add_two_notes"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        1
    );
    assert_eq!(s.active_document().unwrap().editor().document().len(), 2);
    s.active_document_mut()
        .unwrap()
        .editor_mut()
        .undo()
        .unwrap();
    assert_eq!(
        s.active_document().unwrap().editor().document().content(),
        original.content()
    );
}

/// A command that fails inside its edit changes neither the document nor the history.
#[test]
fn failed_command_leaves_the_document_unchanged() {
    let mut s = geo_session();
    assert_eq!(
        s.run(&cmd("geo.fail_after_insert"), &ParamValues::new(), None),
        Err(CommandError::Failed(msg("geo.refused")))
    );
    assert!(s.active_document().unwrap().editor().document().is_empty());
    assert_eq!(
        s.active_document().unwrap().editor().history().undo_len(),
        0
    );
}

/// A disabled command, an unknown id and parameters outside the schema each give their error.
#[test]
fn disabled_unknown_and_badly_parameterised_commands_are_refused() {
    let mut s = geo_session();
    assert_eq!(
        s.run(&cmd("geo.never"), &ParamValues::new(), None),
        Err(CommandError::Disabled(cmd("geo.never")))
    );
    assert!(!s.is_enabled(&cmd("geo.never")));
    assert_eq!(
        s.run(&cmd("geo.nothing"), &ParamValues::new(), None),
        Err(CommandError::UnknownCommand(cmd("geo.nothing")))
    );
    assert!(!s.is_enabled(&cmd("geo.nothing")));
    assert!(s.is_enabled(&cmd("geo.add_note")));
    let extra = ParamValues::from([(pn("colour"), Value::Text("red".into()))]);
    assert!(matches!(
        s.run(&cmd("geo.add_note"), &extra, None),
        Err(CommandError::Params(SchemaError::UnknownParam { .. }))
    ));
    assert!(matches!(
        s.run(&cmd("geo.set_text"), &ParamValues::new(), None),
        Err(CommandError::Params(SchemaError::MissingParam { .. }))
    ));
}

/// Runs given the same gesture form one undo step.
#[test]
fn runs_sharing_a_gesture_coalesce_and_undo_reverts_them_together() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let editor = s.active_document().unwrap().editor();
    let note = editor.document().objects().next().unwrap().id();
    let before = editor.document().clone();
    let g = GestureId::fresh();
    for text in ["a", "ab", "abc"] {
        let params = ParamValues::from([
            (pn("note"), Value::Ref(Some(note))),
            (pn("text"), Value::Text(text.into())),
        ]);
        s.run(&cmd("geo.set_text"), &params, Some(g)).unwrap();
    }
    let editor = s.active_document().unwrap().editor();
    assert_eq!(
        editor.document().object(note).unwrap().value(&pn("text")),
        Some(&Value::Text("abc".into()))
    );
    assert_eq!(editor.history().undo_len(), 2);
    s.active_document_mut()
        .unwrap()
        .editor_mut()
        .undo()
        .unwrap();
    assert_eq!(
        s.active_document().unwrap().editor().document().content(),
        before.content()
    );
}

/// Handles grow, the newest document is active, and documents list in handle order.
#[test]
fn documents_are_tracked_and_the_newest_is_active() {
    let mut s = Session::new(Arc::new(
        Registry::from_mods([&GeoMod as &dyn Mod]).unwrap(),
    ));
    assert_eq!(
        s.run(&cmd("geo.add_note"), &ParamValues::new(), None),
        Err(CommandError::NoActiveDocument)
    );
    let first = s.add_document(s.new_editor(), None, Vec::new());
    let second = s.add_document(s.new_editor(), None, Vec::new());
    assert!(second > first);
    assert_eq!(s.active(), Some(second));
    assert!(s.set_active(first));
    assert_eq!(s.active(), Some(first));
    assert_eq!(
        s.documents().map(|(h, _)| h).collect::<Vec<_>>(),
        vec![first, second]
    );
}

/// The positions of the markers of the active document, in object order.
fn marker_positions(session: &Session) -> Vec<glam::DVec2> {
    let kind = seamwright_doc::KindId::parse("geo.marker").unwrap();
    let document = session.active_document().unwrap().editor().document();
    document
        .objects_of_kind(&kind)
        .filter_map(|marker| match marker.value(&pn("at")) {
            Some(Value::Point(at)) => Some(*at),
            _ => None,
        })
        .collect()
}

/// A pointer click and a back request reach the tool, and the tool's state follows them.
#[test]
fn pointer_and_back_inputs_reach_the_tool() {
    let mut s = geo_session();
    s.start_tool(&ToolId::parse("geo.trace").unwrap(), &ParamValues::new())
        .unwrap();
    s.tool_input(ToolInput::Pointer(PointerInput::click(
        glam::dvec2(1.0, 2.0),
        0.5,
    )))
    .unwrap();
    s.tool_input(ToolInput::Pointer(PointerInput::click(
        glam::dvec2(3.0, 4.0),
        0.5,
    )))
    .unwrap();
    s.tool_input(ToolInput::Back).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm).unwrap(),
        ToolProgress::Finished
    );
    assert_eq!(marker_positions(&s), vec![glam::dvec2(1.0, 2.0)]);
}

/// A tool whose prompt takes no pointer or back input refuses both and keeps its state.
#[test]
fn pointer_and_back_are_refused_when_the_prompt_does_not_take_them() {
    let mut s = geo_session();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new())
        .unwrap();
    let click = ToolInput::Pointer(PointerInput::click(glam::DVec2::ZERO, 0.5));
    assert_eq!(s.tool_input(click), Err(ToolError::UnexpectedInput));
    assert_eq!(
        s.tool_input(ToolInput::Back),
        Err(ToolError::UnexpectedInput)
    );
    assert!(s.active_tool().is_some());
}

/// A command can set the selection, and the selection is not an undo step of its own.
#[test]
fn a_command_can_set_the_selection() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_marker_and_select"), &ParamValues::new(), None)
        .unwrap();
    let doc = s.active_document().unwrap();
    assert_eq!(doc.selection().ids(), &[first_object(&s)]);
    assert_eq!(doc.editor().history().undo_len(), 1);
}

/// A selection set by a command that then fails is ignored, even though the command's inserted
/// object stays in the document.
#[test]
fn a_failed_command_leaves_the_selection_alone() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_marker_and_select"), &ParamValues::new(), None)
        .unwrap();
    let before = s.active_document().unwrap().selection().clone();
    assert!(
        s.run(
            &cmd("geo.add_marker_select_and_fail"),
            &ParamValues::new(),
            None
        )
        .is_err()
    );
    let document = s.active_document().unwrap();
    assert_eq!(document.editor().document().len(), 2);
    assert_eq!(document.selection(), &before);
}

/// Each successful set counts once, and a direct set counts like a command's.
#[test]
fn the_clipboard_serial_counts_sets() {
    let mut s = geo_session();
    assert_eq!(s.clipboard_serial(), 0);
    assert!(s.clipboard().is_none());
    s.run(&cmd("geo.add_marker_and_copy"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(s.clipboard_serial(), 1);
    let fragment = s.clipboard().unwrap().clone();
    assert_eq!(fragment.objects().len(), 1);
    s.set_clipboard(fragment);
    assert_eq!(s.clipboard_serial(), 2);
}

/// A run that sets the clipboard and then fails leaves the clipboard and its serial alone, even
/// though the command's inserted object stays in the document.
#[test]
fn a_failed_run_does_not_set_the_clipboard() {
    let mut s = geo_session();
    assert!(
        s.run(
            &cmd("geo.copy_a_marker_and_fail"),
            &ParamValues::new(),
            None
        )
        .is_err()
    );
    assert!(s.clipboard().is_none());
    assert_eq!(s.clipboard_serial(), 0);
    s.run(&cmd("geo.add_marker_and_copy"), &ParamValues::new(), None)
        .unwrap();
    let kept = s.clipboard().unwrap().clone();
    assert!(
        s.run(
            &cmd("geo.copy_a_marker_and_fail"),
            &ParamValues::new(),
            None
        )
        .is_err()
    );
    assert_eq!(s.clipboard(), Some(&kept));
    assert_eq!(s.clipboard_serial(), 1);
}

/// Cancelling a drag restores the content, leaves no redo step, and a second cancel does nothing.
#[test]
fn cancel_gesture_restores_and_leaves_no_redo() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_marker"), &ParamValues::new(), None)
        .unwrap();
    let before = s.active_document().unwrap().editor().document().clone();
    let g = GestureId::fresh();
    for x in 1..=50 {
        let params = ParamValues::from([(pn("x"), Value::mm(f64::from(x)))]);
        s.run(&cmd("geo.move_marker"), &params, Some(g)).unwrap();
    }
    assert!(s.cancel_gesture(g));
    let ed = s.active_document().unwrap().editor();
    assert_eq!(ed.document().content(), before.content());
    assert_eq!(ed.history().redo_len(), 0);
    assert!(!s.cancel_gesture(g));
}

/// Cancelling a gesture that created an object drops that object from the selection.
#[test]
fn cancel_gesture_drops_removed_objects_from_the_selection() {
    let mut s = geo_session();
    let g = GestureId::fresh();
    s.run(
        &cmd("geo.add_marker_and_select"),
        &ParamValues::new(),
        Some(g),
    )
    .unwrap();
    assert!(s.cancel_gesture(g));
    assert!(s.active_document().unwrap().selection().is_empty());
}

/// A mod whose commands carry checks and disabled reasons; the toggle reads `flag`.
struct MarkMod(Arc<AtomicBool>);

impl Mod for MarkMod {
    fn namespace(&self) -> &str {
        "mark"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let flag = Arc::clone(&self.0);
        registrar.command(
            CommandDef::new(cmd("mark.toggle"), "Toggle", |_, _| Ok(()))
                .with_checked(CheckKind::Toggle, move |_| flag.load(Ordering::SeqCst)),
        )?;
        registrar.command(
            CommandDef::new(cmd("mark.choice"), "Choice", |_, _| Ok(()))
                .with_checked(CheckKind::Choice, |_| true),
        )?;
        registrar.command(CommandDef::new(cmd("mark.plain"), "Plain", |_, _| Ok(())))?;
        registrar.command(
            CommandDef::new(cmd("mark.guarded"), "Guarded", |_, _| Ok(())).with_enabled_because(
                |s| s.active().is_some(),
                QualifiedName::parse("mark.needs_document").unwrap(),
            ),
        )?;
        registrar
            .command(CommandDef::new(cmd("mark.off"), "Off", |_, _| Ok(())).with_enabled(|_| false))
    }
}

/// A session over `MarkMod`, with one new, active document when `with_document` is set.
fn mark_session(flag: &Arc<AtomicBool>, with_document: bool) -> Session {
    let registry = Registry::from_mods([&MarkMod(Arc::clone(flag)) as &dyn Mod]).unwrap();
    let mut session = Session::new(Arc::new(registry));
    if with_document {
        session.add_document(session.new_editor(), None, Vec::new());
    }
    session
}

/// The check state follows the check function on each query.
#[test]
fn check_state_follows_the_check_function() {
    let flag = Arc::new(AtomicBool::new(false));
    let s = mark_session(&flag, false);
    assert_eq!(
        s.check_state(&cmd("mark.toggle")),
        Some((CheckKind::Toggle, false))
    );
    flag.store(true, Ordering::SeqCst);
    assert_eq!(
        s.check_state(&cmd("mark.toggle")),
        Some((CheckKind::Toggle, true))
    );
    assert_eq!(
        s.check_state(&cmd("mark.choice")),
        Some((CheckKind::Choice, true))
    );
}

/// A command with no check, and an unknown command, have no check state.
#[test]
fn check_state_is_none_without_a_check_or_a_command() {
    let s = mark_session(&Arc::new(AtomicBool::new(false)), false);
    assert_eq!(s.check_state(&cmd("mark.plain")), None);
    assert_eq!(s.check_state(&cmd("mark.missing")), None);
}

/// The reason is given only while the command is disabled.
#[test]
fn disabled_reason_is_given_only_while_the_command_is_disabled() {
    let flag = Arc::new(AtomicBool::new(false));
    let s = mark_session(&flag, false);
    assert!(!s.is_enabled(&cmd("mark.guarded")));
    let key = s
        .disabled_reason(&cmd("mark.guarded"))
        .map(|m| m.key().to_string());
    assert_eq!(key.as_deref(), Some("mark.needs_document"));
    let s = mark_session(&flag, true);
    assert!(s.is_enabled(&cmd("mark.guarded")));
    assert_eq!(s.disabled_reason(&cmd("mark.guarded")), None);
}

/// A disabled command with no declared reason, or an unknown command, gives none.
#[test]
fn a_disabled_command_without_a_reason_gives_none() {
    let s = mark_session(&Arc::new(AtomicBool::new(false)), false);
    assert!(!s.is_enabled(&cmd("mark.off")));
    assert_eq!(s.disabled_reason(&cmd("mark.off")), None);
    assert_eq!(s.disabled_reason(&cmd("mark.missing")), None);
}

/// A state whose active camera is `camera`, an orthographic one, with the display mode `display`.
fn state_with(camera: ViewCamera, display: DisplayMode) -> ViewState {
    let mut state = ViewState::new();
    if camera.is_side() {
        let pose = CameraPose {
            projection: Projection::Orthographic { height: 2000.0 },
            ..CameraPose::free_default()
        };
        state.set_active(camera, pose);
    }
    state.set_display(display);
    state
}

/// A camera change is not an edit: the document stays unmodified and the history stays empty.
#[test]
fn a_camera_change_leaves_the_document_unmodified_and_the_history_empty() {
    let mut s = doc_session();
    let handle = s.active().unwrap();
    let state = state_with(ViewCamera::Free, DisplayMode::Shaded);
    assert!(s.set_view_state(handle, state.clone()));
    let open = s.active_document().unwrap();
    assert_eq!(open.view_state(), &state);
    assert!(!open.editor().is_modified());
    assert_eq!(open.editor().history().undo_len(), 0);
}

/// Each open document holds its own view state, whichever is active.
#[test]
fn each_open_document_keeps_its_own_view_state() {
    let mut s = doc_session();
    let first = s.active().unwrap();
    let second = s.add_document(s.new_editor(), None, Vec::new());
    let wireframe = state_with(ViewCamera::Free, DisplayMode::Wireframe);
    let top = state_with(ViewCamera::Top, DisplayMode::Lit);
    assert!(s.set_view_state(first, wireframe.clone()));
    assert!(s.set_view_state(second, top.clone()));
    for active in [first, second, first] {
        s.set_active(active);
        assert_eq!(s.document(first).unwrap().view_state(), &wireframe);
        assert_eq!(s.document(second).unwrap().view_state(), &top);
    }
}

/// A handle no open document has is refused.
#[test]
fn set_view_state_on_an_unknown_handle_returns_false() {
    let mut s = doc_session();
    let handle = s.active().unwrap();
    s.run(&cmd("seamwright.close"), &ParamValues::new(), None)
        .unwrap();
    assert!(!s.set_view_state(handle, ViewState::new()));
}

/// A mod whose commands set the applied view to the first object, with and without failing.
struct AppliedProbe;

impl Mod for AppliedProbe {
    fn namespace(&self) -> &str {
        "probe"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let first = |context: &mut CommandContext<'_>| {
            let open = context.session().active_document().unwrap();
            open.editor()
                .document()
                .objects()
                .next()
                .map(|object| object.id())
        };
        registrar.command(CommandDef::new(
            cmd("probe.apply_first"),
            "Apply first",
            move |context, _params| {
                let id = first(context);
                context.set_applied_view(id);
                Ok(())
            },
        ))?;
        registrar.command(CommandDef::new(
            cmd("probe.apply_and_fail"),
            "Apply and fail",
            move |context, _params| {
                context.set_applied_view(None);
                Err(CommandError::NoActiveDocument)
            },
        ))
    }
}

/// The applied view is set by a successful run, kept by a failed one and cleared with its object.
#[test]
fn the_applied_view_follows_the_run_and_its_object() {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod, &AppliedProbe]).unwrap();
    let mut s = Session::new(Arc::new(registry));
    s.add_document(s.new_editor(), None, Vec::new());
    let none = ParamValues::new();
    assert_eq!(s.active_document().unwrap().applied_view(), None);
    s.run(&cmd("geo.add_note"), &none, None).unwrap();
    let note = first_object(&s);
    s.run(&cmd("probe.apply_first"), &none, None).unwrap();
    assert_eq!(s.active_document().unwrap().applied_view(), Some(note));
    assert!(s.run(&cmd("probe.apply_and_fail"), &none, None).is_err());
    assert_eq!(s.active_document().unwrap().applied_view(), Some(note));
    s.run(&cmd("seamwright.undo"), &none, None).unwrap();
    assert_eq!(s.active_document().unwrap().applied_view(), None);
}

/// A mod with a command that only reads, a command that asks for a pending edit, one that asks
/// for one and then fails, and the after-edit rules it is given.
struct ProbeMod {
    /// The mod's namespace.
    namespace: &'static str,
    /// The after-edit rules it registers, in order.
    rules: Vec<AfterEditFn>,
    /// The pending edit its hold commands ask for.
    pending: PendingEditFn,
}

impl ProbeMod {
    /// A mod in the namespace `namespace` that registers `rules`.
    fn new(namespace: &'static str, rules: Vec<AfterEditFn>) -> ProbeMod {
        ProbeMod {
            namespace,
            rules,
            pending: Arc::new(|_editor, _gesture| Ok(())),
        }
    }

    /// The command id `name` in this mod's namespace.
    fn command(&self, name: &str) -> CommandId {
        cmd(&format!("{}.{name}", self.namespace))
    }
}

impl Mod for ProbeMod {
    fn namespace(&self) -> &str {
        self.namespace
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        for rule in &self.rules {
            registrar.after_edit(Arc::clone(rule));
        }
        registrar.command(CommandDef::new(
            self.command("look"),
            "Look",
            |context, _params| {
                context.session().active();
                Ok(())
            },
        ))?;
        let pending = Arc::clone(&self.pending);
        registrar.command(CommandDef::new(
            self.command("hold"),
            "Hold",
            move |context, _params| {
                context.set_pending_edit(Some(Arc::clone(&pending)));
                Ok(())
            },
        ))?;
        let pending = Arc::clone(&self.pending);
        registrar.command(CommandDef::new(
            self.command("hold_then_fail"),
            "Hold then fail",
            move |context, _params| {
                context.set_pending_edit(Some(Arc::clone(&pending)));
                Err(CommandError::Failed(msg("geo.refused")))
            },
        ))
    }
}

/// A session over the document commands, `GeoMod` and `probe`, with one new, active document.
fn probe_session(probe: &ProbeMod) -> Session {
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod, probe]).unwrap();
    let mut session = Session::new(Arc::new(registry));
    session.add_document(session.new_editor(), None, Vec::new());
    session
}

/// A rule that inserts a note with the text `text`.
fn note_rule(text: &'static str) -> AfterEditFn {
    Arc::new(move |tx| {
        let values = ParamValues::from([(pn("text"), Value::Text(text.into()))]);
        tx.insert(&KindId::parse("geo.note").unwrap(), values)?;
        Ok(())
    })
}

/// A pending edit that inserts a note with the text `text` as its own undo step and counts its
/// calls.
fn note_pending(text: &'static str, calls: &Arc<AtomicUsize>) -> PendingEditFn {
    let calls = Arc::clone(calls);
    Arc::new(move |editor, _gesture| {
        calls.fetch_add(1, Ordering::SeqCst);
        let values = ParamValues::from([(pn("text"), Value::Text(text.into()))]);
        let kind = KindId::parse("geo.note").unwrap();
        editor.edit(&msg("geo.pending"), Some(GestureId::fresh()), |tx| {
            tx.insert(&kind, values)
        })?;
        Ok(())
    })
}

/// The texts of the notes of the active document, in object order.
fn note_texts(session: &Session) -> Vec<String> {
    let document = session.active_document().unwrap().editor().document();
    let text = |object: &seamwright_doc::Object| match object.value(&pn("text")) {
        Some(Value::Text(text)) => text.to_string(),
        other => panic!("a note has text, got {other:?}"),
    };
    document.objects().map(text).collect()
}

/// The number of undo steps of the active document.
fn undo_steps(session: &Session) -> usize {
    session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len()
}

/// A rule's changes are part of the edit that triggered it: one run is one undo step and one undo
/// reverts both.
#[test]
fn after_edit_rules_run_inside_the_edit_and_join_its_undo_step() {
    let probe = ProbeMod::new("probe", vec![note_rule("rule")]);
    let mut s = probe_session(&probe);
    let before = s.active_document().unwrap().editor().document().clone();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(note_texts(&s), ["note", "rule"]);
    assert_eq!(undo_steps(&s), 1);
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None)
        .unwrap();
    let after = s.active_document().unwrap().editor().document();
    assert_eq!(after.content(), before.content());
}

/// A rule that fails rolls the whole edit back and records nothing.
#[test]
fn an_after_edit_rule_error_rolls_the_whole_edit_back() {
    let refuse: AfterEditFn = Arc::new(|_tx| Err(CommandError::Failed(msg("geo.refused"))));
    let probe = ProbeMod::new("probe", vec![refuse]);
    let mut s = probe_session(&probe);
    let before = s.active_document().unwrap().editor().document().clone();
    let result = s.run(&cmd("geo.add_note"), &ParamValues::new(), None);
    assert_eq!(result, Err(CommandError::Failed(msg("geo.refused"))));
    let after = s.active_document().unwrap().editor().document();
    assert_eq!(after.content(), before.content());
    assert_eq!(undo_steps(&s), 0);
}

/// Rules run in the order their mods registered them.
#[test]
fn after_edit_rules_run_in_registration_order() {
    let first = ProbeMod::new("first", vec![note_rule("a")]);
    let second = ProbeMod::new("second", vec![note_rule("b")]);
    let registry =
        Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod, &first, &second]).unwrap();
    let mut s = Session::new(Arc::new(registry));
    s.add_document(s.new_editor(), None, Vec::new());
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(note_texts(&s), ["note", "a", "b"]);
}

/// A pending edit is written as its own undo step before the command's first edit.
#[test]
fn a_pending_edit_runs_before_the_first_edit_as_its_own_undo_step() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    let calls = Arc::new(AtomicUsize::new(0));
    let handle = s.active().unwrap();
    assert!(s.set_pending_edit(handle, Some(note_pending("pending", &calls))));
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(undo_steps(&s), 2);
    assert_eq!(note_texts(&s), ["pending", "note"]);
    s.set_pending_edit(handle, None);
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(note_texts(&s), ["pending"]);
}

/// The pending edit gets the gesture the run was given.
#[test]
fn a_pending_edit_receives_the_runs_gesture() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    let seen = Arc::new(Mutex::new(None));
    let recorder = Arc::clone(&seen);
    let handle = s.active().unwrap();
    s.set_pending_edit(
        handle,
        Some(Arc::new(move |_editor, gesture| {
            *recorder.lock().unwrap() = Some(gesture);
            Ok(())
        })),
    );
    let gesture = GestureId::fresh();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), Some(gesture))
        .unwrap();
    assert_eq!(*seen.lock().unwrap(), Some(gesture));
}

/// A command that edits twice writes the pending edit once, and it stays installed.
#[test]
fn a_pending_edit_runs_once_per_run() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    let calls = Arc::new(AtomicUsize::new(0));
    let handle = s.active().unwrap();
    s.set_pending_edit(handle, Some(note_pending("pending", &calls)));
    s.run(&cmd("geo.add_two_notes"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(s.active_document().unwrap().has_pending_edit());
}

/// A command that only reads leaves the pending edit unwritten.
#[test]
fn a_command_that_edits_nothing_does_not_write_the_pending_edit() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    let calls = Arc::new(AtomicUsize::new(0));
    let handle = s.active().unwrap();
    s.set_pending_edit(handle, Some(note_pending("pending", &calls)));
    s.run(&probe.command("look"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

/// Undo writes the pending edit first, so the undo reverts it and not the step before.
#[test]
fn undo_writes_the_pending_edit_first() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let before = s.active_document().unwrap().editor().document().clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let handle = s.active().unwrap();
    s.set_pending_edit(handle, Some(note_pending("pending", &calls)));
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None)
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let after = s.active_document().unwrap().editor().document();
    assert_eq!(after.content(), before.content());
}

/// Redo is off while a pending edit is set, with its own reason, and on again once it is cleared.
#[test]
fn redo_is_disabled_while_a_pending_edit_is_set() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    let redo = cmd("seamwright.redo");
    assert_eq!(
        s.disabled_reason(&redo).map(|m| m.key().to_string()),
        Some("seamwright.nothing_to_redo".to_owned())
    );
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    s.run(&cmd("seamwright.undo"), &ParamValues::new(), None)
        .unwrap();
    assert!(s.is_enabled(&redo));
    let handle = s.active().unwrap();
    s.set_pending_edit(handle, Some(Arc::new(|_editor, _gesture| Ok(()))));
    assert!(!s.is_enabled(&redo));
    assert_eq!(
        s.disabled_reason(&redo).map(|m| m.key().to_string()),
        Some("seamwright.redo_while_pending".to_owned())
    );
    s.set_pending_edit(handle, None);
    assert!(s.is_enabled(&redo));
}

/// A pending edit a command asks for is installed only when the run succeeds.
#[test]
fn set_pending_edit_from_a_command_applies_after_a_successful_run() {
    let probe = ProbeMod::new("probe", Vec::new());
    let mut s = probe_session(&probe);
    assert!(
        s.run(&probe.command("hold_then_fail"), &ParamValues::new(), None)
            .is_err()
    );
    assert!(!s.active_document().unwrap().has_pending_edit());
    s.run(&probe.command("hold"), &ParamValues::new(), None)
        .unwrap();
    assert!(s.active_document().unwrap().has_pending_edit());
}

/// A handle no open document has is refused.
#[test]
fn set_pending_edit_on_an_unknown_handle_returns_false() {
    let mut s = doc_session();
    let mut other = doc_session();
    let unknown = other.add_document(other.new_editor(), None, Vec::new());
    assert!(!s.set_pending_edit(unknown, None));
}
