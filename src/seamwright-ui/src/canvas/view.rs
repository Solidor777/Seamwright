// SPDX-License-Identifier: GPL-3.0-only
//! The canvas panel view: it follows the active document, applies the view requests and the
//! navigation gestures, builds and caches the scenes, and draws them.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use egui::{
    Align, Event, Layout, PointerButton as EguiButton, Pos2, Rect, Sense, Ui, UiBuilder, vec2,
};
use glam::{DVec2, dvec2};
use seamwright_cmd::builtin::pattern::{
    CMD_ADD_CURVE_POINT, CMD_ADD_GUIDE, CMD_ADD_POINT, CMD_MOVE,
};
use seamwright_cmd::builtin::{CMD_DELETE, CMD_REVERSE_SEAM, pattern::CMD_UNLOCK};
use seamwright_cmd::{Modifiers, PointerInput, Preview, PreviewShape, Selection, ToolInput};
use seamwright_doc::pattern::measure::WalkPose;
use seamwright_doc::{
    Document, Message, ObjectId, ParamValues, Unit, Value, pattern::PatternGeometry,
};
use seamwright_geom::Aabb;
use seamwright_render::canvas::{
    CanvasPalette, CanvasScene, DisplayOptions, OverlayInput, PickTarget, SceneKey, SeamStyle,
    Viewport, build_overlay, build_scene, grid_lines, guide_lines, scene_key, seam_lines,
};

use super::drag::{self, DragFrame, DragState};
use super::guides::{self, Placing};
use super::measure::{MeasureState, PointerFrame, dimensions};
use super::navigation::{ACTUAL_ZOOM, ZOOM_STEP, autopan_delta, wheel_factor, wheel_pan};
use super::overlap::{OverlapList, OverlapOutcome, show as show_overlap};
use super::paint::{LabelText, Layers, paint_cpu, paint_gpu, paint_labels};
use super::rulers::{self, RulerEvent, RulerView};
use super::select::{
    Frame, PointEdit, SelectState, Under, UnlockKind, cycle, objects_params, tolerance_mm,
    unlock_target,
};
use super::settings::CanvasSettings;
use super::shared::{Backend, CanvasMode, CanvasRequest, CanvasShared, CanvasStatus};
use super::snapping::{Feedback, Snapper, Source, mod_held, shift_held};
use super::tool_input::{ToolFrame, ToolPick, ToolState, constrain, pointer_pick};
use super::transform_frame::{FrameInput, FrameState};
use super::walk::WalkState;
use super::{CMD_ZOOM_FIT, command_id, param_name, zoom_percent_text, zoom_to_params};
use crate::document_area::{paste_entry, selection_entries, show_context_menu_with};
use crate::menu::plain_entry;
use crate::navigation::{WheelAction, nav_button};
use crate::object_list::{ListRow, list_rows, name_in};
use crate::prof::UI;
use crate::units::display_number;
use crate::view_mod::CMD_FOCUS;
use crate::{PanelContext, PanelView, Text, labels};

/// The fraction of the canvas left empty around the pieces when the view fits them.
const FIT_MARGIN: f64 = 0.05;

/// The zoom percentages the zoom field offers besides the two fitting entries.
const ZOOM_CHOICES: [f64; 5] = [25.0, 50.0, 100.0, 200.0, 400.0];

/// The time between frames while a drag pans at the edge, in milliseconds.
const AUTOPAN_FRAME_MS: u64 = 16;

/// The offset of the snap label from the snapped point, in points.
const SNAP_LABEL_OFFSET: egui::Vec2 = vec2(10.0, -8.0);

/// The distance of the zoom field from the corner of the canvas, in points.
const ZOOM_FIELD_INSET: f32 = 8.0;

/// The next id of a view, so each view keeps its own renderer.
static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

/// The document scene and what it was built for.
struct DocumentCache {
    /// The raw handle of the document and the key of the scene, or `None` when no document is
    /// shown. Revisions start at 0 in every document, so the handle is part of what the scene is
    /// built for.
    key: Option<(u64, SceneKey)>,
    /// The number of pieces the scene was built from.
    pieces: usize,
    /// Whether the scene was built with the dark palette.
    dark: bool,
    /// The scene.
    scene: Arc<CanvasScene>,
    /// The generation of the scene.
    generation: u64,
}

/// What the overlay scene depends on.
#[derive(Clone, Debug, PartialEq)]
struct OverlayKey {
    /// The handle and revision of the geometry the highlights were built for.
    geometry: Option<(u64, u64)>,
    /// What the highlights show.
    input: OverlayInput,
    /// The refused tool preview, drawn in the warning colour; empty when nothing is refused.
    warned: OverlayInput,
    /// The view the overlay was built for.
    view: Viewport,
    /// Whether the grid is shown.
    show: bool,
    /// Whether the guide lines are shown.
    guides: bool,
    /// The grid spacing in millimetres.
    spacing: f64,
    /// Whether the spacing follows the zoom.
    auto: bool,
    /// Whether the seams are drawn.
    show_seams: bool,
    /// The difference of side lengths in millimetres above which a seam takes the warning
    /// colour, or `None` while seams are not checked.
    seam_check_mm: Option<f64>,
    /// The seam under the pointer, which is drawn as a selected one.
    lit_seam: Option<ObjectId>,
    /// Whether the dark palette was used.
    dark: bool,
}

/// The grid scene, the overlay scene (highlights, guides and previews) and what they were built
/// for.
struct OverlayCache {
    /// What the scenes were built for.
    key: OverlayKey,
    /// The grid scene, drawn under the pieces.
    grid: Arc<CanvasScene>,
    /// The overlay scene, drawn over the pieces.
    scene: Arc<CanvasScene>,
    /// The generation of both scenes.
    generation: u64,
}

/// The document whose seams a pointer can pick: the active one while seams are shown.
fn pickable_seams<'a>(cx: &'a PanelContext<'_>, settings: &CanvasSettings) -> Option<&'a Document> {
    cx.session()
        .active_document()
        .filter(|_| settings.show_seams)
        .map(|open| open.editor().document())
}

/// The view of the canvas panel.
pub(super) struct CanvasView {
    /// What the view shares with the canvas commands and the shell.
    shared: CanvasShared,
    /// The id that picks this view's renderer.
    id: u64,
    /// The part of the pattern plane shown.
    view: Viewport,
    /// What a click picks.
    mode: CanvasMode,
    /// The document the view shows, as its raw handle.
    handle: Option<u64>,
    /// Whether the document the view shows has had its first frame with room, the only frame
    /// that may fit the view.
    fitted: bool,
    /// The view and fit state of each document the view has shown and then left, by raw handle,
    /// so a document returns with the zoom and centre the user left it with. Entries of documents
    /// no longer open are dropped at the next change of shown document.
    parked: HashMap<u64, (Viewport, bool)>,
    /// The revision of the document at the last frame.
    revision: Option<u64>,
    /// The geometry of the document, by handle and revision.
    geometry: Option<((u64, u64), Arc<PatternGeometry>)>,
    /// The document scene.
    document: Option<DocumentCache>,
    /// The overlay scene.
    overlay: Option<OverlayCache>,
    /// What the pointer has picked and is dragging.
    select: SelectState,
    /// What the pointer is dragging: objects moved by `pattern.move`.
    drag: DragState,
    /// The transform frame's handle gestures and pivot.
    frame: FrameState,
    /// What the pointer is drawing with the running tool.
    tool: ToolState,
    /// The two points measure mode has set.
    measure: MeasureState,
    /// The walk that walk mode has set up.
    walk: WalkState,
    /// The part of the canvas area inside the rulers, or the whole area while they are hidden.
    canvas_area: Rect,
    /// The rectangle the canvas took in the last frame.
    current_rect: Rect,
    /// The rectangle the canvas took in the frame before the last. A paste placed at the pointer
    /// reads the pointer through it: the pointer's screen position is where the user saw the
    /// canvas before the status-bar prompt moved and shrank it, and the viewport keeps its centre
    /// pattern point at the middle of the canvas, so the moved rectangle maps the same screen
    /// position to another pattern point.
    previous_rect: Rect,
    /// The pattern position the rulers count from, in millimetres.
    ruler_origin: DVec2,
    /// The line that previews the guide a ruler drag would place, in millimetres.
    ruler_ghost: Option<Vec<DVec2>>,
    /// The generation the next rebuilt scene takes.
    generation: u64,
    /// Where the last pan step ended while a pan gesture is held.
    pan_from: Option<Pos2>,
    /// Whether the backend has been logged.
    logged: bool,
}

impl CanvasView {
    /// A view that reports to `shared`.
    pub(super) fn new(shared: CanvasShared) -> CanvasView {
        CanvasView {
            shared,
            id: NEXT_VIEW.fetch_add(1, Ordering::Relaxed),
            view: Viewport::new(DVec2::ZERO),
            mode: CanvasMode::Pieces,
            handle: None,
            fitted: false,
            parked: HashMap::new(),
            revision: None,
            geometry: None,
            document: None,
            overlay: None,
            select: SelectState::default(),
            drag: DragState::default(),
            frame: FrameState::default(),
            tool: ToolState::default(),
            measure: MeasureState::default(),
            walk: WalkState::default(),
            canvas_area: Rect::NOTHING,
            current_rect: Rect::NOTHING,
            previous_rect: Rect::NOTHING,
            ruler_origin: DVec2::ZERO,
            ruler_ghost: None,
            generation: 0,
            pan_from: None,
            logged: false,
        }
    }

    /// The geometry of the shown document, if any.
    fn geometry(&self) -> Option<Arc<PatternGeometry>> {
        self.geometry
            .as_ref()
            .map(|(_, geometry)| Arc::clone(geometry))
    }

    /// Follows the active document: parks the view of the document that stopped being active and
    /// restores the view of the one that became active (a document never shown starts with the
    /// default view), rebuilds the geometry when the revision changed, fits the pieces on the
    /// first frame that ever shows the document when it has some (a document first shown with
    /// none keeps the default view, and no later change fits it), and brings a selection that is
    /// off screen into view after an edit.
    fn follow_document(&mut self, cx: &PanelContext<'_>, size: DVec2) {
        let session = cx.session();
        let handle = session.active().map(|handle| handle.raw());
        self.view.size = size;
        if handle != self.handle {
            if let Some(left) = self.handle {
                self.parked.insert(left, (self.view, self.fitted));
            }
            self.parked
                .retain(|raw, _| session.documents().any(|(open, _)| open.raw() == *raw));
            self.handle = handle;
            let (view, fitted) = handle
                .and_then(|raw| self.parked.remove(&raw))
                .unwrap_or((Viewport::new(size), false));
            self.view = view;
            self.view.size = size;
            self.fitted = fitted;
            self.revision = None;
            self.geometry = None;
            self.measure.clear();
            self.walk.clear();
        }
        let (Some(handle), Some(open)) = (handle, session.active_document()) else {
            self.geometry = None;
            return;
        };
        let document = open.editor().document();
        let revision = document.revision();
        if self.geometry.as_ref().map(|(key, _)| *key) != Some((handle, revision)) {
            let geometry = Arc::new(PatternGeometry::build(document));
            self.geometry = Some(((handle, revision), geometry));
        }
        let changed = self.revision.is_some_and(|last| last != revision);
        self.revision = Some(revision);
        let Some(geometry) = self.geometry() else {
            return;
        };
        let has_room = size.x >= 1.0 && size.y >= 1.0;
        if !self.fitted && has_room {
            if geometry.bounds().is_some() {
                self.fit(geometry.bounds());
            }
            self.fitted = true;
        } else if changed
            && let Some(bounds) = selection_bounds(&geometry, open.selection().ids())
            && !self.view.visible().intersects(bounds)
        {
            self.view.centre = bounds.centre();
        }
    }

    /// Fits `bounds` into `canvas_area`, the part of the canvas the rulers leave free, with
    /// `FIT_MARGIN` of that part empty around them, and shifts the centre so the pieces sit clear
    /// of the rulers on the left and top edges. No bounds gives the default view.
    fn fit(&mut self, bounds: Option<Aabb>) {
        let left = f64::from((self.canvas_area.min.x - self.current_rect.min.x).max(0.0));
        let top = f64::from((self.canvas_area.min.y - self.current_rect.min.y).max(0.0));
        let mut free = self.view;
        free.size = dvec2(
            (self.view.size.x - left).max(1.0),
            (self.view.size.y - top).max(1.0),
        );
        free.fit(bounds, FIT_MARGIN);
        self.view.zoom = free.zoom;
        self.view.centre = if bounds.is_some() {
            free.centre + dvec2(-left, top) / (2.0 * free.zoom)
        } else {
            free.centre
        };
    }

    /// Fits the selected pieces, lines and points in the canvas, or every piece when nothing
    /// is selected or the selection has no position.
    fn frame_selection(&mut self, cx: &PanelContext<'_>) {
        let geometry = self.geometry();
        let selected = cx
            .session()
            .active_document()
            .zip(geometry.as_ref())
            .and_then(|(open, geometry)| selection_bounds(geometry, open.selection().ids()));
        let bounds = selected.or_else(|| geometry.as_ref().and_then(|geometry| geometry.bounds()));
        self.fit(bounds);
    }

    /// Applies the requests the commands posted since the last frame.
    ///
    /// `CanvasRequest::PlaceAtPointer` sends a click at the pointer to the running tool when the
    /// pointer is over the canvas; a pointer elsewhere leaves the tool waiting for a click.
    fn apply_requests(&mut self, ui: &Ui, cx: &mut PanelContext<'_>) {
        let geometry = self.geometry();
        let centre = self.view.size / 2.0;
        for request in self.shared.take_requests() {
            match request {
                CanvasRequest::ZoomIn => self.view.zoom_about(centre, ZOOM_STEP),
                CanvasRequest::ZoomOut => self.view.zoom_about(centre, 1.0 / ZOOM_STEP),
                CanvasRequest::ZoomFit => {
                    let bounds = geometry.as_ref().and_then(|geometry| geometry.bounds());
                    self.fit(bounds);
                }
                CanvasRequest::ZoomActual => {
                    self.view.zoom_about(centre, ACTUAL_ZOOM / self.view.zoom);
                }
                CanvasRequest::ZoomTo(percent) => {
                    let factor = ACTUAL_ZOOM * percent / 100.0 / self.view.zoom;
                    self.view.zoom_about(centre, factor);
                }
                CanvasRequest::SelectNext | CanvasRequest::SelectPrevious => {
                    let forward = request == CanvasRequest::SelectNext;
                    let selection = cx
                        .session()
                        .active_document()
                        .map(|open| open.selection().ids().to_vec())
                        .unwrap_or_default();
                    let chosen = geometry
                        .as_ref()
                        .and_then(|geometry| cycle(geometry, self.mode, &selection, forward));
                    if let Some(id) = chosen {
                        cx.set_selection(Selection::from_ids([id]));
                    }
                }
                CanvasRequest::SetMode(mode) => {
                    if mode != self.mode {
                        self.measure.clear();
                        self.walk.clear();
                    }
                    self.mode = mode;
                    cx.cancel_tool();
                }
                CanvasRequest::DropToolGesture => self.tool.drop_gesture(),
                CanvasRequest::WalkStep { forward } => {
                    let step = self.shared.settings().nudge_step;
                    self.walk.step(if forward { step } else { -step });
                }
                CanvasRequest::ToggleWalkReverse => self.walk.toggle_reverse(),
                CanvasRequest::ToggleWalkMirror => self.walk.toggle_mirror(),
                CanvasRequest::Nudge { direction, large } => {
                    let settings = self.shared.settings();
                    let step = if large {
                        settings.nudge_large_step
                    } else {
                        settings.nudge_step
                    };
                    let selected = cx
                        .session()
                        .active_document()
                        .is_some_and(|open| !open.selection().ids().is_empty());
                    if selected {
                        let mut params = ParamValues::new();
                        params.insert(param_name("delta"), Value::Point(direction * step));
                        cx.run_command(command_id(CMD_MOVE), params, None);
                    }
                }
                CanvasRequest::PlaceAtPointer => {
                    let hover = ui.input(|input| input.pointer.hover_pos());
                    let over = hover.filter(|pos| self.canvas_area.contains(*pos));
                    if let Some(pos) = over {
                        let before = self.previous_rect;
                        let mut seen = self.view;
                        seen.size = dvec2(f64::from(before.width()), f64::from(before.height()));
                        let at = super::select::world_of(&seen, before, pos);
                        let tolerance = super::select::tolerance_mm(&self.view);
                        cx.tool_input(ToolInput::Pointer(PointerInput::click(at, tolerance)));
                    }
                }
                _ => {}
            }
        }
    }

    /// Applies the pan gesture, the wheel and the pan at the edge to the view.
    fn navigate(
        &mut self,
        ui: &Ui,
        cx: &PanelContext<'_>,
        rect: Rect,
        response: &egui::Response,
        settings: &CanvasSettings,
    ) {
        let navigation = *cx.navigation();
        let platform = cx.platform();
        let (events, held) = ui.input(|input| (input.events.clone(), input.keys_down.clone()));
        let hover = ui.input(|input| input.pointer.hover_pos());
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if rect.contains(pos) => {
                    let wanted = navigation.pan.is_some_and(|gesture| {
                        gesture.is_pressed_by(button, modifiers, platform, &held)
                    });
                    if wanted {
                        self.pan_from = Some(pos);
                    }
                }
                Event::PointerButton {
                    button,
                    pressed: false,
                    ..
                } if navigation
                    .pan
                    .is_some_and(|gesture| gesture.button == nav_button(button)) =>
                {
                    self.pan_from = None;
                }
                Event::PointerMoved(pos) => {
                    if let Some(from) = self.pan_from {
                        let moved = pos - from;
                        self.view
                            .pan_pixels(dvec2(f64::from(moved.x), f64::from(moved.y)));
                        self.pan_from = Some(pos);
                    }
                }
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if response.contains_pointer() => {
                    let zooms = match navigation.wheel {
                        WheelAction::Zoom => true,
                        WheelAction::Pan => modifiers.command,
                    };
                    if zooms {
                        let at = hover.unwrap_or(rect.center()) - rect.min;
                        let at = dvec2(f64::from(at.x), f64::from(at.y));
                        self.view
                            .zoom_about(at, wheel_factor(unit, f64::from(delta.y)));
                    } else {
                        let step = wheel_pan(unit, delta, rect.height());
                        self.view
                            .pan_pixels(dvec2(f64::from(step.x), f64::from(step.y)));
                    }
                }
                _ => {}
            }
        }
        if settings.autopan && response.dragged_by(EguiButton::Primary) {
            if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                let step = autopan_delta(rect, pos);
                self.view
                    .pan_pixels(dvec2(f64::from(step.x), f64::from(step.y)));
            }
            ui.ctx()
                .request_repaint_after(Duration::from_millis(AUTOPAN_FRAME_MS));
        }
    }

    /// Reads this frame's pointer events for selection and queues the selection they ask for.
    fn select(
        &mut self,
        ui: &Ui,
        cx: &mut PanelContext<'_>,
        rect: Rect,
        response: &egui::Response,
    ) {
        if matches!(self.mode, CanvasMode::Measure | CanvasMode::Walk) {
            return;
        }
        let events = ui.input(|input| input.events.clone());
        let time = ui.input(|input| input.time);
        let geometry = self.geometry();
        let selection = cx
            .session()
            .active_document()
            .map(|open| open.selection().ids().to_vec())
            .unwrap_or_default();
        let pointer = self.pointer_over_canvas(ui, response);
        let tool_running = cx.session().active_tool().is_some();
        let shift = ui.input(|input| input.modifiers.shift);
        let settings = self.shared.settings();
        let held = mod_held(&events, ui.input(|input| input.modifiers.command));
        let snap = Snapper::new(geometry.as_deref(), &self.view, &settings, held);
        let grips = self.frame.update(&FrameInput {
            events: &events,
            rect,
            view: &self.view,
            geometry: geometry.as_deref(),
            mode: self.mode,
            selection: &selection,
            pointer,
            active: self.pan_from.is_none(),
            tool_running,
            shift,
        });
        let grabbed = grips.grabbed;
        drag::apply(grips.effects, cx);
        let moves = self.drag.update(&DragFrame {
            events: &events,
            rect,
            inner: self.canvas_area,
            view: &self.view,
            geometry: geometry.as_deref(),
            mode: self.mode,
            selection: &selection,
            seams: pickable_seams(cx, &settings),
            pointer,
            active: self.pan_from.is_none() && !grabbed,
            tool_running,
            shift,
            snap,
        });
        drag::apply(moves, cx);
        let frame = Frame {
            events: &events,
            rect,
            view: &self.view,
            geometry: geometry.as_deref(),
            mode: self.mode,
            selection: &selection,
            seams: pickable_seams(cx, &settings),
            pointer,
            active: self.pan_from.is_none() && !grabbed,
            tool_running,
            action_begun: cx.env().action_begun,
            lasso: settings.lasso,
            time,
        };
        if let Some(ids) = self.select.update(&frame) {
            cx.set_selection(Selection::from_ids(ids));
        }
    }

    /// The object of the pattern under the pointer, or `None` over a seam or empty canvas.
    fn hovered_object(&self) -> Option<PickTarget> {
        match self.select.hover {
            Some(Under::Object(target)) => Some(target),
            _ => None,
        }
    }

    /// Reads this frame's pointer events for measure mode or walk mode, unless a tool runs and
    /// owns the pointer.
    fn measure_walk(
        &mut self,
        ui: &Ui,
        cx: &PanelContext<'_>,
        rect: Rect,
        response: &egui::Response,
    ) {
        if !matches!(self.mode, CanvasMode::Measure | CanvasMode::Walk)
            || cx.session().active_tool().is_some()
        {
            return;
        }
        let events = ui.input(|input| input.events.clone());
        let geometry = self.geometry();
        let settings = self.shared.settings();
        let held = mod_held(&events, ui.input(|input| input.modifiers.command));
        let pointer = self.pointer_over_canvas(ui, response);
        let frame = PointerFrame {
            events: &events,
            rect,
            view: &self.view,
            geometry: geometry.as_deref(),
            pointer,
            active: self.pan_from.is_none(),
            snap: Snapper::new(geometry.as_deref(), &self.view, &settings, held),
        };
        match self.mode {
            CanvasMode::Measure => self.measure.update(&frame),
            _ => self.walk.update(&frame),
        }
    }

    /// The pose of the walk, in walk mode once both starts are set.
    fn current_walk(&self) -> Option<WalkPose> {
        if self.mode != CanvasMode::Walk {
            return None;
        }
        let geometry = self.geometry()?;
        self.walk.pose(&geometry)
    }

    /// The text notes of this frame with the pattern position each hangs from, in millimetres:
    /// the measurement readout, the walk readout, the lengths of the internal distance display
    /// and the running tool's note `tool_note`.
    fn notes(
        &self,
        cx: &PanelContext<'_>,
        walk: Option<&WalkPose>,
        tool_note: Option<&(DVec2, Message)>,
    ) -> Vec<(DVec2, String)> {
        let strings = cx.strings();
        let units = cx.units();
        let length = |mm: f64| display_number(units, Unit::Millimetre, mm);
        let geometry = self.geometry();
        let mut notes = Vec::new();
        let reading = (self.mode == CanvasMode::Measure)
            .then(|| self.measure.reading(geometry.as_deref(), &self.view))
            .flatten();
        if let Some(reading) = reading {
            let offset = reading.offset();
            let (distance, dx, dy) = (
                length(reading.distance()),
                length(offset.x),
                length(offset.y),
            );
            let angle = display_number(units, Unit::Radian, reading.angle());
            let args = [
                ("distance", distance.as_str()),
                ("dx", dx.as_str()),
                ("dy", dy.as_str()),
                ("angle", angle.as_str()),
            ];
            let mut text = strings.format(Text::MeasureReadout, &args);
            if let Some(along) = reading.along {
                let forward = length(along.forward);
                let line = match along.backward {
                    Some(backward) => {
                        let backward = length(backward);
                        let args = [
                            ("forward", forward.as_str()),
                            ("backward", backward.as_str()),
                        ];
                        strings.format(Text::MeasureAlong, &args)
                    }
                    None => {
                        strings.format(Text::MeasureAlongOpen, &[("forward", forward.as_str())])
                    }
                };
                text = format!("{text}\n{line}");
            }
            notes.push(((reading.from + reading.to) / 2.0, text));
        }
        if let (Some(pose), Some(geometry)) = (walk, geometry.as_deref()) {
            let walked = length(self.walk.walked());
            let gap = self
                .walk
                .gap(geometry)
                .map_or_else(|| strings.text(Text::WalkNoMark).to_owned(), length);
            let args = [("walked", walked.as_str()), ("gap", gap.as_str())];
            notes.push((pose.fixed_point, strings.format(Text::WalkReadout, &args)));
        }
        if let (Some(mode), Some(geometry)) =
            (self.shared.settings().distance_display, geometry.as_deref())
        {
            let selection = cx
                .session()
                .active_document()
                .map(|open| open.selection().ids().to_vec())
                .unwrap_or_default();
            for line in dimensions(geometry, &selection, mode) {
                notes.push(((line.from + line.to) / 2.0, length(line.length)));
            }
        }
        if let Some((at, message)) = tool_note {
            let registry = cx.session().registry();
            notes.push((*at, strings.message(registry, message, units)));
        }
        notes
    }

    /// Runs the point edits that this frame's clicks asked for: adding a point on a segment, or a
    /// curve point on a line or spline.
    fn run_point_edits(&mut self, cx: &mut PanelContext<'_>) {
        for edit in std::mem::take(&mut self.select.edits) {
            let (command, params) = match edit {
                PointEdit::Insert { segment, distance } => (
                    CMD_ADD_POINT,
                    drag::params(&[
                        ("segment", Value::Ref(Some(segment))),
                        ("distance", Value::mm(distance)),
                    ]),
                ),
                PointEdit::CurvePoint { segment, at } => (
                    CMD_ADD_CURVE_POINT,
                    drag::params(&[
                        ("segment", Value::Ref(Some(segment))),
                        ("at", Value::Point(at)),
                    ]),
                ),
            };
            cx.run_command(command_id(command), params, None);
        }
    }

    /// Reads this frame's gestures on the rulers: the corner square sets or resets the ruler
    /// origin, and a drag from a strip previews a guide and, on release inside the canvas, places
    /// it with `pattern.add_guide`.
    fn ruler_gestures(
        &mut self,
        ui: &mut Ui,
        cx: &mut PanelContext<'_>,
        rect: Rect,
        settings: &CanvasSettings,
    ) {
        self.ruler_ghost = None;
        if !settings.show_rulers {
            return;
        }
        let name = cx.strings().text(Text::CanvasRulerCorner).to_owned();
        let events = ui.input(|input| input.events.clone());
        let shift = shift_held(&events, ui.input(|input| input.modifiers.shift));
        let units = *cx.units();
        let has_document = cx.session().active().is_some();
        for event in rulers::interact(ui, rect, &name, self.id) {
            match event {
                RulerEvent::SetOrigin(pos) => {
                    self.ruler_origin = super::select::world_of(&self.view, rect, pos);
                }
                RulerEvent::ResetOrigin => self.ruler_origin = DVec2::ZERO,
                RulerEvent::Guide {
                    vertical,
                    at,
                    released,
                } => {
                    let placing = Placing {
                        rect,
                        inner: self.canvas_area,
                        view: &self.view,
                        origin: self.ruler_origin,
                        units: &units,
                        shift,
                    };
                    let Some(coordinate) = placing.coordinate(vertical, at) else {
                        continue;
                    };
                    if released && has_document {
                        let params = guides::add_params(vertical, coordinate);
                        cx.run_command(command_id(CMD_ADD_GUIDE), params, None);
                    } else if !released {
                        self.ruler_ghost = Some(guides::ghost(&self.view, vertical, coordinate));
                    }
                }
            }
        }
    }

    /// The pointer position when the pointer is over the canvas and not over the rulers.
    fn pointer_over_canvas(&self, ui: &Ui, response: &egui::Response) -> Option<Pos2> {
        let pointer = response
            .contains_pointer()
            .then(|| ui.input(|input| input.pointer.hover_pos()))
            .flatten()?;
        self.canvas_area.contains(pointer).then_some(pointer)
    }

    /// Reads this frame's pointer events for the running tool and queues the inputs they
    /// complete.
    fn tool_gesture(
        &mut self,
        ui: &Ui,
        cx: &mut PanelContext<'_>,
        rect: Rect,
        response: &egui::Response,
    ) {
        let events = ui.input(|input| input.events.clone());
        let prompt = cx.session().tool_prompt();
        let geometry = self.geometry();
        let settings = self.shared.settings();
        let held = mod_held(&events, ui.input(|input| input.modifiers.command));
        let frame = ToolFrame {
            events: &events,
            rect,
            view: &self.view,
            geometry: geometry.as_deref(),
            prompt: prompt.as_ref(),
            pointer: self.pointer_over_canvas(ui, response),
            active: self.pan_from.is_none(),
            snap: Snapper::new(geometry.as_deref(), &self.view, &settings, held),
            time: ui.input(|input| input.time),
        };
        for pick in self.tool.update(&frame) {
            match pick {
                ToolPick::Input(input) => cx.tool_input(input),
                ToolPick::DoubleClick => cx.double_click(),
            }
        }
    }

    /// The snap that the pointer shows: for a running drag, the candidate for its grabbed point;
    /// for a running tool that takes a pointer pick, the candidate for the pointer at `cursor`
    /// (millimetres) after the Shift constraint. `None` when neither runs, or when the tool's pick
    /// asks for no snapping.
    fn snap_feedback(
        &self,
        ui: &Ui,
        cx: &PanelContext<'_>,
        cursor: Option<DVec2>,
    ) -> Option<Feedback> {
        let geometry = self.geometry();
        let events = ui.input(|input| input.events.clone());
        let held = mod_held(&events, ui.input(|input| input.modifiers.command));
        let settings = self.shared.settings();
        let snapper = Snapper::new(geometry.as_deref(), &self.view, &settings, held);
        if let Some((grabbed, exclude, source)) = self.drag.probe() {
            let outcome = snapper.snap(grabbed, exclude);
            return Some(Feedback { outcome, source });
        }
        let (_, anchor, snaps) = cx.session().tool_prompt().as_ref().and_then(pointer_pick)?;
        if !snaps {
            return None;
        }
        let shift = ui.input(|state| state.modifiers.shift);
        let raw = constrain(anchor, shift, cursor?);
        let outcome = snapper.snap(raw, &BTreeSet::new());
        Some(Feedback {
            outcome,
            source: Source::Cursor,
        })
    }

    /// The gesture that releasing the held tool button at the pointer now would complete, or
    /// `None` when no button is held for a pointer pick.
    fn held_gesture(&self, ui: &Ui, rect: Rect, keys: &egui::Modifiers) -> Option<PointerInput> {
        let at = ui.input(|state| state.pointer.latest_pos())?;
        let geometry = self.geometry();
        let events = ui.input(|input| input.events.clone());
        let held = mod_held(&events, keys.command);
        let settings = self.shared.settings();
        let snapper = Snapper::new(geometry.as_deref(), &self.view, &settings, held);
        self.tool.pending((&self.view, rect), snapper, at, keys)
    }

    /// What the overlay shows: the selection, the hovered object, the box being dragged, the
    /// running tool's preview of the gesture a release or click now would complete, with the
    /// pointer at `cursor` (millimetres) when no button is held, and the snap `feedback`.
    ///
    /// The second input holds the preview's shapes, and nothing else, when the preview says a
    /// click would be refused; the first holds them otherwise. The preview returned has no shapes.
    fn overlay_input(
        &self,
        ui: &Ui,
        cx: &PanelContext<'_>,
        rect: Rect,
        (cursor, feedback, walk): (Option<DVec2>, Option<&Feedback>, Option<&WalkPose>),
    ) -> (OverlayInput, OverlayInput, Preview) {
        let selection = cx
            .session()
            .active_document()
            .map(|open| open.selection().ids().to_vec())
            .unwrap_or_default();
        let mut input = OverlayInput {
            selection,
            hover: self.hovered_object(),
            show_handles: self.mode == CanvasMode::Points,
            rubber_band: self.select.rubber_band(rect, &self.view),
            ..OverlayInput::default()
        };
        let anchor = cx
            .session()
            .tool_prompt()
            .as_ref()
            .and_then(pointer_pick)
            .and_then(|(_, anchor, _)| anchor);
        let shift = ui.input(|state| state.modifiers.shift);
        let tool_snap = feedback.filter(|feedback| feedback.source == Source::Cursor);
        let keys = ui.input(|state| state.modifiers);
        let held = self.held_gesture(ui, rect, &keys);
        let pointer = held.or_else(|| {
            let cursor = cursor?;
            let at = tool_snap.map_or_else(
                || constrain(anchor, shift, cursor),
                |feedback| feedback.outcome.point,
            );
            let mut pointer = PointerInput::click(at, tolerance_mm(&self.view));
            pointer.modifiers = Modifiers {
                alt: keys.alt,
                shift: keys.shift,
                ..Modifiers::default()
            };
            Some(pointer)
        });
        let mut preview = pointer
            .and_then(|pointer| cx.session().tool_preview(&pointer))
            .unwrap_or_default();
        let mut warned = OverlayInput::default();
        let shapes = if preview.refused.is_some() {
            &mut warned
        } else {
            &mut input
        };
        for shape in std::mem::take(&mut preview.shapes) {
            match shape {
                PreviewShape::Point(at) => shapes.preview_points.push(at),
                PreviewShape::Polyline { points, closed } => {
                    shapes.preview_lines.push((points, closed));
                }
            }
        }
        if let Some(line) = &self.ruler_ghost {
            input.preview_lines.push((line.clone(), false));
        }
        if let Some(feedback) = feedback {
            feedback.add_to(&mut input);
        }
        if self.shared.settings().show_reference_outline {
            for outline in self.drag.reference() {
                input.preview_lines.push((outline.clone(), true));
            }
        }
        if let Some(geometry) = self.geometry() {
            let selected = input.selection.clone();
            self.frame
                .draw(&mut input, &geometry, &selected, self.mode, &self.view);
            match self.mode {
                CanvasMode::Measure => self.measure.add_to(&mut input),
                CanvasMode::Walk => self.walk.add_to(&mut input, &geometry, walk),
                _ => {}
            }
            if let Some(mode) = self.shared.settings().distance_display {
                let lines = dimensions(&geometry, &selected, mode);
                for line in lines {
                    input.preview_lines.push((vec![line.from, line.to], false));
                }
            }
        }
        (input, warned, preview)
    }

    /// Shows the context menu of the last right-click. An unlocked object offers Copy, Paste in
    /// Place, Delete and Lock Selected, which run on the selection (the right-click selected the
    /// object when it was not selected). A locked object offers Paste in Place and one entry that
    /// unlocks the object holding the lock: the object itself, or the piece or contour that owns
    /// it. A seam offers Reverse Seam and Delete. Empty canvas offers Paste in Place. The shared
    /// entries follow in every case.
    fn context_menu(&self, response: &egui::Response, cx: &mut PanelContext<'_>) {
        let target = self.select.context;
        let held = target.and_then(|target| {
            self.geometry()
                .zip(cx.session().active_document())
                .and_then(|(geometry, open)| {
                    unlock_target(&geometry, open.editor().document(), target.id())
                })
        });
        show_context_menu_with(response, cx, |ui, cx| {
            match target {
                None => {
                    paste_entry(ui, cx);
                    return;
                }
                Some(Under::Seam(_)) => {
                    for id in [CMD_REVERSE_SEAM, CMD_DELETE] {
                        cx.command_menu_item(ui, &command_id(id));
                    }
                    return;
                }
                Some(Under::Object(_)) => {}
            }
            let Some((holder, kind)) = held else {
                selection_entries(ui, cx);
                return;
            };
            paste_entry(ui, cx);
            let unlock = command_id(CMD_UNLOCK);
            let label = match kind {
                UnlockKind::Object => cx.command_name(&unlock),
                UnlockKind::Piece => Some(cx.strings().text(Text::CanvasUnlockPiece).to_owned()),
                UnlockKind::Contour => {
                    Some(cx.strings().text(Text::CanvasUnlockContour).to_owned())
                }
            };
            if let Some(label) = label
                && plain_entry(ui, &label, true, false)
            {
                cx.run_command(unlock, objects_params(holder), None);
            }
        });
    }

    /// The pieces of the active document as the object list names them.
    fn piece_rows(cx: &PanelContext<'_>) -> Vec<ListRow> {
        cx.session()
            .active_document()
            .map_or_else(Vec::new, |open| {
                let editor = open.editor();
                list_rows(editor.document(), cx.strings(), editor.catalog()).pieces
            })
    }

    /// The text of an overlap list entry for `target`, or `None` for a kind the list does not
    /// offer.
    fn hit_label(cx: &PanelContext<'_>, pieces: &[ListRow], target: PickTarget) -> Option<String> {
        let strings = cx.strings();
        match target {
            PickTarget::Piece(id) => name_in(pieces, id).map(str::to_owned),
            PickTarget::Contour(_) => Some(strings.text(Text::CanvasHitContour).to_owned()),
            PickTarget::Point(_) => Some(strings.text(Text::CanvasHitPoint).to_owned()),
            PickTarget::Segment { .. } => Some(strings.text(Text::CanvasHitSegment).to_owned()),
            PickTarget::Handle { .. } | PickTarget::Guide(_) => None,
        }
    }

    /// Shows the overlap list an Alt-click opened. Choosing an entry selects its object, or adds
    /// it with Shift; Escape or a click elsewhere closes the list.
    fn overlap_list(&mut self, ui: &Ui, cx: &mut PanelContext<'_>) {
        let Some(list) = self.select.overlap.take() else {
            return;
        };
        let pieces = Self::piece_rows(cx);
        let hits: Vec<PickTarget> = list
            .hits
            .iter()
            .copied()
            .filter(|hit| Self::hit_label(cx, &pieces, *hit).is_some())
            .collect();
        let labels: Vec<String> = hits
            .iter()
            .filter_map(|hit| Self::hit_label(cx, &pieces, *hit))
            .collect();
        let list = OverlapList { hits, ..list };
        match show_overlap(ui.ctx(), self.id, &list, &labels) {
            OverlapOutcome::Open => self.select.overlap = Some(list),
            OverlapOutcome::Closed => {}
            OverlapOutcome::Chosen { object, add } => {
                let mut ids = if add {
                    cx.session()
                        .active_document()
                        .map(|open| open.selection().ids().to_vec())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                ids.retain(|id| *id != object);
                ids.push(object);
                cx.set_selection(Selection::from_ids(ids));
            }
        }
    }

    /// The layers to draw: the grid, the document scene and the overlay, rebuilt when what they depend on
    /// changed.
    fn layers(
        &mut self,
        settings: &CanvasSettings,
        dark: bool,
        (input, warned): (OverlayInput, OverlayInput),
        document_now: Option<&Document>,
    ) -> Layers {
        let palette = palette_of(dark);
        let options = DisplayOptions {
            style: settings.piece_style,
            show_vertices: self.mode == CanvasMode::Points,
            show_names: settings.show_names,
            show_lengths: settings.show_lengths,
            show_guides: settings.show_guides,
        };
        let wanted =
            self.geometry
                .as_ref()
                .zip(self.revision)
                .map(|(((handle, _), _), revision)| {
                    (*handle, scene_key(revision, &self.view, &options))
                });
        let document = match self.document.take() {
            Some(cache) if cache.key == wanted && cache.dark == dark => cache,
            _ => {
                seamwright_prof::scope!(UI, "canvas.scene");
                let geometry = self.geometry();
                let pieces = geometry
                    .as_ref()
                    .map_or(0, |geometry| geometry.pieces().len());
                let scene = match geometry {
                    Some(geometry) => build_scene(&geometry, &self.view, &options, &palette),
                    None => CanvasScene::default(),
                };
                self.generation += 1;
                DocumentCache {
                    key: wanted,
                    pieces,
                    dark,
                    scene: Arc::new(scene),
                    generation: self.generation,
                }
            }
        };
        let key = OverlayKey {
            geometry: self.geometry.as_ref().map(|(key, _)| *key),
            input,
            warned,
            view: self.view,
            show: settings.show_grid,
            guides: settings.show_guides,
            spacing: settings.grid_spacing,
            auto: settings.grid_auto,
            show_seams: settings.show_seams,
            seam_check_mm: settings.seam_check_mm(),
            lit_seam: match self.select.hover {
                Some(Under::Seam(hit)) => Some(hit.seam),
                _ => None,
            },
            dark,
        };
        let overlay = match self.overlay.take() {
            Some(cache) if cache.key == key => cache,
            _ => {
                seamwright_prof::scope!(UI, "canvas.overlay");
                let mut scene = match self.geometry() {
                    Some(geometry) => build_overlay(&geometry, &self.view, &key.input, &palette),
                    None => CanvasScene {
                        origin: self.view.centre,
                        ..CanvasScene::default()
                    },
                };
                if let Some(geometry) = self.geometry() {
                    let mut lines =
                        guide_lines(&geometry, &self.view, &options, scene.origin, &palette);
                    if let Some(document) = document_now.filter(|_| key.show_seams) {
                        let mut selected = key.input.selection.clone();
                        selected.extend(key.lit_seam);
                        let style = SeamStyle {
                            selected: &selected,
                            check_mm: key.seam_check_mm,
                        };
                        lines.extend(seam_lines(
                            document,
                            &geometry,
                            &self.view,
                            &style,
                            scene.origin,
                            &palette,
                        ));
                    }
                    scene.lines.splice(0..0, lines);
                    let warning = CanvasPalette {
                        preview: palette.warning,
                        ..palette.clone()
                    };
                    let refused = build_overlay(&geometry, &self.view, &key.warned, &warning);
                    scene.lines.extend(refused.lines);
                    scene.points.extend(refused.points);
                }
                let grid = CanvasScene {
                    origin: scene.origin,
                    lines: if key.show {
                        grid_lines(&self.view, key.spacing, key.auto, scene.origin, &palette)
                    } else {
                        Vec::new()
                    },
                    ..CanvasScene::default()
                };
                self.generation += 1;
                OverlayCache {
                    key,
                    grid: Arc::new(grid),
                    scene: Arc::new(scene),
                    generation: self.generation,
                }
            }
        };
        let layers = Layers {
            grid: Arc::clone(&overlay.grid),
            grid_generation: overlay.generation,
            document: Arc::clone(&document.scene),
            document_generation: document.generation,
            overlay: Arc::clone(&overlay.scene),
            overlay_generation: overlay.generation,
        };
        self.document = Some(document);
        self.overlay = Some(overlay);
        layers
    }

    /// The zoom field in the bottom-right corner of the canvas.
    fn zoom_field(&self, ui: &mut Ui, cx: &mut PanelContext<'_>, rect: Rect) {
        let area = rect.shrink(ZOOM_FIELD_INSET);
        let layout = Layout::bottom_up(Align::Max);
        let mut field = ui.new_child(UiBuilder::new().max_rect(area).layout(layout));
        let shown = zoom_percent_text(cx.strings(), self.view.zoom);
        let combo = egui::ComboBox::from_id_salt(("canvas_zoom", self.id))
            .selected_text(shown.clone())
            .width(90.0)
            .show_ui(&mut field, |ui| {
                let fit_all = cx.strings().text(Text::CanvasFitAll).to_owned();
                if ui.button(fit_all).clicked() {
                    cx.invoke(command_id(CMD_ZOOM_FIT));
                }
                let fit_selection = cx.strings().text(Text::CanvasFitSelection).to_owned();
                if ui.button(fit_selection).clicked() {
                    cx.invoke(command_id(CMD_FOCUS));
                }
                for percent in ZOOM_CHOICES {
                    let text = zoom_percent_text(cx.strings(), ACTUAL_ZOOM * percent / 100.0);
                    if ui.button(text).clicked() {
                        cx.run_command(
                            command_id(super::CMD_ZOOM_TO),
                            zoom_to_params(percent),
                            None,
                        );
                    }
                }
            });
        let response = combo.response.accessible_name(shown);
        labels::tipped(response, cx.strings().text(Text::CanvasZoomTip));
    }
}

impl PanelView for CanvasView {
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let name = cx.strings().text(Text::CanvasArea).to_owned();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let response = response.accessible_name(name);
        crate::control::mark_panel(&response);
        let size = dvec2(f64::from(rect.width()), f64::from(rect.height()));
        self.previous_rect = self.current_rect;
        self.current_rect = rect;
        let dark = ui.visuals().dark_mode;
        let palette = palette_of(dark);
        let settings = self.shared.settings();

        self.canvas_area = if settings.show_rulers {
            rulers::strips(rect).inner
        } else {
            rect
        };
        self.follow_document(cx, size);
        if cx.take_frame_request() {
            self.frame_selection(cx);
        }
        let took_requests = self.shared.has_requests();
        self.apply_requests(ui, cx);
        if took_requests {
            ui.ctx().request_repaint();
        }
        self.ruler_gestures(ui, cx, rect, &settings);
        self.navigate(ui, cx, rect, &response, &settings);
        {
            seamwright_prof::scope!(UI, "canvas.pick");
            self.select(ui, cx, rect, &response);
        }
        self.run_point_edits(cx);
        self.tool_gesture(ui, cx, rect, &response);
        self.measure_walk(ui, cx, rect, &response);

        let cursor = response.hover_pos().map(|pos| {
            let local = pos - rect.min;
            self.view
                .to_world(dvec2(f64::from(local.x), f64::from(local.y)))
        });
        let feedback = self.snap_feedback(ui, cx, cursor);
        let walk = self.current_walk();
        let (overlay, warned, preview) =
            self.overlay_input(ui, cx, rect, (cursor, feedback.as_ref(), walk.as_ref()));
        let lines = overlay.preview_lines.iter().chain(&warned.preview_lines);
        let preview_lines: Vec<_> = lines.cloned().collect();
        let document = cx
            .session()
            .active_document()
            .map(|open| open.editor().document());
        let layers = self.layers(&settings, dark, (overlay, warned), document);
        let painter = ui.painter_at(rect);
        let background = palette.background.0;
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_premultiplied(
                background[0],
                background[1],
                background[2],
                background[3],
            ),
        );
        let backend = {
            seamwright_prof::scope!(UI, "canvas.submit");
            if cx.gpu_available() {
                paint_gpu(&painter, rect, self.id, &self.view, &layers);
                Backend::Gpu
            } else {
                paint_cpu(&painter, rect, &self.view, &layers);
                Backend::Cpu
            }
        };
        if !self.logged {
            tracing::info!(?backend, "the pattern canvas is drawing");
            self.logged = true;
        }
        let pieces = Self::piece_rows(cx);
        let text = LabelText {
            pieces: &pieces,
            units: cx.units(),
        };
        paint_labels(
            &painter,
            rect,
            &self.view,
            &layers.document,
            &palette,
            &text,
        );
        if settings.show_rulers {
            let rulers = RulerView {
                rect,
                view: &self.view,
                origin: self.ruler_origin,
                units: cx.units(),
                palette: &palette,
            };
            rulers.paint(&painter);
        }

        let label = feedback.as_ref().and_then(|f| f.label(cx.strings()));
        let label_rect = label.map(|(at, words)| {
            let screen = self.view.to_screen(at);
            let at = rect.min + vec2(screen.x as f32, screen.y as f32) + SNAP_LABEL_OFFSET;
            let text = palette.text.0;
            painter.with_clip_rect(rect).text(
                at,
                egui::Align2::LEFT_BOTTOM,
                words,
                egui::FontId::proportional(12.0),
                egui::Color32::from_rgba_premultiplied(text[0], text[1], text[2], text[3]),
            )
        });

        let note_colour = palette.text.0;
        for (at, words) in self.notes(cx, walk.as_ref(), preview.note.as_ref()) {
            let screen = self.view.to_screen(at);
            let at = rect.min + vec2(screen.x as f32, screen.y as f32) + SNAP_LABEL_OFFSET;
            let colour = egui::Color32::from_rgba_premultiplied(
                note_colour[0],
                note_colour[1],
                note_colour[2],
                note_colour[3],
            );
            let font = egui::FontId::proportional(12.0);
            let galley = painter.layout_no_wrap(words, font, colour);
            let mut place = egui::Align2::LEFT_BOTTOM.anchor_size(at, galley.size());
            // A note that would cover the snap label is drawn just above it.
            if let Some(label) = label_rect.filter(|label| label.intersects(place)) {
                place = place.translate(vec2(0.0, label.min.y - place.max.y));
            }
            painter
                .with_clip_rect(rect)
                .galley(place.min, galley, colour);
        }

        let drawn_pieces = self.document.as_ref().map_or(0, |cache| cache.pieces);
        // The status bar is drawn before the canvas, so a new reason shows in the next frame.
        let shown = self.shared.status().and_then(|status| status.refused);
        if shown != preview.refused {
            ui.ctx().request_repaint();
        }
        self.shared.set_status(CanvasStatus {
            mode: self.mode,
            view: self.view,
            cursor,
            backend,
            rect,
            layer: ui.layer_id(),
            frame: ui.ctx().cumulative_pass_nr(),
            drawn_pieces,
            hover: self.hovered_object(),
            grid_lines: layers.grid.lines.len(),
            overlay_lines: layers.overlay.lines.len(),
            preview_lines,
            measurement: (self.mode == CanvasMode::Measure)
                .then(|| self.measure.reading(self.geometry().as_deref(), &self.view))
                .flatten()
                .map(|reading| (reading.distance(), reading.along)),
            walk,
            walk_reverse: self.walk.reverse(),
            walk_mirror: self.walk.mirror(),
            refused: preview.refused,
        });
        self.zoom_field(ui, cx, rect);
        self.context_menu(&response, cx);
        self.overlap_list(ui, cx);
    }
}

/// The palette of the dark or the light theme.
pub(crate) fn palette_of(dark: bool) -> CanvasPalette {
    if dark {
        CanvasPalette::dark()
    } else {
        CanvasPalette::light()
    }
}

/// The box that holds the objects `ids` of `geometry`, or `None` when none of them has a
/// position. A piece counts by its bounds; a contour, a segment and a point by the points they
/// pass through.
fn selection_bounds(geometry: &PatternGeometry, ids: &[ObjectId]) -> Option<Aabb> {
    let mut found: Option<Aabb> = None;
    let mut add = |bounds: Aabb| {
        found = Some(found.map_or(bounds, |so_far| so_far.union(bounds)));
    };
    for &id in ids {
        if let Some(piece) = geometry.piece(id) {
            add(piece.bounds);
            continue;
        }
        let points: Vec<DVec2> = if let Some(contour) = geometry.contour(id) {
            contour
                .edges
                .iter()
                .flat_map(|edge| {
                    [edge.start, edge.end]
                        .into_iter()
                        .chain(edge.via.iter().copied())
                })
                .filter_map(|point| geometry.point(point))
                .collect()
        } else if let Some(edge) = geometry.edge(id) {
            [edge.start, edge.end]
                .into_iter()
                .chain(edge.via.iter().copied())
                .filter_map(|point| geometry.point(point))
                .collect()
        } else {
            geometry.point(id).into_iter().collect()
        };
        if let Some(bounds) = Aabb::from_points(points) {
            add(bounds);
        }
    }
    found
}
