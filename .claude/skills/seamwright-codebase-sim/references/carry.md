# The drape after a 2D edit

The rule is `keep_cloth_in_step` (`rule.rs`); the carrying is the module `carry` (`carry.rs`, `carry/smooth.rs`). Idea: Umetani, Kaufman, Igarashi and Grinspun 2011, "Sensitive Couture for Interactive Garment Modeling and Editing". The flat pattern stays the rest state: a changed cloth is too long or too short until a run settles it.

## Which pieces

A piece with an unchanged particle distance and unchanged sampled rings is left alone. An unchanged particle distance, kept segments (`keeps_segments`: the same contours in order, each with the same role, closed flag and segment ids) and a rigid motion of the sampled points are absorbed into the placement. Every other changed piece is carried. A hole turned into an internal line moves no sampled point, and `keeps_segments` is what stops it reading as no motion.

## Move, or mesh again

- **Segments kept.** `move_mesh` gives each boundary vertex its old contour, segment and share of the segment's length on the new outline (matched by `nearest_place`), and moves the inner vertices by the smooth fill of the boundary's displacements. The 3D positions stay.
- **Flat.** Every moved triangle turned over (a flip): no cloth.
- **Must mesh again** (no cloth when the mesher refuses): the segments changed, the particle distance changed, any triangle turned, or the moved mesh fails `cloth_fits`.
- **Worn** (`Wear::score` above 1): least angle under 7 degrees, longest edge over 2.5 particle distances, or mean triangle area under 0.23 of the equilateral triangle's. The new mesh replaces the moved one only when it can be made and its score is at most 0.75 of the worn one's, so a pattern with a sharp corner keeps its mesh through a drag.
- **A new mesh** (`mesh_again`) samples the seams' finer edges (`edge_samples`). A vertex within 0.25 particle distances of the old mesh takes the drape's position there; the others take the smooth fill.
- **Smooth fill** (`smooth::fill`): Laplace's equation on the flat mesh with cotangent weights (Pinkall and Polthier 1993), used for displacements and for positions.

## What the rule writes

- The cloth is written with `tx.set` on the same object, only for values that differ, never removed and inserted: a drag is one gesture, and repeated sets of one value merge into one undo entry.
- Each seam with a side on a carried piece keeps `sewn` and loses its `pulls`. A removed cloth, or a changed piece with no stored cloth, clears both.
- With the segments kept, the anchors of the pins held on the piece and the pinned points of the pins pinned to it stay at the same triangle and weights (`carry_point`). With the segments changed they keep their stored 2D points.
- A seam edit alone runs no carry, so a finer seam edge arrives with the piece's next new mesh.

## Cost and known limits

- Scopes: `sim.keep_in_step` (the rule), `sim.carry` (one piece), `sim.carry_mesh` (meshing again).
- The moved mesh's inner vertices depend on the step size of a drag: a drag out and back returns them only nearly: 0.019 mm off on a 100 x 60 mm piece with a corner dragged by (-30, -24) mm in 60 steps each way, and half that in 120 steps.
- An outline dragged across a hole or an internal line cannot be meshed, so the piece lies flat until the edit is undone.
