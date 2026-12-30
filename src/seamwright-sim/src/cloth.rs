// SPDX-License-Identifier: GPL-3.0-only
//! The cloth of each piece of a document: its mesh and its world positions.
//!
//! A piece with a stored `sim.cloth` is read as stored. A piece without one is flat: its mesh is
//! the flat mesh of its outline and internal contours and its vertices lie on its 3D placement.
//! The flat pattern is the rest state, so a stored drape only supplies positions, never a rest
//! shape.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use glam::DVec3;
use seamwright_doc::cloth::{ClothKinds, ClothView};
use seamwright_doc::pattern::{PatternGeometry, PieceGeom, PieceView, Placement};
use seamwright_doc::{Document, ObjectId};

use crate::mesh::{MeshError, PieceMesh, PieceRings, mesh_rings, sampled_rings};
use crate::seams::edge_samples;

#[cfg(test)]
mod tests;

/// The mesh and the world positions of one piece.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::ObjectId;
/// use seamwright_sim::PieceCloth;
/// use seamwright_sim::mesh::PieceMesh;
///
/// let mesh = PieceMesh {
///     vertices: vec![DVec2::ZERO, DVec2::X, DVec2::Y],
///     triangles: vec![[0, 1, 2]],
///     boundary: 3,
/// };
/// let cloth = PieceCloth {
///     piece: ObjectId::from_raw(1).unwrap(),
///     mesh: Arc::new(mesh),
///     positions: vec![DVec3::ZERO; 3],
///     stored: None,
/// };
/// assert_eq!(cloth.positions.len(), cloth.mesh.vertices.len());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct PieceCloth {
    /// The piece the cloth belongs to.
    pub piece: ObjectId,
    /// The mesh, with its vertices in absolute pattern millimetres.
    pub mesh: Arc<PieceMesh>,
    /// The world position of each mesh vertex, millimetres.
    pub positions: Vec<DVec3>,
    /// The `sim.cloth` object that stores the drape, when it is stored.
    pub stored: Option<ObjectId>,
}

/// A cache of flat piece meshes by piece id.
///
/// Meshing is deterministic, so a piece whose sampled boundary and particle distance have not
/// changed keeps its mesh.
///
/// # Examples
///
/// ```
/// use seamwright_sim::FlatMeshes;
///
/// let meshes = FlatMeshes::new();
/// assert_eq!(format!("{meshes:?}"), format!("{:?}", FlatMeshes::default()));
/// ```
#[derive(Debug, Default)]
pub struct FlatMeshes {
    /// The sampled boundary, the particle distance in millimetres and the mesh built from them, by
    /// piece id.
    cache: HashMap<ObjectId, (PieceRings, f64, Arc<PieceMesh>)>,
}

impl FlatMeshes {
    /// An empty cache.
    ///
    /// # Examples
    ///
    /// ```
    /// let _meshes = seamwright_sim::FlatMeshes::new();
    /// ```
    pub fn new() -> FlatMeshes {
        FlatMeshes::default()
    }

    /// The flat mesh of `piece` at `particle_mm` millimetres, with the edges of `finer` sampled as
    /// [`sampled_rings`] samples them, reused while the piece's sampled boundary and the distance are
    /// unchanged.
    ///
    /// # Errors
    ///
    /// The errors of [`mesh_rings`].
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::Session;
    /// use seamwright_cmd::builtin::builtin_registry;
    /// use seamwright_doc::pattern::PatternGeometry;
    /// use std::sync::Arc;
    ///
    /// let mut session = Session::new(Arc::new(builtin_registry().unwrap()));
    /// session.add_document(session.new_editor(), None, Vec::new());
    /// let params = [("width", seamwright_doc::Value::mm(60.0)), ("height", seamwright_doc::Value::mm(40.0))]
    ///     .into_iter()
    ///     .map(|(name, value)| (seamwright_doc::ParamName::new(name).unwrap(), value))
    ///     .collect();
    /// let id = seamwright_cmd::CommandId::parse("pattern.create_rectangle").unwrap();
    /// session.run(&id, &params, None).unwrap();
    /// let document = session.active_document().unwrap().editor().document();
    /// let geometry = PatternGeometry::build(document);
    /// let mut meshes = seamwright_sim::FlatMeshes::new();
    /// let finer = std::collections::BTreeMap::new();
    /// let first = meshes.mesh(&geometry.pieces()[0], 20.0, &finer).unwrap();
    /// let second = meshes.mesh(&geometry.pieces()[0], 20.0, &finer).unwrap();
    /// assert!(std::sync::Arc::ptr_eq(&first, &second));
    /// ```
    pub fn mesh(
        &mut self,
        piece: &PieceGeom,
        particle_mm: f64,
        finer: &BTreeMap<ObjectId, f64>,
    ) -> Result<Arc<PieceMesh>, MeshError> {
        let rings = sampled_rings(piece, particle_mm, finer);
        if let Some((cached, distance, mesh)) = self.cache.get(&piece.id)
            && *cached == rings
            && *distance == particle_mm
        {
            return Ok(Arc::clone(mesh));
        }
        let mesh = Arc::new(mesh_rings(&rings, particle_mm)?);
        self.cache
            .insert(piece.id, (rings, particle_mm, Arc::clone(&mesh)));
        Ok(mesh)
    }
}

/// The world position, millimetres, of each vertex of `mesh` when the flat piece stands at
/// `placement`.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, DVec3};
/// use seamwright_doc::pattern::Placement;
/// use seamwright_sim::flat_positions;
/// use seamwright_sim::mesh::PieceMesh;
///
/// let mesh = PieceMesh { vertices: vec![DVec2::new(1.0, 2.0)], triangles: vec![], boundary: 1 };
/// let placement = Placement::new(DVec3::new(0.0, 0.0, 5.0), DVec3::ZERO);
/// assert_eq!(flat_positions(&mesh, &placement), vec![DVec3::new(1.0, 2.0, 5.0)]);
/// ```
pub fn flat_positions(mesh: &PieceMesh, placement: &Placement) -> Vec<DVec3> {
    mesh.vertices
        .iter()
        .map(|&vertex| placement.to_world(vertex))
        .collect()
}

/// The cloth of every piece of `geometry`, in geometry order.
///
/// A piece takes the first stored `sim.cloth` that reads and names it, with its stored mesh and
/// positions. Any other piece is flat: its mesh comes from `meshes` at the piece's own particle
/// distance, sampled finer on the edges that [`edge_samples`] names, and its positions from
/// [`flat_positions`] at its placement. A piece that fails to mesh is skipped with a warning.
///
/// # Examples
///
/// ```
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_sim::{FlatMeshes, piece_cloths};
///
/// let document = Document::new();
/// let geometry = PatternGeometry::build(&document);
/// assert!(piece_cloths(&document, &geometry, &mut FlatMeshes::new()).is_empty());
/// ```
pub fn piece_cloths(
    document: &Document,
    geometry: &PatternGeometry,
    meshes: &mut FlatMeshes,
) -> Vec<PieceCloth> {
    seamwright_prof::scope!(crate::prof::SIM, "sim.piece_cloths");
    let mut stored: HashMap<ObjectId, (ObjectId, ClothView)> = HashMap::new();
    for object in document.objects_of_kind(&ClothKinds::new().cloth) {
        if let Ok(view) = ClothView::read(object) {
            stored.entry(view.piece).or_insert((object.id(), view));
        }
    }
    let finer = edge_samples(document, geometry);
    let mut cloths = Vec::new();
    for piece in geometry.pieces() {
        if let Some((id, view)) = stored.remove(&piece.id) {
            cloths.push(PieceCloth {
                piece: piece.id,
                mesh: Arc::new(PieceMesh {
                    vertices: view.vertices,
                    triangles: view.triangles,
                    boundary: view.boundary,
                }),
                positions: view.positions,
                stored: Some(id),
            });
            continue;
        }
        let view = document
            .object(piece.id)
            .and_then(|object| PieceView::read(object).ok())
            .expect("a piece of the geometry is a readable piece object");
        let mesh = match meshes.mesh(piece, view.particle_distance_mm, &finer) {
            Ok(mesh) => mesh,
            Err(error) => {
                tracing::warn!(piece = piece.id.raw(), %error, "piece skipped: it does not mesh");
                continue;
            }
        };
        let positions = flat_positions(&mesh, &view.placement);
        cloths.push(PieceCloth {
            piece: piece.id,
            mesh,
            positions,
            stored: None,
        });
    }
    cloths
}
