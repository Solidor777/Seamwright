# Cloth solvers, the choice between them and the graphics card's work

## Seams

- **Registry** (`cloth_solver`). `ClothSolverDef` holds an id, a label, a machine `test` (`MachineTest`: `Suited`, `Usable`, `Unusable(Message)`), `prefer_from` (cloth vertices per `SimMode`, `None` for never) and `start`. `ClothSolverRegistry::builtin` holds `sim.processor` (first; every pick can fall back on it) and `sim.graphics_card`; `register` appends and refuses a repeated id. A mod's entry comes in through the shell's `ShellConfig::with_cloth_solver`.
- **Machine tests** run at most once per entry: `test` and `pick` run one, or wait for one, when they need it. The card's test reads the offered adapters, so the adapters are offered before the first test.
- **`pick(choice, mode, vertices)`.** A chosen solver is taken unless its test says `Unusable`, which gives the processor's solver and the reason. Automatic, and a chosen id no entry has, take the `Suited` solver with the largest `prefer_from` the scene reaches, else the processor's, and test only solvers the scene reaches. It does not look at pins.
- **The card's entry.** The card's adapter is the first discrete one in the order offered, else the first other hardware one, never a CPU adapter or a GL one. The test opens no device: discrete is `Suited`, no such adapter is `Unusable` (`sim.no_graphics_card`), any other is `Usable` (runs only when chosen). Automatic takes it from 2,000 vertices in every mode.
- **Linear solve** (`solver/linear_solve.rs`). `SolveRequest` and `LinearSolver` (`solve`, `fallback`). Both built-in entries run the shared `Solver`; the card's passes a `CardCg` and a `CardContact` (the contact geometry, `cloth-contact.md`) of one `CardRun` to `Solver::with_parts`.
- **`linear/card`.** `mod.rs`: `GraphicsCard`, one per registry, so the runs share one device, opened at the first call that needs it on an adapter from `ClothSolverRegistry::offer_adapters`. The crate creates no `wgpu::Instance` outside tests: the window offers the adapters of its own instance, because overlapping openings or releases of instances and devices on two threads fault in some drivers. The first offer is kept. `CardRun`: the card as one run uses it, holding the run's first failure. `device.rs` and `kernels.wgsl`: `CardDevice`, which also keeps the contact kernels once compiled, and the 32-bit block Jacobi conjugate gradient, in submissions of up to 32 iterations, on wgpu's default limits with no features. `rows.rs`: block sparse rows. `refine.rs`: `CardCg`, which takes the residual and each piece's net force in 64-bit and asks the card for a correction until the tolerance is met. An inner solve aims at a tenth of the residual, except the first one of a request at a tolerance of `ONE_SOLVE_TOLERANCE` (5e-3, Normal's) or looser with no cloth pin, which aims at the tolerance itself.
- **`cloth_contact/card`.** `mod.rs` (`CardContact`, the frame of the 32-bit positions, the exclusion table, the ordering of the card's list), `kernels.rs` (`ContactKernels`, `CardBuffers`) and `contact.wgsl`.
- **What is sent when.** A residual that already meets the tolerance ends the solve with no work on the card. Otherwise the rows are built, unless the kept ones fit (same `BlockPattern`, same pair-block positions), and the matrix values are sent; the residual of each inner solve goes with that solve.
- **Worker.** `Worker::start` takes the `PickedSolver`. `Snapshot::fallback` is the pick's reason, else the solver's `ClothSolver::fallback`, and `Snapshot::solver` is the processor's id when there is one. `SimControl::take_fallback` gives the reason once per run.

## Card trouble

- **One failure per run.** `CardRun` keeps the first failure of the linear solve or of the contact work. After it neither asks the card again, no second device is opened in that run, and both `CardCg::fallback` and the snapshot give that one reason.
- **The card fails** (`CardError::Failed`): no device can be opened, or the device reports an error or is lost. The shared device is dropped so that a later run opens a new one. The processor answers the call that met the failure and every later one. `CardCg` and `CardContact` each drop their buffers, which hold the device, at their first call after the failure, and prepare nothing for the card from then on.
- **One solve does not finish:** the inner solve breaks (curvature not above 0), the residual stops falling, the answer is not finite, the iteration or inner-solve limit is reached, or the matrix passes a device limit (`CardError::TooLarge`). The processor redoes that solve from zero, and the next solve asks the card again. Nothing is reported.
- **Contact work passes a device limit** (`TooLarge`): the processor answers that call, the card is asked again at the next, and nothing is reported.
- The device is shared by runs, and another thread's poll can run a mapping callback, so `CardDevice::read` waits for the answer with `recv`.

## The contact buffers

- Seven storage buffers and one uniform buffer, under wgpu's default limit of eight storage buffers in a stage: `points` (positions, then moves), `elements` (triangle and edge vertices, then the exclusion table once sent), `boxes`, `buckets` (with the prefix sum levels), `entries`, `result` (pair count and time of impact) and `pairs`.
- Each grid has eight entries per element at most (the cell side is just above the largest box side) and the next power of two of four buckets per element. The pair list starts at `PAIRS_PER_VERTEX` (32) pairs per vertex; a search, or a swept check listing pairs for the processor, that counts more grows it to the next power of two of the count and runs again, so no pair is dropped.
- A storage buffer past the device's binding or buffer size, or a grid dispatch past its workgroup count, is `TooLarge`. The entries take 64 bytes per element, so among the contact buffers they reach wgpu's default 128 MiB binding first, near 350,000 vertices on a triangle mesh (computed, not run). The pair list is 256 bytes per vertex at its starting size.

## Limits and tolerance

- One solve has at most 7,040 card iterations over at most 16 inner solves: twice the most a solve that met its tolerance needed (3,512 and 8, on scenes without pins up to 24,543 vertices).
- The card stops at the request's tolerance, and at 1e-5 at most where a pin joins two cloths (`card_tolerance`), which its block Jacobi needs to hold a stiff pin. `SolverSettings` are not edited for it: the processor's solver, also when it redoes a card solve, holds the pin at the mode's own tolerance, and the step does not know which solver answers.

## Tests

- A card test takes the process's one adapter and device (`shared_device` in `linear/card/tests.rs`: one instance, a hardware adapter, else the software adapter). A test that needs a device of its own uses `with_own_device`. One lock keeps two device openings or releases from overlapping. With neither adapter it fails with `no GPU adapter; on Linux install the Mesa software Vulkan driver`. No card test returns early or is ignored. A pass on a software adapter shows the kernels are right, not that a card works.
- `solver/tests/card.rs` also forces a lost device (`GraphicsCard::lose_device`). The drape comparison runs the card's solve and contact work on the stack of five at 34 mm particle distance, within 0.01 mm of the processor's with no solve redone by the processor. That limit does not tell a sloppy solve from a close one: a card that stops its solves at 0.5 ends 0.0003 mm away (`DRAPE_TOLERANCE_MM`). The scene is a stack because a draped cube lands its folds differently between processor runs that differ only in solve tolerance.
- The contact work's own tests are `cloth_contact/card/tests.rs` and `solver/tests/card_contact.rs` (`tests.md`).
- The window test `choosing_the_graphics_card_in_preferences_simulates_with_it` (ui crate) offers the adapters itself (a shell without a window has none), then takes the card when the card's test allows it, else checks the fallback.

## Measured speed

Whole step (`solver.step`), milliseconds, processor / card, on one fast discrete card (Vulkan), with the card doing the linear solve and the contact work. Release build with the `profile` feature, machine shared with other work. Each value is the median of three runs of the average of steps 41 to 60 (Normal) or 41 to 45 (Fitting and Animation), after 40 Normal steps solved on the processor. The square is 500 mm, over the cube; the stack is five 200 mm squares. No pins. Rows up to 2,128 vertices ran on all 24 logical processors of the machine; rows from 2,521 up on 16 of them, where the processor's step read about 7 percent longer on the one scene compared (square, Normal, 1,576 vertices). The table stops at 5,920 vertices; the larger readings are below it.

| Scene | Vertices | Normal | Fitting | Animation |
|---|---|---|---|---|
| square | 650 | 17.7 / 27.3 | 158.2 / 336.2 | 58.3 / 124.9 |
| square | 1,576 | 45.6 / 47.2 | 676.7 / 724.9 | 386.9 / 368.6 |
| square | 2,128 | 73.2 / 61.6 | 1299.8 / 1008.1 | 533.1 / 500.7 |
| square | 2,521 | 91.9 / 69.9 | 1942.8 / 1415.3 | 1257.7 / 944.1 |
| square | 5,897 | 305.9 / 134.2 | 5977.9 / 2576.8 | 3071.1 / 1218.8 |
| stack | 715 | 46.5 / 43.0 | 101.0 / 102.1 | 67.3 / 71.9 |
| stack | 1,405 | 153.7 / 93.3 | 427.8 / 214.7 | 244.1 / 148.5 |
| stack | 2,575 | 420.4 / 186.9 | 1594.3 / 397.3 | 843.0 / 229.4 |
| stack | 5,920 | 1151.2 / 439.3 | 4884.2 / 774.4 | 2873.8 / 542.5 |

The size Automatic takes the card from, 2,000 vertices in every mode, is the largest crossing of the two scenes rounded up to a multiple of 500: the square crosses at 1,653 (Normal), about 1,780 (Fitting) and about 1,790 (Animation), the stack at 722 and 773 in Fitting and Animation and at or below 715 in Normal. The square's Fitting and Animation crossings come from readings of steps 41 to 60 at 1,576 and 2,128 vertices, not from the table's rows. Animation's crossing is soft: either side of 2,000 the two solvers are within about 10 percent. In the table's steps the square has no cloth pairs in Animation, and none or four in Fitting. In Normal on the square, the step outside `card.solve` is about two fifths of the card's step at 2,521 and 5,897 vertices.

Larger cloth, Normal, steps 41 to 60, one run each, processor against card from separate runs: the square of 12,074 vertices 1,041 against 295 ms a step, the stack of 9,915 vertices 2,682 against 1,189 ms. The square of 24,543 vertices takes 617 ms a step on the card (processor not run), its longest single card call 16 ms.

A sewn scene, Normal: two 300 mm squares over the cube, sewn at their facing edges (35 ties), 2,816 vertices at 8.9 mm particle distance, stepped from the start to rest, one run each in one release test process without the `profile` feature, machine token held, card then processor, each step timed with a wall clock. Read with a seam that counts the heavier of its two pieces, half the far pull these two squares have when everything joined counts.

| | Card | Processor |
|---|---|---|
| median step, ms | 44.2 | 45.5 |
| widest tie first under 2 mm, s of the run | 0.067 | 0.067 |
| widest tie after that, mm | 0.11 | 0.11 |
| widest tie at rest, mm | 0.007 | 0.006 |
| rest, s of the run | 4.12 | 4.38 |
| crossings | 0 | 0 |
| most cloth pairs in one search | 2 | 2 |

The card redid no solve on the processor and had no failure. The scene has at most 2 cloth pairs in a search, so the reading says little about the card's contact work under load.

## Repeating the measurement

No measurement code is in the tree. Write a temporary ignored test in `solver/tests/` that builds the solver with `Solver::with_parts` and wraps both its `LinearSolver` and its `ContactGeometry`: run 40 Normal steps on `ProcessorCg` and `ProcessorContact`, then set the mode and switch to the parts under test. To measure the contact work alone, run both arrangements with `CardCg` after the switch, one with `CardContact` and one with `ProcessorContact`. Open the card's device before the measured steps (a few steps of a small clamped square). Build release with the `profile` feature, record a frame per step, run one process per run with processor and card in turn, and turn execution-speed throttling off for the process (prof skill). The scopes are `card.solve`, `card.rows`, `card.send`, `card.inner` and `card.check` for the solve, and `card.near`, `card.order`, `card.exclusions` and `card.sweep` for the contact work (`solver.md`); `card.order` calls equal to `card.near` calls show that no search fell back to the processor.
