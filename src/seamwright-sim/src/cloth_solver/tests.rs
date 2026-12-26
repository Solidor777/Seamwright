// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the registry of cloth solvers: registration and the pick of a solver for a run.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use seamwright_cmd::RegistryError;
use seamwright_doc::{Message, QualifiedName};

use super::{
    ClothSolver, ClothSolverDef, ClothSolverRegistry, MachineTest, SOLVER_GRAPHICS_CARD,
    SOLVER_PROCESSOR, SolverChoice,
};
use crate::linear::card::MSG_NO_CARD;
use crate::sim_mod::qn;
use crate::{SimMode, Solver};

/// The id of the solver the tests add.
const ADDED: &str = "geo.added";

/// The preference of a solver that Automatic takes from 1000 vertices in Fitting only.
fn from_1000_in_fitting(mode: SimMode) -> Option<usize> {
    (mode == SimMode::Fitting).then_some(1000)
}

/// A definition of the solver `id` that starts the shared [`Solver`] and whose machine test gives
/// `test`, with the count of the calls of that test.
fn entry(
    id: &str,
    test: MachineTest,
    prefer_from: fn(SimMode) -> Option<usize>,
) -> (ClothSolverDef, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let def = ClothSolverDef {
        id: QualifiedName::parse(id).unwrap(),
        label: id.to_owned(),
        test: Arc::new(move || {
            counted.fetch_add(1, Ordering::Relaxed);
            test.clone()
        }),
        prefer_from,
        start: Arc::new(|scene, settings| {
            Box::new(Solver::with_settings(scene, settings)) as Box<dyn ClothSolver>
        }),
    };
    (def, calls)
}

/// The built-in registry with `def` added.
fn registry_with(def: ClothSolverDef) -> ClothSolverRegistry {
    let mut registry = ClothSolverRegistry::builtin();
    registry.register(def).unwrap();
    registry
}

/// The id Automatic picks from `registry` for `vertices` vertices in `mode`.
fn automatic(registry: &ClothSolverRegistry, mode: SimMode, vertices: usize) -> String {
    let picked = registry.pick(&SolverChoice::Automatic, mode, vertices);
    picked.def.id.to_string()
}

#[test]
fn the_built_in_solvers_are_the_processor_and_the_graphics_card() {
    let registry = ClothSolverRegistry::builtin();
    let ids: Vec<String> = registry.solvers().map(|def| def.id.to_string()).collect();
    assert_eq!(ids, [SOLVER_PROCESSOR, SOLVER_GRAPHICS_CARD]);
}

#[test]
fn the_card_is_preferred_from_its_measured_size() {
    let registry = ClothSolverRegistry::builtin();
    let card = registry
        .solvers()
        .find(|def| def.id.to_string() == SOLVER_GRAPHICS_CARD)
        .unwrap();
    assert_eq!((card.prefer_from)(SimMode::Normal), Some(2500));
    assert_eq!((card.prefer_from)(SimMode::Fitting), Some(2000));
    assert_eq!((card.prefer_from)(SimMode::Animation), Some(2500));
}

#[test]
fn automatic_picks_by_size_mode_and_machine() {
    let (def, _) = entry(ADDED, MachineTest::Suited, from_1000_in_fitting);
    let suited = registry_with(def);
    assert_eq!(automatic(&suited, SimMode::Fitting, 1000), ADDED);
    assert_eq!(automatic(&suited, SimMode::Fitting, 999), SOLVER_PROCESSOR);
    assert_eq!(automatic(&suited, SimMode::Normal, 1000), SOLVER_PROCESSOR);
    let (def, _) = entry(ADDED, MachineTest::Usable, from_1000_in_fitting);
    let usable = registry_with(def);
    assert_eq!(automatic(&usable, SimMode::Fitting, 1000), SOLVER_PROCESSOR);
}

#[test]
fn a_small_scene_never_asks_the_machine() {
    let (def, calls) = entry(ADDED, MachineTest::Suited, from_1000_in_fitting);
    let registry = registry_with(def);
    automatic(&registry, SimMode::Fitting, 999);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    automatic(&registry, SimMode::Fitting, 1000);
    automatic(&registry, SimMode::Fitting, 1000);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn a_chosen_solver_the_machine_cannot_run_gives_the_processor_and_the_reason() {
    let reason = Message::parse("geo.no_adapter").unwrap();
    let test = MachineTest::Unusable(reason.clone());
    let (def, _) = entry(ADDED, test, from_1000_in_fitting);
    let choice = SolverChoice::Solver(def.id.clone());
    let picked = registry_with(def).pick(&choice, SimMode::Fitting, 1000);
    assert_eq!(picked.def.id.to_string(), SOLVER_PROCESSOR);
    assert_eq!(picked.fallback, Some(reason));
}

#[test]
fn the_card_with_no_adapter_offered_gives_the_processor_and_the_reason() {
    let choice = SolverChoice::Solver(QualifiedName::parse(SOLVER_GRAPHICS_CARD).unwrap());
    let picked = ClothSolverRegistry::builtin().pick(&choice, SimMode::Fitting, 1000);
    assert_eq!(picked.def.id.to_string(), SOLVER_PROCESSOR);
    let reason = picked.fallback.expect("the reason is given");
    assert_eq!(*reason.key(), qn(MSG_NO_CARD));
}

#[test]
fn an_id_registered_twice_is_refused() {
    let (first, _) = entry(ADDED, MachineTest::Suited, from_1000_in_fitting);
    let (second, _) = entry(ADDED, MachineTest::Suited, from_1000_in_fitting);
    let mut registry = registry_with(first);
    let again = registry.register(second);
    assert!(matches!(
        again,
        Err(RegistryError::Duplicate {
            what: "cloth solver",
            ..
        })
    ));
}
