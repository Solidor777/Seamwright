---
name: seamwright-codebase-doc
description: Use before reading, planning, implementing or reviewing code under src/seamwright-doc/, or any code that builds on the Seamwright document model, the undo history, the parameter schema types, messages or the native file format. Holds the crate's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests and fixtures are.
---

# Seamwright codebase: the document crate

`seamwright-doc` is the headless document core: objects with stable ids, parameter schemas, a recorded undo history, messages, and the native file format. Load `seamwright-codebase-core` first for the project-wide rules.

## Seams

What other crates call (all re-exported at the crate root unless noted):

| Need | Types |
|---|---|
| Change a document | `Editor`, `Transaction`, `EditError`, `GestureId` |
| Read a document | `Document`, `DocumentContent`, `Object`, `ObjectId`, `OpaqueSection`, `History` |
| Declare what a mod stores | `Catalog`, `SectionSchema`, `SectionMigration`, `KindSchema`, `ParamSchema`, `ParamDef`, `ParamType`, `CatalogError`, `SchemaError` |
| Values and names | `Value`, `Unit` (Dimensionless, Millimetre, Radian, NewtonPerMetre: symbol `N/m`, file key `n_per_m`; Newton: symbol `N`, file key `n`), `Blob`, `ParamValues`, `Namespace`, `QualifiedName`, `KindId`, `ParamName`, `NameError` |
| User-visible text | `Message` (a key plus named arguments) |
| Move objects between documents | `Fragment`, `FragmentObject`, `Transaction::insert_fragment`, `FRAGMENT_FORMAT_TAG`, `FRAGMENT_FORMAT_VERSION`, `MAX_FRAGMENT_BYTES` |
| Files, any format | `Loaded`, `LoadWarning`, `HistoryDiscardReason`, `ReadError`, `ReadErrorKind`, `Location`, `WriteError` |
| The native format | module `native`: `read`, `write` (document, history, view state, catalog), `FILE_EXTENSION`, `FORMAT_TAG`, `FORMAT_VERSION`, `MAX_ENTRIES`, `MAX_ENTRY_BYTES`, `MAX_TOTAL_BYTES` |

`seamwright-cmd` is the caller today. The exchange-format crate and the interface crate come later and use the same seam.

What this crate calls: `seamwright-geom` (workspace), `glam` (`DVec2` for points), `serde_json` (JSON trees, built and read by hand), `zip` (the container), `thiserror`, `tracing`.

The module `scene` holds the four primitive kinds (`scene.cone`, `scene.cube`, `scene.capsule`, `scene.sphere`), each with the groups `GROUP_TRANSFORM` (`position`, `rotation`, `scale`), `GROUP_SHAPE` (its sizes) and `GROUP_LOCK` (`locked`, default false, so a file saved before the flag existed opens with every primitive unlocked), `solid_of` (object to `Solid`, `None` for another kind or values that make no solid), `default_values` (a new primitive standing on the ground), `placement_values` (a `Solid`'s position, rotation, scale and sizes by parameter name, the inverse of `solid_of`) and `is_locked` (true only for a primitive whose `locked` is true). It also holds the named-view kind `scene.view` with `NamedView`, `view_of` and `view_values`; `SceneKinds` and `solid_of` leave that kind out, so a view never draws. The scene skill (`seamwright-codebase-scene`) owns it.

The module `view` (a public module, not re-exported at the crate root) holds the saved view of a document as plain numbers so a headless reader can use it: `ViewState` (the active `ViewCamera`, one `CameraPose` per camera used so far, the `DisplayMode`), `ViewCamera` (Free and the six side cameras), `CameraPose` (eye, target, up, pivot in millimetres and a `Projection`: a vertical field of view in radians or an orthographic height in millimetres), `PoseFault` and `ViewStateError`; `ViewCamera` and `DisplayMode` have `id` and `from_id` for their file forms. `ViewState::from_parts` is the one checked path for data read from a file; `set_active` and `set_pose` trust poses built from camera maths.

The module `cloth` (public, not re-exported; namespace `sim`, `SECTION_VERSION` 3, `migrate_section` renames a version-1 pin's `held` to `at` and removes a version-2 pin's second strength; the schema defaults then give split 50 and pull 0 N) holds the stored drape: the kinds `sim.cloth` and `sim.pin` (`ClothKinds`, `kind_schemas`), the typed views `ClothView` (`piece`, 2D `vertices` in pattern millimetres, `triangles`, `boundary` = the leading vertices on the outline and internal contours, world `positions` in millimetres, `start: Option<Placement>`, the piece's placement before it was first draped, stored as the lists `start_position` and `start_rotation` of one value or none, empty by default, so a file without them opens with its drape and no known start; `read`, `values`) and `PinView` (`piece`, `anchor` in pattern millimetres, `to` an optional primitive or piece, `at` in millimetres in the target's frame, `strength_n_m` between `MIN_PIN_STRENGTH_N_M` (0) and `MAX_PIN_STRENGTH_N_M`, default `DEFAULT_PIN_STRENGTH_N_M`, one value for both sides; `split_percent` 0 to `MAX_PIN_SPLIT_PERCENT` (100), default `DEFAULT_PIN_SPLIT_PERCENT` (50), the share of the pull that goes to the held piece; `pull_n`, newtons, default 0, the pull a run keeps, stored with the any-type so the property panel does not list it), `ClothError`, `MAX_MESH_ITEMS` and `cloth_fits(&PatternGeometry, &ClothView)`, true when the piece exists, each of the first `boundary` vertices lies within `FIT_TOLERANCE_MM` (0.01) of the outline or a kept internal contour, and each contour vertex lies within it of a boundary vertex. The simulation skill (`seamwright-codebase-sim`) owns how the kinds are used.

The module `pattern` holds the sewing-pattern kinds, typed views, `PatternGeometry` and `pattern::measure` (headless `contour_position`, `length_along`, `internal_distances` and `walk_pose`, which read a document and never change one); `seamwright-codebase-pattern` owns it. Its `PatternGeometry::is_locked` answers whether a kept object, or a piece or contour that owns it, has `locked` set. Its `side` submodule holds `SeamSide` and `SideGeom`; the module `sewing` holds the kind `sewing.seam` and `SeamView` (`seamwright-codebase-sewing`).
- **Scope timers.** Group `io`, declared in `native`: writing a project is the scope `io.save` and reading one `io.load`. Prof skill.

## Invariants

- Object ids come from a counter in the `Document` that never moves back. A file whose object id is at or past its stored counter is refused (`IdBeyondCounter`).
- A `Document` changes only through a `Transaction` inside `Editor::edit`. Undo and redo replay what transactions recorded.
- A closure passed to `Editor::edit` that returns an error rolls back everything it did.
- One section per mod namespace. A kind's namespace names the section its objects are stored in, and a kind needs its section registered first (`CatalogError::SectionMissing`).
- Values state their units in the file. Lengths are millimetres and angles radians, both `f64`.
- A section whose mod is not loaded is kept as an `OpaqueSection` and written back as stored.
- A broken history is discarded with `LoadWarning::HistoryDiscarded` and a `HistoryDiscardReason`. It does not fail the read. A fault in the manifest or in a section does.
- The saved view (`view.json`, listed by the manifest member `view`; `Loaded::view_state`) is optional like the history: a missing member gives `None` with no warning, and an unreadable or refused entry gives `None` and `LoadWarning::ViewStateDiscarded` located in `view.json` (`ReadErrorKind::BadViewState` wraps a `ViewStateError`). A manifest `view` member naming another entry fails the read.
- A `ViewState` always holds a pose for the free camera and for the active camera: `from_parts` refuses a set of parts without them (`ViewStateError::MissingCamera`), and `set_active` takes the pose with the camera. `from_parts` also refuses a side camera with a perspective projection (`SideNotOrthographic`) and a pose that fails `CameraPose::check` (`Pose`); the setters check nothing.
- Readers return a `ReadError` for bad input and do not panic. A `ReadError` carries a `Location` (entry, JSON pointer, line and column where known).
- The writer gives the same bytes for the same document and history.
- No user-visible text is composed in English. Labels and mod-supplied failure text are `Message` values. `&'static str` fields of errors hold tokens from closed lists. The file stores label keys and arguments.

## Gotchas

- **Fragments.** `Fragment::extract` takes the roots and every object reachable through `Ref` and `RefList` values (an unknown root or target is `EditError::UnknownObject`). `to_json` and `from_json` reuse the native value encoding and section-entry object form; `from_json` checks in a fixed order (size, JSON, shape, tag, version, kinds, schema, duplicate ids, dangling references) and locates each fault by JSON pointer under the entry name `fragment`. The text form carries no blobs: a blob or a non-Unicode path makes text that `from_json` refuses. `Transaction::insert_fragment` inserts in dependency order, rewrites references through the returned old-to-new map, and a cycle or an outside reference is `EditError::RefTarget`. The helpers it shares with the native reader are `pub(crate)` in `native::values` and `native::sections` (`checked_values` is the one schema check).
- **Gestures.** Edits with the same `GestureId`, with nothing recorded between them, merge into one undo step. `Editor::undo` and `Editor::redo` clear the open gesture. `Editor::mark_saved` does not. `Editor::open_gesture` returns the gesture whose next edit would merge (`None` when none is open); the simulation run's pending edit compares it with the run's gesture to decide whether its write joins a drag. `Editor::cancel_gesture` reverts and drops the newest step only when the open gesture is the one given.
- **What a transaction did.** `Transaction::before` returns a clone of the document with this transaction's recorded operations reverted (one clone per call; its cost is not measured). `Transaction::touched` lists the ids inserted, set or removed, ascending, each once; an id set and then set back still counts. After-edit rules read both to tell a rigid 2D motion of a piece from any other edit of it.
- **The load check drops a stale cloth.** `native::read` removes every `sim.cloth` that does not read, whose piece is missing or that fails `cloth_fits`, before it reads the history, with one `LoadWarning::ClothDiscarded { cloth }` each, and sets the revision back to 0 only when it removed at least one cloth. A stored history step that touches a removed cloth then fails to apply, so the whole history is discarded (`HistoryDiscardReason::Inconsistent`) by the usual rule. Pins are not checked.
- **Modified flag.** `Editor::is_modified` compares the saved position with `History::position`, and `Editor::mark_saved_at` records a position read before a write made elsewhere (every recorded edit, a merged one too, takes a new number). When the undo limit drops the oldest step, the history keeps that step's number as its base (`base_seq`), so the flag keeps its meaning. Read `History::trim` and `History::drop_all` before changing either.
- **`ReadError` is boxed inside.** `ReadError::location` is a `Box<Location>`, to keep `Result` small. Field access reads through the box; building one needs `Box::new`.
- **List values.** `Value::List` holds items of a list parameter's item type only: `Bool`, `Int`, `Number`, `Choice`, `Point`, `Point3` or `Rotation` (`ParamSchema::new` refuses any other with `invalid_list_item`). A list never holds a reference, so a fragment's reference closure never looks inside lists. `ParamDef::check` checks each item under the parameter's own name and the length against `min_len` and `max_len` (`SchemaError::ListLength`). The file form is `{"list": [...]}`. The any-type accepts a list without checking its items; the target schema checks them.
- **Ratio links.** `ParamSchema::with_ratio_link(a, b)` marks two number parameters of one unit as a proportional pair (`SchemaError::InvalidDefinition`, reason `invalid_ratio_link`, for an unknown name, a non-number, mixed units or one name twice); `ratio_links` lists the pairs. The link changes no check, no `resolve` and no run: a command still gets each value as given. Only an interface reads it.
- **Applicability rules.** `ParamSchema::with_applies_to(param, reference, kinds)` says `param` applies only while the reference parameter `reference` refers to an object of one of `kinds` (`SchemaError::InvalidDefinition`, reason `invalid_applies_to`, for an unknown name, a `reference` that is not a reference parameter or `param` equal to `reference`); `applies_to(param)` reads it. Like a ratio link it changes no check and no run: the value stays stored. The property panel greys out the row of a parameter that does not apply; `sim.pin`'s `split` applies only to a pin on a `pattern.piece`.
- **Tooltips.** `ParamDef` and `ChoiceOption` carry `tip`, English, empty for none; no check, run or file form reads it.
- **3D values.** `Value::Point3` (millimetres) and `Value::Rotation` (radians about world X, then Y, then Z) are `DVec3` values with the file forms `{"point3_mm": [x, y, z]}` and `{"rotation_rad": [x, y, z]}`; a malformed form is a shape error naming `point3` or `rotation`. The format version stays 1.
- **Property groups.** `ParamSchema::with_groups` puts every parameter in exactly one `ParamGroup` (id, English label, names in display order); `SchemaError::InvalidGroups` carries a reason token. `grouped_as_options` makes one `OPTIONS_GROUP` group of all parameters (an empty schema stays ungrouped). One group id may repeat across kinds (`pattern.lock`). Groups and ratio links are independent.
- **Revision.** `Document::revision` counts applied insert, set and remove operations, undo, redo and rollback replays included, so a caller caches by it. A failed `Editor::edit`, `redo_all` or `undo_all` restores the revision it started from (`Document::restore_revision`). It is not part of `content()`, a load starts it at 0, and `Clone` keeps it. A new operation path that changes `objects` must go through `insert_object`, `remove_object` or `swap_value`, or bump it itself.
- **Values as JSON.** `Value::to_json` and `Value::from_json` (in `native/values.rs`) give the one-key form of the native format for callers outside the container. A blob is written as `{"blob": "<n> bytes"}` and `from_json` refuses it; a non-finite number or a non-Unicode path gives `null`.
- **Non-finite numbers.** `ParamDef::check` refuses a number, point, 3D point or rotation that is not finite, for the any-type too. `WriteError::NonFiniteNumber` covers a value that reaches the writer anyway.
- **Blob deduplication.** The writer stores one entry for blobs that share an allocation (`Blob::shares_allocation`), not for blobs with equal bytes. Clone a `Blob` to share it.
- **`Transaction::remove` leaves references.** Objects that refer to the removed object keep the id. The command that removes decides what to do with them.
- **Loading does not check reference targets.** Target checks (`EditError::RefTarget`) run in `Transaction::insert` and `Transaction::set` only.
- **Stored history objects are schema-checked, set operations are not.** The reader checks section objects against the catalog, and fills the objects of stored insert and remove operations the same way (`history_json::with_schema_defaults`, through `checked_values`), so a file saved before a parameter existed keeps its history; a fault there discards the history as unreadable. A stored `set` operation's values are not checked against the schema. The history must then apply to the loaded document.
- **Label arguments the file cannot hold.** A label argument that JSON cannot carry is left out of the saved label with a `tracing::warn!`. The save still succeeds.
- **Container limits.** `native::read` refuses a container past `MAX_ENTRIES`, `MAX_ENTRY_BYTES` or `MAX_TOTAL_BYTES`. Tests use the crate-private `read_with_limits` with small limits.
- **Every item needs a doc comment, and every public function, struct and enum needs a doctest.** A doctest that needs a schema builds a `Catalog` in hidden lines.

## Tests and fixtures

- Shared fixtures: the crate-private `fixtures` module (`geo_catalog`, the kinds `note` and `shape`, the short constructors `p` and `msg`).
- Each production file has its tests in `<stem>/tests.rs`; the view module's are `view/tests.rs`.
- The native format has four suites under `native/tests/`, with shared fixtures in `native/tests/mod.rs`:

| Suite | Covers |
|---|---|
| `round_trip` | a document and its history come back unchanged |
| `opaque` | the section of a mod that is not loaded survives a load and a save |
| `versions` | the format version, section versions and section migrations |
| `robustness` | damaged, hostile and oversized containers are refused with located errors, and a damaged history costs only the history |
