---
name: seamwright-codebase-geom
description: Use before reading, planning, implementing or reviewing code under src/seamwright-geom/, or any code that measures, intersects, offsets, flattens or triangulates curves. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the geometry crate

`seamwright-geom` is the headless geometry base: errors, boxes, curves, paths, offsets, fitting, reduction and triangulation. Load `seamwright-codebase-core` first for the project-wide rules.

## Seams

- The crate depends on no workspace crate (only `glam` and `thiserror`). Every other engine crate may depend on it.
- Every constructor returns `Result<_, GeomError>` and refuses non-finite or collapsed input. `split`, `reversed` and `transformed` build values directly without that check (see the gotchas), so a value derived from a constructed one can be collapsed.
- Every public item is re-exported at the crate root (`src/seamwright-geom/src/lib.rs`).

## Invariants

- Millimetres and radians, both `f64`; pattern space is y up.
- Lengths and point-at-length use quadrature on the exact curve, never a polyline.
- Flattening exists only for drawing, picking and triangulation.
- No function panics on caller data: no `unwrap`, `expect` or unchecked indexing on it. An index the code derived from the same slice is indexed directly; a `.get` with a silent fallback on such an index is not used, so a broken invariant panics instead of producing wrong output.
- `fit_cubics` splits a span whose first and last points coincide (a closed ring with no or one corner) at its farthest point before fitting; one cubic cannot describe a loop.

## Gotchas

- `t` is clamped to `[0, 1]` by every `ParamCurve` method.
- A positive arc sweep is counter-clockwise; a positive offset distance is to the left of travel.
- `LENGTH_TOLERANCE` and `ANGLE_TOLERANCE` (both 1e-6) decide what a constructor calls degenerate.
- `Conic::split` renormalises each half to end weights 1, so the halves keep the shape but not the parametrisation. `Curve::transformed` and `split` do not revalidate.
- `CubicBez::tangent` at a collapsed end looks to the next distinct control point; `Curve::length` is quadrature of the speed (1e-9 mm), so `t_at_length` is an iterative solve that can return `NoConvergence`.
- Curve intersection subdivides by parameter range with `range_box` because `Conic::split` changes the parametrisation; `Curve::intersect` of two curves that overlap returns the two ends of the overlap, never a hit per cell: two curves of one kind with the same control points (either direction) return their ends at once, and for other overlaps the subdivision (level by level, in `candidates`) stops at any piece of the first curve that lies on the second (`lies_on`: seven points within 1e-9 mm of `Curve::closest`). That test, one closest-point search per piece, runs only at a depth whose cell pairs are at least 16 and at least 1.75 times those of the depth above (pairs double per depth along an overlap, grow by about the square root of two along a tangent contact and stay a few at a crossing), and is dropped for good if the first such depth covers no piece; so the measured crossings and tangent contacts cost within about 1.4 times what plain subdivision costs, and an overlap of 100 mm or 1000 mm costs about 0.5 ms in a release build. A copy 1e-9 mm to 1e-6 mm off another is not an overlap and subdivides to the end (tens of milliseconds at 100 mm, seconds at 1000 mm). `merge_overlaps` keeps the two ends of each run of pieces and hits. Two overlapping collinear lines return nothing (the closed form treats parallel segments as disjoint). Results come ordered by the first curve's parameter. `Path::signed_area` scales its quadrature tolerance with the squared coordinate extent so far-away pieces terminate.
- `Path::side_start(direction)` is the one rule for where a measurement from a side of a path starts: exact bound across, middle of the on-side stretch along (a flat edge gives its middle, several separate stretches give the middle of the span from the first to the last). `internal_distances` and the canvas dimension lines both call it; do not copy it. The on-side tolerance is `1e-12` of the largest coordinate magnitude (at least 1 mm), because rounding in `split` and `bounds` grows with the coordinates; an absolute one prunes both halves of a curved shape far from the origin. A curved extreme is found to about `sqrt(2 R 1e-12 L)` mm along the side for radius of curvature `R` and coordinate size `L`.
- `ParamCurve::split` and `reversed` build values directly and do not revalidate, so a split at 0 or 1 can give a zero-length piece.
- `offset_curve` fits cubics by Hermite interpolation and halves a span (to depth 16) until the distance to the original curve is within tolerance at 8 samples; where `|distance|` exceeds the radius of curvature the result may cusp. A circle offset past its radius is a smooth circle on the far side and fits without reaching depth 16. `offset_path` trims inner corners with `Path::intersections` on the offset chains and snaps the cut ends to the crossing point.

## Modules and sources

| Module | Public items | Algorithm and source |
|---|---|---|
| `error`, `tolerance`, `aabb`, `transform` | `GeomError`, `LENGTH_TOLERANCE`, `ANGLE_TOLERANCE`, `Aabb`, `rotation_about`, `scale_about`, `reflection_across` | |
| `line`, `arc`, `conic`, `cubic`, `curve_trait` | `LineSeg`, `CircleArc`, `Conic`, `ellipse`, `CubicBez`, `ParamCurve` | Circles and ellipses are rational quadratic conics; cubic split by de Casteljau |
| `curve`, `quadrature`, `flatten`, `intersect` | `Curve`, `Nearest` | Gauss-Legendre quadrature for length; adaptive flattening; subdivision intersection |
| `path` | `Path`, `PathPoint`, `PathNearest`, `Crossing` | Winding number containment; `Path::side_start` halves curves by parameter on exact bounds |
| `spline`, `spiral`, `offset` | `catmull_rom`, `archimedean_*`, `Join`, `offset_curve`, `offset_path` | Centripetal Catmull-Rom (Yuksel et al. 2011); Hermite-fitted offsets |
| `fit` | `fit_cubics` | Schneider 1990 (Graphics Gems I): chord-length parameters, least-squares control lengths, Newton passes, split at the worst point |
| `simplify` | `simplify_polyline` | Douglas and Peucker 1973 |
| `reduce` | `ReduceTarget`, `ReducedChain`, `reduce_spline_vias`, `reduce_cubic_chain` | Greedy least-deviation elimination (Visvalingam and Whyatt 1993) |
| `triangulate` | `Triangulation`, `triangulate` | Ear clipping with hole bridges (Eberly 2008) |

## Who calls what

- `Curve::intersect`: `snap` (crossings). `Path::intersections`: `pattern::measure::internal_distances`, `pattern.add_point_at_intersection`, `pattern.add_perpendicular_line`. `Path::side_start`: `internal_distances` and the canvas dimension lines.
- `Curve::closest` and `Curve::t_at_length`: picking, snapping, `pattern::measure`, the canvas measure and walk modes, the point-editing commands.
- `catmull_rom`: `segment_curves` (spline segments). `fit_cubics`, `offset_curve` and the `archimedean_*` functions: the freehand and spiral creation commands. `reduce_spline_vias` and `reduce_cubic_chain`: `pattern.reduce_points`. `triangulate`: `build_scene` fills.
- `rotation_about`, `scale_about` and `reflection_across`: the transform commands, paste and the measure walk pose. `rotation_about` is also called by `ops::extent_along` (`ops.rs`) and `reflection_across` by the polygon creation in `create.rs`.
- `offset_path` and `simplify_polyline` have no caller outside this crate.

## Fitting, reduction and triangulation gotchas

- `fit_cubics` simplifies at a quarter of the tolerance only to find corners (turn over 60 degrees); the fit itself uses every merged input point. `fit_single` in `fit` is shared with `reduce`.
- `reduce_*` measure each removal against the original input, never the previous result, and cache costs per candidate; a removal invalidates only the neighbouring candidates.
- `reduce_spline_vias` stops (even for a ratio) when removing a via would put two coincident points side by side.
- `triangulate` refuses any touching or crossing ring edges before clipping (`self_intersecting`); it does not check a hole lying inside another hole. A vertex on a straight line between its neighbours belongs to no triangle, so `vertices` can hold points no triangle uses.

## Tests

Test bodies sit in `<stem>/tests.rs` beside each source file. The shared helpers (`assert_close`, `assert_point_close`, `circle_samples`, `triangle_area_sum`) are in the test-only `fixtures` module.
