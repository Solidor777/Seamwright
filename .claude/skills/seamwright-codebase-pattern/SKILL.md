---
name: seamwright-codebase-pattern
description: Use before reading, planning, implementing or reviewing code under src/seamwright-doc/src/pattern/, src/seamwright-cmd/src/builtin/pattern/ or src/seamwright-ui/src/canvas/, or any code that creates, edits, selects or draws pattern pieces. Holds the pattern model's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the pattern domain

The pattern domain is the sewing-pattern model stored in the document, the commands that edit it and the canvas that draws it. Load `seamwright-codebase-core` first for the project-wide rules, and `seamwright-codebase-doc` for the document crate the model sits on.

## Seams

- **Five kinds** (module `seamwright_doc::pattern`, not re-exported at the crate root): `pattern.point`, `pattern.segment`, `pattern.contour`, `pattern.piece` and `pattern.guide`. `kind_schemas` is their one definition; `PatternKinds` holds their ids. A mod registers them under the section `NAMESPACE` at `SECTION_VERSION`.
- **Typed views** (`PointView`, `SegmentView`, `ContourView`, `PieceView`, `GuideView`): each has `read(&Object)` and returns `PatternError::WrongKind` for another kind or `PatternError::BadValue` for a value of the wrong type. Code reads pattern objects through views, never by parameter name.
- **`segment_curves`**: the one place a segment's shape and handles become curves. Callers pass the resolved end points and via points. A geometry refusal comes back as the `GeomError` unchanged.
- **`PatternError`**: every pattern failure. `message` builds a `Message` keyed `pattern.error_<key>`; `ERROR_KEYS` lists the keys and `english` gives each one's text for `MessageDef` registration.

## Invariants

- One object per point, segment, contour and piece. A point is shared by the segments that meet at it.
- Each segment is owned by one contour, each contour by one piece, each piece by the document.
- A handle is an offset from its own end point: `handle_start` from the segment's start, `handle_end` from its end. A conic's control point is `start + handle_start`.
- The pattern plane is y up. Lengths are millimetres and angles radians, both `f64`.

## Gotchas

- A zero spline handle means automatic: `segment_curves` passes `None` to `catmull_rom`. A line ignores handles, and a Bezier or conic uses them as given, zero included.
- `PatternError` keys are message keys prefixed `error_`, so they never collide with a command id in the same namespace.
- Required references (a segment's end points, a piece's outline) have no default, so inserting such an object without them fails the schema.
- Every kind has a `locked` flag. Views read it; refusing an edit on a locked object is the commands' job.

## Tests and fixtures

- Tests sit beside each file: `pattern/kinds/tests.rs`, `pattern/views/tests.rs`, `pattern/error/tests.rs`.
- Fixtures are in the document crate's private `fixtures` module: `pattern_catalog`, `insert_point`, `insert_line`, `insert_rect_piece`, `segment_view`, `assert_close` and `assert_point_close`.
