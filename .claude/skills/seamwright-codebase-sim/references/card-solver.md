# Cloth solvers, the choice between them and the graphics card's work

## Seams

- **Registry** (`cloth_solver`). `ClothSolverDef` holds an id, a label, a machine `test` (`MachineTest`: `Suited`, `Usable`, `Unusable(Message)`), `prefer_from` (cloth vertices per `SimMode`, `None` for never) and `start`. `ClothSolverRegistry::builtin` holds `sim.processor` (first; every pick can fall back on it) and `sim.graphics_card`; `register` appends and refuses a repeated id. A mod's entry comes in through the shell's `ShellConfig::with_cloth_solver`.
- **Machine tests** run at most once per entry: `test` and `pick` run one, or wait for one, when they need it. The card's test reads the offered adapters, so the adapters are offered before the first test.
- **`pick(choice, mode, vertices)`.** A chosen solver is taken unless its test says `Unusable`, which gives the processor's solver and the reason. Automatic, and a chosen id no entry has, take the `Suited` solver with the largest `prefer_from` the scene reaches, else the processor's, and test only solvers the scene reaches. It does not look at pins.
- **The card's entry.** The card's adapter is the first discrete one in the order offered, else the first other hardware one, never a CPU adapter or a GL one. The test opens no device: discrete is `Suited`, no such adapter is `Unusable` (`sim.no_graphics_card`), any other is `Usable` (runs only when chosen). Automatic takes it from 2,500 vertices in Normal, 2,000 in Fitting and 2,500 in Animation.
- **Linear solve** (`solver/linear_solve.rs`). `SolveRequest` and `LinearSolver` (`solve`, `fallback`). Both built-in entries run the shared `Solver`; the card's passes a `CardCg` and a `CardContact` (the contact geometry, `cloth-contact.md`) of one `CardRun` to `Solver::with_parts`.
- **`linear/card`.** `mod.rs`: `GraphicsCard`, one per registry, so the runs share one device, opened at the first call that needs it on an adapter from `ClothSolverRegistry::offer_adapters`. The crate creates no `wgpu::Instance` outside tests: the window offers the adapters of its own instance, because overlapping openings or releases of instances and devices on two threads fault in some drivers. The first offer is kept. `CardRun`: the card as one run uses it, holding the run's first failure. `device.rs` and `kernels.wgsl`: `CardDevice`, which also keeps the contact kernels once compiled, and the 32-bit block Jacobi conjugate gradient, in submissions of up to 32 iterations, on wgpu's default limits with no features. `rows.rs`: block sparse rows. `refine.rs`: `CardCg`, which takes the residual and each piece's net force in 64-bit and asks the card for a correction until the tolerance is met. An inner solve aims at a tenth of the residual, except the first one of a request at a tolerance of `ONE_SOLVE_TOLERANCE` (5e-3, Normal's) or looser with no cloth pin, which aims at the tolerance itself.
- **`cloth_contact/card`.** `mod.rs` (`CardContact`, the frame of the 32-bit positions, the exclusion table, the ordering of the card's list), `kernels.rs` (`ContactKernels`, `CardBuffers`) and `contact.wgsl`.
- **What is sent when.** A residual that already meets the tolerance ends the solve with no work on the card. Otherwise the rows are built, unless the kept ones fit (same `BlockPattern`, same pair-block positions), and the matrix values are sent; the residual of each inner solve goes with that solve.
- **Worker.** `Worker::start` takes the `PickedSolver`. `Snapshot::fallback` is the pick's reason, else the solver's `ClothSolver::fallback`, and `Snapshot::solver` is the processor's id when there is one. `SimControl::take_fallback` gives the reason once per run.

## Card trouble

- **One failure per run.** `CardRun` keeps the first failure of the linear solve or of the contact work. After it neither asks the card again, no second device is opened in that run, and both `CardCg::fallback` and the snapshot give that one reason.
- **The card fails** (`CardError::Failed`): no device can be opened, or the device reports an error or is lost. The shared device is dropped so that a later run opens a new one. The processor answers the call that met the failure and every later one.
- **One solve does not finish:** the inner solve breaks (curvature not above 0), the residual stops falling, the answer is not finite, the iteration or inner-solve limit is reached, or the matrix passes a device limit (`CardError::TooLarge`). The processor redoes that solve from zero, and the next solve asks the card again. Nothing is reported.
- **Contact work passes a device limit** (`TooLarge`): the processor answers that call, the card is asked again at the next, and nothing is reported.
- The device is shared by runs, and another thread's poll can run a mapping callback, so `CardDevice::read` waits for the answer with `recv`.

## The contact buffers

- Seven storage buffers and one uniform buffer, under wgpu's default limit of eight storage buffers in a stage: `points` (positions, then moves), `elements` (triangle and edge vertices, then the exclusion table once sent), `boxes`, `buckets` (with the prefix sum levels), `entries`, `result` (pair count and time of impact) and `pairs`.
- Each grid has eight entries per element at most (the cell side is just above the largest box side) and the next power of two of four buckets per element. The pair list starts at `PAIRS_PER_VERTEX` (32) pairs per vertex; a search that counts more grows it to the next power of two of the count and runs again, so no pair is dropped.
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

Whole step (`solver.step`), milliseconds, on one fast discrete card (Vulkan). Release build with the `profile` feature, execution-speed throttling off, machine shared with other work. Each value is the median of three runs of the average of steps 41 to 60, after 40 Normal steps solved on the processor. The square is 500 mm, over the cube; the stack is five 200 mm squares. No pins.

| Mode | Scene | Vertices | Processor | Card |
|---|---|---|---|---|
| Normal | square | 2,521 | 91.0 | 87.9 |
| Normal | square | 5,897 | 250.8 | 201.4 |
| Normal | stack | 2,575 | 382.4 | 258.3 |
| Normal | stack | 5,920 | 1109.5 | 617.5 |
| Fitting | square | 2,521 | 1922.4 | 1480.6 |
| Fitting | square | 5,897 | 6175.5 | 3614.0 |
| Fitting | stack | 2,575 | 1163.9 | 382.1 |
| Fitting | stack | 5,920 | 4184.7 | 879.0 |
| Animation | square | 2,521 | 1079.8 | 1006.0 |
| Animation | square | 5,897 | 4684.3 | 2056.3 |
| Animation | stack | 2,575 | 738.6 | 299.6 |
| Animation | stack | 5,920 | 2934.8 | 698.6 |

In Normal on the square, the step outside `card.solve` is about half of the card's step at both sizes.

## Repeating the measurement

No measurement code is in the tree. Write a temporary ignored test in `solver/tests/` that builds the solver with `Solver::with_parts` and wraps both its `LinearSolver` and its `ContactGeometry`: run 40 Normal steps on `ProcessorCg` and `ProcessorContact`, then set the mode and switch to the parts under test. To measure the contact work alone, run both arrangements with `CardCg` after the switch, one with `CardContact` and one with `ProcessorContact`. Open the card's device before the measured steps (a few steps of a small clamped square). Build release with the `profile` feature, record a frame per step, run one process per run with processor and card in turn, and turn execution-speed throttling off for the process (prof skill). The scopes are `card.solve`, `card.rows`, `card.send`, `card.inner` and `card.check` for the solve, and `card.near`, `card.order`, `card.exclusions` and `card.sweep` for the contact work (`solver.md`); `card.order` calls equal to `card.near` calls show that no search fell back to the processor.
