// SPDX-License-Identifier: GPL-3.0-only
//! The cloth layer of the 3D view: the draw lists of the pieces and pins of the active document
//! and the ray picking over them.
//!
//! Every piece is cloth, flat at its 3D placement until a drape is stored. While a run is on the
//! positions of the run's latest snapshot replace the stored ones, so the view shows the running
//! cloth without the document changing. A pin is a sphere of `PIN_RADIUS_MM` at its place, joined
//! by a line to the cloth spot it holds.

use std::sync::Arc;

use super::grab::nearest_corner;
use crate::prof::UI;
use glam::{DVec2, DVec3};
use seamwright_cmd::Selection;
use seamwright_doc::pattern::{PatternGeometry, PieceView};
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::{Aabb3, Ray3, Solid, SolidShape};
use seamwright_render::view3d::{
    ClothHit, PIN_RADIUS_MM, SceneCloth, SceneLine, ScenePin, pick, pick_cloth,
};
use seamwright_sim::mesh::PieceMesh;
use seamwright_sim::{FlatMeshes, Snapshot, piece_cloths, pin_places};

/// How far `ClothLayer::spot_inside` goes from a vertex towards the centre of a triangle at it, as
/// a fraction of that distance. A tenth keeps the vertex the nearest corner of the triangle.
const INTO_TRIANGLE: f64 = 0.1;

/// One pin as picked: its id, its place in world millimetres and its marker sphere.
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
    /// The pieces of the last built cloths that are locked.
    locked: Vec<ObjectId>,
}

impl ClothLayer {
    /// A layer with nothing built.
    pub(crate) fn new() -> ClothLayer {
        ClothLayer {
            meshes: FlatMeshes::new(),
            cloths: Vec::new(),
            meshes_built: Vec::new(),
            pins: Vec::new(),
            locked: Vec::new(),
        }
    }

    /// The cloth and pin draw lists of `document`: the positions of `snapshot` for a piece the
    /// run holds when they number the piece's mesh vertices, else the piece's stored or flat
    /// cloth. A snapshot of another mesh (a run that started before an edit changed the mesh) is
    /// never drawn or indexed against this mesh. A cloth is drawn selected when the
    /// selection holds its piece and a pin when it holds the pin. Each pin is drawn at its place
    /// over the cloths drawn, with a line from the cloth spot it holds to its place. The lists are
    /// kept for [`ClothLayer::pick`] and [`ClothLayer::hit`].
    pub(crate) fn build(
        &mut self,
        document: &Document,
        selection: &Selection,
        snapshot: Option<&Snapshot>,
    ) -> (Vec<SceneCloth>, Vec<ScenePin>, Vec<SceneLine>) {
        seamwright_prof::scope!(UI, "view3d.cloth_build");
        let geometry = {
            seamwright_prof::scope!(UI, "view3d.geometry");
            PatternGeometry::build(document)
        };
        let built = piece_cloths(document, &geometry, &mut self.meshes);
        let (drawn, cloths) = {
            seamwright_prof::scope!(UI, "view3d.cloth_lists");
            self.meshes_built = built
                .iter()
                .map(|cloth| (cloth.piece, Arc::clone(&cloth.mesh)))
                .collect();
            self.locked = built
                .iter()
                .filter(|cloth| {
                    document
                        .object(cloth.piece)
                        .and_then(|object| PieceView::read(object).ok())
                        .is_some_and(|view| view.locked)
                })
                .map(|cloth| cloth.piece)
                .collect();
            let drawn: Vec<_> = built
                .into_iter()
                .map(|mut cloth| {
                    let running = snapshot
                        .and_then(|snapshot| {
                            snapshot.pieces.iter().find(|(id, _)| *id == cloth.piece)
                        })
                        .filter(|(_, positions)| positions.len() == cloth.positions.len())
                        .map(|(_, positions)| positions.clone());
                    if let Some(positions) = running {
                        cloth.positions = positions;
                    }
                    cloth
                })
                .collect();
            self.cloths = drawn
                .iter()
                .map(|cloth| {
                    let scene = SceneCloth {
                        positions: cloth.positions.clone(),
                        triangles: cloth.mesh.triangles.clone(),
                        selected: selection.contains(cloth.piece),
                    };
                    (cloth.piece, scene)
                })
                .collect();
            let cloths = self.cloths.iter().map(|(_, cloth)| cloth.clone()).collect();
            (drawn, cloths)
        };
        let (pins, lines) = {
            seamwright_prof::scope!(UI, "view3d.pin_places");
            let places = pin_places(document, &drawn);
            self.pins = places
                .iter()
                .filter_map(|placed| {
                    let marker = SolidShape::Sphere {
                        radius: PIN_RADIUS_MM,
                    };
                    let solid = Solid::new(marker, placed.place, DVec3::ZERO, 1.0).ok()?;
                    Some((placed.pin, placed.place, solid))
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
            let lines = places
                .iter()
                .map(|placed| SceneLine {
                    from: placed.spot,
                    to: placed.place,
                })
                .collect();
            (pins, lines)
        };
        (cloths, pins, lines)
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
    /// of the hit in millimetres. A pin wins a tie with the cloth it sits on. A locked piece is
    /// skipped when `unlocked_only` is set; a pin is never skipped.
    pub(crate) fn pick(&self, ray: &Ray3, unlocked_only: bool) -> Option<(ObjectId, f64)> {
        let cloth = self
            .hit(ray, unlocked_only)
            .map(|hit| (hit.piece, hit.distance));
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

    /// The drawn position, in world millimetres, of the vertex of the last built mesh of `piece`
    /// whose pattern position is nearest `anchor`; `None` when the piece has no built cloth.
    pub(crate) fn spot(&self, piece: ObjectId, anchor: DVec2) -> Option<DVec3> {
        let (_, mesh) = self.meshes_built.iter().find(|(id, _)| *id == piece)?;
        let (_, cloth) = self.cloths.iter().find(|(id, _)| *id == piece)?;
        let vertex = (0..mesh.vertices.len()).min_by(|a, b| {
            let (da, db) = (
                mesh.vertices[*a].distance(anchor),
                mesh.vertices[*b].distance(anchor),
            );
            da.total_cmp(&db)
        })?;
        cloth.positions.get(vertex).copied()
    }

    /// The drawn place, in world millimetres, just inside the cloth at the vertex
    /// [`ClothLayer::spot`] gives: `INTO_TRIANGLE` of the way to the centre of the first triangle
    /// at that vertex. A ray to a vertex on the edge of the cloth can miss every triangle by
    /// rounding; a ray to this place meets its triangle. `None` when the piece has no built cloth.
    pub(crate) fn spot_inside(&self, piece: ObjectId, anchor: DVec2) -> Option<DVec3> {
        let spot = self.spot(piece, anchor)?;
        let (_, cloth) = self.cloths.iter().find(|(id, _)| *id == piece)?;
        let corners = cloth
            .triangles
            .iter()
            .map(|triangle| triangle.map(|corner| cloth.positions[corner as usize]))
            .find(|corners| corners.contains(&spot))?;
        Some(spot.lerp(corners.iter().sum::<DVec3>() / 3.0, INTO_TRIANGLE))
    }

    /// The pattern point under `hit`: the hit point's barycentric weights in the hit triangle,
    /// applied to the pattern positions of the triangle's corners, in millimetres.
    /// Source: Ericson 2005, "Real-Time Collision Detection", section 3.4 (barycentric
    /// coordinates).
    pub(crate) fn pattern_point(&self, hit: &ClothHit) -> Option<DVec2> {
        let (triangle, positions) = self.triangle(hit)?;
        let (_, mesh) = self.meshes_built.iter().find(|(id, _)| *id == hit.piece)?;
        let [a, b, c] = triangle.map(|corner| positions[corner as usize]);
        let (ab, ac, ap) = (b - a, c - a, hit.point - a);
        let (d00, d01, d11) = (ab.dot(ab), ab.dot(ac), ac.dot(ac));
        let (d20, d21) = (ap.dot(ab), ap.dot(ac));
        let denominator = d00 * d11 - d01 * d01;
        let v = (d11 * d20 - d01 * d21) / denominator;
        let w = (d00 * d21 - d01 * d20) / denominator;
        let [pa, pb, pc] = triangle.map(|corner| mesh.vertices[corner as usize]);
        Some(pa * (1.0 - v - w) + pb * v + pc * w)
    }

    /// The nearest primitive of `solids`, piece or pin under `ray`, with the ray parameter of
    /// the hit in millimetres: the smaller parameter wins, and a primitive wins a tie. A locked
    /// piece is skipped when `unlocked_only` is set.
    pub(crate) fn pick_nearest(
        &self,
        solids: &[(ObjectId, Solid)],
        ray: &Ray3,
        unlocked_only: bool,
    ) -> Option<(ObjectId, f64)> {
        seamwright_prof::scope!(UI, "view3d.pick");
        let primitive = pick(solids, ray).and_then(|id| {
            let (_, solid) = solids.iter().find(|(other, _)| *other == id)?;
            Some((id, solid.ray_hit(ray)?))
        });
        match (primitive, self.pick(ray, unlocked_only)) {
            (Some(primitive), Some(other)) => Some(if other.1 < primitive.1 {
                other
            } else {
                primitive
            }),
            (primitive, other) => primitive.or(other),
        }
    }

    /// The cloth triangle a grab along `ray` takes hold of: the nearest hit among the primitives
    /// of `solids`, the pins and the cloths must be a cloth, so a primitive or a pin in front of
    /// the cloth blocks the grab.
    pub(crate) fn grab_hit(&self, solids: &[(ObjectId, Solid)], ray: &Ray3) -> Option<ClothHit> {
        let (nearest, _) = self.pick_nearest(solids, ray, false)?;
        let hit = self.hit(ray, false)?;
        (hit.piece == nearest).then_some(hit)
    }

    /// The nearest cloth triangle under `ray` among the last built cloths, from either side; a
    /// locked piece is skipped when `unlocked_only` is set.
    /// Algorithm: Moller and Trumbore 1997, "Fast, minimum storage ray-triangle intersection",
    /// through `pick_cloth`.
    pub(crate) fn hit(&self, ray: &Ray3, unlocked_only: bool) -> Option<ClothHit> {
        seamwright_prof::scope!(UI, "view3d.pick_cloth");
        let cloths: Vec<_> = self
            .cloths
            .iter()
            .filter(|(id, _)| !(unlocked_only && self.locked.contains(id)))
            .map(|(id, cloth)| (*id, cloth.positions.as_slice(), cloth.triangles.as_slice()))
            .collect();
        pick_cloth(&cloths, ray)
    }
}
