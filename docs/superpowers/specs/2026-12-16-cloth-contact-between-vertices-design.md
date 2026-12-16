# Cloth contact between vertices: design

## Intent

A solid must never show through the cloth draped on it. A pattern maker reads the drape by eye, so a corner poking through makes the drape look wrong even where its shape is right.

Two causes were measured.

1. **Contact acted on cloth vertices only.** No vertex was inside the cube, but the flat triangles between vertices cut its edges and corners. The first part of this design removes this cause and is built.
2. **A contact gives way under load, or traps the solid.** The penalty pushes back by stiffness times depth, and the stiffness follows the mass of one vertex. On a sharp tip with a fine mesh or a large cloth, the tip stays inside the cloth. The second part answers this cause. It is measured and not built: it needs a decision (see "Open decision").

## Goals

- At rest, no point of any cloth triangle is inside a solid.
- A drape still settles, so Simulate still goes to sleep. Part one as built misses this in Normal mode at 10 mm particle distance (see "Readings").

## Non-goals

- Cloth against cloth.
- Continuous collision detection. A fast cloth can still dip into a sharp tip for a few steps at impact.
- Solids that are not convex. Imported meshes are later work; the shortcut below does not hold for them.
- A crisper edge. The cloth rounds an edge by up to one triangle, and a smaller particle distance makes it crisper. The owner accepted this.

## Anti-goals

- A drape that jitters, or never settles, in exchange for an exact distance.
- New settings or switches for the user.

## Approaches

### Where contact acts

| Approach | Trade-off |
|---|---|
| **Deepest point of each mesh edge and triangle, on top of the vertices (picked by the owner)** | Keeps edges and corners out. Needs a small search per element, most of which a shortcut removes. |
| A finer mesh | Makes the fault smaller, never gone, and costs far more per step. |
| A larger gap | Hides the fault at one particle distance and lifts the whole cloth off the solid. |

One contact per triangle alone is not enough: a triangle lying flat on a box is not held by a single point (Pelletier-Guénette, Mercier-Aubin and Andrews 2025, who divide the triangle). Here each mesh edge gets a contact of its own instead.

### How a contact holds its load

| Approach | Trade-off |
|---|---|
| **A remembered push per contact (picked by the owner, to be measured first)** | Each contact keeps the force it gave and starts the next step with it, so at rest it carries its load at the right distance. One number per contact. |
| A stiffer contact | Only moves the limit, and makes the linear solve harder. |
| A hard constraint in the linear solve (Baraff and Witkin 1998) | Locks whole vertices, so it does not fit a contact inside an edge or triangle. |
| A barrier (Li et al. 2020; Ando 2024) | Needs continuous collision detection and a different step. |

## Part one: contacts inside edges and triangles (built)

All of it is inside `seamwright-sim`. No public interface, file format, command or setting changes.

- For each solid, each mesh edge and each triangle gets a contact at its deepest point when that point is deeper than the element's own boundary and within reach of the collision thickness. The floor is excluded: an element's deepest point against a plane is always a vertex.
- The deepest point is p = w1 x1 + w2 x2 (+ w3 x3). The penalty acts at p; vertex i takes the share wi of the force, and the matrix block (i, j) takes wi wj of the contact's 3 by 3 block. The pairs are in the solver's fixed matrix pattern.
- The contact's mass is the weighted sum of its vertices' masses, which sets its stiffness by the vertex rule. It takes the vertex rule for the target (the bounded push-out speed) and the lagged friction at p.
- The points are found again at every Newton iteration. Found once a step, the cloth dipped up to 2.0 mm into the cube at impact.
- **Edge search:** golden-section search. **Triangle search:** Frank-Wolfe steps from the centroid, each with a golden-section line search (Macklin et al. 2020, "Local Optimization for Robust Signed Distance Field Collision").
- **Shortcut for convex solids:** the distance to a convex solid is a convex function, so a point of an element from which the distance does not fall toward the element's other corners is its deepest point. It gave identical drapes with 16 times fewer distance evaluations.
- The search and the assembly of these contacts each have a scope timer.

## Part two: the remembered push (measured, not built)

- An augmented Lagrangian multiplier, kept from step to step as in Zheng, Luo and Li 2025 ("Robust and Efficient Penetration-Free Elastodynamics without Barriers") and in Giles, Diaz and Yuksel 2025 ("Augmented Vertex Block Descent").
- Each contact has a push L ≥ 0 in newtons, zero at first. During a step its force is max(0, L + k (t - d)), with k the stiffness, t the target distance and d the distance. After the step L becomes that force. At the start of the next step it is multiplied by 0.95. A contact that no longer exists loses its push.
- Friction takes its normal force from the push when there is one.
- It acts in every mode. It needs Normal mode at up to 4 Newton iterations (2 now) with the linear-solver tolerance kept at 1e-2.
- A variant that pushes only below a safe distance was measured and dropped: moving the cloth by 3 mm changed whether it settled and whether the cone tip stayed out.

## Readings

Distances are sampled inside every triangle; the target is 2 mm and a negative number is inside the solid. Cloth 500 mm square unless said, 1800 steps (7.5 s), one run per row. The rows come from a throwaway build of both parts, except where the built code is named.

Built code, 20 mm particle distance, Normal mode: over the cube the lowest point was 4.96 mm inside without the new contacts and is 1.95 mm outside with them, settled at step 1215; over the cone it was 9.64 mm inside and is 1.88 mm outside, settled at step 1077. A 1500 mm square over the cube and onto the floor rests 1.76 mm outside, settled at step 334; a 500 mm square rests 1.92 mm outside a sphere and 1.83 to 1.89 mm outside a capsule.

Step cost of the built code, scope timers, 1200 steps of the 500 mm square over the cube, median of 6 alternating rounds with other programs using 37 to 40 percent of the processors: 5.18 to 5.77 ms a step at 20 mm (11 percent more) and 27.3 to 28.4 ms at 10 mm (4 percent more).

**Does it settle, over the 200 mm cube, from four start positions 3 mm apart:**

| Particle distance | Vertices only, Normal | Part one, Normal | Part one, Normal at 4 iterations and tolerance 3e-2 |
|---|---|---|---|
| 20 mm | 4 of 4, rests 5.0 to 6.4 mm inside | 4 of 4, rests 1.7 to 1.9 mm outside | 4 of 4, 1.8 to 1.95 mm outside |
| 10 mm | 4 of 4, rests 2.0 to 2.7 mm inside | **1 of 4**, rests 1.1 to 1.5 mm outside | 4 of 4, 1.2 to 1.5 mm outside |

**Where it rests (mm), part one alone against both parts** (throwaway build in both columns; the built code rests within 0.2 mm of the first column where both were run; the large cloth ran with 4 iterations and tolerance 1e-2 in both columns):

| Case | Part one, Normal | Both parts, 4 iterations, tolerance 1e-2 |
|---|---|---|
| 1500 mm cloth over the cube and onto the floor, 20 mm | 1.67, settled at 334 | 1.60 to 1.85, settled at 303 |
| Sphere, radius 150 mm, 20 mm | 1.92, settled at 1031 | 1.98, settled at 549 |
| Capsule, radius 60 mm, 20 mm | 1.69, settled at 1042 | 1.99, settled at 1007 |
| Cone, 20 mm | 1.74 to 1.85, settled at 1077 | 1.99, settled at 850 |
| Cone, 10 mm, two start positions | **-1.23 and -2.41**, settled | 1.94 and 1.93, settled |
| 1000 mm cloth on a raised cone, 10 mm | **-9.4** | 1.77 to 1.81 (1200 steps, not settled) |
| Cube, 10 mm, two start positions | 1.18 settled, 1.50 not settled | 1.97 settled, **1.56 not settled** |
| Pulled 100 mm sideways over the cube, 20 mm | settles at 1542 | 1.89 to 2.00, **not settled** |

**At 5 mm particle distance** (the smallest allowed), part one alone in Normal: over the cube it rests 1.17 to 1.21 mm outside and settles at step 1707; over the cone the tip stays 1.7 mm inside. Neither way of the open decision was run there at its own settings. Both parts with tolerance 3e-2 (1200 steps) kept the cloth off the cone, settled, and did not settle over the cube.

Both parts together took 1.05 to 2.2 times the linear-solver iterations of part one alone in these rows (the large cloth on the cone is left out, since its two runs had other settings), 2.1 times for the 1500 mm cloth. Three existing drape tests failed with the push on and passed with it off: the sphere drape does not settle within 2400 steps, and in two cube drapes the top of the cloth stands 8.08 mm above its nominal height where the limit is 8 mm.

## Open decision

Normal mode changes once, after this choice, because the two ways need different settings. The time per step of either way is not measured; the counts below are solver work over 1800 steps against part one as built.

| Way | Gives | Costs |
|---|---|---|
| A. Part one with Normal at up to 4 iterations and tolerance 3e-2 | Every cube drape measured settles (8 of 8) | The tip of a cone still shows at 10 mm particle distance and under a large cloth. 0.7 to 1.05 times the linear-solver iterations and 1.0 to 1.4 times the Newton iterations on the cube |
| B. Both parts with Normal at up to 4 iterations and tolerance 1e-2 | Every case measured rests outside the solid, the large cloth on the cone included | One of 8 cube and cone drapes, and the pulled one, keep moving slightly and never sleep. 1.05 to 2.2 times the linear-solver iterations and up to 1.7 times the Newton iterations. The push acts in Fitting and Animation too, which the readings do not cover: there the sphere drape stops settling and the top of the cloth on the cube passes an existing 8 mm limit by 0.08 mm, and both have to be answered first |

## Tests

- The square over the cube and over the cone in Normal mode settles with no sampled point of a triangle inside the solid.
- The searches match a dense sampling for each solid kind, with and without the shortcut.
- An element contact's matrix blocks are the weighted blocks of its point.
- The drape, floor, pin and stepping tests pass.
