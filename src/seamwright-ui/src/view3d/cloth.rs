// SPDX-License-Identifier: GPL-3.0-only
//! The cloth layer of the 3D view: the draw lists of the pieces, pins and seams of the active
//! document and the picking over them.
//!
//! Every piece is cloth, flat at its 3D placement until a drape is stored. While a run is on the
//! positions of the run's latest snapshot replace the stored ones, so the view shows the running
//! cloth without the document changing. A pin is a sphere of `PIN_RADIUS_MM` at its place, joined
//! by a line to the cloth spot it holds.
//!
//! A seam is a line along each of its sides, `SEAM_LIFT_MM` off each face of the cloth, straight
//! between the places of its ties.
//!
//! A drawn cloth shares its data: its positions are the snapshot's or the layer's piece cloths',
//! its triangles the mesh's, each behind an `Arc`, so building the lists copies no vertex. Each
//! part carries a change number from `next_number` that stays the same while the data does.

use std::sync::Arc;

use super::next_number;
use crate::canvas::{CanvasSettings, palette_of};
use crate::prof::UI;
use glam::{DVec2, DVec3};
use seamwright_cmd::Selection;
use seamwright_doc::pattern::{PatternGeometry, PieceView, SideGeom};
use seamwright_doc::sewing::SeamView;
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::{Aabb3, Ray3, Solid, SolidShape};
use seamwright_render::canvas::{CanvasPalette, seam_colour};
use seamwright_render::view3d::{
    Camera, ClothHit, PIN_COLOUR, PIN_RADIUS_MM, SELECTED_COLOUR, SceneCloth, SceneLine, ScenePin,
    ScreenRect, cloth_in_rect, pick, pick_cloth,
};
use seamwright_sim::mesh::PieceMesh;
use seamwright_sim::{
    ClothSpotOn, FlatMeshes, PieceCloth, Snapshot, cloth_point, locate, piece_cloths, pin_places,
    seam_places,
};

/// How far `ClothLayer::spot_inside` goes from a point of the cloth towards the centre of its
/// triangle, as a fraction of that distance. In a 20 mm mesh it moves the place under 0.02 mm.
const INTO_TRIANGLE: f64 = 1.0e-3;

/// How far off each face of the cloth a seam's line lies, in millimetres, so that the depth test
/// does not hide it.
const SEAM_LIFT_MM: f64 = 0.5;

/// How near the pointer a seam's line passes on screen to be hit, in points.
const SEAM_REACH_PT: f64 = 6.0;

/// How far a seam's line may lie behind the nearest cloth or solid on the pointer ray and still be
/// hit, in millimetres.
const SEAM_BEHIND_MM: f64 = 5.0;

/// The colour of a pin's line, as red, green, blue and alpha in [0, 1].
pub(crate) const PIN_LINE_COLOUR: [f32; 4] = opaque(PIN_COLOUR);

/// The colour `rgb`, fully opaque.
const fn opaque(rgb: [f32; 3]) -> [f32; 4] {
    [rgb[0], rgb[1], rgb[2], 1.0]
}

/// What the lines of the seams look like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SeamLook {
    /// Whether the lines are drawn and can be picked.
    show: bool,
    /// The difference in length between a seam's sides above which it takes the warning colour,
    /// in millimetres, or `None` when lengths are not checked.
    check_mm: Option<f64>,
    /// Whether the window has the dark theme.
    dark: bool,
}

impl SeamLook {
    /// The look that `settings` give in a window of the dark theme (`dark`) or the light one.
    pub(crate) fn of(settings: &CanvasSettings, dark: bool) -> SeamLook {
        SeamLook {
            show: settings.show_seams,
            check_mm: settings.seam_check_mm(),
            dark,
        }
    }
}

/// One seam as the layer draws it.
struct LaidSeam {
    /// The seam object.
    seam: ObjectId,
    /// Whether the seam is locked, so that a click does not select it.
    locked: bool,
    /// The difference in length between the two sides, in millimetres.
    difference_mm: f64,
    /// The ties of each side in walking order: the share of the side's length at the tie, from 0
    /// to 1, and the spot of cloth it holds.
    sides: [Vec<(f64, ClothSpotOn)>; 2],
    /// The line of each side along each face of the cloth at the last build, one point per tie,
    /// in world millimetres.
    faces: [[Vec<DVec3>; 2]; 2],
}

/// The seams of `document` over the piece cloths `pieces`, their lines not yet laid.
fn read_seams(
    document: &Document,
    geometry: &PatternGeometry,
    pieces: &[PieceCloth],
) -> Vec<LaidSeam> {
    seam_places(document, geometry, pieces)
        .into_iter()
        .filter_map(|places| {
            let view = SeamView::read(document.object(places.seam)?).ok()?;
            let [a_mm, b_mm] = view.lengths_mm(geometry)?;
            let [a, b] = &view.sides;
            let walks = [SideGeom::read(geometry, a)?, SideGeom::read(geometry, b)?];
            let sides = [0, 1].map(|side| {
                let spots = &places.sides[side];
                spots
                    .iter()
                    .enumerate()
                    .filter_map(|(tie, spot)| {
                        // The end ties are at the ends of the side. On a side that goes all
                        // round a contour they share one point, which gives one share alone.
                        let share = if tie == 0 {
                            0.0
                        } else if tie + 1 == spots.len() {
                            1.0
                        } else {
                            let mesh = &pieces.iter().find(|p| p.piece == spot.piece)?.mesh;
                            let [a, b, c] = spot.corners.map(|v| mesh.vertices[v as usize]);
                            let at = a * spot.weights.x + b * spot.weights.y + c * spot.weights.z;
                            walks[side].closest(at).0
                        };
                        Some((share, *spot))
                    })
                    .collect()
            });
            Some(LaidSeam {
                seam: places.seam,
                locked: view.locked,
                difference_mm: (a_mm - b_mm).abs(),
                sides,
                faces: Default::default(),
            })
        })
        .collect()
}

/// One pin as picked: its id, its place in world millimetres and its marker sphere.
type PinBody = (ObjectId, DVec3, Solid);

/// The positions a cloth is drawn at, world millimetres, shared with what holds them.
enum DrawnPositions {
    /// The positions of the piece at this index of the snapshot's pieces.
    Snapshot(Arc<Snapshot>, usize),
    /// The positions the piece cloth at this index holds: the stored drape or the flat cloth.
    Stored(Arc<Vec<PieceCloth>>, usize),
}

impl AsRef<[DVec3]> for DrawnPositions {
    fn as_ref(&self) -> &[DVec3] {
        match self {
            DrawnPositions::Snapshot(snapshot, index) => &snapshot.pieces[*index].1,
            DrawnPositions::Stored(pieces, index) => &pieces[*index].positions,
        }
    }
}

/// The triangles of a piece's mesh, shared with the mesh.
struct MeshTriangles(Arc<PieceMesh>);

impl AsRef<[[u32; 3]]> for MeshTriangles {
    fn as_ref(&self) -> &[[u32; 3]] {
        &self.0.triangles
    }
}

/// The draw lists of the last build, kept for picking, the piece cloths they were built from and
/// the cache of flat piece meshes.
pub(crate) struct ClothLayer {
    /// The flat meshes of the pieces, reused while a piece's sampled boundary is unchanged.
    meshes: FlatMeshes,
    /// The raw document handle and the document revision `pieces` was built from, or `None`
    /// before the first build.
    built_from: Option<(u64, u64)>,
    /// The cloth of every piece of that document at that revision, in the order drawn.
    pieces: Arc<Vec<PieceCloth>>,
    /// The change number of the mesh of each cloth of `pieces`, in the same order.
    mesh_changes: Vec<u64>,
    /// The snapshot the last build drew running cloth from.
    source: Option<Arc<Snapshot>>,
    /// The change number of the drawn positions: a new one for new `pieces` and for another
    /// `source`.
    positions_change: u64,
    /// The last built cloths with the id of their piece, in the order of `pieces`.
    cloths: Vec<(ObjectId, SceneCloth)>,
    /// The last built pins.
    pins: Vec<PinBody>,
    /// The seams of `pieces`, with the lines of the last build.
    seams: Vec<LaidSeam>,
    /// Whether the last build drew the lines of the seams.
    seams_shown: bool,
    /// The pieces of `pieces` that are locked.
    locked: Vec<ObjectId>,
}

impl ClothLayer {
    /// A layer with nothing built.
    pub(crate) fn new() -> ClothLayer {
        ClothLayer {
            meshes: FlatMeshes::new(),
            built_from: None,
            pieces: Arc::new(Vec::new()),
            mesh_changes: Vec::new(),
            source: None,
            positions_change: 0,
            cloths: Vec::new(),
            pins: Vec::new(),
            seams: Vec::new(),
            seams_shown: false,
            locked: Vec::new(),
        }
    }

    /// The mesh of the last built cloth of `piece`, which gives the pattern position of each
    /// vertex.
    fn mesh_of(&self, piece: ObjectId) -> Option<&PieceMesh> {
        let cloth = self.pieces.iter().find(|cloth| cloth.piece == piece)?;
        Some(&cloth.mesh)
    }

    /// The cloth, pin and line draw lists of `document`, the document of the raw handle
    /// `handle`: the positions of `snapshot` for a piece the run holds when they number the piece's mesh
    /// vertices, else the piece's stored or flat cloth. A snapshot of another mesh (a run that
    /// started before an edit changed the mesh) is never drawn or indexed against this mesh. A
    /// cloth is drawn selected when the selection holds its piece and a pin when it holds the
    /// pin. Each pin is drawn at its place over the cloths drawn, on the side of its target that
    /// `snapshot` keeps for it, with a line from the cloth spot it holds to its place. When `look`
    /// shows them, each side of each seam has a line along each face of the drawn cloth, in the
    /// selection colour for a selected seam, else in the warning colour when the lengths of its
    /// sides differ by more than the checked difference, else in the seam's own colour. The lists
    /// are kept for [`ClothLayer::pick`], [`ClothLayer::pick_click`] and [`ClothLayer::hit`].
    ///
    /// The piece cloths are built once per handle and document revision and no position or
    /// triangle is copied. A mesh keeps its change number while the piece keeps its mesh; the
    /// positions take a new one when the piece cloths are built and when `snapshot` is another
    /// snapshot than the last build's.
    pub(crate) fn build(
        &mut self,
        (handle, document): (u64, &Document),
        selection: &Selection,
        snapshot: Option<&Arc<Snapshot>>,
        look: SeamLook,
    ) -> (Vec<SceneCloth>, Vec<ScenePin>, Vec<SceneLine>) {
        seamwright_prof::scope!(UI, "view3d.cloth_build");
        let from = (handle, document.revision());
        let rebuilt = (self.built_from != Some(from)).then(|| {
            let geometry = {
                seamwright_prof::scope!(UI, "view3d.geometry");
                PatternGeometry::build(document)
            };
            let pieces = piece_cloths(document, &geometry, &mut self.meshes);
            let seams = read_seams(document, &geometry, &pieces);
            (pieces, seams)
        });
        let cloths = {
            seamwright_prof::scope!(UI, "view3d.cloth_lists");
            if let Some((pieces, seams)) = rebuilt {
                self.seams = seams;
                self.mesh_changes = pieces
                    .iter()
                    .map(|cloth| {
                        let kept = self.pieces.iter().position(|old| {
                            old.piece == cloth.piece && Arc::ptr_eq(&old.mesh, &cloth.mesh)
                        });
                        kept.map_or_else(next_number, |index| self.mesh_changes[index])
                    })
                    .collect();
                self.locked = pieces
                    .iter()
                    .filter(|cloth| {
                        document
                            .object(cloth.piece)
                            .and_then(|object| PieceView::read(object).ok())
                            .is_some_and(|view| view.locked)
                    })
                    .map(|cloth| cloth.piece)
                    .collect();
                self.pieces = Arc::new(pieces);
                self.positions_change = next_number();
                self.built_from = Some(from);
            }
            let same_source = match (&self.source, snapshot) {
                (Some(held), Some(given)) => Arc::ptr_eq(held, given),
                (None, None) => true,
                _ => false,
            };
            if !same_source {
                self.source = snapshot.cloned();
                self.positions_change = next_number();
            }
            self.cloths = self
                .pieces
                .iter()
                .enumerate()
                .map(|(index, cloth)| {
                    let running = snapshot.and_then(|snapshot| {
                        let at = snapshot
                            .pieces
                            .iter()
                            .position(|(id, _)| *id == cloth.piece)?;
                        (snapshot.pieces[at].1.len() == cloth.positions.len())
                            .then(|| DrawnPositions::Snapshot(Arc::clone(snapshot), at))
                    });
                    let positions = running
                        .unwrap_or_else(|| DrawnPositions::Stored(Arc::clone(&self.pieces), index));
                    let scene = SceneCloth {
                        positions: Arc::new(positions),
                        positions_change: self.positions_change,
                        triangles: Arc::new(MeshTriangles(Arc::clone(&cloth.mesh))),
                        mesh_change: self.mesh_changes[index],
                        selected: selection.contains(cloth.piece),
                    };
                    (cloth.piece, scene)
                })
                .collect();
            self.cloths
                .iter()
                .map(|(_, cloth)| cloth.clone())
                .collect::<Vec<_>>()
        };
        let (pins, mut lines) = {
            seamwright_prof::scope!(UI, "view3d.pin_places");
            let drawn: Vec<&[DVec3]> = self
                .cloths
                .iter()
                .map(|(_, cloth)| cloth.positions())
                .collect();
            let sides = snapshot.map(|snapshot| snapshot.pin_sides.as_slice());
            let places = pin_places(document, &self.pieces, &drawn, sides);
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
                    colour: PIN_LINE_COLOUR,
                })
                .collect::<Vec<_>>();
            (pins, lines)
        };
        self.lay_seams(selection, look, &mut lines);
        (cloths, pins, lines)
    }

    /// Lays the lines of the seams over the drawn cloths and, when `look` shows them, adds them
    /// to `lines`.
    fn lay_seams(&mut self, selection: &Selection, look: SeamLook, lines: &mut Vec<SceneLine>) {
        seamwright_prof::scope!(UI, "view3d.seam_lines");
        self.seams_shown = look.show;
        let palette: CanvasPalette = palette_of(look.dark);
        let cloths = &self.cloths;
        for seam in &mut self.seams {
            seam.faces = [0, 1].map(|side| {
                [SEAM_LIFT_MM, -SEAM_LIFT_MM].map(|lift| {
                    seam.sides[side]
                        .iter()
                        .filter_map(|(_, spot)| {
                            let (_, cloth) = cloths.iter().find(|(id, _)| *id == spot.piece)?;
                            let positions = cloth.positions();
                            let corners = spot.corners.map(|v| positions[v as usize]);
                            Some(cloth_point(corners, spot.weights, lift))
                        })
                        .collect()
                })
            });
            if !look.show {
                continue;
            }
            let colour = if selection.contains(seam.seam) {
                opaque(SELECTED_COLOUR)
            } else if look.check_mm.is_some_and(|most| seam.difference_mm > most) {
                palette.warning.0.map(|c| f32::from(c) / 255.0)
            } else {
                seam_colour(seam.seam, &palette)
            };
            for face in seam.faces.iter().flatten() {
                lines.extend(face.windows(2).map(|ends| SceneLine {
                    from: ends[0],
                    to: ends[1],
                    colour,
                }));
            }
        }
    }

    /// The world position, in millimetres, on the last built line of side `side` of `seam` at
    /// `share` of the side's length, on the face of the cloth that is nearer along `view`, the
    /// direction the camera looks. `None` when the layer has no such seam or side.
    pub(crate) fn seam_spot(
        &self,
        seam: ObjectId,
        side: usize,
        share: f64,
        view: DVec3,
    ) -> Option<DVec3> {
        let seam = self.seams.iter().find(|laid| laid.seam == seam)?;
        let ties = seam.sides.get(side)?;
        let next = ties.iter().position(|(at, _)| *at >= share)?.max(1);
        let ((from, _), (to, _)) = (ties.get(next - 1)?, ties.get(next)?);
        let along = if to > from {
            ((share - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        seam.faces[side]
            .iter()
            .filter_map(|face| Some(face.get(next - 1)?.lerp(*face.get(next)?, along)))
            .min_by(|a, b| a.dot(view).total_cmp(&b.dot(view)))
    }

    /// What a click at `pointer` (points from the top-left corner of a view of size `viewport`)
    /// selects: a pin under it, else a seam, else the nearest unlocked piece or primitive of
    /// `pickable`. `solids` are all primitives, locked ones included, which can hide a seam.
    pub(crate) fn pick_click(
        &self,
        pickable: &[(ObjectId, Solid)],
        solids: &[(ObjectId, Solid)],
        camera: &Camera,
        viewport: DVec2,
        pointer: DVec2,
    ) -> Option<ObjectId> {
        let ray = camera.ray(pointer, viewport);
        let nearest = self.pick_nearest(pickable, &ray, true).map(|(id, _)| id);
        self.pin_or_seam_over(nearest, solids, camera, viewport, pointer)
    }

    /// What `pointer` is on, `nearest` being the nearest piece, primitive or pin under it: that
    /// pin, else a seam in reach, else `nearest`.
    pub(crate) fn pin_or_seam_over(
        &self,
        nearest: Option<ObjectId>,
        solids: &[(ObjectId, Solid)],
        camera: &Camera,
        viewport: DVec2,
        pointer: DVec2,
    ) -> Option<ObjectId> {
        if nearest.is_some_and(|id| self.pins.iter().any(|(pin, ..)| *pin == id)) {
            return nearest;
        }
        self.seam_at(solids, camera, viewport, pointer).or(nearest)
    }

    /// Whether the last build holds the seam `id`.
    pub(crate) fn is_seam(&self, id: ObjectId) -> bool {
        self.seams.iter().any(|seam| seam.seam == id)
    }

    /// The unlocked seam whose line passes nearest `pointer` on screen, within `SEAM_REACH_PT`,
    /// no more than `SEAM_BEHIND_MM` behind the nearest cloth or solid on the pointer ray. No
    /// seam is hit while the lines are not drawn.
    fn seam_at(
        &self,
        solids: &[(ObjectId, Solid)],
        camera: &Camera,
        viewport: DVec2,
        pointer: DVec2,
    ) -> Option<ObjectId> {
        if !self.seams_shown {
            return None;
        }
        let ray = camera.ray(pointer, viewport);
        let front = self
            .pick_nearest(solids, &ray, false)
            .map_or(f64::INFINITY, |(_, distance)| distance);
        self.seams
            .iter()
            .filter(|seam| !seam.locked)
            .flat_map(|seam| {
                let faces = seam.faces.iter().flatten();
                faces.flat_map(|face| face.windows(2).map(|ends| (seam.seam, ends[0], ends[1])))
            })
            .filter_map(|(seam, from, to)| {
                let a = camera.project(from, viewport)?;
                let along = camera.project(to, viewport)? - a;
                let t = ((pointer - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                let t = if t.is_finite() { t } else { 0.0 };
                let off = pointer.distance(a + along * t);
                let depth = (from.lerp(to, t) - ray.origin).dot(ray.dir);
                (off <= SEAM_REACH_PT && depth <= front + SEAM_BEHIND_MM).then_some((seam, off))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(seam, _)| seam)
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

    /// The unlocked pieces whose last built cloth has a part inside or crossing `rect` (points
    /// from the top-left corner of a view of size `viewport`), in the order of the cloths. A pin
    /// is never taken.
    pub(crate) fn boxed(
        &self,
        camera: &Camera,
        viewport: DVec2,
        rect: ScreenRect,
    ) -> Vec<ObjectId> {
        self.cloths
            .iter()
            .filter(|(id, _)| !self.locked.contains(id))
            .filter(|(_, cloth)| {
                cloth_in_rect(cloth.positions(), cloth.triangles(), camera, viewport, rect)
            })
            .map(|(id, _)| *id)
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
        Some((*cloth.triangles().get(hit.triangle)?, cloth.positions()))
    }

    /// The drawn position, in world millimetres, of the cloth of `piece` at the pattern point
    /// `anchor`, the point a pin anchored there holds (`locate`); `None` when the piece has no
    /// built cloth.
    pub(crate) fn spot(&self, piece: ObjectId, anchor: DVec2) -> Option<DVec3> {
        let (corners, weights) = self.located(piece, anchor)?;
        Some(cloth_point(corners, weights, 0.0))
    }

    /// The drawn corners, in world millimetres, of the mesh triangle of `piece` that holds the
    /// pattern point `anchor`, and the barycentric weights of that point in it.
    fn located(&self, piece: ObjectId, anchor: DVec2) -> Option<([DVec3; 3], DVec3)> {
        let mesh = self.mesh_of(piece)?;
        let (_, cloth) = self.cloths.iter().find(|(id, _)| *id == piece)?;
        let (corners, weights) = locate(mesh, anchor);
        let positions = cloth.positions();
        Some((corners.map(|corner| positions[corner as usize]), weights))
    }

    /// The drawn place, in world millimetres, just inside the cloth at the point
    /// [`ClothLayer::spot`] gives: `INTO_TRIANGLE` of the way to the centre of its triangle. A ray
    /// to a point on the edge of the cloth can miss every triangle by rounding; a ray to this place
    /// meets its triangle. `None` when the piece has no built cloth.
    pub(crate) fn spot_inside(&self, piece: ObjectId, anchor: DVec2) -> Option<DVec3> {
        let (corners, weights) = self.located(piece, anchor)?;
        let centre = corners.iter().sum::<DVec3>() / 3.0;
        Some(cloth_point(corners, weights, 0.0).lerp(centre, INTO_TRIANGLE))
    }

    /// The pattern point under `hit`: the hit point's barycentric weights in the hit triangle,
    /// applied to the pattern positions of the triangle's corners, in millimetres.
    /// Source: Ericson 2005, "Real-Time Collision Detection", section 3.4 (barycentric
    /// coordinates).
    pub(crate) fn pattern_point(&self, hit: &ClothHit) -> Option<DVec2> {
        let (triangle, positions) = self.triangle(hit)?;
        let mesh = self.mesh_of(hit.piece)?;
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
            .map(|(id, cloth)| (*id, cloth.positions(), cloth.triangles()))
            .collect();
        pick_cloth(&cloths, ray)
    }
}
