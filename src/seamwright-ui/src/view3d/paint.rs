// SPDX-License-Identifier: GPL-3.0-only
//! The paint callback of the 3D view: it keeps one `View3dRenderer` and one `ScenePreparer` in
//! the render state's callback resources, prepares the scene of a frame into a set of buffers
//! and draws the set into the window's render pass.

use std::sync::Arc;

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use egui::{Painter, Rect};
use glam::DVec2;
use seamwright_render::view3d::{
    Camera, DEPTH_FORMAT, SceneBuffers, ScenePreparer, View3dRenderer, View3dScene,
};

use crate::gpu::{GpuTarget, begin_timing};
use crate::prof::RENDER;

/// The renderer of the 3D view, the buffers of the scene it draws and the generation of that
/// scene.
struct Slot {
    /// The renderer, which holds the pin markers, the lines and the gizmo of the scene.
    renderer: View3dRenderer,
    /// What turns a scene's solids and cloths into a set of buffers.
    preparer: ScenePreparer,
    /// The set of the scene last prepared, or `None` before the first.
    buffers: Option<Arc<SceneBuffers>>,
    /// The generation of the scene prepared last, or `None` before the first.
    uploaded: Option<u64>,
}

/// The paint callback of the 3D view in one frame.
struct View3dCallback {
    /// The scene to draw.
    scene: Arc<View3dScene>,
    /// The generation of `scene`. It changes whenever the scene is rebuilt, so the renderer
    /// uploads a scene only when its generation is new.
    generation: u64,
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
            preparer: ScenePreparer::new(),
            buffers: None,
            uploaded: None,
        });
        if slot.uploaded != Some(self.generation) {
            slot.buffers = Some(slot.preparer.prepare(device, queue, &self.scene));
            slot.renderer.upload_overlay(device, queue, &self.scene);
            slot.uploaded = Some(self.generation);
        }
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

/// Adds the paint callback that draws `scene` through `camera` into `rect`.
pub(super) fn paint_gpu(
    painter: &Painter,
    rect: Rect,
    scene: &Arc<View3dScene>,
    generation: u64,
    camera: &Camera,
) {
    let callback = View3dCallback {
        scene: Arc::clone(scene),
        generation,
        camera: *camera,
        viewport: DVec2::new(f64::from(rect.width()), f64::from(rect.height())),
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(rect, callback));
}
