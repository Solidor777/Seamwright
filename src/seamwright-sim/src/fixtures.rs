// SPDX-License-Identifier: GPL-3.0-only
//! Shared fixtures of the cloth, scene and document-mod tests: a session over the built-in mods,
//! the simulation kinds and two commands that insert a stored cloth or pin, and a session over the
//! document half of the simulation mod, and a session over the whole simulation mod.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{DVec2, DVec3};
use seamwright_cmd::builtin::{CMD_SEW, builtin_mods};
use seamwright_cmd::{
    CommandDef, CommandError, CommandId, Mod, Registrar, Registry, RegistryError, Selection,
    Session,
};
use seamwright_doc::cloth::{
    ClothKinds, ClothView, KIND_CLOTH, KIND_PIN, NAMESPACE, PinView, SECTION_VERSION, kind_schemas,
};
use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide};
use seamwright_doc::sewing::{SeamView, SewingKinds, side_values};
use seamwright_doc::{Document, KindId, ObjectId, ParamName, ParamValues, Value};

use crate::sim_mod::register_document;
use crate::{FlatMeshes, PieceCloth, SimControl, SimMod, piece_cloths};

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

/// Registers the simulation section, the document half of the simulation mod and one command that
/// inserts a stored cloth, which no real command does.
struct SimDocument;

impl Mod for SimDocument {
    fn namespace(&self) -> &str {
        NAMESPACE
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(SECTION_VERSION, None)?;
        register_document(registrar)?;
        let params = kind_schemas().remove(0).params;
        registrar.command(
            CommandDef::new(
                CommandId::parse("sim.insert_cloth").unwrap(),
                "Insert",
                |context, values| {
                    let values = values.clone();
                    context.edit_active(|tx| Ok(tx.insert(&ClothKinds::new().cloth, values)?))?;
                    Ok(())
                },
            )
            .with_params(params),
        )
    }
}

/// A session over the built-in mods and the document half of the simulation mod with one new
/// document active.
pub(crate) fn document_session() -> Session {
    let mods = builtin_mods();
    let sim = SimDocument;
    let all = mods
        .iter()
        .map(|a_mod| a_mod.as_ref())
        .chain([&sim as &dyn Mod]);
    let mut session = Session::new(Arc::new(Registry::from_mods(all).unwrap()));
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// A session over the built-in mods and the simulation mod with one new document active.
pub(crate) fn sim_session(control: &SimControl) -> Session {
    let mods = builtin_mods();
    let sim = SimMod::new(control.clone());
    let all = mods
        .iter()
        .map(|a_mod| a_mod.as_ref())
        .chain([&sim as &dyn Mod]);
    let mut session = Session::new(Arc::new(Registry::from_mods(all).unwrap()));
    let editor = session.new_editor();
    session.add_document(editor, None, Vec::new());
    session
}

/// Runs the command `id` with `params` and returns its result.
pub(crate) fn try_run(
    session: &mut Session,
    id: &str,
    params: &[(&str, Value)],
) -> Result<(), CommandError> {
    let values: ParamValues = params
        .iter()
        .map(|(name, value)| (ParamName::new(name).unwrap(), value.clone()))
        .collect();
    session.run(&CommandId::parse(id).unwrap(), &values, None)
}

/// Makes `ids` the selection of the active document.
pub(crate) fn select(session: &mut Session, ids: &[ObjectId]) {
    let handle = session.active().unwrap();
    assert!(session.set_selection(handle, Selection::from_ids(ids.iter().copied())));
}

/// A copy of the active document.
pub(crate) fn snapshot(session: &Session) -> Document {
    document(session).clone()
}

/// Undoes the last step of the active document.
pub(crate) fn undo(session: &mut Session) {
    run(session, "seamwright.undo", &[]);
}

/// The number of undo steps of the active document.
pub(crate) fn undo_len(session: &Session) -> usize {
    session
        .active_document()
        .unwrap()
        .editor()
        .history()
        .undo_len()
}

/// The 3D position, in millimetres, that a draped vertex at `vertex` takes in the fixtures: far
/// from the flat position so a test can tell a kept drape from a flat one.
pub(crate) fn draped_position(vertex: DVec2) -> DVec3 {
    DVec3::new(vertex.x, 500.0 + vertex.y, -40.0 + 0.1 * vertex.x)
}

/// Stores a drape for `piece`: its flat mesh with the positions of [`draped_position`]. Returns
/// the id of the new cloth object.
pub(crate) fn drape(session: &mut Session, piece: ObjectId) -> ObjectId {
    let flat = {
        let document = document(session);
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut FlatMeshes::new())
            .into_iter()
            .find(|cloth| cloth.piece == piece)
            .unwrap()
    };
    let view = ClothView {
        piece,
        vertices: flat.mesh.vertices.clone(),
        triangles: flat.mesh.triangles.clone(),
        boundary: flat.mesh.boundary,
        positions: flat
            .mesh
            .vertices
            .iter()
            .map(|v| draped_position(*v))
            .collect(),
        start: None,
    };
    let params: Vec<(&str, Value)> = vec![
        ("piece", Value::Ref(Some(piece))),
        (
            "vertices",
            view.values()[&ParamName::new("vertices").unwrap()].clone(),
        ),
        (
            "triangles",
            view.values()[&ParamName::new("triangles").unwrap()].clone(),
        ),
        (
            "boundary",
            view.values()[&ParamName::new("boundary").unwrap()].clone(),
        ),
        (
            "positions",
            view.values()[&ParamName::new("positions").unwrap()].clone(),
        ),
    ];
    run(session, "sim.insert_cloth", &params);
    let kind = KindId::parse(KIND_CLOTH).unwrap();
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// Adds a pin on `piece` at `anchor` (millimetres in the pattern plane) pinned in space at `at`
/// (millimetres in the world) and returns its id.
pub(crate) fn add_pin(
    session: &mut Session,
    piece: ObjectId,
    anchor: DVec2,
    at: DVec3,
) -> ObjectId {
    add_pin_to(session, piece, anchor, None, at)
}

/// Adds a pin on `piece` at `anchor` (millimetres in the pattern plane) pinned to `to` (or to
/// space) at `at` (millimetres in the frame of `to`) and returns its id.
pub(crate) fn add_pin_to(
    session: &mut Session,
    piece: ObjectId,
    anchor: DVec2,
    to: Option<ObjectId>,
    at: DVec3,
) -> ObjectId {
    run(
        session,
        "sim.add_pin",
        &[
            ("piece", Value::Ref(Some(piece))),
            ("anchor", Value::Point(anchor)),
            ("to", Value::Ref(to)),
            ("at", Value::Point3(at)),
        ],
    );
    let kind = KindId::parse(KIND_PIN).unwrap();
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// The cloth object `id`, read.
pub(crate) fn cloth_view(session: &Session, id: ObjectId) -> ClothView {
    ClothView::read(document(session).object(id).unwrap()).unwrap()
}

/// The pin object `id`, read.
pub(crate) fn pin_view(session: &Session, id: ObjectId) -> PinView {
    PinView::read(document(session).object(id).unwrap()).unwrap()
}

/// A session with one 100 by 60 millimetre piece selected, a stored drape on it and one pin at
/// (30, 20) held at (7, 8, 9). Returns the session, the piece, the cloth and the pin.
pub(crate) fn draped_piece() -> (Session, ObjectId, ObjectId, ObjectId) {
    let mut session = document_session();
    let piece = add_rectangle(&mut session, 100.0, 60.0);
    select(&mut session, &[piece]);
    let cloth = drape(&mut session, piece);
    let pin = add_pin(
        &mut session,
        piece,
        DVec2::new(30.0, 20.0),
        DVec3::new(7.0, 8.0, 9.0),
    );
    (session, piece, cloth, pin)
}

/// The positions each cloth of `cloths` holds itself, world millimetres, in the order of `cloths`:
/// what `pin_places` takes to place pins over the cloths as they are stored.
pub(crate) fn stored_positions(cloths: &[PieceCloth]) -> Vec<&[DVec3]> {
    cloths
        .iter()
        .map(|cloth| cloth.positions.as_slice())
        .collect()
}

/// The bit pattern of every component of `vectors`, x then y then z of each in order: two lists
/// are equal exactly when the vectors are equal bit for bit.
pub(crate) fn vector_bits(vectors: &[DVec3]) -> Vec<u64> {
    vectors
        .iter()
        .flat_map(|v| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()])
        .collect()
}

/// The thread counts of the pools a parallel loop is checked in: one worker, two, and a count that
/// divides no chunk size evenly.
pub(crate) const POOL_THREADS: [usize; 3] = [1, 2, 7];

/// The result of `run` inside a pool of each thread count of `POOL_THREADS`, in that order. A
/// parallel loop that `run` reaches splits its work over that pool's threads.
pub(crate) fn in_pools<R: Send>(run: impl Fn() -> R + Send + Sync) -> Vec<R> {
    POOL_THREADS
        .iter()
        .map(|&threads| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap()
                .install(&run)
        })
        .collect()
}

/// The first edge of the outline of `piece` that is `length_mm` long, as a whole side.
pub(crate) fn edge_side(session: &Session, piece: ObjectId, length_mm: f64) -> SeamSide {
    let geometry = PatternGeometry::build(document(session));
    let outline = &geometry.piece(piece).unwrap().outline;
    let edge = outline
        .edges
        .iter()
        .find(|edge| (edge.length - length_mm).abs() < 1e-6)
        .unwrap();
    let place = |fraction| ContourPlace {
        segment: edge.segment,
        fraction,
    };
    SeamSide {
        contour: outline.id,
        from: place(0.0),
        to: place(1.0),
        forward: true,
    }
}

/// Sews the first edge of `a_mm` of `a` to the first edge of `b_mm` of `b` and returns the seam.
pub(crate) fn sew(
    session: &mut Session,
    a: ObjectId,
    a_mm: f64,
    b: ObjectId,
    b_mm: f64,
) -> ObjectId {
    let mut values = side_values(0, &edge_side(session, a, a_mm));
    values.extend(side_values(1, &edge_side(session, b, b_mm)));
    let params: Vec<(&str, Value)> = values
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    run(session, CMD_SEW, &params);
    let kind = SewingKinds::new().seam;
    document(session)
        .objects_of_kind(&kind)
        .last()
        .unwrap()
        .id()
}

/// The seam object `id`, read.
pub(crate) fn seam_view(session: &Session, id: ObjectId) -> SeamView {
    SeamView::read(document(session).object(id).unwrap()).unwrap()
}

/// Stores in the seam `id` that it is sewn and pulls with `pulls_n` newtons.
pub(crate) fn store_seam_run(session: &mut Session, id: ObjectId, pulls_n: &[f64]) {
    let view = SeamView {
        sewn: true,
        pulls_n: pulls_n.to_vec(),
        ..seam_view(session, id)
    };
    let values = view.values();
    for name in ["sewn", "pulls"] {
        let params = [
            ("objects", Value::RefList(vec![id])),
            ("param", Value::Text(name.to_owned())),
            ("value", values[&ParamName::new(name).unwrap()].clone()),
        ];
        run(session, "seamwright.set_param", &params);
    }
}

/// A folder under the workspace `temp/` that is recycled when dropped.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        seamwright_cmd::recycle(&self.0);
    }
}

/// A fresh scratch folder.
pub(crate) fn scratch() -> Scratch {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("temp")
        .join(format!("seamwright-sim-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir)
}

/// The id of the outline vertex of `piece` at `at`, millimetres in the pattern plane.
pub(crate) fn vertex_at(session: &Session, piece: ObjectId, at: DVec2) -> ObjectId {
    let geometry = PatternGeometry::build(document(session));
    let vertices = geometry.piece(piece).unwrap().outline.vertices();
    vertices
        .into_iter()
        .find(|&id| geometry.point(id).unwrap().distance(at) < 1e-6)
        .unwrap()
}

/// Selects the pattern points `points` and moves them by `delta` millimetres.
pub(crate) fn move_points(session: &mut Session, points: &[ObjectId], delta: DVec2) {
    select(session, points);
    run(session, "pattern.move", &[("delta", Value::Point(delta))]);
}

/// Sets the particle distance of `piece` to `mm` millimetres through the shared property command.
pub(crate) fn set_particle_distance(session: &mut Session, piece: ObjectId, mm: f64) {
    run(
        session,
        "seamwright.set_param",
        &[
            ("objects", Value::RefList(vec![piece])),
            ("param", Value::Text("particle_distance".into())),
            ("value", Value::mm(mm)),
        ],
    );
}
