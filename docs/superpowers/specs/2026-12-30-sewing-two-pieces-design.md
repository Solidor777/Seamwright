# Sewing two pieces together: design

## Why

A pattern maker picks two edges and says that they are sewn. Simulate pulls the edges together and holds them, so flat pieces become a garment.

Goal: two squares sewn at one edge hang over a cube. Two rectangles sewn at their sides close into a tube round a cone. The skirt that follows a 2D edit has a design of its own.

A failure would be: a seam that shows a slot when it is closed, a garment thrown about by its seams, a seam that a small change of the outline destroys, or a tool that needs its tooltip read before it can be used.

## What the user does

- **Sew** (2D tool): click an edge, then the edge it is sewn to. The half of the edge that is clicked says which end the seam starts from, so a click near matching ends gives a seam without a twist. While choosing, the edge under the pointer lights up, an arrow shows its direction, and a readout shows both lengths and the difference. A target that cannot be used turns red, and the status bar says why. Escape takes back one click, and with no click left it ends the tool. (settled while planning): today Escape ends any tool and Backspace takes back a click, so a tool says in its definition that Escape steps back. The other tools stay as they are.
- A refused target is one of: no edge under the pointer, the first edge again, or a stretch that overlaps the first side. (settled while planning)
- **Free Sew** (the same tool slot, in its hold menu): four clicks, the start and end on the first outline or line and the start and end on the second. The fourth click snaps to the length of the first side. A length can be typed; the next click then gives only the direction, as in the polygon tool. (settled while planning)
- Round a closed outline a Free Sew side runs the shorter way between its two clicks. A stretch longer than half of an outline is sewn as two seams. (planned so; the owner decides)
- **Seams** are coloured lines beside their edges in the 2D view, one colour for each seam, with a notch at the start of each side, and lines on the cloth in the 3D view. **Show Seams** turns both off. (settled while planning): the line runs 4 points inside the outline, or to the left of an inner line's direction. Its colour comes from the seam's id. A seam that is not drawn cannot be clicked, and a box never selects one.
- A seam is selected by a click on its line in either view, or in the object list. Its properties are both lengths and their difference (read only) and **Reverse**. Delete removes it. In the 2D view the ends of a selected seam can be dragged along the outline. A dragged end stops before the other end. (settled while planning): the lengths are lines of text and Reverse is a button, not property rows, because a value that nobody can edit has no row.
- **Check Seams** turns a seam to the warning colour when its sides differ by more than a set length, 3 mm unless changed. It starts off. (planned so; the owner decides)
- Sides of unequal length are allowed. The longer one is spread evenly and gathers.
- Names are short. What a tool does in full is its tooltip. (settled while planning): a tool's definition gets that text, since a tool's tooltip holds only its name and shortcut today.
- The tool slot is the one the 3D view has for commands, extended to hold tools. (settled while planning)

When Simulate starts with an open seam, the sewn pieces float while their edges join, for about a second, and then fall. A pattern maker sees the garment close first and drape second.

## Limits of this part

- One to many, many to many, notch snapping and automatic sewing come with the remaining sewing modes. So does sewing by clicks in the 3D view, where no edge can be picked yet.
- Fold angle, tension, tape and layer order at seams come with the layer and seam work.
- A seam does not resist bending: it folds as freely as a hinge.
- A seam whose ends are matched the wrong way round, so that a piece has to turn over, closes only sometimes. Reverse is the cure.
- In a gather a few ties can stay up to about 6 mm open.

## Approaches

| Way | For | Against |
|---|---|---|
| **Ties that stay (chosen)** | Works on separate meshes and unequal edges; the pin machinery exists; a closed seam opens by about 0.01 mm under the weight of a square | A cost in each step |
| Edges welded before the run | No cost, one surface | Equal vertex counts, sides that already touch, new storage for shared vertices |
| Ties, welded once closed | No cost after closing | Changes the unknowns during a run; storage as above |

Welding stays possible later: it can replace closed ties without a change to the seam in the document.

## The document

- A new kind `sewing.seam` in a new section `sewing`, module `seamwright_doc::sewing`, read through a view like the pattern kinds.
- A seam has two sides. A side is a contour, a start and an end, each a segment id with a fraction of that segment's length from 0 to 1, and the direction it runs. A side may run over several segments and past the point where a closed outline starts. A whole edge is the fractions 0 to 1 of one segment, so both tools make the same kind. (settled while planning): two equal places are a side with no length, less than 0.01 mm. A side round a whole closed outline is written from the outline's start to its end.
- **After an edit.** One after-edit rule keeps seams in step. An edit that leaves the contour's list of segments as it is leaves ids and fractions as they are: a lengthened edge stays sewn whole. An edit that changes the list moves each end to the place on the new contour nearest to where it was: a point added on a sewn edge leaves the seam as it was. A flip keeps which end meets which. (settled while planning): a flip moves points and leaves segments and ids alone, so it needs no work. The rule also moves the ends of a locked seam, because the piece decides. A side that went all the way round still does.
- A side whose contour or piece is gone, or that has no length left, takes the seam with it in the same undo step.
- Copying both sewn pieces copies the seam; copying one does not. Mirrored paste keeps which end meets which. (settled while planning): the pasted seam has no record, because its pieces are flat, and a paste selects the pieces and not the seam.
- A locked piece can be sewn, because sewing does not change it. A locked seam refuses edits.
- One stretch of an edge may belong to several seams.
- A seam records whether a run has finished its sewing phase (below). Reset Cloth on a sewn piece, a changed end, Reverse, and an edit that makes a sewn piece flat again clear the record. (settled while planning): the record is a flag and the pull of each tie, both on the seam object. The run writes them in the same undo step as the cloth. The seam commands, Reset Cloth and the rule that drops a piece's cloth clear them. A list of pulls that does not fit the ties is ignored: each tie then starts at its gap. Neither value shows in the properties.

## The program

- A built-in mod `sewing` in `seamwright-cmd` registers, through the registries a mod uses, the commands to sew, reverse and move an end, the two tools, the delete rule and the after-edit rule. Show Seams and Check Seams are view settings.
- The geometry of a side (its length, points at even fractions, the point nearest to a place) is one set of functions in the pattern module. The tools, the drawing, the properties, the after-edit rule and the solver use it.
- Find point learns a seam's line and its ends in both views, so tests and other programs can click them.

## The simulation

Measured in two trials on the solver with cloth contact: 20 mm particle distance, Normal and Fitting.

- **Ties.** A tie is a plain distance spring between two places on cloth at equal fractions of the two sides. It has no side and no guide, unlike a pin between cloths. Its stiffness is 150,000 N/m for each metre of seam, the length taken on the shorter side, and half of a tie's share at the two ends. This is the cloth's own weft stiffness over one particle distance, so the opening does not depend on the mesh.
- **Spacing.** Sides of nearly equal length get one tie for each vertex of the side with more vertices. On an unequal seam the ties follow the shorter side, one for each of its segments, and the longer edge is sampled finer so that two free vertices lie between ties. Only that edge is finer; the piece keeps its particle distance. The mesher takes the finer sampling as an input for each edge. (settled while planning): "nearly equal" is a difference of at most 2 percent of the shorter side. The ties sit at the vertices the mesh has on the leading side, and at both ends. The finer spacing of an edge is the longer length divided by three times the number of segments of the shorter side. A stored drape keeps the mesh it has: its ties sit between vertices where they must, and the finer edge comes with the next flat mesh, after Reset Cloth or a change of the outline (planned so; the owner decides).
- **Closing.** A tie closes at 250 mm/s to a length of 0 and waits while its pull is at its share of twice the weight of the heavier piece, by the same law as a pin. The pull never builds up. A closed tie is a plain spring with no limit.
- **Contact.** The elements round a tie's two places are left out of contact with each other, on the processor and on the graphics card, through the list that already leaves out linked vertices. Everything else stays in contact. (settled while planning): where several seams meet at one corner, the vertices of all ties at that corner are linked with each other, not only pair by pair.
- **Sewing phase.** Pieces joined by seams, directly or through others, form a group. A group with a seam whose phase is not finished has no gravity. The phase ends when every tie of the group is closed, or when in half a second no tie has become 5 mm shorter. Gravity then returns, open ties keep pulling at the same limit, and the seams record that the phase is over. Friction stays on. A run that starts from a recorded seam has no phase, so an edit during Simulate does not lift the garment again.
- Turning gravity off while seams settle follows the simulation set-up of GarmentCodeData (arXiv 2405.17609), taken as an idea only. In the trials it closed the squares over the cube, both tubes on the cone and the hanging pair in 42 of 42 runs; without it no tube from flat panels closed. No friction and a stronger pull did not close the tubes.
- **Exactly flat pieces.** Cloth in one exact plane cannot buckle, and an unequal seam between two such pieces stays open. A piece that is flat when a sewing phase starts therefore begins with a ripple of at most 1 mm out of its plane, the same on every run. (settled while planning): the ripple is a fixed function of the place in the piece's plane in the world, so parallel layers ripple alike and do not meet. A flat piece in a group whose phase is over gets none.
- **Iterations.** Seams do not raise the iteration limit: the scenes above close with the 4 iterations of Normal. The graphics card has not been measured with ties; the test of its pairs is the first reading. (settled while planning)
- A finished run reloads calm: closed ties start closed, and an open tie starts with the pull it had.
- An edit to a seam does not clear a drape. A running simulation takes it up, and a resting one starts from the drape.

## Tests

One each: the geometry of a side over several segments and past a closed outline's start; the after-edit rule for a split, a deleted vertex, a lengthened edge and a removed piece; copy and paste of a sewn pair; undo; save and load. In the solver: a seam between hanging squares closes and stays closed; the tube from flat panels closes, which fails with gravity on; a belt too short for its post gets its gravity back; a restart of a recorded seam has no phase; the card's pairs equal the processor's with a seam. End to end: two squares sewn with clicks, simulated, closed and at rest on the cube.
