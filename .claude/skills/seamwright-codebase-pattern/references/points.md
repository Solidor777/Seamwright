# Point editing

`builtin/pattern/points.rs` (commands) and `points/refine.rs` (spline split refinement). Tests: `points/tests/`.

Commands (`builtin/pattern/points.rs`: `pattern.add_point`, `split_segment`, `add_point_at_intersection`, `add_curve_point`, `straighten_segment`, `convert_point`, `curve_to_curve_points`). The target is the `segment` or `point` parameter, else the last selected object of that kind. Edits are in place: a split keeps the segment's id as the first part and lists a new second segment after it; a merge keeps the first segment's id. Several splits run last first, and every cut must lie strictly inside the segment (`OutOfRange` `length`), except a centred `every_length`, which keeps the cuts that do. A new vertex is smooth unless the segment is a line. Beziers and conics split exactly. A spline split keeps the vias before the cut in the first half; a cut on a via reuses it as the vertex; each half takes the control offsets of the cubic span holding the cut as its handle at the cut. A spline split keeps the curve (rule below). Crossings at a segment end add nothing; none inside gives `NoIntersection`. `add_curve_point` on a Bezier or conic gives `ConvertFirst`; `straighten_segment` on a line gives `NotCurved`. `convert_point`: `smooth` aligns both handles at the vertex to the in and out bisector, keeping lengths (a line has a third of its chord and becomes a Bezier); `curve` merges the two segments into one spline with the vertex as a via (`WouldDegenerate` for an outline of three segments or an open end); a via converted to `corner` splits its spline there, and to `smooth` or `curve` changes nothing.

## Spline split rule

`split_segment` calls `refine_cut` for a spline after `cut_curve`. The cut gives each half the vias on its side and the control offsets of the cubic span holding the cut as its handle at the cut. `refine_part` then walks each half with 64 samples per cubic span and compares every sample with the original curve (`SegmentData::path`) at the same fraction of the length of the original part the half replaces (`(0, cut)` and `(cut, total)` mm), not at the same curve parameter. A run of consecutive samples farther than `SPLIT_MARGIN_MM` (0.1 mm) gets one new via at the original position of its worst sample, inserted in the span that sample lies in. The whole half is walked again after each pass that added points. The walk ends when a pass finds every sample within the margin and the half's length within the margin of the length it replaces. There is no cap on the points or passes. A failing sample whose original position already holds a point gives `PatternError::Geometry` with `GeomError::Degenerate { what: "split_not_converged" }`: that is a defect to report, not to cap. An explicit (non-zero) handle at an end of a half keeps its direction and is scaled by the chord of the span now next to it, because a long handle on a short span loops the curve and the walk then diverges. New vias are `pattern.point` objects inserted in the same transaction, so undo removes them.

A command that cuts a segment several times (`pattern.split_segment` with a count, `pattern.add_point_at_intersection`) splits last cut first, and each cut is refined against the part it cuts, so the whole can drift from the first original by up to the margin per cut.

Measured on the test splines from (0, 0) to (100, 0) through the vias `GENTLE`, `MEDIUM` and `TIGHT` in `points/tests/mod.rs` (a 2000-sample check per half; points added and passes are first half / second half; a cut on an original via adds nothing):

Margin 1 mm:

Margin 0.1 mm:

Margin 0.25 mm:

Margin 0.5 mm:
