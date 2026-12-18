# 3D view: box select, direct drag, drag readout, hidden-handles line and a Transform tool

## Intent

The 3D editing audit left five things unbuilt. The owner asked for all five. Together they answer three questions a person has while arranging pieces and solids in 3D: "how do I pick several things", "can I just grab it", and "what is happening and why can't I".

1. **Box select.** Drag a box to select everything it touches.
2. **Direct drag.** Grab a selected object anywhere and move it, with no handle. Only while a tool that moves is active (the owner's rule).
3. **Readout.** A number beside the pointer during a drag: distance, angle or factor.
4. **Hidden-handles line.** The status bar says why no handles show.
5. **Transform tool.** A fourth tool on the Move, Rotate and Scale button, key T, with the move and turn handles together and no scale handles (the owner's pick).

## Goals

- Every one of the five works through the window with mouse and keys, and is covered by tests that drive it with simulated input.
- Move, Rotate and Scale behave as they do today. Move stays the tool at start.
- A drag of any kind is one undo step, and Escape during it restores what was there.

## Not goals

- Direct drag with Select, Rotate, Scale or Pin active.
- Box select with Pin active.
- A box that takes only objects fully inside it, or only objects not hidden behind others.
- Typed numbers during a drag.
- Scale handles in the Transform tool.
- A selection that changes while the box is still being dragged. The selection changes on release.

## Anti-goals

- A press that used to select, grab cloth, drag a handle or place a pin must not start a box or move an object.
- A small slip of the hand must not move an object or change the selection.

## What exists today (read in the code)

- The 3D view has five tools: Select (Q), Move (W), Rotate (R), Scale (E) and Pin. One is always active. Move, Rotate and Scale share one button (a tool slot).
- A left press on a handle starts a handle drag at once. Any other left drag does nothing. A left click selects the nearest unlocked object under the pointer; Shift adds or removes.
- While a simulation runs there are no handles, and a press on cloth with Move, Rotate or Scale active grabs the cloth.
- Orbit is on the right button and pan on the middle button by default. A person can map either to another button.
- Handles are sized in screen points: arrows 90 long, rings of radius 80, plane squares from 25 to 45 along each axis, and a hit band of 12 points either side.
- The view draws its picture on the GPU and draws no text or flat shapes over it. Nothing tests shapes against a screen rectangle in 3D.
- The status bar shows the last message on the left and state texts on the right (the document, the 2D cursor and zoom). The 3D view adds nothing to it.
- The key T has no default action. A search of the default keys found none.

## What a left press does

The rule is decided at the press, in this order. The first line that fits wins.

1. The camera takes the press (a person mapped orbit or pan to the left button). Nothing else happens.
2. Pin is active: the Pin tool acts as today.
3. A simulation runs, a tool with handles is active, and the press is on cloth: the cloth is grabbed, as today.
4. The press is on a handle: the handle drag starts at once, as today.
5. Move or Transform is active, no simulation runs, and the nearest unlocked object under the pointer is a selected primitive or piece that a Move handle would move: this is a **direct drag in waiting**.
6. Anything else: this is a **box in waiting**.

A drag in waiting becomes real once the pointer has travelled 4 points from the press (the click limit the view already uses for the camera and the menu). Until then nothing is drawn and nothing changes. A release before that is a click, with today's click rule.

Tools with handles are Move, Rotate, Scale and Transform.

## 1. Box select

- While the box is real, a rectangle is drawn over the picture from the press point to the pointer: a thin outline and a faint fill in the theme's selection colour.
- On release, the box takes every unlocked primitive and every unlocked piece any part of whose drawn shape lies inside or crosses the rectangle on screen. Objects hidden behind others count. Parts behind the camera do not count.
- A piece is tested by the cloth the view draws for it: its drape when it has one, else its flat shape where it is placed. Every piece the view draws can be boxed.
- Pins are not taken by a box (my call: a box over a garment would otherwise always pick up its pins; a click still selects a pin).
- Without Shift the boxed objects become the selection; a box that touches nothing clears it, as a click on empty space does. With Shift held at release the boxed objects are added to the selection and nothing is removed.
- Escape during the drag drops the box and leaves the selection and the tool as they were.
- A box works with Select, Move, Rotate, Scale and Transform, also while a simulation runs (a click selects during a run today).
- The selection is set the way a click sets it, so the object list and the 2D view follow.

## 2. Direct drag

- The objects moved are the ones a Move handle moves: the selected unlocked primitives and the selected unlocked pieces that have a drawn cloth.
- The movement is parallel to the screen (the owner's pick). The plane goes through the point pressed on the object and faces the camera. The movement is the point under the pointer now minus the point pressed, both on that plane, so the pressed point stays under the pointer in perspective and orthographic cameras.
- Snapping: with Ctrl held or the move snap toggle on, the movement's screen-right part and screen-up part are each rounded to the move step (my call; a plane handle rounds its two parts the same way).
- It is one undo step. Escape restores the objects. Each step of the drag sends every moved object's position for the current pointer place, as an arrow drag does.
- The handles are drawn during the drag as they are during a handle drag.

## 3. Readout

- During a handle drag and a direct drag, a short text sits beside the pointer and follows it. It appears when the drag starts and goes when it ends.
- What it shows is the amount applied, after snapping:

| Drag | Shows | Example |
|---|---|---|
| Arrow | distance along the axis, with its sign | `-125.00 mm` |
| Any plane square, and a direct drag | straight-line distance moved | `125.00 mm` |
| Ring | angle turned, with its sign | `45.00 °` |
| Any of the three scale boxes, and the centre box | factor | `× 1.250` |

- Every handle has a readout; none is left without one.
- Lengths and angles use the person's display units and the same number text the rest of the program uses (the existing display-number helper). The factor text is a new translatable string.
- A ring turn is applied as the shortest equal turn, so the angle runs from -180 to 180 degrees; a turn past half a circle shows the equal smaller turn. This is how the turn is applied today.
- The text is a real label, not painted pixels, so a test and the control layer can read it, and it shows in a window with no GPU.
- The gizmo code reports the amount it applied. The view does not work it out again from the moved objects (the two can differ when a size limit holds).

## 4. Hidden-handles line

- It shows in the status bar's right-hand state area, beside the 2D cursor text. The left side holds the last message ("Saved" and the like), which a standing line would hide.
- It shows when a tool with handles is active, the 3D view is shown, the selection is not empty, no handles show and no drag is under way. The first line that fits is shown:

| When | Text |
|---|---|
| A simulation runs | Handles are hidden while the simulation runs. |
| Scale is active and the selection has an unlocked piece and no unlocked primitive | Scale has no handles for pieces. Set a piece's size in the 2D view. |
| The selection has primitives or pieces and all of them are locked | The selection is locked. |

- In any other case (only a pin selected, say) no line shows.
- The three texts are translatable strings.

## 5. Transform tool

- A sixth tool, **Transform Tool**. Its key is T, limited to the 3D view like Q, W, E and R. It is the fourth entry of the shared button's menu, after Scale, and of the Tools menu's Transform group, after Scale Tool. Picking it by key, menu or palette makes it the button's face, as for the other three.
- Its handles are the three arrows, the three plane squares and the three rings together. No scale handles.
- Layout (my call, from the sizes above): the rings keep their radius of 80 points. In this tool the arrows are 110 points long, so each arrowhead sits wholly outside the rings; at 90 the head would sit on a ring. The published layouts found put the arrow tips beyond the rings for the same reason.
- The nearest handle to the pointer wins, as today. On a tie the order is plane square, arrow, ring.
- Everything else follows Move and Rotate: it moves and turns pieces as well as primitives, uses the same centre and the World or Relative axes setting, snaps moves to the move step and turns to the turn step, grabs cloth while a simulation runs, and works with direct drag and box select.
- Icon: one glyph from the bundled free icon font that shows arrows going round, to be told apart from Move and Rotate. The builder picks it from the font's own list; the existing test that every icon has a glyph checks it.

## Approaches considered

**Where the combined handles live.** (A) A fourth tool on the shared button. (B) Give the Move tool the rings. The owner picked A: Move, Rotate and Scale stay as asked for, and the combined set is a choice.

**How a directly dragged object moves.** (A) Parallel to the screen. (B) Along the floor. The owner picked A: pieces are arranged around a body from the front and sides, where sliding along the floor is the wrong motion.

**How the box decides what it holds.** (A) Project each object's triangles to the screen and test them against the rectangle on the CPU, at release. (B) Test only each object's bounding box. (C) Read object ids from a GPU picture. Picked A: B selects an object whose box is touched but whose shape is not, and C needs a GPU, misses hidden objects and breaks the rule that picking works with no GPU. The cost of A is paid once, at release.

**How the rectangle and the readout are drawn.** (A) With the interface toolkit, over the GPU picture. (B) Inside the GPU scene. Picked A: B needs text drawing in the renderer, which does not exist, and A makes the readout a label that tests can read.

**Where the hidden-handles line lives.** (A) The right-hand state area. (B) In place of the last message on the left. Picked A: Move is the tool at start, so with B the line would hide every message for as long as a simulation runs.

## Constraints

- The box test, the direct-drag maths, the combined handle set and the reported amount live in the render crate's 3D view code, which runs with no window and no GPU, and are tested there.
- Only the interface crates use the toolkit.
- Document changes go through the existing transform command, one gesture per drag.
- The new tool, the readout and the line are reachable through the control layer: the tool as a command and in the tool list, the two texts as controls a caller can list. Box select and direct drag need no new kind of place: a caller finds their start and end as world points, as tests find handles today.
- Tests drive the steps they test with simulated presses, drags and keys. A test fixture for a drag with Shift held is added; none exists.
- No new dependency.

## Left to the builder

Names of types and functions; the rectangle's exact colours from the theme; where beside the pointer the readout sits; the icon glyph; how the view hands its line to the status bar (the 2D view's shared-state route is the model).

## Shown before tests are written

Each new behaviour is run once in the real window and a picture is saved for the owner: a box in progress, a direct drag with its readout, a ring drag with its readout, the Transform tool's handles, and the status bar with a hidden-handles line.

## Tests

Through the window, each failing without the change:

1. A box from empty space over two primitives selects both, with Select and with Move.
2. A box that touches only a corner of an object selects it; an object hidden behind another is selected too.
3. Shift adds; a box over nothing clears; a locked object and a pin are left out.
4. Escape drops the box and keeps the selection.
5. A drag of under 4 points is a click.
6. With Pin active a drag selects nothing.
7. With Move, a drag that starts on a selected primitive moves it by the pointer's travel on the screen plane, in one undo step; Escape restores it; Ctrl snaps it.
8. The same drag with Select, Rotate or Scale active moves nothing.
9. A direct drag moves a selected piece, and moves every selected object when several are selected; a locked object stays.
10. An arrow drag shows the distance, a ring drag the angle, a scale drag the factor, each in display units and snapped under Ctrl; the text is gone after release.
11. The three hidden-handles lines show in their cases, and none shows while handles show.
12. T chooses Transform over the 3D view and not over the 2D view; the shared button's menu lists four tools with their keys; an arrow drag moves and a ring drag turns; a press on an arrowhead moves; a direct drag moves.

In the render crate, with no window: the rectangle test (inside, crossing, outside, behind the camera, both projections), the combined handle set and its hit at the places where handles meet, and the reported amount for each handle.

Existing tests that list the tools (the slot menu, the marked-tool helpers, the exit table, the menu tree text) are updated to the new tool.

## Documents

- `docs/TODO.md`: the two entries about showing why handles are hidden are removed.
- `docs/OPEN_BUGS.md`: the entry about a saved keymap that removed W, E or R also names T (T was the turn key before the tool keys changed).
- The skills of the scene, interface, render and core areas are updated; the scene skill is 28 characters under its size limit, so text moves to a reference file before anything is added.
- `docs/HISTORY.md` gets a section when the work is finished.
- The earlier design that lists these five as not built is a dated record and is left as it is.
