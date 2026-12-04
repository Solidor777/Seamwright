// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the shared delete command: rules run in registration order inside one edit, a kind
//! without a rule is refused, and the prompt joins the fields of the rule prompts.

use std::sync::{Arc, Mutex};

use seamwright_doc::{
    KindId, KindSchema, Message, ObjectId, ParamName, ParamSchema, ParamValues, Value,
};

use super::*;
use crate::builtin::DocumentMod;
use crate::fixtures::msg;
use crate::{Mod, Registry};

/// The names of the rules that ran, in order.
type Log = Arc<Mutex<Vec<&'static str>>>;

/// A mod with the kinds `t.a`, `t.b` and `t.c`; the rules of `t.a` and `t.b` record their call in
/// the log, and the rule of `t.a` asks for the field `curves`.
struct TestMod {
    /// Where each rule records that it ran.
    log: Log,
}

/// The kind with the id `id`.
fn kind(id: &str) -> KindId {
    KindId::parse(id).unwrap()
}

/// A rule named `name` for the kind `id` that removes its objects and records `name`.
fn recording(log: &Log, name: &'static str, id: &str) -> DeleteRule {
    let log = Arc::clone(log);
    DeleteRule::new(vec![kind(id)], move |tx, objects, _params| {
        log.lock().unwrap().push(name);
        for &object in objects {
            tx.remove(object)?;
        }
        Ok(())
    })
}

/// The prompt of the rule of `t.a`: the field `curves` with both choices.
fn curves_prompt(_session: &Session, _objects: &[ObjectId]) -> Option<PromptLayout> {
    let field = PromptField::new("curves").with_choices(&["change", "keep_shape"]);
    Some(PromptLayout::new(vec![field]))
}

/// The prompt of the rule of `t.b`: no field.
fn no_prompt(_session: &Session, _objects: &[ObjectId]) -> Option<PromptLayout> {
    None
}

impl Mod for TestMod {
    fn namespace(&self) -> &str {
        "t"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        for id in ["t.a", "t.b", "t.c"] {
            registrar.kind(KindSchema {
                id: kind(id),
                label: id.to_owned(),
                params: ParamSchema::empty(),
            })?;
        }
        let a = recording(&self.log, "a", "t.a").with_prompt(curves_prompt);
        registrar.delete_rule(a)?;
        let b = recording(&self.log, "b", "t.b").with_prompt(no_prompt);
        registrar.delete_rule(b)
    }
}

/// A session with the document mod and the test mod and one empty document, and the rule log.
fn session() -> (Session, Log) {
    let log = Log::default();
    let test_mod = TestMod {
        log: Arc::clone(&log),
    };
    let registry = Registry::from_mods([&DocumentMod as &dyn Mod, &test_mod]).unwrap();
    let mut session = Session::new(Arc::new(registry));
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    (session, log)
}

/// Adds one object of the kind `id` to the active document.
fn add(session: &mut Session, id: &str) -> ObjectId {
    let editor = session.active_document_mut().unwrap().editor_mut();
    let kind = kind(id);
    editor
        .edit(&msg("t.add"), None, |tx| {
            tx.insert(&kind, ParamValues::new())
        })
        .unwrap()
}

/// Selects `ids` in the active document.
fn select(session: &mut Session, ids: &[ObjectId]) {
    let handle = session.active().unwrap();
    session.set_selection(handle, Selection::from_ids(ids.iter().copied()));
}

/// Whether the active document has the object `id`.
fn has(session: &Session, id: ObjectId) -> bool {
    let document = session.active_document().unwrap().editor().document();
    document.object(id).is_some()
}

/// The number of undo steps of the active document.
fn undo_len(session: &Session) -> usize {
    let history = session.active_document().unwrap().editor().history();
    history.undo_len()
}

/// Runs the delete command with no parameters.
fn delete(session: &mut Session) -> Result<(), CommandError> {
    let id = CommandId::parse(CMD_DELETE).unwrap();
    session.run(&id, &ParamValues::new(), None)
}

/// The prompt layout the delete command asks for in the current selection.
fn prompt(session: &Session) -> Option<PromptLayout> {
    let id = CommandId::parse(CMD_DELETE).unwrap();
    let decide = session.registry().command(&id).unwrap().prompt.unwrap();
    decide(session)
}

/// Each rule runs on its objects in registration order, and one undo brings everything back.
#[test]
fn delete_runs_each_rule_on_its_objects_in_one_undo_step() {
    let (mut s, log) = session();
    let a = add(&mut s, "t.a");
    let b = add(&mut s, "t.b");
    select(&mut s, &[b, a]);
    let before = undo_len(&s);
    delete(&mut s).unwrap();
    assert!(!has(&s, a) && !has(&s, b));
    assert_eq!(*log.lock().unwrap(), ["a", "b"]);
    assert!(s.active_document().unwrap().selection().ids().is_empty());
    assert_eq!(undo_len(&s), before + 1);
    s.active_document_mut()
        .unwrap()
        .editor_mut()
        .undo()
        .unwrap();
    assert!(has(&s, a) && has(&s, b));
}

/// An object whose kind has no rule refuses the whole run before any rule runs.
#[test]
fn an_object_without_a_rule_is_refused_and_nothing_changes() {
    let (mut s, log) = session();
    let a = add(&mut s, "t.a");
    let c = add(&mut s, "t.c");
    select(&mut s, &[a, c]);
    let before = undo_len(&s);
    let error = delete(&mut s).unwrap_err();
    let no_rule = Message::parse("seamwright.delete_no_rule")
        .unwrap()
        .with_arg(ParamName::new("kind").unwrap(), Value::Text("t.c".into()));
    assert_eq!(error, CommandError::Failed(no_rule));
    assert!(has(&s, a) && has(&s, c));
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(undo_len(&s), before);
}

/// The prompt holds the fields of each rule prompt of the selection, and none when no rule has one.
#[test]
fn the_delete_prompt_joins_the_fields_of_each_rule_prompt() {
    let (mut s, _log) = session();
    let a = add(&mut s, "t.a");
    let b = add(&mut s, "t.b");
    select(&mut s, &[a, b]);
    let field = PromptField::new("curves").with_choices(&["change", "keep_shape"]);
    assert_eq!(prompt(&s), Some(PromptLayout::new(vec![field])));
    select(&mut s, &[b]);
    assert_eq!(prompt(&s), None);
}
