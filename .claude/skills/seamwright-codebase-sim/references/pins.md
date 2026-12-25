# Pins

## Places

`place::resolve(pin, document, cloths, thickness_mm)` turns a `PinView` into a `SimPin`, which holds the point of its own piece's cloth at the anchor (`corners` and `weights` from `locate`; a vertex anchor gives that vertex the weight 1), the strength, the split as a fraction (`split_percent` / 100), the stored pull `pull_n` and the goal: no target gives `PinGoal::Point(at)`; a primitive gives `Point(to_world(at) + normal * thickness)` (fixed for a run); a piece gives `PinGoal::Cloth` (the triangle and barycentric weights of `at`'s pattern point from `locate`, Ericson 5.1.5 nearest point when outside).

A pin to cloth aims one thickness off its target triangle's plane, on the side where the held point is. `held_side` keeps the side: it changes only when the held point is more than the thickness from the plane on the other side; at the first step the point's own side is taken, and within 1e-9 m of the plane the front. The solver takes a point goal's place from `goal_place` (raised above the floor) once, when it is built. It evaluates a cloth aim at each Newton iterate with no floor raise, so a drawn cloth place differs from the aim where the aim is within the thickness of the floor. `pin_places(document, cloths, positions, sides)` gives each pin's `place` and `spot` for drawing, read from `positions[i]`, the drawn positions of `cloths[i]`; the positions a cloth holds itself are not read. `sides` are the run's kept sides (`Snapshot::pin_sides`, per scene pin in scene order, 1 front and -1 back); without them the side follows from the positions.

## A pin is a spring with a rest length

`energy::pin`: E = k (|g| - L)^2 / 2, with g the gap: the held point less its place (`PinSpring`), or less the target point and the thickness along the target's normal (`ClothPull`, at the positions being solved). Both sides of a cloth pin feel this one spring of the one strength k, and its forces sum to zero over the two. L = 0 is the plain spring. The held triangle may share vertices with its target or be the same triangle. The matrix declares the pairs of every vertex a pin writes when it is built, and the contact stiffness of a cloth pair counts the cloth pins' blocks, guide included (`references/cloth-contact.md`).

`solver::closing` sets L:

- When the solver is built, L = max(0, |g| - pull / k), and |g| when k is 0. The stored pull therefore gives a rebuilt solver the force the last run ended with, and resting cloth stays put.
- Before each step, L = max(0, min(L, |g|) - 250 mm/s times the time the step is to cover).
- A `ClothPull` that starts with L above 0 and a level (horizontal) part of g of at least 1 mm gets a `Guide` along that level direction d: it holds (1 - split) a + split b (a the held point, b the target point) at its first value along d, with stiffness k while L is above 0, fading to 0 over 0.25 s after. The guide is an outside force: its forces do not sum to zero.
- At the end of a step the pin's pull is k (|g| - L), not below 0 (`Solver::pin_pulls_n`, `Snapshot::pin_pulls_n`). The run's pending edit (`control`) writes it to the pin's `pull`, in the undo step of the cloth, for each pin whose stored value differs. `sim.reset` sets it to 0 N on the pins holding or pinned to a reset piece.
- `is_settled` is false while any pin has L above 0 or a guide.

A file of an older `sim` section opens each pin with its one `strength`, no second strength, split 50 and pull 0 (`cloth::migrate_section` and the schema defaults).

Limits of the guide, from how it is built: it resists cloth that moves along d while it holds, also when the whole cloth moves that way; the split applies to the level part of the gap only, so a sloping gap meets it in part and a vertical gap gets no guide.

## The iteration rule of a scene with a cloth pin

Such a scene runs up to `PULL_MAX_NEWTON_ITERATIONS` (40) Newton iterations in every mode, and its convergence test, like every scene's, reads the longest vertex move of the full Newton direction. With the Normal settings the limit for that move is `PULL_NORMAL_CONVERGED_M_S` (24 mm/s) times the step (0.1 mm per 1/240 s), else `UPDATE_TOLERANCE_M` (1e-5 m). The reason: a few Newton iterations leave the linearised model of a nearly rigid cloth that closes a gap of its own size far from converged. Measured before cloth contact at 2 Newton iterations and a CG tolerance of 1e-2: a centroid drift in free fall and a 12 mm floor penetration.

## Pin gotchas

- **A weak or slow scene needs a longer settle bound**: a weak pin's spring rings longer (the test of a 5 N/m pin allows 4800 steps).
- **A clamp is a pin of `CLAMP_N_M` (100,000 N/m) in tests**; at the default 1,000 N/m the cantilever tip sags 14 percent more than beam theory.
