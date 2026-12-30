// SPDX-License-Identifier: GPL-3.0-only
//! What the canvas commands, the canvas views and the shell share: the requests the commands
//! post, the settings, and the last status a view reported.
//!
//! A command body gets only the session, so it cannot reach a view. It posts a request here
//! instead. A request that changes a setting is applied at once, so it takes effect while no
//! canvas is shown; a request that moves a view waits for the next canvas frame to take it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use glam::DVec2;
use seamwright_doc::Message;
use seamwright_doc::pattern::measure::{AlongLengths, DistanceMode, WalkPose};
use seamwright_render::canvas::{PickTarget, PieceStyle, Viewport};
use seamwright_render::view3d::{GizmoAxes, PivotMode};

use super::settings::CanvasSettings;

/// What a click on the canvas picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CanvasMode {
    /// Whole pieces.
    Pieces,
    /// The points and handles of the pieces.
    Points,
    /// The segments of the pieces; a drag on a segment bends it.
    Curvature,
    /// Two clicks read the distance between two points and, on one contour, the lengths along it.
    Measure,
    /// Two clicks on outlines set up a walk of one piece along another, which a drag or the walk
    /// commands advance.
    Walk,
}

/// How the canvas is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Backend {
    /// With the GPU, through a paint callback.
    Gpu,
    /// With the toolkit's own shapes.
    Cpu,
}

/// What the canvas last drew.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanvasStatus {
    /// What a click picks.
    pub(crate) mode: CanvasMode,
    /// The part of the pattern plane the canvas shows.
    pub(crate) view: Viewport,
    /// The pattern position under the pointer in millimetres, or `None` when the pointer is not
    /// over the canvas.
    pub(crate) cursor: Option<DVec2>,
    /// How the canvas was drawn.
    pub(crate) backend: Backend,
    /// The screen rectangle the canvas drew in, in points.
    pub(crate) rect: egui::Rect,
    /// The window layer the canvas drew in.
    pub(crate) layer: egui::LayerId,
    /// The number of the pass that drew the canvas, from `egui::Context::cumulative_pass_nr`.
    pub(crate) frame: u64,
    /// The number of pieces the drawn document scene was built from.
    pub(crate) drawn_pieces: usize,
    /// The object under the pointer, as the canvas draws its highlight.
    pub(crate) hover: Option<PickTarget>,
    /// The number of lines in the grid scene drawn under the pieces.
    pub(crate) grid_lines: usize,
    /// The number of lines in the overlay scene drawn over the pieces: the highlights, the guides
    /// and the previews.
    pub(crate) overlay_lines: usize,
    /// The polylines of the overlay's tool previews and guides in millimetres, each with whether
    /// it closes back to its first point.
    pub(crate) preview_lines: Vec<(Vec<DVec2>, bool)>,
    /// The straight distance in millimetres between the two measured points and, when both lie
    /// on one contour, the lengths along it; `None` until two points are set.
    pub(crate) measurement: Option<(f64, Option<AlongLengths>)>,
    /// The pose of the walking piece, or `None` until a walk is set up.
    pub(crate) walk: Option<WalkPose>,
    /// Whether the walk runs against the moving outline's path direction.
    pub(crate) walk_reverse: bool,
    /// Whether the walking piece is reflected.
    pub(crate) walk_mirror: bool,
    /// Why a click of the running tool at the pointer would be refused, or `None` when it would
    /// not.
    pub(crate) refused: Option<Message>,
}

/// One thing a canvas command asks of the canvas.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CanvasRequest {
    /// Multiply the zoom by one step about the canvas centre.
    ZoomIn,
    /// Divide the zoom by one step about the canvas centre.
    ZoomOut,
    /// Fit every piece in the canvas.
    ZoomFit,
    /// Show lengths at their true size.
    ZoomActual,
    /// Set the zoom to this percentage of the true size.
    ZoomTo(f64),
    /// Select the next pickable object after the primary, wrapping at the end.
    SelectNext,
    /// Select the previous pickable object before the primary, wrapping at the start.
    SelectPrevious,
    /// Send a click at the pointer to the running tool, when the pointer is over the canvas.
    PlaceAtPointer,
    /// Choose what a click picks, and put away the running tool.
    SetMode(CanvasMode),
    /// Forget the button the running tool is holding.
    DropToolGesture,
    /// Show or hide the grid.
    ToggleGrid,
    /// Make the grid spacing follow the zoom, or stop it.
    ToggleGridAuto,
    /// Show or hide the rulers.
    ToggleRulers,
    /// Show or hide the guide lines.
    ToggleGuides,
    /// Show or hide the seams.
    ToggleSeams,
    /// Turn the check of the lengths of a seam's sides on or off.
    ToggleCheckSeams,
    /// Set the difference of side lengths the seam check warns above, in millimetres.
    SetSeamDifference(f64),
    /// Show or hide the piece names.
    ToggleNames,
    /// Show or hide the segment lengths.
    ToggleLengths,
    /// Show or hide the original outline during a point or handle drag.
    ToggleReferenceOutline,
    /// Turn panning at the edges while dragging on or off.
    ToggleAutopan,
    /// Turn lasso selection on or off.
    ToggleLasso,
    /// Turn snapping to the pattern's points and lines on or off.
    ToggleSnapGeometry,
    /// Turn snapping to the grid on or off.
    ToggleSnapGrid,
    /// Turn the alignment guides on or off.
    ToggleSmartGuides,
    /// Turn snapping to guides on or off.
    ToggleSnapGuides,
    /// Fill pieces in this style.
    SetPieceStyle(PieceStyle),
    /// Space the grid lines this many millimetres apart.
    SetGridSpacing(f64),
    /// Make grid snapping land on multiples of this many millimetres.
    SetSnapStep(f64),
    /// Orbit the 3D view's camera about this pivot.
    SetPivotMode(PivotMode),
    /// Orient the 3D view's gizmo by these axes.
    SetGizmoAxes(GizmoAxes),
    /// Turn snapping of gizmo moves on or off.
    ToggleMoveSnap,
    /// Turn snapping of gizmo turns on or off.
    ToggleTurnSnap,
    /// Turn snapping of gizmo scales on or off.
    ToggleScaleSnap,
    /// Snap gizmo moves to multiples of this many millimetres.
    SetMoveStep(f64),
    /// Snap gizmo turns to multiples of this many radians.
    SetTurnStep(f64),
    /// Snap gizmo scales to multiples of this many percent.
    SetScaleStep(f64),
    /// Move the selection one step along `direction`, a unit vector on the pattern plane; the
    /// large step when `large` is set.
    Nudge {
        /// The unit direction of the move.
        direction: DVec2,
        /// Whether the move is the large step.
        large: bool,
    },
    /// Show the internal distances in this mode, or none.
    SetDistanceDisplay(Option<DistanceMode>),
    /// Advance the walk by one nudge step along the fixed outline, or step it back.
    WalkStep {
        /// Whether the walk advances.
        forward: bool,
    },
    /// Walk the moving piece against its path direction, or with it again.
    ToggleWalkReverse,
    /// Reflect the walking piece, or stop reflecting it.
    ToggleWalkMirror,
    /// Set the small and large nudge steps, both in millimetres.
    SetNudgeSteps {
        /// The small step in millimetres.
        step: f64,
        /// The large step in millimetres.
        large: f64,
    },
}

/// What the lock of a `CanvasShared` guards.
#[derive(Debug, Default)]
struct Inner {
    /// The requests that wait for a canvas frame, oldest first.
    requests: Vec<CanvasRequest>,
    /// The settings.
    settings: CanvasSettings,
    /// Whether the settings changed since the last `take_changed_settings`.
    changed: bool,
    /// What the canvas last drew, or `None` before the first frame.
    status: Option<CanvasStatus>,
}

/// The state the canvas commands, the views and the shell share. Copies share one state.
#[derive(Clone, Debug, Default)]
pub(crate) struct CanvasShared(Arc<Mutex<Inner>>);

impl CanvasShared {
    /// The state. A lock poisoned by a panic elsewhere is still used: the state holds plain
    /// values that a panic cannot leave half changed.
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes `request`: a change of setting is applied now, and any other request waits for
    /// the next canvas frame.
    pub(crate) fn post(&self, request: CanvasRequest) {
        let mut guard = self.inner();
        let inner = &mut *guard;
        let settings = &mut inner.settings;
        let before = settings.clone();
        match request {
            CanvasRequest::ToggleGrid => settings.show_grid = !settings.show_grid,
            CanvasRequest::ToggleGridAuto => settings.grid_auto = !settings.grid_auto,
            CanvasRequest::ToggleRulers => settings.show_rulers = !settings.show_rulers,
            CanvasRequest::ToggleGuides => settings.show_guides = !settings.show_guides,
            CanvasRequest::ToggleSeams => settings.show_seams = !settings.show_seams,
            CanvasRequest::ToggleCheckSeams => settings.check_seams = !settings.check_seams,
            CanvasRequest::SetSeamDifference(difference) => {
                settings.seam_difference_mm = difference;
            }
            CanvasRequest::ToggleNames => settings.show_names = !settings.show_names,
            CanvasRequest::ToggleLengths => settings.show_lengths = !settings.show_lengths,
            CanvasRequest::ToggleReferenceOutline => {
                settings.show_reference_outline = !settings.show_reference_outline;
            }
            CanvasRequest::ToggleAutopan => settings.autopan = !settings.autopan,
            CanvasRequest::ToggleLasso => settings.lasso = !settings.lasso,
            CanvasRequest::ToggleSnapGeometry => settings.snap_geometry = !settings.snap_geometry,
            CanvasRequest::ToggleSnapGrid => settings.snap_grid = !settings.snap_grid,
            CanvasRequest::ToggleSmartGuides => settings.smart_guides = !settings.smart_guides,
            CanvasRequest::ToggleSnapGuides => settings.snap_guides = !settings.snap_guides,
            CanvasRequest::SetPieceStyle(style) => settings.piece_style = style,
            CanvasRequest::SetGridSpacing(spacing) => settings.grid_spacing = spacing,
            CanvasRequest::SetSnapStep(step) => settings.snap_step = step,
            CanvasRequest::SetPivotMode(mode) => settings.pivot_mode = mode,
            CanvasRequest::SetGizmoAxes(axes) => settings.gizmo_axes = axes,
            CanvasRequest::ToggleMoveSnap => settings.move_snap = !settings.move_snap,
            CanvasRequest::ToggleTurnSnap => settings.turn_snap = !settings.turn_snap,
            CanvasRequest::ToggleScaleSnap => settings.scale_snap = !settings.scale_snap,
            CanvasRequest::SetMoveStep(step) => settings.move_step = step,
            CanvasRequest::SetTurnStep(step) => settings.turn_step = step,
            CanvasRequest::SetScaleStep(step) => settings.scale_step = step,
            CanvasRequest::SetDistanceDisplay(mode) => settings.distance_display = mode,
            CanvasRequest::SetNudgeSteps { step, large } => {
                settings.nudge_step = step;
                settings.nudge_large_step = large;
            }
            view_request => {
                inner.requests.push(view_request);
                return;
            }
        }
        inner.changed |= inner.settings != before;
    }

    /// Removes and returns the requests that wait for a canvas frame, oldest first.
    pub(crate) fn take_requests(&self) -> Vec<CanvasRequest> {
        std::mem::take(&mut self.inner().requests)
    }

    /// Whether a request waits for a canvas frame.
    pub(crate) fn has_requests(&self) -> bool {
        !self.inner().requests.is_empty()
    }

    /// The settings now.
    pub(crate) fn settings(&self) -> CanvasSettings {
        self.inner().settings.clone()
    }

    /// Replaces the settings with ones read from the settings file. They are not marked as
    /// changed, because the file already holds them.
    pub(crate) fn load_settings(&self, settings: CanvasSettings) {
        self.inner().settings = settings;
    }

    /// The settings, once, if they changed since the last call; `None` otherwise.
    pub(crate) fn take_changed_settings(&self) -> Option<CanvasSettings> {
        let mut inner = self.inner();
        std::mem::take(&mut inner.changed).then(|| inner.settings.clone())
    }

    /// Records what the canvas drew in its last frame.
    pub(crate) fn set_status(&self, status: CanvasStatus) {
        self.inner().status = Some(status);
    }

    /// What the canvas drew in its last frame, or `None` before the first frame.
    pub(crate) fn status(&self) -> Option<CanvasStatus> {
        self.inner().status.clone()
    }
}
