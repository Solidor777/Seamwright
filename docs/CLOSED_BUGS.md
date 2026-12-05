# Closed Bugs

> Resolved bugs, one per line as `- [Kind] summary`, moved here from `OPEN_BUGS.md` on verified resolution.

- [Interface] The menus are poorly organised: Copy, Paste, Mirror Paste, Delete and the selection commands sit in an automatic Tools submenu of about 47 entries instead of Edit; the mode tools are in View; View is one list of about 40 entries; no menu has separators; on-off entries show no checked state; disabled entries give no reason; there is no Help menu.
- [Interface] A paste started by its shortcut landed 12.5 mm off vertically from the pointer. Measured: the status-bar prompt appearing as the tool starts moved the canvas down 25 points and made it 25 points shorter, and the click was converted with that new rectangle, so the pointer mapped to another pattern point. Fixed: the canvas converts the pointer through the rectangle it had in the frame before the prompt appeared; the at-pointer paste test checks x and y to 0.001 mm.
