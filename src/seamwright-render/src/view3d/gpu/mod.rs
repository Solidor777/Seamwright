// SPDX-License-Identifier: GPL-3.0-only
//! The wgpu renderer for the 3D view.
//!
//! A [`View3dScene`] is drawn in two parts. A [`ScenePreparer`] turns its solids and cloths
//! into a [`SceneBuffers`] set, which holds the large buffers and is rewritten only where the
//! scene's change numbers differ. A [`View3dRenderer`] holds the pipelines and the small things
//! of the scene (the pin markers, the scene lines and the gizmo, written by
//! [`View3dRenderer::upload_overlay`]) and draws a set with them into a render pass its caller
//! supplies, so it runs inside an egui paint callback or into an offscreen texture. The pass has
//! a depth attachment of [`DEPTH_FORMAT`] and one sample. Order: the solids and pin markers, then
//! the cloths (lit, shaded or as wireframe edges, by [`View3dScene::display`]), the scene lines,
//! each in its colour, with depth testing in every display mode, the ground grid, then the gizmo
//! over all. A cloth has no face culling and its lit normal is turned toward the eye, so both
//! faces are lit.
//!
//! Vertex positions are `f32` world millimetres. The view-projection matrix is
//! `camera.projection(aspect) * camera.view()` as `f32`. Solid shading is Lambert's cosine law
//! with the light at the camera: `colour * (0.25 + 0.75 * max(0, dot(n, normalize(eye - p))))`.
//! Shaded display returns the solid colour with no light term. Wireframe display draws the three
//! edges of every mesh triangle as lines in the solid colour, with depth testing and no faces.
//! Byte layouts, native endianness, no padding: a solid or cloth vertex is 28 bytes (position and
//! normal as 3 x f32, colour as 4 x u8); a flat vertex of the grid and the gizmo is 16 bytes (position
//! as 3 x f32, colour as 4 x u8); the uniform is 80 bytes (16 floats of the matrix in column order, then the
//! eye in millimetres and one float of padding).

use std::sync::Arc;

use glam::{DVec2, DVec3};
use seamwright_doc::view::DisplayMode;
use seamwright_geom::{Solid, SolidShape, TriMesh};
use wgpu::util::DeviceExt;

use super::{Camera, GizmoDrawing};
use crate::canvas::Rgba;
use crate::canvas::gpu::GrowBuffer;
#[cfg(feature = "profile")]
use crate::gpu_timer::GpuTimer;
#[cfg(feature = "profile")]
use seamwright_prof::Site;

mod buffers;
#[cfg(test)]
mod tests;

use buffers::ClothBuffers;
pub use buffers::{SceneBuffers, ScenePreparer};

/// The tolerance every primitive is meshed at, in millimetres.
pub const MESH_TOLERANCE_MM: f64 = 0.5;

/// The depth format of the render pass the 3D renderer draws into.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The bytes of one solid vertex.
const SOLID_STRIDE: u64 = 28;

/// The bytes of one flat vertex.
const FLAT_STRIDE: u64 = 16;

/// The bytes of the view uniform.
const UNIFORM_SIZE: u64 = 80;

/// The colour of an unselected solid, as red, green and blue in [0, 1].
const BODY_COLOUR: [f32; 3] = [0.70, 0.72, 0.76];

/// The colour of what is selected, as red, green and blue in [0, 1].
pub const SELECTED_COLOUR: [f32; 3] = [0.95, 0.65, 0.20];

/// The colour of an unselected cloth, as red, green and blue in [0, 1].
const CLOTH_COLOUR: [f32; 3] = [0.55, 0.68, 0.85];

/// The colour of an unselected pin marker and of the line of a pin, as red, green and blue in
/// [0, 1].
pub const PIN_COLOUR: [f32; 3] = [0.85, 0.20, 0.25];

/// The radius of the sphere drawn for a pin, in millimetres.
pub const PIN_RADIUS_MM: f64 = 6.0;

/// The colour of the ground grid lines.
const GRID_COLOUR: Rgba = Rgba([140, 140, 140, 255]);

/// Grid lines run from -`GRID_EXTENT_MM` to `GRID_EXTENT_MM` on each axis, in millimetres.
const GRID_EXTENT_MM: i32 = 2000;

/// The distance between grid lines, in millimetres.
const GRID_STEP_MM: i32 = 100;

/// The attributes of a solid vertex: position, normal, colour.
const SOLID_ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4];

/// The attributes of a flat vertex: position, colour.
const FLAT_ATTRIBUTES: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];

/// A solid to draw and whether it is drawn as selected.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_geom::{Solid, SolidShape};
/// use seamwright_render::view3d::SceneSolid;
///
/// let solid = Solid::new(SolidShape::Sphere { radius: 50.0 }, DVec3::ZERO, DVec3::ZERO, 1.0).unwrap();
/// assert!(!SceneSolid { solid, selected: false }.selected);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneSolid {
    /// The solid, in world millimetres.
    pub solid: Solid,
    /// Whether the solid is drawn in the selection colour.
    pub selected: bool,
}

/// Vertex positions in world millimetres that a scene shares with whoever made them: a scene is
/// described and handed between threads without copying a position.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use glam::DVec3;
/// use seamwright_render::view3d::SharedPositions;
///
/// let positions: SharedPositions = Arc::new(vec![DVec3::ZERO, DVec3::X]);
/// assert_eq!((*positions).as_ref().len(), 2);
/// ```
pub type SharedPositions = Arc<dyn AsRef<[DVec3]> + Send + Sync>;

/// Triangles as vertex indices that a scene shares with whoever made them.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use seamwright_render::view3d::SharedTriangles;
///
/// let triangles: SharedTriangles = Arc::new(vec![[0, 1, 2]]);
/// assert_eq!((*triangles).as_ref().len(), 1);
/// ```
pub type SharedTriangles = Arc<dyn AsRef<[[u32; 3]]> + Send + Sync>;

/// A cloth to draw: a triangle mesh in world space, shown from both sides.
///
/// The data is shared, and each part carries a change number: a number is the same for the same
/// data and differs once the data changes, so a reader compares numbers and never the data.
///
/// # Examples
///
/// ```
/// use std::sync::Arc;
///
/// use glam::DVec3;
/// use seamwright_render::view3d::SceneCloth;
///
/// let cloth = SceneCloth {
///     positions: Arc::new(vec![DVec3::ZERO, DVec3::X, DVec3::Y]),
///     positions_change: 1,
///     triangles: Arc::new(vec![[0, 1, 2]]),
///     mesh_change: 1,
///     selected: false,
/// };
/// assert_eq!(cloth.triangles().len(), 1);
/// ```
#[derive(Clone)]
pub struct SceneCloth {
    /// The vertex positions, in world millimetres.
    pub positions: SharedPositions,
    /// The change number of `positions`.
    pub positions_change: u64,
    /// The triangles as indices into `positions`.
    pub triangles: SharedTriangles,
    /// The change number of `triangles`.
    pub mesh_change: u64,
    /// Whether the cloth is drawn in the selection colour.
    pub selected: bool,
}

impl SceneCloth {
    /// The vertex positions, in world millimetres.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use glam::DVec3;
    /// use seamwright_render::view3d::SceneCloth;
    ///
    /// let cloth = SceneCloth {
    ///     positions: Arc::new(vec![DVec3::ZERO, DVec3::X, DVec3::Y]),
    ///     positions_change: 1,
    ///     triangles: Arc::new(vec![[0, 1, 2]]),
    ///     mesh_change: 1,
    ///     selected: false,
    /// };
    /// assert_eq!(cloth.positions()[1], DVec3::X);
    /// ```
    pub fn positions(&self) -> &[DVec3] {
        (*self.positions).as_ref()
    }

    /// The triangles as indices into the positions.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// use glam::DVec3;
    /// use seamwright_render::view3d::SceneCloth;
    ///
    /// let cloth = SceneCloth {
    ///     positions: Arc::new(vec![DVec3::ZERO, DVec3::X, DVec3::Y]),
    ///     positions_change: 1,
    ///     triangles: Arc::new(vec![[0, 1, 2]]),
    ///     mesh_change: 1,
    ///     selected: false,
    /// };
    /// assert_eq!(cloth.triangles(), [[0, 1, 2]]);
    /// ```
    pub fn triangles(&self) -> &[[u32; 3]] {
        (*self.triangles).as_ref()
    }
}

impl std::fmt::Debug for SceneCloth {
    /// The counts and the change numbers; the shared data is not printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneCloth")
            .field("vertices", &self.positions().len())
            .field("positions_change", &self.positions_change)
            .field("triangles", &self.triangles().len())
            .field("mesh_change", &self.mesh_change)
            .field("selected", &self.selected)
            .finish()
    }
}

/// A pin to draw as a sphere marker of [`PIN_RADIUS_MM`].
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_render::view3d::ScenePin;
///
/// assert!(!ScenePin { at: DVec3::ZERO, selected: false }.selected);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScenePin {
    /// The centre of the marker, in world millimetres.
    pub at: DVec3,
    /// Whether the marker is drawn in the selection colour.
    pub selected: bool,
}

/// A line to draw in world millimetres, depth-tested, in its own colour.
///
/// # Examples
///
/// ```
/// use glam::DVec3;
/// use seamwright_render::view3d::SceneLine;
///
/// let line = SceneLine { from: DVec3::ZERO, to: DVec3::X, colour: [1.0; 4] };
/// assert_eq!(line.to, DVec3::X);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLine {
    /// One end of the line, in world millimetres.
    pub from: DVec3,
    /// The other end of the line, in world millimetres.
    pub to: DVec3,
    /// The colour as sRGB red, green, blue and alpha, each 0 to 1.
    pub colour: [f32; 4],
}

/// Everything the 3D renderer draws: the solids, the cloths, the pins, the gizmo and how they
/// are shaded.
///
/// # Examples
///
/// ```
/// use seamwright_doc::view::DisplayMode;
/// use seamwright_render::view3d::View3dScene;
///
/// assert!(View3dScene::default().solids.is_empty());
/// assert_eq!(View3dScene::default().display, DisplayMode::Lit);
/// ```
#[derive(Clone, Debug)]
pub struct View3dScene {
    /// The number of the document the scene shows, different for every open document. A prepared
    /// set of buffers is drawn only for the document it was made from.
    pub document: u64,
    /// The solids, drawn with depth testing.
    pub solids: Vec<SceneSolid>,
    /// The change number of `solids` and `display`: the same for the same solids drawn the same
    /// way, another once either changes.
    pub solids_change: u64,
    /// The cloths, drawn with depth testing and no face culling.
    pub cloths: Vec<SceneCloth>,
    /// The pins, drawn as spheres with depth testing.
    pub pins: Vec<ScenePin>,
    /// The lines, each drawn in its colour with depth testing in every display mode.
    pub lines: Vec<SceneLine>,
    /// The gizmo, drawn over the solids.
    pub gizmo: GizmoDrawing,
    /// How the solids are drawn.
    pub display: DisplayMode,
}

impl Default for View3dScene {
    /// An empty scene drawn lit.
    fn default() -> View3dScene {
        View3dScene {
            document: 0,
            solids: Vec::new(),
            solids_change: 0,
            cloths: Vec::new(),
            pins: Vec::new(),
            lines: Vec::new(),
            gizmo: GizmoDrawing::default(),
            display: DisplayMode::Lit,
        }
    }
}

/// Draws 3D scenes with wgpu.
///
/// # Examples
///
/// ```no_run
/// use seamwright_render::view3d::{DEPTH_FORMAT, View3dRenderer};
///
/// fn make(device: &wgpu::Device) -> View3dRenderer {
///     View3dRenderer::new(device, wgpu::TextureFormat::Rgba8Unorm, DEPTH_FORMAT)
/// }
/// ```
pub struct View3dRenderer {
    /// The pipeline for lit solids.
    solid_pipeline: wgpu::RenderPipeline,
    /// The pipeline for solids drawn with their colour and no light.
    shaded_pipeline: wgpu::RenderPipeline,
    /// The pipeline for lit cloth: no face culling, normal turned toward the eye.
    cloth_pipeline: wgpu::RenderPipeline,
    /// The pipeline for cloth drawn with its colour and no light, no face culling.
    cloth_shaded_pipeline: wgpu::RenderPipeline,
    /// The pipeline for the triangle edges of wireframe display.
    wire_pipeline: wgpu::RenderPipeline,
    /// The pipeline for the triangle edges of cloth in wireframe display: a line list over the
    /// cloth's 28-byte vertices, drawn in the vertex colour with no light.
    cloth_wire_pipeline: wgpu::RenderPipeline,
    /// The pipeline for the ground grid lines.
    grid_pipeline: wgpu::RenderPipeline,
    /// The pipeline for gizmo lines.
    gizmo_line_pipeline: wgpu::RenderPipeline,
    /// The pipeline for gizmo triangles.
    gizmo_triangle_pipeline: wgpu::RenderPipeline,
    /// The uniform buffer holding the view-projection matrix and the eye.
    uniform: wgpu::Buffer,
    /// The bind group exposing `uniform` to the shaders.
    bind_group: wgpu::BindGroup,
    /// The triangle list of the pin markers, empty for wireframe display.
    pins: GrowBuffer,
    /// The edge line list of the pin markers, filled only for wireframe display.
    pin_wires: GrowBuffer,
    /// The line list of the scene's lines, drawn in every display mode.
    lines: GrowBuffer,
    /// How the scene of the last overlay upload draws its pin markers.
    display: DisplayMode,
    /// The grid line list, written once.
    grid: wgpu::Buffer,
    /// How many vertices `grid` holds.
    grid_count: u32,
    /// The gizmo line list.
    gizmo_lines: GrowBuffer,
    /// The gizmo triangle list.
    gizmo_triangles: GrowBuffer,
}

impl std::fmt::Debug for View3dRenderer {
    /// Writes the type name only; GPU handles carry no useful text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View3dRenderer").finish_non_exhaustive()
    }
}

/// Appends `values` as native-endian bytes.
fn push_f32s(bytes: &mut Vec<u8>, values: [f32; 3]) {
    for value in values {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
}

/// The position of a vertex as `f32` millimetres.
fn narrow(point: DVec3) -> [f32; 3] {
    [point.x as f32, point.y as f32, point.z as f32]
}

/// An opaque colour from red, green and blue in [0, 1].
fn colour_bytes(rgb: [f32; 3]) -> [u8; 4] {
    let byte = |c: f32| (c * 255.0).round() as u8;
    [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255]
}

/// A mesh and the colour it is drawn in.
struct DrawnMesh {
    /// The triangles, in world millimetres.
    mesh: TriMesh,
    /// The colour as red, green and blue in [0, 1].
    colour: [f32; 3],
}

/// The colour of a body, cloth or pin: the selection colour when `selected`, else `normal`.
fn pick_colour(selected: bool, normal: [f32; 3]) -> [f32; 3] {
    if selected { SELECTED_COLOUR } else { normal }
}

/// The meshes of the solids at [`MESH_TOLERANCE_MM`].
fn solid_meshes(scene: &View3dScene) -> Vec<DrawnMesh> {
    scene
        .solids
        .iter()
        .map(|s| DrawnMesh {
            mesh: s.solid.mesh(MESH_TOLERANCE_MM),
            colour: pick_colour(s.selected, BODY_COLOUR),
        })
        .collect()
}

/// The meshes of the pin markers: spheres of [`PIN_RADIUS_MM`] at [`MESH_TOLERANCE_MM`].
fn pin_meshes(scene: &View3dScene) -> Vec<DrawnMesh> {
    scene
        .pins
        .iter()
        .map(|pin| {
            let shape = SolidShape::Sphere {
                radius: PIN_RADIUS_MM,
            };
            let solid = Solid::new(shape, pin.at, DVec3::ZERO, 1.0)
                .expect("a pin marker radius is a valid sphere");
            DrawnMesh {
                mesh: solid.mesh(MESH_TOLERANCE_MM),
                colour: pick_colour(pin.selected, PIN_COLOUR),
            }
        })
        .collect()
}

/// The bytes of a triangle list of `meshes`, 28 per vertex.
fn solid_bytes(meshes: &[DrawnMesh]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for drawn in meshes {
        let colour = colour_bytes(drawn.colour);
        for index in &drawn.mesh.indices {
            let i = *index as usize;
            push_f32s(&mut bytes, narrow(drawn.mesh.positions[i]));
            push_f32s(&mut bytes, narrow(drawn.mesh.normals[i]));
            bytes.extend_from_slice(&colour);
        }
    }
    bytes
}

/// The bytes of a line list of the three edges of every triangle of `meshes`, 16 per vertex.
fn wire_bytes(meshes: &[DrawnMesh]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for drawn in meshes {
        let colour = Rgba(colour_bytes(drawn.colour));
        let positions = &drawn.mesh.positions;
        for triangle in drawn.mesh.indices.as_chunks::<3>().0 {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                push_flat(&mut bytes, positions[triangle[from] as usize], colour);
                push_flat(&mut bytes, positions[triangle[to] as usize], colour);
            }
        }
    }
    bytes
}

/// The bytes of one flat vertex, 16.
fn push_flat(bytes: &mut Vec<u8>, point: DVec3, colour: Rgba) {
    push_f32s(bytes, narrow(point));
    bytes.extend_from_slice(&colour.0);
}

/// The ground grid as a line list on y = 0: lines parallel to z at each x, then lines parallel to
/// x at each z.
fn grid_bytes() -> Vec<u8> {
    let extent = f64::from(GRID_EXTENT_MM);
    let mut bytes = Vec::new();
    for step in (-GRID_EXTENT_MM..=GRID_EXTENT_MM).step_by(GRID_STEP_MM as usize) {
        let at = f64::from(step);
        push_flat(&mut bytes, DVec3::new(at, 0.0, -extent), GRID_COLOUR);
        push_flat(&mut bytes, DVec3::new(at, 0.0, extent), GRID_COLOUR);
        push_flat(&mut bytes, DVec3::new(-extent, 0.0, at), GRID_COLOUR);
        push_flat(&mut bytes, DVec3::new(extent, 0.0, at), GRID_COLOUR);
    }
    bytes
}

/// The depth state that tests with `compare` and writes depth when `write` is set.
fn depth_state(
    format: wgpu::TextureFormat,
    compare: wgpu::CompareFunction,
    write: bool,
) -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

impl View3dRenderer {
    /// Builds the pipelines for colour targets of `format` and depth targets of `depth_format`,
    /// with one sample.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::{DEPTH_FORMAT, View3dRenderer};
    ///
    /// fn make(device: &wgpu::Device) -> View3dRenderer {
    ///     View3dRenderer::new(device, wgpu::TextureFormat::Bgra8Unorm, DEPTH_FORMAT)
    /// }
    /// ```
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> View3dRenderer {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("view3d shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("view3d.wgsl").into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view3d layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("view3d pipeline layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let make = |label: &str,
                    vs: &str,
                    fs: &str,
                    stride: u64,
                    attributes: &[wgpu::VertexAttribute],
                    topology: wgpu::PrimitiveTopology,
                    cull_mode: Option<wgpu::Face>,
                    depth: wgpu::DepthStencilState,
                    blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    cull_mode,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let tested = depth_state(depth_format, wgpu::CompareFunction::Less, true);
        let over = depth_state(depth_format, wgpu::CompareFunction::Always, false);
        let solid_pipeline = make(
            "view3d solids",
            "solid_vs",
            "solid_fs",
            SOLID_STRIDE,
            &SOLID_ATTRIBUTES,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            tested.clone(),
            None,
        );
        let shaded_pipeline = make(
            "view3d shaded solids",
            "solid_vs",
            "shaded_fs",
            SOLID_STRIDE,
            &SOLID_ATTRIBUTES,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::Face::Back),
            tested.clone(),
            None,
        );
        let cloth_pipeline = make(
            "view3d cloth",
            "solid_vs",
            "cloth_fs",
            SOLID_STRIDE,
            &SOLID_ATTRIBUTES,
            wgpu::PrimitiveTopology::TriangleList,
            None,
            tested.clone(),
            None,
        );
        let cloth_shaded_pipeline = make(
            "view3d shaded cloth",
            "solid_vs",
            "shaded_fs",
            SOLID_STRIDE,
            &SOLID_ATTRIBUTES,
            wgpu::PrimitiveTopology::TriangleList,
            None,
            tested.clone(),
            None,
        );
        let wire_pipeline = make(
            "view3d wireframe",
            "flat_vs",
            "flat_fs",
            FLAT_STRIDE,
            &FLAT_ATTRIBUTES,
            wgpu::PrimitiveTopology::LineList,
            None,
            tested.clone(),
            None,
        );
        let cloth_wire_pipeline = make(
            "view3d cloth wireframe",
            "solid_vs",
            "shaded_fs",
            SOLID_STRIDE,
            &SOLID_ATTRIBUTES,
            wgpu::PrimitiveTopology::LineList,
            None,
            tested.clone(),
            None,
        );
        let grid_pipeline = make(
            "view3d grid",
            "flat_vs",
            "flat_fs",
            FLAT_STRIDE,
            &FLAT_ATTRIBUTES,
            wgpu::PrimitiveTopology::LineList,
            None,
            tested,
            None,
        );
        let gizmo_line_pipeline = make(
            "view3d gizmo lines",
            "flat_vs",
            "flat_fs",
            FLAT_STRIDE,
            &FLAT_ATTRIBUTES,
            wgpu::PrimitiveTopology::LineList,
            None,
            over.clone(),
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let gizmo_triangle_pipeline = make(
            "view3d gizmo triangles",
            "flat_vs",
            "flat_fs",
            FLAT_STRIDE,
            &FLAT_ATTRIBUTES,
            wgpu::PrimitiveTopology::TriangleList,
            None,
            over,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("view3d uniform"),
            contents: &[0u8; UNIFORM_SIZE as usize],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view3d uniform group"),
            layout: &bind_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let grid_data = grid_bytes();
        let grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("view3d grid"),
            contents: &grid_data,
            usage: wgpu::BufferUsages::VERTEX,
        });
        View3dRenderer {
            solid_pipeline,
            shaded_pipeline,
            cloth_pipeline,
            cloth_shaded_pipeline,
            wire_pipeline,
            cloth_wire_pipeline,
            grid_pipeline,
            gizmo_line_pipeline,
            gizmo_triangle_pipeline,
            uniform,
            bind_group,
            pins: GrowBuffer::new("view3d pins", SOLID_STRIDE),
            pin_wires: GrowBuffer::new("view3d pin wires", FLAT_STRIDE),
            lines: GrowBuffer::new("view3d lines", FLAT_STRIDE),
            display: DisplayMode::Lit,
            grid,
            grid_count: (grid_data.len() as u64 / FLAT_STRIDE) as u32,
            gizmo_lines: GrowBuffer::new("view3d gizmo lines", FLAT_STRIDE),
            gizmo_triangles: GrowBuffer::new("view3d gizmo triangles", FLAT_STRIDE),
        }
    }

    /// Replaces the small buffers with the pin markers (their faces, or their triangle edges
    /// for wireframe display), the lines and the gizmo of `scene`, and records how `scene` draws
    /// its markers. The solids and the cloths of a scene are not part of this: a
    /// [`ScenePreparer`] puts them in a [`SceneBuffers`] set. A buffer grows when the scene
    /// needs more room and never shrinks.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::{View3dRenderer, View3dScene};
    ///
    /// fn send(r: &mut View3dRenderer, device: &wgpu::Device, queue: &wgpu::Queue) {
    ///     r.upload_overlay(device, queue, &View3dScene::default());
    /// }
    /// ```
    pub fn upload_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &View3dScene,
    ) {
        seamwright_prof::scope!(crate::prof::RENDER, "upload.overlay");
        self.display = scene.display;
        let markers = pin_meshes(scene);
        let (faces, edges) = if scene.display == DisplayMode::Wireframe {
            (Vec::new(), wire_bytes(&markers))
        } else {
            (solid_bytes(&markers), Vec::new())
        };
        let mut scene_lines = Vec::new();
        for line in &scene.lines {
            let colour = Rgba(line.colour.map(|c| (c * 255.0).round() as u8));
            push_flat(&mut scene_lines, line.from, colour);
            push_flat(&mut scene_lines, line.to, colour);
        }
        let mut lines = Vec::new();
        for line in &scene.gizmo.lines {
            push_flat(&mut lines, line.from, line.colour);
            push_flat(&mut lines, line.to, line.colour);
        }
        let mut triangles = Vec::new();
        for triangle in &scene.gizmo.triangles {
            for corner in triangle.corners {
                push_flat(&mut triangles, corner, triangle.colour);
            }
        }
        self.pins.write(device, queue, &faces);
        self.pin_wires.write(device, queue, &edges);
        self.lines.write(device, queue, &scene_lines);
        self.gizmo_lines.write(device, queue, &lines);
        self.gizmo_triangles.write(device, queue, &triangles);
    }

    /// Sets the camera the next paint draws with. `viewport` is the drawn area in points; its
    /// width over its height is the aspect ratio of the projection.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use glam::dvec2;
    /// use seamwright_render::view3d::{Camera, View3dRenderer};
    ///
    /// fn aim(r: &mut View3dRenderer, queue: &wgpu::Queue) {
    ///     r.set_camera(queue, &Camera::fixed(), dvec2(800.0, 600.0));
    /// }
    /// ```
    pub fn set_camera(&mut self, queue: &wgpu::Queue, camera: &Camera, viewport: DVec2) {
        let matrix = camera.projection(viewport.x / viewport.y) * camera.view();
        let mut bytes = [0u8; UNIFORM_SIZE as usize];
        for (i, value) in matrix.as_mat4().to_cols_array().iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_ne_bytes());
        }
        let eye = narrow(camera.eye);
        for (i, value) in eye.iter().enumerate() {
            bytes[64 + i * 4..68 + i * 4].copy_from_slice(&value.to_ne_bytes());
        }
        queue.write_buffer(&self.uniform, 0, &bytes);
    }

    /// Draws the solids and cloths of the prepared set `scene` with the pin markers, the lines
    /// and the gizmo of the last [`View3dRenderer::upload_overlay`] into `pass`, which must have
    /// a depth attachment of the depth format given to [`View3dRenderer::new`]. Order: the
    /// solids and pin markers, the cloths, the wireframe edges, the lines, the ground grid, then
    /// the gizmo. With no set it draws the markers, the lines, the grid and the gizmo.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::{SceneBuffers, View3dRenderer};
    ///
    /// fn draw(r: &View3dRenderer, pass: &mut wgpu::RenderPass<'_>, set: &SceneBuffers) {
    ///     r.paint(pass, Some(set));
    /// }
    /// ```
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        self.paint_solids(pass, scene);
        self.paint_cloths(pass, scene);
        self.paint_lines(pass, scene);
        self.paint_gizmo(pass);
    }

    /// Draws what [`View3dRenderer::paint`] draws and times it on the GPU with `timer`: the
    /// scope `view3d.paint` around all of it and, inside, `view3d.solids` (the solids and
    /// pins), `view3d.cloth`, `view3d.lines` (the wireframe edges, the lines and the ground
    /// grid) and `view3d.gizmo_draw`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::gpu_timer::GpuTimer;
    /// use seamwright_render::view3d::{SceneBuffers, View3dRenderer};
    ///
    /// fn draw(
    ///     r: &View3dRenderer,
    ///     pass: &mut wgpu::RenderPass<'_>,
    ///     set: &SceneBuffers,
    ///     timer: &GpuTimer,
    /// ) {
    ///     r.paint_timed(pass, Some(set), timer);
    /// }
    /// ```
    #[cfg(feature = "profile")]
    pub fn paint_timed(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        scene: Option<&SceneBuffers>,
        timer: &GpuTimer,
    ) {
        /// The GPU scope of everything the 3D view draws.
        static PAINT: Site = seamwright_prof::site!("view3d.paint");
        /// The GPU scope of the solids and pins.
        static SOLIDS: Site = seamwright_prof::site!("view3d.solids");
        /// The GPU scope of the cloths.
        static CLOTH: Site = seamwright_prof::site!("view3d.cloth");
        /// The GPU scope of the wireframe edges, the lines and the ground grid.
        static LINES: Site = seamwright_prof::site!("view3d.lines");
        /// The GPU scope of the gizmo.
        static GIZMO: Site = seamwright_prof::site!("view3d.gizmo_draw");
        pass.set_bind_group(0, &self.bind_group, &[]);
        let all = timer.scope(pass, &PAINT);
        let part = timer.scope(pass, &SOLIDS);
        self.paint_solids(pass, scene);
        part.end(pass);
        let part = timer.scope(pass, &CLOTH);
        self.paint_cloths(pass, scene);
        part.end(pass);
        let part = timer.scope(pass, &LINES);
        self.paint_lines(pass, scene);
        part.end(pass);
        let part = timer.scope(pass, &GIZMO);
        self.paint_gizmo(pass);
        part.end(pass);
        all.end(pass);
    }

    /// Draws the triangle list `faces` of 28-byte vertices in `display` into `pass`: shaded
    /// display with the colour alone, any other with light.
    fn paint_faces(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        faces: &GrowBuffer,
        display: DisplayMode,
    ) {
        if let (Some(buffer), true) = (&faces.buffer, faces.count > 0) {
            pass.set_pipeline(match display {
                DisplayMode::Shaded => &self.shaded_pipeline,
                _ => &self.solid_pipeline,
            });
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..faces.count, 0..1);
        }
    }

    /// Draws the line list `edges` of 16-byte vertices into `pass` with depth testing.
    fn paint_edges(&self, pass: &mut wgpu::RenderPass<'_>, edges: &GrowBuffer) {
        if let (Some(buffer), true) = (&edges.buffer, edges.count > 0) {
            pass.set_pipeline(&self.wire_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..edges.count, 0..1);
        }
    }

    /// Draws the vertices of `cloth` through `indices`, one of its two index buffers, with the
    /// pipeline already set on `pass`.
    fn paint_indexed(pass: &mut wgpu::RenderPass<'_>, cloth: &ClothBuffers, indices: &GrowBuffer) {
        if let (Some(vertices), Some(index), true) =
            (&cloth.vertices.buffer, &indices.buffer, indices.count > 0)
        {
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(index.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..indices.count, 0, 0..1);
        }
    }

    /// Draws the faces of the solids of `scene` and of the pin markers into `pass`, whose bind
    /// group 0 is this renderer's.
    fn paint_solids(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>) {
        if let Some(set) = scene {
            self.paint_faces(pass, &set.solids, set.display);
        }
        self.paint_faces(pass, &self.pins, self.display);
    }

    /// Draws the faces of the cloths of `scene` into `pass`, whose bind group 0 is this
    /// renderer's; nothing for wireframe display.
    fn paint_cloths(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>) {
        let Some(set) = scene else {
            return;
        };
        if set.display == DisplayMode::Wireframe || set.cloths.is_empty() {
            return;
        }
        pass.set_pipeline(match set.display {
            DisplayMode::Shaded => &self.cloth_shaded_pipeline,
            _ => &self.cloth_pipeline,
        });
        for cloth in &set.cloths {
            Self::paint_indexed(pass, cloth, &cloth.triangles);
        }
    }

    /// Draws the wireframe edges of the solids of `scene`, of the pin markers and of the cloths
    /// of `scene`, the lines, then the ground grid into `pass`, whose bind group 0 is this
    /// renderer's.
    fn paint_lines(&self, pass: &mut wgpu::RenderPass<'_>, scene: Option<&SceneBuffers>) {
        if let Some(set) = scene {
            self.paint_edges(pass, &set.solid_wires);
        }
        self.paint_edges(pass, &self.pin_wires);
        if let Some(set) = scene
            && set.display == DisplayMode::Wireframe
            && !set.cloths.is_empty()
        {
            pass.set_pipeline(&self.cloth_wire_pipeline);
            for cloth in &set.cloths {
                Self::paint_indexed(pass, cloth, &cloth.edges);
            }
        }
        self.paint_edges(pass, &self.lines);
        pass.set_pipeline(&self.grid_pipeline);
        pass.set_vertex_buffer(0, self.grid.slice(..));
        pass.draw(0..self.grid_count, 0..1);
    }

    /// Draws the gizmo into `pass`, whose bind group 0 is this renderer's.
    fn paint_gizmo(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let (Some(buffer), true) = (&self.gizmo_triangles.buffer, self.gizmo_triangles.count > 0)
        {
            pass.set_pipeline(&self.gizmo_triangle_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.gizmo_triangles.count, 0..1);
        }
        if let (Some(buffer), true) = (&self.gizmo_lines.buffer, self.gizmo_lines.count > 0) {
            pass.set_pipeline(&self.gizmo_line_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.gizmo_lines.count, 0..1);
        }
    }
}
