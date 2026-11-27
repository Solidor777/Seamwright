// SPDX-License-Identifier: GPL-3.0-only
//! GPU access for panels: the target format the canvas pipelines are built for, and the shared
//! health flag that a device error turns off.
//!
//! The window is created with an `egui_wgpu` render state when a GPU adapter started. The state
//! holds the device the canvas draws with; the canvas panel reads `GpuTarget` from the
//! renderer's callback resources to build its pipelines. Without a render state (a headless
//! harness, or a GPU that failed to start) the health flag stays off and panels draw on the CPU.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui_wgpu::RenderState;
use eframe::wgpu;

#[cfg(test)]
mod tests;

/// What a paint callback needs to know about the window's surface, stored in the callback
/// resources of the `egui_wgpu` renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GpuTarget {
    /// The format of the texture the window is presented in.
    pub format: wgpu::TextureFormat,
}

/// Whether GPU drawing can be used. Every clone shares one flag, so a device callback on
/// another thread turns it off for every reader.
#[derive(Clone, Debug)]
pub(crate) struct GpuHealth {
    /// True while GPU drawing may be used.
    available: Arc<AtomicBool>,
}

impl GpuHealth {
    /// A flag that says no GPU is in use.
    pub(crate) fn unavailable() -> GpuHealth {
        GpuHealth {
            available: Arc::new(AtomicBool::new(false)),
        }
    }

    /// A flag that says the GPU is in use.
    pub(crate) fn available() -> GpuHealth {
        GpuHealth {
            available: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Whether GPU drawing may be used.
    pub(crate) fn is_available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }

    /// Turns GPU drawing off for every clone and logs `reason` as an error. Only the call that
    /// turns it off logs, so a burst of device errors is reported once.
    pub(crate) fn fault(&self, reason: &str) {
        if self.available.swap(false, Ordering::SeqCst) {
            tracing::error!(reason, "the GPU failed; drawing continues on the CPU");
        }
    }
}

/// Prepares the GPU side of a new window.
///
/// With a render state it stores the `GpuTarget` in the renderer's callback resources, installs
/// the uncaptured-error handler and the device-lost callback of the device so that each turns
/// the returned flag off, and returns a flag that is on. Without one it returns a flag that is
/// off.
pub(crate) fn attach(state: Option<&RenderState>) -> GpuHealth {
    let Some(state) = state else {
        return GpuHealth::unavailable();
    };
    let target = GpuTarget {
        format: state.target_format,
    };
    tracing::debug!(format = ?target.format, "the canvas draws on the GPU");
    state.renderer.write().callback_resources.insert(target);
    let health = GpuHealth::available();
    let on_error = health.clone();
    state
        .device
        .on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            on_error.fault(&error.to_string());
        }));
    let on_lost = health.clone();
    state
        .device
        .set_device_lost_callback(move |reason, message| {
            on_lost.fault(&format!("device lost ({reason:?}): {message}"));
        });
    health
}
