# The cloth solver on the graphics card: design

## Intent
The owner chose to move the solver's method, Newton steps with conjugate gradients and barrier contact, to the graphics card, so that a garment with many points can be worked out for walking and running animations and played back. The processor solver stays as the fallback and as the reference.

## Goals
- A large garment steps several times faster with the card than without it, in all three modes.
- The drape the card gives matches the processor's within 0.01 mm on a stack of five squares, and cloth does not pass through cloth.
- Every machine still simulates. With no suitable card, or when the card fails during a run, the processor carries on from the last step and the run does not stop.
- The user need not choose. A preference lets them.

## Non-goals
Fine-detail drape (part 3), shapes that move during a run (animation milestone), sewing.

## What the readings say
- The card's 32-bit numbers do not reach Fitting's tolerance alone. With the residual and the whole-piece correction in 64-bit on the processor between inner solves they do, on Vulkan and DX12, with no 64-bit support on the card.
- Whole steps of the built solver, measured on one fast discrete card (Vulkan): the card turns faster than the processor at 2,198 (500 mm square over a cube) and 1,165 points (stack of five) in Normal, 1,937 and 894 in Fitting, and 2,110 and 957 in Animation. Automatic takes the card from 2,500, 2,000 and 2,500 points.
- The solve alone can make a whole step at most 1.65 / 3.6 times faster (Normal / Fitting) at 650 points, 2.8 / 8.9 at 5,900 and 4.4 / 12 at 24,500. Normal needs contact on the card as well to go further.
- The simple preconditioner that suits a card (block Jacobi) loses a very stiff pin in Normal at the tolerance 5e-3. At 1e-4 it holds in 64-bit; refined 32-bit held 4 of 5 heights.

## Approaches
| Way | Trade-off | Outcome |
|---|---|---|
| Solve on the card first, then contact, swept check and assembly, each step checked against the reference | Each stage is useful alone and has the processor's result to compare with. Until the second stage the matrix is sent every Newton iteration (5 ms at 24,543 points). | Chosen |
| Everything on the card at once | No transfers. A fault could sit anywhere, and 32-bit assembly and energy tests are unmeasured. | Not chosen |
| Require 64-bit on the card | Simple numerics. Only Vulkan offers it, so macOS and DX12 would have no card solver. | Not chosen |

## Stage A: the linear solve
- The solver asks one interface for a solve (matrix, right-hand side, tolerance, whole-piece moves); the processor's conjugate gradient and the card's are its two implementations. Newton, contact, line search and clock are shared, not copied.
- Card side: block-sparse rows, block Jacobi with the inverse worked out in 64-bit, 32-bit conjugate gradient, scalars and stop flag on the card, batches of 32 iterations, kernels that return early, default device limits. An inner solve lowers the residual tenfold; the processor then takes the true residual in 64-bit and corrects each piece's net force.
- The iteration cap is the card's own (the processor's 400 is too low for block Jacobi). A solve that diverges or meets its cap is done again by the processor in that iteration.
- A scene with a pin between cloths uses at most 1e-5 on the card: in free fall for 200 Normal steps, a 200 mm square pinned across itself at 100,000 N/m drifts up to 39.6 mm at 1e-4 and at most 2.4 mm at 1e-5 from five heights, where the limit is 10 mm.
- The row structure is kept between solves while the pairs stay the same, since building it is 14 of about 99 ms at 24,543 points.
- The simulation crate opens its own device on the chosen adapter. The engine stays headless, and a long solve does not sit in the window's queue. wgpu is an approved dependency; it becomes a direct one of the simulation crate.

## Stage B: contact, swept check, assembly, energy test
Designed in its own document after stage A is measured in whole runs. It must settle where the 64-bit residual comes from when the matrix is built on the card, and the rounding rules of the reference's main branch that part 1 left out.

## A registry of cloth solvers
ARCHITECTURE.md section 2 rule 1 says every solver registers through the same public registries a mod uses. With one solver there was nothing to choose between; the second one brings the registry. It lives in the simulation crate, because the command crate sits below that crate and cannot name a scene or a solver. A mod adds a solver through the configuration of the shell, as it adds other interface parts.
- An entry holds an id, a label, a test that says whether the solver can run on this machine (with the reason if not), the scene size per mode from which Automatic prefers it, and the function that starts it for a scene.
- What starts is a whole cloth solver behind one interface (step, positions, settled, grab, settings), because stage B moves the whole step to the card and a mod may bring a different method. In stage A both built-in entries start the shared solver with a different linear solve inside.
- The worker holds that interface. The preference's list is drawn from the registry.

## Choosing the solver
- Preference "Cloth solver": Automatic (default), then the registered solvers: Processor, Graphics card.
- Automatic uses the card for a scene of at least the measured size for its mode on a discrete card, else the processor. The choice is made when a run starts and does not change during it, except for the fallback.
- While Simulate is on, the status bar names the solver in use. A fallback is said there once, with the reason.
- The preference's list is a named control, so tests and remote programs set it with simulated clicks.

## Many pins
A pin adds blocks to the matrix and entries to the right-hand side like any other term, so the card needs nothing of its own for pins, and this design holds whichever way pins close and however their two strengths are combined.
- Two 300 mm squares joined by 30 pins that all pull at once do not converge within the 40 Newton iterations of a step on the processor. A faster linear solve does not change that; it is a matter of the pin model.
- The scene of 30 pins is measured, not compared by shape: a step takes 864 to 923 ms with the card and 390 to 395 ms with the processor.

## Risks to tell the owner
- The plan asks for a 4.2 ms Normal step on 637 points. The card does not help at that size: the processor's own step has to get faster, mostly in contact and assembly.
- Weak and built-in graphics, macOS and Linux are unmeasured. CI has no graphics card, so there the card's tests can run only on a software adapter.
- Results differ slightly between cards and from the processor. Bit-equal results hold for the processor solver only.

## Tests
- One captured system for each kind of scene: the card's solution against the processor's, by the true residual.
- The stack of five at 34 mm particle distance with the card, within 0.01 mm of the processor's shape, with no crossing. The cube drape is left out: processor runs that differ only in their solve tolerance end up to 108 mm apart, as the folds land differently.
- A forced card failure during a run: the run goes on with the processor.
- The preference picks the solver; Automatic picks by size.
