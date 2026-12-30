// SPDX-License-Identifier: GPL-3.0-only
//! Shared test fixtures: pattern documents built through the editor, and tolerance comparisons.

use std::cell::RefCell;
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::task::{Context, Poll, Waker};

use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{
    ContourRole, NAMESPACE, PatternGeometry, PatternKinds, SECTION_VERSION, kind_schemas,
};
use seamwright_doc::{
    Catalog, Document, EditError, Editor, Message, Namespace, ObjectId, ParamName, ParamValues,
    SectionSchema, Transaction, Value, sewing,
};

use seamwright_geom::Curve;

use crate::canvas::CanvasScene;

thread_local! {
    /// The device that `block_on` polls between future polls on this thread.
    static POLLED_DEVICE: RefCell<Option<wgpu::Device>> = const { RefCell::new(None) };
}

/// Held while a test opens or releases a device: two openings or releases that overlap can fault
/// inside a graphics driver.
static DEVICES: Mutex<()> = Mutex::new(());

/// The one adapter of the test process, with the device and queue every test shares, which are
/// never released; requesting a device per test stalls the test process when many are requested
/// at once.
static SHARED: OnceLock<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> = OnceLock::new();

/// Picks the features a device asks for from the features its adapter has.
pub(crate) type FeaturePick = fn(wgpu::Features) -> wgpu::Features;

/// What picks the shared device's features: the timestamp features of the GPU timer in a build
/// that has one, nothing otherwise.
fn shared_features() -> Option<FeaturePick> {
    #[cfg(feature = "profile")]
    let pick: Option<FeaturePick> = Some(crate::gpu_timer::timer_features);
    #[cfg(not(feature = "profile"))]
    let pick: Option<FeaturePick> = None;
    pick
}

/// The adapter and device of `SHARED`: the first adapter wgpu offers that gives a device, else
/// the fallback (software) adapter, taken once per process.
fn shared() -> &'static (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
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
            if let Ok((device, queue)) = open(&adapter, shared_features()) {
                return (adapter, device, queue);
            }
        }
        panic!("no GPU adapter; on Linux install the Mesa software Vulkan driver");
    })
}

/// The lock a test holds while it opens or releases a device.
fn device_lock() -> MutexGuard<'static, ()> {
    DEVICES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A device of `adapter` with the features `features` picks from those of the adapter, or none
/// without a pick.
fn open(
    adapter: &wgpu::Adapter,
    features: Option<FeaturePick>,
) -> Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError> {
    let descriptor = wgpu::DeviceDescriptor {
        required_features: features
            .map_or_else(wgpu::Features::empty, |pick| pick(adapter.features())),
        ..wgpu::DeviceDescriptor::default()
    };
    block_on(adapter.request_device(&descriptor))
}

/// The device and queue every test shares; remembers the device for `block_on` on this thread.
pub(crate) fn gpu_device() -> (wgpu::Device, wgpu::Queue) {
    let (_, device, queue) = shared();
    POLLED_DEVICE.with(|d| *d.borrow_mut() = Some(device.clone()));
    (device.clone(), queue.clone())
}

/// Gives `use_device` a device with no features, which is released before any other test may open
/// a device.
#[cfg(feature = "profile")]
pub(crate) fn with_bare_device(use_device: impl FnOnce(&wgpu::Device, &wgpu::Queue)) {
    let (adapter, ..) = shared();
    let _devices = device_lock();
    let (device, queue) = open(adapter, None).expect("the shared adapter gives a second device");
    use_device(&device, &queue);
    // Released while the lock is held.
    drop((device, queue));
}

/// Runs `f` to completion by polling it with a no-op waker and polling the thread's device
/// between attempts.
pub(crate) fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = f.as_mut().poll(&mut cx) {
            return value;
        }
        POLLED_DEVICE.with(|d| {
            if let Some(device) = d.borrow().as_ref() {
                assert!(
                    device.poll(wgpu::PollType::Poll).is_ok(),
                    "device poll failed"
                );
            }
        });
        std::thread::yield_now();
    }
}

/// A parameter name known to be valid.
fn name(text: &str) -> ParamName {
    ParamName::new(text).unwrap()
}

/// Asserts that `a` and `b` differ by at most `tol`.
pub(crate) fn assert_close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// Asserts that every coordinate of `a` and `b` differs by at most `tol`.
pub(crate) fn assert_point_close(a: DVec2, b: DVec2, tol: f64) {
    assert!(
        (a.x - b.x).abs() <= tol && (a.y - b.y).abs() <= tol,
        "expected {b}, found {a}, tolerance {tol}"
    );
}

/// The geometry of the document that `build` fills in one edit, over the pattern kinds.
pub(crate) fn geometry_of(build: impl FnOnce(&mut Transaction<'_>)) -> PatternGeometry {
    geometry_and(build).0
}

/// The geometry of the document that `build` fills in one edit, with the value `build` returns.
pub(crate) fn geometry_and<R>(
    build: impl FnOnce(&mut Transaction<'_>) -> R,
) -> (PatternGeometry, R) {
    let (document, built) = document_and(build);
    (PatternGeometry::build(&document), built)
}

/// The document that `build` fills in one edit, over the pattern and sewing kinds, with the value
/// `build` returns.
pub(crate) fn document_and<R>(build: impl FnOnce(&mut Transaction<'_>) -> R) -> (Document, R) {
    let mut catalog = Catalog::new();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(NAMESPACE).unwrap(),
            SECTION_VERSION,
        ))
        .unwrap();
    catalog
        .add_section(SectionSchema::new(
            Namespace::new(sewing::NAMESPACE).unwrap(),
            sewing::SECTION_VERSION,
        ))
        .unwrap();
    for kind in kind_schemas().into_iter().chain(sewing::kind_schemas()) {
        catalog.add_kind(kind).unwrap();
    }
    let mut editor = Editor::new(Arc::new(catalog));
    let label = Message::parse("pattern.edit").unwrap();
    let built = editor
        .edit(&label, None, |tx| Ok::<R, EditError>(build(tx)))
        .unwrap();
    (editor.document().clone(), built)
}

/// Inserts a closed contour with the role `role` through the points `corners`, joined by line
/// segments, and returns the contour and its segments in travel order.
fn polygon_parts(
    tx: &mut Transaction<'_>,
    corners: &[DVec2],
    role: ContourRole,
) -> (ObjectId, Vec<ObjectId>) {
    let kinds = PatternKinds::new();
    let points: Vec<ObjectId> = corners
        .iter()
        .map(|c| {
            tx.insert(
                &kinds.point,
                ParamValues::from([(name("at"), Value::Point(*c))]),
            )
            .unwrap()
        })
        .collect();
    let segments: Vec<ObjectId> = (0..points.len())
        .map(|i| {
            let values = ParamValues::from([
                (name("start"), Value::Ref(Some(points[i]))),
                (
                    name("end"),
                    Value::Ref(Some(points[(i + 1) % points.len()])),
                ),
            ]);
            tx.insert(&kinds.segment, values).unwrap()
        })
        .collect();
    let values = ParamValues::from([
        (name("segments"), Value::RefList(segments.clone())),
        (name("role"), Value::Choice(role.as_str().to_owned())),
    ]);
    (tx.insert(&kinds.contour, values).unwrap(), segments)
}

/// Inserts a closed contour with the role `role` through the points `corners`, joined by line
/// segments, and returns its id.
fn polygon_contour(tx: &mut Transaction<'_>, corners: &[DVec2], role: ContourRole) -> ObjectId {
    polygon_parts(tx, corners, role).0
}

/// The corners of the rectangle with the corner `min` and the size `size`, counter-clockwise.
fn rect_corners(min: DVec2, size: DVec2) -> [DVec2; 4] {
    [
        min,
        min + dvec2(size.x, 0.0),
        min + size,
        min + dvec2(0.0, size.y),
    ]
}

/// Inserts a piece whose outline passes through `corners` with line segments and returns it.
pub(crate) fn polygon_piece(tx: &mut Transaction<'_>, corners: &[DVec2]) -> ObjectId {
    let outline = polygon_contour(tx, corners, ContourRole::Outline);
    let values = ParamValues::from([(name("outline"), Value::Ref(Some(outline)))]);
    tx.insert(&PatternKinds::new().piece, values).unwrap()
}

/// Inserts a triangular piece whose first segment is a Bezier with the start handle (10, 20) mm,
/// and returns that segment.
pub(crate) fn bezier_piece(tx: &mut Transaction<'_>) -> ObjectId {
    let corners = [dvec2(0.0, 0.0), dvec2(100.0, 0.0), dvec2(50.0, 80.0)];
    let (outline, segments) = polygon_parts(tx, &corners, ContourRole::Outline);
    let first = segments[0];
    tx.set(first, &name("shape"), Value::Choice("bezier".to_owned()))
        .unwrap();
    tx.set(
        first,
        &name("handle_start"),
        Value::Point(dvec2(10.0, 20.0)),
    )
    .unwrap();
    let values = ParamValues::from([(name("outline"), Value::Ref(Some(outline)))]);
    tx.insert(&PatternKinds::new().piece, values).unwrap();
    first
}

/// The position in millimetres of the start handle of the Bezier or conic segment `segment`.
pub(crate) fn handle_position(geom: &PatternGeometry, segment: ObjectId) -> DVec2 {
    let contour = geom
        .owner(segment)
        .and_then(|o| o.contour)
        .and_then(|c| geom.contour(c))
        .unwrap();
    let edge = geom.edge(segment).unwrap();
    match contour.path.curves()[edge.curves.start] {
        Curve::Cubic(c) => c.p1,
        Curve::Conic(c) => c.p1,
        Curve::Line(_) => panic!("a line has no handle"),
    }
}

/// Inserts a rectangular piece with the corner `min` and the size `size` in millimetres.
pub(crate) fn rect_piece(tx: &mut Transaction<'_>, min: DVec2, size: DVec2) -> ObjectId {
    polygon_piece(tx, &rect_corners(min, size))
}

/// Sets the internal shapes of `piece` to one rectangular contour with the role `role`, the corner
/// `min` and the size `size` in millimetres, and returns the contour.
fn rect_inner(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
    role: ContourRole,
) -> ObjectId {
    let inner = polygon_contour(tx, &rect_corners(min, size), role);
    tx.set(piece, &name("internals"), Value::RefList(vec![inner]))
        .unwrap();
    inner
}

/// Adds a rectangular hole contour with the corner `min` and the size `size` in millimetres to
/// `piece` and returns the contour.
pub(crate) fn rect_hole(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
) -> ObjectId {
    rect_inner(tx, piece, min, size, ContourRole::Hole)
}

/// Adds a closed rectangular internal contour with the corner `min` and the size `size` in
/// millimetres to `piece` and returns the contour.
pub(crate) fn rect_internal(
    tx: &mut Transaction<'_>,
    piece: ObjectId,
    min: DVec2,
    size: DVec2,
) -> ObjectId {
    rect_inner(tx, piece, min, size, ContourRole::Internal)
}

/// Inserts a guide line through `origin` in millimetres at `angle` radians and returns it.
pub(crate) fn guide(tx: &mut Transaction<'_>, origin: DVec2, angle: f64) -> ObjectId {
    let values = ParamValues::from([
        (name("origin"), Value::Point(origin)),
        (name("angle"), Value::rad(angle)),
    ]);
    tx.insert(&PatternKinds::new().guide, values).unwrap()
}

/// Every object that `piece` owns: its contours, their segments and the points of those
/// segments.
pub(crate) fn owned_by(geom: &PatternGeometry, piece: ObjectId) -> Vec<ObjectId> {
    let Some(piece) = geom.piece(piece) else {
        return Vec::new();
    };
    let mut owned = Vec::new();
    for contour in std::iter::once(&piece.outline).chain(piece.internals.iter()) {
        owned.push(contour.id);
        for edge in &contour.edges {
            owned.push(edge.segment);
            owned.push(edge.start);
            owned.push(edge.end);
            owned.extend(edge.via.iter().copied());
        }
    }
    owned
}

/// The total area in square millimetres of the fill triangles of `scene`.
pub(crate) fn fill_area(scene: &CanvasScene) -> f64 {
    scene
        .fills
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let p = |i: usize| dvec2(f64::from(t[i].pos[0]), f64::from(t[i].pos[1]));
            let (a, b, c) = (p(0), p(1), p(2));
            ((b - a).perp_dot(c - a) / 2.0).abs()
        })
        .sum()
}
