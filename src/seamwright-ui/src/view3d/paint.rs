// SPDX-License-Identifier: GPL-3.0-only
//! The paint callback of the 3D view: it keeps one `View3dRenderer` in the render state's
//! callback resources and draws, into the window's render pass, the newest set of buffers the
//! render thread published with the pin markers, lines and gizmo of the frame's scene.
//!
//! The set can be older than the frame's scene: the frame that hands a scene to the render thread
//! does not wait for it, and the thread asks for a repaint when the set is ready. A set of another
//! document is not drawn: until the first set of the document on screen is ready, the view shows
//! no solid and no cloth.

use std::sync::Arc;

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use egui::{Painter, Rect};
use glam::DVec2;
use seamwright_render::view3d::{
    Camera, DEPTH_FORMAT, RenderLink, SceneBuffers, View3dRenderer, View3dScene,
};

use crate::gpu::{GpuTarget, begin_timing};
use crate::prof::RENDER;

/// The renderer of the 3D view, the set of buffers it draws and the generation of the scene its
/// overlay was uploaded from.
struct Slot {
    /// The renderer, which holds the pin markers, the lines and the gizmo of the scene.
    renderer: View3dRenderer,
    /// The newest set the render thread had published at the last prepare step, or `None` when
    /// it had published none of the document on screen. Holding it here keeps the render thread from writing it while it is
    /// drawn.
    buffers: Option<Arc<SceneBuffers>>,
    /// The generation of the scene whose overlay was uploaded last, or `None` before the first.
    uploaded: Option<u64>,
}

/// The paint callback of the 3D view in one frame.
struct View3dCallback {
    /// The scene to draw.
    scene: Arc<View3dScene>,
    /// The generation of `scene`. It changes whenever the scene is rebuilt, so the renderer
    /// uploads the overlay of a scene only when its generation is new.
    generation: u64,
    /// The link to the render thread, which publishes the sets of buffers.
    link: RenderLink,
    /// The camera the scene is seen through.
    camera: Camera,
    /// The size of the drawn area, in points.
    viewport: DVec2,
}

impl CallbackTrait for View3dCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        seamwright_prof::scope!(RENDER, "render");
        seamwright_prof::scope!(RENDER, "view3d.prepare");
        begin_timing(resources, encoder);
        let Some(format) = resources.get::<GpuTarget>().map(|target| target.format) else {
            return Vec::new();
        };
        let slot = resources.entry::<Slot>().or_insert_with(|| Slot {
            renderer: View3dRenderer::new(device, format, DEPTH_FORMAT),
            buffers: None,
            uploaded: None,
        });
        if slot.uploaded != Some(self.generation) {
            slot.renderer.upload_overlay(device, queue, &self.scene);
            slot.uploaded = Some(self.generation);
        }
        slot.buffers = self.link.latest(self.scene.document);
        slot.renderer.set_camera(queue, &self.camera, self.viewport);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        seamwright_prof::scope!(RENDER, "render");
        seamwright_prof::scope!(RENDER, "view3d.paint");
        let Some(slot) = resources.get::<Slot>() else {
            return;
        };
        #[cfg(feature = "profile")]
        if let Some(timer) = resources.get::<seamwright_render::gpu_timer::GpuTimer>() {
            slot.renderer
                .paint_timed(pass, slot.buffers.as_deref(), timer);
            return;
        }
        slot.renderer.paint(pass, slot.buffers.as_deref());
    }
}

/// Adds the paint callback that draws `scene`, a scene with its generation, through `camera`
/// into `rect`, from the sets of buffers the render thread behind `link` publishes.
pub(super) fn paint_gpu(
    painter: &Painter,
    rect: Rect,
    (scene, generation): (&Arc<View3dScene>, u64),
    camera: &Camera,
    link: RenderLink,
) {
    let callback = View3dCallback {
        scene: Arc::clone(scene),
        generation,
        link,
        camera: *camera,
        viewport: DVec2::new(f64::from(rect.width()), f64::from(rect.height())),
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(rect, callback));
}
