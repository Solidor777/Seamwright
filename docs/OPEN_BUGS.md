# Open Bugs

> Currently open bugs, one per line as `- [Kind] summary`. On resolution the entry moves to `CLOSED_BUGS.md`.

- [Interface] Menu and palette shortcut text shows key names instead of symbols (for example "Ctrl+Equals", "Ctrl+CloseBracket", "Period", "Comma"); the shortcut text code was not changed by the menu organisation work.
- [Pattern] A rectangle drawn edge to edge on a rectangular outline with the internal rectangle tool was refused as outside the outline; not reproduced in a test.
- [Scene] Save View and Update View are refused when zooming has left the orthographic height outside 1 to 1,000,000 mm, the range of the named-view kind; zoom has no clamp. Reported by review; not reproduced in a test.
- [Interface] The 3D view's wheel always zooms and ignores the wheel action of the navigation map. Reported by review; not reproduced in a test.
- [Interface] A wheel turn during an orbit or pan drag in the 3D view is lost, and a drag can outlive its button. Reported by review; not reproduced in a test.
- [Simulation] The edges and corners of a cube show through a cloth draped over it. Seen by the owner in two drapes over the default 200 mm cube, a 1,500 mm and a 500 mm square at 20 mm particle distance in Normal mode; the drape looks right otherwise. Cause not looked for.
