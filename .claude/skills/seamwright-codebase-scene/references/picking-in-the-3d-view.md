# Picking, grabbing and pinning in the 3D view

The rules for what a pointer event reaches in the 3D view. All of them run on the CPU from `ClothLayer` (`seamwright-ui/src/view3d/cloth.rs`) and the `Built` solids of `View3dView`, so they work without a GPU.

## What picks what

- **Primary click.** `ClothLayer::pick_nearest(&built.pickable, ray, true)`: the nearest of the unlocked primitives, the cloths of unlocked pieces and the pins, by ray parameter in millimetres. A primitive wins a tie with cloth and a pin wins a tie with the cloth it sits on. A locked primitive and a locked piece are skipped, so the click reaches what lies behind them or nothing. Shift adds to or removes from the selection. While `view3d.pin_tool` is on the click goes to `pins::first_click` or `pins::second_click` instead.
- **Pin clicks.** `first_click(layer, document, &built.solids, ray)`: the nearest of every primitive (locked ones included, since they hide cloth), every pin marker (drawn at its place) and the cloths of unlocked pieces decides. A pin marker becomes the whole selection; cloth starts a pin (`StartedPin`: piece, the hit triangle's vertex nearest the hit point as `anchor` and drawn `spot`); a primitive nearest does nothing. `second_click(layer, &built.solids, &started, view_direction, ray)`: the nearest hit among every primitive and every drawn cloth (locked ones and the started piece included, pins excluded) gives a `PinEnd`: a primitive gives `to` and `at` in its own frame (`local_point`), a cloth its piece and the hit's pattern point (`ClothLayer::pattern_point`), no hit a point in space on the plane through the spot facing the camera (`space_point`). The view then runs `sim.add_pin` once and forgets the started pin.
- **Grab.** With Move, Rotate, Scale or Transform active and a run going, `ClothLayer::grab_hit(&built.solids, ray)` returns the cloth hit only when cloth is the nearest of every primitive, pin and cloth; a primitive or pin in front blocks the grab. A locked piece can be grabbed (a grab edits no document). The grab is also refused when the run's snapshot for the piece has another vertex count than the piece's mesh.
- **Right-click menu.** `pick_nearest(&built.solids, ray, false)`: every primitive, cloth and pin, locked ones included, so the menu always reaches what is under the pointer.
- **Gizmo.** Moves only unlocked selected primitives and unlocked selected pieces that have a drawn cloth.

## What the control layer reads

Each frame the view records where it drew: `View3dShared::set_shown` stores its rectangle, its window layer and the pass number (`egui::Context::cumulative_pass_nr`), and `shown` returns them (the 2D canvas does the same through `CanvasStatus`). Find point in the control layer (ui skill, `references/control-driver.md`) turns a world place or a cloth spot into a window position from these, and decides Covered with `ClothLayer::pick_nearest`, so a change to what picks what here changes what Find point reports.

## Snapshots

`ClothLayer::build` draws a run's snapshot positions for a piece only when their count equals the piece's mesh vertex count; otherwise it draws the stored or flat cloth. A run restarted on an earlier mesh (a cancelled 2D drag) can still publish positions of that mesh for a frame, and indexing the current mesh's triangles into them would run past the end.

## Tests

`view3d/tests/cloth.rs` (locked pieces, the menu, the snapshot count), `view3d/tests/pins.rs`, `view3d/tests/grab.rs` (`Shell::app().view3d_grab_held()` reads whether the view holds a grab; `in_front_of` in `cloth.rs` puts a point between the camera and a target) and `view3d/tests/pieces.rs`.
