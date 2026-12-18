// SPDX-License-Identifier: GPL-3.0-only
//! The wgpu renderer for the 2D canvas.
//!
//! A [`CanvasRenderer`] draws three layers, each a [`CanvasScene`]: the grid, the document over it
//! and the overlay on top. Each layer owns its vertex and instance buffers and a [`ViewUniform`] that maps scene positions
//! (millimetres relative to the scene origin) to clip space. The renderer records into a render
//! pass its caller supplies, so it runs inside an egui paint callback or into an offscreen texture.
//!
//! Byte layouts, native endianness, no padding between fields: a fill vertex is 12 bytes
//! (position 2 x f32, colour 4 x u8); a line instance is 24 bytes (two endpoints, a width in
//! points, colour); a point instance is 20 bytes (position, radius in points, colour, shape as a
//! u32 with disc 0, square 1, ring 2). Colours are premultiplied alpha, blended with
//! `BlendState::PREMULTIPLIED_ALPHA_BLENDING`. Pipelines can declare a depth format so the renderer
//! can draw into a pass with a depth attachment; they never test or write depth.

use glam::DVec2;
use wgpu::util::DeviceExt;

use super::{CanvasScene, FillVertex, LineInstance, PointInstance, PointShape, Viewport};
#[cfg(feature = "profile")]
use crate::gpu_timer::GpuTimer;
#[cfg(feature = "profile")]
use seamwright_prof::Site;

#[cfg(test)]
mod tests;

/// The bytes of one fill vertex.
const FILL_STRIDE: u64 = 12;

/// The bytes of one line instance.
const LINE_STRIDE: u64 = 24;

/// The bytes of one point instance.
const POINT_STRIDE: u64 = 20;

/// The bytes of a [`ViewUniform`].
const UNIFORM_SIZE: u64 = 32;

/// A canvas layer: the grid drawn first, the scene of the document over it, or the overlay drawn
/// above both.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::gpu::Layer;
///
/// assert_ne!(Layer::Document, Layer::Overlay);
/// assert_ne!(Layer::Grid, Layer::Document);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    /// The grid scene, drawn first so the document's fills cover it.
    Grid,
    /// The document scene, drawn over the grid.
    Document,
    /// The overlay scene, drawn over the document.
    Overlay,
}

impl Layer {
    /// The index of the layer in the renderer's layer array.
    fn index(self) -> usize {
        match self {
            Layer::Grid => 0,
            Layer::Document => 1,
            Layer::Overlay => 2,
        }
    }
}

/// The map from scene positions to clip space, as the shaders read it.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_render::canvas::Viewport;
/// use seamwright_render::canvas::gpu::ViewUniform;
///
/// let view = Viewport::new(dvec2(100.0, 50.0));
/// let uniform = ViewUniform::new(&view, DVec2::ZERO, 1.0);
/// assert_eq!(uniform.to_bytes().len(), 32);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewUniform {
    /// Clip units per millimetre on each axis.
    pub scale: [f32; 2],
    /// The clip position of the scene origin.
    pub offset: [f32; 2],
    /// The target size in physical pixels.
    pub viewport: [f32; 2],
    /// Physical pixels per point.
    pub pixels_per_point: f32,
}

impl ViewUniform {
    /// The uniform for `view` and a scene whose positions are relative to `origin` (millimetres).
    /// A scene position `q` maps to clip space as `q * scale + offset`, with y up in both.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, dvec2};
    /// use seamwright_render::canvas::Viewport;
    /// use seamwright_render::canvas::gpu::ViewUniform;
    ///
    /// let view = Viewport { centre: dvec2(10.0, 0.0), zoom: 2.0, size: dvec2(100.0, 50.0) };
    /// let uniform = ViewUniform::new(&view, DVec2::ZERO, 2.0);
    /// assert_eq!(uniform.viewport, [200.0, 100.0]);
    /// ```
    pub fn new(view: &Viewport, origin: DVec2, pixels_per_point: f32) -> ViewUniform {
        let scale = view.zoom * 2.0 / view.size;
        let offset = (origin - view.centre) * scale;
        let viewport = view.size * f64::from(pixels_per_point);
        ViewUniform {
            scale: [scale.x as f32, scale.y as f32],
            offset: [offset.x as f32, offset.y as f32],
            viewport: [viewport.x as f32, viewport.y as f32],
            pixels_per_point,
        }
    }

    /// The 32 bytes the shaders read: scale, offset, viewport, pixels per point and one float of
    /// padding.
    ///
    /// # Examples
    ///
    /// ```
    /// use glam::{DVec2, dvec2};
    /// use seamwright_render::canvas::Viewport;
    /// use seamwright_render::canvas::gpu::ViewUniform;
    ///
    /// let uniform = ViewUniform::new(&Viewport::new(dvec2(8.0, 8.0)), DVec2::ZERO, 1.0);
    /// assert_eq!(&uniform.to_bytes()[24..28], &1.0f32.to_ne_bytes());
    /// ```
    pub fn to_bytes(&self) -> [u8; 32] {
        let floats = [
            self.scale[0],
            self.scale[1],
            self.offset[0],
            self.offset[1],
            self.viewport[0],
            self.viewport[1],
            self.pixels_per_point,
            0.0,
        ];
        let mut bytes = [0u8; 32];
        for (i, value) in floats.iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_ne_bytes());
        }
        bytes
    }
}

/// The bytes of fill vertices, 12 per vertex.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{FillVertex, Rgba};
/// use seamwright_render::canvas::gpu::fill_bytes;
///
/// let vertex = FillVertex { pos: [0.0, 0.0], colour: Rgba([0, 0, 0, 255]) };
/// assert_eq!(fill_bytes(&[vertex]).len(), 12);
/// ```
pub fn fill_bytes(vertices: &[FillVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * FILL_STRIDE as usize);
    for v in vertices {
        push_f32s(&mut bytes, &v.pos);
        bytes.extend_from_slice(&v.colour.0);
    }
    bytes
}

/// The bytes of line instances, 24 per line.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{LineInstance, Rgba};
/// use seamwright_render::canvas::gpu::line_bytes;
///
/// let line = LineInstance { a: [0.0; 2], b: [1.0; 2], width: 2.0, colour: Rgba([0, 0, 0, 255]) };
/// assert_eq!(line_bytes(&[line]).len(), 24);
/// ```
pub fn line_bytes(lines: &[LineInstance]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(lines.len() * LINE_STRIDE as usize);
    for l in lines {
        push_f32s(&mut bytes, &l.a);
        push_f32s(&mut bytes, &l.b);
        push_f32s(&mut bytes, &[l.width]);
        bytes.extend_from_slice(&l.colour.0);
    }
    bytes
}

/// The bytes of point instances, 20 per point.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{PointInstance, PointShape, Rgba};
/// use seamwright_render::canvas::gpu::point_bytes;
///
/// let point = PointInstance { at: [0.0; 2], radius: 3.0, colour: Rgba([0, 0, 0, 255]), shape: PointShape::Disc };
/// assert_eq!(point_bytes(&[point]).len(), 20);
/// ```
pub fn point_bytes(points: &[PointInstance]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(points.len() * POINT_STRIDE as usize);
    for p in points {
        push_f32s(&mut bytes, &p.at);
        push_f32s(&mut bytes, &[p.radius]);
        bytes.extend_from_slice(&p.colour.0);
        let shape: u32 = match p.shape {
            PointShape::Disc => 0,
            PointShape::Square => 1,
            PointShape::Ring => 2,
        };
        bytes.extend_from_slice(&shape.to_ne_bytes());
    }
    bytes
}

/// Appends `values` as native-endian bytes.
fn push_f32s(bytes: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
}

/// A vertex, instance or index buffer that grows and never shrinks.
pub(crate) struct GrowBuffer {
    /// The GPU buffer, absent until the first non-empty upload.
    pub(crate) buffer: Option<wgpu::Buffer>,
    /// The size of `buffer` in bytes.
    capacity: u64,
    /// How many elements the last upload wrote.
    pub(crate) count: u32,
    /// The bytes per element.
    stride: u64,
    /// What the GPU buffer is used as; it always holds `COPY_DST`, which a write needs.
    usage: wgpu::BufferUsages,
    /// The buffer's debug label.
    label: &'static str,
}

impl GrowBuffer {
    /// An empty vertex buffer of elements of `stride` bytes.
    pub(crate) fn new(label: &'static str, stride: u64) -> GrowBuffer {
        GrowBuffer::with_usage(label, stride, wgpu::BufferUsages::VERTEX)
    }

    /// An empty buffer of elements of `stride` bytes that the GPU uses as `usage` (an index
    /// buffer, say). `COPY_DST` is added to `usage`.
    pub(crate) fn with_usage(
        label: &'static str,
        stride: u64,
        usage: wgpu::BufferUsages,
    ) -> GrowBuffer {
        GrowBuffer {
            buffer: None,
            capacity: 0,
            count: 0,
            stride,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            label,
        }
    }

    /// Replaces the contents with `bytes`, allocating a larger buffer when they do not fit.
    pub(crate) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) {
        self.count = (bytes.len() as u64 / self.stride) as u32;
        if bytes.is_empty() {
            return;
        }
        let needed = bytes.len() as u64;
        match &self.buffer {
            Some(buffer) if needed <= self.capacity => queue.write_buffer(buffer, 0, bytes),
            _ => {
                // Doubling bounds reallocations; the size stays a multiple of 4 for write_buffer.
                let capacity = needed.max(self.capacity * 2).next_multiple_of(4);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(self.label),
                    size: capacity,
                    usage: self.usage,
                    mapped_at_creation: false,
                });
                queue.write_buffer(&buffer, 0, bytes);
                self.buffer = Some(buffer);
                self.capacity = capacity;
            }
        }
    }
}

/// The buffers and view uniform of one layer.
struct LayerData {
    /// The uniform buffer holding a [`ViewUniform`].
    uniform: wgpu::Buffer,
    /// The bind group exposing `uniform` to the shaders.
    bind_group: wgpu::BindGroup,
    /// Fill vertices.
    fills: GrowBuffer,
    /// Line instances.
    lines: GrowBuffer,
    /// Point instances.
    points: GrowBuffer,
}

/// Draws canvas scenes with wgpu.
///
/// # Examples
///
/// ```no_run
/// use seamwright_render::canvas::gpu::CanvasRenderer;
///
/// fn make(device: &wgpu::Device) -> CanvasRenderer {
///     CanvasRenderer::new(device, wgpu::TextureFormat::Rgba8UnormSrgb, None)
/// }
/// ```
pub struct CanvasRenderer {
    /// The pipeline for fill triangles.
    fill_pipeline: wgpu::RenderPipeline,
    /// The pipeline for line instances.
    line_pipeline: wgpu::RenderPipeline,
    /// The pipeline for point instances.
    point_pipeline: wgpu::RenderPipeline,
    /// The grid layer, the document layer and the overlay layer, in the order they are drawn.
    layers: [LayerData; 3],
}

impl std::fmt::Debug for CanvasRenderer {
    /// Writes the type name only; GPU handles carry no useful text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasRenderer").finish_non_exhaustive()
    }
}

/// The vertex attribute of an unsigned-normalised RGBA colour at `offset` bytes.
const fn colour_attribute(location: u32, offset: u64) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Unorm8x4,
        offset,
        shader_location: location,
    }
}

/// The vertex attribute of an `f32` pair at `offset` bytes.
const fn pair_attribute(location: u32, offset: u64) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset,
        shader_location: location,
    }
}

/// The vertex attribute of one `f32` at `offset` bytes.
const fn float_attribute(location: u32, offset: u64) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32,
        offset,
        shader_location: location,
    }
}

impl CanvasRenderer {
    /// Builds the pipelines for render targets of `format`: one sample, no stencil. With
    /// `Some(depth_format)` every pipeline declares that depth format with depth compare `Always`
    /// and depth writes off, so the canvas can draw into a pass that has a depth attachment and is
    /// never hidden by depth or hides anything; with `None` the pass has no depth attachment.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::canvas::gpu::CanvasRenderer;
    ///
    /// fn make(device: &wgpu::Device) -> CanvasRenderer {
    ///     CanvasRenderer::new(device, wgpu::TextureFormat::Bgra8Unorm, None)
    /// }
    /// ```
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> CanvasRenderer {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("canvas shaders"),
            source: wgpu::ShaderSource::Wgsl(include_str!("canvas.wgsl").into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("canvas view layout"),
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
            label: Some("canvas pipeline layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let fill_attributes = [pair_attribute(0, 0), colour_attribute(1, 8)];
        let line_attributes = [
            pair_attribute(0, 0),
            pair_attribute(1, 8),
            float_attribute(2, 16),
            colour_attribute(3, 20),
        ];
        let point_attributes = [
            pair_attribute(0, 0),
            float_attribute(1, 8),
            colour_attribute(2, 12),
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Uint32,
                offset: 16,
                shader_location: 3,
            },
        ];
        let make = |label: &str,
                    vs: &str,
                    fs: &str,
                    stride: u64,
                    step: wgpu::VertexStepMode,
                    attributes: &[wgpu::VertexAttribute]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: stride,
                        step_mode: step,
                        attributes,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth_format.map(|format| wgpu::DepthStencilState {
                    format,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let fill_pipeline = make(
            "canvas fills",
            "fill_vs",
            "fill_fs",
            FILL_STRIDE,
            wgpu::VertexStepMode::Vertex,
            &fill_attributes,
        );
        let line_pipeline = make(
            "canvas lines",
            "line_vs",
            "line_fs",
            LINE_STRIDE,
            wgpu::VertexStepMode::Instance,
            &line_attributes,
        );
        let point_pipeline = make(
            "canvas points",
            "point_vs",
            "point_fs",
            POINT_STRIDE,
            wgpu::VertexStepMode::Instance,
            &point_attributes,
        );
        let layer = |name: &'static str| {
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(name),
                contents: &[0u8; UNIFORM_SIZE as usize],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(name),
                layout: &bind_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            });
            LayerData {
                uniform,
                bind_group,
                fills: GrowBuffer::new(name, FILL_STRIDE),
                lines: GrowBuffer::new(name, LINE_STRIDE),
                points: GrowBuffer::new(name, POINT_STRIDE),
            }
        };
        CanvasRenderer {
            fill_pipeline,
            line_pipeline,
            point_pipeline,
            layers: [
                layer("canvas grid layer"),
                layer("canvas document layer"),
                layer("canvas overlay layer"),
            ],
        }
    }

    /// Replaces the buffers of `layer` with the contents of `scene`; a buffer grows when the
    /// scene needs more room and never shrinks.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::canvas::CanvasScene;
    /// use seamwright_render::canvas::gpu::{CanvasRenderer, Layer};
    ///
    /// fn send(r: &mut CanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) {
    ///     r.upload(device, queue, Layer::Document, &CanvasScene::default());
    /// }
    /// ```
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layer: Layer,
        scene: &CanvasScene,
    ) {
        seamwright_prof::scope!(crate::prof::RENDER, "upload");
        let data = &mut self.layers[layer.index()];
        data.fills.write(device, queue, &fill_bytes(&scene.fills));
        data.lines.write(device, queue, &line_bytes(&scene.lines));
        data.points
            .write(device, queue, &point_bytes(&scene.points));
    }

    /// Sets the view that `layer` draws with.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use glam::{DVec2, dvec2};
    /// use seamwright_render::canvas::Viewport;
    /// use seamwright_render::canvas::gpu::{CanvasRenderer, Layer, ViewUniform};
    ///
    /// fn view(r: &mut CanvasRenderer, queue: &wgpu::Queue) {
    ///     let uniform = ViewUniform::new(&Viewport::new(dvec2(64.0, 64.0)), DVec2::ZERO, 1.0);
    ///     r.set_view(queue, Layer::Document, &uniform);
    /// }
    /// ```
    pub fn set_view(&mut self, queue: &wgpu::Queue, layer: Layer, view: &ViewUniform) {
        queue.write_buffer(&self.layers[layer.index()].uniform, 0, &view.to_bytes());
    }

    /// Draws the grid layer, then the document layer, then the overlay layer, each as fills,
    /// lines, then points.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::canvas::gpu::CanvasRenderer;
    ///
    /// fn draw(r: &CanvasRenderer, pass: &mut wgpu::RenderPass<'_>) {
    ///     r.paint(pass);
    /// }
    /// ```
    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.paint_layer(pass, Layer::Grid);
        self.paint_layer(pass, Layer::Document);
        self.paint_layer(pass, Layer::Overlay);
    }

    /// Draws what [`CanvasRenderer::paint`] draws and times it on the GPU with `timer`: the
    /// scopes `canvas.grid`, `canvas.document` and `canvas.overlay` around the grid, document and
    /// overlay layers.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use seamwright_render::canvas::gpu::CanvasRenderer;
    /// use seamwright_render::gpu_timer::GpuTimer;
    ///
    /// fn draw(r: &CanvasRenderer, pass: &mut wgpu::RenderPass<'_>, timer: &GpuTimer) {
    ///     r.paint_timed(pass, timer);
    /// }
    /// ```
    #[cfg(feature = "profile")]
    pub fn paint_timed(&self, pass: &mut wgpu::RenderPass<'_>, timer: &GpuTimer) {
        /// The GPU scope of the grid layer.
        static GRID: Site = seamwright_prof::site!("canvas.grid");
        /// The GPU scope of the document layer.
        static DOCUMENT: Site = seamwright_prof::site!("canvas.document");
        /// The GPU scope of the overlay layer.
        static OVERLAY: Site = seamwright_prof::site!("canvas.overlay");
        let layer = timer.scope(pass, &GRID);
        self.paint_layer(pass, Layer::Grid);
        layer.end(pass);
        let layer = timer.scope(pass, &DOCUMENT);
        self.paint_layer(pass, Layer::Document);
        layer.end(pass);
        let layer = timer.scope(pass, &OVERLAY);
        self.paint_layer(pass, Layer::Overlay);
        layer.end(pass);
    }

    /// Draws `layer` into `pass` as fills, lines, then points.
    fn paint_layer(&self, pass: &mut wgpu::RenderPass<'_>, layer: Layer) {
        let data = &self.layers[layer.index()];
        pass.set_bind_group(0, &data.bind_group, &[]);
        if let (Some(buffer), true) = (&data.fills.buffer, data.fills.count > 0) {
            pass.set_pipeline(&self.fill_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..data.fills.count, 0..1);
        }
        if let (Some(buffer), true) = (&data.lines.buffer, data.lines.count > 0) {
            pass.set_pipeline(&self.line_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..data.lines.count);
        }
        if let (Some(buffer), true) = (&data.points.buffer, data.points.count > 0) {
            pass.set_pipeline(&self.point_pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..data.points.count);
        }
    }
}
