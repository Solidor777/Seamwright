# Cloth solvers, the choice between them and the graphics card's solve

## Seams

- **Registry** (`cloth_solver`). `ClothSolverDef` holds an id, a label, a machine `test` (`MachineTest`: `Suited`, `Usable`, `Unusable(Message)`), `prefer_from` (cloth vertices per `SimMode`, `None` for never) and `start`. `ClothSolverRegistry::builtin` holds `sim.processor` (first; every pick can fall back on it) and `sim.graphics_card`; `register` appends and refuses a repeated id. A mod's entry comes in through the shell's `ShellConfig::with_cloth_solver`.
- **Machine tests** run at most once per entry: `test` and `pick` run one, or wait for one, when they need it. The card's test reads the offered adapters, so the adapters are offered before the first test.
- **`pick(choice, mode, vertices)`.** A chosen solver is taken unless its test says `Unusable`, which gives the processor's solver and the reason. Automatic, and a chosen id no entry has, take the `Suited` solver with the largest `prefer_from` the scene reaches, else the processor's, and test only solvers the scene reaches. It does not look at pins.
- **The card's entry.** The card's adapter is the first discrete one in the order offered, else the first other hardware one, never a CPU adapter or a GL one. The test opens no device: discrete is `Suited`, no such adapter is `Unusable` (`sim.no_graphics_card`), any other is `Usable` (runs only when chosen). Automatic takes it from 2,500 vertices in Normal, 2,000 in Fitting and 2,500 in Animation.
- **Linear solve** (`solver/linear_solve.rs`). `SolveRequest` and `LinearSolver` (`solve`, `fallback`). Both built-in entries run the shared `Solver`; the card's passes a `CardCg` to `Solver::with_linear`.
- **`linear/card`.** `mod.rs`: `GraphicsCard`, one per registry, so the runs share one device, opened at the first call that needs it on an adapter from `ClothSolverRegistry::offer_adapters`. The crate creates no `wgpu::Instance` outside tests: the window offers the adapters of its own instance, because overlapping openings or releases of instances and devices on two threads fault in some drivers. The first offer is kept. `device.rs` and `kernels.wgsl`: `CardDevice` and the 32-bit block Jacobi conjugate gradient, in submissions of up to 32 iterations, on wgpu's default limits with no features. `rows.rs`: block sparse rows. `refine.rs`: `CardCg`, which takes the residual and each piece's net force in 64-bit and asks the card for a correction that lowers the residual about tenfold, until the tolerance is met.
- **What is sent when.** A residual that already meets the tolerance ends the solve with no work on the card. Otherwise the rows are built, unless the kept ones fit (same `BlockPattern`, same pair-block positions), and the matrix values are sent; the residual of each inner solve goes with that solve.
- **Worker.** `Worker::start` takes the `PickedSolver`. `Snapshot::fallback` is the pick's reason, else the solver's `ClothSolver::fallback`, and `Snapshot::solver` is the processor's id when there is one. `SimControl::take_fallback` gives the reason once per run.

## Two kinds of card trouble

- **One solve does not finish:** the inner solve breaks (curvature not above 0), the residual stops falling, the answer is not finite, the iteration or inner-solve limit is reached, or the matrix passes a device limit (`CardError::TooLarge`). The processor redoes that solve from zero, and the next solve asks the card again. Nothing is reported.
- **The card fails:** no device can be opened, or the device reports an error or is lost. That `CardCg` keeps the reason, gives every later solve to the processor and reports it (`fallback`), and the shared device is dropped so that a later run opens a new one.
- The device is shared by runs, and another thread's poll can run a mapping callback, so `CardDevice::read` waits for the answer with `recv`.

## Limits and tolerance

- One solve has at most 7,040 card iterations over at most 16 inner solves: twice the most a solve that met its tolerance needed (3,512 and 8, on scenes without pins up to 24,543 vertices).
- The card stops at the request's tolerance, and at 1e-5 at most where a pin joins two cloths (`card_tolerance`), which its block Jacobi needs to hold a stiff pin. `SolverSettings` are not edited for it: the processor's solver, also when it redoes a card solve, holds the pin at the mode's own tolerance, and the step does not know which solver answers.

## Tests

- A card test takes the process's one adapter and device (`shared_device` in `linear/card/tests.rs`: one instance, a hardware adapter, else the software adapter). A test that needs a device of its own uses `with_own_device`. One lock keeps two device openings or releases from overlapping. With neither adapter it fails with `no GPU adapter; on Linux install the Mesa software Vulkan driver`. No card test returns early or is ignored. A pass on a software adapter shows the kernels are right, not that a card works.
- `solver/tests/card.rs` also forces a lost device (`GraphicsCard::lose_device`). The drape comparison is the stack of five at 34 mm particle distance, within 0.01 mm of the processor's with no solve redone by the processor; at most other particle distances from 30 to 50 mm a card that stops its solves at 0.5 stays inside that limit, so a change of the scene needs that check again. The scene is a stack because a draped cube lands its folds differently between processor runs that differ only in solve tolerance.
- The window test `choosing_the_graphics_card_in_preferences_simulates_with_it` (ui crate) offers the adapters itself (a shell without a window has none), then takes the card when the card's test allows it, else checks the fallback.

## Measured speed

Whole step (`solver.step`), milliseconds, on one fast discrete card (Vulkan). Release build with the `profile` feature, execution-speed throttling off, machine shared with other work. Each value is the median of three runs of the average of steps 41 to 60, after 40 Normal steps solved on the processor. The square is 500 mm, over the cube; the stack is five 200 mm squares. No pins. The Animation rows are of 40 Newton iterations and a CG tolerance of 1e-6 at 1/480 s, not of the mode's limits.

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

No measurement code is in the tree. Write a temporary ignored test in `solver/tests/` that wraps the solver's `LinearSolver`: solve 40 Normal steps with `ProcessorCg`, then set the mode and switch to the solver under test. Open the card's device before the measured steps (a few steps of a small clamped square). Build release with the `profile` feature, record a frame per step, run one process per run with processor and card in turn, and turn execution-speed throttling off for the process (prof skill). The scopes are `card.solve`, `card.rows`, `card.send`, `card.inner` and `card.check`.
