// SPDX-License-Identifier: GPL-3.0-only
//! Drawing of the canvas scenes: a GPU paint callback, and the same picture from toolkit
//! shapes when no GPU is usable.
//!
//! Scene positions are millimetres relative to the scene origin. Both paths place a point with
//! `Viewport::to_screen` on the absolute position, so they draw the same picture.

use std::collections::HashMap;
use std::sync::Arc;

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use egui::epaint::{Vertex, WHITE_UV};
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, vec2};
use glam::dvec2;
use seamwright_render::canvas::gpu::{CanvasRenderer, Layer, ViewUniform};
use seamwright_render::canvas::{
    CanvasPalette, CanvasScene, LabelKind, PointShape, Rgba, Viewport,
};

use crate::DisplayUnits;
use crate::gpu::{GpuTarget, begin_timing};
use crate::object_list::{ListRow, name_in};
use crate::prof::RENDER;
use crate::units::display_number;

/// The three scenes of one frame and the generation of each. A generation changes whenever its
/// scene is rebuilt, so a renderer uploads a scene only when its generation is new.
#[derive(Clone)]
pub(super) struct Layers {
    /// The grid, drawn under the pieces.
    pub(super) grid: Arc<CanvasScene>,
    /// The generation of `grid`.
    pub(super) grid_generation: u64,
    /// The pieces.
    pub(super) document: Arc<CanvasScene>,
    /// The generation of `document`.
    pub(super) document_generation: u64,
    /// The highlights, guides and previews, drawn over the pieces.
    pub(super) overlay: Arc<CanvasScene>,
    /// The generation of `overlay`.
    pub(super) overlay_generation: u64,
}

/// The text of the labels of a frame and how to say a length.
pub(super) struct LabelText<'a> {
    /// The pieces as the object list names them.
    pub(super) pieces: &'a [ListRow],
    /// The units a length is shown in.
    pub(super) units: &'a DisplayUnits,
}

/// The toolkit colour of `colour`, which holds premultiplied channels.
fn colour(colour: Rgba) -> Color32 {
    let [r, g, b, a] = colour.0;
    Color32::from_rgba_premultiplied(r, g, b, a)
}

/// The screen position of the scene position `at` (millimetres from the scene origin) in a
/// canvas whose top-left corner is `rect.min`.
fn screen_of(view: &Viewport, rect: Rect, scene: &CanvasScene, at: [f32; 2]) -> Pos2 {
    let world = scene.origin + dvec2(f64::from(at[0]), f64::from(at[1]));
    let screen = view.to_screen(world);
    rect.min + vec2(screen.x as f32, screen.y as f32)
}

/// Draws `layers` with toolkit shapes, clipped to `rect`.
pub(super) fn paint_cpu(painter: &Painter, rect: Rect, view: &Viewport, layers: &Layers) {
    let painter = painter.with_clip_rect(rect);
    for scene in [&layers.grid, &layers.document, &layers.overlay] {
        let mut mesh = Mesh::default();
        for (index, vertex) in scene.fills.iter().enumerate() {
            mesh.vertices.push(Vertex {
                pos: screen_of(view, rect, scene, vertex.pos),
                uv: WHITE_UV,
                color: colour(vertex.colour),
            });
            mesh.indices.push(index as u32);
        }
        painter.add(Shape::mesh(mesh));
        for line in &scene.lines {
            let stroke = Stroke::new(line.width, colour(line.colour));
            let ends = [
                screen_of(view, rect, scene, line.a),
                screen_of(view, rect, scene, line.b),
            ];
            painter.line_segment(ends, stroke);
        }
        for point in &scene.points {
            let centre = screen_of(view, rect, scene, point.at);
            match point.shape {
                PointShape::Square => {
                    let square =
                        Rect::from_center_size(centre, vec2(1.0, 1.0) * point.radius * 2.0);
                    painter.rect_filled(square, 0.0, colour(point.colour));
                }
                _ => {
                    painter.circle_filled(centre, point.radius, colour(point.colour));
                }
            }
        }
    }
}

/// Draws the piece names and segment lengths of `scene` in the text colour of `palette`.
pub(super) fn paint_labels(
    painter: &Painter,
    rect: Rect,
    view: &Viewport,
    scene: &CanvasScene,
    palette: &CanvasPalette,
    text: &LabelText<'_>,
) {
    let painter = painter.with_clip_rect(rect);
    let font = FontId::proportional(12.0);
    for label in &scene.labels {
        let screen = view.to_screen(label.at);
        let at = rect.min + vec2(screen.x as f32, screen.y as f32);
        let words = match &label.kind {
            LabelKind::PieceName { piece, name } => {
                name_in(text.pieces, *piece).unwrap_or(name).to_owned()
            }
            LabelKind::SegmentLength { length, .. } => {
                display_number(text.units, seamwright_doc::Unit::Millimetre, *length)
            }
        };
        painter.text(
            at,
            Align2::CENTER_CENTER,
            words,
            font.clone(),
            colour(palette.text),
        );
    }
}

/// The renderer of one canvas view and what it last uploaded.
struct Slot {
    /// The renderer.
    renderer: CanvasRenderer,
    /// The generation of the grid scene it holds, or `None` before the first upload.
    grid: Option<u64>,
    /// The generation of the document scene it holds, or `None` before the first upload.
    document: Option<u64>,
    /// The generation of the overlay scene it holds, or `None` before the first upload.
    overlay: Option<u64>,
}

/// The renderers of every canvas view, by view id, kept in the render state's callback
/// resources.
#[derive(Default)]
struct Renderers {
    /// One slot per canvas view.
    slots: HashMap<u64, Slot>,
}

/// The paint callback of one canvas view in one frame.
struct CanvasCallback {
    /// The id of the view, which picks its renderer.
    view_id: u64,
    /// The scenes to draw.
    layers: Layers,
    /// The part of the pattern plane shown.
    view: Viewport,
}

impl CallbackTrait for CanvasCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        seamwright_prof::scope!(RENDER, "render");
        seamwright_prof::scope!(RENDER, "canvas.prepare");
        begin_timing(resources, encoder);
        let Some((format, depth_format)) = resources
            .get::<GpuTarget>()
            .map(|target| (target.format, target.depth_format))
        else {
            return Vec::new();
        };
        let renderers = resources
            .entry::<Renderers>()
            .or_insert_with(Renderers::default);
        let slot = renderers.slots.entry(self.view_id).or_insert_with(|| Slot {
            renderer: CanvasRenderer::new(device, format, depth_format),
            grid: None,
            document: None,
            overlay: None,
        });
        let layers = &self.layers;
        if slot.grid != Some(layers.grid_generation) {
            slot.renderer
                .upload(device, queue, Layer::Grid, &layers.grid);
            slot.grid = Some(layers.grid_generation);
        }
        if slot.document != Some(layers.document_generation) {
            slot.renderer
                .upload(device, queue, Layer::Document, &layers.document);
            slot.document = Some(layers.document_generation);
        }
        if slot.overlay != Some(layers.overlay_generation) {
            slot.renderer
                .upload(device, queue, Layer::Overlay, &layers.overlay);
            slot.overlay = Some(layers.overlay_generation);
        }
        let ppp = screen.pixels_per_point;
        let grid = ViewUniform::new(&self.view, layers.grid.origin, ppp);
        let document = ViewUniform::new(&self.view, layers.document.origin, ppp);
        let overlay = ViewUniform::new(&self.view, layers.overlay.origin, ppp);
        slot.renderer.set_view(queue, Layer::Grid, &grid);
        slot.renderer.set_view(queue, Layer::Document, &document);
        slot.renderer.set_view(queue, Layer::Overlay, &overlay);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        seamwright_prof::scope!(RENDER, "render");
        seamwright_prof::scope!(RENDER, "canvas.paint");
        let Some(slot) = resources
            .get::<Renderers>()
            .and_then(|renderers| renderers.slots.get(&self.view_id))
        else {
            return;
        };
        #[cfg(feature = "profile")]
        if let Some(timer) = resources.get::<seamwright_render::gpu_timer::GpuTimer>() {
            slot.renderer.paint_timed(pass, timer);
            return;
        }
        slot.renderer.paint(pass);
    }
}

/// Adds the paint callback that draws `layers` into `rect` with the renderer of view `view_id`.
pub(super) fn paint_gpu(
    painter: &Painter,
    rect: Rect,
    view_id: u64,
    view: &Viewport,
    layers: &Layers,
) {
    let callback = CanvasCallback {
        view_id,
        layers: layers.clone(),
        view: *view,
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(rect, callback));
}
