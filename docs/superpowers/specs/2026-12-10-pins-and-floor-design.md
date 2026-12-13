# Pins on objects and the floor: design

## Intent

The owner drapes cloth with pins and needs them to behave as pins do in garment work. In the owner's words: "Pins have two sides. The object they are attached to and the object they are binding. They should always move with the object they are attached to. The object they are binding has a physics goal to get to that location during simulation." And: "You pin pieces to other objects. For example, you could pin cloth to the dummy, or to another cloth."

The owner also asked for a floor: "We should just constantly treat the world as having a floor plane, so objects cannot have negative height", narrowed to "Let primitives go below the floor. Just nothing simulated does." The floor "should not be visible"; the ground grid shows where it is.

This part comes before the GPU solver (owner: "1"), so the GPU solver is written once against the final pin and floor model.

## What part 3.4 built, and what changes

Part 3.4 built a pin as a cloth vertex fixed at a point in space (`sim.pin`: `piece`, `anchor` in the piece's pattern plane, `held` in world millimetres). The solver treats it as a fixed vertex, so a run starts with that vertex jumped to its pin. A 3D placement change carries `held` with the piece, and Reset Cloth moves pins onto the flat piece. All three change.

## Goals

- A pin has two sides: the cloth it holds (its piece and a spot on that piece) and what it is pinned to: a primitive, another cloth, or a point in space. Later the dummy.
- A pin always moves with what it is pinned to. Editing the held piece, in 2D or 3D, never moves the pin.
- During a run the held cloth is pulled toward the pin by a spring of the pin's strength. The cloth is never placed at the pin directly.
- A pin between cloths (two pieces, or two spots of one piece) pulls both sides toward each other, each side with its own strength, equal by default (owner: "make the pin force for both sides variable and default to a 50 50 split"). A primitive, the dummy or a point in space is never pulled: its side's strength is greyed out and ignored (owner).
- Each pin has a strength in the property panel when the pin is selected; the default is very strong (owner).
- A flat floor at height 0 that every simulated cloth vertex collides with, with the contact and friction of a primitive's surface. Nothing draws it. Primitives may go below it.

## Non-goals

- Pinning to the dummy (no dummy exists yet; the pin model must take it without a file change of meaning).
- Sewing.
- A switch or a height setting for the floor.
- Pins that move a primitive.

## Owner decisions

- Pins are made with two clicks of the Pin tool: the spot on the cloth, then the spot on what it is pinned to ("1. is fine.").
- A second click on empty space pins to that point in space; existing pins keep working as space pins (owner chose option 1).
- A strength setting on each pin; default very strong.
- Cloth pinned to cloth pulls both sides, each with its own strength, 50/50 by default. This replaces an earlier one-way pull and a Flip Pin button; "We can remove the flipping."
- A cloth may be pinned to itself at any split: "Different parts of the cloth should be able to be pinned to itself, with the pin behaving appropriate. Its on the user to not do anything crazy with it."
- Each pin shows a thin line to the spot it holds, and the line follows the pointer between the two clicks.
- Built before the GPU solver.
- The floor affects only what is simulated.

## Approaches considered

- **Pull by a spring in the step's energy (chosen).** Each pin adds a quadratic energy, strength / 2 times the squared distance from the held vertex to the pin's current place, to the incremental potential, as the grab drag already does (`GRAB_STIFFNESS_N_M`). The solver stays one minimisation; a very strong spring settles within a fraction of a millimetre and never jumps the cloth.
- **A moving fixed vertex.** The held vertex is fixed and moved toward the pin a little each step. Rejected: it is still a hard constraint, so the cloth cannot sag from a weak pin, and the owner's rule is a goal, not a constraint.
- **A one-way pull for cloth to cloth.** Replaced: with no opposite force, a cloth pinned to itself or two cloths pinned to each other are pushed from outside for ever (measured: 29 of 40 self-pin layouts and 3 of 11 pairs never settle).

## Design

### What a pin stores

- The held side, as now: `piece` and `anchor` (a point in that piece's pattern plane, millimetres). The held vertex is the mesh vertex nearest the anchor, as now.
- The pinned-to side:
  - **Space:** a world point, millimetres. Pins saved by part 3.4 read as space pins at their stored `held` point, with the default strength, so old files open unchanged in meaning.
  - **A primitive:** the primitive's id and the point in the primitive's own frame (before its position, rotation and scale). Moving, turning or scaling the primitive carries the pin; changing a size keeps the pin's place in that frame.
  - **Another cloth:** the other piece's id and a point in that piece's pattern plane, millimetres. The pin's place each step is that pattern point mapped through the other cloth's current positions (the triangle of its flat mesh that holds the point, by barycentric weights). A pattern point survives a remesh, and a rigid 2D motion of that piece moves the point with it, as it moves a held anchor. A pattern point left outside its piece by a 2D edit uses the nearest point of the piece's mesh.
  - **The same cloth** is allowed: a spot pinned to another spot of its own piece.
- `strength`: the spring stiffness, newtons per metre, from 0 to 100,000 (0 does not pull that side, owner); default very strong (owner), set by measurement: the smallest round value at which a pin carrying the whole weight of a 500 mm square of the default fabric rests within 0.5 mm of its place; measured as 1,000.

- `target_strength`: the stiffness with which what the pin is pinned to is pulled toward the held spot, newtons per metre, same range and default as `strength`. Read only when the pin is pinned to a piece; otherwise the property panel greys it out, by a rule of the parameter schema that any kind may use (owner).

### What moves a pin

- Only its pinned-to object. Editing the held piece never moves a pin: the after-edit rule no longer carries pins with a 3D placement change, and Reset Cloth leaves pins where they are. The held anchor still follows a rigid 2D motion of the held piece in its pattern plane, as now, so it stays on the same spot of the cloth.
- Deleting what a pin is pinned to removes the pin, in the same undo step (as deleting the held piece does now).

### The pull during a run

- The pull is a plain spring: its force is the pin's strength times the distance from the spot to the pin, with no upper limit (the owner's pick, from measurement). A weak pin therefore sags in proportion to the load, a pin of any strength holds any weight, and a pin far from its spot brings the cloth across almost at once.
- The floor wins over a pin: a pin's place below height 0 is raised to the floor plus the collision thickness before it pulls.
- A pin's place on a primitive or a cloth is its clicked point moved out along the surface normal by the collision thickness, so the pin and the surface contact do not fight.
- Cycles are allowed (a piece pinned to itself, A pinned to B and B pinned to A). With equal strengths the two pulls are equal and opposite and act along one line, so a pin neither pushes nor turns the cloth from outside (measured: 27 of 27 layouts settle). Unequal strengths in a cycle may keep the cloth moving (measured: 19 of 56 self-pin runs, 6 of 44 pair runs); the owner leaves that to the user.

- Each step, the solver computes every pin's place: a space point as stored; a primitive point through the primitive's placement; a cloth point through the target's positions. For a pin between cloths, the part of the pull both sides share (the smaller strength) is one energy of the step's own positions, the 2 mm offset turning with the target's triangle; the stronger side's excess pulls toward the other side's position at the start of the step, so the Hessian stays symmetric.
- The held vertex is a free vertex with the pin's spring added. No vertex is fixed any more.
- A primitive edited during a run restarts the run as any edit does now, so the pin follows from the next step.

### The floor

- The solver treats the half-space below height 0 as a solid: every cloth vertex gets the same one-sided penalty and friction against the plane y = 0 as against a primitive (`contact`), with the same collision thickness. It applies in every run, to every cloth, and to nothing else. Primitives may stand below it.
- The floor is never drawn and cannot be picked or selected.

### The Pin tool

- First click on a cloth spot starts a pin; a line from that spot follows the pointer until the second click.
- Second click: on a primitive, on a cloth (including the same one) or on empty space, sets the pinned-to side. On empty space the point is where the pointer ray meets the plane through the first spot facing the camera.
- Escape or a tool change cancels a started pin. One pin is one undo step.
- A click on an existing pin selects it (the property panel shows its strength); Delete removes it. The rest of the tool's rules (blocked by a primitive in front, locked pieces) stay as part 3.4 built them.

### Drawing

- Each pin is drawn at its place (its pinned-to point), as now. The held spot is drawn joined to it by a line, so it is clear what is pinned where.

## Constraints

- The engine invariants hold: commands with undo, stable ids, the flat pattern as the rest state, millimetres in the document and SI in the solver, deterministic stepping, the sim crate headless.
- The pin kind changes its stored values, so the simulation section's version goes up by one and older files read as described above.
- The solver's speed in Normal mode must not get worse by more than the run-to-run spread of the timing check.

## Exit check (through the window)

- A square piece is pinned at two corners to a sphere and at one corner to a point in space, and simulates to rest; the sphere is then moved by typing its position, and after the next run the two corners rest within 1 mm of their new places.
- A second piece is pinned to the first; when both have settled, its pinned spot rests within 1 mm of its place on the first.
- A piece dropped beside the cube settles on the floor with no vertex below height 0 less the collision thickness.
- A weak pin lets its corner hang visibly lower than a strong one under the same load.
- The project is saved and reopened with every pin's target and both strengths.

## Calls made by the designer, open to the owner

- A pin's pull has no upper limit: a limit that slows a far pin to about a second lets a weak pin sag no more than half a millimetre before it lets go. The owner chose the plain spring.
- The floor wins over a pin below it.
- A pin on a surface sits one collision thickness off it.
- Cycles of cloth-to-cloth pins are allowed.
- Cloth that starts below the floor rises out at the bounded speed a cloth starting inside a primitive already does (the contact push cap).
- Deleting what a pin is pinned to removes the pin.

## Left to the builder

- Field names and the stored form of the pinned-to side.
- How the property panel shows the pinned-to side (read-only is enough).
- The line's look.
