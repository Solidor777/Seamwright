# Camera controls and view bars: design

Part 3.3 of Milestone 3, First drape.

## Intent

Draping starts in part 3.4. Before it does, the owner needs to look at the scene from any side: turn around it, slide it, zoom in, jump to a straight-on view, and frame what is selected. Today the 3D view has one fixed camera.

While shaping this part the owner set three further needs:

- Named views that a project keeps.
- One Focus action, on F, for both the 2D canvas and the 3D view.
- A bar of view settings along the top of each view, so settings leave the side tool grids, which keep only tools.

Part 3.2 (the 2D transform gizmo) needs no build: the canvas transform frame already moves, scales and rotates pieces in the flat plane. Its one unbuilt rule, that the frame keeps working while simulating, belongs to the Simulate switch in part 3.4.

## Goals

1. **Mouse camera control in the 3D view.**
   - Right-drag orbits.
   - Middle-drag pans.
   - The wheel zooms toward the point under the pointer.
   - A right press and release that does not move past the canvas's click distance is a click and never moves the camera.
2. **Seven built-in cameras.**
   - Free, Top, Bottom, Front, Back, Left and Right. Each keeps its own position and zoom.
   - Free switches between perspective and orthographic. The six side cameras are always orthographic and do not orbit.
   - A preference, off by default, makes an orbit in a side camera switch to the Free camera placed at the side view and carry on orbiting. With it off, orbiting in a side camera does nothing.
3. **Three orbit pivot modes for the Free camera.**
   - **Origin:** the world origin.
   - **Selection:** the centre of the selection, or the origin when nothing is selected.
   - **Smart:** at the start of each orbit a ray is cast from the centre of the view, and the orbit turns around the first point it hits. When it hits nothing, the orbit turns around the origin.
4. **The view is saved per project.** The project file keeps which camera is active and where every camera is, and reopening the file restores them.
5. **Named views.**
   - A named view stores the camera it was saved from (Free or a side camera) and that camera's position. A view saved from Free also stores its projection.
   - Applying a named view makes its camera active and moves that camera to the stored position.
   - Save Current View, Update to Current View, Rename and Delete manage them.
6. **Display modes in the 3D view:** wireframe, shaded and lit.
7. **Gizmo axes and snapping.**
   - The 3D gizmo works in world or relative (local) axes.
   - The move, turn and scale snap steps can be set. Each kind of snapping has its own on/off toggle.
8. **Focus (F)** frames the selected objects or points in the view under the pointer, in 2D and in 3D.
9. **A registered top bar on each view.**
   - The 3D bar holds the camera list, projection, display mode, pivot mode, gizmo axes, the snap toggles and steps, and Focus.
   - The 2D bar holds grid snap on or off, the snap step, and Focus.
   - Mods add items to either bar the same way the built-ins do.

## Non-goals

- Camera objects in the scene: cameras drawn in the 3D view, picked, moved with the gizmo, imported or exported. They stay in the rendering and interoperability milestones.
- Other mouse control schemes.
- Saving the 2D canvas's pan and zoom in the project.
- Named views appearing in the object list.
- Camera keyframes or animation.
- Moving the gizmo's Move, Rotate and Scale modes or the canvas's pick modes into the bars. These are tools and stay in the side grids.

## Anti-goals

- A camera move that marks the file as changed or fills the undo history.
- An orbit that flips the view upside down.
- A view setting that can only be reached by mouse. Every bar control is a registered command, so it is also in the menus, the command palette and the keymap.
- A built-in bar control that a mod could not add in the same way.

## Constraints

- All rules of the architecture document hold:
  - registries for every built-in;
  - headless engine crates, and only `seamwright-ui` touches egui;
  - every document edit goes through a command;
  - stable ids;
  - millimetres and radians in the document.
- Camera maths (orbit, pan, zoom, framing, projection, pivot ray) lives in `seamwright-render` as pure functions tested without a window, beside the existing `Camera` and gizmo.
- Picking and the gizmo already take the camera as an input. Both must work under every camera and under orthographic projection.
- Pinned versions: egui 0.37, wgpu 30, glam 0.34. No new dependency is needed. Adding one needs the owner's consent.
- The keymap is global: a chord runs one command everywhere. New default shortcuts must not clash with existing ones.
- Every new command has a run, undo and compare test where it edits the document. Every new non-internal command has an exit case row.

## Approaches considered for the view bars

1. **Registered top bars (chosen by the owner).**
   - Each panel registers its bar items through the interface registry, as it registers its side grid today.
   - There are four item kinds: command button, on/off toggle, labelled dropdown and number field.
   - Every item is backed by a command.
   - Cost: the four item kinds are new, but both views and mods share them.
2. **Each view draws its own bar.** This is quicker. But mods cannot add to it, its controls have no menu or keyboard entry unless they are wired twice, the two bars drift apart in look, and it breaks the rule that built-ins register as mods do.
3. **Registered buttons with hand-drawn dropdowns and fields.** About half the work of the first approach, with half the problems of the second. Mods still could not add a dropdown or a field.

## Design

### The camera

`Camera` gains a projection: perspective with a vertical field of view, or orthographic with a view height in millimetres. Its eye, target and up stay as they are.

- **Pivot.** A camera state holds the camera plus its pivot point, in millimetres.
- **Picking under orthographic projection.** Every ray and projection function, including those used by picking and the gizmo, works under both projections. Under orthographic projection, pointer rays are parallel to the view direction.
- **Orbit:**
  - Horizontal pointer movement turns the eye and target about the vertical axis through the pivot.
  - Vertical movement tilts them about the camera's horizontal axis through the pivot.
  - Tilt stops 1° short of straight up and straight down.
- **Pan:** the eye and target move in the view plane so the point under the pointer at the press stays under the pointer.
  - Under perspective, that point is taken at the target's depth.
  - The pivot does not move, except that in Selection mode it is recomputed at each orbit start anyway.
- **Zoom:**
  - One wheel notch scales by the canvas's notch factor (1.2), so 2D and 3D zoom at the same rate.
  - Under perspective, the eye moves toward or away from the point under the pointer: the first hit, or else the point at the target's depth. It never moves closer than the near plane.
  - Under orthographic projection, the view height scales and the point under the pointer stays fixed.
- **Framing**, used by Focus and by the first use of a side camera:
  - It fits a bounding sphere of the framed objects into the view, keeping the view direction, and sets the target to the sphere's centre.
  - Under orthographic projection it sets the view height to fit.

The seven built-in cameras look along these directions. Front looks toward −Z from the +Z side, which matches the default camera, so the default view is a raised Front.

| Camera | Looks toward | Up |
|---|---|---|
| Front | −Z | +Y |
| Back | +Z | +Y |
| Left | +X (from the −X side) | +Y |
| Right | −X (from the +X side) | +Y |
| Top | −Y | −Z |
| Bottom | +Y | +Z |

- **Initial state.** Free starts as today's fixed camera, perspective. A side camera starts framed on the scene the first time it is used in a project.
- **Orbit-in-side preference** ("Orbiting a side view switches to the Free camera", default off): when it is on, an orbit drag in a side camera sets the Free camera to the side camera's exact eye, target and orthographic view height, makes Free active with orthographic projection, and the drag carries on as a Free orbit. The owner can then switch Free to perspective from the bar.

### Pivot modes

The mode is a preference and applies to the Free camera only.

- **Origin:** the world origin.
- **Selection:** at each orbit start, the centre of the selection's bounding box (the existing selection centre). When nothing is selected, the origin.
- **Smart:** at each orbit start, a ray from the centre of the view, using the same picking as a click, hits primitives today and pieces and imported meshes once they exist in 3D. The orbit turns around the hit point; with no hit, around the origin.

### Focus

One command, `view.focus`, default shortcut F.

- **Which view.** It acts on the view under the pointer. When the pointer is over neither view, it acts on the focused panel if that is a view, and otherwise does nothing.
- **3D:** it frames the selection, or the whole scene when nothing is selected. In Selection and Smart modes it also moves the pivot to the framed centre; in Origin mode the pivot stays at the origin. In a side camera it frames in that side view and stays orthographic.
- **2D:** it frames the selected pieces, lines or points, or every piece when nothing is selected, as Zoom to Selection does today.
- **Commands it replaces and moves.** `canvas.zoom_selection` is removed and its menu entry runs `view.focus`. Freehand Piece moves from F to Shift+F.

### Saved view state

The project file gains a view-state entry beside the document and the history in the native container:
- which camera is active;
- each of the seven cameras' eye, target, up, pivot, projection and view height or field of view;
- the display mode.

- **Owned by `seamwright-doc` (owner's choice).** `seamwright-doc` gains a public view-state type that holds the seven cameras, the active camera and the display mode as plain numbers and choices (millimetres and radians), and reads and writes the entry with the same located-error checks as the rest of the file. A named view's camera fields use the same camera layout. `seamwright-render` converts between this layout and its `Camera`; `seamwright-ui` keeps the live state per open project and hands it to save and takes it from open. A headless tool can read a project's saved views.
- **It is not part of the document.** Camera moves are not commands, are not undo steps and do not mark the file as changed. The entry is written whenever the project is saved.
- **One set per open project.** Each open project keeps its own seven cameras, active camera, display mode and last-applied named view. Switching the active project switches all of them, and closing a project drops them.
- **Reading it.** A file without the entry opens with default cameras. A faulty entry is dropped with a warning, as a faulty history is, because it is not the user's work.

### Named views

A new document kind, `scene.view`, in the scene section.

- **Parameters:** name, camera (one of the seven), eye, target, up and pivot (3D points in millimetres), projection, and view height (millimetres) or field of view (radians).
- **Commands that edit the document,** each one undo step:
  - `scene.save_view`, labelled "Save Current View": adds a view from the active camera, named "View n" by default.
  - `scene.update_view`: overwrites a view with the active camera.
  - `scene.rename_view`.
  - `scene.delete_view`.
- **Applying a view:** `view3d.apply_view` (a view id as its parameter) makes the view's camera active and moves that camera to the stored state. It is not a document edit.

### Display modes

- **Wireframe:** the triangle edges of each shape's draw mesh, with no fill.
- **Shaded:** every face in its plain colour, with no light.
- **Lit:** today's look, diffuse shading from a light at the camera.

The ground grid and the gizmo draw in every mode. Selection highlighting stays visible in every mode.

### Gizmo axes and snapping

- **World or Relative axes** is a two-entry dropdown.
  - In Relative, the gizmo's arrows, rings and boxes follow the rotation of the last-selected primitive, and moves, turns and scale handles act along those axes.
  - With several primitives selected, all of them use the last-selected one's axes.
  - Scale handles change the shape sizes along the shape's own axes in both modes, as today.
- **Snapping.** Move, turn and scale each get an on/off snap toggle and a step field:
  - move step in millimetres, default 10;
  - turn step in degrees, default 15;
  - scale step in percent, default 10.
- **Ctrl.** With a toggle off, holding Ctrl snaps to that step, as today. With it on, drags always snap.
- **Where they are kept.** The axes choice, toggles and steps are stored with the canvas's own snap settings, so 2D and 3D snap settings live together.

### The top bars

The interface registry gains a top bar per panel, with two groups: one at the start (left) and one at the end (right). A panel registers bar items in order. A mod registers bar items for any panel the same way. There are four kinds:

- **Command button:** an icon that runs a command.
- **Toggle:** an icon drawn pressed while its command's check mark is on. Grid buttons already draw this way.
- **Labelled dropdown:** shows the label of the checked entry and opens its entries as a menu.
  - **Fixed list:** a list of radio-marked commands.
  - **Built each time it opens:** a function the panel registers returns the entries, each a command run with given parameters. The camera list uses this to list the named views.
  - An entry may be shown disabled. For example, the projection dropdown is disabled unless Free is active.
- **Number field:** shows the current value of a command's one number parameter. It accepts the program's arithmetic and unit rules, and runs the command when the value is committed.
  - For this, a command may register a reader that returns its parameter's current value.
  - The field has its unit dropdown, as typed fields outside schemas do today.

The bar is one row along the top of the panel's view area, drawn above the view, not over it, so the view never hides under it.

**The 3D bar** (`view3d.main`):
- **Start group:**
  1. Camera list: the seven cameras, a separator, the named views, a separator, then Save Current View, Update to Current View, Rename and Delete. Update, Rename and Delete act on the last-applied named view and are disabled when none is applied. The list's label and check mark show the active camera, not a named view: after applying a view saved from Front, the list reads Front. The last-applied view is remembered for Update, Rename and Delete until another view is applied or that view is deleted; moving the camera does not clear it.
  2. Projection: Perspective or Orthographic.
  3. Display: Wireframe, Shaded or Lit.
- **End group:**
  1. Pivot mode.
  2. World or Relative axes.
  3. Move snap toggle and step.
  4. Turn snap toggle and step.
  5. Scale snap toggle and step.
  6. Focus.

**The 2D bar** (`canvas.main`):
- **End group:** grid snap toggle, snap step field, Focus.

The side grids keep their tools: the 3D grid keeps Transform with Move, Rotate and Scale, and the 2D grid keeps the pick modes and drafting tools.

### Commands and shortcuts

- **New commands in the `view3d` namespace:**
  - one radio command per camera;
  - two projection commands;
  - three display commands;
  - three pivot commands;
  - two axes commands;
  - three snap toggles and three step setters;
  - `view3d.apply_view`.
- **Other new commands:** `view.focus` and the four named-view commands in `scene`.
- **Default shortcuts:**

| Shortcut | Command |
|---|---|
| F | Focus |
| Shift+F | Freehand Piece |
| 0 | Free camera |
| 1 | Front |
| 2 | Back |
| 3 | Left |
| 4 | Right |
| 5 | Top |
| 6 | Bottom |

  Digits are used without modifiers because Ctrl+0 and Ctrl+1 already belong to canvas zoom commands.

- **Menus:** the camera, projection, display and pivot commands go in the View menu, in a 3D View section. The named-view commands also appear there.

## Testing

- **Camera maths:**
  - orbit keeps the eye's distance to the pivot and stops at the tilt limit;
  - pan keeps the pressed point under the pointer under both projections;
  - zoom keeps the point under the pointer fixed and never passes the near plane;
  - framing fits a known sphere;
  - each side camera looks along its table direction;
  - rays and projection round-trip under orthographic projection.
- **Pivots:** each mode's pivot for a known scene and selection, including Smart's miss falling back to the origin.
- **Picking and gizmo** under orthographic projection and from each side camera: the existing hit and drag tests, repeated.
- **Gizmo:** relative axes follow a rotated primitive; snap steps apply with the toggle on and with Ctrl.
- **Document:**
  - named views run, undo and compare, and round-trip through the native format;
  - the view-state entry round-trips;
  - a file without it opens with defaults;
  - a faulty one is dropped with a warning;
  - a camera move leaves the file unmodified.
- **Bars:**
  - each item kind draws, runs its command and reflects its check mark or value;
  - a test mod adds an item to each bar;
  - a right click with no movement does not move the camera.
- **Interface:**
  - orbit, pan and zoom with the mouse;
  - switch to Top and pan;
  - orbit with the preference off (nothing happens) and on (Free takes over at the same view);
  - save a named view, rename it, switch away, apply it;
  - press F in each view;
  - save, reopen, and find the same camera, display mode and named views.
- **Exit check:** a scene of primitives is viewed from Free and from each side camera, a named view is saved and applied, and the project reopens showing the same view.

## Roadmap changes that go with this document

`docs/PLAN.md` part 3.3 is reworded to cover: camera controls with seven cameras and pivot modes, saved view state and named views, display modes, gizmo axes and snap settings, Focus in 2D and 3D, and registered top bars for both views.

## Calls made in this document (owner to check)

- Tilt stops 1° short of straight up and down.
- Wheel zoom uses the canvas's 1.2 notch factor.
- The axis directions of the six side cameras, with Front looking toward −Z.
- A side camera frames the scene the first time it is used in a project.
- The orbit-in-side preference hands Free an orthographic view at the side camera's exact position.
- Pivot mode, the orbit-in-side switch, the gizmo axes and the snap settings are preferences. Active camera, camera positions and display mode are saved per project.
- Focus acts on the view under the pointer, else the focused view.
- Freehand Piece moves to Shift+F; cameras are on digits 0 to 6.
- Relative axes follow the last-selected primitive.
- Update, Rename and Delete act on the last-applied named view.
- Named views do not appear in the object list.
- Each open project keeps its own cameras (the owner said the view is saved per project).
- The camera list shows the active camera, not the applied named view; moving the camera keeps the last-applied view for Update, Rename and Delete.

## Left to the builder

- Icons for the bar items (Font Awesome Free), and how the bar looks within the existing theme.
- How a dropdown's entries reach the registry (types and function shapes), following the interface skill.
- Whether the view-state entry needs a format version step, provided older files without it still open.
- Module and file layout inside the named crates, following the codebase skills.
