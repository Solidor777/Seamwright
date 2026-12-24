# Cloth-on-cloth contact: design

## Intent

Cloth must stop passing through cloth. Today a sheet folded over a cube corner passes through itself, and a piece dropped on another piece falls through it. A garment is layers of cloth that touch: a collar on a yoke, a sleeve in an armhole, a hem folded up. Without contact between cloth, a drape of more than one layer cannot be judged by eye.

This is the first of three parts of Milestone 9, "GPU solver and cloth self-collision". The owner's target for the milestone is a garment that moves through walking and running animations, worked out frame by frame and played back. The methods below were chosen for that target.

## The milestone in parts

1. **Cloth-on-cloth contact on the CPU solver.** This document.
2. **The same solver on the GPU.** The CPU solver stays as the fallback and as the reference the GPU results are checked against. It gets its own design when part 1 ends.
3. **Fine-detail drape.** It gets its own design when part 2 ends.

Two things sit outside these parts.

- **Shapes that move during a run.** The owner placed them with the avatar and animation milestone, where the thing that moves them is built. Today a moved primitive restarts the run and the transform handles are hidden while Simulate is on.
- **The shirt check.** The milestone's exit names a shirt, and a shirt needs sewing, which is not built. Part 1 is proven on single pieces and on pieces lying on each other. The shirt check stays in the plan.

## Goals

- Cloth does not pass through cloth, in every mode. In a run that starts free of crossings, after each step no cloth triangle crosses another cloth triangle.
- The same holds inside one piece and between pieces.
- A drape that a run produced is a clean start for the next run. This covers Simulate off and on, undo and redo, save and reload, moving a piece as a whole, and a change of mode.
- A drape with cloth lying on cloth settles, so Simulate goes to sleep, in every mode.
- Contact does not stop a run. The program does not crash, refuse to start, or show an error because of contact.
- A scene where no cloth comes near cloth steps as the same solver without contact does.
- No new setting, switch, tool or place to click.

## Non-goals

- The GPU solver, and fine-detail drape. They are parts 2 and 3.
- Shapes that move during a run.
- Any change to contact with the primitives and the floor.
- Untangling cloth that starts crossed.
- A thickness per fabric or per piece, and a layer order stated by the user.
- Sewing.
- Saving the speed of the cloth. A resumed run starts from rest, as today.
- A speed target. The plan's 4.2 ms step belongs to part 2. Part 1 measures its cost and reports it.

## Anti-goals

- A run that stops, panics, or refuses to start because of a contact state.
- A drape that one run wrote and the next run treats as a bad start.
- Cloth that jitters where it touches cloth, or never settles.
- Flat cloth that feels a push from its own neighbouring triangles.
- A result that depends on the number of worker threads.

## Constraints

- The solver's rules hold: 64-bit numbers, SI units inside and millimetres at its boundary, no fixed vertex, the flat pattern as the rest shape, and a step whose result does not depend on the number of workers.
- New solver work gets scope timers, and the profile test of a step is kept current.
- Ported code keeps its original header and is credited in the README and the provenance list in the same commit.
- A new dependency, a change to the public interface of the simulation crate, or a new crate needs the owner's consent. None is planned.
- The method's paper (Ando 2024, "A Cubic Barrier with Elasticity-Inclusive Dynamic Stiffness", ACM Transactions on Graphics 43, 6) was not read first-hand: its download was refused. What this document says about the method comes from the reference code and the author's notes in the reference repository.

## Approaches

### The solver method for the milestone

This is the written comparison the plan asks for. Figures marked "published" were read second-hand from the papers' pages and are not measurements of ours.

| Method | What it is | What we know | Outcome |
|---|---|---|---|
| Newton steps with conjugate gradients, moved to the GPU, with barrier contact | The method of our CPU reference solver. Contact is a barrier with swept checks, after Ando 2024. Open code exists under Apache-2.0. | Published: 3.2 million vertices at 46.4 s a frame. It is not real time at that size, which recorded animation does not need. The GPU and the CPU solver share one method, so one can be checked against the other. | **Chosen by the owner.** |
| Vertex block descent with offset geometric contact | Each vertex is moved in turn, many passes a step. | Published: 246 thousand vertices in 50 layers at 6.3 ms a step. Its authors state it converges more slowly on stiff material. Measured on our fabric: see below. | Rejected by measurement. |
| Barrier-free contact by an augmented Lagrangian (2025) | Contact as constraints, no barrier. | Shown in double precision and mostly on solids. Its licence was not verified. | Dropped. |
| Projective dynamics | A fast solve for energies of one fixed form. | Our membrane energy is not of that form. | Dropped. |
| Position-based methods | The methods of game cloth. | Built for speed and stability in games. Matching a reference solver within a stated tolerance is not their aim. | Dropped. |
| Impact zones | Colliding groups are moved as rigid bodies. | A last resort inside other methods, not a method of its own. | Dropped. |

**The measurement of vertex block descent.** A throwaway build ran it on our cotton (warp 2000 N/m, weft 3000 N/m) on the CPU in 64-bit, with no contact and with the standard acceleration weights.

- One step at 1/240 s on 637 vertices, as the largest distance of a vertex from the converged answer: the reference solver's Normal mode 0.0022 mm and Fitting 0.0007 mm. Vertex block descent 0.45 mm after 10 passes, 0.37 mm after 50, 0.19 mm after 200, 0.055 mm after 500, 0.010 mm after 1000.
- A whole run, a sheet swinging down over 2394 steps, as the largest distance from the Fitting run: Normal 1.6 mm. Vertex block descent 910 mm at 5 passes with edges stretched 50 percent, 398 mm at 10 passes, 261 mm at 20, and 3.9 mm at 50.
- Not measured: run times, a GPU, contact, other fabrics.

A step that needs 50 to 1000 passes on our fabric gives up the speed the method was picked for.

### The contact method

| Method | Trade-off | Outcome |
|---|---|---|
| Cubic barrier with swept checks (Ando 2024) | Open code that runs on a GPU in 32-bit numbers. The barrier is finite at zero distance, so the swept check gives the guarantee. | **Chosen** (the designer's call). |
| Logarithmic barrier (Li et al. 2020) | The barrier grows without bound at zero distance. Its published form is 64-bit; part 2 runs in 32-bit. | Not chosen. |
| Penalty, as used against the primitives today | Simple, and it gives way under load, so cloth can pass through. | Not chosen. |

### The step

| Way | Trade-off | Outcome |
|---|---|---|
| Keep our fixed step and energy test, and cap each move by the swept check (the way of Li et al. 2020) | The worker, the settle test, the modes and the tests keep working unchanged. A step that the swept check cuts short and that runs out of tries ends short of its answer, which acts like extra damping. | **Chosen** (the designer's call). |
| The reference's way: a cut step advances the clock by a fraction of the step | No loss when a step is cut. Every user of the clock changes: the worker, the settle test, the modes, recorded frames. | Not chosen. See "When to come back to the owner". |

## What the owner decided

1. The garment has to move during walking and running animations.
2. Recorded playback is fine and expected.
3. The solver method: Newton with conjugate gradients moved to the GPU, with barrier contact. Decided after the measurement above.
4. Code may be ported from ppf-contact-solver. Ported files keep their headers and get a README credit and a provenance line.
5. Pieces arranged badly when a run starts may behave oddly, and points may jump. No refusal to simulate.
6. Pausing and unpausing must work, including drape, save, reload.
7. Accuracy may differ by mode. Normal need not be very accurate. Fitting and Animation must be.
8. Shapes that move during a run are built with the animation milestone.
9. The owner told the designer to approve this design and go on to the plan.

Everything below is the designer's call unless it names one of these.

## Design

### What changes for the user

```
Today:  a sheet dropped on a cube folds through itself at the corners.
        A second piece dropped on the first falls through it.
After:  the folds rest on each other.
        The second piece lands on the first and stays on top.
```

Contact is on in every run. A pin or the grab tool no longer pulls cloth through cloth: the cloth stops and the pull stretches.

### Distances

The fabric's collision thickness T is 2 mm today, one value for every piece.

- **Contact starts at T.** Two cloth surfaces farther apart than T feel nothing.
- **The closest distance C is half of T**, 1 mm. No step brings two cloth surfaces closer than C.
- Between T and C the push grows as the surfaces close.

A pin from cloth to cloth holds its vertex T off the target, on the side of the target where the pinned vertex is. The side is chosen at the pin's first step and changes only when the pinned vertex is more than T from the target's plane on the other side, so rounding near the plane cannot flip it; a vertex in the plane at the first step takes the front. The pinned vertex and its target are a contact pair like any other. A pin pulls harder than the push can resist unless the push counts it, so the pair stiffness counts each cloth pin's spring as the reference counts its stitches (the springs that join two cloth points); its pins to a fixed place are not counted.

### Which pairs

Contact acts between a vertex and a triangle, an edge and an edge, a vertex and an edge, and a vertex and a vertex, as the reference code does. Pairs within one piece and pairs between two pieces are treated alike.

These are not contact pairs:

- two elements that share a vertex;
- two elements of one piece that are closer than T in the flat pattern. The distance is the straight-line distance between the two elements in the pattern plane, for every pair type. This keeps flat cloth from pushing on itself where the mesh is fine. The two sides of a slot narrower than T therefore do not collide with each other;
- pairs marked at the start of the run (see "A bad start").

### The push and its stiffness

The push is the reference's cubic barrier. Its stiffness for a pair is worked out again at every Newton iteration from the cloth's own stiffness along the line between the two surfaces, plus a term that grows as the gap closes (vertex mass over gap squared). The rule is ported as the reference code states it, in the solver's SI units. That last term has no consistent unit, in the reference as well; the code comment says so.

Within one Newton iteration the stiffness and the list of pairs are held fixed, so the energy test compares like with like.

### The swept check and the step

Before the first Newton iteration, the swept check caps the move from the start positions to the predicted positions, where the solver begins its iterations today.

In each Newton iteration:

1. Find the pairs that are near.
2. Work out each pair's stiffness, then add the pairs' forces and matrix blocks, with friction.
3. Solve for the move.
4. Run the swept check on the move. It gives the largest fraction of the move that brings no pair closer than C. The reference's margins are kept: it looks ahead a quarter beyond the move, and it stops a pair before its gap is used up.
5. Run the energy test from that fraction downward.
6. Apply the move.

Each position the solver holds is then free of crossings if the start was.

**No safe move means no move.** If the fraction is zero, the positions stay as they are for that iteration and the step ends as usual. Where the reference stops its run (a failed solve, a failed swept check, a crossing found), ours keeps the last safe positions and goes on. A debug-level log line records it.

The settle test reads the speed of the cloth. A step with no move has no speed and counts as calm, so a jammed run goes to sleep, and the grab or an edit wakes it as today. In the test scenes that start clean, a step with no move is a test failure, so a jam cannot pass as a settled drape.

A step whose first move is cut and that does not converge covers part of its time (see "Changed during the build").

### Modes

- **No pass-through in every mode.** It comes from the swept check, not from how exactly a step is solved. It follows from decision 6: a Normal drape that crossed itself would be a bad start for a Fitting run.
- **Normal** keeps its limit of 4 Newton iterations, with a linear-solve tolerance of 5e-3. A step cut short can end before its answer, so cloth can lag a little. This is the looseness decision 7 allows.
- **Fitting and Animation** run up to 40 Newton iterations, with or without contact pairs, and stop when converged. A cloth-to-cloth pin raises the limit to 40 in every mode.

### Friction

Cloth on cloth uses the fabric's friction value, the one used against the primitives. The normal force is the push of the pair. The model is the reference's: a quadratic in the slip along the surface. The primitives and the floor keep their own model.

### A bad start

When a solver is built it scans the cloth once. It marks every pair that is closer than C and every edge that crosses a triangle. Marked spots are left out of contact for that run: no push and no swept check. This follows the reference's "start link" table on its main branch. The idea is taken; the code is written here.

A solver is built again at every Simulate start and after every edit during a run, so a spot that has come apart joins contact then.

Cloth that starts crossed can stay crossed, lock, or jump. Decision 5 accepts this. No message is shown.

### A drape that resumes

- When a step ends, every pair that is not marked is farther apart than C by a small floor. The one exception is a pair that starts a run between C and C plus the floor: the check holds it above C.
- The start scan marks only pairs at C or closer.
- Positions travel from metres to millimetres, through the file as 64-bit numbers, and back. That changes them by about one part in 10^16. The floor is far larger: at least a millionth of a millimetre.

So a drape a run wrote has no marked pair when the next run starts.

### What stays as it is

Contact with the primitives and the floor, what a run writes to the document, and the file format.

### Rules for the build

- **No panic on scene data** anywhere in the contact code.
- **Fixed order.** The pair search and every sum run in a fixed order. Work in tasks follows the existing rule: each task writes its own slots, and one thread adds them in order. A step gives the same positions bit for bit in any pool, the pair search included.
- **Timers.** The pair search, the pairs' assembly, the swept check and the start scan each get a scope.
- **No cost where nothing touches** beyond the search for near pairs and the swept check's own search for pairs the move could bring together, shown by a profile.
- **Ported and own code in separate files**, so each file has one header.

### Porting

- Source: `https://github.com/st-tech/ppf-contact-solver`, branch `sigasia-2024`, commit `5708074184c1e3cd206b08982ada63311f32b6c4`, Apache-2.0. Apache-2.0 code may be included in a GPL-3.0 work (`https://www.apache.org/licenses/GPL-compatibility.html`).
- Candidates: the cubic barrier, the stiffness rule, the force and matrix blocks of each pair type, the distance functions, the swept check, and friction. They are translated to Rust in 64-bit.
- Each translated file keeps the original header lines, adds a line saying it is a translation that changes the original, and gets its README line and provenance row in the same commit.
- A copy of the Apache-2.0 licence text sits beside the translated files, as the licence asks (section 4(a)), with its own provenance row.
- The swept check of that commit is ported whole: its look-ahead of 1.25 times the move, its stop when a pair's gap is down to 1 percent, and its iteration limit. It is ported for a vertex against a triangle and an edge against an edge, the two checks the reference's search calls; on a mesh of triangles these two bound the vertex-edge and vertex-vertex gaps as well.
- The reference's main branch later added rules that exist only for 32-bit numbers (rounding allowances in the swept check, gap floors). They are not ported in part 1. They return with part 2.
- The original headers carry a contact line of the upstream author. The identity check allows no address in a committed file and is not changed, so a translated file keeps the reviewer's name in that line, leaves the address out and says so; the repository address and commit in the translation line lead to the original header. If a gate flags another header line, the builder stops and asks the owner. No agent edits a check or an allowlist.

## Readings to take first

Readings are reported as numbers, with no pass mark.

1. A profile of today's step in Normal and Fitting on the 637-vertex and 6115-vertex pieces, as the baseline.
2. Once the pair search exists and before any force is added: which existing tests bring cloth within T of cloth. Each such test gets a line in the plan: keep, change or cut.
3. Once contact works: the same profile with contact, on a sheet over a cube corner, a piece on a piece, and a stack of five pieces. The owner gets these numbers before part 1 is called finished.

## Tests

Every scene test checks, after every step, that no cloth triangle crosses another among the pairs that are not marked. A scene that starts clean has no marked pair, so there the check covers all the cloth. The check is the start scan's own crossing test.

- A sheet dropped over a cube corner folds on itself, settles, and has no crossing. Normal and Fitting.
- A piece dropped on a piece lying on the floor lands on it, settles, and stays above it.
- A stack of five pieces settles and keeps its order.
- A cloth-to-cloth pin still holds, and the two cloths do not cross.
- A grab dragged toward another cloth does not pull through it. This is a test of the solver.
- Friction: a piece lying on cloth on a slope holds below the friction angle and slides above it.
- Resume: drape, write the document to the file format, read it back, start again. No pair is marked, and the drape stays settled.
- Bad start: two pieces in one plane, and a sheet folded through itself. The run goes on, positions stay finite, nothing panics.
- Flat cloth at the finest particle distance, in free fall: no contact pair is active.
- A scene with no cloth near cloth keeps the positions recorded before contact.
- The step's result is the same in pools of one, two and seven threads.

## Left to the builder

- The search structure for near pairs, and when it is rebuilt.
- How the matrix holds blocks for pairs that change every iteration, and what the preconditioner does with them.
- Whether friction is held from the start of the step or worked out each iteration.
- The size of the floor and of the swept check's margins, within the rules above.
- The iteration limit for Fitting and Animation while pairs are active.
- File and module names, under the one-header-per-file rule.
- Scene sizes and settle limits of the tests.

## When to come back to the owner

- Normal lags visibly or does not settle in the contact scenes even with a raised limit. The answer may be the reference's fractional clock, which changes the worker and the modes.
- One fast pair holds back the whole cloth often enough to show in the readings. The swept check scales the whole move, in the reference as well.
- A new dependency, a change to the simulation crate's public interface, or a gate that flags an upstream header.

## Changed during the build

The record of decisions above stands as the record of what was first approved. The parts below differ from it. The first row reverses the choice made under "The step"; the designer made that change under the owner's authority to approve designs.

| Part | First approved | Built | Reason |
|---|---|---|---|
| A cut step | Keeps the fixed step; a step cut short acts like extra damping. | A step whose first move is cut and that does not converge covers part of its time, after Ando 2024. Its velocity and clock use that part, and the next step adds the rest, up to one step. | Two pieces held together by one pin of 100,000 N/m rose 1,226 mm against a free pair in 200 Normal steps; with the change they end 6.1 mm from it. With 30 such pins they still end 49 mm from it after 60 steps (open bugs). The carried time keeps the clock close to the step count, so the worker and the modes work unchanged. |
| Linear solve | Not named. | Conjugate gradients deflated by the translations of each piece. | An unfinished solve left a net force on a piece. |
| Friction between cloths | The existing model where it fits. | The reference's quadratic model. | The existing model made strongly pinned cloth drift. |
| Cube drape test limits | The existing tests keep their limits. | The cloth over the cube's top may lie 12 mm from its resting height, up from 8 mm, in the solver tests, and 0.65 of the particle distance above it, up from 0.5, in the window test. | The folds at the cube's corners lift the cloth by an amount that changes with the way it lands: up to 10.2 mm over 15 runs in the solver tests' scene, and up to 18.0 mm at 30 mm particle distance over nine drop heights in the window test's. |
| Tolerances and limits | Normal 4 iterations; Fitting and Animation a higher limit while pairs are active. | Normal 4 iterations at 5e-3; Fitting and Animation 40 at 1e-6, pairs or not. | Some scenes did not settle at the earlier values. |
| Rest speed | The settle test unchanged. | Cloth counts as at rest below 4e-6 J/kg. | At half that, some drapes took longer than 10 s to go to sleep. It holds in every mode, so Fitting and Animation also stop at the higher speed. |
| Pins and the grab | Unchanged, apart from the side a pin to cloth aims for. | The grab's target is raised above the floor. The run's snapshot carries each pin's kept side, and the drawn pin places read it. | A grab could pull cloth through the floor; the designer made that change. The owner approved the pins' kept sides in the public interface. |
| A scene with no cloth near cloth | Behaves as before this work. | Steps as the same solver without contact does. | The tolerances, Fitting's iteration limit and the rest speed changed for every scene. |
| Nearest point on a triangle | The reference's rule. | The exact nearest point (Ericson, section 5.1.5). | The reference's rule gives a point too far away in some cases. The owner asked for more research, which supports the exact point; the designer kept it. |
| Search | Not named. | The pair search and the swept check share a candidate set, rebuilt when cloth leaves it. | The search cost more than the solve on some drapes. |
| Window test of a grab | Listed under tests. | Not built. | Too slow for the window tests' wait limits. |

## Documents this work updates

- The plan: the solver choice is made, and shapes that move during a run are listed under the avatar and animation milestone.
- The architecture document: the simulation section and the open choices name the chosen method.
- When part 1 is built: the history, the simulation skill, the README attribution and the provenance list.
