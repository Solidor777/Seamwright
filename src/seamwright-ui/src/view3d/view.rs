// SPDX-License-Identifier: GPL-3.0-only
//! The 3D view panel view: it builds the solids, cloths and pins of the active document, draws
//! them with the transform gizmo, turns a primary click into a selection (or, with the pin tool
//! on, into a pin selected, started or finished) and a drag on a gizmo handle into transform
//! runs. While the document runs, a press on cloth with Move, Rotate, Scale or Transform active
//! grabs a vertex of it. A secondary click that stays within `CLICK_SLOP_POINTS` opens a context
//! menu on the object under it, locked ones included. Locked primitives and locked pieces are
//! skipped by primary clicks and by the gizmo.
//! The gizmo also moves and turns selected pieces, which count as the box of their drawn cloth.
//!
//! A primary press is decided in one order: the camera gesture takes it, then the pin tool, then a
//! grab of running cloth, then a gizmo handle; any other press is a box in waiting. Once the
//! pointer is `CLICK_SLOP_POINTS` from the press the box is real and a rectangle is drawn over the
//! picture; its release selects every unlocked primitive and piece whose drawn shape touches the
//! rectangle, and Shift adds them to the selection. A release before that is a click. While the
//! camera gesture holds the primary button none of the others starts (no handle drag, grab,
//! direct drag or box), and a press that does not travel is still a click.
//!
//! With Move or Transform active and no simulation running, a press on a selected unlocked
//! primitive or piece that no handle took is a direct drag in waiting, anchored at the hit point.
//! Once the pointer is `CLICK_SLOP_POINTS` from the press it moves every object a Move handle
//! moves, parallel to the screen (`screen_move`), as one gesture; Escape restores them.

use std::sync::Arc;

use egui::{Event, Key, Label, MouseWheelUnit, PointerButton, Pos2, Sense, Ui, UiBuilder};
use glam::{DMat3, DVec2, DVec3, dvec2};
use seamwright_cmd::builtin::pattern::{CMD_COPY, CMD_UNLOCK};
use seamwright_cmd::builtin::{CMD_DELETE, CMD_REVERSE_SEAM, CMD_TRANSFORM};
use seamwright_cmd::{CommandId, DocumentHandle, Selection, Session};
use seamwright_doc::pattern::PieceView;
use seamwright_doc::scene::{is_locked, placement_values, solid_of};
use seamwright_doc::view::{DisplayMode, ViewCamera, ViewState};
use seamwright_doc::{GestureId, ObjectId, ParamName, ParamValues, Value};
use seamwright_geom::{Aabb3, Solid, rotation_matrix};
use seamwright_render::view3d::{
    Camera, DragAmount, Gizmo, GizmoAxes, GizmoMode, GizmoPointer, GizmoSnap, Handle, PivotMode,
    SceneLine, SceneSolid, ScreenRect, View3dScene, bounding_sphere, first_hit, frame, orbit,
    orbit_pivot, pan, screen_move, selection_centre, solid_in_rect, zoom,
};
use seamwright_sim::{CMD_ADD_PIN, CMD_RESET, Grab, SimControl, Snapshot};

use super::cloth::{ClothLayer, PIN_LINE_COLOUR, SeamLook};
use super::grab::GrabDrag;
use super::paint::paint_gpu;
use super::pins::{PinClick, StartedPin, first_click, second_click};
use super::readout::readout_text;
use super::{CMD_PIN_TOOL, HiddenHandles, View3dShared, View3dTool, after_click, next_number};
use crate::canvas::{CLICK_SLOP_POINTS, CanvasSettings, CanvasShared, wheel_factor};
use crate::document_area::{paste_entry, selection_entries, show_context_menu_opened};
use crate::menu::plain_entry;
use crate::prof::UI;
use crate::shortcuts::claim_escape;
use crate::view_mod::CMD_FOCUS;
use crate::{DragGesture, PanelContext, PanelView, Text};

/// How long after a frame that shows a running cloth the next frame is asked for: one solver
/// step of 1/240 s rounded to milliseconds. It is a delayed request so that a frame does not
/// spin; at the display's rate the view still repaints every frame while a run is on.
const RUN_REPAINT: std::time::Duration = std::time::Duration::from_millis(4);

/// What the solids were built from, so a frame rebuilds them only when one of these changed.
#[derive(PartialEq)]
struct SceneKey {
    /// The raw handle of the active document.
    handle: u64,
    /// The revision of the document.
    revision: u64,
    /// The selected objects.
    selection: Vec<ObjectId>,
    /// How the document draws its solids.
    display: DisplayMode,
}

/// What a scene was drawn from besides the solids, so a frame rebuilds it only when one of these
/// changed.
#[derive(PartialEq)]
struct DrawKey {
    /// The gizmo drawn, or `None` when Select or Pin is active, the document runs or the
    /// selection holds no unlocked primitive or piece.
    gizmo: Option<Gizmo>,
    /// The handle drawn highlighted.
    highlight: Option<Handle>,
    /// The size of the drawn area, in points.
    size: egui::Vec2,
    /// The camera the gizmo is drawn through.
    camera: Camera,
    /// The step count and the time bits of the snapshot the running cloth is drawn from, or
    /// `None` when no run is on.
    run: Option<(u64, u64)>,
    /// The ends of the line from the started pin's spot to the point the pointer would pin to, in
    /// millimetres, or `None` when no pin is started or the pointer is off the view.
    pin_line: Option<(DVec3, DVec3)>,
    /// How the lines of the seams look.
    look: SeamLook,
}

/// A scene the renderer draws and what it was drawn from.
struct Drawn {
    /// What the scene was drawn from.
    key: DrawKey,
    /// The scene the renderer draws.
    scene: Arc<View3dScene>,
    /// The generation of `scene`, from `next_number`: unique across every scene the process
    /// builds, so a renderer never mistakes a new scene for the one it holds.
    generation: u64,
}

/// The solids built for one key.
struct Built {
    /// What they were built from.
    key: SceneKey,
    /// The change number of the solids and of how they are drawn, from `next_number`.
    change: u64,
    /// Every primitive of the document with its id, in document order.
    solids: Vec<(ObjectId, Solid)>,
    /// The primitives of `solids` that are not locked: the ones a click can pick.
    pickable: Vec<(ObjectId, Solid)>,
    /// The ids of the locked primitives.
    locked: Vec<ObjectId>,
    /// The selected primitives with their ids, in document order.
    selected: Vec<(ObjectId, Solid)>,
    /// The selected primitives that are not locked, in the selection's order: what the gizmo
    /// moves.
    targets: Vec<(ObjectId, Solid)>,
    /// The selected pieces that are not locked and have a drawn cloth, in the selection's order,
    /// with their placement (position in millimetres, rotation in radians about world X, then Y,
    /// then Z): what the gizmo moves and turns besides the `targets`.
    pieces: Vec<(ObjectId, (DVec3, DVec3))>,
    /// The centre of the joined bounds of the `targets` and the drawn cloths of the `pieces`, in
    /// millimetres, or `None` when there are none.
    centre: Option<DVec3>,
    /// The centre of the bounds of the `targets` alone, in millimetres, or `None` when there
    /// are none: the pivot of the scale gizmo, which leaves pieces alone.
    solid_centre: Option<DVec3>,
    /// The rotation angles of the last of the `targets` and `pieces` in the selection's order, in
    /// radians about world X, then Y, then Z, or `None` when there are none.
    last_rotation: Option<DVec3>,
    /// The rotation angles of the last of the `targets` alone, in radians, or `None` when there
    /// are none.
    last_solid_rotation: Option<DVec3>,
    /// Whether the selection holds at least one primitive or piece and every one of them is
    /// locked.
    all_locked: bool,
    /// The scene of the last frame, or `None` before this frame drew one.
    drawn: Option<Drawn>,
}

/// What the context menu of the view is on, from the last time it opened.
#[derive(Clone, Copy)]
enum MenuOn {
    /// Empty space.
    Space,
    /// An unlocked primitive.
    Primitive,
    /// A piece's cloth or a pin.
    Cloth,
    /// A seam's line.
    Seam,
    /// A locked primitive.
    Locked(ObjectId),
}

/// What a drag holds on to.
#[derive(Clone, Copy)]
enum Grip {
    /// A handle of the gizmo.
    Handle(Handle),
    /// A point of a selected object that no handle covers, in millimetres: the objects follow the
    /// pointer in a plane parallel to the screen through it.
    Screen(DVec3),
}

/// A drag of the selection, by a gizmo handle or by a point on a selected object.
struct Drag {
    /// What the press took hold of.
    grip: Grip,
    /// The gizmo as it was when the drag began: at the press on a handle, or when a drag by a
    /// point on an object became real. Its centre stays where it was while the primitives move.
    gizmo: Gizmo,
    /// The selected primitives at the press of a handle drag, or when a direct drag becomes real.
    start: Vec<(ObjectId, Solid)>,
    /// The selected pieces' placements at the press of a handle drag, or when a direct drag becomes
    /// real; empty for a scale drag, which leaves pieces alone.
    pieces: Vec<(ObjectId, (DVec3, DVec3))>,
    /// The press point, in points from the top-left corner of the view.
    from: DVec2,
    /// The pointer position and the stepping state of the last step sent, so an unchanged
    /// pointer sends nothing.
    last: (DVec2, bool),
    /// The gesture every step of the drag runs under, so the drag is one undo step.
    gesture: GestureId,
    /// Whether a step ran, so a drag that has not left its start changes nothing.
    sent: bool,
}

/// A box select drag: it starts as a press that no other rule took and becomes real once the
/// pointer has travelled `CLICK_SLOP_POINTS` from the press.
struct BoxDrag {
    /// The press point, in points from the top-left corner of the view.
    from: DVec2,
    /// The latest pointer position, in points from the top-left corner of the view.
    to: DVec2,
    /// Whether the pointer has left the click distance, so the box is drawn and its release
    /// selects.
    real: bool,
}

/// What a navigation drag does once the pointer is past the click distance.
#[derive(Clone, Copy)]
enum Motion {
    /// The pointer has not left the click distance of the press: the press is still a click.
    Waiting,
    /// The pan gesture slides the camera.
    Pan,
    /// The orbit gesture turns the camera `target` about `pivot` (millimetres).
    Orbit {
        /// The camera that receives the orbited pose.
        target: ViewCamera,
        /// The point turned about, in millimetres.
        pivot: DVec3,
    },
    /// The orbit gesture in a side camera while the preference is off: it moves nothing.
    Inert,
}

/// A drag of the orbit or pan gesture.
struct NavDrag {
    /// Whether the drag orbits; otherwise it pans.
    orbits: bool,
    /// The button that went down.
    button: PointerButton,
    /// The press point, in screen points.
    from: Pos2,
    /// The view state at the press. Every frame computes the new state from it.
    state: ViewState,
    /// The active camera at the press.
    camera: Camera,
    /// What the drag does.
    motion: Motion,
}

/// What a frame reads from the pointer and the keyboard.
struct Input {
    /// Whether the primary button went down in this frame.
    pressed: bool,
    /// Whether the primary button is down.
    down: bool,
    /// Where the primary button went down, in screen points.
    origin: Option<egui::Pos2>,
    /// The latest pointer position, in screen points.
    latest: Option<egui::Pos2>,
    /// Whether Ctrl is held, which snaps a drag to steps.
    step: bool,
    /// Whether Escape was pressed in this frame.
    escape: bool,
}

/// The view of the panel `view3d.main`.
pub(super) struct View3dView {
    /// What the view shares with the mode commands.
    shared: View3dShared,
    /// The settings the gizmo's axes and snap steps are read from.
    canvas: CanvasShared,
    /// The cloth runs, which hold the snapshot of a running document.
    sim: SimControl,
    /// The cloth and pin draw lists of the last scene, kept for picking.
    cloth: ClothLayer,
    /// The solids of the last frame, or `None` when no document was active.
    built: Option<Built>,
    /// The drag that runs, if any.
    drag: Option<Drag>,
    /// The pointer position (in points from the top-left corner of the view) and the amount of
    /// the handle drag or direct drag that runs, for the text beside the pointer.
    readout: Option<(DVec2, DragAmount)>,
    /// The box select drag that runs, if any.
    boxing: Option<BoxDrag>,
    /// The press point (in points from the top-left corner of the view) and the anchor (in
    /// millimetres) of a direct drag in waiting, if any.
    waiting: Option<(DVec2, DVec3)>,
    /// Whether the primary button went down on a gizmo handle or on cloth, or a box or a direct
    /// drag became real, and is still down, so its release is not a click.
    grabbed: bool,
    /// Whether the active document runs: Move, Rotate, Scale and Transform grab cloth then and show no gizmo.
    running: bool,
    /// The cloth grab that runs, with the index of its piece in the run's snapshot.
    grab: Option<(GrabDrag, usize)>,
    /// The orbit or pan drag that runs, if any.
    nav: Option<NavDrag>,
    /// Where the secondary button went down on the view, in screen points, while it is down.
    menu_press: Option<Pos2>,
    /// What the context menu is on.
    menu: MenuOn,
    /// The pin the first click of the pin tool started, with the document it was started in, until
    /// the second click or a cancel. It is dropped when another document is active or its piece
    /// is gone from the document.
    started: Option<(DocumentHandle, StartedPin)>,
}

/// The view state after a drag moved the pointer to `pos` (screen points), computed from the state
/// at the press, or `None` when the drag moves nothing yet or at all.
///
/// A drag past `CLICK_SLOP_POINTS` from the press pans or orbits. The orbit pivot is chosen once,
/// when the drag leaves the click distance, by `pivot_mode` from `solids` and `selected`. In a side
/// camera an orbit does nothing unless `switches_free`; then the Free camera takes the side
/// camera's pose and projection, becomes active and carries the orbit. `origin` is the top-left
/// corner of the view in screen points.
fn drag_state(
    drag: &mut NavDrag,
    pos: Pos2,
    origin: Pos2,
    viewport: DVec2,
    switches_free: bool,
    (pivot_mode, solids, selected): (PivotMode, &[Solid], &[Solid]),
) -> Option<ViewState> {
    if matches!(drag.motion, Motion::Waiting) {
        if (pos - drag.from).length() < CLICK_SLOP_POINTS {
            return None;
        }
        let active = drag.state.active();
        drag.motion = match (drag.orbits, active.is_side(), switches_free) {
            (false, ..) => Motion::Pan,
            (true, true, false) => Motion::Inert,
            (true, side, _) => Motion::Orbit {
                target: if side { ViewCamera::Free } else { active },
                pivot: orbit_pivot(pivot_mode, &drag.camera, viewport, solids, selected),
            },
        };
    }
    let mut state = drag.state.clone();
    match drag.motion {
        Motion::Waiting | Motion::Inert => return None,
        Motion::Pan => {
            let local = |at: Pos2| dvec2(f64::from(at.x - origin.x), f64::from(at.y - origin.y));
            let camera = pan(&drag.camera, local(drag.from), local(pos), viewport);
            let (active, pivot) = (state.active(), state.active_pose().pivot);
            state.set_pose(active, camera.to_pose(pivot));
        }
        Motion::Orbit { target, pivot } => {
            let travel = pos - drag.from;
            let moved = dvec2(f64::from(travel.x), f64::from(travel.y));
            state.set_active(target, orbit(&drag.camera, pivot, moved).to_pose(pivot));
        }
    }
    Some(state)
}

/// `state` with its active camera zoomed about `pixel` (points from the top-left corner of the
/// view) by a wheel turn of `amount` units of `unit`. Under perspective the point of `solids` under
/// the pixel stays under it.
fn zoomed(
    state: &ViewState,
    pixel: DVec2,
    viewport: DVec2,
    unit: MouseWheelUnit,
    amount: f32,
    solids: &[Solid],
) -> ViewState {
    let camera = Camera::from_pose(state.active_pose());
    let hit = first_hit(solids, &camera.ray(pixel, viewport));
    let factor = wheel_factor(unit, f64::from(amount));
    let moved = zoom(&camera, pixel, viewport, factor, hit);
    let mut next = state.clone();
    let (active, pivot) = (next.active(), next.active_pose().pivot);
    next.set_pose(active, moved.to_pose(pivot));
    next
}

/// The selection after a box select released: `boxed` replaces `selection`, or with `add` follows
/// it after the objects it already holds.
///
/// Example: with `add` set, the selection `[1, 2]` and the boxed `[2, 3]` give `[1, 2, 3]`.
pub(super) fn after_box(selection: &[ObjectId], boxed: &[ObjectId], add: bool) -> Vec<ObjectId> {
    let mut next = if add { selection.to_vec() } else { Vec::new() };
    for id in boxed {
        if !next.contains(id) {
            next.push(*id);
        }
    }
    next
}

/// The parameter name `text`, one of the constants of this module.
fn name(text: &str) -> ParamName {
    ParamName::new(text).expect("the parameter names of this module are valid")
}

/// The lists of `scene.transform` that a drag of `handle` can change.
fn lists_of(handle: Handle) -> &'static [&'static str] {
    match handle {
        Handle::Arrow(_) | Handle::Plane(_) => &["position"],
        Handle::Ring(_) => &["position", "rotation"],
        Handle::ScaleBox(_) => &["radius", "height", "width", "depth"],
        Handle::ScaleCentre => &["scale"],
    }
}

/// The parameters of the transform runs that take the primitives and pieces of `drag`, held by a
/// handle or by a point of the screen-parallel drag, to where the pointer is now: one run for
/// each list the drag can change (the screen-parallel drag changes the position list alone),
/// holding every dragged primitive that has the list, then every dragged piece for the position
/// and rotation lists, with its value for the pointer position, and whether any value differs
/// from the one the drag began with.
fn drag_runs(
    drag: &Drag,
    pointer: GizmoPointer,
    camera: &Camera,
    viewport: DVec2,
) -> (Vec<ParamValues>, bool) {
    let handle = match drag.grip {
        Grip::Handle(handle) => handle,
        Grip::Screen(anchor) => return screen_runs(drag, anchor, pointer, camera, viewport),
    };
    let start: Vec<Solid> = drag.start.iter().map(|(_, solid)| *solid).collect();
    let moved = drag.gizmo.drag(handle, &start, pointer, camera, viewport);
    let before: Vec<ParamValues> = start.iter().map(placement_values).collect();
    let after: Vec<ParamValues> = moved.iter().map(placement_values).collect();
    let placements: Vec<(DVec3, DVec3)> = drag.pieces.iter().map(|(_, at)| *at).collect();
    let turned = drag
        .gizmo
        .drag_placements(handle, &placements, pointer, camera, viewport);
    let mut changed = false;
    let runs = lists_of(handle)
        .iter()
        .filter_map(|list| {
            let key = name(list);
            let (mut objects, mut values): (Vec<ObjectId>, Vec<Value>) = drag
                .start
                .iter()
                .zip(before.iter().zip(&after))
                .filter_map(|((id, _), (was, now))| {
                    let value = now.get(&key)?;
                    changed |= was.get(&key) != Some(value);
                    Some((*id, value.clone()))
                })
                .unzip();
            for ((id, was), now) in drag.pieces.iter().zip(&turned) {
                let (was, now, wrap): (DVec3, DVec3, fn(DVec3) -> Value) = match *list {
                    "position" => (was.0, now.0, Value::Point3),
                    "rotation" => (was.1, now.1, Value::Rotation),
                    _ => continue,
                };
                changed |= was != now;
                objects.push(*id);
                values.push(wrap(now));
            }
            (!objects.is_empty()).then(|| {
                ParamValues::from([
                    (name("objects"), Value::RefList(objects)),
                    (key, Value::List(values)),
                ])
            })
        })
        .collect();
    (runs, changed)
}

/// What `drag` applies for the pointer position, after snapping: the gizmo's amount for a handle,
/// the length of the screen move for a direct drag.
fn drag_amount(
    drag: &Drag,
    pointer: GizmoPointer,
    camera: &Camera,
    viewport: DVec2,
) -> Option<DragAmount> {
    match drag.grip {
        Grip::Handle(handle) => drag.gizmo.amount(handle, pointer, camera, viewport),
        Grip::Screen(anchor) => {
            let delta = screen_move(camera, viewport, anchor, pointer, drag.gizmo.snap);
            Some(DragAmount::Moved(delta.length()))
        }
    }
}

/// The one transform run of a screen drag from `anchor`: every dragged primitive, then every
/// dragged piece, at its position at the press plus the move for the pointer (rotations stay), and
/// whether that move is not zero.
fn screen_runs(
    drag: &Drag,
    anchor: DVec3,
    pointer: GizmoPointer,
    camera: &Camera,
    viewport: DVec2,
) -> (Vec<ParamValues>, bool) {
    let delta = screen_move(camera, viewport, anchor, pointer, drag.gizmo.snap);
    let (objects, values): (Vec<ObjectId>, Vec<Value>) = drag
        .start
        .iter()
        .map(|(id, solid)| (*id, Value::Point3(solid.position() + delta)))
        .chain(
            drag.pieces
                .iter()
                .map(|(id, (position, _))| (*id, Value::Point3(*position + delta))),
        )
        .unzip();
    let run = ParamValues::from([
        (name("objects"), Value::RefList(objects)),
        (name("position"), Value::List(values)),
    ]);
    (vec![run], delta != DVec3::ZERO)
}

impl View3dView {
    /// A view that shares state through `shared`, reads the gizmo's axes and snap steps from
    /// `canvas` and the snapshots of running cloth from `sim`.
    pub(super) fn new(shared: View3dShared, canvas: CanvasShared, sim: SimControl) -> View3dView {
        View3dView {
            shared,
            canvas,
            sim,
            cloth: ClothLayer::new(),
            built: None,
            drag: None,
            readout: None,
            boxing: None,
            waiting: None,
            grabbed: false,
            running: false,
            grab: None,
            nav: None,
            menu_press: None,
            menu: MenuOn::Space,
            started: None,
        }
    }

    /// The open command for the context menu this frame: `Some(true)` when a secondary release
    /// lands less than `CLICK_SLOP_POINTS` from a secondary press that landed on the view itself
    /// (not on a popup above it), `Some(false)` after a primary click on the view, else `None`. An
    /// opening picks over every primitive at `rect`-local `camera` ray, keeps what is under the
    /// pointer in `menu` and selects a primitive, locked or not, that the selection does not hold.
    fn menu_command(
        &mut self,
        ui: &Ui,
        cx: &mut PanelContext<'_>,
        rect: egui::Rect,
        response: &egui::Response,
        (camera, viewport): (&Camera, DVec2),
    ) -> Option<bool> {
        let mut open = response.clicked().then_some(false);
        let events = ui.input(|input| input.events.clone());
        for event in events {
            let Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                ..
            } = event
            else {
                continue;
            };
            if pressed {
                let on_view =
                    rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(ui.layer_id());
                self.menu_press = on_view.then_some(pos);
            } else if let Some(from) = self.menu_press.take()
                && (pos - from).length() < CLICK_SLOP_POINTS
            {
                let at = dvec2(f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y));
                self.menu = self.open_menu_on(cx, (camera, viewport), at);
                open = Some(true);
            }
        }
        open
    }

    /// What lies under `pointer` (points from the top-left corner of the view): a pin, else a
    /// seam as a left click picks it, else the nearest of every primitive, locked ones included,
    /// and the cloths. An object that the selection does not hold becomes the whole selection, locked or
    /// not.
    fn open_menu_on(
        &self,
        cx: &mut PanelContext<'_>,
        (camera, viewport): (&Camera, DVec2),
        pointer: DVec2,
    ) -> MenuOn {
        let Some(built) = &self.built else {
            return MenuOn::Space;
        };
        let ray = camera.ray(pointer, viewport);
        let nearest = self.cloth.pick_nearest(&built.solids, &ray, false);
        let nearest = nearest.map(|(id, _)| id);
        match self
            .cloth
            .pin_or_seam_over(nearest, &built.solids, camera, viewport, pointer)
        {
            None => MenuOn::Space,
            Some(id) => {
                if !built.key.selection.contains(&id) {
                    cx.set_selection(Selection::from_ids([id]));
                }
                if self.cloth.is_seam(id) {
                    MenuOn::Seam
                } else if built.locked.contains(&id) {
                    MenuOn::Locked(id)
                } else if built.solids.iter().any(|(other, _)| *other == id) {
                    MenuOn::Primitive
                } else {
                    MenuOn::Cloth
                }
            }
        }
    }

    /// The entries of the context menu for what it is on, above the shared ones.
    fn menu_entries(on: MenuOn, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let reset = CommandId::parse(CMD_RESET).expect("the command id constant is qualified");
        match on {
            MenuOn::Seam => {
                for id in [CMD_REVERSE_SEAM, CMD_DELETE] {
                    let id = CommandId::parse(id).expect("the command id constant is qualified");
                    cx.command_menu_item(ui, &id);
                }
            }
            MenuOn::Space => {
                paste_entry(ui, cx);
                cx.command_menu_item(ui, &reset);
            }
            MenuOn::Cloth => {
                selection_entries(ui, cx);
                cx.command_menu_item(ui, &reset);
            }
            MenuOn::Primitive => {
                selection_entries(ui, cx);
                let focus =
                    CommandId::parse(CMD_FOCUS).expect("the command id constant is qualified");
                cx.command_menu_item(ui, &focus);
                cx.command_menu_item(ui, &reset);
            }
            MenuOn::Locked(id) => {
                let copy =
                    CommandId::parse(CMD_COPY).expect("the command id constant is qualified");
                cx.command_menu_item(ui, &copy);
                paste_entry(ui, cx);
                let unlock =
                    CommandId::parse(CMD_UNLOCK).expect("the command id constant is qualified");
                if let Some(label) = cx.command_name(&unlock)
                    && plain_entry(ui, &label, true, false)
                {
                    let params = ParamValues::from([(name("objects"), Value::RefList(vec![id]))]);
                    cx.run_command(unlock, params, None);
                }
                let focus =
                    CommandId::parse(CMD_FOCUS).expect("the command id constant is qualified");
                cx.command_menu_item(ui, &focus);
                cx.command_menu_item(ui, &reset);
            }
        }
    }

    /// Applies this frame's navigation events to the active document's view state and queues the
    /// result. A press of the orbit or pan gesture inside `rect` starts a drag; once the pointer is
    /// `CLICK_SLOP_POINTS` from the press the drag moves the camera, every frame computed from the
    /// camera at the press. A wheel turn zooms toward the pointer.
    fn navigate(
        &mut self,
        ui: &Ui,
        cx: &mut PanelContext<'_>,
        rect: egui::Rect,
        response: &egui::Response,
        settings: &CanvasSettings,
    ) {
        let (Some(built), Some(open)) = (&self.built, cx.session().active_document()) else {
            self.nav = None;
            return;
        };
        let navigation = *cx.navigation();
        let platform = cx.platform();
        let mut state = open.view_state().clone();
        let mut changed = false;
        let (events, held) = ui.input(|input| (input.events.clone(), input.keys_down.clone()));
        let hover = ui.input(|input| input.pointer.hover_pos());
        let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
        let solids: Vec<Solid> = built.solids.iter().map(|(_, solid)| *solid).collect();
        let selected: Vec<Solid> = built.selected.iter().map(|(_, solid)| *solid).collect();
        for event in events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if rect.contains(pos) && self.nav.is_none() => {
                    let wanted = |gesture: Option<DragGesture>| {
                        gesture.is_some_and(|gesture| {
                            gesture.is_pressed_by(button, modifiers, platform, &held)
                        })
                    };
                    let orbits = wanted(navigation.orbit);
                    if orbits || wanted(navigation.pan) {
                        self.nav = Some(NavDrag {
                            orbits,
                            button,
                            from: pos,
                            state: state.clone(),
                            camera: Camera::from_pose(state.active_pose()),
                            motion: Motion::Waiting,
                        });
                    }
                }
                Event::PointerMoved(pos)
                | Event::PointerButton {
                    pos,
                    pressed: false,
                    ..
                } => {
                    let Some(drag) = &mut self.nav else {
                        continue;
                    };
                    let released = matches!(event, Event::PointerButton { button, .. } if button == drag.button);
                    if matches!(event, Event::PointerButton { button, .. } if button != drag.button)
                    {
                        continue;
                    }
                    if let Some(moved) = drag_state(
                        drag,
                        pos,
                        rect.min,
                        viewport,
                        navigation.orbit_side_switches_free,
                        (settings.pivot_mode, &solids, &selected),
                    ) {
                        state = moved;
                        changed = true;
                    }
                    if released {
                        self.nav = None;
                    }
                }
                Event::MouseWheel { unit, delta, .. } if response.contains_pointer() => {
                    let at = hover.unwrap_or(rect.center()) - rect.min;
                    let pixel = dvec2(f64::from(at.x), f64::from(at.y));
                    state = zoomed(&state, pixel, viewport, unit, delta.y, &solids);
                    changed = true;
                }
                _ => {}
            }
        }
        if changed {
            cx.set_view_state(state);
        }
    }

    /// Builds the solids of the active document when they differ from the last frame's, and
    /// drops them when no document is active.
    fn follow_document(&mut self, cx: &PanelContext<'_>) {
        let session = cx.session();
        let (Some(handle), Some(open)) = (session.active(), session.active_document()) else {
            self.built = None;
            return;
        };
        let key = SceneKey {
            handle: handle.raw(),
            revision: open.editor().document().revision(),
            selection: open.selection().ids().to_vec(),
            display: open.view_state().display(),
        };
        if self.built.as_ref().is_some_and(|built| built.key == key) {
            return;
        }
        let mut solids: Vec<(ObjectId, Solid)> = Vec::new();
        let mut locked: Vec<ObjectId> = Vec::new();
        for object in open.editor().document().objects() {
            if let Some(solid) = solid_of(object) {
                solids.push((object.id(), solid));
                if is_locked(object) {
                    locked.push(object.id());
                }
            }
        }
        let pickable: Vec<(ObjectId, Solid)> = solids
            .iter()
            .filter(|(id, _)| !locked.contains(id))
            .copied()
            .collect();
        let selected: Vec<(ObjectId, Solid)> = solids
            .iter()
            .filter(|(id, _)| key.selection.contains(id))
            .copied()
            .collect();
        let targets: Vec<(ObjectId, Solid)> = key
            .selection
            .iter()
            .filter_map(|id| pickable.iter().find(|(other, _)| other == id))
            .copied()
            .collect();
        let bodies: Vec<Solid> = targets.iter().map(|(_, solid)| *solid).collect();
        let document = open.editor().document();
        let placed: Vec<(ObjectId, (DVec3, DVec3))> = key
            .selection
            .iter()
            .filter_map(|id| {
                let view = PieceView::read(document.object(*id)?).ok()?;
                let at = (view.placement.position, view.placement.rotation);
                (!view.locked).then_some((*id, at))
            })
            .collect();
        let placed_ids: Vec<ObjectId> = placed.iter().map(|(id, _)| *id).collect();
        let boxes = self.cloth.bounds(document, &placed_ids);
        let pieces: Vec<(ObjectId, (DVec3, DVec3))> = placed
            .into_iter()
            .filter(|(id, _)| boxes.iter().any(|(other, _)| other == id))
            .collect();
        let solid_bounds: Option<Aabb3> =
            bodies.iter().map(Solid::bounds).reduce(|a, b| a.union(&b));
        let joined = boxes
            .iter()
            .map(|(_, bounds)| *bounds)
            .chain(solid_bounds)
            .reduce(|a, b| a.union(&b));
        let rotation_of = |id: &ObjectId| {
            let primitive = targets.iter().find(|(other, _)| other == id);
            let piece = pieces.iter().find(|(other, _)| other == id);
            primitive
                .map(|(_, solid)| solid.rotation())
                .or(piece.map(|(_, at)| at.1))
        };
        let last_rotation = key.selection.iter().rev().find_map(rotation_of);
        let lock_flags: Vec<bool> = key
            .selection
            .iter()
            .filter_map(|id| {
                if solids.iter().any(|(other, _)| other == id) {
                    return Some(locked.contains(id));
                }
                let view = PieceView::read(document.object(*id)?).ok()?;
                Some(view.locked)
            })
            .collect();
        let all_locked = !lock_flags.is_empty() && lock_flags.iter().all(|flag| *flag);
        self.built = Some(Built {
            key,
            change: next_number(),
            solids,
            pickable,
            locked,
            selected,
            last_solid_rotation: targets.last().map(|(_, solid)| solid.rotation()),
            targets,
            pieces,
            centre: joined.map(|bounds| bounds.centre()),
            solid_centre: selection_centre(&bodies),
            last_rotation,
            all_locked,
            drawn: None,
        });
    }

    /// Moves the active camera of the active document to frame the selected primitives, or every
    /// primitive when none is selected, keeping its projection. The pivot becomes the middle of
    /// that sphere unless the pivot mode is Origin. `aspect` is the width over the height of the
    /// view.
    fn frame_selection(&self, cx: &mut PanelContext<'_>, aspect: f64) {
        let (Some(built), Some(open)) = (&self.built, cx.session().active_document()) else {
            return;
        };
        let source = if built.selected.is_empty() {
            &built.solids
        } else {
            &built.selected
        };
        let bodies: Vec<Solid> = source.iter().map(|(_, solid)| *solid).collect();
        let (centre, radius) = bounding_sphere(&bodies);
        let mut state = open.view_state().clone();
        let camera = frame(
            &Camera::from_pose(state.active_pose()),
            centre,
            radius,
            aspect,
        );
        let pivot = match self.canvas.settings().pivot_mode {
            PivotMode::Origin => DVec3::ZERO,
            PivotMode::Selection | PivotMode::Smart => centre,
        };
        state.set_active(state.active(), camera.to_pose(pivot));
        cx.set_view_state(state);
    }

    /// The gizmo of the active tool at the centre of the selected primitives and the drawn cloths of the
    /// selected pieces, with the axes and snap steps of `settings`, or `None` when Select or Pin is
    /// active, the active document runs, or nothing the tool moves is selected. Scale leaves pieces alone, so its gizmo sits at
    /// the centre of the primitives and is absent for pieces only. Relative axes are those of the
    /// last primitive or piece in the selection's order.
    fn idle_gizmo(&self, settings: &CanvasSettings) -> Option<Gizmo> {
        let mode = self.shared.gizmo_mode()?;
        if self.running {
            return None;
        }
        let built = self.built.as_ref()?;
        let (centre, rotation) = match mode {
            GizmoMode::Scale => (built.solid_centre?, built.last_solid_rotation),
            _ => (built.centre?, built.last_rotation),
        };
        let axes = match (settings.gizmo_axes, rotation) {
            (GizmoAxes::Relative, Some(rotation)) => rotation_matrix(rotation),
            _ => DMat3::IDENTITY,
        };
        Some(Gizmo {
            mode,
            centre,
            axes,
            snap: GizmoSnap {
                move_on: settings.move_snap,
                move_step: settings.move_step,
                turn_on: settings.turn_snap,
                turn_step: settings.turn_step,
                scale_on: settings.scale_snap,
                scale_step: settings.scale_step / 100.0,
            },
        })
    }

    /// Why no handles show. A reason is given only while a tool with handles is active, the
    /// selection is not empty, `handles_show` is false and no handle drag, direct drag, real box
    /// or cloth grab runs. The first reason that fits wins: a running simulation, Scale with
    /// pieces and no primitive it can resize, a selection whose primitives and pieces are all
    /// locked. The result is `None` when no reason is given or none of the three fits.
    fn hidden_handles_line(&self, handles_show: bool) -> Option<HiddenHandles> {
        let mode = self.shared.gizmo_mode()?;
        let built = self.built.as_ref()?;
        let boxing = self.boxing.as_ref().is_some_and(|boxing| boxing.real);
        if handles_show
            || built.key.selection.is_empty()
            || self.drag.is_some()
            || self.grab.is_some()
            || boxing
        {
            return None;
        }
        if self.running {
            Some(HiddenHandles::Running)
        } else if mode == GizmoMode::Scale && !built.pieces.is_empty() && built.targets.is_empty() {
            Some(HiddenHandles::ScalePieces)
        } else if built.all_locked {
            Some(HiddenHandles::Locked)
        } else {
            None
        }
    }

    /// Whether the camera gesture holds the primary button: a press then starts no handle drag,
    /// cloth grab, direct drag or box.
    fn camera_has_press(&self) -> bool {
        self.nav
            .as_ref()
            .is_some_and(|nav| nav.button == PointerButton::Primary)
    }

    /// Starts a drag when the press at `origin` (in points from the top-left corner of the view)
    /// is on a handle of the gizmo.
    fn begin_drag(
        &mut self,
        settings: &CanvasSettings,
        origin: DVec2,
        step: bool,
        camera: &Camera,
        viewport: DVec2,
    ) {
        if self.camera_has_press() {
            return;
        }
        let (Some(gizmo), Some(built)) = (self.idle_gizmo(settings), &self.built) else {
            return;
        };
        let Some(handle) = gizmo.hit(camera, viewport, origin) else {
            return;
        };
        self.grabbed = true;
        self.drag = Some(Drag {
            grip: Grip::Handle(handle),
            gizmo,
            start: built.targets.clone(),
            pieces: match gizmo.mode {
                GizmoMode::Scale => Vec::new(),
                _ => built.pieces.clone(),
            },
            from: origin,
            last: (origin, step),
            gesture: GestureId::fresh(),
            sent: false,
        });
    }

    /// Starts a direct drag in waiting, or else a box in waiting, for the press at `at` (in
    /// points from the top-left corner of the view) when no other rule took it: no handle drag or
    /// cloth grab runs, the pin tool is off and the camera gesture does not hold the primary
    /// button. The direct drag needs Move or Transform, no simulation running and the nearest
    /// unlocked object under the press to be a selected primitive or piece.
    fn begin_waiting(&mut self, at: DVec2, camera: &Camera, viewport: DVec2) {
        if self.drag.is_some()
            || self.grab.is_some()
            || self.shared.pin_on()
            || self.camera_has_press()
        {
            return;
        }
        let ray = camera.ray(at, viewport);
        if matches!(self.shared.tool(), View3dTool::Move | View3dTool::Transform)
            && !self.running
            && let Some(built) = &self.built
            && let Some((id, distance)) = self.cloth.pick_nearest(&built.pickable, &ray, true)
            && (built.targets.iter().any(|(other, _)| *other == id)
                || built.pieces.iter().any(|(other, _)| *other == id))
        {
            self.waiting = Some((at, ray.origin + ray.dir * distance));
            return;
        }
        self.boxing = Some(BoxDrag {
            from: at,
            to: at,
            real: false,
        });
    }

    /// Turns the direct drag in waiting into a drag once the pointer at `now` is
    /// `CLICK_SLOP_POINTS` from the press; `step` is whether Ctrl is held. The drag takes the rest
    /// of the press, so its release is not a click.
    fn step_waiting(&mut self, settings: &CanvasSettings, now: DVec2, step: bool) {
        let Some((from, anchor)) = self.waiting else {
            return;
        };
        if (now - from).length() < f64::from(CLICK_SLOP_POINTS) {
            return;
        }
        self.waiting = None;
        let (Some(gizmo), Some(built)) = (self.idle_gizmo(settings), &self.built) else {
            return;
        };
        self.grabbed = true;
        self.drag = Some(Drag {
            grip: Grip::Screen(anchor),
            gizmo,
            start: built.targets.clone(),
            pieces: built.pieces.clone(),
            from,
            last: (from, step),
            gesture: GestureId::fresh(),
            sent: false,
        });
    }

    /// Follows the pointer at `now` with the box, and makes it real, so it takes the rest of the
    /// press, once the pointer is `CLICK_SLOP_POINTS` from the press.
    fn step_box(&mut self, now: DVec2) {
        let Some(boxing) = &mut self.boxing else {
            return;
        };
        boxing.to = now;
        if !boxing.real && (now - boxing.from).length() >= f64::from(CLICK_SLOP_POINTS) {
            boxing.real = true;
            self.grabbed = true;
        }
    }

    /// The selection a released real box makes: the unlocked primitives, then the unlocked
    /// pieces, whose drawn shape lies inside or crosses the box, with Shift (`add`) after the
    /// current selection. A pin is never taken.
    fn after_box_release(
        &self,
        boxing: &BoxDrag,
        add: bool,
        (camera, viewport): (&Camera, DVec2),
    ) -> Option<Vec<ObjectId>> {
        let built = self.built.as_ref()?;
        let rect = ScreenRect::spanning(boxing.from, boxing.to);
        let mut ids: Vec<ObjectId> = built
            .pickable
            .iter()
            .filter(|(_, solid)| solid_in_rect(solid, camera, viewport, rect))
            .map(|(id, _)| *id)
            .collect();
        ids.extend(self.cloth.boxed(camera, viewport, rect));
        Some(after_box(&built.key.selection, &ids, add))
    }

    /// Runs the grab of the Move, Rotate, Scale and Transform tools while the document runs: a press at `press` on cloth
    /// holds the nearest vertex of the hit triangle, each frame sends the pointer's target in the
    /// plane facing the camera, and a release, or the end of the run or of the tool, lets go. The
    /// grab is sent every frame so a restarted run, which starts with none, picks it up again.
    /// Points are in points from the top-left corner of the view.
    fn step_grab(
        &mut self,
        handle: DocumentHandle,
        (press, latest, down): (Option<DVec2>, Option<DVec2>, bool),
        (camera, viewport): (&Camera, DVec2),
        snapshot: Option<&Snapshot>,
    ) {
        if !self.running || self.shared.gizmo_mode().is_none() {
            if self.grab.take().is_some() {
                self.sim.set_grab(handle, None);
            }
            return;
        }
        if let Some(at) = press
            && !self.camera_has_press()
            && self.grab.is_none()
            && let Some(snapshot) = snapshot
            && let Some(built) = &self.built
            && let Some(hit) = self
                .cloth
                .grab_hit(&built.solids, &camera.ray(at, viewport))
            && let Some((triangle, positions)) = self.cloth.triangle(&hit)
            && let Some(index) = snapshot
                .pieces
                .iter()
                .position(|(id, run)| *id == hit.piece && run.len() == positions.len())
        {
            let forward = (camera.target - camera.eye).normalize();
            self.grab = Some((GrabDrag::start(&hit, triangle, positions, forward), index));
            self.grabbed = true;
        }
        if !down {
            self.grab = None;
        }
        let grab = match (&self.grab, latest) {
            (Some((drag, index)), Some(at)) => {
                drag.target(&camera.ray(at, viewport)).map(|target| Grab {
                    piece: *index,
                    vertex: drag.vertex,
                    target,
                })
            }
            _ => None,
        };
        self.sim.set_grab(handle, grab);
    }

    /// Queues the transform runs for the pointer position `now` when it or the stepping state
    /// changed since the last step.
    fn step_drag(
        &mut self,
        cx: &mut PanelContext<'_>,
        now: DVec2,
        step: bool,
        camera: &Camera,
        viewport: DVec2,
    ) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let pointer = GizmoPointer {
            from: drag.from,
            to: now,
            ctrl: step,
        };
        self.readout = drag_amount(drag, pointer, camera, viewport).map(|amount| (now, amount));
        if drag.last == (now, step) {
            return;
        }
        drag.last = (now, step);
        let (runs, changed) = drag_runs(drag, pointer, camera, viewport);
        if !changed && !drag.sent {
            return;
        }
        drag.sent = true;
        let command = CommandId::parse(CMD_TRANSFORM).expect("the command id is a qualified name");
        for params in runs {
            cx.run_command(command.clone(), params, Some(drag.gesture));
        }
    }

    /// Builds the scene of the solids, the cloths and pins of the active document in `session`
    /// and `gizmo` when it differs from the last frame's. `snapshot` is the latest of the run
    /// of the document, if one is on.
    fn refresh_scene(
        &mut self,
        gizmo: Option<Gizmo>,
        highlight: Option<Handle>,
        size: egui::Vec2,
        (camera, viewport): (&Camera, DVec2),
        (session, snapshot): (&Session, Option<&Arc<Snapshot>>),
        (pin_line, look): (Option<(DVec3, DVec3)>, SeamLook),
    ) {
        seamwright_prof::scope!(UI, "view3d.scene");
        let (Some(built), Some(open)) = (&mut self.built, session.active_document()) else {
            return;
        };
        let key = DrawKey {
            gizmo,
            highlight,
            size,
            camera: *camera,
            run: snapshot.map(|snapshot| (snapshot.steps, snapshot.time_s.to_bits())),
            pin_line,
            look,
        };
        if built.drawn.as_ref().is_some_and(|drawn| drawn.key == key) {
            return;
        }
        let (cloths, pins, mut lines) = self.cloth.build(
            (built.key.handle, open.editor().document()),
            open.selection(),
            snapshot,
            look,
        );
        lines.extend(pin_line.map(|(from, to)| SceneLine {
            from,
            to,
            colour: PIN_LINE_COLOUR,
        }));
        let scene = View3dScene {
            document: built.key.handle,
            solids: built
                .solids
                .iter()
                .map(|(id, solid)| SceneSolid {
                    solid: *solid,
                    selected: built.key.selection.contains(id),
                })
                .collect(),
            solids_change: built.change,
            cloths,
            pins,
            lines,
            gizmo: gizmo
                .map(|gizmo| gizmo.drawing(camera, viewport, highlight))
                .unwrap_or_default(),
            display: built.key.display,
        };
        let scene = Arc::new(scene);
        if let Some(link) = self.shared.render() {
            link.hand_over(Arc::clone(&scene));
        }
        #[cfg(test)]
        self.shared
            .set_drawn(Arc::clone(&scene), snapshot.map(Arc::clone));
        built.drawn = Some(Drawn {
            key,
            scene,
            generation: next_number(),
        });
    }
}

impl PanelView for View3dView {
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let label = cx.strings().text(Text::View3dArea).to_owned();
        let sense = Sense::click_and_drag();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        let response = response.accessible_name(label);
        crate::control::mark_panel(&response);
        self.shared
            .set_shown(rect, ui.layer_id(), ui.ctx().cumulative_pass_nr());
        self.follow_document(cx);
        if cx.take_frame_request() {
            self.frame_selection(cx, f64::from(rect.width() / rect.height()));
        }
        let camera = cx
            .session()
            .active_document()
            .map_or_else(Camera::fixed, |open| {
                Camera::from_pose(open.view_state().active_pose())
            });
        let settings = self.canvas.settings();
        let viewport = dvec2(f64::from(rect.width()), f64::from(rect.height()));
        let local =
            |pos: egui::Pos2| dvec2(f64::from(pos.x - rect.min.x), f64::from(pos.y - rect.min.y));
        let input = ui.input(|input| Input {
            pressed: input.pointer.primary_pressed(),
            down: input.pointer.primary_down(),
            origin: input.pointer.press_origin(),
            latest: input.pointer.latest_pos(),
            step: input.modifiers.command,
            escape: input.key_pressed(Key::Escape),
        });
        let handle = cx.session().active();
        let snapshot = handle.and_then(|handle| self.sim.snapshot(handle));
        self.running = handle.is_some_and(|handle| self.sim.is_running(handle));
        let piece_present = |piece: ObjectId| {
            cx.session()
                .active_document()
                .is_some_and(|open| open.editor().document().object(piece).is_some())
        };
        if !self.shared.pin_on()
            || self.started.as_ref().is_some_and(|(owner, started)| {
                Some(*owner) != handle || !piece_present(started.piece)
            })
        {
            self.started = None;
        }

        self.navigate(ui, cx, rect, &response, &settings);
        let menu_open = self.menu_command(ui, cx, rect, &response, (&camera, viewport));
        let was_grabbed = self.grabbed;
        // A running drag is cut short by Escape wherever the keyboard focus is; the other uses of
        // Escape wait until no text field, prompt or dialog takes the keys.
        if input.escape {
            match self.drag.take() {
                Some(drag) => cx.cancel_gesture(drag.gesture),
                None if self.boxing.is_some() => self.boxing = None,
                None if self.waiting.is_some() => self.waiting = None,
                None if cx.keys_blocked() => {}
                None if self.grab.is_some() => {
                    self.grab = None;
                    if let Some(handle) = handle {
                        self.sim.set_grab(handle, None);
                    }
                }
                None if self.started.is_some() => self.started = None,
                None if self.shared.pin_on() => cx.invoke(
                    CommandId::parse(CMD_PIN_TOOL)
                        .expect("the command id constant is a qualified name"),
                ),
                None => {}
            }
        }
        if input.pressed
            && input.down
            && self.drag.is_none()
            && response.is_pointer_button_down_on()
            && let Some(origin) = input.origin
        {
            self.begin_drag(&settings, local(origin), input.step, &camera, viewport);
        }
        if let Some(handle) = handle {
            let press = input
                .origin
                .filter(|_| input.pressed && input.down && response.is_pointer_button_down_on());
            let pointer = (press.map(local), input.latest.map(local), input.down);
            self.step_grab(handle, pointer, (&camera, viewport), snapshot.as_deref());
        }
        if input.pressed
            && input.down
            && response.is_pointer_button_down_on()
            && let Some(origin) = input.origin
        {
            self.begin_waiting(local(origin), &camera, viewport);
        }
        if let Some(now) = input.latest {
            self.step_box(local(now));
            self.step_waiting(&settings, local(now), input.step);
            self.step_drag(cx, local(now), input.step, &camera, viewport);
        }
        if self.drag.is_some() || self.boxing.as_ref().is_some_and(|boxing| boxing.real) {
            claim_escape(ui.ctx());
        }
        let shift = ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    Event::PointerButton {
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers,
                        ..
                    } if modifiers.shift
                )
            })
        });
        if !input.down
            && let Some(boxing) = self.boxing.take()
            && boxing.real
            && let Some(selection) = self.after_box_release(&boxing, shift, (&camera, viewport))
        {
            cx.set_selection(Selection::from_ids(selection));
        }
        let taken = was_grabbed || self.grabbed;
        if !input.down {
            self.drag = None;
            self.waiting = None;
            self.grabbed = false;
        }

        #[cfg(test)]
        self.shared.set_grab_held(self.grab.is_some());

        if self.drag.is_none() {
            self.readout = None;
        }

        let idle = self.idle_gizmo(&settings);
        let hovered = match (&self.drag, response.hover_pos(), idle) {
            (None, Some(at), Some(gizmo)) => gizmo.hit(&camera, viewport, local(at)),
            _ => None,
        };
        let highlight = self
            .drag
            .as_ref()
            .and_then(|drag| match drag.grip {
                Grip::Handle(handle) => Some(handle),
                Grip::Screen(_) => None,
            })
            .or(hovered);
        let gizmo = match &self.drag {
            Some(drag) => Some(drag.gizmo),
            None => idle,
        };
        let hidden = self.hidden_handles_line(gizmo.is_some());
        if self.shared.set_hidden_handles(hidden) {
            ui.ctx().request_repaint();
        }
        if snapshot.is_some() {
            ui.ctx().request_repaint_after(RUN_REPAINT);
        }
        let view_direction = (camera.target - camera.eye).normalize();
        let pin_line = self
            .started
            .as_ref()
            .zip(response.hover_pos())
            .zip(self.built.as_ref())
            .and_then(|(((_, started), at), built)| {
                let spot = self.cloth.spot(started.piece, started.anchor)?;
                let ray = camera.ray(local(at), viewport);
                let end = second_click(&self.cloth, &built.solids, spot, view_direction, &ray);
                Some((spot, end.world))
            });
        self.refresh_scene(
            gizmo,
            highlight,
            rect.size(),
            (&camera, viewport),
            (cx.session(), snapshot.as_ref()),
            (pin_line, SeamLook::of(&settings, ui.visuals().dark_mode)),
        );

        if response.clicked()
            && !taken
            && let Some(at) = response.interact_pointer_pos()
            && let Some(built) = &self.built
        {
            let ray = camera.ray(local(at), viewport);
            if self.shared.pin_on() {
                let document = cx
                    .session()
                    .active_document()
                    .map(|open| open.editor().document());
                if let Some((_, started)) = self.started.take() {
                    if let Some(spot) = self.cloth.spot(started.piece, started.anchor) {
                        let end =
                            second_click(&self.cloth, &built.solids, spot, view_direction, &ray);
                        let params = ParamValues::from([
                            (name("piece"), Value::Ref(Some(started.piece))),
                            (name("anchor"), Value::Point(started.anchor)),
                            (name("to"), Value::Ref(end.to)),
                            (name("at"), Value::Point3(end.at)),
                        ]);
                        let command = CommandId::parse(CMD_ADD_PIN)
                            .expect("the command id constant is a qualified name");
                        cx.run_command(command, params, None);
                    }
                } else {
                    match document.and_then(|document| {
                        first_click(&self.cloth, document, &built.solids, &ray)
                    }) {
                        Some(PinClick::Select(pin)) => {
                            cx.set_selection(Selection::from_ids([pin]));
                        }
                        Some(PinClick::Start(started)) => {
                            self.started = handle.map(|handle| (handle, started));
                        }
                        None => {}
                    }
                }
            } else {
                let hit = self.cloth.pick_click(
                    &built.pickable,
                    &built.solids,
                    &camera,
                    viewport,
                    local(at),
                );
                let selection = after_click(&built.key.selection, hit, shift);
                cx.set_selection(Selection::from_ids(selection));
            }
        }

        let on = self.menu;
        show_context_menu_opened(&response, menu_open, cx, |ui, cx| {
            Self::menu_entries(on, ui, cx);
        });

        seamwright_prof::scope!(UI, "view3d.submit");
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
        if cx.gpu_available() {
            if let Some(built) = &self.built
                && let Some(drawn) = &built.drawn
                && let Some(link) = self.shared.render()
            {
                let scene = (&drawn.scene, drawn.generation);
                paint_gpu(&painter, rect, scene, &camera, link);
            }
        } else {
            let message = cx.strings().text(Text::View3dNoGpu).to_owned();
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
            child.centered_and_justified(|ui| ui.add(Label::new(message).selectable(false)));
        }
        if let Some((at, amount)) = self.readout {
            let text = readout_text(cx.strings(), cx.units(), amount);
            let spot = rect.min + egui::vec2(at.x as f32 + 16.0, at.y as f32 + 16.0);
            egui::Area::new(egui::Id::unique("view3d.readout"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(spot)
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        let label = ui.add(
                            Label::new(text)
                                .selectable(false)
                                .wrap_mode(egui::TextWrapMode::Extend),
                        );
                        crate::control::mark_status(&label);
                    });
                });
        }
        if let Some(boxing) = self.boxing.as_ref().filter(|boxing| boxing.real) {
            let corner = |at: DVec2| rect.min + egui::vec2(at.x as f32, at.y as f32);
            let area = egui::Rect::from_two_pos(corner(boxing.from), corner(boxing.to));
            let selection = ui.visuals().selection;
            painter.rect_filled(area, 0.0, selection.bg_fill.gamma_multiply(0.25));
            painter.rect_stroke(area, 0.0, selection.stroke, egui::StrokeKind::Inside);
        }
    }
}
