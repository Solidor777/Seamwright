// SPDX-License-Identifier: GPL-3.0-only
//! The solver's systems solved on a graphics card with the residual in 64-bit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use glam::{DVec3, dvec2, dvec3};
use seamwright_doc::ObjectId;

use super::{
    CLAMP_N_M, cube_on_the_ground, horizontal_square_scene, level_piece, nearest_vertex, piece,
    rectangle, vertex_pin,
};
use crate::fabric::COTTON;
use crate::linear::PcgReport;
use crate::linear::card::device::{CardDevice, block_on};
use crate::linear::card::{CardCg, GraphicsCard};
use crate::place::locate;
use crate::settings::SolverSettings;
use crate::solver::{LinearSolver, PinGoal, ProcessorCg, SimPiece, SimScene, SolveRequest, Solver};

/// A device of its own: on a hardware adapter, else on the software adapter.
fn device() -> CardDevice {
    let instance = wgpu::Instance::default();
    for force_fallback_adapter in [false, true] {
        let options = wgpu::RequestAdapterOptions {
            force_fallback_adapter,
            ..wgpu::RequestAdapterOptions::default()
        };
        let Ok(adapter) = block_on(instance.request_adapter(&options)) else {
            continue;
        };
        if let Ok(device) = CardDevice::open(&adapter) {
            let info = adapter.get_info();
            eprintln!("card tests on {} ({:?})", info.name, info.backend);
            return device;
        }
    }
    panic!("no GPU adapter; on Linux install the Mesa software Vulkan driver");
}

/// A card solver over a device of its own.
fn card_cg() -> CardCg {
    CardCg::new(Arc::new(GraphicsCard::of(device())))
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
    }
}

/// Five squares of side 200 mm stacked 20 mm apart, each shifted 7 mm and 5 mm from the one below.
fn stack_of_five() -> SimScene {
    let pieces = (0u32..5)
        .map(|k| {
            let at = f64::from(k);
            let mut piece = level_piece(200.0, 10.0 + 20.0 * at, 7.0 * at, 5.0 * at, false);
            piece.piece = ObjectId::from_raw(u64::from(k) + 1).unwrap();
            piece
        })
        .collect();
    without_solids(pieces)
}

/// Two squares of side 200 mm hung 100 mm apart, each by the middle of its top edge, the second
/// pinned centre to centre to the first at `CLAMP_N_M`.
fn two_hung_squares() -> SimScene {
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
    second
        .pins
        .push(vertex_pin(&mesh, centre, goal, CLAMP_N_M, CLAMP_N_M));
    without_solids(vec![first, second])
}

#[test]
fn the_card_solves_each_kind_of_scene_to_the_asked_residual() {
    assert_card_solves(square_over_the_cube(210.0), 41, 41);
    assert_card_solves(stack_of_five(), 61, 63);
    assert_card_solves(two_hung_squares(), 21, 21);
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
    let (_, scene) = horizontal_square_scene(vec![], 200.0, 500.0);
    let card = Arc::new(Mutex::new(card_cg()));
    let linear = Box::new(Shared(Arc::clone(&card)));
    let mut solver = Solver::with_linear(scene, SolverSettings::FITTING, linear);
    for _ in 0..5 {
        solver.step();
    }
    assert_eq!(card.lock().unwrap().rows_built(), 1);
}
