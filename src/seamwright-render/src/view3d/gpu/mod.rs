// SPDX-License-Identifier: GPL-3.0-only
//! The wgpu renderer for the 3D view.
//!
//! A [`View3dRenderer`] draws a [`View3dScene`] into a render pass its caller supplies, so it runs
//! inside an egui paint callback or into an offscreen texture. The pass has a depth attachment of
//! [`DEPTH_FORMAT`] and one sample. Order: the solids (lit, shaded or as wireframe edges, by
//! [`View3dScene::display`]), the ground grid, then the gizmo over both.
//!
//! Vertex positions are `f32` world millimetres. The view-projection matrix is
//! `camera.projection(aspect) * camera.view()` as `f32`. Solid shading is Lambert's cosine law
//! with the light at the camera: `colour * (0.25 + 0.75 * max(0, dot(n, normalize(eye - p))))`.
//! Shaded display returns the solid colour with no light term. Wireframe display draws the three
//! edges of every mesh triangle as lines in the solid colour, with depth testing and no faces.
//! Byte layouts, native endianness, no padding: a solid vertex is 28 bytes (position and normal
//! as 3 x f32, colour as 4 x u8); a flat vertex of the grid and the gizmo is 16 bytes (position
//! as 3 x f32, colour as 4 x u8); the uniform is 80 bytes (16 floats of the matrix in column order, then the
//! eye in millimetres and one float of padding).

use glam::{DVec2, DVec3};
use seamwright_doc::view::DisplayMode;
use seamwright_geom::Solid;
use wgpu::util::DeviceExt;

use super::{Camera, GizmoDrawing};
use crate::canvas::Rgba;
use crate::canvas::gpu::GrowBuffer;

#[cfg(test)]
mod tests;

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

/// The colour of a selected solid, as red, green and blue in [0, 1].
const SELECTED_COLOUR: [f32; 3] = [0.95, 0.65, 0.20];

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

/// Everything the 3D renderer draws: the solids, the gizmo and how the solids are shaded.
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
#[derive(Clone, Debug, PartialEq)]
pub struct View3dScene {
    /// The solids, drawn with depth testing.
    pub solids: Vec<SceneSolid>,
    /// The gizmo, drawn over the solids.
    pub gizmo: GizmoDrawing,
    /// How the solids are drawn.
    pub display: DisplayMode,
}

impl Default for View3dScene {
    /// An empty scene drawn lit.
    fn default() -> View3dScene {
        View3dScene {
            solids: Vec::new(),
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
    /// The pipeline for the triangle edges of wireframe display.
    wire_pipeline: wgpu::RenderPipeline,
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
    /// The triangle list of every solid.
    solids: GrowBuffer,
    /// The edge line list of every solid, filled only for wireframe display.
    wires: GrowBuffer,
    /// How the uploaded scene draws its solids.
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

/// The bytes of a triangle list of every solid's mesh at [`MESH_TOLERANCE_MM`], 28 per vertex.
fn solid_bytes(solids: &[SceneSolid]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for scene_solid in solids {
        let mesh = scene_solid.solid.mesh(MESH_TOLERANCE_MM);
        let colour = colour_bytes(if scene_solid.selected {
            SELECTED_COLOUR
        } else {
            BODY_COLOUR
        });
        for index in &mesh.indices {
            let i = *index as usize;
            push_f32s(&mut bytes, narrow(mesh.positions[i]));
            push_f32s(&mut bytes, narrow(mesh.normals[i]));
            bytes.extend_from_slice(&colour);
        }
    }
    bytes
}

/// The bytes of a line list of the three edges of every mesh triangle of every solid at
/// [`MESH_TOLERANCE_MM`], 16 per vertex.
fn wire_bytes(solids: &[SceneSolid]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for scene_solid in solids {
        let mesh = scene_solid.solid.mesh(MESH_TOLERANCE_MM);
        let colour = Rgba(colour_bytes(if scene_solid.selected {
            SELECTED_COLOUR
        } else {
            BODY_COLOUR
        }));
        for triangle in mesh.indices.as_chunks::<3>().0 {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                push_flat(&mut bytes, mesh.positions[triangle[from] as usize], colour);
                push_flat(&mut bytes, mesh.positions[triangle[to] as usize], colour);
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
            wire_pipeline,
            grid_pipeline,
            gizmo_line_pipeline,
            gizmo_triangle_pipeline,
            uniform,
            bind_group,
            solids: GrowBuffer::new("view3d solids", SOLID_STRIDE),
            wires: GrowBuffer::new("view3d wires", FLAT_STRIDE),
            display: DisplayMode::Lit,
            grid,
            grid_count: (grid_data.len() as u64 / FLAT_STRIDE) as u32,
            gizmo_lines: GrowBuffer::new("view3d gizmo lines", FLAT_STRIDE),
            gizmo_triangles: GrowBuffer::new("view3d gizmo triangles", FLAT_STRIDE),
        }
    }

    /// Replaces the buffers with the meshes (the triangle edges for wireframe display) of the
    /// solids and the gizmo of `scene`; a buffer grows when the scene needs more room and never
    /// shrinks.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::{View3dRenderer, View3dScene};
    ///
    /// fn send(r: &mut View3dRenderer, device: &wgpu::Device, queue: &wgpu::Queue) {
    ///     r.upload(device, queue, &View3dScene::default());
    /// }
    /// ```
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &View3dScene) {
        self.display = scene.display;
        let wireframe = scene.display == DisplayMode::Wireframe;
        let faces = if wireframe {
            Vec::new()
        } else {
            solid_bytes(&scene.solids)
        };
        self.solids.write(device, queue, &faces);
        let edges = if wireframe {
            wire_bytes(&scene.solids)
        } else {
            Vec::new()
        };
        self.wires.write(device, queue, &edges);
        let mut lines = Vec::new();
        for line in &scene.gizmo.lines {
            push_flat(&mut lines, line.from, line.colour);
            push_flat(&mut lines, line.to, line.colour);
        }
        self.gizmo_lines.write(device, queue, &lines);
        let mut triangles = Vec::new();
        for triangle in &scene.gizmo.triangles {
            for corner in triangle.corners {
                push_flat(&mut triangles, corner, triangle.colour);
            }
        }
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

    /// Draws the solids, the ground grid, then the gizmo into `pass`, which must have a depth
    /// attachment of the depth format given to [`View3dRenderer::new`].
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::view3d::View3dRenderer;
    ///
    /// fn draw(r: &View3dRenderer, pass: &mut wgpu::RenderPass<'_>) {
    ///     r.paint(pass);
    /// }
    /// ```
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        if let (Some(buffer), true) = (&self.solids.buffer, self.solids.count > 0) {
            pass.set_pipeline(match self.display {
                DisplayMode::Shaded => &self.shaded_pipeline,
                _ => &self.solid_pipeline,
            });
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.solids.count, 0..1);
        }
        if let (Some(buffer), true) = (&self.wires.buffer, self.wires.count > 0) {
            pass.set_pipeline(&self.wire_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..self.wires.count, 0..1);
        }
        pass.set_pipeline(&self.grid_pipeline);
        pass.set_vertex_buffer(0, self.grid.slice(..));
        pass.draw(0..self.grid_count, 0..1);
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
