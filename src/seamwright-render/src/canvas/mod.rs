// SPDX-License-Identifier: GPL-3.0-only
//! The 2D pattern canvas: the viewport maths, the display styles and palette, the document scene
//! that the canvas draws, picking and selection, and the overlay.
//!
//! A scene is plain data (triangles, line instances, point instances and labels) built from the
//! assembled pattern geometry. Every scene position is stored relative to an origin cell so that
//! 32-bit floats stay precise far from the pattern origin.

pub mod gpu;
mod overlay;
mod pick;
mod scene;
mod seams;
pub mod snap;
mod style;
mod viewport;

pub use overlay::{Marker, OverlayInput, RubberBand, build_overlay};
pub use pick::{
    HandleEnd, PickFilter, PickTarget, box_select, handle_point, lasso_select, pick, pick_all,
    pick_any, target_id,
};
pub use scene::{
    CanvasScene, LabelKind, SceneKey, SceneLabel, build_scene, grid_lines, grid_step, guide_lines,
    scene_key,
};
pub use seams::{
    SEAM_OFFSET_PT, SeamHit, SeamStyle, pick_seam, seam_colour, seam_lines, seam_point,
};
pub use style::{
    CanvasPalette, DisplayOptions, FillVertex, LineInstance, PieceStyle, PointInstance, PointShape,
    Rgba,
};
pub use viewport::{MAX_ZOOM, MIN_ZOOM, Viewport};
