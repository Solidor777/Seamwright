# Pins

## Places

`place::resolve(pin, document, cloths, thickness_mm)` turns a `PinView` into a `SimPin`, which holds the point of its own piece's cloth at the anchor (`corners` and `weights` from `locate`; a vertex anchor gives that vertex the weight 1): no target gives `PinGoal::Point(at)`; a primitive gives `Point(to_world(at) + normal * thickness)` (fixed for a run); a piece gives `PinGoal::Cloth` (the triangle and barycentric weights of `at`'s pattern point from `locate`, Ericson 5.1.5 nearest point when outside).

A pin to cloth aims one thickness off its target triangle's plane, on the side where the held point is, then above the floor (`goal_place`). `held_side` keeps the side: it changes only when the held point is more than the thickness from the plane on the other side; at the first step the point's own side is taken, and within 1e-9 m of the plane the front. `goal_place` computes the place in the solver's metres and in `pin_places`' millimetres, so the drawn place is the solved place of a point goal and of the stronger side's excess. The shared part of a cloth pull has no floor raise and is not drawn. `pin_places(document, cloths, positions, sides)` gives each pin's `place` and `spot` for drawing, read from `positions[i]`, the drawn positions of `cloths[i]`; the positions a cloth holds itself are not read. `sides` are the run's kept sides (`Snapshot::pin_sides`, per scene pin in scene order, 1 front and -1 back); without them the side follows from the positions.

## Pins to cloth pull both sides

`ClothPull` pulls the held point with `strength` and the target triangle's corners with `target_strength`, as one shared energy of the step's own positions on the smaller strength (m |h(x) - c(x) - s t n(x)|^2 / 2, with h the held point, c the target point, n the triangle's front normal, t the thickness and s the side; Gauss-Newton matrix), plus a frozen-goal spring for the stronger side's excess. The held triangle may share vertices with its target or be the same triangle. The matrix declares the pairs of every vertex a pin writes when it is built. The contact stiffness of a cloth pair counts the cloth pins' blocks, so a pin does not pull cloth through cloth (`references/cloth-contact.md`).

`SimPin::target_strength_n_m` is read only for `PinGoal::Cloth`; a pin to a point never reads it. A strength of 0 leaves that side unpulled. A step is still one minimisation, so a loose conjugate gradient tolerance and few Newton iterations couple pieces that share no force; tests that compare such scenes use the `CONVERGED` settings in `solver/tests/pull.rs`.

## The iteration rule of a scene with a cloth pin

Such a scene runs up to `PULL_MAX_NEWTON_ITERATIONS` (40) Newton iterations in every mode, and its convergence test reads the longest vertex move of the full Newton direction, before the line search shortens it. With the Normal settings the limit for that move is `PULL_NORMAL_CONVERGED_M_S` (24 mm/s) times the step (0.1 mm per 1/240 s), else `UPDATE_TOLERANCE_M` (1e-5 m). The reason: a few Newton iterations leave the linearised model of a nearly rigid cloth that closes a gap of its own size far from converged. Measured before cloth contact at 2 Newton iterations and a CG tolerance of 1e-2: a centroid drift in free fall and a 12 mm floor penetration.

## Pin gotchas

- **The excess of a cloth pin's stronger side pulls one way, so a pin with unequal strengths is a net force on the cloth**, and the one-step lag of its place is a fault (the open one of unequal strengths): the goal is fixed in the world for the step, so it brakes cloth that moves (two 300 mm squares, 30 pins, no gap, 1000 and 100 N/m: after 1.25 s of free fall the mean height is 9894 mm, against 4730 mm with equal strengths), and 30 pins closing 60 mm on the floor, 100 N/m held and 1000 N/m target, run away through it (they do not with cloth contact switched off). Solving the forces at the end positions of the step does not cure it: the net force of the two sides then accelerates cloth that touches cloth, and the run diverges. The shared part pulls both sides alike and its forces sum to zero. Pin tests choose scenes that settle.
- **A weak or slow scene needs a longer settle bound**: a weak pin's spring rings longer (the test of a 5 N/m pin allows 4800 steps).
- **A clamp is a pin of `CLAMP_N_M` (100,000 N/m) in tests**; at the default 1,000 N/m the cantilever tip sags 14 percent more than beam theory.
- **Many pins of 100,000 N/m between cloths make a run fall behind the clock**: the open bugs hold the readings.
