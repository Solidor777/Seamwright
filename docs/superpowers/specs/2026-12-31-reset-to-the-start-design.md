# Reset Cloth goes back to the start

**Asked for (the owner's words):** "Typically if we want better settling after an edit, we would reset the 3d arrangement. There should be a button in the toplbar for this [...] where it resets the piece to its arrangement point and last position before it was ever simulated. This allows us to cleanly drape it again."

## What the user sees

- The bar along the top of the 3D view has a Reset Cloth button with the icon of the grid's button. It works on the selected pieces, or on every piece when none is selected. The grid keeps its button.
- After a reset a piece is flat, where it was placed when it was first simulated, also when it was moved in 3D after that. One undo brings back the drape and the place.
- A piece that was never simulated stays where it is. After a reset, the next first simulation sets a new start.
- A 2D edit never moves the start in the world: moving or turning the piece in the 2D view leaves the place a reset goes to.
- A drape saved in a file from before this change has no known start. It resets flat at the piece's present place, as it does today.
- Pins stay where they are.
- The tooltip says that the pieces go flat, back to where they were before they were first simulated. The name stays Reset Cloth.

Arrangement points do not exist yet. When they do, a piece put on one has that as its placement, so the same rule takes it back there.

## Approaches

- **Keep the start on the stored cloth (chosen).** The stored cloth exists from the first simulation to the reset, which is the time the start has a meaning. Limit: an edit that lays a piece flat (a flip) also ends its start.
- **Keep it on the piece.** It would outlive the cloth and need clearing in each place that ends a drape.
- **Read it from the undo history.** Lost at save, reload and the undo limit.
