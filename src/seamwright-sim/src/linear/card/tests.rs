// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the conjugate gradient solve on a graphics card, over chains of vertices.

use std::fmt::{Debug, Write};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

use super::card_failed;
use super::device::{CardDevice, CardError, InnerEnd, InnerSolve, block_on};

/// Held while a test opens or releases a device: two openings or releases that overlap can fault
/// inside a graphics driver.
static DEVICES: Mutex<()> = Mutex::new(());

/// The one adapter of the test process and the device its tests share on it, which is never
/// released. The adapter is a hardware one, else the software one.
fn shared() -> &'static (wgpu::Adapter, Arc<CardDevice>) {
    static SHARED: OnceLock<(wgpu::Adapter, Arc<CardDevice>)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let _devices = device_lock();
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
                return (adapter, Arc::new(device));
            }
        }
        panic!("no GPU adapter; on Linux install the Mesa software Vulkan driver");
    })
}

/// The lock a test holds while it opens or releases a device.
fn device_lock() -> MutexGuard<'static, ()> {
    DEVICES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The device the tests share.
pub(crate) fn shared_device() -> Arc<CardDevice> {
    Arc::clone(&shared().1)
}

/// Gives `use_device` a device that no other test uses, for a test that loses it. No other test
/// opens or releases a device until it returns, so it must release every hold on the device and
/// must not call `shared_device`.
pub(crate) fn with_own_device(use_device: impl FnOnce(Arc<CardDevice>)) {
    let (adapter, _) = shared();
    let _devices = device_lock();
    let device = CardDevice::open(adapter).unwrap_or_else(|text| panic!("{text}"));
    use_device(Arc::new(device));
}

/// The rows of a chain of vertices.
struct Chain {
    /// Where each row starts in `columns`, and the end of the last.
    starts: Vec<u32>,
    /// The column of each block.
    columns: Vec<u32>,
    /// Nine numbers per block, then nine per inverse of a diagonal block.
    values: Vec<f32>,
}

/// The chain of `n` vertices with `diagonal` times the identity on the diagonal and minus the
/// identity between neighbours.
fn chain(n: u32, diagonal: f32) -> Chain {
    let times_identity = |s: f32| [s, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, s];
    let mut starts = vec![0];
    let mut columns = Vec::new();
    let mut values = Vec::new();
    for i in 0..n {
        for j in i.saturating_sub(1)..n.min(i + 2) {
            columns.push(j);
            values.extend(times_identity(if i == j { diagonal } else { -1.0 }));
        }
        starts.push(columns.len() as u32);
    }
    for _ in 0..n {
        values.extend(times_identity(1.0 / diagonal));
    }
    Chain {
        starts,
        columns,
        values,
    }
}

/// The Euclidean norm of a stacked vector, in 64-bit.
fn norm(v: &[f32]) -> f64 {
    v.iter().map(|&a| f64::from(a).powi(2)).sum::<f64>().sqrt()
}

/// The norm of `rhs` less the product of the chain and `x`, in 64-bit.
fn residual_norm(rows: &Chain, rhs: &[f32], x: &[f32]) -> f64 {
    let mut r: Vec<f64> = rhs.iter().map(|&v| f64::from(v)).collect();
    for row in 0..rows.starts.len() - 1 {
        for at in rows.starts[row] as usize..rows.starts[row + 1] as usize {
            let column = rows.columns[at] as usize;
            for c in 0..3 {
                for k in 0..3 {
                    r[3 * row + k] -=
                        f64::from(rows.values[9 * at + 3 * c + k]) * f64::from(x[3 * column + c]);
                }
            }
        }
    }
    r.iter().map(|a| a * a).sum::<f64>().sqrt()
}

/// The value of a card call, failing the test with the reason of a refusal.
fn accepted<T>(result: Result<T, CardError>) -> T {
    match result {
        Ok(value) => value,
        Err(CardError::Failed(text)) => panic!("the card failed: {text}"),
        Err(CardError::TooLarge) => panic!("the matrix is too large for the card"),
    }
}

/// One inner solve of `rows` with the right-hand side `rhs`.
fn solve(rows: &Chain, rhs: &[f32], reduction: f32, max_iterations: u32) -> InnerSolve {
    let device = shared_device();
    let system = accepted(device.system(&rows.starts, &rows.columns));
    accepted(device.send_matrix(&system, &rows.values));
    accepted(device.solve(&system, rhs, reduction, max_iterations))
}

/// A right-hand side of `n` vertices that differs from vertex to vertex, in newtons.
fn load(n: u32) -> Vec<f32> {
    (0..3 * n).map(|i| (i % 7 + 1) as f32).collect()
}

#[test]
fn an_inner_solve_lowers_the_residual_tenfold() {
    // 200 vertices are more than three workgroups. The bound is the asked 0.1 and room for 32-bit
    // rounding.
    let rows = chain(200, 2.0);
    let rhs = load(200);
    let solved = solve(&rows, &rhs, 0.1, 1000);
    assert!(matches!(solved.end, InnerEnd::Met));
    assert!(residual_norm(&rows, &rhs, &solved.x) <= 0.11 * norm(&rhs));
}

#[test]
fn a_matrix_that_is_not_positive_definite_breaks_the_solve() {
    let rows = chain(200, -1.0);
    let solved = solve(&rows, &load(200), 0.1, 1000);
    assert!(matches!(solved.end, InnerEnd::Broke));
}

#[test]
fn a_solve_stops_at_its_iteration_limit() {
    // One batch and one iteration, with a reduction that needs more.
    let rows = chain(200, 2.0);
    let solved = solve(&rows, &load(200), 1e-6, 33);
    assert!(matches!(solved.end, InnerEnd::Cap));
    assert_eq!(solved.iterations, 33);
}

#[test]
fn solves_on_one_device_from_several_threads_all_read_their_answer() {
    // Each thread's wait on the device runs the mapping callbacks of the others too.
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let rows = chain(200, 2.0);
                let rhs = load(200);
                for _ in 0..100 {
                    let solved = solve(&rows, &rhs, 0.1, 1000);
                    assert!(matches!(solved.end, InnerEnd::Met));
                }
            });
        }
    });
}

/// A subscriber that keeps the fields of every event it is given.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<String>>);

impl Visit for Events {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let mut text = self.0.lock().unwrap();
        writeln!(text, "{}={value:?}", field.name()).unwrap();
    }
}

impl Subscriber for Events {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        event.record(&mut self.clone());
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[test]
fn a_card_failure_logs_the_drivers_text() {
    let events = Events::default();
    tracing::subscriber::with_default(events.clone(), || {
        card_failed("synthetic driver text".to_owned());
    });
    let logged = events.0.lock().unwrap();
    assert!(logged.contains("synthetic driver text"), "{logged}");
}

#[test]
fn a_matrix_larger_than_a_buffer_binding_is_refused() {
    // 3,728,271 blocks of 36 bytes, with the inverse of the one diagonal block, pass the default
    // binding size of 134,217,728 bytes.
    let refused = shared_device().system(&[0, 3_728_271], &vec![0; 3_728_271]);
    assert!(matches!(refused, Err(CardError::TooLarge)));
}
