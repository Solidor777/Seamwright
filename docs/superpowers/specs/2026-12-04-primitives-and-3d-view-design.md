# Primitives and the 3D view: design

Sub-milestone 3.1 of Milestone 3, First drape.

## Intent

Milestone 3 brings cloth simulation to Seamwright. The owner wants to grow it in small steps, each one testable on its own, starting with simple solid shapes rather than a human body. Cloth is first tested against a cube, then a cone, then imported meshes. This sub-milestone gives those steps their stage: a 3D view, and solid shapes (primitives) the user can add, place, size and save.

It also brings two program-wide input improvements the owner asked for while shaping it: simple arithmetic in every number field, and a unit choice on every length field.

## The Milestone 3 sequence

Each part is designed and planned only after the one before it is finished.

| Part | Content | Done when |
|---|---|---|
| 3.1 | Primitives, the 3D view with a fixed camera, the transform gizmo, the object list, arithmetic in fields, per-field units (this document) | a scene of primitives is built, saved and reopened unchanged |
| 3.2 | Camera controls: orbit, pan, zoom, preset views, focus on selection | |
| 3.3 | One square piece on a cube: piece meshing, the accurate reference solver, collision with primitives, the Simulate switch, typed 3D placement of pieces, solver checks | a square drapes over a cube and settles believably |
| 3.4 | Two squares sewn together: sewing relations, direction reversal, length mismatch check | two sewn squares hang the same way |
| 3.5 | A tube skirt on a cone, and 2D edits carried into 3D | the skirt hangs on the cone and follows a 2D edit |
| 3.6 | Mesh importer, OBJ and glTF, with scale and unit handling | an imported mesh collides like a primitive |
| 3.7 | Arrangement points on primitives and imported meshes | pieces are placed around a body from points |

Recorded for later parts (agreed with the owner, not built in 3.1):

- **Simulate switch.** One on-off switch runs the simulation. With it on, the 3D drag tool grabs cloth; with it off, the same tool moves pieces. Starting any 2D edit of a piece turns the switch off. A preference, "resume simulation after a 2D edit", default off, turns it back on when the edit ends. While the switch is off, a 2D edit rebuilds the piece's 3D mesh at once, keeping its current draped shape where it can. Reset puts pieces back to their placed positions and leaves the switch off.
- **Cloth model.** The membrane and bending model in the architecture document stands: stretch and shear measured per triangle in warp and weft directions, hinge bending across shared edges. Code from the open 3D suite may be ported (solver loop, linear solve, collision, its 2D constrained triangulation), checking each file's licence header; its spring model is not used.

Roadmap changes that go with this document: Milestone 3 is listed as the parts above; Avatar and animation becomes Milestone 4, carrying the resizable avatar and arrangement points for its avatar; the milestones after it are renumbered by one.

## Goals

1. A 3D view panel shows the active document's primitives, lit, on a ground grid, from one fixed camera.
2. The user adds a cone, cube, capsule or sphere from the menu or the toolbar.
3. The user selects primitives by clicking them in the 3D view or the object list, and moves, rotates and resizes them with a standard transform gizmo.
4. The property panel shows a primitive's position, rotation, overall scale and shape sizes, all typed directly.
5. Every number field in the program accepts simple arithmetic.
6. Every property (a named group of fields in a panel) that holds lengths has its own unit dropdown, remembered in the layout.
7. An object list panel lists the document's pieces and primitives; the 2D canvas, the 3D view and the list share one selection.
8. Primitives are saved in the document and every change to them is one undo step.

## Non-goals

- Camera movement (part 3.2). The fixed camera is the only view in 3.1.
- Any simulation, collision or cloth (part 3.3 onwards).
- Realistic materials and lights (the rendering milestone).
- Units inside arithmetic (`10cm + 5mm`), variables and formulas (the parametric drafting milestone's formula language).
- Renaming, hiding, copying, pasting or duplicating primitives; box or lasso selection in 3D.
- A CPU drawing fallback for the 3D view.

## Anti-goals

- A primitive whose collision shape differs from what is drawn. Shapes stay exact (see Shapes), so part 3.3 can collide against true surfaces.
- A unit setting that silently changes stored values. Storage is always millimetres and radians; units change only what is shown and how typed text is read.
- Arithmetic that writes a value the user did not see. The field shows the result before it is written.

## Constraints

- All rules of the architecture document hold: registries for every built-in, headless engine crates, commands for every edit, stable ids, millimetres and radians in the document.
- The 3D renderer and gizmo maths live in `seamwright-render` and run without a window. Only `seamwright-ui` touches egui.
- Pinned versions: egui 0.37, wgpu 30, glam 0.34. No new dependency is needed; adding one needs the owner's consent.
- Every new command has a run, undo and compare test; every new non-internal command has an exit case row.

## Approaches considered for the gizmo

1. **Own gizmo (chosen by the owner).** Standard look: red, green and blue axis arrows to move, rings to rotate, end boxes to resize. Hit testing and drag maths in `seamwright-render`, drawn by the 3D renderer. Moderate work; reused for piece placement in part 3.3.
2. **Drag tools without a gizmo.** Move, rotate and scale by dragging in the screen plane, like the 2D tools. Cheaper, but imprecise in 3D, and likely replaced later.
3. **The ready-made gizmo library** (transform-gizmo-egui 0.11.0) was dropped before the choice: its manifest requires egui 0.36 and glam 0.32, against the project's 0.37 and 0.34.

## Design

### World space

Millimetres, right-handed, Y up. The ground is the plane Y = 0. The 2D pattern plane is unrelated to world space until pieces are placed (part 3.3).

### Primitives in the document

A new built-in mod with the namespace `scene` registers a section and four kinds: `scene.cone`, `scene.cube`, `scene.capsule`, `scene.sphere`. Every kind has these parameters:

| Parameter | Type | Stored as |
|---|---|---|
| `position` | 3D point | millimetres, the shape's base centre for cone and cube, its centre for capsule and sphere |
| `rotation` | three angles | radians, applied around X, then Y, then Z, about the world axes |
| `scale` | number, ratio | uniform, multiplies every size; default 1 |

and its own sizes, all lengths in millimetres:

| Kind | Sizes | Shape at rotation zero |
|---|---|---|
| Cone | `radius` (base), `height` | apex up along +Y, base on the position |
| Cube | `width` (X), `height` (Y), `depth` (Z) | a box resting on the position |
| Capsule | `radius`, `height` (end to end, at least twice the radius) | axis along Y |
| Sphere | `radius` | |

The cube is a box with three sizes; the owner said "cube" and a box covers it.

The document's value types gain a 3D point (three millimetre coordinates) and a three-angle rotation. These are new public types in `seamwright-doc`, read and written by the native format with round-trip and malformed-input tests. `seamwright.set_param` gains a `z` component so one coordinate can be set alone.

### Shapes

`seamwright-geom` gains the four shapes as exact solids: their dimensions plus a transform. Each shape gives a triangle mesh for drawing at a stated tolerance, a ray intersection for picking, and a bounding box. The signed distance that collision will need is part 3.3's work; keeping shapes exact makes it a closed formula per shape.

### Commands

In the `scene` mod:

- `scene.add_cone`, `scene.add_cube`, `scene.add_capsule`, `scene.add_sphere`: add one primitive with default sizes, standing on the ground at the world origin, and select it. They run at once, with no prompt.
- `scene.transform` (internal): sets position, rotation and sizes of listed primitives in one edit. Gizmo drags run it with the drag's gesture, so a whole drag is one undo step.
- **Shared delete (owner's choice).** One delete command serves every kind. The command crate gains a delete registration: a mod registers, for each of its kinds, how an object of that kind is removed, the same way a mod registers commands. The delete command groups the selection by kind and calls each kind's rule inside one edit, so a selection mixing pieces and primitives is removed in one undo step. The pattern kinds register their current delete rules (outline integrity and dependent clean-up, as `pattern.delete` does today); the primitive kinds register a plain removal. The current `pattern.delete` command, its menu entry, shortcut and prompt move to the shared command; its parameters and behaviour for pattern objects stay the same. Mods use the same registration.

Typed edits in the property panel go through `seamwright.set_param` as today: a typed value is set on every selected object that has that parameter, and with mixed kinds selected the panel shows the parameters they share, as it does for pattern objects. (Builder's call settled here.)

### Menus and toolbar

An "Add Primitive" submenu holds the four add commands. It sits in the Piece menu in a new section after piece creation, since the menu bar has a fixed set of eight menus and Piece is the closest fit. The four commands also get toolbar buttons with Font Awesome Free icons.

### The 3D view

A new centre panel, `view3d.main`, opens as a tab beside the 2D canvas; docking lets the user place them side by side. It is drawn the way the 2D canvas is: an egui paint callback calls a renderer in `seamwright-render` (`view3d` module) that draws into the render pass with a depth buffer.

- **Camera.** A fixed perspective camera looks at the world origin from in front and above, framing about 2 m. Part 3.2 replaces it with controls.
- **Drawing.** Each primitive is drawn from its shape mesh with simple diffuse shading from a light at the camera, so every face facing the user is lit. Selected primitives draw an outline or highlight colour; the ground grid draws at 100 mm spacing.
- **Picking.** A click casts a ray from the camera; the nearest primitive the ray hits is picked. Click selects one; Ctrl-click adds or removes, matching the 2D canvas. A click on empty space clears the selection.
- **No GPU.** When no GPU is available the panel shows a message and draws nothing. Tests of picking and gizmo maths run headless against the render crate; drawing is tested offscreen with the software adapter, as the canvas renderer is. The renderer uses only features the software adapters provide (a depth buffer, one sample); no test is skipped on CI. (Builder's call settled here.)

### The transform gizmo

Shown on the selection when the selection holds primitives. Three modes, each a command with a radio mark and a default shortcut: Move, Rotate, Scale.

- **Move:** three axis arrows and three plane squares; dragging moves along the axis or in the plane.
- **Rotate:** three axis rings; dragging rotates about that world axis through the selection's centre. With several primitives selected, each one's position turns about that centre as well as its rotation. The drag composes the rotation as a matrix and converts it back to the three stored angles; the panel shows the converted angles. (Builder's call settled here.)
- **Scale:** three axis boxes and a centre box. A primitive's sizes change, not its `scale`: dragging the Y box of a cone changes its height; the X or Z box changes its radius; the centre box changes `scale`. A sphere's three boxes all change its radius. This keeps every shape exact.
- Axes are world axes. Hold Ctrl to step: 10 mm for move, 15 degrees for rotate, 10 percent for scale.
- The handle stays the same size on screen. Hit tolerance is in screen pixels.
- Escape during a drag cancels it through the gesture cancel the 2D canvas uses.

The gizmo's hit testing and drag maths are pure functions in `seamwright-render`: a camera, the gizmo state and a pointer ray in; the hit handle or the new transform out.

### Arithmetic in number fields

"Every number field" means every editor drawn for a number, integer, length, angle or point parameter (the property panel and the parameter prompt share these editors), the snap step field, and any other typed numeric field the interface has; the builder finds the remaining ones by searching for the places that parse typed numbers. An integer field refuses a result that is not a whole number. Each coordinate of a point field is its own expression. The mixed-number reading (`2 1/2`) applies only when the whole text is a whole number, one space and a fraction with no other operator; anything else is ordinary arithmetic. (Builder's calls settled here.)

Every number, length, angle and point field accepts `+`, `-`, `*`, `/`, brackets, a leading minus, decimals and fractions. A whole number, a space and a fraction (`2 1/2`) still means two and a half. The text is evaluated when the user presses Enter or the field loses focus; the field then shows the result (`35+35` becomes `70`) and that value is written. Text that does not evaluate stays in the field in the error colour and writes nothing, as invalid text does today. The result is read in the field's unit. One evaluator serves every field; the snap step field's own fraction reader is replaced by it. Division by zero is an error.

### Per-property units

A panel shows its fields in properties: named groups of related fields with one heading. A primitive has a Transform property (position, rotation, scale) and a Shape property (its sizes); later parts add others, such as a simulation property. Every property that holds a length has one small unit dropdown in its heading: Default, mm, cm, in. Default follows the Units preference; the others override it for every length field in that property. Angles keep the angle preference.

- **Where properties come from.** A parameter schema groups its parameters into properties, each with an id and a label key. Every kind, command and tool schema states its groups, the existing pattern ones included. A property id may be shared between kinds (every primitive's Transform is `scene.transform`), so one choice serves them all.
- **What the choice is keyed by.** The panel or prompt plus the property id. The same property in two panels keeps two choices. An override is stored only once the user picks one.
- **Where it is kept.** With the layout: a named layout saves the overrides and loading it restores them; the current layout's overrides are kept between runs with the rest of the window state. Adding them to the layout file is a format change with a version step, handled the way the layout file handles changes today.
- **Fields outside schemas.** A typed field that no schema describes, such as the snap step, is its own property with its own dropdown.

Read-only measurement text (rulers, the measure and walk readouts, status messages) follows the preference and has no dropdown.

### The object list

A new panel, `scene.objects`, docked left. It lists the active document's pieces and primitives under two headings, by name or by kind and number when unnamed. A click selects; Ctrl-click adds or removes; Shift-click selects a range. The session keeps one selection per open document (`OpenDocument::selection`), which every view of that document reads, so the canvas, the 3D view and the list show the same selection with no extra work. A selection may mix pieces and primitives: the 2D canvas ignores primitives, the 3D view and the gizmo ignore pattern objects. (Builder's call settled here.)

### Saving and undo

Primitives are document objects, so the native format saves them and the undo history records every change. Each add, each gizmo drag and each typed edit is one undo step.

## Testing

- Geometry: each shape's mesh lies on the exact surface within tolerance; ray hits match closed-form results; bounding boxes contain the mesh.
- Document: the 3D point and rotation values round-trip through the native format; malformed values are refused with a located error.
- Commands: each add and `scene.transform` runs, undoes and compares.
- Render: picking returns the nearest primitive; each gizmo handle is hit where it is drawn; each drag gives the expected transform; offscreen drawing of a cube shows lit faces and the grid.
- Arithmetic: a table of inputs and results, including fractions, brackets, errors and division by zero, in each unit.
- Units: an override changes display and reading of the lengths in one property only; it survives saving and loading a layout and a restart.
- Interface: add a cone from the menu, type `300+300` into its height and see `600`, change the Shape property to cm, move it with the gizmo, undo, save, reopen, and find the same scene.
- Exit check: a document with one of each primitive, placed with the gizmo and typed fields, saves and reopens unchanged.

## Calls made in this document (owner to check)

- Y up, ground at Y = 0, millimetres.
- Rotation stored as three angles applied around world X, then Y, then Z.
- Gizmo scale handles change shape sizes; only the centre box changes `scale`.
- Gizmo works in world axes only; no local-axes toggle.
- The cube is a box with width, height and depth.
- The capsule's sizes are radius and end-to-end height.
- Primitives are added at the origin on the ground with default sizes, with no prompt.
- The Add Primitive submenu goes in the Piece menu.
- No CPU drawing fallback for the 3D view.
- The object list shows pieces and primitives only.

## Left to the builder

- Default sizes of each primitive, the gizmo's colours and proportions, mesh tolerances, the toolbar icons, and the default shortcuts for the gizmo modes (free of clashes with existing ones).
- Module and file layout inside the named crates, following the codebase skills.
- The exact WGSL and pipeline layout of the 3D renderer.
