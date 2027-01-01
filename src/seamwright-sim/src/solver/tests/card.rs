// SPDX-License-Identifier: GPL-3.0-only
//! The solver's systems solved on a graphics card with the residual in 64-bit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use glam::{DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;

use super::seams::{hanging_squares, squares_over_the_cube, widest_mm};
use super::{
    CLAMP_N_M, assert_clean_step, cube_on_the_ground, level_piece, nearest_vertex, piece,
    rectangle, steps_to_settle, vertex_pin,
};
use crate::cloth_contact::card::CardContact;
use crate::cloth_contact::card::tests::shared_run;
use crate::cloth_solver::ClothSolver;
use crate::fabric::COTTON;
use crate::linear::PcgReport;
use crate::linear::card::tests::{shared_device, with_own_device};
use crate::linear::card::{CardCg, CardRun, GraphicsCard, MSG_CARD_FAILED, card_tolerance};
use crate::place::locate;
use crate::settings::SolverSettings;
use crate::sim_mod::qn;
use crate::solver::{LinearSolver, PinGoal, ProcessorCg, SimPiece, SimScene, SolveRequest, Solver};

/// A card solver over the device the tests share.
fn card_cg() -> CardCg {
    card_cg_on(Arc::new(GraphicsCard::of(shared_device())))
}

/// A card solver of its own run on `card`.
fn card_cg_on(card: Arc<GraphicsCard>) -> CardCg {
    CardCg::new(Arc::new(CardRun::new(card)))
}

/// A card solver that the test still reads after the cloth solver has taken it.
struct Shared(Arc<Mutex<CardCg>>);

impl LinearSolver for Shared {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        self.0.lock().unwrap().solve(request, x)
    }
}

/// What the card's solves of the requests of a run came to.
#[derive(Default)]
struct Readings {
    /// The requests the card was asked.
    solves: usize,
    /// The largest residual norm over right-hand-side norm.
    residual: f64,
    /// The largest net residual force on a piece over the right-hand-side norm.
    net: f64,
    /// The solves done again by the processor.
    redone: usize,
}

/// Answers every request with `ProcessorCg`, and while `on` is set also has the card solve it.
struct Checked {
    /// Whether the card is asked.
    on: Arc<AtomicBool>,
    /// The card's solver.
    card: CardCg,
    /// What the card's solves came to.
    readings: Arc<Mutex<Readings>>,
}

impl LinearSolver for Checked {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        if self.on.load(Ordering::Relaxed) {
            let mut card = vec![DVec3::ZERO; x.len()];
            let asked = SolveRequest {
                tolerance: 1e-6,
                ..*request
            };
            self.card.solve(&asked, &mut card);
            let mut r = vec![DVec3::ZERO; x.len()];
            request.matrix.multiply(&card, &mut r);
            for (r, b) in r.iter_mut().zip(request.rhs) {
                *r = *b - *r;
            }
            let norm = |v: &[DVec3]| v.iter().map(|a| a.length_squared()).sum::<f64>().sqrt();
            let load = norm(request.rhs);
            let mut readings = self.readings.lock().unwrap();
            readings.solves += 1;
            readings.residual = readings.residual.max(norm(&r) / load);
            for body in request.bodies {
                let net: DVec3 = r[body.clone()].iter().sum();
                readings.net = readings.net.max(net.length() / load);
            }
            readings.redone = self.card.redone();
        }
        ProcessorCg.solve(request, x)
    }
}

/// Steps `scene` to the last of the steps `first..=last`, has the card solve every request of
/// those steps, and asserts what its solves came to.
fn assert_card_solves(scene: SimScene, first: usize, last: usize) {
    let on = Arc::new(AtomicBool::new(false));
    let readings = Arc::new(Mutex::new(Readings::default()));
    let checked = Checked {
        on: Arc::clone(&on),
        card: card_cg(),
        readings: Arc::clone(&readings),
    };
    let mut solver = Solver::with_linear(scene, SolverSettings::FITTING, Box::new(checked));
    for step in 1..=last {
        on.store(step >= first, Ordering::Relaxed);
        solver.step();
    }
    let readings = readings.lock().unwrap();
    assert!(readings.solves > 0, "the card was never asked");
    assert!(readings.residual <= 1e-6, "residual {}", readings.residual);
    assert!(readings.net <= 1e-9, "net force {}", readings.net);
    assert_eq!(readings.redone, 0);
}

/// A scene of `pieces` and no solids in the default fabric.
fn without_solids(pieces: Vec<SimPiece>) -> SimScene {
    SimScene {
        pieces,
        solids: vec![],
        fabric: COTTON,
        seams: Vec::new(),
    }
}

/// A free square of side 500 mm and 22.5 mm particles at `height_mm` over the cube on the ground.
fn square_over_the_cube(height_mm: f64) -> SimScene {
    let mesh = rectangle(500.0, 500.0, 22.5);
    let square = piece(
        &mesh,
        |p| dvec3(p.x - 250.0, height_mm, -(p.y - 250.0)),
        |_| false,
    );
    SimScene {
        pieces: vec![square],
        solids: vec![cube_on_the_ground()],
        fabric: COTTON,
        seams: Vec::new(),
    }
}

/// Five squares of side 200 mm and `particle_mm` particles stacked 20 mm apart, each shifted 7 mm
/// and 5 mm from the one below.
pub(super) fn stack_of_five(particle_mm: f64) -> SimScene {
    let mesh = rectangle(200.0, 200.0, particle_mm);
    let pieces = (0u32..5)
        .map(|k| {
            let at = f64::from(k);
            let mut piece = piece(
                &mesh,
                |p| {
                    dvec3(
                        p.x - 100.0 + 7.0 * at,
                        10.0 + 20.0 * at,
                        -(p.y - 100.0) + 5.0 * at,
                    )
                },
                |_| false,
            );
            piece.piece = ObjectId::from_raw(u64::from(k) + 1).unwrap();
            piece
        })
        .collect();
    without_solids(pieces)
}

/// Two squares of side 200 mm hung 100 mm apart, each by the middle of its top edge, the second
/// pinned centre to centre to the first at `CLAMP_N_M`.
pub(super) fn two_hung_squares() -> SimScene {
    let mesh = rectangle(200.0, 200.0, 20.0);
    let hung = |z_mm: f64| {
        piece(
            &mesh,
            |p| dvec3(p.x, p.y + 600.0, z_mm),
            |p| p == dvec2(100.0, 200.0),
        )
    };
    let first = hung(0.0);
    let mut second = hung(100.0);
    second.piece = ObjectId::from_raw(2).unwrap();
    let (corners, weights) = locate(&mesh, dvec2(100.0, 100.0));
    let goal = PinGoal::Cloth {
        piece: 0,
        corners,
        weights,
    };
    let centre = nearest_vertex(&mesh, dvec2(100.0, 100.0));
    second.pins.push(vertex_pin(&mesh, centre, goal, CLAMP_N_M));
    without_solids(vec![first, second])
}

#[test]
fn the_card_solves_each_kind_of_scene_to_the_asked_residual() {
    assert_card_solves(square_over_the_cube(210.0), 41, 41);
    assert_card_solves(stack_of_five(20.0), 61, 63);
    assert_card_solves(two_hung_squares(), 21, 21);
    // The seam of the two squares is still closing.
    assert_card_solves(squares_over_the_cube(), 5, 5);
}

/// The most a vertex of the card's drape may lie from the processor's, millimetres. At 34 mm
/// particles the processor's runs at solve tolerances of 5e-7, 1e-6 and 2e-6 end within 0.0000001 mm
/// of each other, and a discrete card's run, with its solves and its contact work, within
/// 0.000003 mm of the processor's. The limit does not tell a sloppy solve from a close one: a card
/// that stops its solves at 0.5 ends 0.0003 mm away.
const DRAPE_TOLERANCE_MM: f64 = 0.01;

/// The scene is the stack of five because its shape at rest does not hang on the solve's last
/// digits. A square draped over a cube ends 66 to 108 mm apart between processor runs that differ
/// only in their solve tolerance, as its folds land differently, so positions there say nothing
/// about the card; on a software adapter it also takes over 120 s.
#[test]
fn the_card_drapes_as_the_processor_does() {
    // The stack comes to rest in about 100 steps.
    let limit = 1000;
    let mut processor = Solver::with_settings(stack_of_five(34.0), SolverSettings::FITTING);
    steps_to_settle(&mut processor, limit).expect("the processor's run settles");
    let run = shared_run();
    let cg = Arc::new(Mutex::new(CardCg::new(Arc::clone(&run))));
    let mut card = Solver::with_parts(
        stack_of_five(34.0),
        SolverSettings::FITTING,
        Box::new(Shared(Arc::clone(&cg))),
        Box::new(CardContact::new(run)),
    );
    for _ in 0..limit {
        card.step();
        assert_clean_step(&card);
        if card.is_settled() {
            break;
        }
    }
    assert!(card.is_settled(), "the card's run does not settle");
    let positions = card.positions_mm();
    for (card, processor) in positions
        .iter()
        .flatten()
        .zip(processor.positions_mm().iter().flatten())
    {
        let apart = card.distance(*processor);
        assert!(apart <= DRAPE_TOLERANCE_MM, "{apart} mm apart");
    }
    assert_eq!(cg.lock().unwrap().redone(), 0);
    assert_eq!(ClothSolver::fallback(&card), None);
}

#[test]
fn the_card_closes_a_seam_as_the_processor_does() {
    // Pass: two hanging squares 100 mm apart, sewn edge to edge, stepped 60 times (0.25 s) in
    // Fitting: on each solver every tie is shorter than 2 mm, each vertex of the card's run lies
    // within DRAPE_TOLERANCE_MM of the processor's, and the processor redid no solve.
    let scene = hanging_squares();
    let mut processor = Solver::with_settings(scene.clone(), SolverSettings::FITTING);
    let run = shared_run();
    let cg = Arc::new(Mutex::new(CardCg::new(Arc::clone(&run))));
    let mut card = Solver::with_parts(
        scene.clone(),
        SolverSettings::FITTING,
        Box::new(Shared(Arc::clone(&cg))),
        Box::new(CardContact::new(run)),
    );
    for _ in 0..60 {
        processor.step();
        card.step();
    }
    for solver in [&processor, &card] {
        let widest = widest_mm(solver, &scene);
        assert!(widest < 2.0, "a tie is {widest} mm long");
    }
    let positions = card.positions_mm();
    for (card, processor) in positions
        .iter()
        .flatten()
        .zip(processor.positions_mm().iter().flatten())
    {
        let apart = card.distance(*processor);
        assert!(apart <= DRAPE_TOLERANCE_MM, "{apart} mm apart");
    }
    assert_eq!(cg.lock().unwrap().redone(), 0);
    assert_eq!(ClothSolver::fallback(&card), None);
}

#[test]
fn a_normal_solve_without_a_cloth_pin_takes_one_inner_solve() {
    let cg = Arc::new(Mutex::new(card_cg()));
    let linear = Box::new(Shared(Arc::clone(&cg)));
    // The squares land on each other within these steps.
    let mut solver = Solver::with_linear(stack_of_five(20.0), SolverSettings::NORMAL, linear);
    for _ in 0..65 {
        solver.step();
    }
    let cg = cg.lock().unwrap();
    assert!(cg.asked() > 0);
    assert_eq!(cg.redone(), 0);
    // A second solve follows only where the 64-bit check finds the first one short.
    assert!(cg.inner_solves() <= cg.asked() + cg.asked() / 10);
}

#[test]
fn a_solve_the_card_does_not_finish_is_done_again_by_the_processor() {
    // The square starts at the collision thickness over the cube, so it is in contact at once.
    let mut limited = card_cg();
    limited.set_max_iterations(1);
    let limited = Arc::new(Mutex::new(limited));
    let mut card = Solver::with_linear(
        square_over_the_cube(202.0),
        SolverSettings::FITTING,
        Box::new(Shared(Arc::clone(&limited))),
    );
    let mut processor = Solver::with_settings(square_over_the_cube(202.0), SolverSettings::FITTING);
    for _ in 0..5 {
        card.step();
        processor.step();
    }
    assert_eq!(card.positions_mm(), processor.positions_mm());
    assert!(limited.lock().unwrap().redone() > 0);
}

#[test]
fn the_rows_are_built_once_while_the_pairs_stay_the_same() {
    let card = Arc::new(Mutex::new(card_cg()));
    // A clamped square sags under its weight, so its solves reach the card. The square above it
    // adds pairs when it lands.
    let mut above = level_piece(100.0, 130.0, 0.0, 0.0, false);
    above.piece = ObjectId::from_raw(2).unwrap();
    let scene = without_solids(vec![level_piece(200.0, 100.0, 0.0, 0.0, true), above]);
    let linear = Box::new(Shared(Arc::clone(&card)));
    let mut solver = Solver::with_linear(scene, SolverSettings::FITTING, linear);
    for _ in 0..5 {
        solver.step();
    }
    assert_eq!(card.lock().unwrap().rows_built(), 1);
    for _ in 0..40 {
        solver.step();
    }
    assert!(card.lock().unwrap().rows_built() > 1);
}

#[test]
fn a_card_lost_during_a_run_leaves_the_run_on_the_processor() {
    with_own_device(|device| {
        let card = Arc::new(GraphicsCard::of(device));
        let mut solver = Solver::with_linear(
            square_over_the_cube(210.0),
            SolverSettings::NORMAL,
            Box::new(card_cg_on(Arc::clone(&card))),
        );
        for _ in 0..45 {
            solver.step();
        }
        assert_eq!(ClothSolver::fallback(&solver), None);
        card.lose_device();
        let time_at_loss = solver.time_s();
        for _ in 0..10 {
            solver.step();
            assert_clean_step(&solver);
        }
        let fallback = ClothSolver::fallback(&solver).expect("the loss is reported");
        assert_eq!(*fallback.key(), qn(MSG_CARD_FAILED));
        assert!(solver.time_s() > time_at_loss);
    });
}

/// Answers every request with `ProcessorCg` and records the card's target for it.
struct Recorded(Arc<Mutex<Vec<f64>>>);

impl LinearSolver for Recorded {
    fn solve(&mut self, request: &SolveRequest<'_>, x: &mut [DVec3]) -> PcgReport {
        self.0.lock().unwrap().push(card_tolerance(request));
        ProcessorCg.solve(request, x)
    }
}

/// The card's targets over one step of `solver`, whose solves `targets` records.
fn targets_of_a_step(solver: &mut Solver, targets: &Mutex<Vec<f64>>) -> Vec<f64> {
    targets.lock().unwrap().clear();
    solver.step();
    let targets = targets.lock().unwrap().clone();
    assert!(!targets.is_empty(), "the step asked for no solve");
    targets
}

#[test]
fn a_pin_between_cloths_is_solved_more_closely_in_normal_only() {
    let targets = Arc::new(Mutex::new(Vec::new()));
    let recorded = |scene| {
        let linear = Box::new(Recorded(Arc::clone(&targets)));
        Solver::with_linear(scene, SolverSettings::NORMAL, linear)
    };

    let mut pinned = recorded(two_hung_squares());
    for _ in 0..3 {
        let step = targets_of_a_step(&mut pinned, &targets);
        assert!(step.iter().all(|&t| t == 1e-5), "{step:?}");
        assert_eq!(pinned.settings(), SolverSettings::NORMAL);
    }
    pinned.set_settings(SolverSettings::FITTING);
    let step = targets_of_a_step(&mut pinned, &targets);
    assert!(step.iter().all(|&t| t == 1e-6), "{step:?}");

    let mut unpinned = two_hung_squares();
    // The pin between the cloths is the last of the second square.
    unpinned.pieces[1].pins.pop();
    let step = targets_of_a_step(&mut recorded(unpinned), &targets);
    assert!(step.iter().all(|&t| t == 5e-3), "{step:?}");
}
