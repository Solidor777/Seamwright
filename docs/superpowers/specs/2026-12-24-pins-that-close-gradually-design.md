# Pins that close gradually, with one strength and a split

## Intent

A pin joins a spot of cloth to a point, a primitive or another spot of cloth. Closing a pin at full strength in one go crumples the cloth and makes a run far slower than real time (see the pin entries in `docs/OPEN_BUGS.md`). The owner asked for pins that:

- follow what they are attached to, and give the cloth they bind a goal to reach during simulation;
- are plain springs with no force cap, so a weak pin sags visibly;
- do not pull harder and harder while the cloth is stuck;
- have a force for both sides that is variable and 50 / 50 by default, with the side of a primitive or dummy greyed out and ignored;
- close gradually, at 250 mm per second, with one strength and a split in place of two strengths.

That a pin which is still closing stops at a limit is this design's own choice, not the owner's words: it is how the pull stays level while the cloth is stuck. A closed pin has no limit.

## Behaviour

1. **Closing.** Every pin starts at the gap it finds and closes at 250 mm per second of simulated time. A pin 300 mm away takes 1.2 s. When it has closed it is a plain spring with no limit: a load F at rest leaves it open by F / strength. The closing waits for cloth that does not follow: it stops while the pull is twice the weight that can hang from the pin, and goes on when the cloth gives way. That weight is every piece joined to the pin's own by pins, directly or through others, less the lighter of its two pieces when it joins two: for a lone pair, the heavier piece. A light strap that carries a heavier skirt by other pins so reaches its place. The pull of a stuck pin so stays level however long it is stuck. The limit is on the closing, not on the force: a load that draws the cloth away from the target meets the whole strength. An open pin that needs more than its limit stops short: weight that lies on the piece without a pin is not counted.
2. **Strength.** One value per pin, 0 to 100,000 N/m, 1,000 by default. Both sides of a pin between cloths feel the same pull.
3. **Split.** A percentage from 0 to 100, 50 by default: the share of the pull that goes to the bound cloth (the piece the pin holds); the target cloth gets the rest. At 50 both sides feel the same pull. At 25 the bound cloth feels half of it and the target cloth one and a half times it; at 0 the bound cloth feels none and the target cloth twice it. This holds only up to the limit in 4. It is shown greyed out, and is not read, for a pin to a point or a primitive.
4. **Where the split applies.** It shares the pull in whatever direction the pin points, level, sloping or upright, and it steers nothing. The uneven part fades out near the target: it is whole from 4 mm away and gone from 2 mm, where both sides feel the same pull again, so two closed pieces have no uneven force left between them. At most a part of the pull is shared unevenly: the weight of the piece over the number of pins on it, as the mean of the two pieces. What is above is shared equally. The uneven part still pushes the pair as a whole while the pins close. Where the cloth is stuck or carries weight nearly the whole pull is above that limit, so the split is followed loosely there: two equal pieces joined by 30 pins that wait get 49.2 and 50.8 percent of the pull at split 0. How far each side moves follows from the pull, the weight, friction and what holds the cloth. At 0 a bound piece that hangs only from its pins is held by the part above the limit: with 5 pins at 1,000 N/m it rests with every pin under 1 mm open.
5. **Stop, save and reopen.** Stopping Simulate, editing, saving and reopening keep each pin's pull, so cloth that hangs from a weak pin stays where it rests. A pin whose cloth was moved away since closes the new distance gradually.
6. **Sleep.** A run does not go to sleep while a pin is closing. A pin that waits for stuck cloth does not keep it awake.
7. **No force is kept.** Each step works the pull out from where the cloth is and from the rest length. No force is stored between steps or added up.

## Goals and non-goals

Goals: flat, unbunched cloth at the pins; a step cost near that of a scene without pins; a pull shared by the chosen split in every direction.

Non-goals: an exact share of the travel; a split held after the pin has closed; a closing speed the user can set.

## Approaches considered

Readings on two 300 mm cotton squares in Normal mode at 1,000 N/m, unless said. A speed is the highest of any vertex relative to the centre of mass of the pair.

- **Equal spring, and an uneven part that fades at the target (chosen).** Falling with 30 pins every split is calm and closes in 0.23 s, at 0.35 to 0.50 m/s; on the floor every split is at rest within 0.7 s; a gap that slopes at 45 degrees closes at every split at 0.3 to 0.8 m/s. At 100,000 N/m, splits 0 and 100, the falling pair closes in 0.23 s at 0.56 and 0.46 m/s and the pair on the floor is at rest within 0.7 s.
- **A sideways guide that holds where the two points meet.** Meets the split of a level gap within 0.014, but it is a force from outside the two pieces that steers the cloth, has no effect on an upright gap and meets a sloping gap in part. Rejected: a pin is to act as a force along its own direction only.
- **The same guide along the whole gap.** Holds falling cloth in the air for the whole closing time and throws it sideways at 1 to 3.5 m/s when the gap slopes. Rejected.
- **The whole pull ends at the target, the equal part too.** Runs away when falling at splits 0 and 100, and leaves the spots 3.0 to 6.1 mm apart. Rejected.
- **An uneven part with no fade.** Two closed pieces keep a force between them that pushes the pair along. Rejected.
- **The uneven part worked out again in every solver pass.** Runs away for a hanging piece at split 0 and for 30 pins from 3,000 N/m. Rejected for the value worked out once per step.
- **The uneven part taken after the rest length shortens.** Runs away in the first step. Rejected.
- **The true matrix of the uneven part.** Calm in most scenes tried, but the matrix is not symmetric, so it needs a second kind of linear solver on the processor and the card. Not built.
- **The uneven part counted in the stiffness of the contact between cloths.** Runs away at 100,000 N/m on the floor (44.6 m/s at split 0) where leaving it out rests. Rejected.
- **No split.** On the floor the upper piece makes 96 percent of the movement. Rejected.

## Physics

- Per pin, a rest length L in metres. At the start of a run L = max(0, gap - T / k), with T the stored pull in newtons and k the strength; T is 0 for a pin that has never run, and L is the gap when k is 0. In each step L goes from A = min(L, gap) toward B = max(0, A - 0.25 m/s x the time the step is to cover), and stops where the pull reaches P, twice the weight that can hang from the pin (Behaviour 1). With l the gap at the end of the step, L = min(A, max(B, l - P / k)), solved with the step.
- Spring energy k (|g| - L)^2 / 2, with g the gap vector: for a pin between cloths, the held point less the target point and the collision thickness off the target on the held side, at the step's own positions; for any other pin, the held point less its place. Matrix k (n n^T + max(0, 1 - L / |g|)(I - n n^T)) through the gap's derivatives, with n = g / |g|; it is positive semi-definite. With L = 0 it is the plain spring. While L waits between A and B the pull is P whatever the gap, the second derivative along the gap is 0, and the matrix takes the secant P / (l - B) there. With 0 the solve lost whole steps at 100,000 N/m: the pull rises to P over a micrometre, the solver's move passed that by millimetres, and no part of the move it tried was short enough.
- Uneven part, for a pin between cloths only. With s the split as a fraction, F = k max(0, |g| - L) the force of the spring and c a smooth step of |g|, 0 up to 2 mm and 1 from 4 mm, the held side feels (1 + (2s - 1) c) F and the target side (1 - (2s - 1) c) F, both along the gap. From 4 mm away that is 2 s F and 2 (1 - s) F. Only the part of F up to U is shared so, with U the mean over the two pieces of the weight of the piece over the number of pins on it. The 2 mm is the distance at which the push between two cloths starts.
- The two sides of the uneven part do not sum to zero, so it is the derivative of no energy. It is worked out once per step, from where the last step left the spots and before the rest length shortens, and held for the step as a constant force with a linear energy. It adds nothing to any matrix.
- An uneven part held for a whole step is an explicit force: a light spot that a strong pin pulls can overshoot within the step. The jump of few pins below may follow from this (inferred: a trial at a quarter of the step was calm where the full step ran away).

### Known faults

Listed in `docs/OPEN_BUGS.md` with their readings; speeds are peaks relative to the pair.

- **Over a cube.** 1 to 3 of 30 pins rest about 4 mm open at the default strength, and a pin at a corner can rest up to 11 mm open. Such a pin is at its limit and waiting.
- **The pair as a whole.** An uneven split pushes it along while the pins close.
- **On a sphere.** One vertex can keep moving at some values of split and strength, so the run does not go to sleep: Normal ends a step at a move too coarse to stop it.
- **Weight that no pin carries.** A pin that must lift cloth lying loose on its piece can stop short.
- **Large pinned groups.** A stuck pin waits at twice the weight of the whole group less the lighter of its own two pieces, so it pulls stuck cloth harder than in a pair.
- **Three pins, one piece straight above the other, both falling.** The pieces jump as the pins close: 5.1 m/s over 200 mm at split 100.

## Data

- `sim.pin`: `strength` stays; `split` replaces `target_strength`; a new value holds the pull T in newtons, 0 by default. The pull is not shown in the property panel and is not a value a user edits.
- Section `sim` goes to version 3. Migration: strength stays, the second strength goes and split is 50 percent. Pins with two unequal strengths pushed the cloth about, so no drape rests on them.
- Reset Cloth sets the pull of every pin on the pieces it resets to 0, so the pins close gradually again.
- A run writes, in the same undo step as the cloth, the pull of every pin whose pull changed: k (|g| - L) at the last step. A run changes nothing else of a pin.

## Removed

The excess part of `ClothPull`, its frozen goals (`PullStep`) and `target_strength` everywhere: document, panel, strings, tests, documents and skills.

## Tests

Lean: one test per situation. Closing time and a flat pair (a pair on the floor at splits 25 and 100 and a falling pair at 50); the pull shared by the split in a sloping direction, and its uneven part gone at the target; a weak pin that rests, stops and restarts without moving; a pin to a primitive that closes gradually; a pin on cloth that cannot follow, whose pull stays level; a pin that reaches its place while its piece carries a heavier one; a falling pair that an uneven split moves sideways; a pair over a cube at split 25 that is not thrown, stays on the cube and comes to rest; the migration; the greyed split field; the derivative checks of the new energies. Existing pin tests that rely on an instant pull or on two strengths are changed or cut.

## Left to the builder

File layout within `seamwright-sim`, names, and how the panel hides the pull, following what the property system offers today.
