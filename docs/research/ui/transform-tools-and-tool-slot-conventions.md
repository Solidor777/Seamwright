# Transform tools, selection, tool slots and shortcuts in other editors

Web research of 2026-12-17 from public manuals and articles, for the design of the 3D view's tools. It records what was read and what could not be read; it designs nothing. "The owner" below is the project owner, whose request named the keys W, E and R.

## How to read the labels
- **read** = the cited page was fetched with WebFetch and the statement comes from it. WebFetch returns a model-made summary of the page, not its exact text, so even "read" items are second-hand summaries (quoted phrases below are from those summaries).
- **read (search summary)** = only a web-search result summary mentioned it; the page itself was not fetched. Treat as weaker.
- **inferred** = my reasoning, with what would confirm it.
- **not found** = no source obtained. Blocked (HTTP 403): docs.blender.org, helpx.adobe.com, support.marvelousdesigner.com, support.clo3d.com, support.maxon.net, inkscape.org, affinity.help, developer.blender.org. So Blender, Photoshop, Illustrator, Affinity, Inkscape, CLO and Marvelous Designer manual pages were NOT read directly.
- Houdini selection page and Maya per-tool pages: not reachable (404 / no content).

## 1. Selecting in a 3D view

| Program | Separate Select tool? | Click on object | Click on empty space | Shift / Ctrl click | Box select | Click another object while Move/Rotate/Scale active |
|---|---|---|---|---|---|---|
| Godot 4 | Yes, Select mode (Q per keymap page) | Selects (read) | not described | Shift adds; Shift-click selected deselects (read) | Drag a rectangle in select mode (read) | not described |
| Unity | No select tool; any tool selects; Q is the Hand/View tool | Selects; repeated click cycles overlapping objects (read) | not documented on that page | Shift adds; Ctrl(Cmd)-click adds/removes (read) | Drag a box (read) | Clicks still pick (inferred from there being no select tool; confirm in Unity "Scene picking" page) |
| Unreal | Yes, Q "Selection Tool" (read) | LMB selects, replacing selection (read) | page does not say | Ctrl or Shift + LMB adds (read) | Marquee drag in orthographic views; Shift adds, Ctrl+RMB drag removes (read); perspective box select not described | not described |
| Maya | Yes, Q (read) | not described on fetched page | not described | Sources disagree: one says Shift adds, others that Shift toggles; Ctrl removes; Shift+Ctrl adds (read, search summary) | Marquee (read, search summary) | not found |
| 3ds Max | Yes, Q (Smart Select) and W/E/R are "Select and Move/Rotate/Scale" (read) | tools named "Select and ..." (read) | not found | Ctrl+A all, Ctrl+D none, Ctrl+I invert (read) | Window/Crossing toggle Shift+O (read) | Yes by tool naming: W/E/R tools also select (read: tool names) |
| Blender | Toolbar has Tweak (select + move) and Select Box tools plus Move/Rotate/Scale and a combined Transform tool (read, search summary) | Select tool: selects under cursor and deselects others (read, search summary) | Deselects all in the Select tool (read, search summary) | not found in a fetched page | Select Box tool or drag (search summary) | Per the developer tracker summary, dragging a selected object runs a tweak; behaviour of click on other objects with Move active: not found |
| Houdini | Yes, Select tool (S) (read, search summary) | not found | not found | Shift-click on a selected polygon moves the handle to that island (read) | not found | not found |
| Cinema 4D | Live Selection etc.; Move/Rotate/Scale are separate (search summary) | not found | not found | not found | not found | not found |
| Marvelous Designer / CLO | Yes. Default "Unified Gizmo" combines select, move, rotate in one; optional "Divided Gizmo" splits them onto Q/W/E (read, search summary). In CLO the 3D Select/Move tool is Q; Shift adds/removes patterns; Ctrl+A selects all (search summary) | Selecting a pattern brings up the gizmo (search summary) | not found | Shift adds/removes (search summary) | not found | The unified gizmo selects and transforms in one tool (search summary) |

Sources: Godot https://docs.godotengine.org/en/stable/tutorials/3d/introduction_to_3d.html and https://docs.godotengine.org/en/4.4/tutorials/editor/default_key_mapping.html ; Unity https://docs.unity3d.com/6000.2/Documentation/Manual/SelectGameObjects.html ; Unreal https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine and https://dev.epicgames.com/documentation/en-us/unreal-engine/transforming-actors-in-unreal-engine ; Maya https://help.autodesk.com/cloudhelp/2024/ENU/Maya-Basics/files/GUID-B345E162-0149-4E09-AC98-48DCFC227F33.htm ; 3ds Max https://help.autodesk.com/view/3DSMAX/2025/ENU/?guid=GUID-A73E1B09-7BFE-4A22-8153-1D3D2237B8E9 ; Houdini https://www.sidefx.com/docs/houdini/basics/handles.html ; Blender https://docs.blender.org/manual/en/latest/scene_layout/object/tools/toolbar.html (not fetched; 403; search result only) ; Marvelous Designer https://support.marvelousdesigner.com/hc/en-us/articles/47358375424153-Divided-Gizmo and CLO https://support.clo3d.com/hc/en-us/articles/115000513928-Move-Rotate-Pattern-with-Gizmo (both 403; search summaries only).

Disagreement: the Godot intro-page summary lists "Select (V)" and a combined move+rotate "Q"; the Godot keymap page lists Select = Q. I trust the keymap page (a table) over the intro summary; the intro summary may be garbled. Both URLs above.

What the majority does (inferred from the rows): a click on an object selects it and replaces the selection; Shift (or Ctrl) adds; a drag on empty space is a box select; and the Move/Rotate/Scale tools double as select tools (Unity, 3ds Max, CLO unified gizmo, Blender's Tweak). Only Unreal, Godot, Maya, Houdini and Blender add a separate Select tool in the toolbar. What empty-space click does was documented in almost no fetched page; Blender's Select tool deselects (search summary only). Confirm by testing each program or reading their manuals directly.

## 2. The transform gizmo

| Program | Move | Rotate | Scale | Combined |
|---|---|---|---|---|
| Unity | Axis arrows; three small plane squares; Shift on centre gives a camera-plane square (read) | R/G/B circles per axis; outermost circle rotates in screen space; last-changed axis turns yellow (read) | Centre cube = uniform; per-axis handles allowed (read) | "Transform" tool (Y) combines all three; scale handles appear only with local handle rotation (read) |
| Unreal | Arrows; plane squares (XY, XZ, YZ); grey centre square/circle moves freely; mouse wheel moves nearer/farther (read) | Coloured arcs per axis; outer white arc rotates about the view axis; dragging between arcs gives free "arc ball" rotation (read) | Cube-tipped axis handles; triangles scale two axes; centre cube scales proportionally (read) | Space cycles gizmo type (read) |
| Houdini | Arrows; planes; centre widget moves on construction plane (read) | Rings; outer ring rotates about the view; drag between rings = free rotate (read) | Arrow per axis, plane two axes, centre point uniform (read) | "Combined" handle merges move and rotate; ball at ring crossing rotates freely (read) |
| Godot | Arrows; coloured rectangles move in two axes (read) | Arcs (read) | Arrows become cubes (read) | A trackball option exists (key U per summary) (read) |
| Blender | Arrows; small white circle moves freely in the view plane (read, search summary) | Rings; large white circle gives view-axis/free rotate (read, search summary) | Not read | Transform tool combines move+rotate+scale; Scale Cage tool (read, search summary) |
| Maya, 3ds Max, Cinema 4D | Not read in detail. 3ds Max has axis constraint keys F5/F6/F7, plane constraint F8, gizmo size keys "=" and "-" (read) | not read | not read | not read |
| Marvelous Designer / CLO | Pattern moves by dragging gizmo axes; rotation by dragging (search summary). Gizmo axes can be screen-aligned or local (search summary) | as left | as left | "Unified Gizmo" (select, move, rotate in one) is the default (search summary) |

Further points:
- Colours: red X, green Y, blue Z (Godot, read). Same in Unity (R/G/B circles, read).
- Hover and drag feedback: Unity turns the last-used rotation axis yellow (read). Hover highlight in other programs: not found in a fetched page. Houdini lets middle-mouse drag act on the active handle anywhere in the viewer "which helps when the widgets are hard to hit" (read, paraphrased from summary): https://www.sidefx.com/docs/houdini/basics/handles.html
- Numeric feedback during a drag: not found on any fetched page. Blender: typed numbers during a transform (search summary only) and Godot notes typed numeric input in Blender-style mode (read) but no on-gizmo readout was documented. Houdini has a value ladder on middle-mouse over a handle part (read).
- Snapping modifiers: Godot Ctrl snaps temporarily, Y toggles snap; steps set in the Transform menu (read). Unreal X taps/holds snapping, Z surface snap, V vertex snap, Alt copies (read). Unity V vertex snap, Shift+Ctrl surface snap, grid snap only in Global/Grid orientation (read, https://docs.unity.com/en-us/engine/6000.6/manual/working-with-scenes/scenes-manage-gameobjects/positioning-game-objects). Houdini Ctrl snaps to steps (P opens settings) (read). 3ds Max S toggles snaps, A toggles angle snap (read). Blender Ctrl toggles snapping, Shift gives fine control, applied after selecting a handle (read, search summary of the 5.2 manual).
- World vs local: Unity Local / Global / Grid handle rotation (read). Houdini Align submenu: world, object, camera, parent (read). Godot T = local space (read). CLO: screen-aligned or local gizmo (search summary). Unity pivot vs centre position (read).
- Cancel with Escape or right-click: not found on any fetched page (Godot, Unity, Unreal, Houdini pages all stated they do not describe it). WCAG pointer-cancellation guidance expects an abort or undo path for drags (read, section 5). Treat Escape-cancel as common practice that must be verified per program: inferred; confirm by testing or by Blender's modal-transform docs (not reachable).
- Screen-space size: Blender's gizmo API has a flag to scale with zoom, else the draw size is zoom-independent (read, search summary https://docs.blender.org/api/current/bpy.types.Gizmo.html). 3ds Max and Houdini have user-adjustable gizmo/handle size (read, links above). No source gave a pixel size.
- Universal gizmo exists in: Unity (Transform tool, Y), Houdini (Combined), Blender (Transform tool), Marvelous Designer/CLO (Unified), Godot (combined move+rotate per its intro page summary, uncertain), Unreal (Space cycles types but a combined one was not described).

## 3. Keyboard shortcuts

| Program | Select | Move | Rotate | Scale | Source / label |
|---|---|---|---|---|---|
| Godot | Q | W | E | R | https://docs.godotengine.org/en/4.4/tutorials/editor/default_key_mapping.html (read). Q/E also camera keys while right mouse held (search summary) |
| Unity | none (Q = Hand tool) | W | E | R (T Rect, Y Transform) | https://docs.unity.com/en-us/engine/6000.6/manual/working-with-scenes/scenes-manage-gameobjects/positioning-game-objects ; Q hand: .../using-the-scene-view/scene-view-navigation (read) |
| Unreal | Q | W | E | R | https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine (read); Space cycles gizmo type |
| Maya | Q | W | E | R | https://help.autodesk.com/cloudhelp/2024/ENU/Maya-Basics/files/GUID-B345E162-0149-4E09-AC98-48DCFC227F33.htm (read); Y = last used tool |
| 3ds Max | Q | W | E | R (Smart Scale) | https://help.autodesk.com/view/3DSMAX/2025/ENU/?guid=GUID-A73E1B09-7BFE-4A22-8153-1D3D2237B8E9 (read) |
| Marvelous Designer / CLO | Q | W (older M in some labels) | E | none | search summaries; "Divided Gizmo" Q/W/E from version 2.3.0; sources conflict on W vs M (read, search summary) |
| Houdini | S | T | R | E | https://www.sidefx.com/docs/houdini/basics/handles.html (read for T/R/E); S for Select via search summary. Modeler context swaps E and R (search summary) |
| Cinema 4D | not found | E | R | T | Maxon support article (403); search summary only. Keys 4/5/6 act on object only |
| Blender | click-drag tools via toolbar | G (grab) | R | S | search summary: G/R/S are modal transform keys, not tool switches. Toolbar tool keys: not found. Godot offers Blender-style G/R/S as an option (read) |

Programs matching the owner's W = move, E = scale, R = rotate: none found. The W/E/R-for-move/rotate/scale convention is used by Godot, Unity, Unreal, Maya, 3ds Max and Marvelous Designer/CLO. In all of them E = rotate and R = scale; the owner's E = scale / R = rotate is swapped relative to all of these. Houdini (T move, R rotate, E scale) and Cinema 4D (E move, R rotate, T scale) are the programs where E = scale or E = move; in Houdini R = rotate matches the owner's R but its move is T. Blender uses R = rotate and S = scale with G for move (modal, not tool-switching).
Most common convention: Q select, W move, E rotate, R scale (6 of 7 programs with default keys). 

## 4. Tool slots with several tools (press and hold)

| Program | Marker | Open menu | Other ways | Source |
|---|---|---|---|---|
| Photoshop | Small triangle at lower right of the icon | Press and hold | Right-click (Ctrl-click Mac); Shift + shortcut letter cycles through the group | read (search summary): howtogeek and teachucomp results; Adobe page 403: https://helpx.adobe.com/photoshop/using/tools.html |
| Illustrator | Small triangle at lower right | Hold the mouse button | Alt/Option + repeated click cycles; tear-off palette via flyout arrow (tear-off from secondary sources) | read (search summary) quoting Adobe help: https://helpx.adobe.com/illustrator/using/tools.html |
| Affinity | Small triangle | Click and hold, "wait briefly"; clicking the triangle opens immediately | Letters cycle related tools (third-party list) | read (search summary) of a pre-V2 forum thread https://forum.affinity.serif.com/index.php?/topic/91689-suggestion-for-tools-with-fly-outs/ ; may have changed |
| GIMP | not found | Hover over the group or long-click | Preference "Use tool groups" turns grouping off, showing all tools | read: https://docs.gimp.org/3.0/en/gimp-prefs-toolbox.html |
| Krita | not found | not found (no documented press-and-hold on toolbox in results) | "Cycle Selection Tools" user-assignable | read (search summary) forum threads; no manual page found |
| Figma | Arrow/caret beside the icon | Click the arrow (no press-and-hold documented) | Move tools menu holds Move, Hand, Scale; Shape menu holds Rectangle, Line, Arrow, Ellipse, Polygon, Star | read: https://help.figma.com/hc/en-us/articles/360041064174-Access-design-tools-from-the-toolbar |
| Inkscape | not found | not found | S selector, N node, R rectangle (search summary) | 403 |
| Maya | not applicable | Click-hold on a tool key opens a marking menu (Q-click Selection Mask, W-click Move menu) | | read: Maya Tool Box URL in section 3 |
| Unity / Unreal / Godot | Tools are icons in an overlay/toolbar, not grouped slots in the pages read | | | not found |

- Hold duration: no source gave a number for these programs. Apple's UIKit default for a long-press recogniser is 0.5 s, per the WebFetch response about the Apple page, which said it was answering from general knowledge, not the page text, so treat it as unverified: https://developer.apple.com/design/human-interface-guidelines/gestures (page text not retrieved).
- Menu contents (icon, name, shortcut, active mark) and whether the slot then shows the last-chosen tool: not found on a fetched page. The Photoshop and Illustrator summaries imply the slot shows the chosen tool (inferred; confirm in Adobe's pages).
- Shortcut interaction: Photoshop (Shift+letter cycles within a group), Illustrator (Alt+click cycles), Affinity (letters cycle, third-party), GIMP Dodge/Burn share Shift+D and toggle (read, search summary). Maya/Unreal/Godot/Unity give one key per tool with no grouped slot. Marvelous Designer's Divided Gizmo gives one key per tool.

## 5. Accessibility of press-and-hold

- WCAG 2.2 SC 2.5.1 Pointer Gestures: multipoint or path-based gestures need a single-pointer alternative; dragging is not path-based; the page lists "long presses, or click-and-hold" among acceptable single-pointer inputs; keyboard support alone does not satisfy the criterion. read: https://www.w3.org/WAI/WCAG22/Understanding/pointer-gestures.html
- WCAG 2.2 SC 2.5.7 Dragging Movements: "For any action that involves dragging, provide a simple pointer alternative"; the page does not set a separate long-press rule. read: https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements.html
- SC 2.1.1 Keyboard: all functionality available by keyboard; actions should not depend on precise keystroke timing or holding a key for a long time. read: https://www.w3.org/WAI/WCAG22/Understanding/keyboard.html
- SC 2.1.4 Character Key Shortcuts: single-letter shortcuts must be turnable off, remappable with a non-printing key, or active only on focus. This directly affects W/E/R/Space. read: https://www.w3.org/WAI/WCAG22/Understanding/character-key-shortcuts.html
- SC 2.5.2 Pointer Cancellation: functions should fire on release, allow abort, or reverse a press-and-hold popup on release. read: https://www.w3.org/WAI/WCAG22/Understanding/pointer-cancellation.html
- SC 2.5.8 Target Size (Minimum): 24 by 24 CSS px, or 24 px spacing; 44 px for the Enhanced criterion. read: https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html
- Apple HIG and Material guidance on long press: page text not retrieved; search summaries did not locate an official statement. not found. (A WebFetch answer said Apple advises long press reveal secondary options and not be the only path, but it labelled this as general knowledge.)
- Alternatives that programs give: right-click (Photoshop, search summary); a clickable triangle that opens immediately (Affinity, search summary); hover to open (GIMP, read); a visible arrow button (Figma, read); keyboard cycling (Photoshop Shift+letter; Illustrator Alt+click).
- WCAG is a web standard. Its application to a desktop immediate-mode app is inferred, not stated by W3C in these pages.

## 6. The Space key

- Blender: Spacebar action is a preference; default is Play (starts/stops playback); Shift+Space plays if another action is chosen (read, search summary of https://docs.blender.org/manual/en/latest/editors/preferences/keymap.html).
- Maya: Alt+V toggles playback, Esc stops; Space for playback is third-party only and unconfirmed (read, search summary https://help.autodesk.com/cloudhelp/2025/ENU/Maya-Basics/files/GUID-277ADCBF-6277-4B32-81E0-AEB6D081153F.htm).
- Unreal: Space cycles Move/Rotate/Scale gizmos, not playback; Ctrl+R toggles real-time playback (read, https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine).
- 3ds Max: Space is "Lock" (selection lock) in the quad-menu table (read, https://help.autodesk.com/view/3DSMAX/2025/ENU/?guid=GUID-A73E1B09-7BFE-4A22-8153-1D3D2237B8E9).
- Godot 3D editor: no Space shortcut listed; Space is Pan View in the 2D editor (read, Godot keymap URL).
- Unity navigation page does not mention Space (read); Q is the hand tool.
- CLO and Marvelous Designer: Space starts/stops (toggles) simulation; the manual calls it a key to keep because the function is the most important; icon grey when off, blue when on (read, search summary of CLO manual and tutorials; sources: https://www.skillshare.com/en/classes/learn-digital-fashion-with-clo-3d-and-marvelous-designer/846238457 and https://support.clo3d.com/hc/en-us/community/posts/360042916353-Turn-off-simulation, not fetched).
- Drawing programs: Photoshop holds Space for a temporary Hand tool and releasing returns to the prior tool (read, search summary of https://helpx.adobe.com/photoshop/using/tool-techniques/hand-tool.html); Krita: hold Space and left-drag pans (read, https://docs.krita.org/en/reference_manual/tools/pan.html); Figma: holding Space temporarily activates Hand (read, https://help.figma.com/hc/en-us/articles/360041064174-Access-design-tools-from-the-toolbar).
- Programs with both: After Effects/Premiere: a tap plays/pauses and a hold gives the Hand tool; users report mix-ups where a tap is read as the hand tool (read, search summary https://community.adobe.com/t5/after-effects/spacebar-switches-to-handtool/m-p/11818110). Which view has focus decides the action in the programs listed (inferred; no page states the rule). Tap-versus-hold timing threshold: not found.

## 7. Published guidance on gizmo usability

- Conner et al., "Three-Dimensional Widgets" (1992): a handle limits movement to the axis or rotation it represents; modifier keys and buttons can produce the same constraints but users have no easy way to discover them (read, search summary of https://dl.acm.org/doi/pdf/10.1145/147156.147199 ; the nellardo.com PDF failed with an SSL error).
- Ink & Switch "Gizmo Design": a full circle is "more touchable" than a semicircle; shapes were "visually lightweight" because many gizmos show at once; avoid relying on colour alone for state. Design rationale, not measured results. read: https://www.inkandswitch.com/ink/notes/gizmo-design/
- Open-source issue with concrete picking rules: extra pick tolerance 10% of gizmo radius (0 to 25%); Move/Scale hit area centred on arrowhead or cube body, not the tip, shaft not interactive; do not require exact triangle hits; direct hits beat tolerance-only hits; hidden back-side ring regions not pickable; axes keep a stable positive direction rather than flipping toward the camera. These are one project's proposals, not a standard. read: https://github.com/Cruel/nt/issues/696
- Occlusion: users in an Unreal 5.6 forum thread said the gizmo used to show dark grey when buried behind objects, and that losing this made placing meshes slower; user claims, not a study. read: https://forums.unrealengine.com/t/unreal-5-6-transform-gizmo-no-longer-shows-occlusion/2619597
- Hard-to-hit widgets: Houdini offers middle-mouse drag as an alternative that acts on the active handle without hitting a widget (read, handles URL above).
- NN/g, direct manipulation: visible objects, immediate feedback, easy recovery; drawbacks include precision and tiredness, and experts prefer shortcuts (read, https://www.nngroup.com/articles/direct-manipulation/).
- Other search results (Blender gizmo design task T54661, a handle-size issue in an open-source engine) were not fetched or were blocked. Handle size and depth cues: no authoritative numeric guidance found.

## Majority conventions
1. Select tool: most editors with a toolbar (Unreal, Godot, Maya, 3ds Max, CLO/MD) give it key Q; Unity and Blender fold selection into the transform tools.
2. Click on an object selects and replaces; Shift or Ctrl adds; drag on empty space box-selects (Godot, Unity, Unreal ortho, Maya).
3. Empty-space click: undocumented almost everywhere read; Blender's Select tool deselects (search summary).
4. Gizmo move: axis arrows plus plane squares plus a free-move centre; rotate: one ring per axis, an outer view-aligned ring, and free rotation between rings; scale: axis boxes plus a centre uniform handle (Unity, Unreal, Houdini, Godot).
5. Axis colours red X, green Y, blue Z.
6. Snapping: hold Ctrl for temporary snapping in Godot, Houdini and Blender; Unreal uses X.
7. Local/global toggle is a setting, not a gizmo handle (Unity, Houdini, Godot, CLO).
8. A combined gizmo exists in Unity, Houdini, Blender, CLO/MD.
9. Keys: Q select, W move, E rotate, R scale in six of eight programs. The owner's E = scale and R = rotate matches none of them; Houdini and Cinema 4D differ entirely.
10. Slots: corner triangle, press-and-hold to open (Photoshop, Illustrator, Affinity, GIMP long-click/hover), with right-click or a cycle key as alternatives; Figma uses a visible arrow instead. Hold time in seconds: not found.
11. Accessibility: WCAG says offer a non-hold alternative and make single-letter shortcuts disableable or remappable.
12. Space: play/pause or sim toggle in animation and simulation programs (Blender, CLO/MD, After Effects); hold-for-pan in drawing programs (Photoshop, Krita, Figma, After Effects); Unreal uses Space to cycle gizmos instead.
13. Escape or right-click to cancel a drag: not documented in fetched pages.
14. Hit areas: generous, centred on the visible handle head; avoid requiring exact hits (one open-source source only).

## Gaps and conflicts to resolve
- Direct reads of Blender, Photoshop, Illustrator, Affinity, Inkscape, CLO and Marvelous Designer manuals were blocked (403); their claims are search summaries only.
- Tool-slot hold duration, menu contents, last-chosen display: not found.
- Escape/right-click cancel: not found.
