# Pins that close gradually, with one strength and a split

## Intent

A pin joins a spot of cloth to a point, a primitive or another spot of cloth. Closing a pin at full strength in one go crumples the cloth and makes a run far slower than real time (see the pin entries in `docs/OPEN_BUGS.md`). The owner asked for pins that:

- follow what they are attached to, and give the cloth they bind a goal to reach during simulation;
- are plain springs with no force cap, so a weak pin sags visibly;
- have a force for both sides that is variable and 50 / 50 by default, with the side of a primitive or dummy greyed out and ignored;
- close gradually, at 250 mm per second, with one strength and a split in place of two strengths.

## Behaviour

1. **Closing.** Every pin starts at the gap it finds and closes at 250 mm per second of simulated time. A pin 300 mm away takes 1.2 s. When it has closed it is the plain spring it is today: a load F at rest leaves it open by F / strength.
2. **Strength.** One value per pin, 0 to 100,000 N/m, 1,000 by default. Both sides of a pin between cloths feel the same pull.
3. **Split.** A percentage from 0 to 100, 50 by default: the share of the gap that the bound cloth (the piece the pin holds) travels; the target cloth travels the rest. It is shown greyed out, and is not read, for a pin to a point or a primitive.
4. **Where the split applies.** It steers sideways (horizontal) travel only, while the pin closes and for 0.25 s after. How far each side moves up or down is left to gravity and to what holds the cloth, so falling cloth keeps falling while its pins close. On a sloping gap the split is met in part; on a vertical gap it has no effect.
5. **Stop, save and reopen.** Stopping Simulate, editing, saving and reopening keep each pin's pull, so cloth that hangs from a weak pin stays where it rests. A pin whose cloth was moved away since closes the new distance gradually.
6. **Sleep.** A run does not go to sleep while a pin is closing or its guide is fading.

## Goals and non-goals

Goals: flat, unbunched cloth at the pins; a step cost near that of a scene without pins; the chosen split for level gaps.

Non-goals: a split of vertical travel; a split held after the pin has closed; a closing speed the user can set.

## Approaches considered

- **Rest length that shrinks, with a sideways guide (chosen).** Measured on two 300 mm squares: 10 to 13 ms a step against about 390 ms, no crossings, falling pairs level with a free pair, shares within 0.014 of the split.
- **Guide along the whole gap.** Meets the split on sloping gaps too, but holds falling cloth in the air for the whole closing time and throws it sideways at 1 to 3.5 m/s when the gap slopes. Rejected.
- **Damper in place of the guide's spring.** Needs a strength of its own to be chosen, and drifts under friction. Rejected.
- **No guide.** On the floor the upper piece makes 96 percent of the movement whatever the split says. Rejected.

## Physics

- Per pin, a rest length L in metres. At the start of a run L = max(0, gap - T / k), with T the stored pull in newtons and k the strength; T is 0 for a pin that has never run, and L is the gap when k is 0. At the start of each step L = max(0, min(L, gap) - 0.25 m/s x the time the step is to cover).
- Spring energy k (|g| - L)^2 / 2, with g the gap vector: for a pin between cloths, the held point less the target point and the collision thickness off the target on the held side, at the step's own positions; for any other pin, the held point less its place. Matrix k (n n^T + max(0, 1 - L / |g|)(I - n n^T)) through the gap's derivatives, with n = g / |g|; it is positive semi-definite. With L = 0 it is the plain spring.
- Guide, for a pin between cloths only: d is the unit horizontal part of the gap at the start of the run; with no horizontal part worth a direction (under 1 mm) there is no guide. With s the split as a fraction, a the held point and b the target point, c = (1 - s) a + s b. Energy k_g ((c - c0) . d)^2 / 2 with c0 the value of c at the start of the run, k_g = k while L > 0, falling linearly to 0 over 0.25 s after L reaches 0. The two trial shares follow from this: s = 0 leaves the held side in place and s = 1 moves it the whole way.
- The guide is part of the matrix that the barrier stiffness is read from.
- A run always starts with every velocity at zero, so a pair never meets a new guide while it moves.

## Data

- `sim.pin`: `strength` stays; `split` replaces `target_strength`; a new value holds the pull T in newtons, 0 by default. The pull is not shown in the property panel and is not a value a user edits.
- Section `sim` goes to version 3. Migration: strength stays, the second strength goes and split is 50 percent. Pins with two unequal strengths pushed the cloth about, so no drape rests on them.
- Reset Cloth sets the pull of every pin on the pieces it resets to 0, so the pins close gradually again.
- A run writes, in the same undo step as the cloth, the pull of every pin whose pull changed: k (|g| - L) at the last step. A run changes nothing else of a pin.

## Removed

The excess part of `ClothPull`, its frozen goals (`PullStep`) and `target_strength` everywhere: document, panel, strings, tests, documents and skills.

## Tests

Lean: one test per situation. Closing time and a flat pair (a pair on the floor and a falling pair); the split on the floor; a weak pin that rests, stops and restarts without moving; a pin to a primitive that closes gradually; the migration; the greyed split field; the derivative checks of the new energies. Existing pin tests that rely on an instant pull or on two strengths are changed or cut.

## Left to the builder

File layout within `seamwright-sim`, names, and how the panel hides the pull, following what the property system offers today.
