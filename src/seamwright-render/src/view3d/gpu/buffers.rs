// SPDX-License-Identifier: GPL-3.0-only
//! The buffers of a prepared 3D scene and the preparer that fills them.
//!
//! A [`SceneBuffers`] set holds the large GPU buffers of one scene: the faces or the edges of
//! the solids and, per cloth, one vertex buffer with a triangle index buffer and an edge index
//! buffer. A [`ScenePreparer`] brings a set up to a scene, writing only the parts whose change
//! numbers differ from the ones the set holds. A set is shared behind an `Arc`: whoever draws a
//! set holds it, and the preparer writes a set only while nothing else holds it, so a set that is
//! being drawn is never written.
//!
//! A cloth is drawn indexed. Each mesh vertex is written once, 28 bytes (position and normal as
//! 3 x f32, colour as 4 x u8); the index buffers name the corners of the triangles and the ends
//! of their edges as `u32`. Native endianness, no padding. A vertex normal is the normalised sum
//! of the cross products of the triangles around it, which weights each triangle by its area
//! (Max 1999, "Weights for computing vertex normals from facet normals").
//!
//! The vertex bytes are computed in tasks on the worker pool: the triangle normals, then the
//! vertices, each task writing only its own slots, and the cloths side by side. Every sum is
//! added in one fixed order, so the bytes do not depend on the number of workers.

use std::sync::Arc;

use glam::DVec3;
use rayon::prelude::*;
use seamwright_doc::view::DisplayMode;

use super::{
    CLOTH_COLOUR, FLAT_STRIDE, SOLID_STRIDE, SceneCloth, View3dScene, colour_bytes, narrow,
    pick_colour, solid_bytes, solid_meshes, wire_bytes,
};
use crate::canvas::gpu::GrowBuffer;

#[cfg(test)]
mod tests;

/// The bytes of one index.
const INDEX_STRIDE: u64 = 4;

/// The fewest triangles or vertices one task of the cloth vertex loop gets.
const ITEMS_PER_TASK: usize = 1024;

/// The triangles around each vertex of a mesh.
#[derive(Debug)]
struct VertexTriangles {
    /// For vertex `v`, `triangles[start[v]..start[v + 1]]` are its entries. One item more than
    /// the mesh has vertices.
    start: Vec<u32>,
    /// One entry per triangle corner, the index of the triangle, grouped by the corner's vertex
    /// and in triangle order within a vertex. A triangle with a repeated corner is listed once
    /// per corner.
    triangles: Vec<u32>,
}

/// The triangles around each of the `vertex_count` vertices of `triangles`, by a counting sort
/// of the corners.
fn vertex_triangles(vertex_count: usize, triangles: &[[u32; 3]]) -> VertexTriangles {
    let mut start = vec![0_u32; vertex_count + 1];
    for corner in triangles.iter().flatten() {
        start[*corner as usize + 1] += 1;
    }
    for vertex in 0..vertex_count {
        start[vertex + 1] += start[vertex];
    }
    let mut next = start.clone();
    let mut listed = vec![0_u32; triangles.len() * 3];
    for (triangle, corners) in triangles.iter().enumerate() {
        for corner in corners {
            let slot = &mut next[*corner as usize];
            listed[*slot as usize] = triangle as u32;
            *slot += 1;
        }
    }
    VertexTriangles {
        start,
        triangles: listed,
    }
}

/// The vertex bytes of a cloth, 28 per mesh vertex in vertex order: the position in `f32`
/// millimetres, the normal and `colour`. The normal of a vertex is the sum, in triangle order, of
/// the unnormalised normals of the triangles around it, normalised; a vertex of no triangle, or
/// of triangles without area, has the zero normal. `around` lists the triangles around each
/// vertex of `triangles`.
///
/// The triangle normals and then the vertices are computed in tasks of at least
/// `ITEMS_PER_TASK` items. A task writes only the slots of its own items, and a vertex adds its
/// triangles' normals in the order `around` lists them, so the bytes are the same for any number
/// of workers.
fn cloth_vertex_bytes(
    positions: &[DVec3],
    triangles: &[[u32; 3]],
    around: &VertexTriangles,
    colour: [f32; 3],
) -> Vec<u8> {
    let area_normals: Vec<DVec3> = triangles
        .par_iter()
        .with_min_len(ITEMS_PER_TASK)
        .map(|triangle| {
            let [a, b, c] = triangle.map(|i| positions[i as usize]);
            (b - a).cross(c - a)
        })
        .collect();
    let colour = colour_bytes(colour);
    let stride = SOLID_STRIDE as usize;
    let mut bytes = vec![0_u8; positions.len() * stride];
    bytes
        .par_chunks_mut(stride)
        .enumerate()
        .with_min_len(ITEMS_PER_TASK)
        .for_each(|(vertex, slot)| {
            let listed = around.start[vertex] as usize..around.start[vertex + 1] as usize;
            let normal = around.triangles[listed]
                .iter()
                .fold(DVec3::ZERO, |sum, triangle| {
                    sum + area_normals[*triangle as usize]
                })
                .normalize_or_zero();
            let values = narrow(positions[vertex]).into_iter().chain(narrow(normal));
            for (index, value) in values.enumerate() {
                slot[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
            }
            slot[24..].copy_from_slice(&colour);
        });
    bytes
}

/// The index bytes of the faces of `triangles`: the three corners of each triangle in order.
fn triangle_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(triangles.len() * 3 * INDEX_STRIDE as usize);
    for index in triangles.iter().flatten() {
        bytes.extend_from_slice(&index.to_ne_bytes());
    }
    bytes
}

/// The index bytes of the edges of `triangles` as a line list: per triangle the corner pairs
/// 0 and 1, 1 and 2, 2 and 0.
fn edge_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(triangles.len() * 6 * INDEX_STRIDE as usize);
    for triangle in triangles {
        for (from, to) in [(0, 1), (1, 2), (2, 0)] {
            bytes.extend_from_slice(&triangle[from].to_ne_bytes());
            bytes.extend_from_slice(&triangle[to].to_ne_bytes());
        }
    }
    bytes
}

/// What a set holds of one cloth: its mesh number, its positions number and whether it holds the
/// selection colour.
#[cfg(test)]
type ClothNumbers = (Option<u64>, Option<u64>, bool);

/// The buffers of one cloth and the change numbers of what they hold.
pub(super) struct ClothBuffers {
    /// The change number of the mesh the index buffers hold, or `None` before the first write.
    mesh_change: Option<u64>,
    /// The change number of the positions the vertices hold, or `None` before the first write.
    positions_change: Option<u64>,
    /// Whether the vertices hold the selection colour.
    selected: bool,
    /// One vertex per mesh vertex, 28 bytes each.
    pub(super) vertices: GrowBuffer,
    /// The corners of the triangles as indices into `vertices`.
    pub(super) triangles: GrowBuffer,
    /// The ends of the triangle edges as indices into `vertices`, a line list.
    pub(super) edges: GrowBuffer,
}

impl ClothBuffers {
    /// Buffers that hold nothing and have no GPU object.
    fn new() -> ClothBuffers {
        let index = wgpu::BufferUsages::INDEX;
        ClothBuffers {
            mesh_change: None,
            positions_change: None,
            selected: false,
            vertices: GrowBuffer::new("view3d cloth vertices", SOLID_STRIDE),
            triangles: GrowBuffer::with_usage("view3d cloth triangles", INDEX_STRIDE, index),
            edges: GrowBuffer::with_usage("view3d cloth edges", INDEX_STRIDE, index),
        }
    }

    /// Whether the vertices hold `cloth`: its mesh, its positions and its colour.
    fn holds_vertices_of(&self, cloth: &SceneCloth) -> bool {
        self.mesh_change == Some(cloth.mesh_change)
            && self.positions_change == Some(cloth.positions_change)
            && self.selected == cloth.selected
    }
}

/// The large GPU buffers of one prepared scene: its solids and its cloths.
///
/// A [`ScenePreparer`] makes and fills a set; [`View3dRenderer::paint`] draws it. The set knows
/// the change numbers of what it holds, so a scene with the same numbers needs no write.
///
/// [`View3dRenderer::paint`]: super::View3dRenderer::paint
///
/// # Examples
///
/// ```no_run
/// use std::sync::Arc;
///
/// use seamwright_render::view3d::{SceneBuffers, ScenePreparer, View3dScene};
///
/// fn prepared(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<SceneBuffers> {
///     ScenePreparer::new().prepare(device, queue, &View3dScene::default())
/// }
/// ```
pub struct SceneBuffers {
    /// How the scene the set holds draws its solids and cloths.
    pub(super) display: DisplayMode,
    /// The change number of the solids the set holds, or `None` before the first write.
    solids_change: Option<u64>,
    /// The triangle list of every solid, 28-byte vertices; empty for wireframe display.
    pub(super) solids: GrowBuffer,
    /// The edge line list of every solid, 16-byte vertices; filled only for wireframe display.
    pub(super) solid_wires: GrowBuffer,
    /// The buffers of each cloth, in scene order.
    pub(super) cloths: Vec<ClothBuffers>,
}

impl std::fmt::Debug for SceneBuffers {
    /// The change number of the solids and the count of cloths; GPU handles carry no useful
    /// text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneBuffers")
            .field("solids_change", &self.solids_change)
            .field("cloths", &self.cloths.len())
            .finish_non_exhaustive()
    }
}

impl SceneBuffers {
    /// A set that holds nothing. It creates no GPU object.
    pub(crate) fn new() -> SceneBuffers {
        SceneBuffers {
            display: DisplayMode::Lit,
            solids_change: None,
            solids: GrowBuffer::new("view3d solids", SOLID_STRIDE),
            solid_wires: GrowBuffer::new("view3d solid wires", FLAT_STRIDE),
            cloths: Vec::new(),
        }
    }

    /// The change numbers the set holds: the solids number, then the numbers of each cloth.
    #[cfg(test)]
    pub(crate) fn numbers(&self) -> (Option<u64>, Vec<ClothNumbers>) {
        let cloths = self
            .cloths
            .iter()
            .map(|cloth| (cloth.mesh_change, cloth.positions_change, cloth.selected))
            .collect();
        (self.solids_change, cloths)
    }

    /// Whether the set holds every part of `scene` it has buffers for: the solids number, the
    /// count of cloths and each cloth's mesh number, positions number and selection.
    fn holds(&self, scene: &View3dScene) -> bool {
        self.solids_change == Some(scene.solids_change)
            && self.cloths.len() == scene.cloths.len()
            && self
                .cloths
                .iter()
                .zip(&scene.cloths)
                .all(|(buffers, cloth)| buffers.holds_vertices_of(cloth))
    }

    /// Writes the parts of `scene` whose numbers differ from the ones the set holds and records
    /// the numbers of `scene`. `around` holds, per cloth of `scene`, the triangles around each
    /// vertex of its mesh.
    fn bring_to(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &View3dScene,
        around: &[(u64, VertexTriangles)],
    ) {
        if self.solids_change != Some(scene.solids_change) {
            seamwright_prof::scope!(crate::prof::RENDER, "render.solids");
            let meshes = solid_meshes(scene);
            let (faces, edges) = if scene.display == DisplayMode::Wireframe {
                (Vec::new(), wire_bytes(&meshes))
            } else {
                (solid_bytes(&meshes), Vec::new())
            };
            self.solids.write(device, queue, &faces);
            self.solid_wires.write(device, queue, &edges);
            self.display = scene.display;
            self.solids_change = Some(scene.solids_change);
        }
        seamwright_prof::scope!(crate::prof::RENDER, "render.cloth");
        self.cloths
            .resize_with(scene.cloths.len(), ClothBuffers::new);
        {
            seamwright_prof::scope!(crate::prof::RENDER, "cloth.indices");
            for (buffers, cloth) in self.cloths.iter_mut().zip(&scene.cloths) {
                if buffers.mesh_change != Some(cloth.mesh_change) {
                    let triangles = cloth.triangles();
                    buffers
                        .triangles
                        .write(device, queue, &triangle_index_bytes(triangles));
                    buffers
                        .edges
                        .write(device, queue, &edge_index_bytes(triangles));
                }
            }
        }
        // Every byte vector is built before the first write, so the building is one block of
        // work over all the cloths, which run side by side on the worker pool.
        let vertices: Vec<Option<Vec<u8>>> = {
            seamwright_prof::scope!(crate::prof::RENDER, "cloth.vertices");
            self.cloths
                .par_iter()
                .zip(&scene.cloths)
                .zip(around)
                .map(|((buffers, cloth), (_, around))| {
                    (!buffers.holds_vertices_of(cloth)).then(|| {
                        cloth_vertex_bytes(
                            cloth.positions(),
                            cloth.triangles(),
                            around,
                            pick_colour(cloth.selected, CLOTH_COLOUR),
                        )
                    })
                })
                .collect()
        };
        seamwright_prof::scope!(crate::prof::RENDER, "cloth.write");
        for ((buffers, cloth), bytes) in self.cloths.iter_mut().zip(&scene.cloths).zip(vertices) {
            if let Some(bytes) = bytes {
                buffers.vertices.write(device, queue, &bytes);
            }
            buffers.mesh_change = Some(cloth.mesh_change);
            buffers.positions_change = Some(cloth.positions_change);
            buffers.selected = cloth.selected;
        }
    }
}

/// Prepares scenes into sets of buffers and recycles the sets.
///
/// The preparer keeps every set it made. A scene goes into a set nothing else holds, so the
/// number of sets settles at one more than the number of sets held elsewhere at once.
///
/// # Examples
///
/// ```no_run
/// use seamwright_render::view3d::{ScenePreparer, View3dRenderer, View3dScene};
///
/// fn draw(
///     renderer: &View3dRenderer,
///     pass: &mut wgpu::RenderPass<'_>,
///     device: &wgpu::Device,
///     queue: &wgpu::Queue,
/// ) {
///     let mut preparer = ScenePreparer::new();
///     let set = preparer.prepare(device, queue, &View3dScene::default());
///     renderer.paint(pass, Some(&set));
/// }
/// ```
#[derive(Debug, Default)]
pub struct ScenePreparer {
    /// Every set made, in the order made. The preparer holds each set once, so
    /// `Arc::get_mut` gives a set exactly when nothing else holds it.
    sets: Vec<Arc<SceneBuffers>>,
    /// The index in `sets` of the set prepared last.
    newest: Option<usize>,
    /// Per cloth of the scene prepared last, its mesh number and the triangles around each
    /// vertex of that mesh. An entry is rebuilt when its cloth's mesh number differs.
    around: Vec<(u64, VertexTriangles)>,
}

impl ScenePreparer {
    /// A preparer with no set.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_render::view3d::ScenePreparer;
    ///
    /// let preparer = ScenePreparer::new();
    /// assert!(format!("{preparer:?}").contains("ScenePreparer"));
    /// ```
    pub fn new() -> ScenePreparer {
        ScenePreparer::default()
    }

    /// A set that holds the solids and cloths of `scene`.
    ///
    /// When the set prepared last holds every change number of `scene`, it is returned and
    /// nothing is written. Otherwise the first set nothing else holds (the one prepared last
    /// first, then the others in the order made, a new one when all are held) is brought up to
    /// `scene`: each part is written only when its number differs from the one the set holds.
    /// A set something else holds is never written.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::sync::Arc;
    ///
    /// use seamwright_render::view3d::{SceneBuffers, ScenePreparer, View3dScene};
    ///
    /// fn twice(device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
    ///     let mut preparer = ScenePreparer::new();
    ///     let scene = View3dScene::default();
    ///     let first: Arc<SceneBuffers> = preparer.prepare(device, queue, &scene);
    ///     Arc::ptr_eq(&first, &preparer.prepare(device, queue, &scene))
    /// }
    /// ```
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &View3dScene,
    ) -> Arc<SceneBuffers> {
        if let Some(newest) = self.newest
            && self.sets[newest].holds(scene)
        {
            return Arc::clone(&self.sets[newest]);
        }
        seamwright_prof::scope!(crate::prof::RENDER, "render.scene");
        self.around.truncate(scene.cloths.len());
        for (index, cloth) in scene.cloths.iter().enumerate() {
            if self
                .around
                .get(index)
                .is_none_or(|(mesh, _)| *mesh != cloth.mesh_change)
            {
                let entry = (
                    cloth.mesh_change,
                    vertex_triangles(cloth.positions().len(), cloth.triangles()),
                );
                match self.around.get_mut(index) {
                    Some(slot) => *slot = entry,
                    None => self.around.push(entry),
                }
            }
        }
        let newest = self.newest;
        let made = self.sets.len();
        let mut free = None;
        for index in newest
            .into_iter()
            .chain((0..made).filter(|index| Some(*index) != newest))
        {
            if Arc::get_mut(&mut self.sets[index]).is_some() {
                free = Some(index);
                break;
            }
        }
        let index = free.unwrap_or_else(|| {
            self.sets.push(Arc::new(SceneBuffers::new()));
            made
        });
        let set = Arc::get_mut(&mut self.sets[index])
            .expect("the preparer alone holds the set it picked");
        set.bring_to(device, queue, scene, &self.around);
        self.newest = Some(index);
        Arc::clone(&self.sets[index])
    }

    /// How many sets the preparer has made.
    #[cfg(test)]
    pub(crate) fn set_count(&self) -> usize {
        self.sets.len()
    }
}
