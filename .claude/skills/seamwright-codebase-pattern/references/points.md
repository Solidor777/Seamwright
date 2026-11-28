# Point editing

`builtin/pattern/points.rs` (commands) and `points/refine.rs` (spline split refinement). Tests: `points/tests/`.

Commands (`builtin/pattern/points.rs`: `pattern.add_point`, `split_segment`, `add_point_at_intersection`, `add_curve_point`, `straighten_segment`, `convert_point`, `curve_to_curve_points`, `set_handle`). The target is the `segment` or `point` parameter, else the last selected object of that kind. Edits are in place: a split keeps the segment's id as the first part and lists a new second segment after it; a merge keeps the first segment's id. Several splits are applied last first, and every cut must lie strictly inside the segment (`OutOfRange` `length`), except a centred `every_length`, which keeps the cuts that do. A new vertex is smooth unless the segment is a line. Beziers and conics split exactly. A spline split keeps the vias before the cut in the first half; a cut on a via reuses it as the vertex; each half takes the control offsets of the cubic span holding the cut as its handle at the cut. A spline split keeps the curve within the margin (rule below); a cut count, `add_point_at_intersection` and `convert_point` to `corner` use the same rule. Crossings at a segment end add nothing; none inside gives `NoIntersection`. `add_curve_point` on a Bezier or conic gives `ConvertFirst`; `straighten_segment` on a line gives `NotCurved`. `convert_point`: `smooth` aligns both handles at the vertex to the in and out bisector, keeping lengths (a line has a third of its chord and becomes a Bezier); `curve` merges the two segments into one spline with the vertex as a via (`WouldDegenerate` for an outline of three segments or an open end); a via converted to `corner` splits its spline there, and to `smooth` or `curve` changes nothing. `set_handle` (`segment`, `end` `start` or `end`, `offset` in mm from that end point) writes one handle: a line, and the end handle of a conic, give `ConvertFirst`; a spline stores the offset as its handle override (zero is automatic). When the vertex at that end is smooth and the contour has another segment there, that segment's handle at the vertex turns to the opposite direction and keeps its reach (`turned_handle`): the handle length, or for a conic the distance of its control point from the vertex, so an ellipse made of conics stays smooth; a line partner is left alone. A locked partner refuses the run.

## Spline split rule

A split of a spline keeps each half within `SPLIT_MARGIN_MM` (0.1 mm) of the original curve in shape and length. Every command that cuts a spline (`split_segment`, `add_point`, `add_point_at_intersection`, `convert_point` to `corner` on a via) computes all its cuts on the original (`cut_curve`, `cut_at_via`, which set `Cut::arc`), refines every part against the original in `refine_cuts`, then applies the cuts last first in `cut_all`. A Bezier, conic or line cut does not go through this path. A cut on a via reuses it as the vertex.

`refine_part` (`points/refine.rs`) walks a part. Each span between two neighbouring points is sampled 64 times and each sample is compared with the original at the same fraction of the span's own stretch of the original (local registration). A run of consecutive failing samples gets one new via at the original position of its worst sample, placed among the vias by its arc length along the original. The end handles are recomputed on every pass by `stretch_handles`: the control offsets of the original's own cubic between the end and its neighbouring point (de Casteljau), so an explicit handle on the original does not loop a short span. When no span fails, the part is accepted only if its length is within the margin of the stretch it replaces and `registered_gap` (samples matched at the same fraction of the whole length) is within the margin; otherwise a via goes at the middle of the span whose length differs most. Every new point splits a span of the original and each pass adds a point or errors, so the spans only shrink; that the gap then reaches the margin is assumed (Catmull-Rom through points on the original approaches it), not proven, and the whole-part length correction has no argument of its own. There is no cap on points or passes. Measured with the shipped margin: 66 inputs on the test spline (500, 2000 and 8000 mm end handles at three cuts, and 39 random 1 to 6 via splines) and 240 random cases (1 to 7 vias, handles up to 400 mm, single cuts, 2 to 40 equal parts, via to corner, cuts near a via) all finished; shapes stayed within 0.1004 mm, one result measured 0.10017 mm because the walk checks 64 samples per span. Run time grows faster than the point count: the slowest release cases took 2.7 s and 4.8 s (7 zigzag vias, large handles, 80 and 93 points), typical ones 0.1 to 0.6 s, the slowest debug case 86 s. Two errors exist, both `PatternError::Geometry`: a pass that can add nothing because every needed position lies within `LENGTH_TOLERANCE` (1e-6 mm, in space) of the part's start, end or an existing point (spans that short, or a self-crossing at a different arc length) gives `GeomError::Degenerate { what: "split_not_converged" }`; a cut about 1e-6 mm from a via fails earlier with `coincident_points` when the spline is built (6 of 240 near-via cuts of that distance; 1e-8 mm snaps to the via, 1e-4 and 1e-2 mm pass). The walk adds points until the margin holds; it does not search for the smallest set. New vias are `pattern.point` objects inserted in the same transaction, so undo removes them. The handles stored on a half can differ from the cubic offsets at the cut.

Tests: `points/tests/spline_split.rs`; the test splines `GENTLE`, `MEDIUM`, `TIGHT` and `spline_piece` live in `builtin/pattern/fixtures.rs`. Inputs that once failed are tests: a converted Bezier (`count = 3`) cut at 10% and 30%, a one-via spline with a 500 mm start handle cut at 39.6%, a five-via spline with a start handle cut at 23.3%, 100 equal parts of `MEDIUM`, and a via turned into a corner.

Measured on the test splines from (0, 0) to (100, 0) through the vias `GENTLE`, `MEDIUM` and `TIGHT` (a 2000-sample check per half, matched at the same fraction of length; points added and passes are first half / second half; the margin was changed by a temporary edit; a cut on an original via adds nothing). At the shipped margin of 0.1 mm the largest gap is 0.087 mm and the largest length difference 0.087 mm; the 0.087 mm length difference is on `TIGHT`, 37 added points at a 20% cut:

Margin 1 mm:

| Curve | Cut | Points added (first / second) | Passes (first / second) | Largest gap (mm) | Length difference (mm) |
|---|---|---|---|---|---|
| gentle | 20% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| gentle | 37% | 0 / 0 | 1 / 1 | 0.256 | 0.011 |
| gentle | 50% | 0 / 0 | 1 / 1 | 0.143 | 0.004 |
| gentle | 80% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| medium | 20% | 0 / 0 | 1 / 1 | 0.595 | 0.149 |
| medium | 37% | 1 / 0 | 2 / 1 | 0.448 | 0.084 |
| medium | 50% | 0 / 0 | 1 / 1 | 0.899 | 0.113 |
| medium | 80% | 0 / 0 | 1 / 1 | 0.595 | 0.149 |
| tight | 20% | 0 / 0 | 1 / 1 | 0.405 | 0.054 |
| tight | 37% | 0 / 0 | 1 / 1 | 0.489 | 0.035 |
| tight | 50% | 0 / 0 | 1 / 1 | 0.000 | 0.000 |
| tight | 80% | 0 / 0 | 1 / 1 | 0.405 | 0.054 |

Margin 0.1 mm:

| Curve | Cut | Points added (first / second) | Passes (first / second) | Largest gap (mm) | Length difference (mm) |
|---|---|---|---|---|---|
| gentle | 20% | 0 / 2 | 1 / 3 | 0.053 | 0.001 |
| gentle | 37% | 1 / 0 | 2 / 1 | 0.049 | 0.001 |
| gentle | 50% | 1 / 1 | 2 / 2 | 0.022 | 0.000 |
| gentle | 80% | 2 / 0 | 3 / 1 | 0.053 | 0.001 |
| medium | 20% | 0 / 9 | 1 / 5 | 0.085 | 0.016 |
| medium | 37% | 4 / 7 | 3 / 4 | 0.083 | 0.022 |
| medium | 50% | 5 / 5 | 3 / 3 | 0.087 | 0.020 |
| medium | 80% | 9 / 0 | 5 / 1 | 0.085 | 0.016 |
| tight | 20% | 7 / 37 | 5 / 14 | 0.068 | 0.087 |
| tight | 37% | 15 / 27 | 8 / 10 | 0.083 | 0.080 |
| tight | 50% | 0 / 0 | 1 / 1 | 0.000 | 0.000 |
| tight | 80% | 37 / 7 | 14 / 5 | 0.068 | 0.087 |

Margin 0.25 mm:

| Curve | Cut | Points added (first / second) | Passes (first / second) | Largest gap (mm) | Length difference (mm) |
|---|---|---|---|---|---|
| gentle | 20% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| gentle | 37% | 1 / 0 | 2 / 1 | 0.049 | 0.001 |
| gentle | 50% | 0 / 0 | 1 / 1 | 0.143 | 0.004 |
| gentle | 80% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| medium | 20% | 0 / 5 | 1 / 4 | 0.158 | 0.029 |
| medium | 37% | 2 / 0 | 3 / 1 | 0.108 | 0.018 |
| medium | 50% | 3 / 3 | 3 / 3 | 0.096 | 0.003 |
| medium | 80% | 5 / 0 | 4 / 1 | 0.158 | 0.029 |
| tight | 20% | 4 / 29 | 3 / 22 | 0.128 | 0.249 |
| tight | 37% | 7 / 20 | 6 / 16 | 0.198 | 0.237 |
| tight | 50% | 0 / 0 | 1 / 1 | 0.000 | 0.000 |
| tight | 80% | 29 / 4 | 22 / 3 | 0.128 | 0.249 |

Margin 0.5 mm:

| Curve | Cut | Points added (first / second) | Passes (first / second) | Largest gap (mm) | Length difference (mm) |
|---|---|---|---|---|---|
| gentle | 20% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| gentle | 37% | 0 / 0 | 1 / 1 | 0.256 | 0.011 |
| gentle | 50% | 0 / 0 | 1 / 1 | 0.143 | 0.004 |
| gentle | 80% | 0 / 0 | 1 / 1 | 0.172 | 0.010 |
| medium | 20% | 0 / 2 | 1 / 3 | 0.294 | 0.065 |
| medium | 37% | 1 / 0 | 2 / 1 | 0.448 | 0.084 |
| medium | 50% | 1 / 1 | 2 / 2 | 0.196 | 0.006 |
| medium | 80% | 2 / 0 | 3 / 1 | 0.294 | 0.065 |
| tight | 20% | 0 / 0 | 1 / 1 | 0.405 | 0.054 |
| tight | 37% | 1 / 0 | 2 / 1 | 0.351 | 0.203 |
| tight | 50% | 0 / 0 | 1 / 1 | 0.000 | 0.000 |
| tight | 80% | 0 / 0 | 1 / 1 | 0.405 | 0.054 |
