# Pins

## Places

`place::resolve(pin, document, cloths, thickness_mm)` turns a `PinView` into a `SimPin`, which holds the point of its own piece's cloth at the anchor (`corners` and `weights` from `locate`; a vertex anchor gives that vertex the weight 1), the strength, the split as a fraction (`split_percent` / 100) and the goal: no target gives `PinGoal::Point(at)`; a primitive gives `Point(to_world(at) + normal * thickness)` (fixed for a run); a piece gives `PinGoal::Cloth` (the triangle and barycentric weights of `at`'s pattern point from `locate`, Ericson 5.1.5 nearest point when outside).

A pin to cloth aims one thickness off its target triangle's plane, on the side where the held point is. `held_side` keeps the side: it changes only when the held point is more than the thickness from the plane on the other side; at the first step the point's own side is taken, and within 1e-9 m of the plane the front. The solver takes a point goal's place from `goal_place` (raised above the floor) once, when it is built. It evaluates a cloth aim at each Newton iterate with no floor raise, so a drawn cloth place differs from the aim where the aim is within the thickness of the floor. `pin_places(document, cloths, positions, sides)` gives each pin's `place` and `spot` for drawing, read from `positions[i]`, the drawn positions of `cloths[i]`; the positions a cloth holds itself are not read. `sides` are the run's kept sides (`Snapshot::pin_sides`, per scene pin in scene order, 1 front and -1 back); without them the side follows from the positions.

## The pull of a pin comes from the distance alone

`energy::pin`: the gap g is the held point less its place (`PinSpring`), or less the target point and the thickness along the target's normal (`ClothPull`, at the positions being solved), and l = |g|. Both sides of a cloth pin feel one spring of the one strength k, and its forces sum to zero over the two; an uneven split adds to them (below). The held triangle may share vertices with its target or be the same triangle. The matrix declares the pairs of every vertex a pin writes when it is built, and the contact stiffness of a cloth pair counts the cloth pins' blocks (`references/cloth-contact.md`).

`PullLaw` holds the law, which the ties of seams share. With F the far pull (newtons) and D = `NEAR_M` (5 mm):

| Gap l | Pull P(l), damping left out |
|---|---|
| 0 | none |
| up to D | k l |
| D to 2 D | min(k l, a cap that runs on a straight line from max(F, k D) at D to F at 2 D) |
| 2 D and more | min(k l, F) |

- The cap is F + max(0, k D - F) clamp((2 D - l) / D, 0, 1). A weak pin (k D <= F) is a plain spring until it reaches F and pulls F from there, so the strength keeps its meaning: the pull is never above k l.
- `PullLaw::plain` has F infinite: a plain spring with no cap and no damping until `begin_step`.
- **The matrix is the secant stiffness**, identity times k while k l is below the cap, else identity times P(l) / l, not the second derivative. The pull of a strong pin falls between D and 2 D, so the second derivative is negative there. The secant never rises with l, so the quadratic it gives lies above the energy and a step stays a descent (iteratively reweighted least squares; Abolmasoumi, Netto and Mili 2021, cited on `PullLaw`).
- **F** is `FAR_PULL_IN_WEIGHTS` (2) times the weight that can hang from the pin (`solver::pin_limits::limit_pulls`): every piece joined to its own by seams or by pins to cloth, directly or through others, less the lighter of its own two when it joins two different pieces. For a lone pair that is the heavier piece. So pins on a small piece of a large garment pull far harder than that piece weighs. `solver::ties::group_labels` works out which pieces are joined, for pins and ties; the weights are read when the solver is built. Weight that rests on a piece by contact is not counted.
- **Nothing is kept from step to step** and nothing of a pull is stored: a solver built from the document's cloth pulls as the one before it did.

### The damping

A pin, to cloth or to a point, also has c (N s/m) on the speed at which l changes (Baraff and Witkin 1998). `PullLaw::begin_step`, called by `Solver::step` for every pin, works it out from l0, the length at the start of the step, over the time h the step covers:

c = max(P(l0) / v, 2 sqrt(s m)), with v = `CLOSING_M_S` (1 m/s), s = P(l0) / l0 (k while the spring is below its cap) and m the held piece's weight over gravity and over the number of pins on it (`PullLaw::mass_kg`).

- The first term balances the pull at v, so the pin's own pull closes a far gap at v at most, at any strength and for any number of pins; gravity or another force that helps the pin can take it faster (1.32 m/s in the simulation test of a far pin, a 300 mm gap straight down); the second is critical damping of the secant and calms the last millimetres.
- It adds c (l - l0)^2 / (2 h) to the energy, c (l - l0) / h along g to the pull and c / h along g to the matrix, which stays positive semi-definite because c is fixed during the step and never negative.
- It is no part of P, so the split does not share it. A tie never begins a step and has none.
- **It reads the gap's speed only.** A motion of both sides together (a fall, an uneven split, a push of contact) is not damped.
- **The last 10 mm can close in one step**: in the step in which a strong pin's gap falls below 2 D the damping is still that of F while the pull has risen. Read in trials: up to 2.6 m/s at 1/240 s and 4.9 m/s at 1/480 s.
- Read in trials (test profile, 20 mm cloth, one run each): one pin closes 60 mm in 0.14 to 0.18 s from 100 to 100,000 N/m; two 300 mm squares with 30 pins across 60 mm, falling, span 23 to 27 mm in height (the pieces crumple, which is accepted).

**Rest.** `is_settled` reads the calm window alone (0.25 s of steps), so a run whose pin is held open goes to sleep with it open.

A file of an older `sim` section opens each pin with its one `strength`, no second strength, no stored pull and split 50 (`cloth::migrate_section` and the schema defaults).

## The split

A split s (0 to 1, the held side's share) shares the pull of a `ClothPull` in whatever direction the gap points. With F the spring's pull P(l) and c a smooth step of l, 0 up to 2 mm (`UNEVEN_FREE_M`) and 1 from 4 mm (`UNEVEN_FULL_M`), the held side feels (1 + (2s - 1)c)F and the target (1 - (2s - 1)c)F: 2sF and 2(1 - s)F from 4 mm away, equal forces at the target, and both only for the part of F up to the limit below. `ClothPull::uneven` gives the part above the spring; it is empty at s = 0.5, and a pin to a point or a primitive has none. It follows F only up to `uneven_limit_n`: the mean over the pin's two pieces of the piece's weight over the number of pins on it. What is above is shared equally, so the pins between two pieces push the pair with at most its weight.

- **The split is followed loosely where F is far above the limit U.** What is above U is shared equally. For n pins between two equal pieces of weight W that are joined to nothing else, at their far pull F = 2W and U = W/n, so the held side feels (1 + (2s - 1)/(2n))F. Pieces joined to the pair raise F and not U, so the split is followed more loosely still.
- **The far pull, the damping and the split's limit are each needed** (`pin_limits`): without the first a strong pin's pull grows with its distance, without the second several pins that close at once throw a pair up off a solid, without the third the pins of a pair caught on a solid push it with many times its weight.
- **Worked out once per step** (`Solver::uneven_forces`, after `choose_sides` and before the first Newton iterate), from where the last step left the spots, and held for the step as a constant force with a linear energy. It is the derivative of no energy, and nothing of it is kept for the next step.
- **It adds nothing to the matrix**, also not to the elastic blocks the contact stiffness reads. In a trial that counted it there, measured with an earlier pull, a pair pinned by many stiff pins ran away.
- **It does not sum to zero over the two sides**, so an uneven pin moves the pair's centre of mass while it closes, and a falling pair keeps that speed.
- **At split 0 the held piece still feels the part of the pull above the limit**, so a piece that hangs only from its pins is held. At 1 the same holds for the target.

## The iteration rule of a scene with a cloth pin

Such a scene runs up to `PULL_MAX_NEWTON_ITERATIONS` (40) Newton iterations in every mode, and its convergence test, like every scene's, reads the longest vertex move of the full Newton direction. With the Normal settings the limit for that move is `PULL_NORMAL_CONVERGED_M_S` (12 mm/s) times the step (0.05 mm per 1/240 s), else `UPDATE_TOLERANCE_M` (1e-5 m). The reason: a few Newton iterations leave the linearised model of a nearly rigid cloth that closes a gap of its own size far from converged. Measured before cloth contact at 2 Newton iterations and a CG tolerance of 1e-2: a centroid drift in free fall and a 12 mm floor penetration.

## Pin gotchas

- **Friction can hold pinned pieces against the far pull.** On four 300 mm squares over a 200 mm cube, each pinned to the next 60 mm along by 5 pins of 1,000 N/m, 11 to 13 of 15 pins stay over 2 mm open; with no friction 1 does (`docs/OPEN_BUGS.md`).
- **Weight that rests on a pinned piece by contact is not in the far pull**, so a pin that has to lift it stops short (`docs/OPEN_BUGS.md`).
- **A pull above F is not a fault by itself.** The damping adds to it while the gap changes, and two level pins on one hung spot carry its weight like a rope loaded in the middle. A pin whose spots cannot come nearer settles at one pull (`a_pin_that_cannot_close_pulls_the_same_after_1_and_after_5_seconds`).
- **A pinned pair over a cube or a sphere amplifies rounding.** Its end state can differ between 999, 1,000 and 1,001 N/m; compare laws over several such runs, not one.
- **A coarser stop in Normal leaves a light outline vertex swinging without end.** At 0.1 mm per step most steps end after one iteration and the error left keeps the vertex moving; `PULL_NORMAL_CONVERGED_M_S` is 0.05 mm per step for that. The swinging was measured with an earlier pull.
- **A first rest over a sphere or cube is not a fixed state.** A solver stepped on past it can move again. The worker sleeps at the first rest, so a test of such a scene asks for the first rest, not for stillness over a fixed window.
- **A weak or slow scene needs a longer settle bound**: a weak pin's spring rings longer (the test of a 5 N/m pin allows 4800 steps).
- **A clamp is a pin of `CLAMP_N_M` (100,000 N/m) in tests**; at the default 1,000 N/m the cantilever tip sags 14 percent more than beam theory.
