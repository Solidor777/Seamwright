// SPDX-License-Identifier: GPL-3.0-only
//! Shared fixtures of the cloth and scene tests: a session over the built-in mods, the simulation
//! kinds and two commands that insert a stored cloth or pin.

use std::sync::Arc;

use seamwright_cmd::builtin::builtin_mods;
use seamwright_cmd::{CommandDef, CommandId, Mod, Registrar, Registry, RegistryError, Session};
use seamwright_doc::cloth::{KIND_CLOTH, KIND_PIN, NAMESPACE, SECTION_VERSION, kind_schemas};
use seamwright_doc::{Document, KindId, ObjectId, ParamName, ParamValues, Value};

/// Registers the simulation section and kinds, and one command per kind that inserts an object
/// with the given values, standing in for the simulation mod.
struct SimKinds;

impl Mod for SimKinds {
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, None)?;
        for kind in kind_schemas() {
            let command = format!(
                "{NAMESPACE}.insert_{}",
                kind.id.to_string().replace('.', "_")
            );
            let (id, params) = (kind.id.clone(), kind.params.clone());
            registrar.kind(kind)?;
            registrar.command(
                CommandDef::new(
                    CommandId::parse(&command).unwrap(),
                    "Insert",
                    move |context, values| {
                        let values = values.clone();
                        context.edit_active(|tx| Ok(tx.insert(&id, values)?))?;
                        Ok(())
                    },
                )
                .with_params(params),
            )?;
        }
        Ok(())
    }
}

/// A session over the built-in mods and the simulation kinds with one new document active.
pub(crate) fn session() -> Session {
    let mods = builtin_mods();
    let sim = SimKinds;
    let all = mods
        .iter()
        .map(|a_mod| a_mod.as_ref())
        .chain([&sim as &dyn Mod]);
    let mut session = Session::new(Arc::new(Registry::from_mods(all).unwrap()));
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// Runs the command `id` with `params`.
pub(crate) fn run(session: &mut Session, id: &str, params: &[(&str, Value)]) {
    let values: ParamValues = params
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect();
    session
        .run(&CommandId::parse(id).unwrap(), &values, None)
        .unwrap();
}

/// Adds a rectangle piece of `width` by `height` millimetres and returns its id.
pub(crate) fn add_rectangle(session: &mut Session, width: f64, height: f64) -> ObjectId {
    run(
        session,
        "pattern.create_rectangle",
        &[("width", Value::mm(width)), ("height", Value::mm(height))],
    );
    let kind = KindId::parse("pattern.piece").unwrap();
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// Inserts an object of the simulation kind `kind` with `values`.
pub(crate) fn insert_sim(session: &mut Session, kind: &str, values: &ParamValues) {
    let id = format!("{NAMESPACE}.insert_{}", kind.replace('.', "_"));
    debug_assert!(kind == KIND_CLOTH || kind == KIND_PIN);
    session
        .run(&CommandId::parse(&id).unwrap(), values, None)
        .unwrap();
}

/// The active document.
pub(crate) fn document(session: &Session) -> &Document {
    session.active_document().unwrap().editor().document()
}
