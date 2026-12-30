# Cloth-on-cloth contact

Cloth against cloth, within a piece and between pieces, on the built-in solver, with the pair search and swept check on the processor or on a graphics card. Method: the cubic barrier and swept check of Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness" (ACM Transactions on Graphics 43, 6), through its open reference solver ppf-contact-solver.

## Module map (`src/seamwright-sim/src/cloth_contact/`)

| File | Holds | Origin |
|---|---|---|
| `mod.rs` | `ClothContact`, `ContactPair`, `ActivePair` (energy and blocks of a pair), the rest-shape and link exclusions, the constants | own |
| `search.rs` | candidate set, pair search (`find_pairs`), swept check (`sweep_fraction`), start scan (`scan_start`), `crossing_count` (tests only) | own |
| `card/` | the pair search and swept check on a graphics card: `CardContact` (`mod.rs`), `kernels.rs`, `contact.wgsl` (below) | own; `contact.wgsl` holds translations of parts of `distance.hpp` and `accd.hpp` |
| `grid.rs` | uniform grid over element boxes (hashing as Teschner et al. 2003) | own |
| `proximity.rs` | which pairs form and their weights, multiplicity and friction flag | translated, `contact.cu` |
| `barrier.rs` | stiffness of a pair, gradient and Hessian along the gap | translated, `barrier.cu` |
| `cubic.rs` | the cubic energy and its derivatives | translated, `cubic.hpp` |
| `accd.rs` | swept time of impact (additive continuous collision detection) | translated, `accd.hpp` |
| `distance.rs` | closest-point coefficients (point to triangle made exact where unclassified, Ericson 5.1.5) | translated, `distance.hpp` |
| `friction.rs` | friction of a cloth pair | translated, `friction.hpp` |

Translated files keep their headers; `docs/PROVENANCE.md` names the commit and `LICENSE-APACHE-2.0.txt` sits beside them.

## Distances

| Name | Value | Source |
|---|---|---|
| T, where the barrier starts to push | the fabric's `thickness_m` (COTTON: 2 mm) | `Fabric` |
| C, the closest distance | T / 2 | `ClothContact::new` |
| floor, processor | `GAP_FLOOR_M` 1e-8 m above C, in the swept check only (the rule below) | `mod.rs` |
| floor, card | `LEAST_FLOOR_M` 3e-6 m, or the search's widening where that is larger (M above about 3.1 m), in the card's swept check only: a 32-bit distance does not resolve the processor's floor | `card/mod.rs` |
| rounding slack of the 64-bit swept check | `SWEEP_ROUNDING_M` 1e-14 m | `search.rs` |
| barrier width | T - C | |
| look-ahead, gap reduction, iteration limit of the swept check | 1.25, 0.01, 4096 | the reference's defaults |
| candidate skin | `CANDIDATE_SKIN_M` 5 mm | `search.rs` |

Excluded pairs: elements that share a vertex; elements of one piece closer than T in the flat pattern (so the two sides of a slot narrower than T do not collide); linked vertices (by the start scan, or by the ties of a seam: `linked_pairs` in `solver/ties.rs`).

## Order of work in a step

1. Predict, then cap the move from the start positions to the predicted positions by the swept check.
2. In each Newton iteration: find the element contacts with the solids; find the cloth pairs at the iteration's positions; assemble everything else, then per pair its stiffness, its friction and its blocks.
3. Solve. Run the swept check on the move; a share of 0 ends the iterations (a debug log line).
4. The line search starts from that share. When the check cut the predicted move (item 1), the share taken reduces the part of the step left (`Solver::step`, "step-size reduction" in the module doc of `solver`); when it did not, nothing is left.
5. Finish: velocity and clock use the covered part of the time step. A step that converges covers all of it.

A step with no move at all has no speed, so it counts as calm and a jammed run can read as settled; the scene tests assert `held_iterations` stays 0.

## The two geometries

`Solver` asks a `ContactGeometry` (`solver/contact_geometry.rs`) its two questions: `pairs` (those of `find_pairs`, same order and weights) and `safe_share` (may be smaller than `sweep_fraction`, exactly 1.0 when nothing limits). `ProcessorContact` is the default; `Solver::with_parts` takes another. One geometry serves one `ClothContact` for its whole life. The start scan stays on the processor.

**Lists and the rule loop.** A pair search reads a `NearLists` (ascending lists: vertex to triangles, edges and smaller vertices; edge to later edges). The processor's comes from its candidate set, the card's from `near_lists`, which sorts the card's unordered two-word pairs (kind in the top two bits of the first) and drops the excluded ones. `ClothContact::pairs_from` is the one loop that turns lists into pairs (box overlap, then `proximity`), so equal lists after the box test give bit-equal pairs.

**Card search** (scope `card.near`, no list kept between calls). Positions go as 32-bit numbers relative to the middle of the cloth's bounding box. The card builds uniform grids over triangles, edges and vertices and lists each pair of the four kinds that shares no vertex and lies within reach + `WIDENING` x M, M being the largest absolute coordinate in that frame. `WIDENING` is 16 x 2^-24: rounding moves a point by at most sqrt(3) x 2^-24 x M, so a distance of two elements by about 3.5 x 2^-24 x M, and 16 is more than four times that.

**Card swept check** (`card.sweep`). Vertex-triangle and edge-edge only, in 32 bits, each pair centred and rescaled; an edge pair also takes the distances of its ends. The move is sent as a move, and M takes in the looked-ahead positions. A result that is not a number or is negative counts as no move.

**Pairs near the closest distance.** The card decides a vertex-triangle or edge-edge pair that starts more than twice the floor above the closest distance, and stops it one floor above it. A pair that starts nearer is listed for the processor, which checks it in 64-bit by the processor's own rule (below). The list is the search's pair buffer, grown and the check run again when it does not fit. `ClothContact::listed_toi` checks the listed pairs, and the share is the smaller of the two results. A 32-bit distance does not tell which side of C such a pair is on.

**Where the 64-bit swept check stops a pair** (`ClothContact::sweep_offset`, for `sweep_fraction` and `listed_toi`): no nearer than 0.01 micrometre above the closest distance, or, starting less than 1e-14 m above that level or below it, no more than 1e-14 m nearer than it starts, and never at C in one move. A pair at C or closer allows no move. The slack is there because a pair that stops at a level from above can end within rounding of it, where a swept check without slack allows no move, also one that parts the pair.

**Exclusion table** (`card.exclusions`). The card's swept check cannot apply the pair rules, so the processor builds a table from `excluded` at the first swept check: per vertex the triangles, and per edge the later edges, that may never touch it and share no vertex with it (pairs close in the flat pattern and linked pairs). The kernel looks a pair up by bisection. The search does not read it.

**Where the processor answers instead:** a mesh with no triangle; positions that are not finite in the search (`safe_share` gives 0.0 for those); and card trouble (`card-solver.md`); after a failure of the run `CardContact` drops its buffers and exclusion table and builds neither again. A card run whose card answers builds no candidate set.

## Iteration rule per mode

No rule of its own: Normal keeps 4 Newton iterations and CG tolerance 5e-3, Fitting and Animation run up to 40 at 1e-6 and stop when converged, a cloth pin raises the limit to 40 (`references/solver.md`). A step counts as converged only when the full Newton direction is short enough, not the move made.

## Stiffness

`barrier::compute_stiffness`: the quadratic form, along the pair's weighted gap direction, of the elastic blocks (cloth pins and seam ties at the start-of-step positions, membrane, hinges; not inertia, point pins, the grab or solid contact), plus vertex mass over the gap squared on the diagonal. The second term's unit does not match the first, as in the reference. Zero when the pair is at C or closer. The Hessian acts along the gap only (positive semi-definite). A cloth pin that waits counts with its whole strength along its gap, not with the secant of the solve: at the start positions its rest length is `Reel::from_m`, where `Reel::matrix` gives k (read 1,000 N/m where the secant is 169).

## Friction

`PairFriction`: a quadratic in the tangential slip since the step's start, with stiffness mu times the pair's push over max(slip, 1e-5 m); mu is the fabric's `friction` (0.41). The push is multiplicity times stiffness times the barrier's gradient, held for the iteration with the stiffness. A pair has no friction where a mesh element of a vertex's own connects it to the other side (`ContactPair::friction`). Solids and the floor keep the smoothed `Friction` of `contact`.

## Start scan

`scan_start` runs when a `Solver` is built. It links the vertices of every vertex-triangle and edge-edge pair at C or closer and of every edge crossing a triangle. The same build links the vertices round each seam tie's two places (`linked_pairs`). Elements with linked vertices take no part in contact for the life of that solver (no push, no swept check). A new run builds a new solver, so cloth that has come apart joins contact then. A crossed start can stay crossed, lock or jump; no message is shown.

## Search and candidates (processor)

The search and the swept check share a candidate set (a neighbour list after Verlet 1967): pairs not excluded whose boxes, grown by the skin, overlap. It serves while every box stays inside its grown box after one common shift, so cloth moving as a whole keeps it. A result does not depend on which set is at hand. Loops over it run in tasks of `ELEMENTS_PER_TASK` (2048) elements, the build in tasks of `BUILD_ELEMENTS_PER_TASK` (128). Pairs come out in a fixed order: each vertex in turn, then each edge against later edges.

The pair search forms point-face, point-edge, point-point and edge-edge pairs; the swept check tests vertex-triangle and edge-edge only, which on a triangle mesh bound the other two.

## Testing

Test-only counters on `Solver`: `most_pairs` (last step), `held_iterations` (no safe move), `cut_iterations`, `marked_pairs` (the vertex pairs linked when the solver was built: start scan and seam ties), `crossing_count`. Scenes without seams use `assert_clean_step` (it asserts no linked pair), and scenes use `level_piece` and `scene_solver` (`references/tests.md`). The crossing test is private to the crate, so window tests cannot use it.

## Gotchas

- **Smoothed Coulomb friction between cloths does not work with a pin that pulls hard.** Its Hessian reaches far above the membrane's stiffness and the pinned pair drifts; the pair friction above is bounded by the minimum slip.
- **An unfinished linear solve leaves a net force on a piece**, which shows as drift when cloth lies on cloth; the deflation removes it.
- **Cut moves lose time, not only speed.** Without the carried time a pinned pair pressed together falls too slowly or rises. With it, after 200 steps with one pin of 100,000 N/m the pinned pair's mass centre was 1.1 mm (Fitting) and 6.1 mm (Normal) from a free pair's (dev-profile test build, before the rest-speed threshold was raised to 4e-6 J/kg).
- **The covered share of a cut step is an estimate.** A pin that closes gradually cuts few moves: with 30 pins of 100,000 N/m between two 300 mm squares the pinned pair's mass centre is within 0.001 mm of a free pair's after 60 and 240 Normal steps (release build).
- **A piece pressed into another by pins of 100,000 N/m comes to rest with its pins open**: a pin stops shortening at a pull of twice the weight that can hang from it, so the widest pin rests 9.9 mm open (a 100 mm square pinned at every vertex to the floor below a clamped 300 mm square, Fitting, release build).
- **A pair within the floor slides slowly.** Its starting gap above the offset is about 1e-14 m, and the share is one for the whole cloth: at C + 5 nm a 0.1 mm sideways slide is allowed 3e-7 of the move (measured on two stacked squares).
- **The slack is used up by repeated presses.** A pair within the floor comes about 1e-14 m nearer at each cut move towards it, so about a million such moves of one pair with no parting would take it to C (computed, not run).
- **A start exactly at the scan threshold marks pairs**: two sheets exactly C apart link all their near elements.
- **The candidate set can be large after a very large move** of many vertices in one call, and its memory grows with the move; not measured.
- **Scenes of layered cloth are slow in the dev profile** (the two cube-corner tests, the stack and the two-layer test each ran over 60 s on a shared machine, before the search and the swept check shared a candidate set); keep scene sizes small.
