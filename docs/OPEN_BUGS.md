# Open Bugs

> Currently open bugs, one per line as `- [Kind] summary`. On resolution the entry moves to `CLOSED_BUGS.md`.

- [Interface] Menu and palette shortcut text shows key names instead of symbols (for example "Ctrl+Equals", "Ctrl+CloseBracket", "Period", "Comma"); the shortcut text code was not changed by the menu organisation work.
- [Pattern] A rectangle drawn edge to edge on a rectangular outline with the internal rectangle tool was refused as outside the outline; not reproduced in a test.
- [Scene] Save View and Update View are refused when zooming has left the orthographic height outside 1 to 1,000,000 mm, the range of the named-view kind; zoom has no clamp. Reported by review; not reproduced in a test.
- [Interface] The 3D view's wheel always zooms and ignores the wheel action of the navigation map. Reported by review; not reproduced in a test.
- [Interface] A wheel turn during an orbit or pan drag in the 3D view is lost, and a drag can outlive its button. Reported by review; not reproduced in a test.
- [Simulation] A cloth at 10 mm particle distance draped over a cube in Normal mode often keeps moving slightly and never settles, so Simulate does not go to sleep. Measured on the 500 mm square over the 200 mm cube: 3 of 4 start positions had not settled after 1,800 steps, where contact on vertices alone settled all 4 with the cube showing through. At 20 mm all 4 settle. Four Newton iterations with a linear-solver tolerance of 3e-2 settle all 8; the choice is in `docs/superpowers/specs/2026-12-16-cloth-contact-between-vertices-design.md`.
- [Simulation] The tip of a cone shows through the cloth at 10 mm particle distance and under a large cloth. Measured: 1.2 to 2.4 mm inside at rest for a 500 mm square at 10 mm, about 9 mm for a 1,000 mm square at 10 mm; a 500 mm square at 20 mm rests outside. A push remembered per contact keeps the tip out and leaves some drapes unsettled; the readings are in `docs/superpowers/specs/2026-12-16-cloth-contact-between-vertices-design.md`.
