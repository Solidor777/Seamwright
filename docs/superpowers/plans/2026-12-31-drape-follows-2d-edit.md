# The Drape Follows a 2D Edit, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use parallel-subagent-development, with the dispatching-sdd-agents skill, to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking. Each task brief carries, word for word, the task's own text, the Global Constraints section and the Shared interfaces section, because an implementer sees only its brief.

Execution method: parallel

**Goal:** A tube skirt of two rectangles, sewn at the sides and draped on a cone, keeps its drape when its pattern is edited in 2D, and takes the new shape when it is simulated.

**Architecture:** The after-edit rule `keep_cloth_in_step` stops removing the cloth. A new module `carry` beside it moves the 2D points of the stored mesh with the outline and leaves the 3D positions alone. It meshes the piece again on the old drape only when the segments or the particle distance changed, or when the moved mesh is worn out. One smooth fill (Laplace's equation) serves both. Commands, the solver, the run control and the file format do not change.

**Tech Stack:** Rust, glam, spade (through the existing mesher). No new dependency.

**Spec:** docs/superpowers/specs/2026-12-31-drape-follows-2d-edit-design.md

## Global Constraints

- No unrequested features, shims or defensive code. A guard against input the product cannot send is not requested.
- No change to a file under `src/seamwright-sim/src/energy/` or `src/seamwright-sim/src/solver/`: another branch changes the pull of seams and pins there. A task that finds such a change is needed stops and reports it.
- The flat pattern is the rest state. Nothing derives a rest shape from a drape.
- The carried cloth is written with `tx.set` on the same cloth object, never by removing it and inserting another. A drag is one gesture with one edit per frame: repeated sets of one value merge into one undo entry, removed and inserted objects pile up.
- Line 1 of a new Rust file is `// SPDX-License-Identifier: GPL-3.0-only`. Test bodies live in `<stem>/tests.rs`, never inline. Every item has a doc comment; a `mod` line has none.
- Comments, strings and test names carry no dates, no task or plan references, no history ("now", "no longer", "used to") and no names of proprietary software. Every physical value states its unit. Doc comments follow `.claude/doc-truthfulness-rules.md`.
- No lint suppression. No edit to a gate, a gate script, an allowlist or a hook.
- Run cargo only as `node scripts/limited-cargo.mjs cargo ... -j 2`. Tests named `timed_` run only by the exact name, one at a time.
- Commit with the repository's own git identity, after `pnpm gate:commit` passes, never with `--no-verify`. The message ends with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>` and holds no session link and no local path. Do not push.
- Delete only with `trash`. Temporary files go under `temp/`, pictures and profiles under `debug/dumps/`; git ignores both.

## What the code does today

Read from the code while planning. Each task repeats what it needs.

1. **A sewn seam with empty stored pulls** starts a run with gravity on. Each tie starts with no pull at its present gap and winds in at 250 mm/s; a closed tie is a full spring from the first step. Clearing the pulls and keeping `sewn` is therefore enough.
2. **Contours and stored boundary vertices can be matched by segment and share.** The stored mesh does not record how finely its edges were sampled, so the match is by place: `nearest_place` finds the contour, the segment and the share of each boundary vertex on the old pattern.
3. **The load check** (`cloth_fits`) asks that each of the first `boundary` vertices lies within 0.01 mm of the outline or a kept internal contour, and that each contour point has a boundary vertex within 0.01 mm. A mesh moved by share meets it. It does not look at angles or turned triangles.
4. **Two pieces changed by one edit** are handled one after the other by the rule's loop, each with its own cloth. A pin between them is mapped on its held side by one and on its target side by the other.
5. **Tests that change:** in `rule/tests.rs` `scaling_a_piece_makes_it_flat`, `moving_one_corner_makes_the_piece_flat_and_keeps_its_pins`, `changing_the_particle_distance_makes_the_piece_flat_and_keeps_its_pins` and `a_distance_change_that_keeps_the_boundary_samples_still_drops_the_cloth`; in `sim_mod/tests.rs` `reset_and_a_changed_outline_clear_the_record`; in `control/tests.rs` `timed_a_2d_edit_while_running_turns_simulate_off`, `timed_a_2d_edit_with_the_preference_resumes_the_run` and `timed_changing_the_particle_distance_while_running_turns_simulate_off`; in the interface crate's `app/tests/drape.rs` `timed_typing_a_particle_distance_while_simulating_turns_simulate_off`. `flipping_a_piece_makes_it_flat` stays as it is.
6. **The cost of one frame of a drag** (inferred from the code, not timed): two copies of the whole document (one in the sewing rule, one here), several builds of the pattern geometry, the cloth's lists read and written as document values, the nearest place of each boundary vertex, the smooth fill, one scan of the triangles per pin, then the 3D view's rebuild and upload of the cloth. A frame that meshes again adds the mesher and one scan of the triangles per new vertex.

## A reading that shapes the proof

Measured while planning, with the solver of this branch in Normal mode and the 2D points moved evenly by hand. Two 450 x 400 mm panels at 20 mm particle distance, a cone of radius 250 mm and height 1000 mm. All runs settled within 2.6 s of simulated time.

| Edit, then simulate | Middle of the front hem | Widest seam gap | Nearest vertex to the cone |
|---|---|---|---|
| none | 420.6 mm high | 0.31 mm | 1.5 mm outside |
| front hem 100 mm down | 399.6 mm | 1.87 mm | 1.2 mm outside |
| both hems 100 mm down | 415.6 mm | 0.69 mm | 1.4 mm outside |
| front side 40 mm out | 397.1 mm | 0.19 mm | 1.7 mm outside |
| both hems 100 mm up | 425.0 mm | 0.22 mm | 1.6 mm outside |

A straight tube slides down a cone until its hem fits the cone, so its width sets the hem's height. Cloth added at the hem mostly raises the top of the tube. A hem dragged 100 mm down therefore ends about 21 mm lower, not 100 mm. With one hem longer, 500 mm of side is sewn to 400 mm, which stretches the short side and holds the ties up to 1.9 mm apart. This is right for the shape and is no fault of the carried drape.

## Shared interfaces

Fixed names and types. A task that needs a change stops and reports it.

```rust
// src/seamwright-sim/src/carry.rs   (declared in lib.rs as: mod carry;)
/// A cloth brought to an edited pattern, and where the old mesh's points went on the way.
pub(crate) struct Carried {
    pub cloth: ClothView,
    /// The old mesh with its 2D points moved to the new outline; None when the segments changed.
    pub moved: Option<PieceMesh>,
}
/// The cloth of the piece `was` on the edited piece `is` of `geometry`. `particle_mm` is the particle
/// distance before and after. None when the piece is to be laid out flat: it was turned over, or
/// its new outline cannot be meshed.
pub(crate) fn carry_cloth(document: &Document, geometry: &PatternGeometry, was: &PieceGeom, is: &PieceGeom, particle_mm: [f64; 2], cloth: &ClothView) -> Option<Carried>;
/// The point of `to` at the triangle and weights `point` has in `from`; both have the same triangles.
pub(crate) fn carry_point(from: &PieceMesh, to: &PieceMesh, point: DVec2) -> DVec2;
/// Whether both pieces have the same contours in the same order, each with the same role, closed
/// flag and segment ids.
pub(crate) fn keeps_segments(was: &PieceGeom, is: &PieceGeom) -> bool;
fn move_mesh(was: &PieceGeom, is: &PieceGeom, mesh: &PieceMesh) -> PieceMesh;
/// How far a mesh is from what the mesher makes at a particle distance.
struct Wear { all_turned: bool, any_turned: bool, least_angle_deg: f64, longest: f64, mean_area: f64 }
fn wear(mesh: &PieceMesh, particle_mm: f64) -> Wear;
impl Wear { /// Above 1 the mesh is worn.
    fn score(&self) -> f64; }
fn mesh_again(document: &Document, geometry: &PatternGeometry, is: &PieceGeom, particle_mm: f64, old: &PieceMesh, positions: &[DVec3]) -> Option<ClothView>;

// src/seamwright-sim/src/carry/smooth.rs   (declared in carry.rs as: mod smooth;)
/// Replaces the values whose `known` is false by the solution of Laplace's equation on `mesh`.
pub(super) fn fill(mesh: &PieceMesh, values: &mut [DVec3], known: &[bool]);

// src/seamwright-sim/src/rule.rs
/// Clears the stored pulls of each seam with a side on `piece`; `sewn` stays.
fn clear_seam_pulls(tx: &mut Transaction<'_>, geometry: &PatternGeometry, piece: ObjectId) -> Result<(), CommandError>;
```

## Lanes

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| T1 carry the drape | `src/seamwright-sim/src/carry.rs`, `src/seamwright-sim/src/carry/smooth.rs`, `src/seamwright-sim/src/rule.rs`, `src/seamwright-sim/src/lib.rs` | the build | none | G1 | phase end | no |
| T2 simulation tests | `src/seamwright-sim/src/carry/tests.rs`, `src/seamwright-sim/src/carry.rs` (its test line), `src/seamwright-sim/src/rule/tests.rs`, `src/seamwright-sim/src/sim_mod/tests.rs`, `src/seamwright-sim/src/control/tests.rs` | the build | T1 | G1 | phase end | no |
| T3 window test and profile | `src/seamwright-ui/src/app/tests/` | the build | T1 | G1 | phase end | no |
| T4 records and skills | `docs/`, `.claude/skills/` | none | T2, T3 | G1 | phase end | no |

T2 and T3 share no file. They run at the same time when two builds of two jobs each fit the machine, otherwise one after the other.

| Stop | Where | Kind |
|---|---|---|
| The controller looks at the pictures and numbers of the first run | T1 step 8 | stops this lane (T2, T3 and T4 wait on it) |
| A drag frame passes 16.7 ms | T3 step 4 | stops this lane |
| A change to the solver's or the energies' files is found necessary | any task | stops everything |

---

### Task 1: The drape follows the pattern, run once

The owner asked for a tube skirt that follows a 2D edit. This task builds that behaviour and shows it once in the real program. It writes no tests: the controller looks at the result first.

**Files:**
- Create: `src/seamwright-sim/src/carry.rs`, `src/seamwright-sim/src/carry/smooth.rs`
- Modify: `src/seamwright-sim/src/rule.rs` (module doc, `keep_cloth_in_step` and its doc comment, new `clear_seam_pulls`), `src/seamwright-sim/src/lib.rs` (`mod carry;`)
- Read: the skills seamwright-codebase-core, -sim, -sewing, -pattern, -prof and -mcp; in `src/seamwright-sim/src/` `rule.rs`, `mesh/mod.rs`, `place.rs`, `seams.rs` (`edge_samples`), `linear.rs`, `prof.rs`; `cloth_fits` and `ClothView` in `src/seamwright-doc/src/cloth/mod.rs`; `nearest_place` in `src/seamwright-doc/src/pattern/side.rs`

**Interfaces:**
- Uses: `nearest_place(contour, at) -> (ContourPlace { segment, fraction }, f64)`; `ContourGeom::path` with `length_at(edge.curves.start, 0.0)` and `point_at_length(s)`, as the edge sampling in `mesh/mod.rs` uses them; `sampled_rings`, `mesh_rings`, `edge_samples`, `locate`; `BlockPattern`, `BlockMatrix`, `sorted_pairs` and `pcg` of `linear.rs`.
- Gives: the Shared interfaces.

- [ ] **Step 1: The smooth fill.** `fill` solves Laplace's equation with linear finite elements (cotangent weights) on `mesh.vertices`, using each triangle's absolute area. The unknowns are the vertices with `known` false that belong to a triangle; their blocks are the weight times the identity, one body `0..n`, tolerance 1e-10, at most 10 iterations per unknown and at least 100. An unknown vertex in no triangle keeps the value it came with. Return at once when there is no unknown. The weights reproduce a linear displacement exactly, so a stretched or widened rectangle keeps an even mesh; say so in the comment. Cite Pinkall and Polthier 1993, "Computing discrete minimal surfaces and their conjugates", for the weights.

- [ ] **Step 2: Moving the mesh.** `move_mesh` matches each of the first `boundary` vertices to the nearest contour of `was` (outline first, then the internals in order; the first of equal distances wins) and puts it at the same segment and share on the same contour of `is`. The other vertices get their old place plus the displacement from `fill`, where the known values are the boundary displacements with z = 0. Triangles and `boundary` are copied. Cite the source of the idea: Umetani, Kaufman, Igarashi and Grinspun 2011, "Sensitive Couture for Interactive Garment Modeling and Editing".

- [ ] **Step 3: Wear.** `wear` reads: whether every triangle, and whether any triangle, has an area of zero or less; the least angle in degrees; the longest edge divided by the particle distance; the mean triangle area divided by that of the equilateral triangle whose side is the particle distance. `score` is infinite when a triangle is turned over, otherwise the largest of `MIN_ANGLE_DEG_KEPT / least_angle_deg`, `longest / MAX_EDGE_KEPT` and `MIN_AREA_KEPT / mean_area`.

  Take the three limits from a reading, not from a guess. In a throwaway program under `temp/` (not committed), mesh these fresh and print the least angle, longest edge and mean area of each: rectangles 450 x 400 and 100 x 60 mm at 20 mm; 200 x 200 mm at 10 mm and at 40 mm; a circle of 200 mm diameter at 20 mm; a 200 x 200 mm rectangle with a 60 x 60 mm hole; the same rectangle with one side split 5 mm from a corner; a triangle with an 8 degree corner between two 300 mm sides. Leave the 8 degree triangle out of the limits and report it apart. Then:
  - `MIN_ANGLE_DEG_KEPT` = half of the smallest least angle, rounded down to a whole degree;
  - `MAX_EDGE_KEPT` = one and a half times the greatest longest edge, rounded up to one decimal;
  - `MIN_AREA_KEPT` = a quarter of the smallest mean area, rounded down to two decimals.

  Each constant's comment gives its unit and says that it is that share of what the mesher makes.

- [ ] **Step 4: Meshing again.** `mesh_again` meshes `sampled_rings(is, particle_mm, &edge_samples(document, geometry))` and returns None on a `MeshError`. Each new vertex is located in `old` with `locate`. Within a quarter of the particle distance of the point `locate` gives, its position is that point of the old drape and is known. The quarter is there because new samples on a curved edge lie a little outside the old chords: treated as outside, a sewn edge would be pulled inward and its seam would open. A vertex farther away starts with the located position and gets the `fill` of its neighbours.

- [ ] **Step 5: The choice.** `carry_cloth`:
  1. Segments not kept: `mesh_again` on the stored mesh; `moved` is None.
  2. Segments kept: move the mesh. If every triangle turned over, return None (a flip, whose front then faces the other way).
  3. Particle distance changed, or a triangle turned over, or `cloth_fits` fails for the moved cloth: `mesh_again` on the moved mesh.
  4. Score above 1: `mesh_again` on the moved mesh, and take the new cloth only when its score is at most 0.75 of the moved one's; otherwise keep the moved cloth. A pattern with a sharp corner has a worn score even when fresh; without this comparison each frame of a drag would replace its mesh and smooth the drape.
  5. Otherwise the moved cloth with its positions as stored.

  Wrap steps 1 to 5 in `seamwright_prof::scope!(crate::prof::SIM, "sim.carry")`, and `mesh_again` in the scope `sim.carry_mesh`.

- [ ] **Step 6: The rule.** In `keep_cloth_in_step` open the scope `sim.keep_in_step` after the last early return. A piece whose particle distance and `piece_rings` are both unchanged is skipped, as today. With the distance unchanged, a rigid motion goes to `absorb_motion` as today, but only when `keeps_segments` is true: a hole turned into an internal shape leaves every sampled point where it was, which reads as a motion of zero, and its mesh still lacks the filled part. In each other case, for the piece's stored cloth: call `carry_cloth`.
  - Some: set `vertices`, `triangles`, `boundary` and `positions` on the same cloth object (only those that differ, from `ClothView::values`); call `clear_seam_pulls`; when `moved` is Some, set the `anchor` of the pins held on the piece and the `at` (z kept) of the pins pinned to it with `carry_point` from the old mesh to the moved one. A pin's `pull` is not touched.
  - None: remove the cloth and call `clear_seam_runs`, as today.
  - A piece with no stored cloth: clear its seams with `clear_seam_runs`, as today; its pins stay.

  Read the pins and the cloth before the first `set`. Rewrite the module doc and the rule's doc comment to say what the rule does.

- [ ] **Step 7: Build and see which tests change.**
  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -j 2 -- --skip timed_`
  Expected: exactly these five fail, each because it expects a flat piece or a cleared record: `scaling_a_piece_makes_it_flat`, `moving_one_corner_makes_the_piece_flat_and_keeps_its_pins`, `changing_the_particle_distance_makes_the_piece_flat_and_keeps_its_pins`, `a_distance_change_that_keeps_the_boundary_samples_still_drops_the_cloth`, `reset_and_a_changed_outline_clear_the_record`. Another failure is a fault of this task: find its cause. Leave the five alone.

- [ ] **Step 8: Run it once, end to end.** Build `node scripts/limited-cargo.mjs cargo build --release -p seamwright --features profile -j 2`. Start the program with its own settings folders and remote control on, as the prof and mcp skills say, and drive it through the control layer.

  Set-up by commands: two rectangles 450 x 400 mm with corners at pattern (0, 0) and (550, 0); `scene.transform` with positions (-225, 480, 140) and (775, 480, -140) mm and rotations (0, 0, 0) and (0, pi, 0) rad; `scene.add_cone`, then radius 250 and height 1000 mm. Then by simulated input: the Sew tool, a click on the pattern at (450, 350) and (550, 350), then at (0, 350) and (1000, 350); Simulate; wait until the cloth has settled; Simulate off. Save the project.

  Then each of these from that saved drape, with simulated drags in point mode (press D with the pattern view active):
  1. the front's hem edge (press at (225, 0)) 100 mm down, simulate;
  2. undo back to the drape, then both hems 100 mm down, simulate;
  3. undo, then the front's right side 40 mm out, simulate. A press on that edge can pick the seam that lies on it; if it does, select both right corners (click one, Shift+click the other) and drag one corner;
  4. undo, then a drag of the front's lower left corner by (30, -40) mm, back, and out again, in one press; before simulating, compare the 2D points with those of a fresh drag straight out;
  5. undo, then split the front's hem edge in the middle and simulate; then a 60 x 60 mm hole in the middle of the front, simulate, fill it by setting its contour's role to internal, simulate.

  For each, before and after simulating: a picture of the 3D view and of the pattern view; the height of the middle of each hem; the widest gap of each seam; the deepest vertex in the cone; whether the mesh was made again; the wear score. For 4, the largest distance between the two sets of 2D points after the return to the start and after the second way out. For each undo, whether the positions equal those before the edit bit for bit. Compare 1 to 3 with the table "A reading that shapes the proof": more than a third off is a finding to explain.

  Also report the longest frame during the drags and the scopes in it. One run on a shared machine: name what else was running, and draw no verdict.

- [ ] **Step 9: Clean up, commit, stop.** Trash the throwaway program and the settings folders; keep the pictures under `debug/dumps/` for the controller. The five tests above fail at this commit and Task 2 changes them, so do not run the push tier. Commit: "Keep the drape when a piece is edited in 2D". Report the limits with their readings, the pictures' paths and the numbers. **Stop here (stops this lane):** the controller looks before any test is written.

---

### Task 2: Tests of the carried drape in the simulation crate

The owner asked for a drape that follows a 2D edit. `keep_cloth_in_step` carries it through the module `carry`; this task proves each situation once and brings the older tests to the new behaviour.

**Files:**
- Create: `src/seamwright-sim/src/carry/tests.rs`; add `#[cfg(test)] mod tests;` to `carry.rs`
- Modify: `src/seamwright-sim/src/rule/tests.rs`, `src/seamwright-sim/src/sim_mod/tests.rs`, `src/seamwright-sim/src/control/tests.rs`
- Read: the skill seamwright-codebase-sim and its `references/tests.md`; `src/seamwright-sim/src/fixtures.rs`, `rule.rs`, `carry.rs`, `carry/smooth.rs`

**Interfaces:**
- Uses fixtures `draped_piece() -> (Session, piece, cloth, pin)` (100 x 60 mm, pin anchor (30, 20)), `draped_position(v)` (linear in `v`, so any point of the drape is known exactly), `document_session`, `add_rectangle`, `drape`, `cloth_view`, `pin_view`, `add_pin_to`, `sew`, `seam_view`, `store_seam_run`, `select`, `run`, `undo`, `snapshot`.
- The brief carries Task 1's reading of the drift (step 8, item 4) as `DRIFT_READING_MM`.

- [ ] **Step 1: Write `carry/tests.rs`.** The first comment of each test states what passes. `vertices_on_outline` means `cloth_fits(&geometry, &cloth)`.

```rust
#[test] fn a_dragged_corner_leaves_every_world_position_alone()
    // draped_piece, pattern.move of outline vertex 0 by (-5, -3)
    // positions and triangles == before; vertices != before; cloth_fits; the cloth id is the same;
    // one undo gives document content == before.
#[test] fn a_side_moved_out_stretches_the_mesh_evenly()
    // both corners at x = 100 moved by (20, 0): every vertex v0 -> (v0.x * 1.2, v0.y) within 1e-6 mm.
#[test] fn a_long_drag_out_and_back_returns_the_mesh()
    // 60 moves of corner 0 by (-0.5, -0.4), then 60 by (0.5, 0.4), all with one GestureId::fresh() given to Session::run:
    // largest distance of a vertex from its start < RETURN_LIMIT_MM; positions == before.
#[test] fn a_split_edge_lays_the_new_mesh_on_the_old_drape()
    // pattern.split_segment of the lower edge at ratio 0.37: vertices != before;
    // each position within 1e-6 mm of draped_position(vertex); cloth_fits.
#[test] fn a_new_particle_distance_lays_the_new_mesh_on_the_old_drape()
    // particle distance 10: more vertices than before; positions as above; undo restores the content.
#[test] fn a_filled_hole_is_spanned_by_the_cloth_round_it()
    // 200 x 200 mm piece with a 60 x 60 mm hole, draped; pattern.set_contour_role to internal:
    // a vertex lies inside the former hole; every position within 0.01 mm of draped_position(vertex)
    // (the smooth fill of a linear drape is linear).
#[test] fn a_curved_edge_split_keeps_its_edge_on_the_old_edge()
    // a circle of 200 mm diameter at 20 mm, draped, one segment split: each boundary vertex within
    // 5 mm (a quarter of the particle distance) of draped_position(vertex).
#[test] fn a_piece_with_a_sharp_corner_keeps_its_mesh_through_a_drag()
    // a triangle with an 8 degree corner between two 300 mm sides, draped, whose fresh mesh scores above 1; ten moves of another corner by
    // (1, 0): triangles == before.
#[test] fn a_piece_pressed_very_narrow_gets_a_new_mesh()
    // pattern.scale x 0.05, y 1 on the 100 x 60 mm piece: triangles != before; cloth_fits;
    // wear(new).score() <= 0.75 * wear(moved).score().
#[test] fn an_outline_pulled_across_a_hole_makes_the_piece_flat()
    // the piece with the hole in its middle; the corner (0, 0) moved by (110, 110), into the hole: no cloth object;
    // undo restores the content.
#[test] fn a_changed_cloth_survives_save_and_open()
    // corner moved, then an edge split; saved and opened in a second session with the scratch folder
    // and commands a_drape_saved_and_opened_resumes_with_no_marked_pair_and_stays_settled uses:
    // one cloth, vertices and positions equal those saved.
```

  `RETURN_LIMIT_MM` is twice `DRIFT_READING_MM`, but not below 0.01 mm. If it would pass 1 mm (a twentieth of the default particle distance), stop and report: the drift is then a finding, not a limit.

- [ ] **Step 2: Bring the rule's tests over** (`rule/tests.rs`).
  - Cut `scaling_a_piece_makes_it_flat`, `changing_the_particle_distance_makes_the_piece_flat_and_keeps_its_pins` and `a_distance_change_that_keeps_the_boundary_samples_still_drops_the_cloth`: the tests of step 1 cover them.
  - Replace `moving_one_corner_makes_the_piece_flat_and_keeps_its_pins` by `a_pin_keeps_its_spot_when_its_piece_changes_shape`: both corners at x = 100 moved by (20, 0); the held pin's anchor goes from (30, 20) to (36, 20) within 1e-6 mm; its `at` and `pull` are equal to before.
  - Add `a_pin_keeps_its_target_spot_when_the_target_piece_changes_shape`: `pin_between_pieces` with the target piece draped; the target's far side moved by (20, 0); `at` is mapped by the same stretch within 1e-6 mm with z equal; the anchor is equal to before.
  - Add `a_sewn_seam_stays_sewn_when_a_side_changes`: two draped 100 x 60 mm pieces sewn on their 100 mm edges, `store_seam_run(.., &[1.0, 2.0])`; a corner of one moved by (-5, -3): `sewn` true, `pulls_n` empty. The same with a seam whose `sewn` is false: it stays false.
  - `flipping_a_piece_makes_it_flat` stays unchanged and passes.

- [ ] **Step 3: The other two files.**
  - `sim_mod/tests.rs`: rename `reset_and_a_changed_outline_clear_the_record` to `reset_clears_the_record_of_the_pieces_seams` and cut its corner move and the assertion after it.
  - `control/tests.rs`: in `timed_a_2d_edit_while_running_turns_simulate_off` replace the lines from `cloths(..).is_empty()` to the end by: one cloth, its positions equal to those stored before the `sync` call. In `timed_a_2d_edit_with_the_preference_resumes_the_run` and `timed_changing_the_particle_distance_while_running_turns_simulate_off` replace `is_empty()` by `len() == 1`. `timed_changing_the_particle_distance_with_the_preference_restarts_on_the_new_mesh` stays and passes.

- [ ] **Step 4: Show that each new test can fail.** With `carry_cloth` returning None at its first line, run `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -j 2 carry` and the three new rule tests by name. Expected: all fail except `an_outline_pulled_across_a_hole_makes_the_piece_flat`. Take the line out.

- [ ] **Step 5: Run and commit.**
  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-sim -j 2 -- --skip timed_`, then each of the four `timed_` tests of step 3 by name with `--test-threads=1`. Expected: 0 failed. If the machine is too busy for the timing tests, say so in the report; do not run them another way.
  Run: `node scripts/limited-cargo.mjs cargo clippy -p seamwright-sim --all-targets -j 2 -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items`. Expected: no warning.
  Commit: "Test the drape that follows a 2D edit".

---

### Task 3: The skirt on the cone in the window, and the profile of a drag

The owner asked for a tube skirt of two rectangles that follows a 2D edit. This task proves it in the whole window with simulated clicks and drags, and reads what a frame of such a drag costs.

**Files:**
- Create: `src/seamwright-ui/src/app/tests/skirt_exit.rs`
- Modify: `src/seamwright-ui/src/app/tests/mod.rs` (`mod skirt_exit;` after `mod sewing_exit;`), `src/seamwright-ui/src/app/tests/drape.rs`; `src/seamwright-ui/src/app/tests/sewing_exit.rs` only to make the helpers named below `pub(super)`
- Read: the skills seamwright-codebase-ui (with `references/exit-tests.md`) and seamwright-codebase-prof; `sewing_exit.rs`, `drape_exit.rs`, `drape.rs`; `canvas_drag`, `shell_rect`, `run_pattern` in `src/seamwright-ui/src/fixtures.rs`

**Interfaces:**
- Uses `Shell`, `shell_rect`, `click_menu`, `settle`, `simulate_on`, `stop`, `stored_cloths`, and from `sewing_exit.rs` `click_pattern`. `seam_places(document, &geometry, &cloths)` gives the ties of every seam; `solid_of(object)` and `Solid::signed_distance(point).distance` give the distance to the cone in mm, negative inside.
- The brief carries Task 1's numbers for the front hem drag. The limits below are half of the planned hem drop and one and a half times the planned gap; if Task 1 read other numbers, the controller writes the limits by the same rule into the brief.

- [ ] **Step 1: Write the exit test** `a_skirt_on_a_cone_follows_a_hem_drag`.
  - Set-up by commands: `shell_rect` 450 x 400 mm at (0, 0) and (550, 0); `scene.transform` with positions (-225, 480, 140) and (775, 480, -140) mm and rotations (0, 0, 0) and (0, pi, 0) rad; the cone from the menu, then `scene.transform` with radius 250 and height 1000 mm; the pattern view in front, selection cleared, zoom to fit.
  - By input: "Sew", clicks at pattern (450, 350), (550, 350), (0, 350), (1000, 350); the 3D view, Space, `settle(&mut shell, false)`, Space, `stop`.
  - The pattern view, `press("D")`, `canvas_drag` from (225, 0) to (225, -100) with no modifier. Before simulating (`world_positions`, `seams`, `front_bounds` and the readers below are written in this file, over `stored_cloths` and the document):

```rust
assert_eq!(world_positions(&shell), draped);          // the edit moves nothing in 3D
assert!(seams(&shell).iter().all(|seam| seam.sewn));  // two seams
let drag = -front_bounds(&shell).min.y;
assert!((drag - 100.0).abs() < 5.0, "the hem went {drag} mm down");   // snapping may shift it
```

  - The 3D view, Space, `settle`, Space, `stop`. Then:

```rust
let drop = hem_before - hem_middle_mm(&shell);  // mean height of the front's vertices on its hem, within 30 mm of the middle
assert!(drop > 10.0, "the hem ends only {drop} mm lower");
for gap in widest_gaps_mm(&shell) { assert!(gap < 3.0, "a seam is {gap} mm open"); }
assert!(deepest_mm(&shell) > -1.0);             // least signed distance of a vertex to the cone
assert!(seams(&shell).iter().all(|seam| seam.sewn));
```

  The doc comment says why the hem does not go down by the whole 100 mm: the tube slides down the cone until its hem fits, so added length mostly raises its top; and that sides of 500 and 400 mm sewn together stretch the shorter one, which holds the ties apart.

- [ ] **Step 2: Run it, and show that it can fail.**
  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -j 2 a_skirt_on_a_cone_follows_a_hem_drag`. Expected: 1 passed. With `carry_cloth` in `src/seamwright-sim/src/carry.rs` returning None at its first line it fails at the first assertion after the drag. If Task 2 runs in the same folder, do that check after Task 2 has landed. Restore the file; `git status` shows no change to it.

- [ ] **Step 3: The older window test** (`drape.rs`). `timed_typing_a_particle_distance_while_simulating_turns_simulate_off`: keep the two assertions that Simulate is off, replace the assertion that all points lie at `BIG_HEIGHT_MM` by: the document holds one cloth and its vertex count differs from the count before the typing. Rewrite its doc comment to "turns it off and lays the new mesh on the drape".
  Run: `node scripts/limited-cargo.mjs cargo test -p seamwright-ui -j 2 drape -- --skip timed_`, then the changed test by name with `--test-threads=1`. Expected: 0 failed.

- [ ] **Step 4: The profile of a drag.** Release build with `--features profile`, driven through the control layer as the prof skill says, both views in sight, the window in front. A draped piece of 500 x 500 mm at 20 mm particle distance (about 650 vertices); one simulated drag of a corner over at least 60 frames, and one of an edge. Three runs. Report for each: the median and the longest frame of the drag, and in them the times of `sim.keep_in_step`, `sim.carry`, `sim.carry_mesh`, `linear.solve` and the largest other scopes, with what else ran on the machine. The bar is 16.7 ms. When a median frame passes it, **stop (stops this lane)** and report where the time goes and what would shorten it; do not change the code.

- [ ] **Step 5: Commit** after `node scripts/limited-cargo.mjs cargo clippy -p seamwright-ui --all-targets -j 2 -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items` shows no warning: "Show a skirt on a cone following a hem drag". Trash the settings folders and the profiles.

---

### Task 4: Records and skills

The owner's roadmap item "Skirt on a cone" is delivered by the drape that follows a 2D edit. This task records it and brings the codebase skills up to date. It changes no code.

**Files:**
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `.claude/skills/seamwright-codebase-sim/SKILL.md` and its `references/tests.md`, `.claude/skills/seamwright-codebase-sewing/SKILL.md`, `.claude/skills/seamwright-codebase-pattern/SKILL.md`, `.claude/skills/seamwright-codebase-ui/references/exit-tests.md`; `docs/OPEN_BUGS.md`, `docs/TODO.md` and `docs/POST_WORK_FINDINGS.md` for what Tasks 1 to 3 reported
- Read: `.claude/doc-truthfulness-rules.md`, `src/seamwright-sim/src/rule.rs`, `src/seamwright-sim/src/carry.rs`, the reports of Tasks 1 to 3

- [ ] **Step 1: Tracking files.**
  - `docs/PLAN.md`: remove section "3.6 Skirt on a cone"; the order of work becomes "Milestone 9, then 3.7 onwards".
  - `docs/HISTORY.md`: append "## <the date the command `date` gives> — The drape follows a 2D edit" with what a user sees, the numbers read (hem, seam gaps, frame time, with their conditions), the known limits, and the line "Design: `docs/superpowers/specs/2026-12-31-drape-follows-2d-edit-design.md`." Known limits to state: a sewn side that was lengthened gets its finer edge points only when the piece is meshed again; an outline dragged across a hole or an internal line lays the piece flat until it is undone.
  - The other three files get one entry per open point the reports name, in the file its kind belongs to. None when the reports name none.

- [ ] **Step 2: Skills.** Each statement is checked against the code.
  - sim: the after-edit rule (move, mesh again, when each, flat only for a flip or an outline that cannot be meshed), the module `carry` and its one smooth fill, the wear limits and why a new mesh must be clearly better, the write by `set` on the same object, the scopes; the gotcha "A stored cloth that no longer fits its piece"; `references/tests.md` names `carry/tests.rs`.
  - sewing: "The record and who clears it" (a changed outline clears the pulls and keeps `sewn`; Reset Cloth, a flip and a failed mesh clear both).
  - pattern: the sentence on the particle distance ("the rule drops the drape and keeps the pins"), and any sentence in the line on pieces that says a 2D edit makes a piece flat.
  - ui `references/exit-tests.md`: the skirt test.

  The sim skill has 18,095 characters and the pattern skill 19,678 before this change. Every `SKILL.md` stays under 20,000: move detail to a reference file when needed. Measure with `wc -m`.

- [ ] **Step 3: Check and commit.** Run `pnpm gate:commit`. Expected: every gate passes. Commit: "Record the drape that follows a 2D edit". Report each document changed and each skill's character count.

After Task 4 the calling session reviews group G1 (specification and code reviewer as a pair; the skill changes are part of it) and runs `pnpm gate:push` once on the finished branch.

## Review Focus

- A pattern with a sharp corner keeps its mesh through a drag, so the drape is not smoothed frame by frame (T2, `a_piece_with_a_sharp_corner_keeps_its_mesh_through_a_drag`).
- A curved sewn edge that is split keeps its edge where it was, so its seam does not open (T2, `a_curved_edge_split_keeps_its_edge_on_the_old_edge`).
- A long drag is one undo step that restores the drape exactly and does not grow by an object per frame (T1 step 8; T2, `a_dragged_corner_leaves_every_world_position_alone`).
- An outline that crosses a hole in the middle of a drag loses the drape for the rest of that drag; undo brings it back (T2, `an_outline_pulled_across_a_hole_makes_the_piece_flat`).
- An internal line that ends on the outline, or sticks out of it: its shared vertex follows the outline, and when the two part, the piece is meshed again. Read the code for this; T1 looks at it only if the run shows it.

## Points where this plan fills in the design

- **Limits for a worn mesh** are compared with a fresh mesh, not used alone, for the sharp corner above.
- **"Inside the old mesh"** has a tolerance of a quarter of the particle distance, for the curved edge above.
- **The piece is laid flat** also when its new outline cannot be meshed. The design names only the flip.
- **The hem.** The design's proof says the hem ends lower. It does, by about a fifth of the drag; the reading above says why.
- **The seams.** "Stay closed" is tested at 3 mm for a hem drag of one panel, against 0.5 mm where the sewn sides are equal. The branch that changes the pull of seams will move this number: read it again when the two meet.
- If that branch drops the stored pulls, `clear_seam_pulls` goes with them.
