# Finding where cloth touches on the graphics card: design

## Intent
The owner asked for the cloth solver to run on the graphics card, so that a garment with many points can be worked out for recorded walking and running, and for cloth that does not pass through itself. The card already solves the linear system. This design moves the search for touching cloth and the check that a step crosses nothing. It is the first part of the second stage; building the matrix on the card is the part after it.

## Goals
- A step of a large garment takes less time with the card than it does now, in all three modes.
- The drape does not change: the forces between cloths are worked out by the same 64-bit code from the same pairs as on the processor.
- Cloth does not pass through cloth, with the card or without it.
- When the card fails during a run, the processor carries on from the last step, as now.

## Non-goals
Contact with solids, stiffness, assembly and the energy test on the card; a new preference; fine-detail drape.

## What the readings say
All on one fast discrete card (Vulkan), or on the processor in 32-bit arithmetic.
- A prototype's grid builds, pair search and swept check took 0.8 to 5.5 ms at 5,900 to 25,000 points, and 18 ms in one case where the move was strongly limited. It left out two kinds of pair and the reading back of pairs. The same parts take the processor 69 to 521 ms of a Normal step.
- If these parts cost nothing, a Normal step would be 1.45 to 1.89 times faster on one draped sheet and 1.31 to 1.43 times on a stack of five; Fitting and Animation 1.13 to 1.36 times.
- With the 32-bit swept check in use, 48 runs of one second had no crossing. Pairs driven together stayed apart from a gap of 3 micrometres up, and from 1 micrometre when an edge pair also takes the distances of its ends. The processor's floor of 0.01 micrometre does not hold in 32 bits.
- Rounding decides whether a spot near the end of an edge counts as one pair or two, on the processor as well. So a card that applies the pair rules itself would differ from the processor for no gain.
- In Normal, a 32-bit solve reached the tolerance of 5e-3 in one go on every system tried, in about half the iterations of today's repeated solves that each lower the residual tenfold.
- Better preconditioners did not cut the work by a large factor, so none is part of this.

## Approaches
| Way | Trade-off | Outcome |
|---|---|---|
| The card finds every pair that might touch and the processor applies the exact rules to those; the card gives the safe share of the move, with the processor checking the pairs too near the closest distance for 32 bits | The pairs and forces are the processor's own, so one reference stays true. The list comes back each Newton iteration. | Chosen |
| The card applies the pair rules too | Less work left on the processor. Pairs near an edge end differ from the processor's, and 32-bit distances enter the forces. It fits the later part, when the matrix is built on the card. | Not chosen |
| Build the matrix on the card first | The largest gain on layered cloth. It needs 32-bit stiffness and an answer for Fitting's tolerance at the same time as the search. | After this part |

## Design
- **One interface for contact geometry,** beside the one for the linear solve: the pairs near each other at given positions, and the largest safe share of a move. The processor's present search is one implementation and the card's the other. Newton, stiffness, friction, assembly and the energy test are shared.
- **One device.** The card's contact work uses the device the card's linear solve holds. A second device is never opened: overlapping openings crash the graphics driver.
- **Search.** A uniform grid over triangles and edges is built on the card at every search; no candidate list is kept. The reach is widened by more than the rounding of 32-bit distances, so the list holds every pair the processor would find. The processor puts the list in a fixed order, works the distances out in 64 bits and applies its own rules. All kinds of pair are covered.
- **Swept check.** On the card, in 32 bits: each pair is centred and rescaled, an edge pair also takes the distances of its ends, and the floor is 3 micrometres. The card decides a vertex-triangle or edge-edge pair that starts more than twice the floor above the closest distance, and stops it one floor above it. A pair that starts nearer is listed for the processor, which checks it in 64-bit: it stops no nearer than 0.01 micrometre above the closest distance, or, starting less than 1e-14 m above that level or below it, no more than 1e-14 m nearer than it starts. Pairs that the scan at the start of a run marks as already touching are left out on the card as on the processor. A result that is not a number counts as no move.
- **A list that does not fit** is counted, the buffer grows and the search runs again. No pair is ever dropped.
- **Linear solve in Normal.** The first solve aims at the tolerance asked for, not at a tenth of the residual. The 64-bit check after it stays, and a further solve follows only if the check fails. Pinned scenes and the other modes keep their tolerances.
- **Automatic.** The sizes from which it prefers the card are measured again on whole steps.

## Risks to tell the owner
- The gain is bounded by the figures above. Layered cloth gains most from the part after this one.
- Other makers' cards, built-in graphics, macOS and Linux stay unmeasured. CI can run the card's tests only on a software adapter.

## Tests
- On captured states of each kind of scene, the pairs with the card equal the processor's, after its rules.
- Two sheets driven together at the smallest kept gap, and a fast fall onto cloth, do not cross; the count is the processor's.
- A list larger than its buffer gives the same pairs.
- The stack of five with the card stays within 0.01 mm of the processor's shape; the existing test covers this with the new parts in use.
- A forced failure in the contact work: the run goes on with the processor.
