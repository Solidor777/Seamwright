# A pull that comes from the distance alone

## What was asked

- Pieces being sewn float in the air. The pull between seams should be stronger than gravity, so that gravity can stay on.
- The force of a pin should be cleared and worked out again at every step, and capped depending on the distance.

The owner approved the pull of the table below after two readings on trial builds. The damping of pins comes from later trials; the owner asked for the one below to be tried and accepts that falling pieces joined by many pins crumple.

## The pull

A seam and a pin pull by how far apart their two spots are now. A pin also has a damping of the speed at which that distance changes.

| Distance from the goal | Pull |
|---|---|
| 0 | none |
| up to 5 mm | a plain spring: strength times distance, as a closed seam or pin has today |
| 5 to 10 mm | a straight line from the spring's pull at 5 mm to the far pull |
| 10 mm and more | the far pull: twice the weight it may have to carry |

- The weight counted is that of everything sewn or pinned together (ruled by the owner): every piece joined by seams or by pins to cloth, directly or through other pieces. For a pin it is all of those joined to its own, less the lighter of its own two when it joins two different pieces. For a seam it is all of those joined to its pieces, shared along the seam by length.
- A seam has no damping of its own.
- A pin, to cloth or to a point, is damped by what pulls it, not by its strength. The damping is worked out anew at the start of each step from the distance there, and is the larger of two:
  - the pull over 1 m/s. Alone against it, the pull settles at 1 m/s, whatever the strength is and however many pins pull together, because each pin brings its own. Gravity that helps the pin can take it faster: 1.32 m/s was read straight down;
  - critical for the stiffness the pull has there (pull over distance) and the mass the pin moves: the weight of its piece over gravity and over the number of pins on it. It calms the last millimetres.
- The form of the damping is that of Baraff and Witkin 1998, "Large Steps in Cloth Simulation": along the gap, on the speed at which its length changes. The 1 m/s was set beforehand and is the only value tried.
- The limit holds from far off. In the one step in which a strong pin comes within 10 mm, the damping is still that of the far pull and the pull has risen, so that step can close the rest at once: up to 2.6 m/s was read at 1/240 s and 4.9 m/s at 1/480 s.
- Between two pieces the forces of the damping are equal and opposite whatever the split is; the split shares the pull alone.
- Nothing is kept from one step to the next: no rest length that shortens, no closing speed, no waiting, no time without gravity. Gravity acts on every piece at every step.
- The limit on the uneven part of a split stays as it is.

**A pin's strength keeps its meaning.** The pull is never more than strength times distance. A weak pin, whose spring pulls less at 5 mm than the far pull, is a plain spring until it reaches the far pull, and stays there. So a pin of 5 N/m that carries a corner of a 300 mm square still lets it sag about 11 mm (worked out, not run), and pulls no harder when it is far away.

## What a person sees

- Seams snap shut in 0.14 s or less in the scenes read, with gravity on. Pieces no longer hang in the air while they are sewn.
- A pin whose split gives all the pull to one side can stay 2 to 4 mm open. A seam that cannot close drags its cloth 5 to 6 mm. Both costs are accepted. A pin that cannot close dragged its cloth 0.5 mm from the first second to the fifth in a trial.
- One pin closes 60 mm in 0.14 s at 1,000 and at 100,000 N/m, and in 0.17 s at 100 N/m.
- Falling pieces joined by many pins crumple while the pins close: with 30 pins across 60 mm each 300 mm square spans 23 to 27 mm in height after 1 s, in every mode. This cost is accepted.
- A strong tug past about 10 mm opens a pin, because from there it pulls with 2 weights only, besides its damping (worked out, not run).
- A falling pair whose pins give all the pull to one side drifts sideways: 328 mm in 1 s, ending 26 mm behind a pair with no pins (167 and 28 mm without the damping).
- A pair on a cube with all the pull on one side stays on it but comes to rest hanging to one side.
- **When a run rests.** The run sleeps when the cloth has been calm for a quarter of a second. A pin or a seam that is still open no longer keeps it awake, because there is nothing left to wait for. In a test-only scene, where contact holds two spots apart inside the 5 mm, the cloth went on moving at 4 to 21 mm/s when it was stepped on after that rest. The program does not step on, so the picture stands still. The flicker could show only after a grab or a restart wakes the run, until the next rest. In real use a pin between cloths aims one cloth thickness off its target, which is where contact holds it, so it hardly pulls there. Nothing has to change.
- The processor and the graphics card run the same step with the same pull. Only the solving of the equations and the search for near cloth differ.

## Documents

- The pull of a pin, the pulls of a seam and the seam's "sewn" mark are no longer stored. A run writes only cloth.
- A piece that starts flat still gets its ripple of at most 1 mm, because perfectly flat cloth cannot buckle. It now gets it when a seam of its group is more than 5 mm open at the start. That is read from the positions, so nothing is stored for it.
- **Older files** open with the same cloth, pins and seams. The simulation section goes from version 3 to 4 and the sewing section from 1 to 2, and the reader drops the old values. As with every section that moves to a new version, the undo steps saved in the file are dropped, and the program says so. An older program refuses a file of the new version, as it does today.
- The unit "newton" goes from the document, because only these stored pulls used it. Pin strength has its own unit, newtons per metre.

## Approaches

All numbers are from trial builds: 20 mm cloth, one run each, on a shared machine. The tube is two flat panels sewn at both sides round a cone.

| Approach | Measured | |
|---|---|---|
| **This pull with pins damped by the pull:** the larger of the pull over 1 m/s and critical for the stiffness there | One pin closes 60 mm in 0.14 to 0.17 s from 100 to 100,000 N/m. In Normal, two layers joined by 5 pins open 0.31 mm under a tug of 10 times one layer's weight and 0.59 mm under 20 times, and close again at once, and pins hung from points that move 100 mm at 3 Hz open 0.55 mm. Over a cube 5 pins end 0.08 to 0.12 mm open with the pair at most 233 mm up, in the three modes. A falling pair pinned by 30 pins spans 23 to 27 mm. | chosen for pins |
| Pins damped at critical for the stiffness there alone | The same tugs and one pin read the same. Over a cube the pair is at most 237 mm up. The falling pair spans 60 to 128 mm. | second choice |
| The same at half of critical | Over a cube the pair is up to 265 mm up and the pins end 4.4 mm open in Normal and Fitting. A pair on a sphere does not rest in 2 s. The falling pair spans 96 to 124 mm. | rejected |
| Pins damped at half of critical for their strength | A stronger pin closes slower: 1.2 s for 60 mm at 1,000 N/m, and 17 mm still open after 10 s at 100,000 N/m. A falling pair spans 15 to 25 mm. | rejected |
| Damping at critical of the far pull, no firm part within 5 mm | The same tug opens the pins 19 mm at 10 times and 98 mm at 20 times. Pins hung from points that move 100 mm open 9 to 12 mm. | rejected |
| **This pull:** spring to 5 mm, 2 weights from 10 mm | The tube closes to 0.24 mm, first under 2 mm after 0.03 to 0.08 s, at up to 6.5 m/s. Seams over a cube and hanging reopen by 0.1 mm at most. Blocked cloth is dragged 5 to 6 mm. | chosen |
| The same with 2 mm in place of 5 mm | The tube closes to 0.19 mm, but the cube and hanging seams reopen by 14 to 89 mm. | rejected |
| The same with 5 weights | The tube closes to 0.21 to 0.27 mm, but blocked cloth is dragged 84 mm. | rejected |
| **One limit for all distances** | At 2, 5 and 10 weights the tube opens again to 19 to 75 mm. About 100 weights hold it (0.87 mm), with cloth at 24 m/s. 5 to 10 weights drag blocked cloth 45 to 82 mm. | rejected |
| **Damping** on the closing speed of seams | No damped setting closes the tube: 124 to 311 mm stay open. A pin with all its pull on one side does close better. | rejected |
| **Today's:** close at 250 mm/s, wait at 2 weights | The tube closes to 0.28 to 0.30 mm after 1.1 s at up to 1.5 m/s, but only with gravity off while sewing, and with pulls kept from step to step and stored. | replaced |

Costs of the chosen pull against today's: more solver work per step where pins close over the floor (8.6 to 8.8 rounds of the solver against 1.9 to 2.9 in Normal), and higher speeds (tube 5.7 to 6.5 m/s against 1.4 to 1.5).

A belt too short for its post stays open by about 120 mm under every approach tried.

## Not measured yet

Animation mode with a sewn scene, and the graphics card with a sewn scene of about 2,768 vertices. Both are read before the build is judged. The numbers go to the owner's session; no test holds a verdict on them.
