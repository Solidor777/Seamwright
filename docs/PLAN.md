# Plan

> Forward roadmap: unbuilt work only. This is not work history (completed work is appended to `HISTORY.md`), not narration, and not decision justification (design rationale lives in `docs/design/`). Write each item as a goal or task still to do.

## Roadmap

- Design source: `docs/design/ARCHITECTURE.md`.
- Feature source: `docs/research/commercial-capabilities/manual-inventory.md`. Each milestone names the inventory areas it covers.
- Every milestone ends with a runnable program, passing gates on all three operating systems, and an entry appended to the work log.

## Milestone 1: Foundations

- Create a codebase skill for each workspace crate as the crate is created, and add it to the skill map.
- Build the application shell: window, menu bar, docking panels, named layouts, layout reset, command palette, shortcut dispatch, context menus.
- Build the schema-driven property panel.
- Add autosave, crash recovery, recent files and session restore.
- Add preferences: theme, language, units, keymap editing, navigation mapping.
- Add the string catalogue and turn on accessibility support.
- Exit: an empty document opens, saves, reloads, and every shell action runs from menu, palette and shortcut.
- Inventory areas: preferences, other.

## Milestone 2: 2D pattern core

- Build the geometry crate: points, lines, arcs, Bezier and spline curves, length, intersection, offset, flattening.
- Build the 2D canvas renderer and its host panel: pan, zoom, zoom to fit, zoom to selection.
- Add piece creation: polygon, rectangle, ellipse, spiral, freehand curve.
- Add internal lines and shapes, holes, and replication with count and interval.
- Add selection of pieces, points and segments: click, box, lasso, invert, select by same property, lock.
- Add transforms: move, rotate, scale, flip, pivot, typed values, arrow-key nudge, align and distribute.
- Add point and curve editing: add point, split by length or ratio, convert point type, curvature edit, smooth corner, reduce point count.
- Add snapping, smart guides, grid, rulers and guidelines.
- Add 2D measurement tools and the edge-walking length comparison.
- Add copy, paste, mirror paste and delete with dependents handled.
- Exit: a bodice block can be drawn by hand, edited, saved and reloaded with identical geometry.
- Inventory areas: drafting, pattern-edit (selection, transform and curve entries), display (2D entries).

## Milestone 3: First drape

- Build the 3D view renderer and its host panel: orbit, pan, zoom, preset views, focus on selection.
- Import an avatar mesh from OBJ and glTF with scale and unit handling.
- Build piece meshing: constrained triangulation of outlines, internal lines and holes at a set particle distance.
- Add piece placement around the body: gizmo, bounding volumes and placement points on the avatar, reset placement.
- Add sewing relations: segment to segment and free spans, direction reversal, length mismatch check.
- Build the CPU reference solver: membrane, bending, gravity, seam springs, pins, body collision from a signed-distance field.
- Add simulation control: run, pause, reset, drag cloth while running.
- Keep the 3D mesh in step with 2D edits.
- Share one selection between the 2D canvas, the 3D view and the object list.
- Add solver checks: energy derivative tests and the standard scenes named in the architecture document.
- Exit: two rectangles sewn at the sides drape as a tube skirt on an imported avatar and follow a 2D edit.
- Inventory areas: simulation (core entries), sewing (core entries), arrangement (core entries), display (3D entries).

## Milestone 4: Pattern editing depth

- Add cut, cut and sew, and joining two pieces into one.
- Add outline offset, internal line offset, extend and trim to a target.
- Add trace: lines to pieces and shapes, and boolean shape operations.
- Add unfold of a half piece, symmetric pieces and linked instances, with and without sewing.
- Add layer clone, clone as internal shape, clone as reference line.
- Add darts: create, edit, rotate, transfer, cap shaping, dart with fullness.
- Add pleats (knife, box, accordion) and slash and spread.
- Add seam allowance with per-edge width and corner rules, tested against golden fixtures.
- Add notches, grainline, text annotations, pattern symbols and baselines.
- Add grouping, piece information fields and revision notes.
- Exit: a lined jacket pattern can be developed from a block with seam allowances and markings.
- Inventory areas: pattern-edit, pattern-annotation, darts-pleats-fullness.

## Milestone 5: Parametric drafting

- Build the construction graph with incremental recomputation.
- Add measurement tables, variables and a formula language with units.
- Add the point, line and curve construction tools found in the open drafting programs, each defined by one parameter schema.
- Add a dependency panel and safe deletion of objects with dependents.
- Add measurement files for individual and multi-size tables.
- Import Valentina and Seamly2D pattern and measurement files, detecting the dialect.
- Add parametric starter blocks driven by a size table.
- Exit: an imported parametric pattern redraws correctly when a body measurement changes.
- Inventory areas: drafting (parametric entry). Source: `docs/research/open-source/drafting-valentina-seamly2d.md`.

## Milestone 6: Pattern exchange and print

- Import and export pattern DXF in the AAMA and ASTM dialects, with grading data where present.
- Export and import vector patterns as PDF and SVG at true scale.
- Add tiled page printing with alignment marks, and plotter output.
- Add print layout: fabric width, automatic placement, grain constraints, fabric usage report.
- Add 2D snapshots to image and PDF.
- Exit: a pattern prints at true scale on tiled pages and round-trips through DXF with matching lengths.
- Inventory areas: file-io (2D entries), layout-print.

## Milestone 7: Simulation depth

- Add fabric physical values with units, a preset library, and entry of values from standard fabric tests.
- Add anisotropic stretch, shear, bending, damping, density, thickness and friction per fabric.
- Add cloth self-collision with continuous detection and a response that prevents pass-through.
- Add layer order between pieces and sublayer order at seams.
- Add fold angle and fold strength on lines, pressing, and folding of whole garments.
- Add elastic, shirring, seam tension, seam taping and puckering.
- Add tacks, pinching, freeze, deactivate, strengthen and solidify.
- Add bonding with interlining, skiving, gluing, pressure, fill and quilting.
- Add wind and ground collision.
- Add mesh controls: particle distance per piece, triangle or quad mesh, local subdivision, quality presets.
- Add a quasi-static drape mode.
- Add strain, stress, pressure and fit maps, and saved 3D states.
- Add the remaining sewing modes: one to many, many to many, sewing snapped to notches, automatic sewing from placement points.
- Add the remaining placement tools: superimpose, fold placement, flip and reverse placement, re-drape on a resized avatar.
- Exit: a multi-layer garment with pleats and elastic drapes without pass-through and reports a strain map.
- Inventory areas: simulation, sewing, arrangement, measurement-fit (fit map entries).

## Milestone 8: GPU solver

- Open choice: select the GPU solver method, with a written comparison against the reference solver.
- Build the wgpu compute solver with GPU collision.
- Add solver selection and a fallback to the CPU solver when no suitable GPU exists.
- Add accuracy tests that compare GPU results with the reference solver on the standard scenes.
- Add high-resolution drape for final output.
- Exit: a shirt at fine particle distance simulates at interactive rate and matches the reference solver within a stated tolerance.
- Inventory areas: simulation (solver choice and preset entries).

## Milestone 9: Grading and fit

- Add size groups, size tables and grading rules per point and per edge.
- Add grading of notches, internal lines, graphics and trims.
- Add graded review in 2D and 3D, and pairing of sizes with avatars.
- Add points of measure with folders, typed edits and graded visibility.
- Add avatar tapes: linear, circumference, surface, height, and attachment of pattern lines to tapes.
- Add 3D garment measurements: linear, circumference, volume.
- Add automatic fitting of a pattern to an avatar size.
- Exit: a graded size set drapes on paired avatars and reports its points of measure per size.
- Inventory areas: grading, measurement-fit.

## Milestone 10: Trims and construction details

- Add buttons and buttonholes: placement, styles, fastening, custom shapes from mesh and image.
- Add zippers with tape, slider, puller and stopper, and custom parts from mesh.
- Add topstitch: seam, segment and free placement, style library, per-stitch options.
- Add piping and binding.
- Add lacing through holes.
- Add mesh trims with scaling and weight for simulation.
- Add trim style libraries and trim files.
- Exit: a shirt carries a working button placket, topstitching and a bound neckline in 2D and 3D.
- Inventory areas: trims.

## Milestone 11: Materials, textures and graphics

- Build the material model: base colour, normal, roughness, metalness, opacity, displacement, front, back and side.
- Add texture placement on pieces in 2D and 3D with grain alignment.
- Add batch import of map sets and generation of maps from one image.
- Add the UV editor, unified texture layout and texture baking, ported from the open 3D suite's unwrap code.
- Add graphics on pieces in 2D and 3D with transforms, layers and typed placement.
- Add colour pickers, palettes and swatch libraries.
- Add colourways and multi-colourway snapshots.
- Add the layered texture editor and seamless-repeat generator.
- Add seamless blocking of colour and fabric regions inside one piece.
- Add knit, fur, glitter, iridescent and toon material types.
- Add reading of the open scanned-material format.
- Exit: a garment shows correct fabric appearance per colourway and exports baked textures.
- Inventory areas: fabric, graphics, colorway, uv-texture, rendering (material entries).

## Milestone 12: Rendering and output

- Add lights, image-based lighting, shadows and backgrounds.
- Add scene cameras, saved views and a physical camera model.
- Add a quality render mode with image output at a user-set resolution.
- Add turntable and animation video output.
- Add 3D snapshots, multi-view sheets and a technical drawing render.
- Add rendering thickness, curved side geometry and seamline appearance.
- Add display styles for garment and avatar.
- Exit: a garment renders to a still image and a turntable video at a user-set resolution.
- Inventory areas: rendering, display, tech-pack (schematic entry).

## Milestone 13: Avatar and animation

- Add avatar posing with forward and inverse kinematics, pose files and motion files.
- Add pose and motion import from FBX, and joint mapping for imported skeletons.
- Open choice: select the openly licensed body model for the parametric avatar.
- Build the parametric avatar with a size editor driven by body measurements.
- Add conversion of a body scan or dress form into a posable avatar.
- Add accessories, skin offset, friction and soft-body settings.
- Add garment animation: record, play back, clean up, keyframes, markers, camera motion.
- Add vertex-cache import and export.
- Exit: a dressed parametric avatar plays a walk cycle and exports the garment animation.
- Inventory areas: avatar, animation.

## Milestone 14: Interoperability

- Read the commercial project format per `docs/research/formats/zprj.md`, keeping protected fields opaque.
- Add FBX, glTF, USD, Alembic and OBJ sequence export, and FBX, glTF, USD and Alembic import.
- Add VRM avatar import and export.
- Add import and export option presets.
- Add a local asset library window with thumbnails.
- Exit: a sample commercial project opens with pieces, sewing and fabrics intact, and a garment exports to each 3D format.
- Inventory areas: file-io (3D entries).

## Milestone 15: Tech pack and modular blocks

- Add garment information sheets, pattern information tables and fabric information with revisions.
- Add a bill of materials with cost estimate and package export.
- Add 3D notes on the garment.
- Add the block library: blocks with typed connections, protection and sewing options.
- Add the block mixer that assembles a garment from compatible blocks.
- Add rule-based block labelling.
- Exit: a garment assembles from library blocks and exports its tech pack.
- Inventory areas: tech-pack, modular, review.

## Milestone 16: Scripting and mod packaging

- Open choice: select the mod runtime technology, with a written comparison.
- Build the runtime that loads mods without recompiling, with a stable interface and sandboxing.
- Add a scripting console that runs registered commands.
- Add mod packaging, versioning, enable and disable, and a mod manager panel.
- Publish the mod interface reference and two example mods.
- Exit: an example mod adds a tool, a panel and a file format without changes to the program.
- Inventory areas: scripting.

## Standing tasks

- Create or update the owning codebase skill whenever a crate appears or its seams, invariants or gotchas change.
- Keep the README attribution section and the provenance list current with every ported file.
- Add each new exchange format and tool through the registries, with tests.
