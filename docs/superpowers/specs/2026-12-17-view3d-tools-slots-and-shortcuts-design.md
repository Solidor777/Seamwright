# 3D tools, tool slots and shortcuts: design

**Why.** The owner tried to arrange a piece in the 3D view and could not turn it with the mouse. The audit of the program as built found the cause: the Transform tool starts switched off, it starts in Move, and Rotate sits behind a small arrow button or the key T. Nothing on screen says which tool is active. The owner also asked for a Select tool, for related tools to share one button in the tool box, for the keys W, E, R and Space, and for pieces in the 2D view to look solid.

**Goal.** A person who selects a piece or a solid in the 3D view sees handles on it at once, and reaches move, rotate and scale with one click or one key. **Not goals:** new kinds of handle, selecting by dragging a box, typed values during a drag. **Must not happen:** a key that means one thing in the 2D view silently changes to another there; a button that only a timed press can reach.

Sources: the audit of the program as built (in the work folder, not kept) and `docs/research/ui/transform-tools-and-tool-slot-conventions.md`.

## Approaches

**The tools.**

1. **One tool is always active: Select, Move, Rotate, Scale or Pin; Move at the start (picked).** Selecting an object shows its handles without another step, and the tool box shows which tool is active. Select is a tool with no handles, so nothing moves by accident.
2. Keep the Transform tool as a switch that starts off, and add only the keys and the shared button. A new document would still show nothing to grab, and there would still be no Select tool.
3. One handle set that moves and turns at once, the default of the two garment programs surveyed. It needs the fewest steps to turn a piece. The owner asked for move, rotate and scale as separate tools in one slot, so this is left as a later choice.

**The keys.** W, E and R already belong to Walk Pieces, Ellipse Piece and Rectangle Piece in the 2D view.

1. **A shortcut can belong to one panel, and acts when the pointer is over that panel (picked).** W over the 3D view is Move; W over the 2D view is still Walk Pieces. Focus already acts on the view under the pointer, so the rule is not new to the program.
2. Give the 2D tools other keys. It changes keys people already use and leaves every later view with the same problem.
3. Let the 3D keys act everywhere. The 2D tools would lose their keys.

## Design

### The tools of the 3D view

- One of five tools is active: **Select**, **Move**, **Rotate**, **Scale**, **Pin**. Move is active when the program starts. The active tool is shared by all open documents, as the tool state is today.
- **Select** draws no handles and grabs no cloth. A click selects as it does today: an object alone, Shift to add or remove, empty space to clear.
- **Move, Rotate, Scale** draw their handles on the selection whenever it holds an unlocked solid or piece and no simulation runs. A click that misses the handles still selects, as today. While a simulation runs, a press on cloth grabs it, as today.
- **Pin** works as today. Escape with no pin started returns to the tool that was active before Pin. So does a click on the lit Pin button and the Pin Tool command while Pin is active.
- **During a simulation** Move, Rotate and Scale grab cloth. Select selects and Pin pins; neither grabs.
- The five tools are tool-mode commands, so the control layer lists them. Select, Move, Rotate and Scale are a choice of one; Pin stays a switch. The control layer so reports Move Tool as the tool that is on when no 2D tool runs, and it cannot switch a choice tool off: choosing another tool ends it.
- **Escape** otherwise cancels a drag, lets go of grabbed cloth or drops a started pin, and never changes the tool. Today it switches the Transform tool off.
- The command that switched the Transform tool on and off is removed. The commands that chose Move, Rotate and Scale keep their ids and are named Move Tool, Rotate Tool and Scale Tool; Select Tool is new. The Transform submenu of the Tools menu lists Select Tool, Move Tool, Rotate Tool, Scale Tool and the two axes entries.
- A press within 12 points of a handle takes it, where it is 8 today. That makes the band 24 points wide, the smallest target size WCAG 2.2 names (success criterion 2.5.8).

### Tool slots

A slot is one button in a tool grid that holds several commands and shows one of them, its active member.

- **Face.** The icon of the active member, and a small triangle in the lower right corner. Simulate, which already opens its modes on a held press, gets the same triangle.
- **Click.** Runs the active member.
- **Held press of half a second, or a click with the secondary button.** Opens a menu beside the button. Each row has the member's icon, name and shortcut; the active member is marked. Choosing a row runs that member and makes it the active member. Simulate's menu also opens on a secondary click.
- **Any other route.** A member run by its shortcut, a menu, the command palette or the control layer also becomes the slot's active member.
- **Pressed look.** A slot looks pressed when its active member is the active tool.
- **Start.** The first member is active. The choice is not saved when the program closes.
- Mods add a slot through the same registrar as the built-in ones. The arrow button with a dropdown that the Transform tool used has no other user and is removed.

The 3D view's grid, two columns:

| | |
|---|---|
| Select | slot: Move, Rotate, Scale |
| Pin | slot: Add Cube, Add Sphere, Add Capsule, Add Cone |
| Simulate | Reset Cloth |

Choosing Add Sphere in the menu adds a sphere at once and leaves the sphere on the button, so the next click adds another.

### Shortcuts

- **In the 3D view:** Q Select, W Move, E Scale, R Rotate. The owner named W, E and R. Six of the eight programs surveyed use E for rotate and R for scale; the keys can be changed in Preferences. G, T and S, today's keys for move, rotate and scale, are removed.
- **Everywhere:** Space switches Simulate on and off.
- **A shortcut limited to a panel.** A command can limit its shortcuts to one panel. The limit belongs to the command, not to a chord: a person who changes Rotate Tool from R to Y gets Y in the 3D view only, and cannot choose a limit. A saved keymap file keeps its format. The keymap holds one action for each chord and limit, so when the actions on a chord differ from the defaults the file lists the chord as removed and lists every action it now has.
- **The key panel.** A limited shortcut acts when its panel is the key panel: the panel whose pane holds the pointer, or the panel with the panel focus when the pointer is over no pane. The pane is the whole area the dock gives the panel, so the 3D view's tool grid and top bar count as the 3D view. In its panel a limited shortcut wins over a shortcut on the same chord that has no limit.
- **Clashes.** Two actions clash when they share a chord and the same limit, or neither has one. The default keymap has no clash on any of the three systems, and a test says so. Preferences shows the panel beside a limited shortcut and checks a new chord by the same rule. Keymap files saved before this still load.
- **Space, Enter and Tab.** Preferences accepts Space as a shortcut; Enter and Tab stay refused. While a widget has the keyboard focus, a plain Space goes to the widget and not to a shortcut, so a button reached with Tab is still pressed with Space. A button clicked with the mouse must not take Space this way: after a click on Reset Cloth, Space still switches Simulate. A test says so; if the toolkit gives a clicked button the keyboard focus, the work stops there for a decision.

### Pieces in the 2D view

The owner saw pieces as wireframe. Pieces are filled today, but the fill is close to the background: lightness (CIE L\*) 24 against 11 in the dark palette and 90 against 98 in the light one. In the owner's reference picture the difference is about 23.

- The fill and the background differ by at least 20 in lightness in both palettes. Starting values: fill (92, 88, 82) in the dark palette and (198, 190, 174) in the light one.
- Every colour drawn on a piece (outline, internal lines, holes, selection, hover, handles, text, locked, warning) keeps a contrast of at least 3 to 1 against the new fill; a colour that falls below is adjusted.
- The first step is a picture of a new rectangle piece in a real window, in both palettes, to confirm this is what the owner saw. The same picture is taken after the change.
- **The grid lies under the pieces.** The first pictures showed the grid lines drawn over the fill, which makes a filled piece look like a mesh. A filled piece hides the grid behind it. The grid still shows through a hole and through a piece drawn in the Transparent style. Guides, selection marks, handles and labels stay on top of the pieces. Grid snapping does not change.

## Known limits

- Scale has no handles for a piece, because a piece's size is set in 2D. With only a piece selected, E shows nothing.
- If a person sets Space as the held key of a pan gesture, the press that starts the pan also switches Simulate.
- The handles stay hidden during a simulation and for a locked object, with no message.

## Not built, for the owner to decide

1. Selecting by dragging a box over empty space.
2. Dragging a selected object itself, without a handle.
3. A readout of the angle or distance during a drag.
4. A line in the status bar that says why no handles are shown.
5. One handle set for move and turn together.

## Tests

Each of these is done through the window with simulated clicks, drags and keys, and fails without the change.

- A new document with one piece selected shows the move handles in the 3D view with no tool click.
- R with the pointer over the 3D view shows the rings and the slot shows Rotate; dragging a ring turns the piece in one undo step.
- R with the pointer over the 2D view starts Rectangle Piece and leaves the 3D tool as it was.
- A held press on the Move, Rotate, Scale slot lists the three tools with their keys; choosing Scale makes it the active tool and the slot's face. A secondary click opens the same menu.
- A click on the primitive slot adds a cube. Choosing Add Sphere adds a sphere and changes the face; the next click adds a sphere.
- Q hides the handles; a click still selects.
- Space starts and stops the simulation with the pointer over either view, also right after a mouse click on a grid button. With a button focused by Tab, Space presses that button.
- W with the pointer over the 3D view's tool grid or top bar chooses Move.
- With Pin active, a click on the Pin button returns to the tool that was active before.
- During a simulation a press on cloth grabs it with Move active and selects with Select active.
- Escape with a transform tool active leaves the tool active.
- A press 11 points from a ring starts a drag; a press 13 points away does not.

Unit tests: lookup of limited and unlimited shortcuts, the clash rule, the default keymap free of clashes on three systems, Preferences accepting Space, an older keymap file, the palettes' lightness difference and contrasts.

Execution method: parallel
