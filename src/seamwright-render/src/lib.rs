// SPDX-License-Identifier: GPL-3.0-only
//! Renderers for the 2D canvas and the 3D view, built on wgpu, with no window code.
//!
//! A renderer draws into a target its caller supplies, so it runs without a window. Among the
//! workspace crates this crate may depend only on `seamwright-geom` and `seamwright-doc`.

pub mod canvas;
#[cfg(test)]
mod fixtures;
#[cfg(feature = "profile")]
pub mod gpu_timer;
mod prof;
pub mod view3d;

pub use prof::RENDER;
