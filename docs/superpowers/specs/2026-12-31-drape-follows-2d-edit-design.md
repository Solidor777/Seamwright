# The drape follows a 2D edit

## Intent
Goal: a tube skirt of two rectangles, sewn at the sides and draped on a cone, keeps its drape when its pattern is edited in 2D, and takes the new shape when it is simulated. A designer changes a length or a width and sees the result on the drape, with no new sewing from flat.

Today any 2D edit other than a move or a turn removes the drape of the piece, marks its seams not sewn, and so takes gravity off the whole garment until the seams close again.

## Approaches
| Way | Good | Bad |
|---|---|---|
| A. Keep the mesh, move its 2D points with the outline, mesh again only when needed | The 3D shape does not change at the edit, so closed seams stay closed and nothing new overlaps. No error builds up over the steps of a drag | Needs a map from the old outline to the new one |
| B. Mesh again at every edit and read each new point from the old drape | Good triangles always | A drag is one edit per frame, so each frame smooths the drape a little more |
| C. Mesh again and read the drape at the same pattern coordinates | No map | Cloth outside the old outline is invented and can start inside the cone or the other piece |

Chosen: A, with C as its second step for the cases A cannot serve. After the 2D points have moved, the old mesh covers the new outline, so C then has almost nothing to invent. Source of the idea: Umetani, Kaufman, Igarashi and Grinspun 2011, "Sensitive Couture". The prediction of the new equilibrium in that paper is not built: the solver reaches it by running.

## Behaviour
1. **A dragged point or edge, a changed curve, a scale:** the drape stays where it is in 3D. The cloth is then too long or too short for its new pattern, and Simulate settles it.
2. **A split edge, an added or removed point, hole or internal line, a new particle distance:** the piece gets a new mesh laid on the old drape.
3. **Seams:** a sewn seam stays sewn, so gravity stays on. A seam that was not sewn stays not sewn.
4. **Pins:** a pin stays on the same spot of the cloth, on the held side and on the target side.
5. **Simulate** acts as it does today: a 2D edit turns it off unless "Resume after 2D edits" is on.
6. **Undo** brings back the pattern and the drape as they were.
7. **Reset Cloth** is the way to make a piece flat.
8. **Flip** still makes the piece flat, since its front then faces the other way.
9. A piece with no drape is laid out flat as today.

## How
All of it happens in the after-edit rule of the simulation crate (`keep_cloth_in_step`), where the piece is made flat today. Commands do not change.

**Moving the 2D points.** Applies when each contour of the piece keeps its list of segments.
- A mesh vertex on a contour keeps its segment and its share of that segment's length, and goes to that place on the new contour.
- The displacement of the inner vertices is the solution of Laplace's equation on the mesh, with the displacements of the contour vertices given. It is smooth, needs no rule for holes, and is zero where nothing moved.
- Triangles and 3D positions are not touched.

**Meshing again.** Applies when a list of segments changed, when the particle distance changed, or when the moved mesh is no longer usable: a triangle turned over, an angle too small, or an edge too long or too short for the particle distance. The limits follow from the values the mesher itself aims for, and are set after a reading.
- The new outline is meshed with the seam-aware edge samples the flat mesh uses.
- A new vertex inside the old mesh (moved first when that was possible) takes its 3D position from its triangle by barycentric weights (`locate`).
- The other new vertices, in a filled hole or beyond the old outline, take the smooth fill of their neighbours: the same Laplace solve, on 3D positions. They start pressed together beside the drape and spread when simulated, so no loose flap starts inside the cone.

**Seams.** The `sewn` flag is kept. The stored pulls are cleared, since they belong to the old list of ties.

**Pins.** The anchor and a pinned point on a piece are read as a triangle and weights in the old mesh and written back from the moved one.

**Shared code.** One Laplace solve serves both steps. `locate`, `piece_rings`, the mesher and the edge samples are used as they are. A new module beside the rule holds the moving and the re-meshing.

## Limits accepted
- A very large change starts strained and takes longer to settle.
- A new mesh cuts the old folds slightly differently, so a point can start up to a fold's sag inside a solid. The contact pushes it out at its bounded speed.
- The piece on the other side of a seam keeps its own mesh.

## Proof
First the skirt is run once, end to end, and its pictures and numbers are looked at, before any test is written: drape on the cone, drag a hem 100 mm down, simulate; drag a side 40 mm out, simulate; undo.

Then, one test per situation:
1. The exit, through simulated clicks and drags: the skirt on the cone follows a hem drag. The hem ends lower, both seams stay closed, no vertex is deep in the cone.
2. A dragged point leaves every 3D position as it was, and the 2D points lie on the new outline.
3. A long drag out and back returns the 2D points to within a small stated distance.
4. A split edge, and a filled hole, keep the drape on the old surface.
5. A sewn seam stays sewn, and an unsewn one stays unsewn.
6. A pin keeps its spot.
7. The changed mesh survives save and load, which checks a cloth against its outline.

Existing tests that expect a flat piece after such an edit are changed to the new behaviour, or cut where one above covers them.

A drag must stay within a frame at 60 frames a second on a piece of about 650 vertices. A profile shows it.

## Calls made here
- Edited seams stay sewn. A user who changes a hem does not expect the skirt to float.
- "Resume after 2D edits" keeps its default, off.
- Flip keeps its flat result.
