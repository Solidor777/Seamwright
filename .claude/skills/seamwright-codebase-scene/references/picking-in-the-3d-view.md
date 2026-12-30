# Picking, grabbing and pinning in the 3D view

The rules for what a pointer event reaches in the 3D view. All of them run on the CPU from `ClothLayer` (`seamwright-ui/src/view3d/cloth.rs`) and the `Built` solids of `View3dView`, so they work without a GPU.

## The left press

`View3dView::ui` decides a primary press in this order; the first rule that fits takes it:

1. The camera gesture holds the primary button (`NavDrag::button`).
2. The Pin tool is on (`pins::first_click` and `second_click` handle the click).
3. A run grabs cloth (`step_grab`).
4. A gizmo handle is under the pointer (`begin_drag`, `Grip::Handle`).
5. Move or Transform is active, no run is going and the nearest unlocked object under the pointer (`pick_nearest(&built.pickable, ray, true)`) is a selected primitive (`Built::targets`) or piece (`Built::pieces`): a direct drag in waiting (`View3dView::waiting`: the press point and the hit point as anchor).
6. Any other press: a box in waiting (`BoxDrag { from, to, real }`).

`begin_waiting` takes rules 5 and 6 and returns at once for rules 1 to 4. While rule 1 holds (an orbit or pan mapped to the left button, with or without a modifier), `begin_drag`, `step_grab` and `begin_waiting` all start nothing, so the press only moves the camera; a press and release that does not travel is not a camera move and is still a click (selection, or a Pin tool click). A waiting box or direct drag becomes real once the pointer is `CLICK_SLOP_POINTS` (4 points) from the press (`step_box`, `step_waiting`); that sets `grabbed`, which the release reads (as `taken`, before it clears the flag) so a box or direct drag that becomes real in the frame of its release does not also click. Egui reports a click up to 6 points from the press, so a press of 4 up to 6 points that releases in one frame would otherwise do both. A press that never becomes real is a click (the rules below). A press held longer than 0.8 s of frame time is not a click for the toolkit; the window tests that click-sized drags use `Shell::start_with_frames_of`.

- **Box select.** The release of a real box (`after_box_release`) takes the unlocked primitives (`solid_in_rect` over `Built::pickable`), then the unlocked pieces (`ClothLayer::boxed`: `cloth_in_rect` over the last built cloths), whose drawn shape lies inside or crosses `ScreenRect::spanning(from, to)`. Objects behind others count; pins and locked objects never. Both tests cut away what lies nearer than the camera's near plane first (Sutherland and Hodgman 1974) and then test the projected polygon against the rectangle by the separating axis theorem (Ericson 2005, 5.2.1). Shift is read from the primary release event of the frame, once, for the box and the click; `after_box` replaces the selection or, with Shift, appends the boxed objects after it. Escape drops a box, real or still waiting, and a direct drag still waiting, keeping the selection and the tool.
- **Direct drag.** Only Move and Transform, with no run going (Select, Rotate, Scale and Pin never start one). The drag is a `Drag` with `Grip::Screen(anchor)` and an idle gizmo at the press; each step (`screen_runs`) sends one `scene.transform` run whose `position` list holds, for the targets then the pieces, the start position plus `screen_move` (rotation and size are not sent), under one `GestureId`: one undo step, and Escape cancels the gesture. It moves every selected unlocked object, not only the one pressed.
- **The Transform handle set.** `GizmoMode::Transform` hits the plane squares, the arrows (110 points long, `TRANSFORM_ARROW_LENGTH`) and the rings, no scale boxes. `Gizmo::hit` takes the nearest handle within 12 points; a handle replaces the best one only when it is nearer by more than `HIT_TIE` (1e-6 points), so on a tie the first of the mode's list wins: plane squares, then arrows, then rings. Move lists plane squares then arrows.
- **The readout.** `Gizmo::amount` gives a `DragAmount` for a handle: `Along` (signed mm along an arrow), `Moved` (mm, the length of a plane square's move), `Turned` (radians within (-pi, pi]) or `Factor`; a direct drag also reports `Moved`, the length of the `screen_move` vector in mm. The view never derives it from the moved objects.
- **The hidden-handles line.** After the gizmo step the view works out `HiddenHandles` (running, scale with pieces only, locked) when a tool with handles is active, the selection is not empty, no handles show and no drag, grab or real box runs, and stores it with `View3dShared::set_hidden_handles`. The status bar reads it with `hidden_handles(pass)` in a later frame, so the text lags the cause by one frame, and reads none when the view did not draw in the pass before (it is behind another tab).

## What picks what

- **Primary click.** `ClothLayer::pick_nearest(&built.pickable, ray, true)`: the nearest of the unlocked primitives, the cloths of unlocked pieces and the pins, by ray parameter in millimetres. A primitive wins a tie with cloth and a pin wins a tie with the cloth it sits on. Unless that hit is a pin, a seam line in reach comes before it (`ClothLayer`; `seamwright-codebase-sewing`). A locked primitive and a locked piece are skipped, so the click reaches what lies behind them or nothing. Shift adds to or removes from the selection. While `view3d.pin_tool` is on the click goes to `pins::first_click` or `pins::second_click` instead.
- **Pin clicks.** `first_click(layer, document, &built.solids, ray)`: the nearest of every primitive (locked ones included, since they hide cloth), every pin marker (drawn at its place) and the cloths of unlocked pieces decides. A pin marker becomes the whole selection; cloth starts a pin (`StartedPin`: piece, the hit's pattern point as `anchor`; its drawn place is read from `ClothLayer::spot`); a primitive nearest does nothing. `second_click(layer, &built.solids, &started, view_direction, ray)`: the nearest hit among every primitive and every drawn cloth (locked ones and the started piece included, pins excluded) gives a `PinEnd`: a primitive gives `to` and `at` in its own frame (`local_point`), a cloth its piece and the hit's pattern point (`ClothLayer::pattern_point`), no hit a point in space on the plane through the spot facing the camera (`space_point`). The view then runs `sim.add_pin` once and forgets the started pin.
- **Grab.** With Move, Rotate, Scale or Transform active and a run going, `ClothLayer::grab_hit(&built.solids, ray)` returns the cloth hit only when cloth is the nearest of every primitive, pin and cloth; a primitive or pin in front blocks the grab. A locked piece can be grabbed (a grab edits no document). The grab is also refused when the run's snapshot for the piece has another vertex count than the piece's mesh.
- **Right-click menu.** `pick_nearest(&built.solids, ray, false)` finds the nearest primitive, cloth or pin, locked ones included; `pin_or_seam_over` then keeps a pin, else takes an unlocked seam in reach (as a left click does), else keeps what `pick_nearest` found. A seam's menu offers Reverse Seam and Delete.
- **Gizmo.** Moves only unlocked selected primitives and unlocked selected pieces that have a drawn cloth.

## What the control layer reads

Each frame the view records where it drew: `View3dShared::set_shown` stores its rectangle, its window layer and the pass number (`egui::Context::cumulative_pass_nr`), and `shown` returns them (the 2D canvas does the same through `CanvasStatus`). Find point in the control layer (ui skill, `references/control-driver.md`) turns a world place or a cloth spot into a window position from these, and decides Covered with `ClothLayer::pick_nearest`, so a change to what picks what here changes what Find point reports.

## Snapshots

`ClothLayer::build` draws a run's snapshot positions for a piece only when their count equals the piece's mesh vertex count; otherwise it draws the stored or flat cloth. A run restarted on an earlier mesh (a cancelled 2D drag) can still publish positions of that mesh for a frame, and indexing the current mesh's triangles into them would run past the end.

## Tests

`view3d/tests/cloth.rs` (locked pieces, the menu, the snapshot count), `view3d/tests/pins.rs`, `view3d/tests/grab.rs` (`Shell::app().view3d_grab_held()` reads whether the view holds a grab; `in_front_of` in `cloth.rs` puts a point between the camera and a target) and `view3d/tests/pieces.rs`.
