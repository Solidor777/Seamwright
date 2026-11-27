---
name: seamwright-codebase-geom
description: Use before reading, planning, implementing or reviewing code under src/seamwright-geom/, or any code that measures, intersects, offsets, flattens or triangulates curves. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the geometry crate

`seamwright-geom` is the headless geometry base: errors, boxes, curves, transforms. Load `seamwright-codebase-core` first for the project-wide rules.

## Seams

- The crate depends on no workspace crate (only `glam` and `thiserror`). Every other engine crate may depend on it.
- Every constructor returns `Result<_, GeomError>`; callers never receive a value that was built from non-finite or collapsed input.
- Every public item is re-exported at the crate root (`src/seamwright-geom/src/lib.rs`).

## Invariants

- Millimetres and radians, both `f64`; pattern space is y up.
- Lengths and point-at-length use quadrature on the exact curve, never a polyline.
- Flattening exists only for drawing, picking and triangulation.
- No function panics on caller data: no `unwrap`, `expect` or unchecked indexing on it.

## Gotchas

- `t` is clamped to `[0, 1]` by every `ParamCurve` method.
- A positive arc sweep is counter-clockwise; a positive offset distance is to the left of travel.
- `LENGTH_TOLERANCE` and `ANGLE_TOLERANCE` (both 1e-6) decide what a constructor calls degenerate.
- `Conic::split` renormalises each half to end weights 1, so the halves keep the shape but not the parametrisation. `Curve::transformed` and `split` do not revalidate.
- `CubicBez::tangent` at a collapsed end looks to the next distinct control point; `Curve::length` is quadrature of the speed (1e-9 mm), so `t_at_length` is an iterative solve that can return `NoConvergence`.
- Curve intersection subdivides by parameter range with `range_box` because `Conic::split` changes the parametrisation; `Curve::intersect` of two overlapping curves is not supported. `Path::signed_area` scales its quadrature tolerance with the squared coordinate extent so far-away pieces terminate.
- `ParamCurve::split` and `reversed` build values directly and do not revalidate, so a split at 0 or 1 can give a zero-length piece.
- `offset_curve` fits cubics by Hermite interpolation and halves a span (to depth 16) until the distance to the original curve is within tolerance at 8 samples; where `|distance|` exceeds the radius of curvature the halving runs to full depth and the result cusps. `offset_path` trims inner corners with `Path::intersections` on the offset chains and snaps the cut ends to the crossing point.

## Tests

Test bodies sit in `<stem>/tests.rs` beside each source file. The shared helpers `assert_close` and `assert_point_close` are in the test-only `fixtures` module.
