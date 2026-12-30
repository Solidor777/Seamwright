// SPDX-License-Identifier: GPL-3.0-only
//! Whole-window tests of what the status bar says about the cloth solver: the solver in use while
//! Simulate is on, and a fallback with its reason, once; and of choosing the graphics card in the
//! preferences and simulating with it.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use eframe::wgpu;
use glam::{DVec3, dvec2};
use seamwright_doc::{Message, ParamName, ParamValues, QualifiedName, Value};
use seamwright_sim::{
    ClothSolver, ClothSolverDef, Grab, MachineTest, SOLVER_GRAPHICS_CARD, SeamRun, Solver,
    SolverChoice, SolverSettings, StepReport,
};

use super::drape::{click_simulate, simulate_on, snapshot, stop};
use crate::fixtures::{Shell, shell_rect};

/// The status text while the processor's solver steps the cloth.
const PROCESSOR_TEXT: &str = "Cloth solver: Processor";

/// The status text while the graphics card's solver steps the cloth.
const CARD_TEXT: &str = "Cloth solver: Graphics card";

/// The status text on a machine with no usable graphics card.
const NO_CARD_TEXT: &str = "No graphics card was found. The simulation goes on with: Processor.";

/// The status text of the fallback of [`Failing`].
const FALLBACK_TEXT: &str = "The graphics card failed. The simulation goes on with: Processor.";

/// The driver's text in the fallback of [`Failing`].
const DRIVER_TEXT: &str = "synthetic driver text";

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

    fn pin_pulls_n(&self) -> Vec<f64> {
        ClothSolver::pin_pulls_n(&self.solver)
    }

    fn seam_runs(&self) -> Vec<SeamRun> {
        ClothSolver::seam_runs(&self.solver)
    }

    fn set_grab(&mut self, grab: Option<Grab>) {
        self.solver.set_grab(grab);
    }

    fn set_settings(&mut self, settings: SolverSettings) {
        self.solver.set_settings(settings);
    }

    fn fallback(&self) -> Option<Message> {
        let key = QualifiedName::parse("sim.graphics_card_failed").unwrap();
        let detail = ParamName::new("detail").unwrap();
        let text = Value::Text(DRIVER_TEXT.to_owned());
        (self.steps >= 3).then(|| Message::new(key).with_arg(detail, text))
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

/// Puts a square piece with sides of `side_mm` in the document of `shell`, level, `height_mm`
/// above the ground and centred over the origin, and shows the 3D view.
fn level_piece(shell: &mut Shell, side_mm: f64, height_mm: f64) {
    shell.show_panel("view3d.main");
    let piece = shell_rect(shell, dvec2(0.0, 0.0), dvec2(side_mm, side_mm));
    let placement = [
        ("objects", Value::RefList(vec![piece])),
        (
            "position",
            Value::List(vec![Value::Point3(DVec3::new(
                -side_mm / 2.0,
                height_mm,
                side_mm / 2.0,
            ))]),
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

/// A piece with 100 mm sides, 2000 mm above the ground so that it is still falling throughout the
/// test.
fn falling_piece(shell: &mut Shell) {
    level_piece(shell, 100.0, 2000.0);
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
    assert_eq!(shell.texts_drawn(DRIVER_TEXT), 0);
    let line = shell.text_rects_of(FALLBACK_TEXT)[0].center();
    shell.hover(line);
    wait_until(&mut shell, "the tooltip with the driver's text", |shell| {
        shell.texts_drawn(DRIVER_TEXT) == 1
    });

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

/// The adapters of the machine's primary graphics interfaces, which the window offers to the
/// solvers in the program.
fn adapters() -> Vec<wgpu::Adapter> {
    let instance = wgpu::Instance::default();
    let listed = pin!(instance.enumerate_adapters(wgpu::Backends::PRIMARY));
    match listed.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(adapters) => adapters,
        Poll::Pending => panic!("a native instance lists its adapters at once"),
    }
}

/// The card is picked and Simulate clicked as a person does it. A machine with a card steps the
/// cloth on it; a machine without one says so and steps it on the processor.
#[test]
fn choosing_the_graphics_card_in_preferences_simulates_with_it() {
    let height_mm = 400.0;
    let mut shell = Shell::start();
    // The shell has no window to offer them.
    shell.app().sim().solvers().offer_adapters(&adapters());
    level_piece(&mut shell, 500.0, height_mm);
    shell.run_command("scene.add_cube");

    shell.click("Edit");
    shell.click("Preferences…");
    shell.click("Simulation");
    shell.choose("Cloth solver", "Graphics card");
    shell.press("Escape");
    click_simulate(&mut shell);
    wait_until(&mut shell, "sixty steps", |shell| {
        snapshot(shell).is_some_and(|snapshot| snapshot.steps >= 60)
    });

    let card = QualifiedName::parse(SOLVER_GRAPHICS_CARD).unwrap();
    let solvers = shell.app().sim().solvers();
    match solvers.test(&card).expect("the card is registered") {
        MachineTest::Unusable(_) => {
            assert!(shell.has(PROCESSOR_TEXT));
            assert!(shell.has(NO_CARD_TEXT));
        }
        _ => assert!(shell.has(CARD_TEXT)),
    }
    let snapshot = snapshot(&shell).unwrap();
    let lowest_mm = snapshot
        .pieces
        .iter()
        .flat_map(|(_, positions)| positions)
        .map(|position| position.y)
        .fold(f64::MAX, f64::min);
    assert!(lowest_mm < height_mm, "{lowest_mm}");

    click_simulate(&mut shell);
    shell.step();
    assert!(!simulate_on(&shell));
    assert!(!shell.has(CARD_TEXT) && !shell.has(PROCESSOR_TEXT));
}
