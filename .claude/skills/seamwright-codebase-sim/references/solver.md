# The step, the linear solve and tasks

## Mode settings

`SolverSettings` is a time step, a Newton iteration limit, a CG tolerance and a CG iteration limit. The doc comment of `SolverSettings::FITTING` holds measurements of its iterations and of its tolerance with a stiff pin, and that of `SolverSettings::ANIMATION` of drapes and a slide. There is no iteration limit of its own for cloth contact: Fitting's and Animation's 40 and Normal's 4 apply with or without pairs, and a cloth pin raises the limit to 40. A step stops early when the longest vertex move of the full Newton direction is below the converged size (`references/pins.md` for a scene with a cloth pin, else 1e-5 m), and at once when the swept check allows no move. The move made is never the test: the line search and the swept check shorten every vertex's move together, so a short move can leave a large unbalanced force, which makes cloth slide the wrong distance.

## Linear solve

`Solver::step` asks its `LinearSolver` (`solver/linear_solve.rs`) for each Newton solve, passing a `SolveRequest` (matrix, right-hand side, each piece's vertex range, tolerance, iteration limit, whether a pin joins two cloths). `ProcessorCg`, the default, is the conjugate gradient below; `CardCg` is the graphics card's (`card-solver.md`). The pairs and the safe share come through the other interface, `ContactGeometry` (`cloth-contact.md`).

`linear`: a block-sparse 3 by 3 matrix over a `BlockPattern`, with a list of pair blocks for blocks outside the pattern (contact). `pcg(matrix, rhs, dx, bodies, tolerance, max)` is conjugate gradients with a block symmetric Gauss-Seidel preconditioner, deflated by one constant translation per axis and body (Nicolaides 1987; Saad et al. 2000), where a body is one piece's vertex range. The net residual force on each body is zero up to rounding, so a loose tolerance leaves no push on a piece as a whole. `linear/tests.rs` pins blocks added below the diagonal against a dense matrix, the row lists and the sweeps against lists built on each call.

The preconditioner is block symmetric Gauss-Seidel, not block Jacobi: measured 6 percent faster in Fitting and 3 percent in Normal (before deflation). Its sweeps, the matrix product and the line-search energies stay on one thread. Each was built in tasks, measured and taken out: the product row by row (slower at 798 vertices, no gain at 6,780), the sweeps over a multicolour ordering with the rows of a colour in tasks (about twice as slow at 6,780 vertices), the membrane and hinge energies (no gain at either size). A loop goes into tasks only when a profile shows a gain (numbers: the record of `docs/superpowers/specs/2026-12-14-threading-design.md`).

## Loops in tasks

The membrane terms of the assembly are computed in tasks into the buffer `MembraneTerms` (`MEMBRANES_PER_TASK`, 256 triangles) and added by the calling thread in triangle order. The candidate set of cloth contact is built and read in tasks (`references/cloth-contact.md`). The rest of a step runs on the simulation thread. A loop splits only while half of it holds the task size, so a scene whose pieces hold under 512 triangles together assembles on the calling thread.

## Scope timers

The groups `sim` and `mesh` are declared in the `prof` module. The worker wraps a step in `physics`; meshing a piece is `mesh.piece`; building a solver records `contact.start_scan`. A step is `solver.step`, holding:

- `predict`: `contact.detect` (solids), `contact.sweep`;
- `newton`: `contact.search` (element contacts with solids), `contact.pairs` (cloth pairs), `assemble` (`assemble.inertia_contact`, `.elements`, `.pins`, `.grab`, `.membrane` with `membrane.compute` and `membrane.add`, `.bending`, `.pairs`), `linear.solve` (`linear.setup`, `.multiply`, `.precondition`, `.deflate`), `contact.sweep`, `line_search` (`energy`), `update`;
- `finish_step`.

`contact.candidates` appears inside the search or sweep that rebuilds the candidate set. With the card's geometry, `contact.pairs` holds `card.near` (boxes, sending, the search and reading back) and `card.order` (the lists), then the rule loop outside both; `contact.sweep` holds `card.sweep` and, at its first call, `card.exclusions`. Code inside a task opens no scope. New solver work gets a `seamwright_prof::scope!` of its own; `solver/tests/profile.rs` checks the tree. Taking and reading a profile: prof skill.
