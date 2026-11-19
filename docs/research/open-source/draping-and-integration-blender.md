# Blender as a Reference for Cloth Draping and 2D/3D Pattern Integration

Research input for Seamwright milestone planning. Subject: what Blender's GPL source offers for
(a) simulating cloth draped on a body and (b) moving between flat pattern pieces and a 3D garment,
and what Seamwright would have to build that Blender does not provide.

## 0. Conventions, Scope and Licence

* **Reference tree.** A shallow clone of Blender `main` at commit `85bc19e656ff` (commit date
  2026-10-14). Paths are written `blender:<path>`, meaning `<clones>/blender/<path>`.
* **Evidence labels.** Every claim carries one of:
  * **READ** — taken from the cited source file (function or line range named).
  * **INFERRED** — my reasoning from what was read; alternatives not excluded. Treat as a
    hypothesis to verify before building on it.
  * **CITED** — a published work; "verified" means its bibliographic details were confirmed by a
    web search during this study; "UNVERIFIED" means I could not confirm it.
* **Scope.** Cloth simulation, collision, sewing, fabric parameters, UV
  parameterisation/packing, triangulation/remeshing, body deformation, CPU/GPU execution,
  extension points, and viewport display only where it affects cloth. Blender's renderers,
  drafting tools (Valentina/Seamly2D, studied elsewhere) and any proprietary garment software are
  out of scope.
* **Licence.** Blender's own source is `GPL-2.0-or-later` (SPDX header on every file read here,
  e.g. `blender:source/blender/blenkernel/intern/cloth.cc` line 1-3). Seamwright is
  `GPL-3.0-or-later`. "Or later" makes GPL-2.0+ code usable under GPL-3.0, so **porting or
  adapting Blender code into Seamwright is legally permitted**. Conditions: keep the original
  `SPDX-FileCopyrightText` notices (e.g. "Blender Authors", "2006 NaN Holding BV") on every file
  that contains ported code, add Seamwright's notice beside them, and record the source file in the
  ported file's header. Exceptions found during this study:
  * `blender:intern/slim/intern/{slim,cotmatrix,doublearea,edge_lengths,flip_avoiding_line_search}.*`
    are **MPL-2.0** (libigl-derived; copyright Michael Rabinovich 2016, Alec Jacobson 2013) — READ
    (SPDX headers). MPL-2.0 is GPL-compatible through its "Secondary License" clause unless the
    file is marked "Incompatible With Secondary Licenses"; none of these headers carry that mark
    (READ). Ported MPL files must stay MPL-licensed as files (file-level copyleft) inside the GPL
    work. INFERRED legal reading; confirm with the user before porting (see Questions).
  * `blender:extern/quadriflow` is **MIT** (READ, `README.blender`).
  * `blender:intern/cycles/kernel/closure/bsdf_sheen.h` is **Apache-2.0** (READ). Apache-2.0 is
    compatible with GPL-3.0 (not with GPL-2.0-only). Only relevant if a fabric sheen shader is
    ported.

---

## 1. Headline Findings

1. **Blender cloth is a Provot-style mass-spring network integrated with the Baraff-Witkin
   linearised implicit Euler step.** One sparse 3x3-block linear solve per substep, solved with a
   *filtered* conjugate gradient (constraint projection per Baraff-Witkin) that is effectively
   **unpreconditioned**, single precision, tolerance 0.01, max 100 iterations. READ:
   `blender:source/blender/simulation/intern/implicit_blender.cc` `cg_filtered`,
   `SIM_mass_spring_solve_velocities`.
2. **It is not a continuum (FEM) membrane.** Stiffness is per spring, isotropic, normalised by the
   mesh's average edge length; mass is **per vertex** ("Vertex Mass"), not areal density. So
   behaviour depends on mesh resolution and edge orientation, warp/weft anisotropy cannot be
   expressed, and nothing maps to measured fabric data. READ: `cloth_calc_spring_force` in
   `blender:source/blender/simulation/intern/SIM_mass_spring.cc`; `rna_cloth.cc` line 657-659.
3. **Units are not SI.** The time unit is the scene frame (`dt = 1/quality`, scaled by the frame
   delta), and gravity is multiplied by `0.001`. Presets ("Cotton", "Denim", …) are tuned
   numbers, not physical properties. READ: `do_init_cloth` (`cloth.cc`), `cloth_calc_force`
   (`SIM_mass_spring.cc`), `BKE_ptcache_id_time` (`pointcache.cc`).
4. **The default ("angular") bending model contributes forces but no Jacobian.** It is integrated
   explicitly inside an implicit solver, which is why stiff materials need many substeps (the
   Leather preset uses quality 15). READ: `SIM_mass_spring_force_spring_angular` adds only to `F`.
5. **Collision is discrete, impulse-based and post-solve; there is no continuous collision
   detection.** The `COLLISION_IN_FUTURE` flag is declared and tested but never set; the El Topo
   hook is a dead `#ifdef`. Tunnelling, especially through thin colliders and under fast motion or
   strong sewing, is the dominant quality limit; there is no intersection-recovery
   ("untangling") pass. READ: `blender:source/blender/blenkernel/intern/collision.cc`.
6. **Sewing is "loose edges become zero-rest-length springs".** The force is clamped by
   `sewing_force_max`. There is no ramping, no seam-line correspondence, and no welding after
   closure. The seams must be modelled as extra edges inside the *same* mesh. It works for simple
   garments set up by hand. It has no notion of pattern pieces, seam lengths or seam allowances.
   READ: `cloth_build_springs` (`cloth.cc`), `cloth_calc_spring_force`.
7. **The rest-shape-key mechanism is the most garment-relevant idea in the cloth code.** Rest
   lengths *and* rest dihedral angles are taken from a separate shape (e.g. the flat pattern),
   while the simulation starts from another (e.g. pieces placed around the body). This is how a
   flat pattern drapes with correct metric and flat rest curvature. READ: `cloth_from_object`,
   `cloth_spring_angle` (uses `xrest`).
8. **The UV parameterisation stack is the strongest PORT candidate.** It has ABF++ with
   simplification, LSCM, Sander-tensor stretch minimisation, SLIM (symmetric Dirichlet), pinning,
   seams, and three packers. It serves 3D→2D flattening directly. But conformal and angle-based
   maps do not preserve lengths, and a pattern needs near-isometry, darts and seam-length matching.
   READ: `blender:source/blender/geometry/intern/uv_parametrizer.cc`, `uv_pack.cc`,
   `blender:intern/slim/`.
9. **Meshing: Blender has an exact-arithmetic constrained Delaunay triangulation but no quality
   refinement** (no Steiner points, no angle bound). A garment piece mesher must add Delaunay
   refinement or isotropic remeshing that conforms to seams, notches and grainline. READ:
   `blender:source/blender/blenlib/BLI_delaunay_2d.hh`, `delaunay_2d.cc`.
10. **Execution is CPU-only, with little parallelism; extension points are compile-time.** The
    solver runs one matrix-vector product as 2 parallel tasks above 1024 vertices; dot products
    are serial for determinism. Collision narrow-phase is a parallel range. Modifier types are a
    static table, and geometry nodes have no cloth solver node. Seamwright should not copy this
    architecture: a WGPU-compute per-vertex solver and a plugin trait for forces, constraints and
    colliders fit its goals better. READ: `implicit_blender.cc` `mul_bfmatrix_lfvector`,
    `dot_lfvector`; `blender:source/blender/modifiers/intern/MOD_util.cc` `INIT_TYPE`.

---

## 2. Cloth Simulation Core

### 2.1 File catalogue

| File | Lines | Role | Evidence |
|---|---:|---|---|
| `blender:source/blender/blenkernel/intern/cloth.cc` | 1919 | Modifier entry, cache, cloth/spring construction, vertex-group weights, BVH build | READ |
| `blender:source/blender/blenkernel/BKE_cloth.hh` | 247 | `Cloth`, `ClothVertex`, `ClothSpring`, spring-type and vertex-flag enums | READ |
| `blender:source/blender/makesdna/DNA_cloth_types.h` | 252 | Persisted settings `ClothSimSettings`, `ClothCollSettings` with defaults | READ |
| `blender:source/blender/simulation/intern/SIM_mass_spring.cc` | 1366 | Solver driver: force assembly, substep loop, collision hand-off, pressure | READ |
| `blender:source/blender/simulation/intern/implicit_blender.cc` | 2345 | Active solver: block-sparse matrices, filtered CG, force/Jacobian kernels | READ |
| `blender:source/blender/simulation/intern/implicit_eigen.cc` | 1484 | Alternative Eigen solver (diagonal-preconditioned constrained CG); **compiled out** | READ (`implicit.h`: `IMPLICIT_SOLVER_BLENDER` defined, `IMPLICIT_SOLVER_EIGEN` commented) |
| `blender:source/blender/simulation/intern/ConstrainedConjugateGradient.h` | 318 | Eigen template for the alternative solver | READ |
| `blender:source/blender/simulation/intern/hair_volume.cc` | 1262 | Hair continuum (voxel) step; hair only | READ (header cites) |
| `blender:source/blender/blenkernel/intern/collision.cc` | 1752 | Cloth/collider and self collision detection and impulse response | READ |
| `blender:source/blender/modifiers/intern/MOD_cloth.cc` | 306 | Cloth modifier type (`deform_verts`) | READ |
| `blender:source/blender/makesrna/intern/rna_cloth.cc` | — | UI names, ranges, descriptions | READ (parts) |
| `blender:scripts/presets/cloth/*.py` | 5 files | Cotton, Denim, Leather, Rubber, Silk presets | READ |
| `blender:source/blender/editors/sculpt_paint/mesh/sculpt_cloth.cc` | 2589 | Separate interactive cloth *sculpt brush* solver (Verlet + position constraints) | READ (parts) |

### 2.2 Data model (READ: `BKE_cloth.hh`)

* `Cloth`: array of `ClothVertex`, a **linked list** (`LinkNode`) of `ClothSpring`, triangle
  index array `vert_tris`, two BVH trees (`bvhtree`, `bvhselftree`), the `Implicit_Data` solver
  state, an `edgeset` of vertex pairs excluded from self-collision, and `sew_edge_graph` (sewn
  vertex pairs).
* `ClothVertex` carries 3 vertex flags (`PINNED`, `NOSELFCOLL`, `NOOBJCOLL`), position sets `x`,
  `xold`, `xconst` (pin target), `tx`/`txold`/`tv` (substep temporaries), `xrest` (rest pose),
  `mass`, `goal` (pin weight), per-vertex stiffness scalars from vertex groups (`struct_stiff`,
  `shear_stiff`, `bend_stiff`, `internal_stiff`), `shrink_factor` and `pressure_factor`.
* `ClothSpring` has 7 type bits (`STRUCTURAL`, `SHEAR`, `BENDING`, `GOAL`, `SEWING`,
  `BENDING_HAIR`, `INTERNAL`), endpoints `ij`/`kl`, and the two adjacent polygons `pa`/`pb` for
  angular bending. It also holds `restlen`, `restang`, and the weight-derived `lin_stiffness` and
  `ang_stiffness`.
* A comment above `struct Cloth` still refers to "the assumed rectangular ordered grid for which
  the original paper is written"; the code itself works on arbitrary mesh connectivity. READ.

**Seamwright note (INFERRED):** the spring list, per-vertex weight copies and pointer-based polygon
arrays are not a good layout to copy. A struct-of-arrays layout (positions, velocities, rest
data; element arrays for triangles, hinges and seam pairs) suits both the CPU and WGPU storage
buffers.

### 2.3 Spring construction (READ: `cloth_build_springs`, `cloth_add_shear_bend_spring`, `cloth.cc`)

| Spring | Built from | Rest value | Stiffness source |
|---|---|---|---|
| Structural | every mesh edge | `|xrest_i − xrest_j|` × shrink factor | `tension`/`compression` (+ vertex-group interpolation to `*_max`) |
| Sewing | every **loose** edge (an edge in no face), when `use_sewing_springs` is on | **0** | `tension`, force clamped by `sewing_force_max` |
| Shear | diagonals of polygons with more than 3 sides (triangles get none: "already have shear springs due to structural geometry") | rest diagonal length | `shear` |
| Bending, angular (default) | each edge shared by exactly 2 faces; removed if a 3rd face appears | rest dihedral angle from `xrest` | `bending` (scaled by `restlen × 0.1`) |
| Bending, linear | 2-ring vertex pairs | rest distance | `bending`, Choi-Ko buckling force |
| Internal | ray cast inward from each vertex along the negated normal (random jitter up to `internal_spring_max_diversion`) to the opposite wall | rest distance | `internal_tension/compression` |
| Goal (pin) | per vertex with weight in the pin group | animated target `xconst` | `goalspring × goal / avg_spring_len` |

* Pinning: the pin-group weight is raised to the 4th power (`pow4f`). At ≥ 0.999 the vertex
  becomes hard-pinned (velocity constraint), and below that it is a soft goal spring. READ:
  `cloth_apply_vgroup`.
* Shrinking: `shrink_min`/`shrink_max` with a shrink vertex group scale every rest length. This
  is a crude global "ease/negative ease" control. READ: `cloth_shrink_factor`.
* Dynamic base mesh (`use_dynamic_mesh`): rest positions are re-read every frame from the
  evaluated mesh, so rest lengths and angles follow upstream modifiers (e.g. shape keys). READ:
  `cloth_update_verts`, `cloth_update_spring_lengths`.
* **Rest shape key** (`rest_shape_key`): `xrest` comes from a chosen shape key, not from the
  current positions. Rest lengths and rest bending angles therefore come from a different shape
  than the starting pose. READ: `cloth_from_object` (lines with `shapekey_rest`),
  `cloth_spring_angle`.

### 2.4 Force model (READ: `cloth_calc_force`, `cloth_calc_spring_force` in `SIM_mass_spring.cc`; kernels in `implicit_blender.cc`)

| Force | Kernel | Jacobians supplied | Notes |
|---|---|---|---|
| Gravity | `SIM_mass_spring_force_gravity` | none needed | `scene gravity × 0.001 × effector weight` |
| Air drag | `SIM_mass_spring_force_drag` | dF/dv = −drag·I | `drag = air_damping × 0.01`, isotropic (not normal-dependent) |
| Structural tension | `SIM_mass_spring_force_spring_linear` | dF/dx, dF/dv | `k = scaled_tension / avg_spring_len`; zero force and Jacobian when slack unless compression is resisted |
| Structural compression | same, "new_compress" branch | dF/dx via `fbstar_jacobi` | Uses the Choi-Ko buckling polynomial `fb()` (comment: "based on the Choi and Ko bending model, which works surprisingly well for compression") |
| Shear | `..._spring_linear` | dF/dx, dF/dv | tension-only |
| Bending (linear model) | `SIM_mass_spring_force_spring_bending` | dF/dx, **no damping Jacobian** ("XXX damping not supported") | Choi-Ko post-buckling response |
| Bending (angular model, default) | `SIM_mass_spring_force_spring_angular` | **none** | Torque from dihedral angle − rest angle, distributed over polygon vertices; explicit |
| Spring damping | inside spring kernels | dF/dv = −c·d dᵀ | Damping along the spring direction only |
| Goal/pin | `SIM_mass_spring_force_spring_goal` | yes | soft pin |
| Pressure | `SIM_mass_spring_force_pressure` | **none** | `p = (V₀/V − 1 + uniform) × factor`, clamped at `|uniform| + 200`; optional hydrostatic gradient using a smoothed average acceleration. Requires a closed volume. |
| Wind/effectors | `SIM_mass_spring_force_face_wind`, `..._face_extern` | none ("does not support force jacobians yet") | per-face, area-weighted |

Mechanically important details:

* `dfdx_spring` uses `L/length` without the `min(1, L/length)` clamp shown in its own comment.
  When a spring is compressed (only reached with `resist_compress`), the stiffness matrix can stop
  being positive-definite. READ; consequence INFERRED.
* Tension springs give **zero** Jacobian when slack. A freshly placed, slack garment is therefore
  "unconstrained at the start of simulation" (code comment). READ.
* All per-type stiffnesses are divided by the mesh-wide `avg_spring_len`, not by each spring's
  own rest length, so meshes with mixed edge lengths have spatially varying effective stiffness.
  READ (formula); effect INFERRED.

### 2.5 Integration scheme and linear solver

* **Scheme:** one Newton step of backward Euler (the Baraff-Witkin "large steps" formulation),
  solved for the velocity change: `(M − h·∂f/∂v − h²·∂f/∂x)·Δv = h·(f + h·∂f/∂x·v)`. READ:
  `SIM_mass_spring_solve_velocities` builds `A = M − dt·dFdV − dt²·dFdX` and
  `B = dt·F + dt²·dFdX·V`.
* **Constraints:** pinned vertices use the Baraff-Witkin filter matrix `S` (0, 1 or 2 free DOF
  per vertex; API `SIM_mass_spring_add_constraint_ndof0/1/2`). Cloth currently uses only ndof0
  (fully pinned). READ: `cloth_setup_constraints` (comment cites "Large Steps in Cloth Simulation
  (SIGGRAPH 1998)").
* **Linear solver:** `cg_filtered`. The comment says `c = filter(P^-1 * r)`, but the code copies
  `r`, so the preconditioner is the identity. A block-Jacobi version (`cg_filtered_pre`,
  `BuildPPinv`) sits inside `#if 0`. Settings: `conjgrad_epsilon = 0.01` (relative residual),
  `conjgrad_looplimit = 100`, float32 accumulators. Non-convergence is recorded in
  `ClothSolverResult` but the step proceeds anyway. READ.
* **Matrix storage:** a custom symmetric block format (`fmatrix3x3` array: diagonal blocks, then
  one off-diagonal block per spring). READ: `create_bfmatrix`, `mul_bfmatrix_lfvector`.
* **Root frame:** `CLOTH_ROOT_FRAME` enables a per-vertex local transform (`tfm`) used by hair.
  READ (`implicit.h`).

### 2.6 Time stepping and the frame loop (READ: `clothModifier_do`, `do_step_cloth`, `SIM_cloth_solve`)

1. Per frame: read cache, or simulate. The pin targets `xconst` come from the *evaluated* input
   mesh, so upstream modifiers (armature, shape keys) drive the pins.
2. Vertex-group weights and rest lengths are refreshed if dynamic.
3. Substep loop `while (step < timescale)`, with `dt = timescale / quality`:
   clear forces → `cloth_calc_force` → `solve_velocities` (CG) → `cloth_solve_collisions` →
   `solve_positions` (`x += v·dt`) → re-impose pinned positions by interpolating
   `xold → xconst`.
4. Results are written to the point cache (`BKE_ptcache_write`).

* **Substeps** = "Quality" (`stepsPerFrame`, default 5, UI range 1-80). READ (`rna_cloth.cc`).
* **Collision substeps**: `collision_quality` (`loop_count`, default 2) iterations of
  detect-then-resolve inside each substep. READ.
* **Time unit = scene frame.** `timescale` comes from `BKE_ptcache_id_time` as `ctime(cfra+1) −
  ctime(cfra)`, which is ≈ 1 frame, not seconds. So changing the scene frame rate changes
  physical behaviour, and results do not transfer between frame rates. READ (formula); behaviour
  consequence INFERRED.

### 2.7 Parameters and presets (READ: `DNA_cloth_types.h`, `scripts/presets/cloth/*.py`)

| Preset | Quality | Vertex mass | Tension = Compression = Shear | Bending | Damping (t/c/s) | Air |
|---|---:|---:|---:|---:|---:|---:|
| Cotton | 5 | 0.3 | 15 | 0.5 | 5 | 1 |
| Denim | 12 | 1 | 40 | 10 | 25 | 1 |
| Leather | 15 | 0.4 | 80 | 150 | 25 | 1 |
| Rubber | 7 | 3 | 15 | 25 | 25 | 1 |
| Silk | 5 | 0.15 | 5 | 0.05 | 0 | 1 |

Collision defaults: `distance_min` 0.015, `self_distance_min` 0.015, friction 5, self friction 5,
collision quality 2. The self-collision distance UI range is 0.001-0.1. READ (DNA defaults, RNA
ranges).

INFERRED: every preset sets tension = compression = shear. The model has no separate warp, weft
and bias moduli and no nonlinear (toe/biphasic) stress-strain curve, so presets differ only in
scalar magnitudes.

### 2.8 Known numerical limits

| Limit | Mechanism in code | Evidence |
|---|---|---|
| Over-stretching under load ("rubbery" cloth) | Linear springs, single Newton step, CG stopped at 1% residual / 100 iterations, no strain limiting; Provot-style post-step correction exists only as `cloth_calc_helper_forces`, marked `UNUSED_FUNCTION` | READ |
| Stiff bending needs many substeps | Angular bending has no Jacobian (explicit) | READ; INFERRED effect |
| Resolution dependence | Per-vertex mass, stiffness ÷ average edge length | READ; INFERRED effect |
| Tunnelling | Discrete proximity only; no CCD; collider swept positions available but cloth BVH updated with `moving=false` | READ (`cloth_bvh_collision`, `bvhtree_update_from_cloth`) |
| Sewing tunnelling | Large initial seam gaps; mitigated only by the force clamp (`TODO: verify, half verified`) | READ |
| Stability | Unconditionally stable for the linear springs only; the compression branch can lose definiteness (2.4); unpreconditioned CG converges slowly on ill-conditioned (stiff, fine) meshes | READ + INFERRED |
| Determinism | `dot_lfvector` is kept serial ("disabled due to non-deterministic behavior") | READ |
| Tearing | Not implemented: the DNA flag and `maxspringlen` exist, but both the RNA properties (`tearing`, `max_spring_extensions`) and the cut logic are inside `#if 0` ("unused still") | READ (`rna_cloth.cc`, `implicit_blender.cc` `spring_length`) |

### 2.9 Papers the code implements or names

| Work | Where named | Status |
|---|---|---|
| X. Provot, "Deformation Constraints in a Mass-Spring Model to Describe Rigid Cloth Behavior", Graphics Interface 1995 | `DNA_cloth_types.h` struct comment | CITED (well-known; bibliographic details from memory, not web-verified) |
| D. Baraff, A. Witkin, "Large Steps in Cloth Simulation", SIGGRAPH 1998 | `SIM_mass_spring.cc` `cloth_setup_constraints`; hair bending in `implicit_blender.cc` | CITED (canonical) |
| K.-J. Choi, H.-S. Ko, "Stable but Responsive Cloth", ACM TOG 21(3), SIGGRAPH 2002, pp. 604-611 | `implicit_blender.cc` (comment says "2005" — the code comment's year is wrong) | CITED, verified |
| U. Ascher, E. Boxerman, "On the modified conjugate gradient method in cloth simulation" (code says "Ascher & Boxman, p.21") | `implicit_eigen.cc` | CITED, UNVERIFIED (title and year not confirmed in this study) |
| Petrovic, Henne, Anderson, Pixar Tech Memo 06-08; McAdams, Selle et al. 2009 | `hair_volume.cc` header | hair only; not pursued |

---

## 3. Seams and Sewing

### 3.1 How Blender sews (READ)

* **Representation.** A seam is a **loose edge** (an edge with no faces) connecting a vertex on
  one panel to its partner on another, inside the *same* mesh object. With `use_sewing_springs`
  enabled, every loose edge becomes a `CLOTH_SPRING_TYPE_SEWING` spring with
  `restlen = 0`, `lin_stiffness = 1`. The vertex pair is added to `sew_edge_graph`.
  (`cloth_build_springs`.)
* **Force.** Sewing springs use the tension stiffness and tension damping, with the force
  magnitude clamped at `sewing_force_max` "so we don't get tunneling through collision objects".
  The source marks this "TODO: verify, half verified". (`cloth_calc_spring_force`.)
* **Ramping.** None. The clamp is constant; there is no schedule over time and no
  distance-dependent rest length.
* **Closure.** None. Sewing springs persist at rest length 0. Seam vertices are never merged, so
  a sewn seam is a zero-length spring under permanent tension. Its stiffness is the fabric
  tension, so the seam can gape under load. INFERRED from the absence of any weld step.
* **Self-collision interaction.** Triangle pairs that share a vertex, or that have any vertex pair
  in `sew_edge_graph`, are skipped by self-collision so sewn panels do not repel each other.
  (`cloth_bvh_selfcollision_is_active`.)
* **Shrink interaction.** Sewing springs are excluded from shrink scaling and from the average
  spring length (`cloth_update_spring_lengths`).

### 3.2 Fit for garments (honest assessment, INFERRED unless marked)

| Need | Blender | Gap |
|---|---|---|
| Seam = correspondence between two **curves** of possibly different length (ease, gathering) | One spring per manually drawn vertex pair | Needs seam-length parameterisation and resampling of both sides to matching vertex counts, or a point-to-segment seam constraint |
| Automatic placement of flat pieces around the body | None; the user places pieces in 3D by hand | Arrangement points / bounding-cylinder placement needed (§10) |
| Seam closes and becomes part of the surface | Never welds | Merge vertices after closure, or a hard (constraint) seam |
| Stable pulling from far apart | Constant clamp only; tunnelling risk acknowledged in code | Ramped rest length or stiffness, CCD during sewing, staged sewing |
| Seam allowance, fold direction, topstitch stiffness | None | Per-seam bending stiffness and fold angle |
| Multi-layer seams (3+ pieces at one seam) | Possible with extra loose edges | Needs explicit topology |
| Piece identity, grain direction | None (mesh-first) | Required for anisotropy and pattern feedback |

Verdict: Blender's sewing mechanism is a **proof of concept that a zero-length-spring seam plus
rest-shape metric is enough to close a garment**. It is not a piece/seam model. Seamwright should
take the *idea* (sewing as a constraint whose target distance ramps to zero), not the
loose-edge representation.

### 3.3 Rest-shape-key draping recipe (READ mechanism; workflow INFERRED)

What Blender can do with existing features, and which a Seamwright MVP could reproduce:

1. Mesh all pieces flat (shape key "Basis" = flat pattern laid out in a plane).
2. Create a shape key "Placed" in which each piece is bent or translated to surround the body.
3. Add loose edges for each seam vertex pair.
4. Set `rest_shape_key = Basis` so rest lengths are the pattern's metric and rest dihedral angles
   are 0 (flat cloth). Simulate from "Placed" with sewing on and the body as a collider.

This is the closest open-source analogue to CLO-style draping inside Blender. Its weaknesses are
the hand-made placement and seam pairing, plus §2.8 and §4.

---

## 4. Collision

### 4.1 Structure (READ: `collision.cc`, `cloth.cc` BVH section, `MOD_collision.cc`, `BLI_kdopbvh.cc`)

* **Broad phase:** k-DOP BVH (`BLI_bvhtree_new(n, epsilon, 4, 26)`: tree order 4, 26-DOP)
  built over triangles of the cloth and of each collider. The cloth tree is refitted each substep
  with **current positions only** (`bvhtree_update_from_cloth(clmd, false, …)`). Collider trees
  are refitted with swept boxes (`moving_bvh=true` in `MOD_collision.cc`). Inflation epsilon =
  cloth `distance_min` or collider `thickness_outer`.
* **Narrow phase:** triangle-triangle closest-point/intersection
  (`compute_collision_point_tri_tri`, `compute_collision_point_edge_tri`) at the *end-of-substep*
  positions `tx`. Optional single-sided mode (`use_culling`) and "override normals"
  (`use_normal`) per collider. Runs as `BLI_task_parallel_range` over overlap pairs.
* **Response:** velocity impulses per contact, distributed by barycentric weight
  (`cloth_collision_response_static`):
  * inelastic normal impulse `magrelVel / 1.5`;
  * Coulomb-like friction capped by the tangential velocity, coefficient = collider
    `cloth_friction × 0.01`;
  * repulsion proportional to penetration of the thickness band `d = min_distance − distance`
    (with `min_distance = (ε_cloth + ε_collider) × 8/9`), clamped to 5× the normal impulse;
  * optional impulse clamp (`impulse_clamp`).
  Impulses are averaged over `impulse_count` and added to velocity. The detect-resolve loop then
  repeats up to `collision_quality` times.
* **Self-collision:** the same narrow phase between cloth triangles, excluding adjacent triangles,
  sewn pairs, `NOSELFCOLL` vertices and pinned-pinned pairs. Has its own friction, distance and
  clamp.
* **Continuous detection:** **absent.** `COLLISION_IN_FUTURE` is never set. `WITH_ELTOPO` (an
  external CCD/topology library hook) appears only as an `#ifdef` and in no CMake file. READ
  (grep of the whole tree).
* **Pinning/groups:** vertex groups exclude vertices from object (`vertex_group_object_collisions`)
  or self collision; `collision_collection` restricts colliders.

### 4.2 Relation to literature (INFERRED)

The response — velocity-level impulses, thickness-band repulsion proportional to overlap, friction
capped by tangential speed, barycentric distribution, a fixed number of passes — resembles the
proximity part of Bridson, Fedkiw, Anderson 2002 without that paper's CCD pass or rigid impact
zones. The code does not cite it. The `/1.5` divisor matches no formula I could identify.

### 4.3 What limits garment quality (INFERRED from READ mechanisms)

1. No CCD → cloth passes through thin colliders (fingers, collars) and through itself at high
   relative speeds or with large substeps.
2. No global intersection recovery → once layers interpenetrate they stay tangled. The discrete
   proximity test cannot tell which side is "outside". Remedies: Baraff, Witkin, Kass 2003;
   Volino & Magnenat-Thalmann 2006.
3. Collision is applied after the implicit solve as a velocity correction, not inside the solve,
   so contact forces and internal forces fight each other across substeps (jitter at rest on a
   body).
4. Friction is an impulse heuristic with coefficients scaled by 0.01; it is not a measured
   friction coefficient (§5).
5. Thickness is a scalar per object, not a per-fabric thickness. Multi-layer garments therefore
   need hand-tuned distances.

---

## 5. Fabric Properties vs Measured Data

### 5.1 What Blender parameterises (READ)

Vertex mass; tension, compression, shear and bending scalars (+ `*_max` for vertex-group
interpolation); per-type damping; air damping; internal springs; pressure; shrink; collision
distance, friction and clamp.

### 5.2 Gaps against real fabric data (INFERRED)

| Physical property | Measured by (standard practice) | Blender | Gap |
|---|---|---|---|
| Areal density (g/m²) | weighing | per-vertex mass | Needs mass lumping from triangle area × density |
| Tensile, warp vs weft, nonlinear (toe region) | KES-FB1, FAST-3 | one isotropic linear scalar | Needs anisotropic, piecewise-nonlinear membrane (StVK/orthotropic + data-driven curves) |
| Shear rigidity / hysteresis | KES-FB1, FAST-3 | one scalar | Needs shear modulus in the material frame aligned to the grainline |
| Bending rigidity, warp vs weft | KES-FB2, FAST-2 (bending length) | one scalar, explicit | Needs anisotropic, resolution-independent discrete-shell bending with a correct Jacobian |
| Thickness / compression | KES-FB3, FAST-1 | collision distance | Needs per-material thickness for layering and rendering |
| Friction (cloth-body, cloth-cloth) | KES-FB4 surface | impulse heuristic ×0.01 | Coulomb coefficient in a solver that handles friction |
| Damping / hysteresis | KES hysteresis values | ad hoc damping | Rayleigh or hysteresis model |

Literature that closes these gaps (see §10 for full citations): Kawabata (KES), Minazio 1995
(FAST, verified), Wang, Ramamoorthi, O'Brien 2011 (data-driven anisotropic, nonlinear models from
measurements), Miguel et al. 2012 (parameter estimation), Volino, Magnenat-Thalmann, Faure 2009
(nonlinear tensile stiffness), and Etzmuss et al. 2003 (FEM orthotropic membrane).

---

## 6. 2D↔3D Mapping: UV Parameterisation and Packing

### 6.1 Catalogue (READ)

| File | Lines | Contents |
|---|---:|---|
| `blender:source/blender/geometry/intern/uv_parametrizer.cc` | 5484 | Half-edge chart structure (`PVert/PEdge/PFace/PChart`), seams, chart splitting, hole filling, ABF/ABF++, LSCM, mesh simplification for ABF, stretch minimisation, SLIM bridge, pin handling, average-island-scale, minimum-area rotation |
| `blender:source/blender/geometry/GEO_uv_parametrizer.hh` | 209 | Public API (`uv_parametrizer_face_add`, `…_edge_set_seam`, `…_lscm_begin/solve/end`, `…_stretch_*`, `…_slim_*`, `…_pack`, `…_average`) |
| `blender:source/blender/geometry/intern/uv_pack.cc` | 2492 | Island packing: "Alpaca" L-packer (with/without rotation), `BLI_box_pack_2d`, optimal small-N tables, an xatlas-style occupancy-bitmap packer for irregular shapes, locked and pinned islands, margins |
| `blender:intern/slim/` | — | SLIM solver (libigl-derived, MPL-2.0) plus Blender glue (GPL) |
| `blender:intern/eigen/intern/linear_solver.cc` | — | `EIG_linear_solver_*`: least-squares via Eigen `SparseLU` used by LSCM |
| `blender:source/blender/editors/uvedit/uvedit_unwrap_ops.cc` | — | Operators: methods Angle Based / Conformal / Minimum Stretch (SLIM); falls back to conformal without SLIM |
| `blender:source/blender/nodes/geometry/nodes/node_geo_uv_unwrap.cc`, `node_geo_uv_pack_islands.cc` | — | Same algorithms as geometry nodes (seam taken from a boolean edge field) |
| `blender:source/blender/draw/intern/mesh_extractors/extract_mesh_vbo_edituv_stretch_angle.cc` (+ area) | — | Viewport overlays of UV angle/area distortion |

### 6.2 Algorithms (READ; citations CITED)

| Algorithm | Function(s) | Notes |
|---|---|---|
| ABF / ABF++ | `p_chart_abf_solve`, `p_abf_*`; `ABF_MAX_ITER 20` | Newton on angles with ABF++ matrix reduction; falls back to LSCM on failure ("ABF solving failed: falling back to LSCM") |
| Simplification before ABF | `p_chart_simplify_compute`, `p_collapse_allowed_geometric` (comments: "ABF criterion 1", "HLSCM criterion", "ABF++ criterion 2"), `p_chart_complexify` | Edge-collapse hierarchy, then re-insertion with harmonic weights |
| LSCM | `p_chart_lscm_solve` | Two pinned vertices (auto-picked by symmetry or extrema) or user pins; uses ABF angles when available ("Use abf angles if present") |
| Stretch minimisation | `p_chart_stretch_minimize`, `p_face_stretch` ("Sander Tensor") | Random-order per-vertex binary search on the L2 stretch metric; boundary pinned; flipped faces penalised 1e8 |
| SLIM | `uv_parametrizer_slim_*`, `intern/slim` | Energy hard-set to `SYMMETRIC_DIRICHLET`; soft pin penalty; flip-avoiding line search (Smith & Schaefer 2015); live-unwrap iteration API |
| Packing | `pack_islands_*`, `pack_island_xatlas` | xatlas-inspired ("Loosely based on the 'xatlas' code by Jonathan Young") |

### 6.3 Using it in both directions (INFERRED)

**3D → 2D (flatten a draped or sculpted garment into patterns).** Directly applicable:
* Seams in the 3D mesh = piece boundaries; chart splitting = pieces.
* SLIM symmetric Dirichlet penalises both stretch and compression, which is closer to what
  cloth needs than conformal LSCM. But it still minimises a *geometric* distortion, not fabric
  strain energy under the fabric's anisotropic stiffness. Garment flattening literature (Wang,
  Smith, Yuen 2002; McCartney, Hinds, Seow 1999) uses energy or spring models plus dart/gusset
  insertion where distortion exceeds tolerance.
* Required additions: matching lengths of paired seam boundaries (a seam-length constraint across
  charts), straight-grain alignment (a rotation constraint per chart), dart/slit insertion at
  high-strain regions, and preserved notches and landmarks.
* The stretch overlays map directly onto a "flattening strain map".

**2D → 3D (map flat pieces onto an avatar).** Only partially applicable:
* The parameterisation gives a bijection `chart ↔ surface region`. Its inverse can place a
  piece's *initial* 3D position on a body-proxy surface (e.g. a cylinder around a limb, or a
  region of the avatar). This is an initialisation for simulation, not a drape: the real 3D
  shape comes from simulation with the flat metric as rest state (§3.3).
* The packer is relevant to marker making (nesting pieces on fabric width), not to draping.
  Industrial marker making needs grain constraints (rotation 0°/180° only), fabric width and
  irregular nesting. The xatlas-style bitmap packer is a starting point; the Alpaca/box packers
  are AABB-only.

**The central mismatch.** Blender is *mesh-first*: a mesh exists, then seams cut it into charts,
and the charts receive UVs. A pattern tool is *piece/seam-first*: piece outlines (curves with
notches, grainline, seam allowance) exist, meshes are generated from them, and seams are
relations between outline segments. Seamwright must keep the piece model authoritative and treat
the simulation mesh as a derived, regenerable artefact with a stable map back to piece
coordinates. Blender's UV code works inside such a pipeline: it runs on the derived mesh, and its
results are lifted back to piece curves. It cannot be the data model.

---

## 7. Mesh Generation for Pattern Pieces

### 7.1 What Blender has (READ)

| Component | File | Notes |
|---|---|---|
| Constrained Delaunay triangulation | `blender:source/blender/blenlib/BLI_delaunay_2d.hh`, `intern/delaunay_2d.cc` (3416 lines) | Incremental; inputs are points, edges and faces; output modes include `CDT_INSIDE_WITH_HOLES` (even-odd and non-zero winding) and `CDT_CONSTRAINTS_VALID_BMESH`; detects intersections of input edges; templated over `double` or exact `mpq_class` (GMP rationals) with "fat coordinate" filtering. **No refinement**: no Steiner insertion and no minimum-angle or maximum-area control (grep for refine/Steiner/Ruppert/Chew found nothing). |
| Ear-clipping polygon fill | `blenlib/intern/polyfill_2d.cc`, `polyfill_2d_beautify.cc` | Single boundary; holes only as key-holes; beautify = edge flips |
| Mesh triangulate | `geometry/intern/mesh_triangulate.cc`, `node_geo_triangulate.cc` | Quad/n-gon to triangle split, with "beauty" option |
| Quad remesh | `blender:extern/quadriflow` (MIT) via `intern/quadriflow` | Field-aligned quad remeshing of a *3D* surface |
| Voxel remesh | `blenkernel/intern/mesh_remesh_voxel.cc` (OpenVDB) | Closed volumes; useless for open cloth |
| Adaptive split/collapse | `blenkernel/intern/pbvh_bmesh.cc` (dyntopo) | Long-edge split / short-edge collapse queues with a detail size; sculpt only |
| Data structures | `Mesh` (struct-of-arrays: positions, `int2` edges, face offsets, corner verts/edges, generic attributes, e.g. the boolean edge attribute `uv_seam`); `BMesh` (`blender:source/blender/bmesh/`, pointer-linked radial-edge structure for editing) | Cloth consumes `Mesh`, not `BMesh` |

### 7.2 What a garment piece mesher needs (INFERRED)

1. **Input:** a closed outline (polyline sampled from the piece's curves), internal lines (darts,
   fold lines, pocket placement), holes, and **seam vertex constraints**: matching sample counts
   or positions on both sides of every seam, with ease distributed along the seam.
2. **Quality:** isotropic triangles with a minimum angle (~25-30°) and a target edge length set
   by the fabric's buckling wavelength. Delaunay refinement (Chew 1989/1993; Ruppert 1995;
   Shewchuk 1996 "Triangle") or Botsch-Kobbelt 2004 isotropic remeshing restricted to the plane.
   Blender's CDT supplies the constrained base; refinement must be added. The Rust crate `spade`
   advertises CDT plus Delaunay refinement with an angle limit (web search; API not inspected —
   evaluate before choosing; licence check required).
3. **Stable parameterisation:** every simulation vertex keeps its piece-space `(u, v)`, so
   strain, grain and pattern feedback live in piece coordinates. With a flat rest state these are
   the rest positions themselves.
4. **Remesh on pattern edit** with state transfer (barycentric map old → new rest coordinates) so
   a draped garment survives small pattern edits. Adaptive remeshing (Narain et al. 2012) is a
   later option for wrinkle detail.
5. **Do not** use a quad or "structured grid" requirement; the Provot comment in Blender reflects
   that legacy. Triangles with grain-aligned material frames handle anisotropy regardless of mesh
   orientation.

---

## 8. Avatar and Body Support (READ unless marked)

| Capability | Where | Relevance |
|---|---|---|
| Linear blend skinning and dual-quaternion skinning | `blenkernel/intern/armature_deform.cc` (`BoneDeformDualQuaternionMixer`) | Posing an avatar. DQS: Kavan et al. 2008. |
| Automatic skin weights by bone heat | `editors/armature/meshlaplacian.cc` (cites Baran & Popović, SIGGRAPH 2007) | Rigging imported scans |
| Harmonic-coordinate cage deform | `meshlaplacian.cc` (cites Joshi et al. SIGGRAPH 2007), `MOD_meshdeform.cc` | Cage-based body shape edits |
| Laplacian deform | `MOD_laplaciandeform.cc` (cites Sorkine "Laplacian Surface Editing"; Pinzon & Romero) | Shape editing |
| Surface Deform (bind one mesh to another surface) | `MOD_surfacedeform.cc` (1757 lines) | Transfer a draped garment to a changed body (fit to a new size or pose without re-simulating) |
| Shrinkwrap, Corrective Smooth, Data Transfer | `MOD_shrinkwrap.cc`, `MOD_correctivesmooth.cc`, `MOD_datatransfer.cc` | Fit offsets; attribute transfer between body and garment |
| Shape keys (relative blend) | `blenkernel/intern/key.cc` | Body-measurement morphs (a blend-shape body model) |
| Collider velocity from animated body | `collision_move_object` (interpolates `x → xnew` per substep) | Cloth on a moving avatar |
| Pin targets follow the evaluated mesh | `do_step_cloth` (`xconst` from evaluated positions) | Waistband/strap pins follow the body |

Gaps (INFERRED): no parametric body model driven by tailoring measurements (ISO 8559-1
definitions); no measurement extraction from a body mesh (girths along cross-sections); no
body-landmark detection. SMPL (Loper et al. 2015) is the standard research model, but its model
data carries a non-commercial licence incompatible with GPL distribution, so Seamwright would need
its own measurement-driven morph basis (e.g. shape keys fitted to anthropometric tables). Flag
for the user (see Questions).

---

## 9. GPU, Threading and Performance

### 9.1 What Blender does (READ)

* Cloth simulation runs entirely on the CPU; no GPU code path exists for cloth, collision or
  sewing (no cloth references under `source/blender/gpu` or the draw engines).
* Threading inside the solver is minimal:
  * `mul_bfmatrix_lfvector`: `threading::parallel_invoke` of **two** tasks (lower-triangle and
    diagonal-plus-upper passes), only when `vcount > CLOTH_PARALLEL_LIMIT (1024)`.
  * `dot_lfvector`: serial; the parallel deterministic reduce is in `#if 0` pending measurement.
  * Force assembly: serial loop over the spring linked list.
  * Collision narrow phase: `BLI_task_parallel_range` over BVH overlap pairs; BVH overlap queries
    are threaded inside `BLI_kdopbvh.cc`.
* Results go to a frame-indexed point cache (`BKE_ptcache_*`); playback reads the cache, and
  scrubbing backward requires a re-simulation from the start.
* INFERRED (not verified): several cloth objects may evaluate concurrently through the
  dependency graph's per-object parallelism, but a single garment uses about one core.

### 9.2 What Seamwright could do differently with WGPU compute (INFERRED; citations in §10)

| Concern | Blender | Seamwright direction |
|---|---|---|
| Solver | Global implicit Newton step + unpreconditioned CG (sequential dot products) | Per-vertex local solvers that map to compute dispatches: Vertex Block Descent (Chen, Liu, Yang, Yuksel 2024, verified), XPBD (Macklin et al. 2016) with small steps (Macklin et al. 2019), Projective Dynamics with Jacobi/Chebyshev (Bouaziz 2014; Wang 2015) or A-Jacobi (Lan et al. 2022, verified). Graph colouring (Gauss-Seidel) or Jacobi with averaging for atomics-free updates. |
| Collision | Discrete, CPU BVH, post-solve impulses | GPU LBVH or spatial hash rebuilt per step; CCD (vertex-triangle, edge-edge); incremental/impact-zone handling (Tang et al. 2018 I-Cloth, verified) or barrier contact inside the solve (IPC; C-IPC; Lan et al. 2022) |
| Determinism | Serial reductions | Fixed-order reductions, or accept non-determinism and document it; a server-side headless solver needs a defined policy |
| Precision | float32 | WGSL has no portable f64 (the `f64` extension is not universal in browsers, INFERRED). Design the solver to be robust in f32 (local solves, relative coordinates) |
| Data layout | AoS structs, linked lists | SoA storage buffers; colour-sorted constraint arrays |
| Interactive editing | Cache, then play back | Continuous live simulation with warm starts; pattern edits remesh and transfer state |
| Platform | Desktop only | Same compute shaders on desktop (Vulkan/Metal/DX12) and browsers (WebGPU); mobile GPUs need small workgroups and limits checks (Seamwright's cross-platform rule) |

### 9.3 Viewport display relevant to cloth (READ where cited)

* Cloth is drawn as an ordinary mesh; normals are recomputed from the deformed positions each
  frame (standard mesh path, INFERRED).
* Fabric shading: Principled BSDF sheen layer using Zeltner, Burley, Chiang 2022 "Practical
  Multiple-Scattering Sheen Using Linearly Transformed Cosines"
  (`blender:intern/cycles/kernel/closure/bsdf_sheen.h`, Apache-2.0; the GPU material path has
  `gpu_shader_material_sheen.bsl.hh`); legacy Ashikhmin velvet. Woven-cloth BRDFs (Irawan &
  Marschner 2012; Sadeghi et al. 2013) are not present (READ: a case-insensitive grep of
  `intern/cycles` and `source/blender` for "irawan", "sadeghi" and "microcylinder" returns
  nothing).
* Overlays a pattern tool needs: Blender has UV angle/area stretch extractors. It does not have
  cloth strain or tension overlays, seam-line overlays, or per-piece colouring (INFERRED). These
  are cheap in Seamwright once per-triangle strain is computed in the solver: colour by principal
  strain in the material frame, by stress/pressure on the body, or by contact distance.

---

## 10. Extensibility

### 10.1 Blender's mechanisms (READ)

| Mechanism | Evidence | Can a third party add a cloth force/solver? |
|---|---|---|
| Modifier types | `ModifierTypeInfo` function table (`BKE_modifier.hh`); registered via static `INIT_TYPE(...)` list in `MOD_util.cc` | No — compile-time C++ only |
| Physics effectors (wind, force fields) | `BKE_effectors_apply`; cloth consumes them per face | Only existing field types; no Jacobians |
| Vertex groups / attributes as parameter maps | `cloth_apply_vgroup` | Data-level customisation only |
| Geometry Nodes simulation zone | `nodes/geometry/nodes/node_geo_simulation.cc` (state items, baking), repeat zones, raycast/proximity/sample nodes | Users can build explicit integrators (e.g. Verlet + position constraints) from nodes; no cloth or implicit-solve node exists (grep found no cloth node) |
| Python (`bpy`) | Operators, panels, frame handlers, node groups | Cannot register new modifier types or hook into the solver loop |

### 10.2 Implications for Seamwright's modding goal (INFERRED)

Blender shows the cost of a closed solver: the only open extension surface is data (weights,
shape keys) and a separate, slower node-based simulation path. Seamwright should define, from the
first simulation milestone:
* a **`Force`/`Energy` trait** (energy, gradient, optional Hessian or local-solve block,
  per-element data) that both built-in fabric models and mods implement;
* a **`Constraint` trait** (seam, pin, attachment, button, zip), solved in the same loop;
* a **`Collider` trait** (body, trims, external props), with the broad phase owned by the core;
* **parameter maps** keyed by piece and region (not vertex index), so they survive remeshing;
* a **solver selection point** (CPU reference solver vs WGPU solver) with a shared test suite
  that checks both against the same scenes.
Whether mods run as native Rust plugins, WASM modules or WGSL snippets is an architectural choice
requiring the user's consent (see Questions).

---

## 11. Gap Analysis: CLO-Class Draping Workflow vs Blender

Each row: required capability → Blender status → open literature. Citation status: **V** =
verified by web search during this study; **K** = well-known canonical reference, details from
memory, not web-verified this session; **U** = UNVERIFIED.

### 11.1 Required capabilities

| # | Capability | Blender | Literature |
|---|---|---|---|
| 1 | **Piece/seam-first data model** (pieces with outline curves, notches, grainline; seams as segment-pair relations with ease) | Absent (mesh-first) | Umetani et al. 2011 (V); Berthouzoz et al. 2013 (K); Korosteleva & Sorkine-Hornung 2023 GarmentCode (V) |
| 2 | **Piece mesher** with seam-conforming, quality-refined triangulation | CDT without refinement | Chew 1989 (K); Ruppert 1995 (K); Shewchuk 1996 (K); Botsch & Kobbelt 2004 (K) |
| 3 | **Anisotropic, nonlinear membrane** in the grain frame (warp, weft, bias) with areal density | Isotropic springs, per-vertex mass | Etzmuss, Keckeisen, Straßer 2003 (K); Volino, Magnenat-Thalmann, Faure 2009 (K); Wang, Ramamoorthi, O'Brien 2011 (K) |
| 4 | **Resolution-independent bending** with correct derivatives | Angular model without Jacobian | Grinspun et al. 2003 Discrete Shells (K); Bergou et al. 2006 quadratic bending (K); Bridson, Marino, Fedkiw 2003 (K) |
| 5 | **Strain limiting / inextensibility** (no rubbery stretch) | None active | Provot 1995 (K); Goldenthal et al. 2007 (K); Thomaszewski, Pabst, Straßer 2009 (K); Wang, O'Brien, Ramamoorthi 2010 (K); Kim, Chentanez, Müller 2012 long-range attachments (K) |
| 6 | **Fabric library from measured data** (KES/FAST to model parameters) | Tuned presets | Kawabata 1980 KES (K); Minazio 1995 FAST (V); Wang et al. 2011 (K); Miguel et al. 2012 (K) |
| 7 | **Robust collisions with CCD, friction, thickness, multi-layer** | Discrete only | Bridson, Fedkiw, Anderson 2002 (K); Harmon et al. 2008 (K); Tang et al. 2018 I-Cloth (V); Li et al. 2020 IPC (K); Li, Kaufman, Jiang 2021 C-IPC (K) |
| 8 | **Intersection recovery** (untangling after bad placement) | None | Baraff, Witkin, Kass 2003 (K); Volino & Magnenat-Thalmann 2006 (K) |
| 9 | **Piece-aware sewing** with ramping, length matching, closure/welding, seam stiffness and fold angle | Loose-edge zero-length springs, constant clamp | Volino & Magnenat-Thalmann 2005 Visual Computer 21 "From early draping to haute couture models" (V, overview); Umetani 2011 (V) |
| 10 | **Automatic arrangement** of pieces around the body (arrangement points, wrap on bounding cylinders) | None | Decaudin et al. 2006 (K); Berthouzoz et al. 2013 (K); Style3D "Automatic Digital Garment Initialization From Sewing Patterns", SIGGRAPH 2024 (V title/venue; authors not confirmed) |
| 11 | **Per-region fabric properties** (fusing/interfacing, different fabrics per piece) | Vertex-group stiffness scaling only | Follows from #1 + #3 |
| 12 | **Fit analysis maps**: strain/tension map, body pressure map, contact distance (gap) map | UV stretch overlays only | Standard continuum quantities (strain from deformation gradient; contact force per area); no single canonical citation — design work |
| 13 | **Sim-to-pattern feedback** (edit 3D, update 2D; inverse pattern design) | None | Umetani 2011 (V); Bartle et al. 2016 (V); Wang 2018 rule-free pattern adjustment (V) |
| 14 | **3D-to-2D flattening** with darts and seam-length matching | UV unwrap (ABF/LSCM/SLIM) without garment constraints | McCartney, Hinds, Seow 1999 (V); Wang, Smith, Yuen 2002 (V); Rabinovich et al. 2017 SLIM (V); Liu et al. 2008 ARAP param (K) |
| 15 | **Grading** (size runs) and measurement-driven made-to-measure | None | Wang 2018 (V, automatic grading cases); Brouet et al. 2012 design-preserving transfer (K); ISO 8559-1:2017 body measurement definitions (K) |
| 16 | **Parametric avatar** from measurements, posing, body morphs | Armature, shape keys; no measurement model | Loper et al. 2015 SMPL (K, licence-restricted data); Kavan et al. 2008 DQS (K) |
| 17 | **Trims: buttons, zippers, elastic, pleats, topstitch** as constraints/rigid parts attached to cloth | None (rigid bodies are a separate Bullet system, not coupled to cloth) | Attachment constraints in PBD/XPBD (Müller et al. 2007; Macklin et al. 2016) (K). No verified trim-specific paper found — design work |
| 18 | **Interactive speed on GPU** (live drape while editing patterns) | CPU, cache-based | Chen et al. 2024 VBD (V); Lan et al. 2022 (V); Macklin et al. 2019 (K); Wang 2015 Chebyshev (K) |
| 19 | **Garment transfer to new body or pose** without full re-simulation | Surface Deform modifier (geometric bind) | Brouet et al. 2012 (K); Surface Deform as a geometric baseline |
| 20 | **Adaptive resolution** for wrinkles | None | Narain, Samii, O'Brien 2012 (K) |
| 21 | **Fabric appearance**: woven/knit shading, seam and stitch display | Sheen only | Zeltner et al. 2022 (READ in code); Irawan & Marschner 2012 (K); Sadeghi et al. 2013 (K) |

### 11.2 Full citation list

Verified (V) this session:
* Choi, K.-J., Ko, H.-S. 2002. Stable but Responsive Cloth. *ACM TOG* 21(3), 604-611 (SIGGRAPH 2002).
* Chen, A. H., Liu, Z., Yang, Y., Yuksel, C. 2024. Vertex Block Descent. SIGGRAPH 2024 (arXiv 2403.06321). (Macklin is **not** an author.)
* Wang, C. C. L., Smith, S. S.-F., Yuen, M. M. F. 2002. Surface flattening based on energy model. *Computer-Aided Design* 34(11), 823-833.
* McCartney, J., Hinds, B. K., Seow, B. L. 1999. The flattening of triangulated surfaces incorporating darts and gussets. *Computer-Aided Design* 31(4), 249-260.
* Magnenat-Thalmann, N., Volino, P. 2005. From early draping to haute couture models: 20 years of research. *The Visual Computer* 21, 506-519.
* Tang, M., Wang, T., Liu, Z., Tong, R., Manocha, D. 2018. I-Cloth: Incremental Collision Handling for GPU-Based Interactive Cloth Simulation. *ACM TOG* (SIGGRAPH Asia 2018).
* Lan, L., Ma, G., Yang, Y., Zheng, C., Li, M., Jiang, C. 2022. Penetration-free Projective Dynamics on the GPU. *ACM TOG* 41(4).
* Minazio, P. G. 1995. FAST – Fabric Assurance by Simple Testing. *Int. J. Clothing Science and Technology* 7(2/3), 43-48.
* Wang, H. 2018. Rule-free Sewing Pattern Adjustment with Precision and Efficiency. *ACM TOG* 37(4), 53 (SIGGRAPH 2018).
* Rabinovich, M., Poranne, R., Panozzo, D., Sorkine-Hornung, O. 2017. Scalable Locally Injective Mappings. *ACM TOG* 36, article 16. (Code comment says 2016, which is the preprint year.)
* Korosteleva, M., Sorkine-Hornung, O. 2023. GarmentCode: Programming Parametric Sewing Patterns. *ACM TOG* 42(6) (SIGGRAPH Asia 2023).
* Umetani, N., Kaufman, D. M., Igarashi, T., Grinspun, E. 2011. Sensitive Couture for Interactive Garment Modeling and Editing. *ACM TOG* 30(4) (SIGGRAPH 2011).
* Bartle, A., Sheffer, A., Kim, V. G., Kaufman, D. M., Vining, N., Berthouzoz, F. 2016. Physics-driven Pattern Adjustment for Direct 3D Garment Editing. *ACM TOG* 35(4), 50.
* Ray, N., Lévy, B. 2003. Hierarchical Least Squares Conformal Maps. Pacific Graphics 2003 (paper confirmed; author list only partly confirmed by the search).
* "Automatic Digital Garment Initialization From Sewing Patterns", SIGGRAPH 2024 (Style3D). Authors not confirmed.

Canonical, from memory (K) — high confidence, not web-verified this session:
* Provot, X. 1995. Deformation Constraints in a Mass-Spring Model to Describe Rigid Cloth Behavior. Graphics Interface '95.
* Baraff, D., Witkin, A. 1998. Large Steps in Cloth Simulation. SIGGRAPH 98.
* Bridson, R., Fedkiw, R., Anderson, J. 2002. Robust Treatment of Collisions, Contact and Friction for Cloth Animation. *ACM TOG* 21(3).
* Bridson, R., Marino, S., Fedkiw, R. 2003. Simulation of Clothing with Folds and Wrinkles. SCA 2003.
* Baraff, D., Witkin, A., Kass, M. 2003. Untangling Cloth. *ACM TOG* 22(3).
* Etzmuss, O., Keckeisen, M., Straßer, W. 2003. A Fast Finite Element Solution for Cloth Modelling. Pacific Graphics 2003.
* Grinspun, E., Hirani, A., Desbrun, M., Schröder, P. 2003. Discrete Shells. SCA 2003.
* Bergou, M., Wardetzky, M., Harmon, D., Zorin, D., Grinspun, E. 2006. A Quadratic Bending Model for Inextensible Surfaces. SGP 2006.
* Volino, P., Magnenat-Thalmann, N. 2006. Resolving Surface Collisions through Intersection Contour Minimization. *ACM TOG* 25(3).
* Volino, P., Magnenat-Thalmann, N., Faure, F. 2009. A Simple Approach to Nonlinear Tensile Stiffness for Accurate Cloth Simulation. *ACM TOG* 28(4).
* Volino, P., Magnenat-Thalmann, N. 2000. *Virtual Clothing: Theory and Practice*. Springer.
* Goldenthal, R., Harmon, D., Fattal, R., Bercovier, M., Grinspun, E. 2007. Efficient Simulation of Inextensible Cloth. *ACM TOG* 26(3).
* Harmon, D., Vouga, E., Tamstorf, R., Grinspun, E. 2008. Robust Treatment of Simultaneous Collisions. *ACM TOG* 27(3).
* Thomaszewski, B., Pabst, S., Straßer, W. 2009. Continuum-based Strain Limiting. *Computer Graphics Forum* 28(2).
* Wang, H., O'Brien, J., Ramamoorthi, R. 2010. Multi-Resolution Isotropic Strain Limiting. *ACM TOG* 29(6).
* Wang, H., Ramamoorthi, R., O'Brien, J. 2011. Data-Driven Elastic Models for Cloth: Modeling and Measurement. *ACM TOG* 30(4).
* Miguel, E., Bradley, D., Thomaszewski, B., Bickel, B., Matusik, W., Otaduy, M., Marschner, S. 2012. Data-Driven Estimation of Cloth Simulation Models. *Computer Graphics Forum* 31(2).
* Narain, R., Samii, A., O'Brien, J. 2012. Adaptive Anisotropic Remeshing for Cloth Simulation. *ACM TOG* 31(6).
* Kim, T.-Y., Chentanez, N., Müller, M. 2012. Long Range Attachments. SCA 2012.
* Decaudin, P., Julius, D., Wither, J., Boissieux, L., Sheffer, A., Cani, M.-P. 2006. Virtual Garments: A Fully Geometric Approach for Clothing Design. *Computer Graphics Forum* 25(3).
* Brouet, R., Sheffer, A., Boissieux, L., Cani, M.-P. 2012. Design Preserving Garment Transfer. *ACM TOG* 31(4).
* Berthouzoz, F., Garg, A., Kaufman, D., Grinspun, E., Agrawala, M. 2013. Parsing Sewing Patterns into 3D Garments. *ACM TOG* 32(4).
* Müller, M., Heidelberger, B., Hennix, M., Ratcliff, J. 2007. Position Based Dynamics. *JVCIR* 18(2).
* Macklin, M., Müller, M., Chentanez, N. 2016. XPBD: Position-Based Simulation of Compliant Constrained Dynamics. MIG 2016.
* Macklin, M., Storey, K., Lu, M., Terdiman, P., Chentanez, N., Jeschke, S., Müller, M. 2019. Small Steps in Physics Simulation. SCA 2019.
* Bouaziz, S., Martin, S., Liu, T., Kavan, L., Pauly, M. 2014. Projective Dynamics. *ACM TOG* 33(4).
* Wang, H. 2015. A Chebyshev Semi-Iterative Approach for Accelerating Projective and Position-based Dynamics. *ACM TOG* 34(6).
* Li, M., Ferguson, Z., Schneider, T., Langlois, T., Zorin, D., Panozzo, D., Jiang, C., Kaufman, D. 2020. Incremental Potential Contact. *ACM TOG* 39(4).
* Li, M., Kaufman, D., Jiang, C. 2021. Codimensional Incremental Potential Contact. *ACM TOG* 40(4).
* Jakobsen, T. 2001. Advanced Character Physics. GDC 2001 (Verlet + constraint projection; the scheme of Blender's cloth sculpt brush).
* Lévy, B., Petitjean, S., Ray, N., Maillot, J. 2002. Least Squares Conformal Maps for Automatic Texture Atlas Generation. SIGGRAPH 2002.
* Sheffer, A., de Sturler, E. 2001. Parameterization of Faceted Surfaces for Meshing using Angle-Based Flattening. *Engineering with Computers* 17.
* Sheffer, A., Lévy, B., Mogilnitsky, M., Bogomyakov, A. 2005. ABF++: Fast and Robust Angle Based Flattening. *ACM TOG* 24(2).
* Sander, P., Snyder, J., Gortler, S., Hoppe, H. 2001. Texture Mapping Progressive Meshes. SIGGRAPH 2001.
* Smith, J., Schaefer, S. 2015. Bijective Parameterization with Free Boundaries. *ACM TOG* 34(4) (named in `blender:intern/slim/intern/flip_avoiding_line_search.h`).
* Liu, L., Zhang, L., Xu, Y., Gotsman, C., Gortler, S. 2008. A Local/Global Approach to Mesh Parameterization. SGP 2008.
* Chew, L. P. 1989. Constrained Delaunay Triangulations. *Algorithmica* 4.
* Ruppert, J. 1995. A Delaunay Refinement Algorithm for Quality 2-Dimensional Mesh Generation. *J. Algorithms* 18(3).
* Shewchuk, J. R. 1996. Triangle: Engineering a 2D Quality Mesh Generator and Delaunay Triangulator. *Applied Computational Geometry*, LNCS 1148.
* Botsch, M., Kobbelt, L. 2004. A Remeshing Approach to Multiresolution Modeling. SGP 2004.
* Kavan, L., Collins, S., Žára, J., O'Sullivan, C. 2008. Geometric Skinning with Approximate Dual Quaternion Blending. *ACM TOG* 27(4).
* Loper, M., Mahmood, N., Romero, J., Pons-Moll, G., Black, M. 2015. SMPL: A Skinned Multi-Person Linear Model. *ACM TOG* 34(6).
* Joshi, P., Meyer, M., DeRose, T., Green, B., Sanocki, T. 2007. Harmonic Coordinates for Character Articulation. SIGGRAPH 2007 (named in code).
* Baran, I., Popović, J. 2007. Automatic Rigging and Animation of 3D Characters. SIGGRAPH 2007 (named in code).
* Kawabata, S. 1980. *The Standardization and Analysis of Hand Evaluation*. Textile Machinery Society of Japan.
* Irawan, P., Marschner, S. 2012. Specular Reflection from Woven Cloth. *ACM TOG* 31(1).
* Sadeghi, I., Bisker, O., De Deken, J., Jensen, H. W. 2013. A Practical Microcylinder Appearance Model for Cloth Rendering. *ACM TOG* 32(2).
* ISO 8559-1:2017. Size designation of clothes — Part 1: Anthropometric definitions for body measurement.
* Zeltner, T., Burley, B., Chiang, M. J.-Y. 2022. Practical Multiple-Scattering Sheen Using Linearly Transformed Cosines (named in `bsdf_sheen.h`).

UNVERIFIED (U):
* Ascher, U., Boxerman, E. "On the modified conjugate gradient method in cloth simulation" — named in code only as "Ascher & Boxman, p.21".
* A *Computer-Aided Design and Applications* 2005 paper by Volino & Magnenat-Thalmann on garment prototyping — the search did not find it; replaced above by the verified *Visual Computer* 2005 overview.
* "Design automation for customized apparel products" (Wang, Wang, Yuen, CAD 2005) — not found; excluded from the tables.

---

## 12. Portability Verdict per Module

Difficulty is an INFERRED estimate of engineering effort for one experienced developer,
including tests, in Rust; it assumes the Seamwright piece model already exists.

| Module (Blender source) | Verdict | Reason | Difficulty |
|---|---|---|---|
| Spring construction, structural/shear/bend topology (`cloth.cc` `cloth_build_springs`) | **SKIP** | Spring-network model is the root of the resolution and anisotropy gaps; Seamwright should build triangle (membrane) and hinge (bending) elements from the piece mesh | — |
| Rest-shape / shrink concept (`cloth_from_object`, `cloth_shrink_factor`) | **REIMPLEMENT** (concept) | Flat-pattern rest state is essential; implement as rest `(u,v)` per vertex from the piece mesh, not a shape key | Low (days) |
| Baraff-Witkin implicit step + filtered CG (`implicit_blender.cc`) | **REIMPLEMENT** from Baraff-Witkin 1998 as a CPU **reference** solver (f64, preconditioned CG, line search) | Valuable as ground truth for testing the GPU solver; Blender's version is f32, unpreconditioned, with explicit bending, so porting copies its defects | Medium (2-4 weeks) |
| Filter-matrix pin constraints (`SIM_mass_spring_add_constraint_ndof*`) | **PORT** (math is small and exact) | ndof0/1/2 velocity filtering is reusable in the reference solver; keep attribution | Low |
| Choi-Ko buckling polynomial (`fb`, `fbderiv`, `fbstar`) | **REIMPLEMENT** from Choi & Ko 2002 if used | Only needed if a spring-based compression model is kept; a shell bending model supersedes it | Low |
| Angular bending (`SIM_mass_spring_force_spring_angular`) | **SKIP** | No Jacobian, polygon-averaged normals; use Discrete Shells / quadratic bending | — |
| Pressure force (`SIM_mass_spring_force_pressure`, volume functions) | **PORT** (optional) | Small, closed-form; relevant only for inflatables/padding | Low |
| GPU solver | **REIMPLEMENT** (no Blender source) | VBD / XPBD / PD on WGPU compute | High (2-3 months to production quality) |
| k-DOP BVH (`BLI_kdopbvh.cc`) | **SKIP** for the solver path; possible PORT for CPU tools | GPU LBVH or hashing is the target; CPU tools can use an existing Rust BVH crate | — |
| Collision narrow phase and impulses (`collision.cc`) | **REIMPLEMENT** | Discrete, post-solve, no CCD; take CCD and response from Bridson 2002 / Harmon 2008 / IPC family | High (6-10 weeks incl. CCD, self-collision, friction) |
| Sewing springs (`cloth_build_springs` loose edges, clamp) | **REIMPLEMENT** | Replace with piece-aware seam constraints: ramped target distance, length matching, closure and weld | Medium (3-5 weeks) |
| Internal springs, hair continuum (`hair_volume.cc`) | **SKIP** | Not garment-relevant | — |
| Point cache (`pointcache.cc`) | **SKIP** | Seamwright needs live sim plus explicit snapshots, not frame caches | — |
| Sculpt cloth brush solver (`sculpt_cloth.cc`) | **SKIP** as a solver; **REIMPLEMENT** idea for "drag cloth" tools | Verlet + 5 projections at factor 0.6 is a useful interaction pattern, not a draping solver | Low |
| ABF/ABF++ + simplification (`uv_parametrizer.cc`) | **PORT** | Mature, self-contained, GPL-2.0+; directly serves 3D→2D flattening | Medium (3-5 weeks; ~3k relevant lines plus a half-edge chart structure) |
| LSCM (`p_chart_lscm_solve` + sparse least squares) | **PORT** (algorithm) with a Rust sparse solver (e.g. a sparse LU/Cholesky crate; selection needs consent) | Small; depends on a sparse direct solver | Low-Medium |
| Stretch minimisation (`p_chart_stretch_minimize`) | **PORT** | Simple and robust, useful as polishing | Low |
| SLIM (`intern/slim`) | **PORT** with MPL-2.0 files kept MPL (pending user OK), or **REIMPLEMENT** from Rabinovich et al. 2017 | Best existing energy for low-distortion flattening; garment constraints (seam length, grain) must be added on top | Medium (3-4 weeks) |
| UV packing (`uv_pack.cc`) | **REIMPLEMENT** for marker making | Needs grain-locked rotations, fabric-width strip packing, true irregular nesting; Blender's xatlas-style bitmap packer is a reference | Medium |
| Constrained Delaunay (`delaunay_2d.cc`) | **REIMPLEMENT** or adopt a crate; add refinement | Exact-arithmetic CDT via GMP is heavy to port; refinement absent anyway | Medium (2-3 weeks incl. refinement and seam conformance) |
| Polyfill / beautify (`polyfill_2d*.cc`) | **SKIP** | Superseded by CDT | — |
| QuadriFlow, voxel remesh, dyntopo | **SKIP** | 3D surface/sculpt remeshers; not for flat pieces | — |
| Armature LBS/DQS (`armature_deform.cc`) | **REIMPLEMENT** from Kavan et al. 2008 | Small, standard math; Blender code is entangled with its data model | Low-Medium |
| Surface Deform binding (`MOD_surfacedeform.cc`) | **PORT** (candidate) | Useful geometric garment-transfer baseline; ~1.7k lines, self-contained | Medium |
| Bone-heat weights / harmonic coordinates (`meshlaplacian.cc`) | **SKIP** for now | Needed only if Seamwright rigs arbitrary scanned avatars | — |
| Modifier/RNA/DNA plumbing | **SKIP** | Blender-specific | — |
| Sheen BSDF (`bsdf_sheen.h`, Apache-2.0) | **REIMPLEMENT** in WGSL from Zeltner et al. 2022 | Viewport fabric look; small | Low |

---

## 13. Interface Needed from the 2D Drafting Side (INFERRED)

For draping, the simulation consumes and returns:
* **Piece:** closed outline as curves (with stable segment IDs), internal lines (darts, folds),
  holes, grainline vector, notch positions, seam allowance (for display and cut, not sim),
  fabric/material ID per piece or region.
* **Seam:** ordered pair of (piece, segment range, direction), ease distribution, seam type
  (plain, fold, topstitch), optional fold angle and stiffness.
* **Arrangement hint:** body region / arrangement point and orientation per piece.
* **Returns:** per-piece strain/stress fields in piece coordinates, seam tension, contact/pressure
  fields, and draped 3D positions keyed by piece coordinates, so results survive pattern edits and
  remeshing.

---

## 14. Questions for the User

1. **MPL-2.0 SLIM files.** Is it acceptable to port the libigl-derived SLIM files and keep them
   MPL-2.0-licensed inside the GPL-3.0 project, or should SLIM be reimplemented from the paper?
2. **Body model.** SMPL-family model data is licence-restricted. Should Seamwright plan its own
   measurement-driven body morph basis (e.g. built from ISO 8559-1 measurement definitions), or
   accept imported user avatars only for the first milestones?
3. **Solver family for the GPU path.** VBD, XPBD and projective dynamics all fit WGPU. Choosing
   one is an architectural decision that needs your consent; a CPU implicit reference solver is
   recommended either way for verification.
4. **Mod execution model.** Native Rust plugins, WASM modules, or WGSL snippets for user-defined
   forces and constraints? This shapes the `Force`/`Constraint` trait design.
5. **Missing source-of-truth doc.** The project instructions reference `docs/design/ARCHITECTURE.md`,
   which does not exist in the repository yet; the roadmap will need it for solver and data-model
   decisions.
