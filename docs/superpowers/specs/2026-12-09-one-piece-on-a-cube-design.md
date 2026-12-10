# One piece on a cube: design

Part 3.4 of Milestone 3, First drape.

## Intent

This is the first part where cloth moves. The owner wants to put a flat pattern piece in the 3D view, turn on simulation, and watch it fall onto a primitive, drape over it and settle. Everything later in the milestone (sewing, the skirt on a cone, imported bodies) builds on the meshing, the solver and the Simulate switch made here, so the foundations are the accuracy reference the architecture document asks for, not a demo.

The exit test is the plan's: a square piece drapes over a cube and settles.

## What the owner decided

- The piece mesh is built with the `spade` crate (constrained Delaunay triangulation with Delaunay refinement; MIT or Apache-2.0; version line 2). The owner consented to the dependency.
- Saved pins are in this part: the user places pins on cloth and removes them; they are saved with the project and undoable.
- The owner approved this playback:
  - Every pattern piece shows in the 3D view as flat cloth. A piece first appears standing upright in the front-facing plane, in its 2D layout, until moved.
  - With Simulate off, the 3D Transform tool moves and rotates pieces as it does primitives. A piece's 3D position and rotation can be typed beside its 2D position.
  - Simulate on: the cloth moves at once, falls under gravity and collides with the cone, cube, capsule and sphere. The simulation runs beside the interface, which stays responsive.
  - While Simulate is on, the 3D Transform tool becomes the grab tool and pulls the cloth.
  - Saved pins hold their cloth points still.
  - A 2D edit turns Simulate off. A preference, off by default, turns it back on after the edit.
  - The 2D transform frame keeps moving, scaling and rotating pieces while Simulate is on.
  - Each Simulate run is one undo step; one undo after a drape returns the cloth to its shape before the run.
  - The draped shape is saved with the project.
  - Reset puts pieces back at their placed positions as flat cloth, and is undoable.
  - Fixed for this part: one built-in cotton-like fabric, a particle distance of about 20 mm, and no floor (cloth that slides off keeps falling). Fabric values, per-piece particle distance and ground collision belong to Milestone 8.
- The owner delegated approval of this design and of the plan to the main session.

## Goals

1. **Piece meshing.** Each closed piece gets a triangle mesh in its 2D pattern coordinates: the outline, internal lines and holes are kept as mesh edges (constrained), and the interior is filled by Delaunay refinement so no edge is much longer than the particle distance (20 mm) and no angle is below a stated minimum. The mesh is deterministic (same piece, same mesh). The project stores each piece's mesh (2D vertices and triangles) with its draped positions, so reopening never depends on rebuilding the same mesh. On open, a stored mesh whose 2D vertices no longer lie on the piece's current flat shape (a hand-edited file, for example) is dropped with a load warning and the piece starts flat.
2. **Pieces in 3D.** Each piece has a saved 3D placement (a position in millimetres and a rotation as three angles in radians, the same convention as primitives). The placement maps the piece's absolute 2D pattern coordinates to the world: a 2D point (x, y) goes to `position + rotation_matrix(rotation) · (x, y, 0)`. A piece's cloth is drawn in the 3D view, both faces visible. Pieces are picked in the 3D view like primitives.
3. **Default placement.** Rotation zero and position (0, 0, d), with d a fixed distance toward +Z chosen by the builder and stated, so the piece stands upright in the front-facing plane in its 2D layout, facing the Front camera, clear of a primitive at the origin. A piece created by any command gets this placement, and a piece read from an older file without placement values reads it too. From then on the placement is the piece's own: the compensation rule in goal 8 keeps it fixed in 3D.
4. **Moving pieces in 3D (Simulate off).** The 3D Transform tool's move and rotate handles move selected pieces, one drag one undo step, as for primitives. Scale does not apply to a piece in 3D (a piece's size is its 2D pattern). A piece's draped cloth moves rigidly with it.
5. **Typed 3D placement.** The property panel shows a piece's 3D position and 3D rotation beside its typed 2D position, in the display units, with arithmetic in fields.
6. **The CPU reference solver** in `seamwright-sim`, headless, SI units at its boundary:
   - implicit (backward Euler) time integration with Newton steps and a preconditioned conjugate-gradient linear solve (architecture, Simulation);
   - membrane stretch and shear energy from the deformation gradient of each triangle against its flat rest shape, with separate warp, weft and shear stiffness values (all three set from the one built-in fabric in this part);
   - hinge-based bending;
   - gravity (9.81 m/s² along −Y), mass from the fabric's area density;
   - damping so cloth comes to rest;
   - pins: a pinned cloth point is held at a target position (saved pins and the grab drag both use this);
   - collision with the four primitive kinds through a signed distance to each exact solid, with a collision thickness, and a friction coefficient so a drape can come to rest on a face. Each primitive kind gets an exact signed distance (with gradient) in `seamwright-geom` beside its ray hit.
7. **The Simulate switch.** A registered on/off command with a toolbar button in the 3D view's grid and a menu entry. State is per open document, not saved; a document opens with Simulate off.
   - On: the simulation starts from the current cloth shape of every piece and runs on a worker thread; the 3D view shows the latest positions each frame.
   - Off: the run ends and the cloth shape at that moment is written to the document as one undo step (no step when the run changed nothing).
   - While on, primitives can still be edited (typed fields, undo); the solver uses their current shapes.
8. **2D edits and the switch.**
   - A document edit that changes a piece's flat shape (outline, internal line or hole geometry, a 2D scale, adding or deleting a piece) is a 2D edit: it ends the run (recording it as above) before the edit applies, and the edited piece's mesh is rebuilt flat at its placement. Keeping the draped shape across a rebuild belongs to part 3.6.
   - A rigid 2D move or rotate of a whole piece (every point of the piece moved by one rotation and translation, by the transform frame, a transform command or a nudge) changes only its 2D layout. Its 3D placement is adjusted in the same undo step so the piece does not move in 3D: for a 2D motion p' = Rz(θ)·p + d, the new rotation is R' = R·Rz(−θ) and the new position t' = t − R'·(d, 0). Simulate stays on. A flip mirrors the cloth and is a 2D edit. A move that covers only some of a piece's points is a 2D edit.
   - **How edits meet a run.** Any document edit while Simulate is on (a command, a typed field, a paste, a delete) first records the run so far as its undo step, then applies. After it applies, each piece's flat shape in its own frame is compared with the shape the run used: if any changed, Simulate turns off (the edit was a 2D edit); otherwise a new run starts from the current cloth and Simulate stays on. No command needs to declare what kind of edit it is.
   - **Undo and redo during a run.** Undo while Simulate is on records the run so far, then undoes that step, and turns Simulate off: the cloth returns to where the run began, and Redo brings the drape back. Redo is disabled while Simulate is on.
   - The preference "Resume simulation after a 2D edit" (off by default) turns Simulate back on after a 2D edit ended a run.
9. **The grab tool.** While Simulate is on, the 3D Transform tool becomes the grab tool: pressing on cloth holds the cloth point under the pointer and drags it in the plane facing the camera through that point; release lets go. The drag is part of the run, not its own undo step.
10. **Saved pins.** A pin tool in the 3D view's grid. Clicking on cloth adds a pin at the mesh vertex nearest the hit point (of the hit triangle), holding it at that vertex's current 3D position; clicking an existing pin removes it. Pins are document objects (undoable, saved), drawn as markers, selectable and removed by Delete. A pin stores its piece, its anchor (the vertex's 2D pattern position) and its held 3D position in world millimetres. The solver holds the pinned vertex exactly at the held position. When a mesh is rebuilt, a pin binds to the vertex nearest its anchor. A run never changes a pin's held position. Moving a piece with Simulate off moves its pins' held positions rigidly with it; Reset sets each pin's held position to its anchor's flat placed position. Pins can be added and removed while Simulate is on (each is an edit, so it follows "How edits meet a run").
11. **Reset.** A command that puts the selected pieces (every piece when none is selected) back to flat cloth at their placements, one undo step. With Simulate on, it applies to the running simulation and the run continues.
12. **Solver checks** (architecture, Testing rules): energy gradients and Hessians against finite differences for every energy; the standard scenes hanging sheet, cantilever bend and drape over a sphere, each with a stated pass criterion; and the exit scene.
13. **Exit.** A square piece of about 500 mm placed above a 200 mm cube drapes over it and settles: its kinetic energy falls below a stated threshold within a stated simulated time, no cloth vertex is inside the cube by more than a stated tolerance, and the part over the top face lies on it. Checked headless and through the window.

## Non-goals

- Sewing, seams, multiple-piece interaction and cloth self-collision (parts 3.5 and later, Milestone 8).
- Keeping the draped shape when a 2D edit rebuilds a mesh (part 3.6).
- Fabric values, a fabric panel, per-piece particle distance, ground collision, anisotropic values different per direction (Milestone 8).
- The GPU solver (Milestone 9).
- Arrangement points (part 3.8).
- Moving a saved pin with the gizmo. A pin is placed and removed.
- Recording or playback of the simulation (Milestone 4).

## Anti-goals

- A draped shape used as a rest shape (architecture invariant: the flat pattern is the rest state).
- A frozen interface while the solver runs.
- An undo history filled with one step per frame of simulation.
- A solver whose result depends on frame rate: the simulation advances in fixed time steps, whatever the drawing rate.
- Saved draped positions landing on the wrong vertices after reopening.
- Cloth that explodes or passes through a primitive at the default settings.

## Constraints

- Every architecture invariant holds: registries for every built-in (the simulate mod registers its kinds, commands and tools as a mod would); only `seamwright-ui` and `seamwright` touch egui; engine crates run headless; every document edit is a command; stable ids; millimetres and radians in the document, SI in the solver with conversion at its boundary, every physical value with its unit.
- Crate directions: `seamwright-sim` may depend on geom, doc and cmd; `seamwright-ui` on sim. `spade` is added to the crate that does the meshing; no other new dependency. Threads use the standard library.
- Every new command has a run, undo and compare test where it edits the document, and an exit case row.
- Format change: pieces gain placement values, the document gains pins and draped positions. Files from earlier builds open (missing values read as defaults).
- Cross-platform; no test skipped on CI; the solver's tests run without a window or a GPU.
- Algorithms cite their sources (the cloth-simulation skill holds the method table and references; `docs/research/simulation/cloth-reference-candidates.md` holds further references).

## Approaches considered

### Meshing
1. **`spade` constrained Delaunay plus refinement (owner chose).** Proven, robust predicates, deterministic, ready for per-piece particle distance and local refinement later.
2. **Own constrained Delaunay and refinement in `seamwright-geom`.** No dependency, but more work and the usual failures on near-touching edges and sharp corners.

### Where the simulation runs
1. **A worker thread owning the solver (chosen by the main session).** The interface sends inputs (grab target, pins, primitive shapes, stop) and reads the latest published positions. The interface never waits on a step.
2. **Steps on the interface frame.** Simpler, but a slow step freezes the window, and the step count would follow the frame rate.

### Where the draped shape lives during a run
1. **Outside the document until the run ends, then one command writes it (chosen).** One undo step per run, no per-frame document churn, saving mid-run handled explicitly (below).
2. **Written to the document every frame as a merged gesture.** Undo would still be one step, but every frame copies the whole cloth through the command system and marks the document modified constantly.

### Bending model
1. **Quadratic bending (Bergou et al. 2006, chosen).** Valid when the rest shape is flat, which the invariant guarantees; its Hessian is constant, which suits Newton steps and makes the finite-difference checks exact.
2. **Discrete-shell hinge angle (Grinspun et al. 2003).** Handles curved rest shapes, which Seamwright never has for cloth; non-constant Hessian needs projection to stay positive.

## Calls made by the main session (the owner may revisit)

- The simulation is per open document; switching documents leaves each one's run state alone (a document not shown keeps its state but the builder may pause its stepping).
- Saving while Simulate is on records the run so far as an undo step first (clearing redo like any edit), then saves; the run continues as a new run.
- **Pace.** The worker runs at real-time pace: simulated time advances with wall time at fixed steps, and when steps fall behind it drops the backlog (slow motion) instead of racing to catch up. It stops stepping when the cloth has settled (kinetic energy below the settle threshold) and no input has changed, and resumes on any input. Performance aim: a 625-vertex piece keeps real time in a release build; larger pieces may run in slow motion until the GPU solver.
- **Tests.** The solver exposes deterministic stepping for headless tests; the worker is a thin driver over it. The window exit test turns Simulate on, waits (bounded) until the run reports settled, and turns it off.
- **Grab.** The grab holds the nearest vertex of the hit triangle with a stiff spring to the pointer target, so a fast drag cannot tear the cloth.
- Friction with one fixed coefficient is included so the exit scene can settle; per-material friction is later.
- The grab drag plane faces the camera through the grabbed point.
- Simulate, Reset and the pin tool sit in the 3D view's tool grid and in a menu; Reset and Simulate have no default shortcut unless a free chord fits the keymap.

## Left to the builder

- Data layout of placement, pins and draped positions in the document and native file, as long as the requirements above hold.
- Fabric numbers (area density, stiffness values, damping), collision thickness, friction coefficient, time step, Newton and conjugate-gradient limits, each stated with its unit and source.
- The pass criteria of the three standard scenes and the exit thresholds, each stated in the test.
- Picking of cloth (ray against the drawn triangles).
- How the worker thread and the interface exchange data.

## Addendum: speed, simulation modes and particle distance per piece

The owner approved this addendum after the first tasks landed.

### Speed
- Normal mode keeps real time on a 625-vertex piece in a release build (about 4.2 ms per step at 1/240 s). The way there: fewer Newton solves per step, an earlier stop for the conjugate-gradient refinement, and a stronger preconditioner than block Jacobi. Each change is measured against the 4.2 ms target and the drape tests.
- If the CPU solver cannot reach that target, the owner decides whether the GPU solver is built early. The work stops and reports with measurements; it does not reach for a larger redesign on its own.
- Measured outcome and the owner's ruling: no CPU setting reached 4.2 ms per step while passing the drape tests (the fastest passing settings took about 45 ms; one Newton solve with a loose stop took about 5.5 ms and failed them). This part ships on the CPU solver in slow motion. Normal mode uses two Newton solves per step with a conjugate-gradient stop of 1e-2 (about 16 ms per step, about three times faster than Fitting); its checks are that a drape settles and no vertex sinks more than 0.5 mm into a solid. The drape-shape checks run in Fitting mode. Real time moves to the GPU solver, which is the next piece of work after this part.

### Simulate modes
- The 3D view has one Simulate tool. A click turns simulation on or off. Pressing and holding opens a small pop-up listing three modes:
  - Normal, the default and fastest.
  - Fitting: more accurate stretch, with more solver passes per step, so slower.
  - Animation: the most stable, with smaller time steps, so slowest.
- The button's icon shows the chosen mode. The mode is a preference that is remembered across sessions and is not saved in the project file.
- There is no CPU or GPU choice until a GPU solver exists. That choice joins the same pop-up when it does.

### Particle distance per piece
- Every piece has a particle distance in millimetres in the property panel, under a Simulation heading, saved with the piece. Default 20 mm, range 5 to 50 mm. A stored piece without the value reads the default.
- Changing it is a 2D edit to that piece's cloth: the stored cloth is dropped and the piece re-meshes, and pins keep their anchors.
- The rest of the mesh controls (quad mesh, local subdivision, quality presets) stay in the later simulation milestone.

### Approaches
- Modes as separate buttons, one per mode, were rejected: the hold-to-pick pop-up keeps the grid small and matches the reference program's layout as the owner showed it.
- A visible GPU option that does nothing was rejected: it would be a control with no effect.
