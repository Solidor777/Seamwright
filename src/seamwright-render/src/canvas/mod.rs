// SPDX-License-Identifier: GPL-3.0-only
//! The 2D pattern canvas: the viewport maths, the display styles and palette, and the document
//! scene that the canvas draws.
//!
//! A scene is plain data (triangles, line instances, point instances and labels) built from the
//! assembled pattern geometry. Every scene position is stored relative to an origin cell so that
//! 32-bit floats stay precise far from the pattern origin.

mod scene;
mod style;
mod viewport;

pub use scene::{CanvasScene, LabelKind, SceneKey, SceneLabel, build_scene, grid_lines, scene_key};
pub use style::{
    CanvasPalette, DisplayOptions, FillVertex, LineInstance, PieceStyle, PointInstance, PointShape,
    Rgba,
};
pub use viewport::{MAX_ZOOM, MIN_ZOOM, Viewport};
