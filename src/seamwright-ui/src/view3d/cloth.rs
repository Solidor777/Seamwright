// SPDX-License-Identifier: GPL-3.0-only
//! The cloth layer of the 3D view: the draw lists of the pieces and pins of the active document
//! and the ray picking over them.
//!
//! Every piece is cloth, flat at its 3D placement until a drape is stored. While a run is on the
//! positions of the run's latest snapshot replace the stored ones, so the view shows the running
//! cloth without the document changing. A pin is a sphere of `PIN_RADIUS_MM` at its held point.

use std::sync::Arc;

use super::grab::nearest_corner;
use glam::{DVec2, DVec3};
use seamwright_cmd::Selection;
use seamwright_doc::cloth::{ClothKinds, PinView};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::{Aabb3, Ray3, Solid, SolidShape};
use seamwright_render::view3d::{ClothHit, PIN_RADIUS_MM, SceneCloth, ScenePin, pick_cloth};
use seamwright_sim::mesh::PieceMesh;
use seamwright_sim::{FlatMeshes, Snapshot, piece_cloths};

/// One pin as picked: its id, its centre in world millimetres and its marker sphere.
type PinBody = (ObjectId, DVec3, Solid);

/// The draw lists of the last build, kept for picking, and the cache of flat piece meshes.
pub(crate) struct ClothLayer {
    /// The flat meshes of the pieces, reused while a piece's sampled boundary is unchanged.
    meshes: FlatMeshes,
    /// The last built cloths with the id of their piece.
    cloths: Vec<(ObjectId, SceneCloth)>,
    /// The meshes of the last built cloths, which give the pattern position of each vertex.
    meshes_built: Vec<(ObjectId, Arc<PieceMesh>)>,
    /// The last built pins.
    pins: Vec<PinBody>,
}

impl ClothLayer {
    /// A layer with nothing built.
    pub(crate) fn new() -> ClothLayer {
        ClothLayer {
            meshes: FlatMeshes::new(),
            cloths: Vec::new(),
            meshes_built: Vec::new(),
            pins: Vec::new(),
        }
    }

    /// The cloth and pin draw lists of `document`: the positions of `snapshot` for a piece the
    /// run holds, else the piece's stored or flat cloth. A cloth is drawn selected when the
    /// selection holds its piece and a pin when it holds the pin. The lists are kept for
    /// [`ClothLayer::pick`] and [`ClothLayer::hit`].
    pub(crate) fn build(
        &mut self,
        document: &Document,
        selection: &Selection,
        snapshot: Option<&Snapshot>,
    ) -> (Vec<SceneCloth>, Vec<ScenePin>) {
        let geometry = PatternGeometry::build(document);
        let built = piece_cloths(document, &geometry, &mut self.meshes);
        self.meshes_built = built
            .iter()
            .map(|cloth| (cloth.piece, Arc::clone(&cloth.mesh)))
            .collect();
        self.cloths = built
            .into_iter()
            .map(|cloth| {
                let running = snapshot
                    .and_then(|snapshot| snapshot.pieces.iter().find(|(id, _)| *id == cloth.piece))
                    .map(|(_, positions)| positions.clone());
                let scene = SceneCloth {
                    positions: running.unwrap_or(cloth.positions),
                    triangles: cloth.mesh.triangles.clone(),
                    selected: selection.contains(cloth.piece),
                };
                (cloth.piece, scene)
            })
            .collect();
        self.pins = document
            .objects_of_kind(&ClothKinds::new().pin)
            .filter_map(|object| {
                let held = PinView::read(object).ok()?.held;
                let marker = SolidShape::Sphere {
                    radius: PIN_RADIUS_MM,
                };
                let solid = Solid::new(marker, held, DVec3::ZERO, 1.0).ok()?;
                Some((object.id(), held, solid))
            })
            .collect();
        let pins = self
            .pins
            .iter()
            .map(|(id, at, _)| ScenePin {
                at: *at,
                selected: selection.contains(*id),
            })
            .collect();
        let cloths = self.cloths.iter().map(|(_, cloth)| cloth.clone()).collect();
        (cloths, pins)
    }

    /// The bounds, in world millimetres, of the drawn cloth of each piece of `pieces` that has
    /// one: the stored drape, else the flat cloth at the piece's placement.
    pub(crate) fn bounds(
        &mut self,
        document: &Document,
        pieces: &[ObjectId],
    ) -> Vec<(ObjectId, Aabb3)> {
        let geometry = PatternGeometry::build(document);
        piece_cloths(document, &geometry, &mut self.meshes)
            .into_iter()
            .filter(|cloth| pieces.contains(&cloth.piece))
            .filter_map(|cloth| {
                let first = *cloth.positions.first()?;
                let (min, max) = cloth
                    .positions
                    .iter()
                    .fold((first, first), |(low, high), at| {
                        (low.min(*at), high.max(*at))
                    });
                Some((cloth.piece, Aabb3 { min, max }))
            })
            .collect()
    }

    /// The nearest piece or pin under `ray` among the last built lists, with the ray parameter
    /// of the hit in millimetres. A pin wins a tie with the cloth it sits on.
    pub(crate) fn pick(&self, ray: &Ray3) -> Option<(ObjectId, f64)> {
        let cloth = self.hit(ray).map(|hit| (hit.piece, hit.distance));
        let pin = self
            .pins
            .iter()
            .filter_map(|(id, _, solid)| Some((*id, solid.ray_hit(ray)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match (cloth, pin) {
            (Some(cloth), Some(pin)) => Some(if cloth.1 < pin.1 { cloth } else { pin }),
            (cloth, pin) => pin.or(cloth),
        }
    }

    /// The corner indices of the triangle `hit` met and the vertex positions of its piece's last
    /// built cloth, in millimetres.
    pub(crate) fn triangle(&self, hit: &ClothHit) -> Option<([u32; 3], &[DVec3])> {
        let (_, cloth) = self.cloths.iter().find(|(id, _)| *id == hit.piece)?;
        Some((
            *cloth.triangles.get(hit.triangle)?,
            cloth.positions.as_slice(),
        ))
    }

    /// The mesh vertex of the triangle `hit` met that lies nearest the hit point: its position in
    /// the piece's pattern plane and its drawn position in the world, both in millimetres.
    pub(crate) fn nearest_vertex(&self, hit: &ClothHit) -> Option<(DVec2, DVec3)> {
        let (triangle, positions) = self.triangle(hit)?;
        let (_, mesh) = self.meshes_built.iter().find(|(id, _)| *id == hit.piece)?;
        let vertex = nearest_corner(hit.point, triangle, positions) as usize;
        Some((*mesh.vertices.get(vertex)?, positions[vertex]))
    }

    /// The nearest cloth triangle under `ray` among the last built cloths, from either side.
    /// Algorithm: Moller and Trumbore 1997, "Fast, minimum storage ray-triangle intersection",
    /// through `pick_cloth`.
    pub(crate) fn hit(&self, ray: &Ray3) -> Option<ClothHit> {
        let cloths: Vec<_> = self
            .cloths
            .iter()
            .map(|(id, cloth)| (*id, cloth.positions.as_slice(), cloth.triangles.as_slice()))
            .collect();
        pick_cloth(&cloths, ray)
    }
}
