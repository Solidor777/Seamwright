// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of what the status bar says about the cloth solver: the solver in use while
//! Simulate is on, and a fallback with its reason, once.

use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{DVec3, dvec2};
use seamwright_doc::{Message, ParamName, ParamValues, QualifiedName, Value};
use seamwright_sim::{
    ClothSolver, ClothSolverDef, Grab, MachineTest, Solver, SolverChoice, SolverSettings,
    StepReport,
};

use super::drape::{click_simulate, snapshot, stop};
use crate::fixtures::{Shell, shell_rect};

/// The status text while the processor's solver steps the cloth.
const PROCESSOR_TEXT: &str = "Cloth solver: Processor";

/// The status text of the fallback of [`Failing`].
const FALLBACK_TEXT: &str = "test.card_failed The simulation goes on with: Processor.";

/// The longest a set-up wait for the worker lasts, in seconds of wall time.
const WAIT_BOUND_S: u64 = 60;

/// The processor's solver, which reports that it fell back from its third step on.
struct Failing {
    /// The solver that does the work.
    solver: Solver,
    /// The steps taken.
    steps: u64,
}

impl ClothSolver for Failing {
    fn step(&mut self) -> StepReport {
        self.steps += 1;
        self.solver.step()
    }

    fn positions_mm(&self) -> Vec<Vec<DVec3>> {
        self.solver.positions_mm()
    }

    fn is_settled(&self) -> bool {
        self.solver.is_settled()
    }

    fn time_s(&self) -> f64 {
        self.solver.time_s()
    }

    fn pin_sides(&self) -> Vec<f64> {
        self.solver.pin_sides()
    }

    fn set_grab(&mut self, grab: Option<Grab>) {
        self.solver.set_grab(grab);
    }

    fn set_settings(&mut self, settings: SolverSettings) {
        self.solver.set_settings(settings);
    }

    fn fallback(&self) -> Option<Message> {
        let key = QualifiedName::parse("test.card_failed").unwrap();
        (self.steps >= 3).then(|| Message::new(key))
    }
}

/// The id of [`Failing`].
fn failing_id() -> QualifiedName {
    QualifiedName::parse("test.failing").unwrap()
}

/// The entry that starts a [`Failing`] solver.
fn failing_solver() -> ClothSolverDef {
    ClothSolverDef {
        id: failing_id(),
        label: "Failing".to_owned(),
        test: Arc::new(|| MachineTest::Usable),
        prefer_from: |_| None,
        start: Arc::new(|scene, settings| {
            Box::new(Failing {
                solver: Solver::with_settings(scene, settings),
                steps: 0,
            })
        }),
    }
}

/// Puts a square piece with 100 mm sides in the document of `shell`, level and 2000 mm above the
/// ground so that it is still falling throughout the test, and shows the 3D view.
fn falling_piece(shell: &mut Shell) {
    shell.show_panel("view3d.main");
    let piece = shell_rect(shell, dvec2(0.0, 0.0), dvec2(100.0, 100.0));
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(-50.0, 2000.0, 50.0))]),
        ),
        (
            "rotation",
            Value::List(vec![Value::Rotation(DVec3::new(
                -std::f64::consts::FRAC_PI_2,
                0.0,
                0.0,
            ))]),
        ),
    ];
    shell.run_pattern("scene.transform", &placement);
}

/// Runs frames until `done` is true; fails the test after the wait bound.
fn wait_until(shell: &mut Shell, what: &str, mut done: impl FnMut(&Shell) -> bool) {
    let bound = Instant::now() + Duration::from_secs(WAIT_BOUND_S);
    loop {
        shell.step();
        if done(shell) {
            return;
        }
        assert!(
            Instant::now() < bound,
            "{what} did not happen within the bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_status_bar_names_the_solver_only_while_simulate_is_on() {
    let mut shell = Shell::start();
    falling_piece(&mut shell);
    assert!(!shell.has(PROCESSOR_TEXT));
    click_simulate(&mut shell);
    shell.step();
    assert!(shell.has(PROCESSOR_TEXT));
    click_simulate(&mut shell);
    shell.step();
    assert!(!shell.has(PROCESSOR_TEXT));
}

#[test]
fn a_fallback_is_said_once_with_its_reason() {
    let mut shell = Shell::start_owned(|config| config.with_cloth_solver(failing_solver()));
    falling_piece(&mut shell);
    let sim = shell.app().sim();
    sim.set_solver_choice(SolverChoice::Solver(failing_id()));
    click_simulate(&mut shell);
    wait_until(&mut shell, "the fallback text", |shell| {
        shell.has(FALLBACK_TEXT)
    });
    assert!(shell.has(PROCESSOR_TEXT));

    let mut unsaved = ParamValues::new();
    unsaved.insert(
        ParamName::new("name").unwrap(),
        Value::Text("unsaved".to_owned()),
    );
    shell.run("shell.use_layout", unsaved);
    wait_until(&mut shell, "the other report", |shell| {
        !shell.has(FALLBACK_TEXT)
    });
    let report = shell.status();
    let taken = snapshot(&shell).unwrap().steps;
    wait_until(&mut shell, "five more steps", |shell| {
        snapshot(shell).is_some_and(|snapshot| snapshot.steps >= taken + 5)
    });
    assert_eq!(shell.status(), report);
    assert!(!shell.has(FALLBACK_TEXT));
    stop(&mut shell);
}
