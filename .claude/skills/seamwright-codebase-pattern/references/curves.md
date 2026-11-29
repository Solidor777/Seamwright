# Curve editing commands and the curvature mode

`builtin/pattern/curves.rs` holds `pattern.bend_segment`, `pattern.scale_curvature`, `pattern.smooth_corner` and `pattern.reduce_points`. Every one ends with `check_pieces` inside `edit_active`; a failure changes nothing and leaves no undo step. A locked target refuses the whole run (`ensure_unlocked`).

## Bend

- `segment`, `t` (fraction of the segment length, 0 to 1), `to` (point, mm). The curve is moved so that it passes through `to` at the parameter found by `path.point_at_length(t * len).t`.
- Bezier: with `u` that parameter and `d` the offset from the curve point to `to`, the control points move by `k(1-u)d` and `k u d` where `k = 1 / (3u(1-u)((1-u)^2 + u^2))`. Handles are offsets from their end points, so each handle changes by that amount minus its end point's move (none).
- Conic: `handle_start += d * D(u) / (2 w u (1-u))`, with `w` the weight and `D(u)` the rational basis denominator.
- Spline: the via nearest to the grabbed length (`path.length_at(i, 1.0)`) moves by `d`; a spline with no via gets one at `to`. A line becomes a Bezier.
- The canvas drag re-runs the command each frame with the press's `t` and the cursor, so the last run puts the curve through the cursor exactly.

## Scale curvature

`factor` scales the curvature: a Bezier's two handles are multiplied by it; a conic's control point moves to `M + factor (P1 - M)` with `M` the chord midpoint; each via of a spline moves so its distance from the chord line (start to end) is multiplied by it, and the spline's own handles are unchanged. The lock check includes the vias. A line is refused.

## Round a corner

`point`, `length` (mm along each segment from the vertex), `curvature` (handle length factor, dimensionless). The two segments meeting at the vertex are cut at `length`, their short parts replaced by one Bezier whose handles are tangent times curvature times length; both new end points are smooth. The vertex is removed. On a closed contour whose corner is the first vertex the new segment is appended instead of inserted in place.

## Reduce

- Scope: explicit `segments` (locked target refuses), else the selection, else every unlocked piece; pieces and contours expand to their segments and locked segments inside an expanded scope are skipped.
- Splines: `reduce_spline_vias`, locked vias always kept. Chains: runs of two or more Beziers joined at smooth, unlocked vertices go through `reduce_cubic_chain`; locked vertices are pinned; a run is linear (no wrap past the closing vertex). Nothing to remove is `Ok` with no undo step.
- Targets: `mode` `ratio` (the share of the removable points that are kept, so a lower ratio removes more; each curve keeps `ceil(ratio x removable)`) or `tolerance` (mm).
- `CommandDef::suggest` (`SuggestFn`, `suggest_reduction`): plans at 0.2 mm and returns `{mode: ratio, ratio}` with `ratio = max(kept - 0.5, 0) / removable` (`kept` is the count the tolerance keeps) summed over jobs, or `None` when nothing would be removed. The parameter prompt always opens for a command with a `suggest` function and shows "Suggest".

## Canvas

Mode `canvas.mode_curvature` ("Edit Curvature", shortcut C): `CanvasMode::Curvature`; a press on a segment starts the bend drag (`canvas/drag.rs`), one `GestureId` per drag. Tool `pattern.round_corner` ("Round Corner", `Icon::CIRCLE_HALF_STROKE`) picks a point, then a pointer distance or typed `length`, and runs `pattern.smooth_corner`.

## Tests and fixtures

`curves/tests.rs`; fixtures in `builtin/pattern/fixtures.rs` (`GENTLE`, `MEDIUM`, `TIGHT`, `spline_piece`, `spline_piece_segment` and the helpers `curves` tests use); `canvas/tests/curves.rs`; `app/tests/suggest.rs`. A choice option label must differ from every field label of its prompt, or the prompt fixtures find two nodes.
