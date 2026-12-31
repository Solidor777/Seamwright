---
name: seamwright-codebase-sewing
description: Use before reading, planning, implementing or reviewing code under src/seamwright-doc/src/sewing/, src/seamwright-doc/src/pattern/side.rs, src/seamwright-cmd/src/builtin/sewing/, src/seamwright-render/src/canvas/seams.rs, src/seamwright-sim/src/seams.rs or src/seamwright-sim/src/solver/ties.rs, or any work on seams, the Sew and Free Sew tools, sewing in a simulation run, or seams drawn and picked in the 2D or 3D view. Holds the seams between those parts, the invariants, the gotchas and where the tests are.
---

# Seamwright codebase: sewing

A seam is a document object that says two stretches of pattern edges are sewn. It is drawn in both views, and a simulation run pulls its sides together with ties. Load `seamwright-codebase-core` first, then the skill of each crate you touch.

## Where it lives

| Part | Path |
|---|---|
| Kind `sewing.seam`, `SeamView` | `src/seamwright-doc/src/sewing/` (`seamwright_doc::sewing`) |
| `SeamSide`, `SideGeom`, places on contours | `src/seamwright-doc/src/pattern/side.rs` |
| Mod: commands, tools, after-edit and delete rules | `src/seamwright-cmd/src/builtin/sewing/` (`SewingMod`) |
| 2D lines, colours, picking | `src/seamwright-render/src/canvas/seams.rs` |
| Ties along the cloth, finer edges, ripple | `src/seamwright-sim/src/seams.rs` |
| Ties in the solver, the sewing phase | `src/seamwright-sim/src/solver/ties.rs` |
| 2D canvas behaviour | `src/seamwright-ui/src/canvas/` (`select.rs`, `drag.rs`, `view.rs`, `mod.rs`) |
| 3D lines and picking | `src/seamwright-ui/src/view3d/cloth.rs` |

The object list, the properties of a seam and Find point are in the interface crate and are covered below. The Sewing menu lists Sew, Free Sew and Reverse Seam.

## The kind and the sides

- Section namespace `sewing`, `SECTION_VERSION` 1, kind `sewing.seam`. Each of the two sides (`_a`, `_b`) stores a contour reference, `from` and `to` as a segment reference plus a share of that segment's length (0 to 1), and the direction `forward`. `locked` is a Bool in the group `pattern.lock`.
- The record of a run is `sewn` (a flag) and `pulls` (one number per tie, newtons). Both, and the two shares of each side, are stored with the any-type, so the property panel does not list them.
- `SideGeom::read` gives `None` for a missing contour or segment, a side shorter than `MIN_SIDE_MM` (0.01) and, on an open contour, a walk that would end before it starts (a backward side that ends behind its start reads). A side on a closed contour may run past the first vertex and over several segments; a whole edge is shares 0 to 1 of one segment. `side_values(index, side)` panics for an index other than 0 or 1.

## The mod

- `builtin_mods` returns `SewingMod` after `PatternMod`. It registers the section, the kind, its messages, the commands, the two tools, a `DeleteRule` for the seam kind and an after-edit rule.
- Commands: `sewing.sew` and `sewing.move_end` are internal; `sewing.reverse` (menu name "Reverse Seam") reverses the second side of each selected seam. A locked seam refuses reverse, move and delete. A locked piece does not stop sewing, because sewing changes no pattern object. `sewing.reverse` and `sewing.move_end` clear the record.
- Tools: `sewing.sew_tool` takes the whole edge under the pointer, walked from the end nearer the click. Neither tool previews a refusal for a click it has just taken (the chosen edge, a stretch's start); the click itself is refused. Its pick is `Pointer { snap: false }`, so the canvas sends the true position. `sewing.free_sew_tool` takes two stretches by four clicks or a typed length; round a closed outline a stretch runs the shorter way. Both set `ToolDef::escape_steps_back`, so Escape takes back a step while the prompt accepts `Back`. Both have grid buttons, so each stays on after a seam and after an Escape with nothing to take back.
- **After-edit rule** (`rule.rs`, `keep_seams_in_step`). It acts when a touched id is a pattern object. A contour whose segment list is unchanged keeps ids and shares. Otherwise an end whose point is still on the contour (within `MIN_SIDE_MM`) stays there, and another end goes to the nearest point, in the pattern plane, of the edges that are new or reshaped (a segment id the old contour did not hold, or other curves), or of the whole contour when there is none. A side round a whole closed contour goes round the new one. A side that no longer reads, or whose new stretch covers an unchanged edge that the old one did not cover (as when its ends pass each other), removes the seam in the same undo step. Locked seams are moved too. The rule leaves the record alone.
- **Order of the rules.** After-edit rules run in registration order. The sewing rule is registered by a built-in mod and the cloth rule by `SimMod`, which the shell adds after `builtin_mods`, so the cloth rule reads seams that the sewing rule has already moved.
- Copying both sewn pieces copies the seam; a pasted seam has no record, and the paste does not select it (`builtin/pattern/clipboard.rs`).

## The record and who clears it

A run writes `sewn` and `pulls` in the same undo step as the cloth, for each seam whose values differ. Both are cleared by `sewing.reverse`, `sewing.move_end`, a paste (on the copy), Reset Cloth (`sim.reset`) and the cloth rule when it lays a piece flat (a flip, a mesh that fails) or changes a piece with no stored cloth (`clear_seam_runs`). When the cloth rule carries a drape over a changed outline or particle distance, it clears `pulls` and keeps `sewn`: the next run's ties start at their present gaps and wind in. An edit to a seam clears no drape.

## A simulation run

- `sim_scene(document, geometry, cloths)` fills `SimScene::seams` (`SimSeam` of `SimTie`s). A seam with a piece that has no cloth is left out.
- **Spacing.** Sides whose lengths differ by at most 2 percent of the shorter one (`NEARLY_EQUAL`) get ties at the mesh boundary vertices of the side with more of them, else at those of the shorter side; both ends are tied too. For an unequal seam `edge_samples` samples the longer side finer (`SAMPLES_PER_TIE`, 3 per segment of the shorter side), and `piece_cloths` meshes with that. A piece with a stored cloth keeps its mesh, so its finer edge arrives with its next flat mesh: after Reset Cloth, which removes the stored cloth, or after an edit that makes the rule mesh the piece again (sim skill, `references/carry.md`) or lay it flat.
- **Ripple.** A flat piece (within `FLAT_MM` of a plane) in a group with an unsewn seam starts with a ripple of at most `RIPPLE_MM` (1 mm) along its normal, the same every time. Cloth moved only within its plane counts as flat.
- **Ties** (`solver/ties.rs`): a distance spring between two spots on cloth, `STRENGTH_N_M_PER_M` (150,000 N/m per metre of seam). A tie closes its rest length with the functions pins use (`solver/closing.rs`), with a capped pull while it closes. The graphics card solver gets the same scene, and its contact reads the same linked pairs.
- **Sewing phase.** Pieces joined by ties, directly or through others, form a group (`group_labels`). A group with an unsewn seam has no gravity. The phase ends when every tie of the group is closed, or when in `LOOK_S` (0.5 s) no tie has come `PROGRESS_M` (5 mm) shorter; then the seams are sewn and gravity returns. A run that starts from a sewn seam has no phase.
- **Contact.** The vertices round a tie's two places are linked, so contact ignores them; where ties of different seams name a common vertex (a corner), the vertices of those ties are all linked with each other, and no other ties of those seams are.
- A run is at rest only when no group is sewing and each tie is closed or waiting.
- `ClothSolver::seam_runs` and `Snapshot::seams` report each seam's flag and pulls.

## The 2D view

- `seam_lines` draws each side `SEAM_OFFSET_PT` (4 points) toward the cloth side of an outline or hole, and to the left of an inner line's segment order, with a notch at the start and, on a selected seam, squares on the ends. The colour comes from the seam id (`seam_colour`).
- `pick_seam` skips locked seams and reaches ends only on selected seams. `seam_point(geometry, side, fraction, view)` gives a point of the drawn line.
- `canvas/select.rs` `under` decides what a press is on, in piece and point modes: a handle or guide in reach wins over a seam; a point wins unless a selected seam's end is nearer; an edge at least as near as the seam line wins over the line; a seam end wins over an edge; a seam line wins over the inside of a piece. A selected piece's transform frame handles take a press first.
- A dragged end runs `sewing.move_end` in one gesture and stops short of the other end. A press on a seam line drags nothing. The right-click menu on a seam has Reverse Seam and Delete.
- View commands: `canvas.toggle_seams` (Show Seams; hidden seams are not picked), `canvas.toggle_check_seams` (Check Seams, off at first) and `canvas.set_seam_difference` (3 mm at first), stored in the canvas settings file.

## The 3D view, the object list and the properties

- Each side is a line `SEAM_LIFT_MM` (0.5 mm) off both faces of the cloth, straight between ties. A selected seam takes the 3D view's selection colour, else the warning colour when Check Seams flags it, else its own.
- A click picks a pin first, then an unlocked seam within `SEAM_REACH_PT` (6 points) and at most `SEAM_BEHIND_MM` (5 mm) behind the nearest cloth or solid, then cloth or a primitive. A right-click picks in the same order, and on a seam its menu has Reverse Seam and Delete.
- The object list shows a "Seams" heading with "Seam n" rows while the document has a seam.
- The properties of one seam show Length A, Length B, Difference and a Reverse button (disabled for a locked seam) through `UiRegistrar::kind_details(kind, KindDetails)`.
- Find point: `FindPlace::Seam` (2D line) and `FindPlace::ClothSeam` (3D, JSON `cloth_seam`), each with seam, side and share `at`; neither is found while seams are hidden.

## Known limits

- A seam whose ends are matched the wrong way round, so that a piece has to turn over, closes only sometimes (1 of 6 in a trial). Reverse Seam is the cure.
- A gathered seam can leave up to 4 of 16 ties open, by up to 6.3 mm.
- Seam lines in 3D run straight between ties, so on a longer side they can cut across mesh parts and corners.

## Tests

| What | Where |
|---|---|
| Sides and the kind | `src/seamwright-doc/src/pattern/side/tests.rs`, `sewing/tests.rs` |
| Commands, rules, tools | `src/seamwright-cmd/src/builtin/sewing/tests.rs`, `tools/tests.rs` |
| 2D lines and picking | `src/seamwright-render/src/canvas/seams/tests.rs` |
| Ties in the scene and the solver | `src/seamwright-sim/src/seams/tests.rs`, `solver/tests/seams.rs`, card tests in `solver/tests/card.rs` and `card_contact.rs` |
| Canvas, 3D view, list, properties | `src/seamwright-ui/src/`: `canvas/tests/seams.rs`, `view3d/tests/cloth.rs`, `object_list/tests.rs`, `properties/tests.rs`, `control/tests/find.rs`, `app/tests/exit_cases/sewing.rs` |
| End to end with clicks | `src/seamwright-ui/src/app/tests/sewing_exit.rs` (`two_squares_sewn_with_clicks_hang_over_a_cube`) |

Test helpers for seams in the simulation crate (`edge_side`, `sew`, `seam_view`, `store_seam_run`) are in `src/seamwright-sim/src/fixtures.rs`.
