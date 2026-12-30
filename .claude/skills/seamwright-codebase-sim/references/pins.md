# Pins

## Places

`place::resolve(pin, document, cloths, thickness_mm)` turns a `PinView` into a `SimPin`, which holds the point of its own piece's cloth at the anchor (`corners` and `weights` from `locate`; a vertex anchor gives that vertex the weight 1), the strength, the split as a fraction (`split_percent` / 100), the stored pull `pull_n` and the goal: no target gives `PinGoal::Point(at)`; a primitive gives `Point(to_world(at) + normal * thickness)` (fixed for a run); a piece gives `PinGoal::Cloth` (the triangle and barycentric weights of `at`'s pattern point from `locate`, Ericson 5.1.5 nearest point when outside).

A pin to cloth aims one thickness off its target triangle's plane, on the side where the held point is. `held_side` keeps the side: it changes only when the held point is more than the thickness from the plane on the other side; at the first step the point's own side is taken, and within 1e-9 m of the plane the front. The solver takes a point goal's place from `goal_place` (raised above the floor) once, when it is built. It evaluates a cloth aim at each Newton iterate with no floor raise, so a drawn cloth place differs from the aim where the aim is within the thickness of the floor. `pin_places(document, cloths, positions, sides)` gives each pin's `place` and `spot` for drawing, read from `positions[i]`, the drawn positions of `cloths[i]`; the positions a cloth holds itself are not read. `sides` are the run's kept sides (`Snapshot::pin_sides`, per scene pin in scene order, 1 front and -1 back); without them the side follows from the positions.

## A pin is a spring with a rest length

`energy::pin`: E = k (|g| - L)^2 / 2, with g the gap: the held point less its place (`PinSpring`), or less the target point and the thickness along the target's normal (`ClothPull`, at the positions being solved). Both sides of a cloth pin feel this one spring of the one strength k, and its forces sum to zero over the two; an uneven split adds to them (below). L = 0 is the plain spring, with no limit on its pull. The held triangle may share vertices with its target or be the same triangle. The matrix declares the pairs of every vertex a pin writes when it is built, and the contact stiffness of a cloth pair counts the cloth pins' blocks (`references/cloth-contact.md`).

`solver::closing` sets L:

- When the solver is built, L = max(0, |g| - pull / k), and |g| when k is 0. The stored pull therefore gives a rebuilt solver the force the last run ended with, and resting cloth stays put.
- Before each step, `SolverPin::close` sets how far L may shorten: from min(L, |g|) (`Reel::from_m`) to 250 mm/s times the time the step is to cover below it, not below 0 (`Reel::rest_m`).
- **The shortening waits for the cloth, inside the step.** L stops where the pull reaches `Reel::limit_n`, twice the weight of the heavier piece the pin is on (`WAITING_PULL_IN_WEIGHTS`, `limit_pulls`). A pin whose spots cannot come nearer keeps that pull, however long. L is never lengthened, so cloth drawn away from the goal meets the whole strength and the pull then passes the limit; a load above the limit therefore holds an open pin where it is. With l = |g| the pull is k(l - rest) up to the limit F, F while l < from + F/k, and k(l - from) beyond: it never falls as l grows, so the step is one minimisation.
- **While L waits the matrix along the gap is the secant F/(l - rest), not the second derivative, which is 0.** With 0, a pin of 100,000 N/m lost whole steps: the pull rises from 0 to F over F/k (1 micrometre on a 200 mm square), the Newton move passed that rise by 8 to 16 mm, all 12 halvings of the line search still passed it, and the step made no move and zeroed the fall speed. The step of a waiting spring alone ends at the shortest rest length, so it lands on the rise.
- At the end of a step the pin's pull is k (|g| - L), not below 0 (`Solver::pin_pulls_n`, `Snapshot::pin_pulls_n`). The run's pending edit (`control`) writes it to the pin's `pull`, in the undo step of the cloth, for each pin whose stored value differs. `sim.reset` sets it to 0 N on the pins holding or pinned to a reset piece.
- `is_settled` is false while any pin with L above 0 closes. A pin whose last step stopped at the limit (`SolverPin::waits`) does not count, so a run whose cloth is stuck goes to sleep with the pin open.

A file of an older `sim` section opens each pin with its one `strength`, no second strength, split 50 and pull 0 (`cloth::migrate_section` and the schema defaults).

## The split

A split s (0 to 1, the held side's share) shares the pull of a `ClothPull` in whatever direction the gap points. With F the spring's force and c a smooth step of |g|, 0 up to 2 mm (`UNEVEN_FREE_M`) and 1 from 4 mm (`UNEVEN_FULL_M`), the held side feels (1 + (2s - 1)c)F and the target (1 - (2s - 1)c)F: 2sF and 2(1 - s)F while the pin closes, equal forces at the target. `ClothPull::uneven` gives the part above the spring; it is empty at s = 0.5, and a pin to a point or a primitive has none. It follows F only up to `uneven_limit_n`: the mean over the pin's two pieces of the piece's weight over the number of pins on it. What is above is shared equally, so the pins between two pieces push the pair with at most its weight.

- **Both limits are needed.** Over a 200 mm cube at 1,000 N/m (two 300 mm squares, 5 and 30 pins, splits 25 and 100), the limit on the shortening alone pushed the pair off the cube in three of the four scenes, at up to 21.5 m/s, and the limit on the uneven part alone let a stuck pin pull up to 3.8 N, against 0.25 N with both.

- **Worked out once per step, before the rest length shortens** (`Solver::uneven_forces`, called in `step` before `SolverPin::close`), from where the last step left the spots, and held for the step as a constant force with a linear energy. It is the derivative of no energy, and nothing of it is kept for the next step. Taken after L shortens, a trial ran away in its first step.
- **It adds nothing to the matrix**, also not to the elastic blocks the contact stiffness reads. Counted there, a pair on the floor pinned by 30 pins of 100,000 N/m at split 0 ran away (44.6 m/s); left out, it comes to rest.
- **It does not sum to zero over the two sides**, so an uneven pin moves the pair's centre of mass while it closes.
- **At split 0 nothing pulls the held piece**, so a hung piece can drop away from its target; at 1 nothing pulls the target.

## The iteration rule of a scene with a cloth pin

Such a scene runs up to `PULL_MAX_NEWTON_ITERATIONS` (40) Newton iterations in every mode, and its convergence test, like every scene's, reads the longest vertex move of the full Newton direction. With the Normal settings the limit for that move is `PULL_NORMAL_CONVERGED_M_S` (24 mm/s) times the step (0.1 mm per 1/240 s), else `UPDATE_TOLERANCE_M` (1e-5 m). The reason: a few Newton iterations leave the linearised model of a nearly rigid cloth that closes a gap of its own size far from converged. Measured before cloth contact at 2 Newton iterations and a CG tolerance of 1e-2: a centroid drift in free fall and a 12 mm floor penetration.

## Pin gotchas

- **Pinned cloth over an edge can stay open.** Over the cube at the default strength 1 to 3 of 30 pins rest about 4 mm from their aim, a corner pin up to 11 mm, with the pull at its limit or up to half above it (`docs/OPEN_BUGS.md`).
- **A pull above its limit is not a fault by itself.** Two level pins on one hung spot carry its weight like a rope loaded in the middle, so each pulls with several times that weight. To test the waiting pull, clamp the cloth (`a_pin_on_cloth_that_cannot_follow_waits_with_a_level_pull`).
- **A pinned pair over a cube or a sphere amplifies rounding.** Its end state differs between 999, 1,000 and 1,001 N/m; compare laws over several such runs, not one. A corner pin there ends within 3 mm of its aim or about 11 mm from it, with either matrix of a waiting pin (the secant or 0).
- **A weak or slow scene needs a longer settle bound**: a weak pin's spring rings longer (the test of a 5 N/m pin allows 4800 steps).
- **A clamp is a pin of `CLAMP_N_M` (100,000 N/m) in tests**; at the default 1,000 N/m the cantilever tip sags 14 percent more than beam theory.
