# Workspace Crates, Document Core and Registries Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the headless engine half of Milestone 1. Replace the placeholder crate with the eight workspace crates. Add a gate that keeps the interface toolkit out of the engine crates and holds the workspace crates to their approved dependency direction. Then build the document core, the translatable message type, the native file format, the registries, the mod interface and one built-in mod that registers the document commands.

**Architecture:**
- **Objects.** A document is a map from a stable `ObjectId` to an `Object`. An object is a kind id plus a map from parameter name to `Value`. Each kind declares a `ParamSchema`, and that schema is the one source of truth for validation, property panels, option bars and the file format. Generic records were picked over one Rust struct per kind because undo, the property panel and the file format can then treat every kind the same way, including kinds a mod adds.
- **Ids.** Ids come from a per-document counter. The counter is saved in the file and never rolls back, so an id is never reused across undo, redo, save or load. A random id was rejected because it needs a crate that is not approved.
- **Undo.** Undo records operations: insert, remove, and set one value. A closed `Transaction` API records them. Whole-document snapshots were rejected because the history must be saved in the file, and snapshots would grow with the later simulation mesh.
- **Values.** A value states its unit itself (`{"mm": 12.5}`). A file can then be read without the schema, and every physical value in it names its unit. The schema checks each value on load.
- **Sections.** Each mod owns one section, keyed by its namespace. A section whose namespace is not registered is kept as raw bytes and written back unchanged.
- **Catalog.** `seamwright-doc` holds the schema types and a concrete `Catalog`. `seamwright-cmd` builds that catalog from mod registrations, beside its command, tool, panel, keymap and format tables.
- **Callbacks.** Every callback is an `Arc<dyn Fn + Send + Sync>`, not a bare `fn`, so the later runtime mod loader can register closures.
- **Errors.** Each crate has its own error enums, one per area a caller handles differently.
- **Messages.** No text that reaches the user is composed as English prose inside the engine or a mod at run time.
  - Run-time text is a `Message`: a stable key in the producing mod's namespace plus named `Value` arguments. This covers undo labels, tool prompts, command and tool failures, a mod's registration failure, panel headings and panel text, and the failure text of a section migration or a format codec.
  - A mod registers each message key's English text once, through `Registrar::message`. Registering a command also registers its label as the message keyed by the command id, and that message is the undo label of every run of the command.
  - Registered items (commands, tools, panels, kinds, parameters, choice options, formats) keep their English `label` field. The interface derives each one's catalogue key from its id and falls back to that label.
  - So every visible text has one stable key and one registered English text, and the interface looks up translations by key and falls back to the registered English.
  - Error variants that carry structured data (`SchemaError::OutOfRange`, `EditError::RefTarget`, `ReadError` with its `Location`) are translatable as they are. Their `&'static str` fields hold stable snake_case tokens from closed lists, never prose. A `message: String` field holds only a third-party library's or the operating system's own error text, shown as detail.
  - `Display` and `tracing` output are for logs and stay English. A saved history stores each label's key and arguments, never rendered text.
  - Rendering English inside the engine was rejected because the interface could not translate it. Keying strings by their English wording was rejected because a wording change would break every translation.
- **Control key.** `Modifiers::command` is the main shortcut key of the platform (Ctrl on Windows and Linux, Cmd on macOS), and `Modifiers::control` is the physical Control key. On Windows and Linux these are one key, so `KeyChord::normalized` folds `control` into `command` there, and the keymap stores only normalized chords. Each physical chord therefore has one spelling on every platform. Refusing `control` chords on Windows and Linux was rejected because a keymap file must load on every platform.
- **Closing.** `seamwright.close` closes the active document. It refuses a modified document unless its `discard` parameter is true; the interface asks the user and runs it again. Document handles come from a counter that never moves back, so a closed handle is never reused.
- **Retired files.** A save writes `<name>.tmp` beside the target and renames it over the target. After a failed save, a temporary file that exists is moved to the recycle bin with the `trash` crate. Permanent deletion is banned, and without this the leftover would sit beside the user's file.

**Tech Stack:** Rust 2024 edition, Cargo workspace (resolver 3); `thiserror`, `glam` 0.34 (`DVec2`), `serde_json` 1, `zip` 9, `tracing`, `trash` (current major); Node `.mjs` gate script with vitest; GitHub Actions.

**Spec:** `docs/design/ARCHITECTURE.md` (sections 2, 4, 5, 6, 11, 12, 13, 14, 15) and `docs/PLAN.md` Milestone 1, lines 24 to 32 (the crate, gate, document core, registry, mod interface and native format items). Project rules: `.claude/CLAUDE.md`.

**Runs after:** `docs/plans/m1a-gates-and-licence.md`. This plan assumes that plan's results exist:
- `scripts/lib/checker-harness.mjs`;
- the SPDX header gate;
- the comment scan that reads every string literal, declared identifier and file base name;
- the comment-scan allowlist `.claude/comment-scan-allowlist.toml`, which holds owner-approved exemptions keyed by file path and exact text;
- the `lint:test-seams` gate.

**Two later plans** (the egui application shell, and the 2D pattern core) learn the engine API only from the Public interface summary and the Interfaces blocks below. Keep every name and signature exactly as written.

**Work log:** the dated `docs/HISTORY.md` section for Milestone 1 is written when the whole milestone ends, in a later plan. No task here writes to `docs/HISTORY.md`.

## Public interface summary

All lengths are millimetres (`f64`) and all angles are radians (`f64`). Every type listed derives `Debug`. Types listed as values also derive `Clone` and `PartialEq`.

Text shown to users (the rule every later plan follows):
- Run-time text is a `Message` (key plus named `Value` arguments). Its English text is the `MessageDef` registered under the same key (`Registry::message`). A message whose key is a command id has that command's label as its English text, and it is the undo label of every run of that command.
- A registered item's `label: String` is its English text. The interface derives the item's catalogue key from its id.
- Error variants are translated from the variant and its fields, so every variant of `NameError`, `SchemaError`, `CatalogError`, `EditError`, `ReadErrorKind`, `WriteError`, `KeyParseError`, `CommandError`, `ToolError` and `RegistryError` is translatable as it is. Their `&'static str` fields hold tokens from the closed lists below. A `message: String` field is a library's or the operating system's own text, shown verbatim as detail.
- `Display` implementations are for logs only.

### `seamwright-doc` (crate `seamwright_doc`; every item re-exported at the crate root except the `native` functions)

Names and ids:
- `Namespace`: validated `[a-z][a-z0-9_]{0,63}`.
  - `new(&str) -> Result<Namespace, NameError>`, `as_str(&self) -> &str`.
  - Implements `Display`, `Ord` and `Hash`.
- `QualifiedName`: the text `namespace.local`.
  - `parse(&str) -> Result<QualifiedName, NameError>`.
  - `new(&Namespace, &str) -> Result<QualifiedName, NameError>`.
  - `namespace(&self) -> &Namespace`, `local(&self) -> &str`.
  - Implements `Display`, `Ord` and `Hash`.
- `KindId`: `parse(&str) -> Result<KindId, NameError>`, `name(&self) -> &QualifiedName`, `namespace(&self) -> &Namespace`. Implements `Display`, `Ord` and `Hash`.
- `ParamName`: validated `[a-z][a-z0-9_]{0,63}`. `new(&str) -> Result<ParamName, NameError>`, `as_str(&self) -> &str`. Implements `Display`, `Ord` and `Hash`.
- `NameError`: `Empty`, `TooLong { len: usize, max: usize }`, `BadStart { found: char }`, `BadChar { index: usize, found: char }`, `NotQualified`.
- `ObjectId`: `Copy` and `Ord`. `from_raw(u64) -> Option<ObjectId>` (0 is not an id), `raw(self) -> u64`, `Display`.

Values and schemas:
- `Unit`: `Dimensionless`, `Millimetre`, `Radian`. `symbol(self) -> &'static str` returns `""`, `"mm"` or `"rad"`.
- `Blob`: shared immutable bytes that compare by content. `new(Vec<u8>) -> Blob`, `bytes(&self) -> &[u8]`, `len(&self) -> usize`, `is_empty(&self) -> bool`.
- `Value`:
  - Variants: `Bool(bool)`, `Int(i64)`, `Number { value: f64, unit: Unit }`, `Text(String)`, `Choice(String)`, `Point(glam::DVec2)` (mm), `Ref(Option<ObjectId>)`, `RefList(Vec<ObjectId>)`, `Path(std::path::PathBuf)`, `Blob(Blob)`.
  - Constructors: `mm(f64) -> Value`, `rad(f64) -> Value`, `number(f64) -> Value`.
  - `type_name(&self) -> &'static str` returns `"bool"`, `"int"`, `"number"`, `"text"`, `"choice"`, `"point"`, `"ref"`, `"ref_list"`, `"path"` or `"blob"`.
- `ChoiceOption { pub id: String, pub label: String }`.
- `ParamType`: `Bool`, `Int { min: i64, max: i64 }`, `Number { unit: Unit, min: f64, max: f64 }`, `Text { multiline: bool, max_chars: usize }`, `Choice { options: Vec<ChoiceOption> }`, `Point`, `Ref { kinds: Vec<KindId>, optional: bool }`, `RefList { kinds: Vec<KindId> }`, `FilePath { save: bool, extensions: Vec<String> }`, `Blob`, `Any`.
  - An empty `kinds` list means any kind.
  - `Any` accepts every value. The command that declares it checks the value against the target object's schema.
- `ParamDef { pub name: ParamName, pub label: String, pub ty: ParamType, pub default: Option<Value> }`.
  - `default: None` means the parameter is required.
  - `check(&self, &Value) -> Result<(), SchemaError>`, `unit(&self) -> Unit`.
- `ParamSchema`:
  - `new(Vec<ParamDef>) -> Result<ParamSchema, SchemaError>`, `empty() -> ParamSchema`.
  - `defs(&self) -> &[ParamDef]`, `get(&self, &ParamName) -> Option<&ParamDef>`.
  - `resolve(&self, &ParamValues) -> Result<ParamValues, SchemaError>`.
  - Implements `Default` (empty).
- `type ParamValues = std::collections::BTreeMap<ParamName, Value>`.
- `SchemaError`: `UnknownParam { name: ParamName }`, `MissingParam { name: ParamName }`, `DuplicateParam { name: ParamName }`, `TypeMismatch { name: ParamName, expected: &'static str, found: &'static str }`, `UnitMismatch { name: ParamName, expected: Unit, found: Unit }`, `NotFinite { name: ParamName }`, `OutOfRange { name: ParamName, value: f64, min: f64, max: f64 }`, `IntOutOfRange { name: ParamName, value: i64, min: i64, max: i64 }`, `TextTooLong { name: ParamName, max_chars: usize, found_chars: usize }`, `UnknownChoice { name: ParamName, found: String }`, `NullRef { name: ParamName }`, `InvalidDefinition { name: ParamName, reason: &'static str }`.
  - `TypeMismatch::expected` and `found` are `Value::type_name` tokens.
  - `InvalidDefinition::reason` is one of `inverted_range`, `non_finite_bound`, `empty_choice_list`, `invalid_choice_id`, `duplicate_choice_id`, `zero_text_limit`, `default_fails_check`.
- `KindSchema { pub id: KindId, pub label: String, pub params: ParamSchema }`.
- `type SectionMigration = Arc<dyn Fn(u32, serde_json::Value) -> Result<serde_json::Value, Message> + Send + Sync>`. The `u32` is the stored version. The function returns the section JSON at the current version, or a `Message` in the migrating mod's namespace saying why it cannot.
- `SectionSchema { pub namespace: Namespace, pub version: u32, pub migrate: Option<SectionMigration> }`. `new(Namespace, u32) -> SectionSchema`.
- `Catalog`:
  - `new() -> Catalog`, `add_section(&mut self, SectionSchema) -> Result<(), CatalogError>`, `add_kind(&mut self, KindSchema) -> Result<(), CatalogError>`.
  - `section(&self, &Namespace) -> Option<&SectionSchema>`, `kind(&self, &KindId) -> Option<&KindSchema>`.
  - `sections(&self) -> impl Iterator<Item = &SectionSchema>`, `kinds(&self) -> impl Iterator<Item = &KindSchema>`.
  - Implements `Default` and `Clone`.
- `CatalogError`: `DuplicateSection(Namespace)`, `DuplicateKind(KindId)`, `SectionMissing(KindId)`, `ZeroVersion(Namespace)`.

Messages:
- `Message`: a value. A stable key plus named arguments; the interface picks the words from the key.
  - `new(QualifiedName) -> Message` (no arguments), `parse(&str) -> Result<Message, NameError>`.
  - `with_arg(self, name: ParamName, value: Value) -> Message`. An argument of the same name is replaced.
  - `key(&self) -> &QualifiedName` (its namespace is the producing mod's), `args(&self) -> &ParamValues`.

Document, history and editor:
- `Object`: `id(&self) -> ObjectId`, `kind(&self) -> &KindId`, `values(&self) -> &ParamValues`, `value(&self, &ParamName) -> Option<&Value>`.
- `Document`: `Clone` and `Default`.
  - `new() -> Document`, `object(&self, ObjectId) -> Option<&Object>`.
  - `objects(&self) -> impl Iterator<Item = &Object>` (ascending id).
  - `objects_of_kind<'a>(&'a self, &'a KindId) -> impl Iterator<Item = &'a Object> + 'a`.
  - `len(&self) -> usize`, `is_empty(&self) -> bool`.
  - `opaque_sections(&self) -> impl Iterator<Item = &OpaqueSection>`, `content(&self) -> DocumentContent<'_>`.
- `DocumentContent<'a>`: compares objects and opaque sections, and not the id counter. Derives `PartialEq` and `Debug`.
- `OpaqueSection`: `namespace(&self) -> &Namespace`, `version(&self) -> u32`.
- `GestureId`: `Copy`, `Eq`, `Hash`. `fresh() -> GestureId` is unique within the process.
- `const DEFAULT_UNDO_LIMIT: usize = 256`.
- `History`: `Clone` and `Default`.
  - `new(NonZeroUsize) -> History`, `limit(&self) -> usize`.
  - `undo_len(&self) -> usize`, `redo_len(&self) -> usize`.
  - `undo_label(&self) -> Option<&Message>`, `redo_label(&self) -> Option<&Message>`.
- `Editor`: `Clone`.
  - `new(Arc<Catalog>) -> Editor`, `from_parts(Document, History, Arc<Catalog>) -> Editor`.
  - `document(&self) -> &Document`, `history(&self) -> &History`, `catalog(&self) -> &Arc<Catalog>`.
  - `edit<R, E>(&mut self, label: &Message, gesture: Option<GestureId>, f: impl FnOnce(&mut Transaction<'_>) -> Result<R, E>) -> Result<R, E>`.
  - `undo(&mut self) -> Result<bool, EditError>`, `redo(&mut self) -> Result<bool, EditError>`.
  - `can_undo(&self) -> bool`, `can_redo(&self) -> bool`.
  - `set_undo_limit(&mut self, NonZeroUsize)`.
  - `mark_saved(&mut self)`, `mark_unsaved(&mut self)`, `is_modified(&self) -> bool`.
- `Transaction<'a>`:
  - `document(&self) -> &Document`, `catalog(&self) -> &Catalog`.
  - `insert(&mut self, &KindId, ParamValues) -> Result<ObjectId, EditError>`.
  - `set(&mut self, ObjectId, &ParamName, Value) -> Result<(), EditError>`.
  - `remove(&mut self, ObjectId) -> Result<Object, EditError>`.
- `EditError`: `UnknownKind(KindId)`, `UnknownObject(ObjectId)`, `Schema { kind: KindId, error: SchemaError }`, `RefTarget { name: ParamName, target: ObjectId }`, `HistoryMismatch`, `IdsExhausted`.

File reading and writing (format-neutral, shared by every format):
- `Location { pub entry: Option<String>, pub pointer: Option<String>, pub line: Option<usize>, pub column: Option<usize> }`. Implements `Display`.
- `ReadError { pub location: Location, pub kind: ReadErrorKind }`. Implements `Display` as `<location>: <kind>`.
- `ReadErrorKind`: `NotAContainer { message: String }`, `TooManyEntries { limit: usize }`, `EntryTooLarge { limit: u64 }`, `TotalTooLarge { limit: u64 }`, `MissingEntry`, `UnlistedEntry`, `Json { message: String }`, `Shape { expected: &'static str }`, `WrongFormatTag { found: String }`, `UnsupportedFormatVersion { found: u64, supported: u32 }`, `NewerSectionVersion { found: u64, supported: u32 }`, `MissingMigration { found: u64, supported: u32 }`, `MigrationFailed { message: Message }`, `InvalidName(NameError)`, `UnknownKind(KindId)`, `KindOutsideSection { kind: KindId }`, `Schema(SchemaError)`, `DuplicateObject(ObjectId)`, `DuplicateSection(Namespace)`, `IdBeyondCounter(ObjectId)`, `EntryNameMismatch { expected: String }`, `BlobOutsideList`, `Malformed { message: Message }`.
  - `Shape::expected` is one of `object`, `array`, `string`, `bool`, `integer`, `unsigned`, `object_id`, `number`, `value`, `point`.
  - `NotAContainer::message` and `Json::message` are the zip and JSON libraries' own error text.
  - `Malformed::message` comes from a format reader, in its mod's namespace.
- `WriteError`: `UnknownSection(Namespace)`, `SectionConflict(Namespace)`, `NonUtf8Path { object: ObjectId, param: ParamName }`, `Container { message: String }` (the zip library's own text), `Unsupported { message: Message }` (from a format writer, in its mod's namespace).
- `Loaded { pub document: Document, pub history: History, pub warnings: Vec<LoadWarning> }`.
- `LoadWarning`: `OpaqueSection { namespace: Namespace }`, `HistoryDiscarded { reason: HistoryDiscardReason }`.
- `HistoryDiscardReason`: `ForeignKind { kind: KindId }` (an operation touches a kind outside the known namespaces), `SectionMigrated { namespace: Namespace }`, `Unreadable { error: ReadError }` (a JSON or shape error in the history entry), `Inconsistent` (the history does not apply to the loaded document).

The native container (module `seamwright_doc::native`):
- `FORMAT_TAG: &str = "seamwright"`, `FORMAT_VERSION: u32 = 1`, `FILE_EXTENSION: &str = "seamwright"`.
- `MAX_ENTRIES: usize = 65_536`, `MAX_ENTRY_BYTES: u64 = 1 << 30`, `MAX_TOTAL_BYTES: u64 = 1 << 32`.
- `write(&Document, Option<&History>, &Catalog) -> Result<Vec<u8>, WriteError>`.
- `read(&[u8], &Catalog) -> Result<Loaded, ReadError>`.

### `seamwright-cmd` (crate `seamwright_cmd`; every item re-exported at the crate root)

Ids and keys:
- `CommandId`, `ToolId`, `PanelId`, `FormatId`: each wraps a `QualifiedName`. Each has `parse(&str) -> Result<Self, NameError>`, `name(&self) -> &QualifiedName` and `namespace(&self) -> &Namespace`, and implements `Display`, `Ord` and `Hash`.
- `Key`: `A` to `Z`, `Num0` to `Num9`, `Function(u8)` (1 to 24), `Enter`, `Escape`, `Tab`, `Space`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `Minus`, `Equals`, `Plus`, `Comma`, `Period`, `Slash`, `Backslash`, `Semicolon`, `Quote`, `OpenBracket`, `CloseBracket`, `Backtick`. `Copy` and `Ord`.
- `Modifiers { pub command: bool, pub control: bool, pub alt: bool, pub shift: bool }`. `Copy`, `Ord`, `Default`.
  - `command` is the main shortcut key: Ctrl on Windows and Linux, Cmd on macOS.
  - `control` is the physical Control key. On macOS it is a separate key from `command`. On Windows and Linux it is the same key as `command`, so `KeyChord::normalized` folds it into `command` there.
- `KeyChord { pub key: Key, pub modifiers: Modifiers }`. `Copy`, `Ord`.
  - `new(Key, Modifiers) -> Result<KeyChord, KeyParseError>` and `parse(&str) -> Result<KeyChord, KeyParseError>`.
  - `Display` writes the canonical text: modifiers in the order `Mod`, `Ctrl`, `Alt`, `Shift`, each followed by `+`, then the key, such as `Mod+Shift+S` or `Ctrl+Tab`.
  - `normalized(self, Platform) -> KeyChord`: on Windows and Linux, `command` becomes `command || control` and `control` becomes false; on macOS the chord is returned unchanged.
  - `label(&self, Platform) -> String`: on Windows and Linux the label of the normalized chord (`Ctrl+Alt+Shift+` then the key); on macOS the symbols `⌃⌥⇧⌘` for control, alt, shift and command, then the key.
- `KeyParseError`: `Empty`, `MissingKey`, `UnknownModifier(String)` (the token as typed), `DuplicateModifier(String)` (the canonical modifier name), `UnknownKey(String)` (the token as typed).
- `Platform`: `Windows`, `MacOs`, `Linux`. `current() -> Platform`.

Commands:
- `type EnabledFn = Arc<dyn Fn(&Session) -> bool + Send + Sync>`.
- `type RunFn = Arc<dyn Fn(&mut CommandContext<'_>, &ParamValues) -> Result<(), CommandError> + Send + Sync>`.
- `CommandDef { pub id: CommandId, pub label: String, pub default_shortcut: Option<KeyChord>, pub params: ParamSchema, pub enabled: EnabledFn, pub run: RunFn }`.
  - `new(CommandId, &str, impl Fn(&mut CommandContext<'_>, &ParamValues) -> Result<(), CommandError> + Send + Sync + 'static) -> CommandDef`. It is always enabled, with no shortcut and no parameters.
  - Builders: `with_shortcut(self, KeyChord) -> Self`, `with_params(self, ParamSchema) -> Self`, `with_enabled(self, impl Fn(&Session) -> bool + Send + Sync + 'static) -> Self`.
- `CommandError`: `UnknownCommand(CommandId)`, `Disabled(CommandId)`, `Params(SchemaError)`, `NoActiveDocument`, `NoPath`, `NoFormat { path: PathBuf }`, `UnsavedChanges`, `Edit(EditError)`, `Read { path: PathBuf, error: ReadError }`, `Write { path: PathBuf, error: WriteError }`, `Io { path: PathBuf, message: String }` (the operating system's own error text), `Failed(Message)` (from a command, in its mod's namespace). Implements `From<EditError>`.
- `CommandContext<'a>`:
  - `session(&self) -> &Session`, `label(&self) -> &Message` (the undo label of this run: the message keyed by the command id).
  - `edit_active<R>(&mut self, f: impl FnOnce(&mut Transaction<'_>) -> Result<R, CommandError>) -> Result<R, CommandError>`.
  - `active_editor_mut(&mut self) -> Result<&mut Editor, CommandError>`.
  - `active_path(&self) -> Option<&Path>`, `set_active_path(&mut self, PathBuf) -> Result<(), CommandError>`.
  - `add_document(&mut self, Editor, Option<PathBuf>, Vec<LoadWarning>) -> DocumentHandle`.
  - `close_active(&mut self) -> Result<(), CommandError>`: removes the active document from the session whether or not it is modified (`NoActiveDocument` when there is none). It cancels a running tool. The new active document is the open document with the smallest handle above the closed one, else the one with the largest handle below it, else none.
- `CommandStatus { pub id: CommandId, pub label: String, pub shortcut: Option<KeyChord>, pub enabled: bool }`.

Tools:
- `Tool` trait (`Send`):
  - `prompt(&self) -> Prompt`.
  - `preview(&self, document: &Document, cursor_mm: DVec2) -> Preview`.
  - `input(&mut self, document: &Document, input: ToolInput) -> Result<ToolStep, ToolError>`.
- `Prompt { pub message: Message, pub accepts: Vec<PickKind> }`.
- `PickKind`: `Point`, `Object { kinds: Vec<KindId> }`, `Value { name: ParamName }`, `Confirm`.
- `ToolInput`: `Point(DVec2)`, `Object(ObjectId)`, `Value { name: ParamName, value: Value }`, `Confirm`.
- `ToolStep`: `Continue`, `Finish(ParamValues)`.
- `Preview { pub shapes: Vec<PreviewShape> }`, with `Default`.
- `PreviewShape`: `Point(DVec2)`, `Polyline { points: Vec<DVec2>, closed: bool }`.
- `type ToolFactory = Arc<dyn Fn(&ParamValues) -> Box<dyn Tool> + Send + Sync>`.
- `ToolDef { pub id: ToolId, pub label: String, pub default_shortcut: Option<KeyChord>, pub options: ParamSchema, pub command: CommandId, pub create: ToolFactory }`.
- `ToolProgress`: `Continue`, `Finished`.
- `ToolError`: `UnknownTool(ToolId)`, `NoActiveTool`, `NoActiveDocument`, `Options(SchemaError)`, `UnexpectedInput`, `Rejected(Message)` (from a tool, in its mod's namespace), `Command(CommandError)`.

Panels and formats:
- `DockSide`: `Left`, `Right`, `Bottom`.
- `type PanelBuildFn = Arc<dyn Fn(&Session) -> PanelContent + Send + Sync>`.
- `PanelDef { pub id: PanelId, pub label: String, pub default_dock: DockSide, pub build: PanelBuildFn }`.
- `PanelContent { pub items: Vec<PanelItem> }`.
- `PanelItem`: `Heading(Message)`, `Text(Message)`, `Properties { object: ObjectId }`, `CommandButton { command: CommandId }`.
- `type ReadFn = Arc<dyn Fn(&[u8], &Catalog) -> Result<Loaded, ReadError> + Send + Sync>`.
- `type WriteFn = Arc<dyn Fn(&Document, Option<&History>, &Catalog) -> Result<Vec<u8>, WriteError> + Send + Sync>`.
- `FormatDef { pub id: FormatId, pub label: String, pub extensions: Vec<String>, pub reader: Option<ReadFn>, pub writer: Option<WriteFn> }`.
- `FormatDirection`: `Read`, `Write`.

Keymap:
- `Action`: `Command(CommandId)`, `Tool(ToolId)`. Derives `Ord`.
- `KeymapConflict { pub chord: KeyChord, pub kept: Action, pub dropped: Action }`.
- `Keymap` (`Clone`): built for one `Platform`. Every chord it stores, returns or reports is normalized for that platform, and every chord given to it is normalized before use.
  - `new(Platform) -> Keymap` (empty), `platform(&self) -> Platform`. `Default` is `Keymap::new(Platform::current())`.
  - `from_registry(&Registry, Platform) -> (Keymap, Vec<KeymapConflict>)`.
  - `lookup(&self, &KeyChord) -> Option<&Action>`, `chords_for(&self, &Action) -> Vec<KeyChord>`.
  - `bind(&mut self, KeyChord, Action) -> Option<Action>`, `unbind(&mut self, &KeyChord) -> Option<Action>`.
  - `bindings(&self) -> impl Iterator<Item = (&KeyChord, &Action)>`.

Mods and the registry:
- `Mod` trait: `namespace(&self) -> &str` and `register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError>`.
- `Registrar<'a>`:
  - `namespace(&self) -> &Namespace`.
  - `section(&mut self, version: u32, migrate: Option<SectionMigration>) -> Result<(), RegistryError>`.
  - `kind(&mut self, KindSchema) -> Result<(), RegistryError>`.
  - `command(&mut self, CommandDef) -> Result<(), RegistryError>`.
  - `tool(&mut self, ToolDef) -> Result<(), RegistryError>`.
  - `panel(&mut self, PanelDef) -> Result<(), RegistryError>`.
  - `format(&mut self, FormatDef) -> Result<(), RegistryError>`.
  - `message(&mut self, MessageDef) -> Result<(), RegistryError>`.
- `MessageDef { pub key: QualifiedName, pub english: String }`: the English text of one message key. `new(QualifiedName, &str) -> MessageDef`. `english` may hold `{name}` placeholders, one per argument name; the engine stores the text and does not parse it.
- `RegistryBuilder` (`Default`): `new() -> Self`, `add(&mut self, &dyn Mod) -> Result<(), RegistryError>`, `build(self) -> Result<Registry, RegistryError>`.
- `Registry`:
  - `from_mods<'a>(impl IntoIterator<Item = &'a dyn Mod>) -> Result<Registry, RegistryError>`.
  - `catalog(&self) -> &Arc<Catalog>`, `namespaces(&self) -> impl Iterator<Item = &Namespace>`.
  - `command(&self, &CommandId) -> Option<&CommandDef>`, `commands(&self) -> impl Iterator<Item = &CommandDef>`.
  - `tool(&self, &ToolId) -> Option<&ToolDef>`, `tools(&self) -> impl Iterator<Item = &ToolDef>`.
  - `panel(&self, &PanelId) -> Option<&PanelDef>`, `panels(&self) -> impl Iterator<Item = &PanelDef>`.
  - `format(&self, &FormatId) -> Option<&FormatDef>`, `formats(&self) -> impl Iterator<Item = &FormatDef>`.
  - `format_for_path(&self, &Path, FormatDirection) -> Option<&FormatDef>`.
  - `message(&self, &QualifiedName) -> Option<&MessageDef>`, `messages(&self) -> impl Iterator<Item = &MessageDef>`. Every command id is a message key whose English text is the command's label.
  - Every iterator follows registration order.
- `RegistryError`: `InvalidNamespace { namespace: String, error: NameError }`, `DuplicateMod(Namespace)`, `OutsideNamespace { namespace: Namespace, id: String }`, `Duplicate { what: &'static str, id: String }`, `Catalog(CatalogError)`, `ToolCommandMissing { tool: ToolId, command: CommandId }`, `InvalidFormat { format: FormatId, reason: &'static str }`, `Mod { namespace: Namespace, message: Message }` (from a mod's `register`, in its namespace).
  - `Duplicate::what` is one of `command`, `tool`, `panel`, `format`, `message`.
  - `InvalidFormat::reason` is one of `no_extensions`, `invalid_extension`, `no_codec`.

Session:
- `DocumentHandle`: `Copy` and `Ord`. Handles come from a per-session counter that never moves back, so a closed document's handle is never reused; `document` returns `None` and `set_active` returns false for it.
- `OpenDocument`: `editor(&self) -> &Editor`, `path(&self) -> Option<&Path>`, `load_warnings(&self) -> &[LoadWarning]`.
- `Session::new(Arc<Registry>) -> Session` and `registry(&self) -> &Arc<Registry>`.
- Documents:
  - `new_editor(&self) -> Editor`.
  - `add_document(&mut self, Editor, Option<PathBuf>, Vec<LoadWarning>) -> DocumentHandle` (the new document becomes active).
  - `documents(&self) -> impl Iterator<Item = (DocumentHandle, &OpenDocument)>`, `document(&self, DocumentHandle) -> Option<&OpenDocument>`.
  - `active(&self) -> Option<DocumentHandle>`, `set_active(&mut self, DocumentHandle) -> bool`, `active_document(&self) -> Option<&OpenDocument>`.
- Commands:
  - `run(&mut self, &CommandId, &ParamValues, Option<GestureId>) -> Result<(), CommandError>`.
  - `is_enabled(&self, &CommandId) -> bool`, `command_statuses(&self) -> Vec<CommandStatus>`.
- Keymap: `keymap(&self) -> &Keymap`, `keymap_mut(&mut self) -> &mut Keymap`, `keymap_conflicts(&self) -> &[KeymapConflict]`. `Session::new` builds the keymap for `Platform::current()`.
- Panels: `panel_content(&self, &PanelId) -> Option<PanelContent>`.
- Tools:
  - `start_tool(&mut self, &ToolId, &ParamValues) -> Result<(), ToolError>`, `active_tool(&self) -> Option<&ToolId>`.
  - `tool_prompt(&self) -> Option<Prompt>`, `tool_preview(&self, cursor_mm: DVec2) -> Option<Preview>`.
  - `tool_input(&mut self, ToolInput) -> Result<ToolProgress, ToolError>`, `cancel_tool(&mut self) -> bool`.

Built-in mods (module `seamwright_cmd::builtin`):
- `DocumentMod`: a `Mod` with namespace `seamwright`.
- Command ids, in registration order: `CMD_NEW = "seamwright.new"`, `CMD_OPEN = "seamwright.open"`, `CMD_SAVE = "seamwright.save"`, `CMD_SAVE_AS = "seamwright.save_as"`, `CMD_CLOSE = "seamwright.close"`, `CMD_UNDO = "seamwright.undo"`, `CMD_REDO = "seamwright.redo"`.
- `seamwright.close` takes `discard: Bool` (default false). It returns `CommandError::UnsavedChanges` for a modified document when `discard` is false; the interface asks the user, then saves first or runs it again with `discard` true.
- Format id: `FORMAT_NATIVE = "seamwright.native"`.
- `builtin_mods() -> Vec<Box<dyn Mod>>` and `builtin_registry() -> Result<Registry, RegistryError>`.

### Crates with no public items in this plan

`seamwright-geom`, `seamwright-io`, `seamwright-sim`, `seamwright-render` and `seamwright-ui` (libraries), and `seamwright` (the executable, which exits successfully). Their manifests fix the dependency direction.

## Global Constraints

Every task brief carries this section and the Public interface summary block for the crate it touches. An implementer starts without the project instruction file.

- **Dependencies.** Use only the approved crates, each added at the task that first needs it, and declare its version once under `[workspace.dependencies]` in the root `Cargo.toml`:
  - `thiserror` at its current major (2);
  - `tracing` at its current minor (0.1);
  - `serde_json` 1;
  - `zip` 9;
  - `glam` 0.34 (use the 64-bit types, such as `DVec2`);
  - `trash` at its current major, read from `cargo info trash`, only in `seamwright-cmd` and only for files the program itself retires.
  - `serde` is approved but not needed here: this plan reads and builds `serde_json::Value` trees directly.
  - No egui, eframe, wgpu or windowing crate goes in any crate this plan fills. Any other crate needs the project owner's consent: stop and report.
- **Dependency direction.** These are the edges between workspace crates (Approved). Never add an edge from a crate to one listed after it. The `lint:crate-deps` gate fails any edge between workspace crates that this list does not allow, of any dependency kind.
  - `seamwright-geom`: none.
  - `seamwright-doc`: geom.
  - `seamwright-cmd`: geom, doc.
  - `seamwright-io`: geom, doc, cmd.
  - `seamwright-sim`: geom, doc, cmd.
  - `seamwright-render`: geom, doc.
  - `seamwright-ui`: all of the above.
  - `seamwright`: ui.
- **Licence header.** Line 1 of every authored `.rs` and `.mjs` file is `// SPDX-License-Identifier: GPL-3.0-only`. The licence-header gate enforces it, and a shebang line is not allowed.
- **Test layout.** Test bodies live in sibling files. A production file declares `#[cfg(test)] mod tests;` and the body goes in `<stem>/tests.rs`, or in `tests.rs` beside a `mod.rs`. A large suite splits into `<stem>/tests/<subject>.rs`, with shared fixtures in `<stem>/tests/mod.rs`. No inline test module bodies.
- **Test fixtures.** Shared test fixtures for a crate live in a private `#[cfg(test)] mod fixtures;` declared in `lib.rs`. Never name a public item `test_*`, `*_for_test`, `*_for_tests` or `*_for_testing`: the test-seam gate fails it.
- **Test scratch folders.** A test that writes files gets its folder from the crate-private fixture `scratch_dir() -> PathBuf` in the crate's `fixtures` module. It returns a fresh folder `Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("temp").join(format!("<crate name>-{}-{}", std::process::id(), n))`, with `n` from a static `AtomicU64`, created with `create_dir_all`. Crate manifests sit two folders below the workspace root, so this is the workspace `temp/` folder, which git ignores. No test uses `std::env::temp_dir()`.
- **Docs.** Every item, public or private, has a doc comment, test functions and test helpers included. A module's documentation is its inner `//!` block. A `mod` declaration carries no outer doc comment. Every public item rustdoc reports (functions, methods, structs, enums, traits) carries an `# Examples` block that compiles and runs as a doctest. A doctest that needs a schema builds a `Catalog` in hidden `# ` lines.
- **No suppressions and no dead code.** No lint suppressions of any kind: no `#[allow]` or `#[expect]` in any form, no lowered lint levels, no throwaway bindings. No dead code. A type with a no-argument `new` also implements `Default`, because clippy denies its absence.
- **Comments, string literals, identifiers and file names** carry none of these:
  - dates;
  - work-item names or numbers (milestone, task, phase, ticket, review round);
  - references to repository documents;
  - history narration;
  - proprietary software names;
  - the word "spec" in prose.
- **Banned token shapes.** The comment scan reads every string literal, so some token shapes fail the gate anywhere in code or comments: a capital A, C, F, H, R or V followed by a single digit, and a capital D, I, T or W followed by digits.
  - Never split, assemble, escape or reword text to hide it from the scan.
  - Building a key's name from its number with `format!` is ordinary code.
  - Where an honest literal trips the scan (for example the function-key text `F1` in a key test), add a proposed entry to `.claude/comment-scan-allowlist.toml` for that file path and exact literal text, with a one-line reason saying why the text is not a work-item reference. Use the entry layout the file already uses. List each entry in the task report under "Entries awaiting owner approval", and continue. If the file does not exist, stop and report.
- **Comment content.** A comment states what the code does or why, in the present tense. Cite type and function names, never file names or line numbers. Every physical value states its unit in its doc comment.
- **Units.** Lengths are millimetres in `f64`, and angles are radians in `f64`.
- **Errors and diagnostics.** Library crates return typed errors and never panic on bad input: no `unwrap`, `expect`, indexing or `panic!` on data that came from a file, a caller or a mod. Diagnostics go through `tracing`. No print macros, and no `dbg!`.
- **Portability.** Build paths with `std::path` (`dir.join(name)`), and never with a separator in a string. Code and scripts run on Windows, macOS and Linux. Scripts call `cargo` through `spawnSync` with `shell: process.platform === "win32"`.
- **Deletion.** Never delete permanently: no `std::fs::remove_*` in product code or tests, and `trash <path>` for agent file removal. Product code retires a file only by moving it to the recycle bin with the `trash` crate.
- **Temporary files.** An agent's own scratch files go in `temp/<task name>/` at the workspace root. Each task ends by moving `temp/` to the recycle bin with `trash` and confirming it is gone, because tests and agents leave files there.
- **User-visible text.** No text that reaches the user is composed as English prose at run time. Undo labels, tool prompts, command and tool failures, mod failures and panel text are `Message` values whose key is in the producing mod's namespace and whose English text is registered once with `Registrar::message` (the test-only mods do the same). Error `&'static str` fields hold the tokens listed in the Public interface summary.
- **Every command** has a test that runs it, undoes it, and compares the document with the original.
- **Gates.** Each task ends with `pnpm gate:commit` passing and exactly one commit. A Rust task also runs these push-tier commands before committing, each passing:
  - `cargo clippy --all-targets -- -D warnings`;
  - `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items`;
  - `cargo test --all`;
  - `pnpm docs:api:rust`;
  - `pnpm docs:check-rust-examples`.
- **Commits.** A commit message is one imperative sentence, carries no session links, and ends with the line `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Each commit step writes it as `git commit -m "<sentence>" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`. Nothing is pushed.
- **File size.** No code file passes 5,000 lines.
- **Tracking documents.** `docs/PLAN.md` body lines are headings and list items only. They fail the gate on words such as done, complete, was, were, because, chosen, decision, instead of and why. A backticked token with a slash in `docs/PLAN.md` or `docs/TODO.md` must be an existing path.
- **Shell commands.** Do not use `grep`, `sed` or heredocs (a hook blocks them). Use the Grep and Read tools.

## Review Focus

These five inputs are the most likely to bite a pattern maker. The spec implies them, but no spec item tests them. Each has a test in the named task.

1. **A number that is not finite.** NaN or infinity can come from a typed formula, a tool or a mod, and reach a parameter. It must be refused, and nothing recorded. JSON cannot hold it, so a saved file would not load again. Test: `set_and_insert_reject_non_finite_numbers` (Task 4).
2. **A long continuous drag.** Ten thousand value updates in one gesture must stay one undo step holding one operation per parameter, so memory does not grow with drag length. Test: `long_gesture_keeps_one_op_per_parameter` (Task 4).
3. **A history entry that disagrees with its document.** This can be a hand-edited or hostile file, or a file written by a buggy mod. Loading must keep the document, discard the history with a warning, and never corrupt the document on undo. Tests: `undo_refuses_an_entry_that_does_not_match_the_document` (Task 4) and `inconsistent_history_is_discarded_on_load` (Task 6).
4. **A decompression bomb or an oversized entry.** This can be a small file that inflates to gigabytes, or a header that lies about its size. It must be refused with a located error before the memory is allocated. Test: `oversized_entries_are_refused_before_reading` (Task 6).
5. **A save that fails part-way.** Examples are a full disk, a read-only folder, or a target that is a folder. The previous file must stay intact, no temporary file may be left beside the target after a success or a failure, and the document must stay marked as modified. Tests: `failed_save_keeps_the_previous_state`, `save_leaves_no_temporary_file` and `failed_save_leaves_no_temporary_file` (Task 11).

## Plan notes

- Tasks run in order. Each one builds alone and leaves every gate green.
- No task here is too large to split. The largest are Task 5, Task 8 and Task 11. Each reads only its own crate's earlier output (under 150,000 characters) plus this brief.
- The two crates that gain content get codebase skills in Task 12, after their code exists. A skill written before the code would describe a design, not the code.
- `scripts/check-binary-size.mjs` needs no change: the executable target stays named `seamwright`, so `target/release/seamwright(.exe)` is still the measured file. Task 1 verifies this.
- Some synthetic test paths in `scripts/*.test.mjs` contain `src/server/...` (for example in the file-size, comment, debug-code, privacy and test-seam tests). They exercise path handling, not the crate, and stay as they are.
- **Licence fields and the gate plan.** `docs/plans/m1a-gates-and-licence.md` may put licence fields in `Cargo.toml` or `package.json` before Task 1 runs. Task 1 keeps exactly one `license = "GPL-3.0-only"` value in the workspace manifest whether or not that plan added one, and leaves `package.json` to it, so this plan does not depend on that plan's final wording.
- **Owner approval.** Task 7 adds proposed comment-scan allowlist entries for the function-key texts its tests use. The dispatcher passes the "Entries awaiting owner approval" list from each report to the owner.

---

## File Structure

```
Cargo.toml                                  workspace members, shared package fields, shared dependency versions
src/seamwright-geom/{Cargo.toml,src/lib.rs}    skeleton: crate docs only
src/seamwright-doc/
  Cargo.toml
  src/lib.rs                                module declarations, re-exports, `#[cfg(test)] mod fixtures;`
  src/fixtures.rs                           test-only catalog with the `geo` section (kinds geo.note, geo.shape), msg
  src/name.rs, src/name/tests.rs            Namespace, QualifiedName, KindId, ParamName, NameError
  src/message.rs, src/message/tests.rs      Message
  src/object.rs, src/object/tests.rs        ObjectId, Object
  src/value.rs, src/value/tests.rs          Unit, Blob, Value
  src/schema.rs, src/schema/tests.rs        ParamType, ChoiceOption, ParamDef, ParamSchema, ParamValues, SchemaError, KindSchema, SectionSchema, SectionMigration
  src/catalog.rs, src/catalog/tests.rs      Catalog, CatalogError
  src/document.rs                           Document, DocumentContent, OpaqueSection
  src/history.rs                            GestureId, History, DEFAULT_UNDO_LIMIT, the crate-private Op and HistoryEntry
  src/editor.rs, src/editor/tests.rs        Editor, Transaction, EditError
  src/file.rs, src/file/tests.rs            Location, ReadError, ReadErrorKind, WriteError, Loaded, LoadWarning, HistoryDiscardReason
  src/native/mod.rs                         read, write, constants, ReadLimits (crate-private)
  src/native/container.rs                   zip entries in and out, with size limits
  src/native/manifest.rs                    manifest JSON
  src/native/values.rs                      Value to and from JSON, with a JSON pointer for errors
  src/native/sections.rs                    section JSON, objects, opaque sections
  src/native/history_json.rs                history JSON
  src/native/tests/mod.rs                   shared fixtures for the native suites
  src/native/tests/{round_trip,opaque,versions,robustness}.rs
src/seamwright-cmd/
  Cargo.toml
  src/lib.rs                                module declarations, re-exports, `#[cfg(test)] mod fixtures;`
  src/fixtures.rs                           test-only mods (GeoMod, ClashMod), msg, scratch_dir
  src/ids.rs, src/ids/tests.rs              CommandId, ToolId, PanelId, FormatId
  src/keys.rs, src/keys/tests.rs            Key, Modifiers, KeyChord, KeyParseError, Platform
  src/command.rs                            CommandDef, EnabledFn, RunFn, CommandError, CommandStatus
  src/registry.rs, src/registry/tests.rs    Mod, Registrar, MessageDef, RegistryBuilder, Registry, RegistryError
  src/session.rs, src/session/tests.rs      Session, DocumentHandle, OpenDocument, CommandContext
  src/tool.rs, src/tool/tests.rs            Tool, ToolDef, ToolFactory, Prompt, PickKind, ToolInput, ToolStep, ToolProgress, Preview, PreviewShape, ToolError
  src/panel.rs                              PanelDef, PanelBuildFn, DockSide, PanelContent, PanelItem
  src/format.rs                             FormatDef, ReadFn, WriteFn, FormatDirection
  src/keymap.rs, src/keymap/tests.rs        Action, Keymap, KeymapConflict
  src/builtin/mod.rs                        builtin_mods, builtin_registry
  src/builtin/document.rs                   DocumentMod, the seven commands, its messages, the native format registration, the save with recycled temporary file
  src/builtin/document/tests.rs
src/seamwright-io/{Cargo.toml,src/lib.rs}      skeleton
src/seamwright-sim/{Cargo.toml,src/lib.rs}     skeleton
src/seamwright-render/{Cargo.toml,src/lib.rs}  skeleton
src/seamwright-ui/{Cargo.toml,src/lib.rs}      skeleton
src/seamwright/{Cargo.toml,src/main.rs}        executable `seamwright`
scripts/check-crate-deps.mjs, scripts/check-crate-deps.test.mjs   crate dependency gate: interface toolkit and workspace direction
.claude/skills/seamwright-codebase-doc/SKILL.md, .claude/skills/seamwright-codebase-cmd/SKILL.md
```

Modified: `scripts/cargo-doc-strict.mjs`, `scripts/cargo-doc-strict.test.mjs`, `scripts/gates.toml`, `package.json`, `.github/workflows/ci.yml`, `.claude/CLAUDE.md` (one gate table row), `.claude/comment-scan-allowlist.toml` (proposed entries), `.claude/skills/seamwright-codebase-core/SKILL.md`, `.claude/skills/seamwright-codebase-core/skill-map.json`, `docs/PLAN.md`, `docs/TODO.md`, `Cargo.lock`. Removed (with `trash`): `src/server/`.

---

### Task 1: Replace the placeholder crate with the eight workspace crates

What exists: `src/server/` (package `seamwright-server`, a library plus a binary named `seamwright`). The root `Cargo.toml` lists only that crate, and `scripts/cargo-doc-strict.mjs` documents only its manifest. The other gate commands (`cargo test --all`, both clippy commands, `cargo build --release`, `pnpm lint:binary-size`) name no crate and keep working.

**Files:**
- Remove: `src/server/` (with `trash src/server`, then `git add -A src/server`)
- Modify: `Cargo.toml`, `Cargo.lock` (regenerated by cargo), `scripts/cargo-doc-strict.mjs`, `scripts/cargo-doc-strict.test.mjs`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map table)
- Create: `src/seamwright-geom/Cargo.toml` and `src/seamwright-geom/src/lib.rs`. Do the same for `seamwright-doc`, `seamwright-cmd`, `seamwright-io`, `seamwright-sim`, `seamwright-render` and `seamwright-ui`. Then `src/seamwright/Cargo.toml` and `src/seamwright/src/main.rs`.

**Interfaces:**
- Consumes: nothing.
- Produces:
  - Seven library crates named `seamwright-geom`, `seamwright-doc`, `seamwright-cmd`, `seamwright-io`, `seamwright-sim`, `seamwright-render` and `seamwright-ui` (lib names `seamwright_geom` and so on).
  - A binary crate `seamwright` with a single `[[bin]]` target named `seamwright` at `src/main.rs`.
  - `cargoDocInvocation(mode, repo)` in `scripts/cargo-doc-strict.mjs` now returns an argument list that documents the whole workspace.

- [ ] **Step 1: Write the failing test.** In `scripts/cargo-doc-strict.test.mjs`, set `const MANIFEST = resolve(REPO, "Cargo.toml");` and change the warnings-mode expectation to:

```js
expect(args).toEqual(["doc", "--manifest-path", MANIFEST, "--workspace", "--document-private-items", "--no-deps"]);
```

Add to the examples-mode test: `expect(args).toContain("--workspace");`.
- [ ] **Step 2: Run** `pnpm exec vitest run scripts/cargo-doc-strict.test.mjs`. Expected: FAIL. The manifest path still points at the old crate, and `--workspace` is absent.
- [ ] **Step 3: Change `cargoDocInvocation`.** The manifest path becomes `resolve(repo, "Cargo.toml")`, and `--workspace` goes after the manifest path. Leave the rest of the file as it is.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Replace the crates.**
  - Run `trash src/server`, then confirm with `git status` that the folder is gone.
  - Root `Cargo.toml`: keep `[workspace]` with `resolver = "3"`. Set `members` to the eight paths `src/seamwright-geom`, `src/seamwright-doc`, `src/seamwright-cmd`, `src/seamwright-io`, `src/seamwright-sim`, `src/seamwright-render`, `src/seamwright-ui` and `src/seamwright`, in that order.
  - Root `Cargo.toml` `[workspace.package]` holds `version = "0.0.0"`, `edition = "2024"`, `license = "GPL-3.0-only"` and `publish = false`. The licence value matches the SPDX header every source file carries. The gate plan may already have added a `[workspace.package]` table or a `license` key: keep exactly one table and one `license` key with this value. If an existing `license` value differs, stop and report.
  - Each crate manifest sets `name`, `version.workspace = true`, `edition.workspace = true`, `license.workspace = true`, `publish.workspace = true` and a one-line `description`. Its `[dependencies]` are path dependencies exactly matching the dependency-direction list in Global Constraints (for example `seamwright-geom = { path = "../seamwright-geom" }`).
  - If a licence-field check from the gate plan runs in `pnpm gate:commit` and rejects `license.workspace = true`, write `license = "GPL-3.0-only"` in each crate manifest instead, and report it.
  - Leave any `license` field the gate plan put in `package.json` unchanged.
- [ ] **Step 6: Write the skeleton sources.**
  - Each library `src/lib.rs` is the SPDX line followed by a `//!` block and nothing else. The block states, in two to four sentences, what the crate will hold (taken from the crate table: for example "2D and 3D geometry: points, lines, arcs, Bezier and spline curves, offsetting, intersection, flattening to polylines, triangulation") and which workspace crates it may depend on.
  - `seamwright-ui`'s block also states that it is the only library allowed to depend on the interface toolkit.
  - `src/seamwright/src/main.rs` is the SPDX line, a `//!` block naming the executable, and `fn main() -> std::process::ExitCode` documented as the process entry point that exits with success. The body returns `ExitCode::SUCCESS`.
  - No crate gets a `#[test]`. A test with nothing to assert would be a fake test. These crates are checked by the build, both clippy runs, the documentation gates and the crate dependency gate of Task 2.
- [ ] **Step 7: Verify the workspace.**
  - Run `cargo metadata --no-deps --format-version 1` and read `workspace_members`. Expected: exactly the eight package names.
  - Then run `cargo build --workspace`, the five push-tier Rust commands from Global Constraints, `cargo build --release` and `pnpm lint:binary-size`. Expected: every command exits 0, and the binary-size line reports `target/release/seamwright` (with `.exe` on Windows).
- [ ] **Step 8: Update the crate map.** In `.claude/skills/seamwright-codebase-core/SKILL.md`, replace the single `src/server/` row of the table under `## Crate map` with eight rows, one per crate.
  - Columns: `Directory` (for example `` `src/seamwright-geom/` ``), `Crate`, `State` and `Owning skill`.
  - `State` is `skeleton` for all eight, and `Owning skill` is `this skill`.
  - Leave `skill-map.json` unchanged: its `src/` entry already routes every crate to the core skill.
- [ ] **Step 9: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 10: Commit.** `git add -A Cargo.toml Cargo.lock src scripts/cargo-doc-strict.mjs scripts/cargo-doc-strict.test.mjs .claude/skills/seamwright-codebase-core/SKILL.md` then `git commit -m "Replace the placeholder crate with the eight workspace crates" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 11: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 2: Gate on crate dependencies: the interface toolkit and the workspace direction

Existing pattern reused:
- the checker harness `scripts/lib/checker-harness.mjs` (`rulesetId`, `selfTestFailures`, `runSelfTest`, `requireScanned`, `resultLine`, `Specimen`);
- `isDirectEntry` from `scripts/lib/is-main.mjs`;
- the injected-`io` `runGate` shape of `scripts/check-module-docs.mjs`;
- the `cargo` spawn of `scripts/cargo-doc-strict.mjs`.

One script enforces both dependency rules of the crate table, because both read the same resolved graph from `cargo metadata`:
- **Toolkit rule.** Only `seamwright-ui` and `seamwright` reach egui, eframe or a windowing crate. Walking the resolved graph also catches a toolkit crate that arrives through a third-party crate.
- **Direction rule.** A workspace crate depends directly only on the workspace crates its row of the direction table allows. The table governs direct edges: reaching a crate through an allowed crate is expected (the executable reaches the engine through `seamwright-ui`). A workspace member missing from the table fails, so a new crate cannot skip the rule.

**Files:**
- Create: `scripts/check-crate-deps.mjs`, `scripts/check-crate-deps.test.mjs`
- Modify: `package.json`, `scripts/gates.toml`, `.github/workflows/ci.yml`, `.claude/CLAUDE.md` (gate table)

**Interfaces:**
- Consumes: the harness exports listed above.
- Produces, in `scripts/check-crate-deps.mjs`:
  - `export const INTERFACE_CRATES = ["seamwright-ui", "seamwright"]`.
  - `export const TOOLKIT_CRATES = ["eframe", "winit", "glutin", "glutin-winit", "glfw", "sdl2", "sdl3", "tao", "baseview"]`.
  - `export const ALLOWED_WORKSPACE_DEPS`, a frozen object mapping each workspace crate to the workspace crates it may depend on:
    - `"seamwright-geom": []`;
    - `"seamwright-doc": ["seamwright-geom"]`;
    - `"seamwright-cmd": ["seamwright-geom", "seamwright-doc"]`;
    - `"seamwright-io"` and `"seamwright-sim"`: `["seamwright-geom", "seamwright-doc", "seamwright-cmd"]`;
    - `"seamwright-render": ["seamwright-geom", "seamwright-doc"]`;
    - `"seamwright-ui": ["seamwright-geom", "seamwright-doc", "seamwright-cmd", "seamwright-io", "seamwright-sim", "seamwright-render"]`;
    - `"seamwright": ["seamwright-ui"]`.
  - `export function isInterfaceToolkit(name: string): boolean`. True for a name in `TOOLKIT_CRATES`, for `egui`, and for any name starting `egui_` or `egui-`.
  - `export function findToolkitViolations(metadata: object): Array<{member: string, chain: string[]}>`. This walks the graph from every workspace member not in `INTERFACE_CRATES`, along every edge in `resolve.nodes[].deps[].pkg` of any dependency kind (normal, build and dev). It reports one entry per pair of member and toolkit crate reached. `chain` is the package names of a shortest path, starting at the member and ending at the toolkit crate. Entries are sorted by member, then by the last chain element.
  - `export function findDirectionViolations(metadata: object): Array<{from: string, to: string}>`. For every workspace member listed in `ALLOWED_WORKSPACE_DEPS`, every direct edge of any dependency kind to another workspace member not in its list is one entry. Edges to packages that are not workspace members are ignored. Entries are sorted by `from`, then `to`.
  - `export function findUnlistedMembers(metadata: object): string[]`. The sorted names of workspace members that have no key in `ALLOWED_WORKSPACE_DEPS`.
  - `export function runGate(io: {loadMetadata: () => {ok: true, metadata: object} | {ok: false, message: string}, log: (m: string) => void, error: (m: string) => void}): number`. It returns:
    - 0 when the graph is clean;
    - 1 when any finder reports an entry. Entry and reason lines go to `io.error`. Each toolkit entry prints as `INTERFACE TOOLKIT IN ENGINE CRATE: <chain joined by " -> ">`, each direction entry as `WORKSPACE DEPENDENCY AGAINST DIRECTION: <from> -> <to>`, and each unlisted member as `UNLISTED WORKSPACE CRATE: <name>`. After the entries of each kind comes one line of reason: only `seamwright-ui` and `seamwright` may depend on egui, eframe or a windowing crate because the engine runs headless; workspace dependencies point one way, as the direction table in this gate allows; a new workspace crate needs its approved row in `ALLOWED_WORKSPACE_DEPS`.
    - 2 when `loadMetadata` fails or the metadata has zero workspace members. The message names `cargo metadata`.
  - `export const SELF_TEST_SPECIMENS`, `export const selfTestJudge = (metadata) => findToolkitViolations(metadata).length + findDirectionViolations(metadata).length + findUnlistedMembers(metadata).length > 0`, `export function rulesetOf(): string`.
  - The direct-entry `main` runs `runSelfTest`, then spawns `cargo metadata --format-version 1 --locked`, then calls `runGate`. It prints `resultLine("lint:crate-deps", {ruleset, scanned: <workspace member count>, detail: "<n> violation(s)"})`, where `<n>` counts the entries of all three finders.

- [ ] **Step 1: Write the failing tests** in `scripts/check-crate-deps.test.mjs`:

```js
import { test, expect } from "vitest";
import { isInterfaceToolkit, findToolkitViolations, findDirectionViolations, findUnlistedMembers, runGate, SELF_TEST_SPECIMENS, selfTestJudge, rulesetOf } from "./check-crate-deps.mjs";
import { selfTestFailures } from "./lib/checker-harness.mjs";

// Builds cargo-metadata-shaped JSON: package names, which of them are members, and edges by name.
const meta = (names, members, edges, kind = null) => ({
  packages: names.map((n) => ({ id: `${n} 0.1.0`, name: n })),
  workspace_members: members.map((n) => `${n} 0.1.0`),
  resolve: { nodes: names.map((n) => ({ id: `${n} 0.1.0`, deps: (edges[n] ?? []).map((d) => ({ pkg: `${d} 0.1.0`, dep_kinds: [{ kind }] })) })) },
});
const MEMBERS = ["seamwright-doc", "seamwright-render", "seamwright-ui", "seamwright"];
const ALL = ["seamwright-geom", "seamwright-doc", "seamwright-cmd", "seamwright-io", "seamwright-sim", "seamwright-render", "seamwright-ui", "seamwright"];

test("toolkit names are recognised and the GPU crates are not", () => {
  for (const n of ["egui", "egui_tiles", "egui-winit", "eframe", "winit", "sdl2"]) expect(isInterfaceToolkit(n)).toBe(true);
  for (const n of ["wgpu", "raw-window-handle", "eguiish", "glam"]) expect(isInterfaceToolkit(n)).toBe(false);
});
test("a clean graph has no toolkit violations", () => {
  const m = meta([...MEMBERS, "eframe", "wgpu"], MEMBERS, { "seamwright-ui": ["eframe", "seamwright-doc"], seamwright: ["seamwright-ui"], "seamwright-render": ["wgpu"] });
  expect(findToolkitViolations(m)).toEqual([]);
});
test("a direct toolkit dependency of an engine crate is reported", () => {
  const m = meta([...MEMBERS, "egui"], MEMBERS, { "seamwright-doc": ["egui"] });
  expect(findToolkitViolations(m)).toEqual([{ member: "seamwright-doc", chain: ["seamwright-doc", "egui"] }]);
});
test("a transitive toolkit dependency is reported with its shortest chain", () => {
  const m = meta([...MEMBERS, "helper", "deep", "winit"], MEMBERS, { "seamwright-render": ["helper", "deep"], helper: ["deep"], deep: ["winit"] });
  expect(findToolkitViolations(m)).toEqual([{ member: "seamwright-render", chain: ["seamwright-render", "deep", "winit"] }]);
});
test("an engine crate that depends on the interface crate is reported through it", () => {
  const m = meta([...MEMBERS, "eframe"], MEMBERS, { "seamwright-doc": ["seamwright-ui"], "seamwright-ui": ["eframe"] });
  expect(findToolkitViolations(m)).toEqual([{ member: "seamwright-doc", chain: ["seamwright-doc", "seamwright-ui", "eframe"] }]);
});
test("a dev-dependency edge counts for the toolkit rule", () => {
  const m = meta([...MEMBERS, "egui_kittest"], MEMBERS, { "seamwright-render": ["egui_kittest"] }, "dev");
  expect(findToolkitViolations(m)).toHaveLength(1);
});
test("edges the direction table allows pass", () => {
  const m = meta(ALL, ALL, { "seamwright-doc": ["seamwright-geom"], "seamwright-cmd": ["seamwright-geom", "seamwright-doc"], "seamwright-io": ["seamwright-cmd"], "seamwright-ui": ["seamwright-cmd", "seamwright-render", "seamwright-sim"], seamwright: ["seamwright-ui"] });
  expect(findDirectionViolations(m)).toEqual([]);
  expect(findUnlistedMembers(m)).toEqual([]);
});
test("an edge against the direction is reported for any dependency kind", () => {
  const m = meta(ALL, ALL, { "seamwright-render": ["seamwright-cmd"], "seamwright-doc": ["seamwright-cmd"] }, "dev");
  expect(findDirectionViolations(m)).toEqual([{ from: "seamwright-doc", to: "seamwright-cmd" }, { from: "seamwright-render", to: "seamwright-cmd" }]);
});
test("the executable reaches the engine only through the interface crate", () => {
  const m = meta(ALL, ALL, { seamwright: ["seamwright-ui", "seamwright-doc"], "seamwright-ui": ["seamwright-doc"] });
  expect(findDirectionViolations(m)).toEqual([{ from: "seamwright", to: "seamwright-doc" }]);
});
test("an edge to a third-party crate is not a workspace edge", () => {
  const m = meta([...ALL, "glam"], ALL, { "seamwright-geom": ["glam"] });
  expect(findDirectionViolations(m)).toEqual([]);
});
test("a workspace crate missing from the direction table is reported", () => {
  const m = meta([...ALL, "seamwright-extra"], [...ALL, "seamwright-extra"], { "seamwright-extra": ["seamwright-geom"] });
  expect(findUnlistedMembers(m)).toEqual(["seamwright-extra"]);
  expect(findDirectionViolations(m)).toEqual([]);
});
test("runGate returns 0 clean, 1 on any violation and 2 when cargo metadata fails or lists no members", () => {
  const io = (load, errors = []) => ({ loadMetadata: load, log: () => {}, error: (m) => errors.push(m) });
  expect(runGate(io(() => ({ ok: true, metadata: meta(MEMBERS, MEMBERS, {}) })))).toBe(0);
  expect(runGate(io(() => ({ ok: true, metadata: meta([...MEMBERS, "egui"], MEMBERS, { "seamwright-doc": ["egui"] }) })))).toBe(1);
  const direction = [];
  expect(runGate(io(() => ({ ok: true, metadata: meta(ALL, ALL, { "seamwright-doc": ["seamwright-cmd"] }) }), direction))).toBe(1);
  expect(direction.join("\n")).toContain("WORKSPACE DEPENDENCY AGAINST DIRECTION: seamwright-doc -> seamwright-cmd");
  const unlisted = [];
  expect(runGate(io(() => ({ ok: true, metadata: meta(["seamwright-extra"], ["seamwright-extra"], {}) }), unlisted))).toBe(1);
  expect(unlisted.join("\n")).toContain("UNLISTED WORKSPACE CRATE: seamwright-extra");
  const errors = [];
  expect(runGate(io(() => ({ ok: false, message: "no cargo" }), errors))).toBe(2);
  expect(errors.join("\n")).toMatch(/cargo metadata/);
  expect(runGate(io(() => ({ ok: true, metadata: meta([], [], {}) })))).toBe(2);
});
test("self-test specimens are judged as labelled and cover both outcomes", () => {
  expect(selfTestFailures(SELF_TEST_SPECIMENS, selfTestJudge)).toEqual([]);
  expect(SELF_TEST_SPECIMENS.some((s) => s.finding)).toBe(true);
  expect(SELF_TEST_SPECIMENS.some((s) => !s.finding)).toBe(true);
});
test("rulesetOf is 8 hex characters", () => {
  expect(rulesetOf()).toMatch(/^[0-9a-f]{8}$/);
});
```

There is no spawn test. The `checks` job that runs `pnpm run test:scripts` installs no Rust toolchain.
- [ ] **Step 2: Run** `pnpm exec vitest run scripts/check-crate-deps.test.mjs`. Expected: FAIL (module not found).
- [ ] **Step 3: Implement `scripts/check-crate-deps.mjs`** to the Interfaces block.
  - Specimens, built with the same metadata shape as the test helper:
    - finding: a member with a direct `egui` edge;
    - finding: a transitive `winit` edge;
    - finding: `seamwright-doc` with an edge to `seamwright-cmd`;
    - finding: a workspace member `seamwright-extra` missing from the table;
    - clean: the eight members with allowed edges, and an `eframe` edge from `seamwright-ui` only.
  - `rulesetId` parts: `findToolkitViolations`, `findDirectionViolations`, `findUnlistedMembers`, `isInterfaceToolkit`, `INTERFACE_CRATES`, `TOOLKIT_CRATES`, `ALLOWED_WORKSPACE_DEPS`.
  - The file opens with the SPDX line, then a comment block saying what the gate enforces and why: the engine runs headless, transitive edges count for the toolkit rule, and workspace edges point one way so a lower crate never needs a higher one to build.
  - Each export carries a JSDoc block.
  - `--locked` makes the gate fail rather than rewrite a stale `Cargo.lock`.
- [ ] **Step 4: Run** the test file. Expected: PASS.
- [ ] **Step 5: Register the gate.**
  - `package.json`: `"lint:crate-deps": "node scripts/check-crate-deps.mjs"`.
  - `.github/workflows/ci.yml`: in job `rust`, `- run: pnpm lint:crate-deps` directly after the `dtolnay/rust-toolchain@nightly` step and before `cargo fmt --all -- --check`. It goes in this job because `cargo` exists only after the toolchain step.
  - `scripts/gates.toml`: a `[[gate]]` with `workflow = "ci.yml"`, `job = "rust"`, `command = "pnpm lint:crate-deps"` and `tier = "commit"`, placed before the `cargo fmt --all -- --check` entry.
  - `.claude/CLAUDE.md` gate table: a row `| \`pnpm lint:crate-deps\` | commit | a crate other than \`seamwright-ui\` and \`seamwright\` depends, directly or through other crates, on egui, eframe or a windowing crate; or a workspace crate depends on a workspace crate the approved direction does not allow |`, after the `cargo fmt` row.
- [ ] **Step 6: Run** `pnpm lint:crate-deps`. Expected: exit 0, and a result line with `ruleset <8 hex>; 8 file(s) scanned; 0 violation(s)`. The count is the 8 workspace members. Then run `pnpm lint:gate-manifest` and `pnpm run test:scripts`. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS. The new gate runs in the commit tier.
- [ ] **Step 8: Commit.** `git add scripts package.json .github/workflows/ci.yml .claude/CLAUDE.md` then `git commit -m "Add a gate on crate dependencies for the interface toolkit and the workspace direction" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 3: Names, values, parameter schemas and the catalog

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`: `thiserror = "2"`, `glam = "0.34"`, `serde_json = "1"`), `src/seamwright-doc/Cargo.toml` (add the three as `{ workspace = true }`), `src/seamwright-doc/src/lib.rs`
- Create: `src/seamwright-doc/src/name.rs`, `src/seamwright-doc/src/name/tests.rs`, `src/seamwright-doc/src/object.rs`, `src/seamwright-doc/src/object/tests.rs`, `src/seamwright-doc/src/value.rs`, `src/seamwright-doc/src/value/tests.rs`, `src/seamwright-doc/src/schema.rs`, `src/seamwright-doc/src/schema/tests.rs`, `src/seamwright-doc/src/catalog.rs`, `src/seamwright-doc/src/catalog/tests.rs`, `src/seamwright-doc/src/message.rs`, `src/seamwright-doc/src/message/tests.rs`

**Interfaces:**
- Consumes: the skeleton crate from Task 1.
- Produces: everything under "Names and ids", "Values and schemas" and "Messages" in the Public interface summary for `seamwright-doc`. `Object` gets its getters here, plus a crate-private constructor `Object::new(id: ObjectId, kind: KindId, values: ParamValues) -> Object` that Tasks 4 and 5 use.
- `Message` is how every later piece of the engine and every mod hands text to the user: a key the interface translates, plus arguments the interface formats (a `Value::Number` in millimetres can then be shown in the user's display unit). It holds no English. Its arguments are a `ParamValues` map, so they are sorted by name and a saved label is deterministic.
- Rules the tests pin:
  - **Name characters.** Name parts are 1 to 64 characters of `[a-z0-9_]` that start with `[a-z]`.
  - **Error index.** `NameError::BadChar.index` counts characters in the full input string.
  - **Qualified names.** `QualifiedName::parse` splits at the first `.`. An empty namespace part gives `Empty`, and a second `.` gives `BadChar`.
  - **Unit check.** `ParamDef::check` checks the value type, then the unit, then that the number is finite, then the range (bounds inclusive).
  - **Text and choice.** Text length counts `char`s. A `Choice` value must be one of its options' ids.
  - **References.** `Ref(None)` is allowed only when `optional` is true. `Ref` target kinds are checked by the editor, not here.
  - **Point, path and blob.** `Point`, `FilePath`, `Blob` and `Any` check only the variant (`Any` accepts every variant).
  - **Units of a parameter.** `ParamDef::unit` returns the `Number` unit, `Millimetre` for `Point`, and `Dimensionless` otherwise.
  - **Schema construction.** `ParamSchema::new` rejects:
    - duplicate names (`DuplicateParam`);
    - `min > max` or a bound that is not finite;
    - an empty choice list or a choice id that is not a valid `ParamName`, or a duplicate choice id;
    - a `Text` with `max_chars == 0`;
    - a default that fails `check`.
    All but the first are `InvalidDefinition`, with the `reason` tokens `inverted_range`, `non_finite_bound`, `empty_choice_list`, `invalid_choice_id`, `duplicate_choice_id`, `zero_text_limit` and `default_fails_check` in the order of this list.
  - **Resolve.** `resolve` returns every defined parameter. It fills defaults, rejects unknown names (`UnknownParam`), rejects a missing required parameter (`MissingParam`), and runs `check` on each given value.
  - **Catalog.** `Catalog::add_kind` needs the kind's namespace section first (`SectionMissing`). `add_section` rejects version 0 (`ZeroVersion`).

- [ ] **Step 1: Write the failing tests.** `src/seamwright-doc/src/name/tests.rs`:

```rust
#[test]
fn namespace_accepts_lowercase_digits_and_underscore() {
    assert_eq!(Namespace::new("pattern_2").map(|n| n.as_str().to_owned()), Ok("pattern_2".to_owned()));
}

#[test]
fn namespace_rejects_bad_text() {
    assert_eq!(Namespace::new(""), Err(NameError::Empty));
    assert_eq!(Namespace::new("Pattern"), Err(NameError::BadStart { found: 'P' }));
    assert_eq!(Namespace::new("9x"), Err(NameError::BadStart { found: '9' }));
    assert_eq!(Namespace::new("a-b"), Err(NameError::BadChar { index: 1, found: '-' }));
    assert_eq!(Namespace::new(&"a".repeat(65)), Err(NameError::TooLong { len: 65, max: 64 }));
}

#[test]
fn qualified_name_parses_and_displays() {
    let q = QualifiedName::parse("geo.note").unwrap();
    assert_eq!(q.namespace().as_str(), "geo");
    assert_eq!(q.local(), "note");
    assert_eq!(q.to_string(), "geo.note");
    assert_eq!(KindId::parse("geo.note").unwrap().namespace().as_str(), "geo");
}

#[test]
fn qualified_name_needs_exactly_one_separator() {
    assert_eq!(QualifiedName::parse("geo"), Err(NameError::NotQualified));
    assert_eq!(QualifiedName::parse("geo.a.b"), Err(NameError::BadChar { index: 5, found: '.' }));
    assert_eq!(QualifiedName::parse(".a"), Err(NameError::Empty));
}
```

`src/seamwright-doc/src/object/tests.rs`:

```rust
#[test]
fn zero_is_not_an_object_id() {
    assert_eq!(ObjectId::from_raw(0), None);
    assert_eq!(ObjectId::from_raw(7).map(ObjectId::raw), Some(7));
}
```

`src/seamwright-doc/src/value/tests.rs`:

```rust
#[test]
fn constructors_carry_units() {
    assert_eq!(Value::mm(12.5), Value::Number { value: 12.5, unit: Unit::Millimetre });
    assert_eq!(Value::rad(0.5), Value::Number { value: 0.5, unit: Unit::Radian });
    assert_eq!(Value::number(2.0).type_name(), "number");
    assert_eq!(Unit::Millimetre.symbol(), "mm");
    assert_eq!(Unit::Dimensionless.symbol(), "");
}

#[test]
fn blobs_compare_by_content() {
    assert_eq!(Blob::new(vec![1, 2]), Blob::new(vec![1, 2]));
    assert_eq!(Blob::new(vec![1, 2]).bytes(), &[1, 2]);
    assert!(Blob::new(Vec::new()).is_empty());
}
```

`src/seamwright-doc/src/schema/tests.rs` (helper `fn n(s: &str) -> ParamName { ParamName::new(s).unwrap() }`):

```rust
/// A width in millimetres from 0 to 1000, default 10.
fn width() -> ParamDef {
    ParamDef { name: n("width"), label: "Width".into(), ty: ParamType::Number { unit: Unit::Millimetre, min: 0.0, max: 1000.0 }, default: Some(Value::mm(10.0)) }
}

#[test]
fn number_check_enforces_type_unit_finiteness_and_range() {
    let w = width();
    assert_eq!(w.check(&Value::mm(12.5)), Ok(()));
    assert_eq!(w.check(&Value::mm(1000.0)), Ok(()));
    assert!(matches!(w.check(&Value::mm(1000.5)), Err(SchemaError::OutOfRange { .. })));
    assert!(matches!(w.check(&Value::mm(f64::NAN)), Err(SchemaError::NotFinite { .. })));
    assert!(matches!(w.check(&Value::mm(f64::INFINITY)), Err(SchemaError::NotFinite { .. })));
    assert!(matches!(w.check(&Value::rad(1.0)), Err(SchemaError::UnitMismatch { expected: Unit::Millimetre, found: Unit::Radian, .. })));
    assert!(matches!(w.check(&Value::Text("x".into())), Err(SchemaError::TypeMismatch { expected: "number", found: "text", .. })));
    assert_eq!(w.unit(), Unit::Millimetre);
}

#[test]
fn text_limit_counts_characters_not_bytes() {
    let t = ParamDef { name: n("label"), label: "Label".into(), ty: ParamType::Text { multiline: false, max_chars: 3 }, default: None };
    assert_eq!(t.check(&Value::Text("éé日".into())), Ok(()));
    assert!(matches!(t.check(&Value::Text("abcd".into())), Err(SchemaError::TextTooLong { max_chars: 3, found_chars: 4, .. })));
}

#[test]
fn choice_and_reference_rules() {
    let options = vec![ChoiceOption { id: "solid".into(), label: "Solid".into() }, ChoiceOption { id: "dashed".into(), label: "Dashed".into() }];
    let style = ParamDef { name: n("style"), label: "Style".into(), ty: ParamType::Choice { options }, default: None };
    assert_eq!(style.check(&Value::Choice("dashed".into())), Ok(()));
    assert!(matches!(style.check(&Value::Choice("dotted".into())), Err(SchemaError::UnknownChoice { .. })));
    let required = ParamDef { name: n("anchor"), label: "Anchor".into(), ty: ParamType::Ref { kinds: vec![], optional: false }, default: None };
    assert!(matches!(required.check(&Value::Ref(None)), Err(SchemaError::NullRef { .. })));
    let optional = ParamDef { ty: ParamType::Ref { kinds: vec![], optional: true }, ..required };
    assert_eq!(optional.check(&Value::Ref(None)), Ok(()));
    let any = ParamDef { name: n("value"), label: "Value".into(), ty: ParamType::Any, default: None };
    assert_eq!(any.check(&Value::Bool(true)), Ok(()));
}

#[test]
fn resolve_fills_defaults_and_rejects_unknown_and_missing() {
    let label = ParamDef { name: n("label"), label: "Label".into(), ty: ParamType::Text { multiline: false, max_chars: 50 }, default: None };
    let schema = ParamSchema::new(vec![width(), label]).unwrap();
    let given = ParamValues::from([(n("label"), Value::Text("a".into()))]);
    let resolved = schema.resolve(&given).unwrap();
    assert_eq!(resolved.get(&n("width")), Some(&Value::mm(10.0)));
    assert_eq!(resolved.get(&n("label")), Some(&Value::Text("a".into())));
    assert_eq!(schema.resolve(&ParamValues::new()), Err(SchemaError::MissingParam { name: n("label") }));
    let extra = ParamValues::from([(n("label"), Value::Text("a".into())), (n("depth"), Value::mm(1.0))]);
    assert_eq!(schema.resolve(&extra), Err(SchemaError::UnknownParam { name: n("depth") }));
}

#[test]
fn schema_rejects_bad_definitions() {
    assert_eq!(ParamSchema::new(vec![width(), width()]).err(), Some(SchemaError::DuplicateParam { name: n("width") }));
    let inverted = ParamDef { ty: ParamType::Number { unit: Unit::Millimetre, min: 5.0, max: 1.0 }, ..width() };
    assert!(matches!(ParamSchema::new(vec![inverted]), Err(SchemaError::InvalidDefinition { reason: "inverted_range", .. })));
    let bad_default = ParamDef { default: Some(Value::mm(-1.0)), ..width() };
    assert!(matches!(ParamSchema::new(vec![bad_default]), Err(SchemaError::InvalidDefinition { reason: "default_fails_check", .. })));
    let no_options = ParamDef { name: n("style"), label: "Style".into(), ty: ParamType::Choice { options: vec![] }, default: None };
    assert!(matches!(ParamSchema::new(vec![no_options]), Err(SchemaError::InvalidDefinition { reason: "empty_choice_list", .. })));
}
```

`src/seamwright-doc/src/message/tests.rs`:

```rust
#[test]
fn message_holds_a_namespaced_key_and_named_arguments() {
    let width = ParamName::new("width").unwrap();
    let count = ParamName::new("count").unwrap();
    let m = Message::parse("geo.resized").unwrap().with_arg(width.clone(), Value::mm(12.5)).with_arg(count.clone(), Value::Int(2));
    assert_eq!(m.key().to_string(), "geo.resized");
    assert_eq!(m.key().namespace().as_str(), "geo");
    assert_eq!(m.args().get(&width), Some(&Value::mm(12.5)));
    assert_eq!(m.args().len(), 2);
    let replaced = m.clone().with_arg(count.clone(), Value::Int(3));
    assert_eq!(replaced.args().get(&count), Some(&Value::Int(3)));
    assert_ne!(replaced, m);
    assert_eq!(Message::new(QualifiedName::parse("geo.resized").unwrap()), Message::parse("geo.resized").unwrap());
    assert!(Message::parse("geo.resized").unwrap().args().is_empty());
}

#[test]
fn message_keys_follow_the_name_rules() {
    assert_eq!(Message::parse("resized"), Err(NameError::NotQualified));
    assert_eq!(Message::parse("Geo.resized"), Err(NameError::BadStart { found: 'G' }));
}
```

`src/seamwright-doc/src/catalog/tests.rs`:

```rust
#[test]
fn kinds_need_their_section_and_names_are_unique() {
    let geo = Namespace::new("geo").unwrap();
    let note = KindSchema { id: KindId::parse("geo.note").unwrap(), label: "Note".into(), params: ParamSchema::empty() };
    let mut catalog = Catalog::new();
    assert_eq!(catalog.add_kind(note.clone()), Err(CatalogError::SectionMissing(note.id.clone())));
    assert_eq!(catalog.add_section(SectionSchema::new(geo.clone(), 0)), Err(CatalogError::ZeroVersion(geo.clone())));
    assert_eq!(catalog.add_section(SectionSchema::new(geo.clone(), 1)), Ok(()));
    assert_eq!(catalog.add_section(SectionSchema::new(geo.clone(), 1)), Err(CatalogError::DuplicateSection(geo.clone())));
    assert_eq!(catalog.add_kind(note.clone()), Ok(()));
    assert_eq!(catalog.add_kind(note.clone()), Err(CatalogError::DuplicateKind(note.id.clone())));
    assert_eq!(catalog.kind(&note.id).map(|k| k.label.as_str()), Some("Note"));
    assert_eq!(catalog.section(&geo).map(|s| s.version), Some(1));
}
```

`KindSchema` derives `Clone` and `PartialEq`. `SectionSchema` implements `Clone` and `Debug` by hand, because `migrate` holds a closure. Its `Debug` prints whether a migration is present.
- [ ] **Step 2: Run** `cargo test -p seamwright-doc`. Expected: FAIL to compile (types not defined).
- [ ] **Step 3: Implement** the types in the files listed, to the signatures in the Public interface summary and the rules above.
  - Error types derive `thiserror::Error`, `Debug`, `Clone` and `PartialEq`. Their `#[error]` texts are log text and name the parameter; the interface never shows them.
  - `Message` derives `Debug`, `Clone` and `PartialEq`, and has no `Display`: it is never rendered by the engine.
  - `lib.rs` declares the modules privately and re-exports their public items.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-doc` then `git commit -m "Add names, values, parameter schemas, messages and the schema catalog" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 4: Document, undo history, gesture coalescing and the editor

**Files:**
- Create: `src/seamwright-doc/src/fixtures.rs` (test-only), `src/seamwright-doc/src/document.rs`, `src/seamwright-doc/src/history.rs`, `src/seamwright-doc/src/editor.rs`, `src/seamwright-doc/src/editor/tests.rs`
- Modify: `src/seamwright-doc/src/lib.rs` (modules, re-exports, `#[cfg(test)] mod fixtures;`)

**Interfaces:**
- Consumes: everything Task 3 produced, including the crate-private `Object::new`.
- Produces: everything under "Document, history and editor" in the Public interface summary, plus these crate-private items for Tasks 5 and 6:
  - `enum Op { Insert(Object), Remove(Object), Set { id: ObjectId, name: ParamName, old: Value, new: Value } }`;
  - `struct HistoryEntry` with fields `label: Message`, `ops: Vec<Op>` and `seq: u64`, and the method `op_count(&self) -> usize`;
  - `History::from_entries(undo: Vec<(Message, Vec<Op>)>, redo: Vec<(Message, Vec<Op>)>, limit: NonZeroUsize) -> History`. `undo` is oldest first. `redo` has the next entry to redo first. Entries beyond the limit drop oldest first.
  - `History::undo_entries(&self) -> impl Iterator<Item = &HistoryEntry>` (oldest first) and `History::redo_entries(&self) -> impl Iterator<Item = &HistoryEntry>` (next to redo first);
  - `History::verify(&self, document: &Document) -> Result<(), EditError>`. It checks that every undo entry can be undone in order from `document`, and that every redo entry can then be redone. It works on a scratch copy.
  - `Document::from_parts(objects: Vec<Object>, opaque: Vec<OpaqueSection>, next_id: ObjectId) -> Document`;
  - `Document::next_object_id(&self) -> ObjectId`;
  - `OpaqueSection::new(namespace: Namespace, version: u32, entry: Vec<u8>, blobs: BTreeMap<String, Vec<u8>>) -> OpaqueSection`, with getters `entry(&self) -> &[u8]` and `blobs(&self) -> &BTreeMap<String, Vec<u8>>`.
- Test fixture in `src/seamwright-doc/src/fixtures.rs` (every item `pub(crate)` and documented):
  - `geo_catalog() -> Arc<Catalog>` with section `geo` version 1 and two kinds.
  - `geo.note` has these parameters:
    - `text`: `Text { multiline: false, max_chars: 200 }`, default `Text("")`;
    - `width`: `Number { unit: Millimetre, min: 0.0, max: 10_000.0 }`, default `mm(10.0)`;
    - `anchor`: `Ref { kinds: [geo.note], optional: true }`, default `Ref(None)`.
  - `geo.shape` has these parameters:
    - `closed`: `Bool`, default `false`;
    - `count`: `Int { 0, 1000 }`, default `1`;
    - `angle`: `Number { Radian, -std::f64::consts::TAU, TAU }`, default `rad(0.0)`;
    - `scale`: `Number { Dimensionless, 0.0, 100.0 }`, default `number(1.0)`;
    - `style`: `Choice [solid, dashed]`, default `solid`;
    - `origin`: `Point`, default `(0, 0)`;
    - `parts`: `RefList { kinds: [] }`, default empty;
    - `source`: `FilePath { save: false, extensions: [] }`, default `Path("")`;
    - `mesh`: `Blob`, default empty.
  - Helpers: `note() -> KindId`, `shape() -> KindId`, `p(&str) -> ParamName`, `msg(key: &str) -> Message` (`Message::parse(key).unwrap()`).
- Behaviour the implementer cannot infer:
  - **Rollback.** `edit` applies each op at once and records it. If the closure returns `Err`, every op is undone in reverse, the error comes back, and nothing is recorded. An edit that records no op adds no history entry.
  - **Insert and set.** `insert` resolves values through the kind schema and allocates the next id. The id counter never moves back, not on undo and not on a failed edit. `set` with a value equal to the current one records nothing.
  - **Reference targets.** `Ref` and `RefList` targets must exist and have an allowed kind. Otherwise the result is `RefTarget`, carrying the first failing target.
  - **Remove.** `remove` leaves references held by other objects untouched. Handling dependents belongs to a later feature.
  - **Coalescing.** An edit merges into the top undo entry when its gesture is `Some(g)` and the editor's open gesture is also `Some(g)`. Every recorded edit sets the open gesture to its own gesture. `undo` and `redo` clear it; `mark_saved` does not.
  - **Merging.** When merging, a `Set` on an (object, parameter) pair that already has a `Set` in the entry replaces that op's `new` value, so the first `old` is kept. An insert followed by a set on the same object updates the inserted object's value in place. A merged entry keeps its first label, arguments included.
  - **Labels.** `edit` stores a clone of the label `Message` it is given. The history never renders or inspects a label.
  - **Redo.** A newly recorded entry clears the redo stack.
  - **Limit.** Pushing beyond the limit drops the oldest entry.
  - **Modified flag.** Each entry gets a fresh `seq` when it is recorded or merged. The history remembers `base_seq`, the seq of the most recently dropped entry (0 at the start). The current position is the top undo entry's `seq`, or `base_seq` when the undo stack is empty. `mark_saved` stores the current position, and `is_modified` compares against it. `mark_unsaved` stores a position no state has. `from_parts` marks the current position as saved.
  - **Undo and redo.** `undo` and `redo` first check that every op of the entry applies to the current document: the object exists or is absent as needed, and the stored value equals the old value. On any mismatch they return `HistoryMismatch`, clear both stacks, and leave the document unchanged.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-doc/src/editor/tests.rs` (use `crate::fixtures::*`):

```rust
#[test]
fn insert_then_undo_and_redo_restore_content_and_ids() {
    let mut editor = Editor::new(geo_catalog());
    let original = editor.document().clone();
    let id = editor.edit(&msg("geo.add_note"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let after = editor.document().clone();
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.add_note")));
    assert_eq!(editor.undo(), Ok(true));
    assert_eq!(editor.document().content(), original.content());
    assert_eq!(editor.redo(), Ok(true));
    assert_eq!(editor.document().content(), after.content());
    assert_eq!(editor.document().object(id).map(|o| o.value(&p("width")).cloned()), Some(Some(Value::mm(10.0))));
    assert_eq!(editor.undo(), Ok(true));
    assert_eq!(editor.undo(), Ok(false));
}

#[test]
fn failed_edit_rolls_back_and_records_nothing() {
    let mut editor = Editor::new(geo_catalog());
    let missing = ObjectId::from_raw(999).unwrap();
    let result: Result<(), EditError> = editor.edit(&msg("geo.two_steps"), None, |tx| {
        tx.insert(&note(), ParamValues::new())?;
        tx.set(missing, &p("text"), Value::Text("x".into()))
    });
    assert_eq!(result, Err(EditError::UnknownObject(missing)));
    assert!(editor.document().is_empty());
    assert_eq!(editor.history().undo_len(), 0);
}

#[test]
fn ids_are_never_reused_after_undo() {
    let mut editor = Editor::new(geo_catalog());
    let first = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    editor.undo().unwrap();
    let second = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    assert!(second > first);
}

#[test]
fn set_rejects_schema_violations_and_bad_references() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let before = editor.document().clone();
    let r = editor.edit(&msg("geo.resize"), None, |tx| tx.set(id, &p("width"), Value::mm(-1.0)));
    assert!(matches!(r, Err(EditError::Schema { .. })));
    let missing = ObjectId::from_raw(999).unwrap();
    let r = editor.edit(&msg("geo.anchor"), None, |tx| tx.set(id, &p("anchor"), Value::Ref(Some(missing))));
    assert_eq!(r, Err(EditError::RefTarget { name: p("anchor"), target: missing }));
    let r = editor.edit(&msg("geo.unknown"), None, |tx| tx.insert(&KindId::parse("geo.missing").unwrap(), ParamValues::new()));
    assert!(matches!(r, Err(EditError::UnknownKind(_))));
    assert_eq!(editor.document().content(), before.content());
    assert_eq!(editor.history().undo_len(), 1);
}

#[test]
fn set_and_insert_reject_non_finite_numbers() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(editor.edit(&msg("geo.resize"), None, |tx| tx.set(id, &p("width"), Value::mm(bad))), Err(EditError::Schema { .. })));
        let values = ParamValues::from([(p("width"), Value::mm(bad))]);
        assert!(matches!(editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), values)), Err(EditError::Schema { .. })));
    }
    assert_eq!(editor.history().undo_len(), 1);
    assert_eq!(editor.document().len(), 1);
}

#[test]
fn edits_in_one_gesture_are_one_undo_step() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let g = GestureId::fresh();
    for w in 1..=10 {
        let label = msg("geo.resize").with_arg(p("width"), Value::mm(f64::from(w)));
        editor.edit(&label, Some(g), |tx| tx.set(id, &p("width"), Value::mm(f64::from(w)))).unwrap();
    }
    assert_eq!(editor.history().undo_len(), 2);
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.resize").with_arg(p("width"), Value::mm(1.0))));
    editor.undo().unwrap();
    assert_eq!(editor.document().object(id).and_then(|o| o.value(&p("width"))), Some(&Value::mm(10.0)));
}

#[test]
fn long_gesture_keeps_one_op_per_parameter() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let g = GestureId::fresh();
    for step in 0..10_000 {
        editor.edit(&msg("geo.drag"), Some(g), |tx| tx.set(id, &p("width"), Value::mm(f64::from(step) * 0.1))).unwrap();
    }
    assert_eq!(editor.history().undo_entries().last().map(HistoryEntry::op_count), Some(1));
}

#[test]
fn undo_or_another_gesture_starts_a_new_step() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let g = GestureId::fresh();
    editor.edit(&msg("geo.resize"), Some(g), |tx| tx.set(id, &p("width"), Value::mm(20.0))).unwrap();
    editor.edit(&msg("geo.resize"), Some(GestureId::fresh()), |tx| tx.set(id, &p("width"), Value::mm(30.0))).unwrap();
    assert_eq!(editor.history().undo_len(), 3);
    editor.undo().unwrap();
    editor.edit(&msg("geo.resize"), Some(g), |tx| tx.set(id, &p("width"), Value::mm(40.0))).unwrap();
    assert_eq!(editor.history().undo_len(), 3);
    assert_eq!(editor.history().redo_len(), 0);
}

#[test]
fn no_op_edit_records_nothing() {
    let mut editor = Editor::new(geo_catalog());
    editor.edit(&msg("geo.nothing"), None, |_tx| Ok::<(), EditError>(())).unwrap();
    assert_eq!(editor.history().undo_len(), 0);
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    editor.edit(&msg("geo.same"), None, |tx| tx.set(id, &p("width"), Value::mm(10.0))).unwrap();
    assert_eq!(editor.history().undo_len(), 1);
}

#[test]
fn history_drops_oldest_entries_beyond_limit() {
    let mut editor = Editor::new(geo_catalog());
    editor.set_undo_limit(NonZeroUsize::new(3).unwrap());
    for _ in 0..5 {
        editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    }
    assert_eq!(editor.history().undo_len(), 3);
    while editor.undo().unwrap() {}
    assert_eq!(editor.document().len(), 2);
    assert!(!editor.can_undo());
}

#[test]
fn modified_flag_follows_the_saved_position() {
    let mut editor = Editor::new(geo_catalog());
    assert!(!editor.is_modified());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    assert!(editor.is_modified());
    editor.mark_saved();
    assert!(!editor.is_modified());
    editor.undo().unwrap();
    assert!(editor.is_modified());
    editor.redo().unwrap();
    assert!(!editor.is_modified());
    let g = GestureId::fresh();
    editor.edit(&msg("geo.resize"), Some(g), |tx| tx.set(id, &p("width"), Value::mm(20.0))).unwrap();
    editor.mark_saved();
    editor.edit(&msg("geo.resize"), Some(g), |tx| tx.set(id, &p("width"), Value::mm(30.0))).unwrap();
    assert!(editor.is_modified());
    editor.mark_saved();
    editor.mark_unsaved();
    assert!(editor.is_modified());
}

#[test]
fn modified_flag_survives_history_trimming() {
    let mut editor = Editor::new(geo_catalog());
    editor.set_undo_limit(NonZeroUsize::new(1).unwrap());
    editor.mark_saved();
    editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    editor.undo().unwrap();
    assert_eq!(editor.document().len(), 1);
    assert!(editor.is_modified());
}

#[test]
fn undo_refuses_an_entry_that_does_not_match_the_document() {
    let mut editor = Editor::new(geo_catalog());
    editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let mut mismatched = Editor::from_parts(Document::new(), editor.history().clone(), geo_catalog());
    assert_eq!(mismatched.undo(), Err(EditError::HistoryMismatch));
    assert!(mismatched.document().is_empty());
    assert_eq!(mismatched.history().undo_len(), 0);
    assert!(Editor::new(geo_catalog()).history().verify(&Document::new()).is_ok());
    assert_eq!(editor.history().verify(&Document::new()), Err(EditError::HistoryMismatch));
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-doc`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `Document`, `DocumentContent`, `OpaqueSection` (`document.rs`), `GestureId`, `History`, `Op`, `HistoryEntry` (`history.rs`), and `Editor`, `Transaction`, `EditError` (`editor.rs`), to the signatures and behaviour above.
  - `GestureId::fresh` reads a process-wide `AtomicU64` counter.
  - `Transaction` holds `&mut Document`, the catalog and the ops recorded so far, so it records exactly what it applies.
  - `Document` has no public mutating method. Every change goes through `Transaction` or a crate-private constructor, so all edits are recorded.
- [ ] **Step 4: Run** `cargo test -p seamwright-doc`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-doc` then `git commit -m "Add the document, the undo history with gesture coalescing, and the editor" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 5: Native container: writing, reading and round trips

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`: `zip = { version = "9", default-features = false, features = [...] }`), `src/seamwright-doc/Cargo.toml` (add `zip = { workspace = true }`), `src/seamwright-doc/src/lib.rs`
- Create: `src/seamwright-doc/src/file.rs`, `src/seamwright-doc/src/file/tests.rs`, `src/seamwright-doc/src/native/mod.rs`, `src/seamwright-doc/src/native/container.rs`, `src/seamwright-doc/src/native/manifest.rs`, `src/seamwright-doc/src/native/values.rs`, `src/seamwright-doc/src/native/sections.rs`, `src/seamwright-doc/src/native/history_json.rs`, `src/seamwright-doc/src/native/tests/mod.rs`, `src/seamwright-doc/src/native/tests/round_trip.rs`

**Interfaces:**
- Consumes: Tasks 3 and 4, including the crate-private `Object::new`, `Op`, `HistoryEntry`, `History::from_entries`, `History::undo_entries`, `History::redo_entries`, `History::verify`, `Document::from_parts`, `Document::next_object_id` and `OpaqueSection`.
- Produces: the "File reading and writing" and "native container" items of the Public interface summary.
  - `Location`'s `Display` is log text. It prints `<entry>` (or `container` when `entry` is `None`). It appends `:<line>:<column>` when both are set, and ` at <pointer>` when a pointer is set. The interface builds its own text from the fields.
  - The crate-private `struct ReadLimits { max_entries: usize, max_entry_bytes: u64, max_total_bytes: u64 }` defaults to the three `MAX_` constants. `fn read_with_limits(bytes: &[u8], catalog: &Catalog, limits: &ReadLimits) -> Result<Loaded, ReadError>` is the function `read` calls with the defaults; Task 6 adds the limit enforcement and tests.

Container layout. Writing the same document twice gives identical bytes.
- **Entries, in this order:**
  1. `manifest.json`;
  2. `sections/<namespace>.json` for each namespace that holds at least one object, sorted by namespace;
  3. `blobs/<namespace>/<n>.bin`, sorted;
  4. `history.json` when a history is given and holds at least one entry;
  5. `history/blobs/<n>.bin`, sorted.
- **Compression and time.** Every entry is Deflate-compressed and stamped with `zip::DateTime::default()`, so no time is written.
- **JSON form.** JSON is pretty-printed with `serde_json::to_vec_pretty`. Object keys come out sorted, because the `serde_json` map type is ordered.
- **Blobs.** Blob numbers `<n>` start at 0 per folder, in first-seen order: objects by ascending id, then values by parameter name, then history ops in order. A `Blob` whose bytes share one allocation (`Arc::ptr_eq`) with one already written reuses that entry name, so history entries never copy an unchanged mesh.
- **Manifest:**

```json
{
  "format": "seamwright",
  "format_version": 1,
  "next_object_id": 3,
  "sections": [
    { "namespace": "geo", "version": 1, "entry": "sections/geo.json", "blobs": ["blobs/geo/0.bin"] }
  ],
  "history": { "entry": "history.json", "blobs": [] }
}
```

  `history` is absent when no history is written.
- **Section:** `{ "objects": [ { "id": 1, "kind": "geo.note", "values": { "text": {"text": "Front"}, "width": {"mm": 25.0} } } ] }`, with objects in ascending id order.
- **Value forms** (each a one-key object):

| Value | JSON |
|---|---|
| `Bool(b)` | `{"bool": b}` |
| `Int(i)` | `{"int": i}` |
| `Number` dimensionless | `{"number": v}` |
| `Number` millimetres | `{"mm": v}` |
| `Number` radians | `{"rad": v}` |
| `Text(s)` | `{"text": s}` |
| `Choice(s)` | `{"choice": s}` |
| `Point(p)` | `{"point_mm": [x, y]}` |
| `Ref(Some(id))` / `Ref(None)` | `{"ref": id}` / `{"ref": null}` |
| `RefList(ids)` | `{"refs": [ids]}` |
| `Path(p)` | `{"path": "<UTF-8 text>"}` |
| `Blob(b)` | `{"blob": "<entry name>"}` |

- **History:** `{ "undo": [ENTRY, ...oldest first], "redo": [ENTRY, ...next to redo first] }`, where `ENTRY` is `{ "label": LABEL, "ops": [OP, ...] }`.
  - `LABEL` is `{ "key": "geo.add_note", "args": { "<argument name>": VALUE, ... } }`. `args` is always present, `{}` when empty, with names sorted. The file stores the key and the arguments, never rendered text, so the interface can show a reopened history in any language.
  - `OP` is one of `{"insert": OBJECT}`, `{"remove": OBJECT}` or `{"set": {"id": 1, "param": "width", "old": VALUE, "new": VALUE}}`. `OBJECT` uses the section's object form.
  - `VALUE` uses the value forms above, for label arguments as for op values. Blob arguments go to `history/blobs/` like blob op values.
  - A label argument the file cannot hold is left out of the saved label, with a `tracing::warn!` naming the key and the argument. That covers a number or point coordinate that is not finite, and a path that is not valid UTF-8. A label must never stop the user's work from being saved.
  - Gesture ids and the undo limit are not stored.
- **Reading:**
  - Parse each JSON entry into a `serde_json::Value` first. A syntax error becomes `Json` with the entry name, line and column.
  - Then convert the tree by hand, tracking an RFC 6901 JSON pointer such as `/objects/0/values/width`. A shape error becomes `Shape` or `Schema`, located by entry and pointer.
  - Objects in a known section are checked with `ParamSchema::resolve`. Missing parameters that have defaults are filled.
  - `read` returns a `History` with `DEFAULT_UNDO_LIMIT`. It is empty when the manifest has no `history`.
  - `Document::from_parts` gets `next_object_id` from the manifest.
- **Writing errors:**
  - `write` needs a catalog section for the namespace of every object's kind (`UnknownSection`).
  - It writes a `Path` value only when it is valid UTF-8 (`NonUtf8Path`, naming the object and the parameter).
  - It wraps a zip failure as `Container`, holding the zip library's own error text.
  - Reading parses a `LABEL` key with `QualifiedName::parse`; a bad key is `InvalidName` located at its pointer, so the history is discarded by Task 6's rules.
  - Shape errors use the `expected` tokens listed in the Public interface summary (`ReadErrorKind::Shape`), never prose.

- [ ] **Step 1: Pick the zip features.** Read the `zip` 9 feature list (`cargo info zip@9`). Pick `default-features = false` with the smallest feature set that gives Deflate reading and writing, and record the feature names in the task report. If no such set exists, stop and report.
- [ ] **Step 2: Write the shared fixtures** in `src/seamwright-doc/src/native/tests/mod.rs` (declare `mod round_trip;`, every item documented):
  - `sample_editor() -> Editor` on `geo_catalog()`, built by edits in this order (each label is `msg("geo.add")` unless named here):
    1. Insert a `geo.note` with `text` `"Front"` and `width` `mm(25.0)`, labelled `msg("geo.add_note").with_arg(p("text"), Value::Text("Front".into()))`.
    2. Insert a `geo.shape` with `closed` true, `count` 4, `angle` `rad(0.5)`, `scale` `number(2.0)`, `style` `"dashed"`, `origin` `(12.5, -3.0)`, `parts` `[note id]`, `source` `PathBuf::from("patterns").join("front.seamwright")` and `mesh` `Blob::new(vec![0, 1, 2, 255])`.
    3. Set the note's `anchor` to the note itself, labelled `msg("geo.anchor")`.
    4. Set the note's `width` to `mm(30.0)`, `mm(35.0)` and `mm(40.0)` in three edits that share one `GestureId`, each labelled `msg("geo.resize").with_arg(p("width"), <the new width>)`.
    5. Insert a second note, then undo it once, so the redo stack is not empty.
  - `entries_of(bytes: &[u8]) -> BTreeMap<String, Vec<u8>>` reads every zip entry.
  - `zip_of(entries: &[(&str, &[u8])]) -> Vec<u8>` writes entries in the given order.
  - `json_of(bytes: &[u8]) -> serde_json::Value`.
- [ ] **Step 3: Write the failing tests** in `src/seamwright-doc/src/native/tests/round_trip.rs`:

```rust
#[test]
fn empty_document_round_trips() {
    let bytes = native::write(&Document::new(), None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), Document::new().content());
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(loaded.warnings.is_empty());
    assert_eq!(entries_of(&bytes).keys().cloned().collect::<Vec<_>>(), vec!["manifest.json".to_owned()]);
}

#[test]
fn objects_and_every_value_kind_round_trip() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.document.content(), editor.document().content());
}

#[test]
fn history_round_trips_and_undo_works_after_load() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), editor.history().undo_len());
    assert_eq!(loaded.history.redo_len(), editor.history().redo_len());
    assert_eq!(loaded.history.undo_label(), editor.history().undo_label());
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, geo_catalog());
    assert!(!reopened.is_modified());
    let mut original = editor.clone();
    assert_eq!(reopened.redo(), Ok(true));
    assert_eq!(original.redo(), Ok(true));
    assert_eq!(reopened.document().content(), original.document().content());
    while original.undo().unwrap() {
        assert_eq!(reopened.undo(), Ok(true));
        assert_eq!(reopened.document().content(), original.document().content());
    }
}

#[test]
fn writing_twice_gives_identical_bytes() {
    let editor = sample_editor();
    let a = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    let b = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn next_object_id_survives_round_trip() {
    let editor = sample_editor();
    let highest = editor.document().next_object_id();
    let bytes = native::write(editor.document(), None, &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    let mut reopened = Editor::from_parts(loaded.document, loaded.history, geo_catalog());
    let id = reopened.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    assert!(id >= highest);
}

#[test]
fn container_layout_is_inspectable() {
    let editor = sample_editor();
    let bytes = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    let entries = entries_of(&bytes);
    assert!(entries.contains_key("sections/geo.json"));
    assert!(entries.contains_key("blobs/geo/0.bin"));
    assert!(entries.contains_key("history.json"));
    assert_eq!(entries.get("blobs/geo/0.bin").map(Vec::as_slice), Some(&[0u8, 1, 2, 255][..]));
    let manifest = json_of(&entries["manifest.json"]);
    assert_eq!(manifest["format"], "seamwright");
    assert_eq!(manifest["format_version"], 1);
    assert_eq!(manifest["sections"][0]["namespace"], "geo");
    assert_eq!(manifest["sections"][0]["version"], 1);
    let section = json_of(&entries["sections/geo.json"]);
    assert_eq!(section["objects"][0]["values"]["width"], serde_json::json!({"mm": 40.0}));
    assert_eq!(section["objects"][0]["values"]["text"], serde_json::json!({"text": "Front"}));
    assert_eq!(section["objects"][1]["values"]["origin"]["point_mm"], serde_json::json!([12.5, -3.0]));
    assert_eq!(section["objects"][1]["values"]["mesh"], serde_json::json!({"blob": "blobs/geo/0.bin"}));
    let history = json_of(&entries["history.json"]);
    assert_eq!(history["undo"][0]["label"], serde_json::json!({"key": "geo.add_note", "args": {"text": {"text": "Front"}}}));
    assert_eq!(history["undo"][1]["label"], serde_json::json!({"key": "geo.add", "args": {}}));
}

#[test]
fn label_arguments_the_file_cannot_hold_are_left_out() {
    let mut editor = Editor::new(geo_catalog());
    let label = msg("geo.resize").with_arg(p("width"), Value::mm(f64::NAN)).with_arg(p("at"), Value::Point(DVec2::new(f64::INFINITY, 0.0))).with_arg(p("source"), Value::Path(non_utf8_path())).with_arg(p("count"), Value::Int(3));
    editor.edit(&label, None, |tx| tx.insert(&note(), ParamValues::new())).unwrap();
    let bytes = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_label(), Some(&msg("geo.resize").with_arg(p("count"), Value::Int(3))));
}
```

The note's width is 40 mm because the last of the three gesture sets in `sample_editor` sets it to 40 mm.

```rust
#[test]
fn unicode_text_and_paths_round_trip() {
    let mut editor = Editor::new(geo_catalog());
    let text = "Côté devant 前身頃 \u{1F9F5}";
    editor.edit(&msg("geo.add"), None, |tx| tx.insert(&note(), ParamValues::from([(p("text"), Value::Text(text.into()))]))).unwrap();
    editor.edit(&msg("geo.add"), None, |tx| tx.insert(&shape(), ParamValues::from([(p("source"), Value::Path(PathBuf::from("Ünïcode").join("ドレス.seamwright")))]))).unwrap();
    let bytes = native::write(editor.document(), None, &geo_catalog()).unwrap();
    assert_eq!(native::read(&bytes, &geo_catalog()).unwrap().document.content(), editor.document().content());
}

#[test]
fn write_rejects_non_utf8_path() {
    let mut editor = Editor::new(geo_catalog());
    let id = editor.edit(&msg("geo.add"), None, |tx| tx.insert(&shape(), ParamValues::from([(p("source"), Value::Path(non_utf8_path()))]))).unwrap();
    assert_eq!(native::write(editor.document(), None, &geo_catalog()), Err(WriteError::NonUtf8Path { object: id, param: p("source") }));
}

#[test]
fn write_needs_a_section_for_every_object() {
    let editor = sample_editor();
    let empty = Catalog::new();
    assert!(matches!(native::write(editor.document(), None, &empty), Err(WriteError::UnknownSection(_))));
}
```

`non_utf8_path() -> PathBuf` is a fixture with two `cfg` bodies:
- `#[cfg(unix)]` uses `std::os::unix::ffi::OsStrExt::from_bytes(&[0x66, 0x80])`;
- `#[cfg(windows)]` uses `std::os::windows::ffi::OsStringExt::from_wide(&[0x66, 0xD800])`.

`src/seamwright-doc/src/file/tests.rs`:

```rust
#[test]
fn location_names_entry_position_and_pointer() {
    let at = Location { entry: Some("sections/geo.json".into()), pointer: Some("/objects/0/values/width".into()), line: None, column: None };
    assert_eq!(at.to_string(), "sections/geo.json at /objects/0/values/width");
    let syntax = Location { entry: Some("manifest.json".into()), pointer: None, line: Some(3), column: Some(7) };
    assert_eq!(syntax.to_string(), "manifest.json:3:7");
    assert_eq!(Location { entry: None, pointer: None, line: None, column: None }.to_string(), "container");
    let err = ReadError { location: at, kind: ReadErrorKind::MissingEntry };
    assert!(err.to_string().starts_with("sections/geo.json at /objects/0/values/width: "));
}
```

- [ ] **Step 4: Run** `cargo test -p seamwright-doc`. Expected: FAIL to compile.
- [ ] **Step 5: Implement** `file.rs` and the `native` modules to the layout and rules above.
  - `WriteError`, `ReadError`, `ReadErrorKind`, `LoadWarning` and `HistoryDiscardReason` derive `Debug`, `Clone` and `PartialEq`; the three error types also derive `thiserror::Error`, whose texts are log text.
  - `LoadWarning` and `HistoryDiscardReason` are declared here with every variant from the Public interface summary; Task 6 produces them.
  - Reading opens the archive from a `std::io::Cursor` over the bytes. It never touches the file system.
- [ ] **Step 6: Run** `cargo test -p seamwright-doc`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 7: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 8: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-doc` then `git commit -m "Add the native zip container with versioned manifest, sections, blobs and history" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 6: Native container: missing mods, versions, migration and hostile input

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`: `tracing = "0.1"`), `src/seamwright-doc/Cargo.toml` (add `tracing = { workspace = true }`), `src/seamwright-doc/src/native/*.rs`, `src/seamwright-doc/src/native/tests/mod.rs` (declare the three new suites and their fixtures)
- Create: `src/seamwright-doc/src/native/tests/opaque.rs`, `src/seamwright-doc/src/native/tests/versions.rs`, `src/seamwright-doc/src/native/tests/robustness.rs`

**Interfaces:**
- Consumes: Task 5's `read`, `write`, the crate-private `read_with_limits` and `ReadLimits`, and the fixtures `sample_editor`, `entries_of`, `zip_of` and `json_of`; Task 4's `History::verify`.
- Produces no new public names. It adds behaviour to `read` and `write`, and constructs the `LoadWarning`, `HistoryDiscardReason`, `ReadErrorKind::MissingMigration` and `ReadErrorKind::MigrationFailed` values Task 5 declared. Tests use the fixture `msg` from Task 4.

Behaviour this task adds:
- **Unknown namespaces.**
  - A manifest section whose namespace has no catalog section becomes an `OpaqueSection`. It keeps the exact entry bytes, the manifest version, and the bytes of each listed blob under the original names.
  - It adds `LoadWarning::OpaqueSection { namespace }` and a `tracing::debug!` naming the namespace.
  - `write` writes each opaque section back unchanged: the same entry bytes, version, blob names and blob bytes.
  - `write` returns `SectionConflict(ns)` when the catalog knows a namespace the document holds as opaque.
- **Versions.**
  - `format` must equal `FORMAT_TAG` (`WrongFormatTag`).
  - `format_version` must be 1 to `FORMAT_VERSION` (`UnsupportedFormatVersion`). Version 1 is the first and only version, so there is no container migration chain.
  - A known section stored at a version above the catalog's gives `NewerSectionVersion`, pointing at `/sections/<i>/version` in `manifest.json`.
  - A lower version runs the section's `migrate(stored_version, json)` before checking. A section with no `migrate` gives `MissingMigration { found, supported }`, and an `Err(message)` gives `MigrationFailed { message }`, both located at the section entry.
- **History rules.** Each of these discards the history, leaves the document loaded, and adds `LoadWarning::HistoryDiscarded { reason }` with the named reason:
  - an op touching a kind outside the known namespaces: `ForeignKind { kind }`, the first such kind;
  - a migrated section: `SectionMigrated { namespace }`, the first such namespace;
  - any JSON or shape error in `history.json`: `Unreadable { error }`, the located `ReadError`;
  - a failed `History::verify` against the loaded document: `Inconsistent`.
  - The checks run in the order `SectionMigrated`, `Unreadable`, `ForeignKind`, `Inconsistent`, and the first that applies is the one warning added.
  - A broken history never fails the read, because the document is the user's work.
  - A label whose key names an unregistered namespace is kept: labels are text, not data, and the interface shows the key when it has no text for it.
- **Strict checks**, each returning a located `ReadError`:
  - an entry present in the zip but not listed in the manifest (`UnlistedEntry`). A directory entry (name ends in `/`) is ignored.
  - a listed entry that is absent (`MissingEntry`).
  - a section entry not named `sections/<namespace>.json`, or a section blob not starting `blobs/<namespace>/` (`EntryNameMismatch`).
  - a blob reference in a section that is not in that section's list. A history blob reference may name any listed blob. Either failure is `BlobOutsideList`.
  - a duplicate namespace (`DuplicateSection`) or object id (`DuplicateObject`).
  - an id at or above `next_object_id` (`IdBeyondCounter`).
  - a kind whose namespace differs from its section's (`KindOutsideSection`).
  - an unregistered kind in a known section (`UnknownKind`).
- **Limits.**
  - Before reading any entry, the entry count is checked against `max_entries` (`TooManyEntries`).
  - Before reading an entry, its declared uncompressed size is checked against `max_entry_bytes` (`EntryTooLarge`).
  - Each read goes through `std::io::Read::take(max_entry_bytes + 1)`, so a header that understates the size still stops at the limit.
  - The running total is checked against `max_total_bytes` (`TotalTooLarge`).
  - JSON nesting depth is bounded by `serde_json`'s own limit, which returns an error rather than overflowing the stack.

- [ ] **Step 1: Write the fixtures** in `src/seamwright-doc/src/native/tests/mod.rs`:
  - `extra_catalog() -> Arc<Catalog>`: `geo_catalog()`'s contents plus section `extra` version 1 and kind `extra.tag`, with `name: Text { max_chars: 50 }` default `""` and `mesh: Blob` default empty.
  - `extra_editor() -> Editor`: on `extra_catalog()`, one `geo.note` and one `extra.tag` with `name` `"tag"` and `mesh` `Blob::new(vec![9, 9])`, then a set on the tag's `name`, so the history touches `extra`.
  - `geo_v2_catalog(migrate: Option<SectionMigration>) -> Arc<Catalog>`: section `geo` version 2 and kind `geo.note`, where the v1 parameter `text` is renamed `caption` (same type and default), plus `width` and `anchor` as in v1.
  - `with_entry(bytes: &[u8], name: &str, content: &[u8]) -> Vec<u8>`: rebuilds the zip with one entry replaced, or added when absent.
  - `without_entry(bytes: &[u8], name: &str) -> Vec<u8>`.
- [ ] **Step 2: Write the failing tests.** `src/seamwright-doc/src/native/tests/opaque.rs`:

```rust
#[test]
fn section_from_missing_mod_is_kept_byte_for_byte() {
    let editor = extra_editor();
    let first = native::write(editor.document(), None, &extra_catalog()).unwrap();
    let loaded = native::read(&first, &geo_catalog()).unwrap();
    assert!(loaded.warnings.contains(&LoadWarning::OpaqueSection { namespace: Namespace::new("extra").unwrap() }));
    assert_eq!(loaded.document.opaque_sections().map(|s| s.namespace().as_str().to_owned()).collect::<Vec<_>>(), vec!["extra".to_owned()]);
    let second = native::write(&loaded.document, None, &geo_catalog()).unwrap();
    let (a, b) = (entries_of(&first), entries_of(&second));
    assert_eq!(a.get("sections/extra.json"), b.get("sections/extra.json"));
    assert_eq!(a.get("blobs/extra/0.bin"), b.get("blobs/extra/0.bin"));
    assert_eq!(json_of(&b["manifest.json"])["sections"][1]["version"], 1);
    let restored = native::read(&second, &extra_catalog()).unwrap();
    assert_eq!(restored.document.content(), editor.document().content());
}

#[test]
fn history_touching_missing_mod_is_discarded_with_warning() {
    let editor = extra_editor();
    let bytes = native::write(editor.document(), Some(editor.history()), &extra_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), 0);
    let tag = KindId::parse("extra.tag").unwrap();
    assert!(loaded.warnings.contains(&LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::ForeignKind { kind: tag } }));
}

#[test]
fn known_namespace_held_as_opaque_is_a_write_conflict() {
    let editor = extra_editor();
    let bytes = native::write(editor.document(), None, &extra_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(native::write(&loaded.document, None, &extra_catalog()), Err(WriteError::SectionConflict(Namespace::new("extra").unwrap())));
}
```

`src/seamwright-doc/src/native/tests/versions.rs`. The manifest edits patch the parsed JSON from `json_of(&entries["manifest.json"])` with `serde_json` indexing, then write it back with `with_entry`.

```rust
#[test]
fn newer_format_version_is_rejected() {
    let bytes = manifest_patched(&sample_bytes(), |m| m["format_version"] = 2.into());
    let err = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::UnsupportedFormatVersion { found: 2, supported: 1 });
    assert_eq!(err.location.entry.as_deref(), Some("manifest.json"));
}

#[test]
fn newer_section_version_is_rejected() {
    let bytes = manifest_patched(&sample_bytes(), |m| m["sections"][0]["version"] = 2.into());
    let err = native::read(&bytes, &geo_catalog()).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::NewerSectionVersion { found: 2, supported: 1 });
    assert_eq!(err.location.pointer.as_deref(), Some("/sections/0/version"));
}

#[test]
fn older_section_version_runs_its_migration() {
    let rename: SectionMigration = Arc::new(|from, mut json| {
        if from != 1 { return Err(msg("geo.no_migration").with_arg(p("version"), Value::Int(i64::from(from)))); }
        for object in json["objects"].as_array_mut().into_iter().flatten() {
            if let Some(text) = object["values"].as_object_mut().and_then(|v| v.remove("text")) {
                object["values"]["caption"] = text;
            }
        }
        Ok(json)
    });
    let editor = sample_editor_notes_only();
    let bytes = native::write(editor.document(), Some(editor.history()), &geo_catalog()).unwrap();
    let loaded = native::read(&bytes, &geo_v2_catalog(Some(rename))).unwrap();
    let caption = loaded.document.objects().next().and_then(|o| o.value(&p("caption")).cloned());
    assert_eq!(caption, Some(Value::Text("Front".into())));
    let geo = Namespace::new("geo").unwrap();
    assert!(loaded.warnings.contains(&LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::SectionMigrated { namespace: geo } }));
}

#[test]
fn missing_or_failing_migration_names_the_section() {
    let bytes = native::write(sample_editor_notes_only().document(), None, &geo_catalog()).unwrap();
    let err = native::read(&bytes, &geo_v2_catalog(None)).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::MissingMigration { found: 1, supported: 2 });
    assert_eq!(err.location.entry.as_deref(), Some("sections/geo.json"));
    let failing: SectionMigration = Arc::new(|_, _| Err(msg("geo.refused")));
    let err = native::read(&bytes, &geo_v2_catalog(Some(failing))).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::MigrationFailed { message: msg("geo.refused") });
    assert_eq!(err.location.entry.as_deref(), Some("sections/geo.json"));
}
```

Fixtures used here, added to `tests/mod.rs`:
- `sample_bytes() -> Vec<u8>`: `sample_editor` written with its history.
- `sample_editor_notes_only() -> Editor`: one `geo.note` with text `"Front"`, so the v2 catalog's single kind covers it.
- `manifest_patched(bytes: &[u8], patch: impl FnOnce(&mut serde_json::Value)) -> Vec<u8>`.

`src/seamwright-doc/src/native/tests/robustness.rs`:

```rust
/// One hostile input, the error kind it must produce, and where.
struct Case { name: &'static str, bytes: Vec<u8>, kind: fn(&ReadErrorKind) -> bool, entry: Option<&'static str>, pointer: Option<&'static str> }

#[test]
fn malformed_inputs_return_located_errors() {
    let good = sample_bytes();
    let section = |patch: fn(&mut serde_json::Value)| section_patched(&good, "sections/geo.json", patch);
    let cases = vec![
        Case { name: "empty input", bytes: vec![], kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }), entry: None, pointer: None },
        Case { name: "not a zip", bytes: b"plain text".to_vec(), kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }), entry: None, pointer: None },
        Case { name: "truncated", bytes: good[..good.len() / 2].to_vec(), kind: |k| matches!(k, ReadErrorKind::NotAContainer { .. }), entry: None, pointer: None },
        Case { name: "no manifest", bytes: without_entry(&good, "manifest.json"), kind: |k| matches!(k, ReadErrorKind::MissingEntry), entry: Some("manifest.json"), pointer: None },
        Case { name: "manifest syntax", bytes: with_entry(&good, "manifest.json", b"{"), kind: |k| matches!(k, ReadErrorKind::Json { .. }), entry: Some("manifest.json"), pointer: None },
        Case { name: "wrong tag", bytes: manifest_patched(&good, |m| m["format"] = "other".into()), kind: |k| matches!(k, ReadErrorKind::WrongFormatTag { .. }), entry: Some("manifest.json"), pointer: Some("/format") },
        Case { name: "missing section", bytes: without_entry(&good, "sections/geo.json"), kind: |k| matches!(k, ReadErrorKind::MissingEntry), entry: Some("sections/geo.json"), pointer: None },
        Case { name: "renamed section", bytes: manifest_patched(&good, |m| m["sections"][0]["entry"] = "sections/other.json".into()), kind: |k| matches!(k, ReadErrorKind::EntryNameMismatch { .. }), entry: Some("manifest.json"), pointer: Some("/sections/0/entry") },
        Case { name: "wrong value type", bytes: section(|s| s["objects"][0]["values"]["width"] = serde_json::json!({"text": "x"})), kind: |k| matches!(k, ReadErrorKind::Schema(SchemaError::TypeMismatch { .. })), entry: Some("sections/geo.json"), pointer: Some("/objects/0/values/width") },
        Case { name: "null number", bytes: section(|s| s["objects"][0]["values"]["width"] = serde_json::json!({"mm": null})), kind: |k| matches!(k, ReadErrorKind::Shape { .. }), entry: Some("sections/geo.json"), pointer: Some("/objects/0/values/width/mm") },
        Case { name: "unknown kind", bytes: section(|s| s["objects"][0]["kind"] = "geo.missing".into()), kind: |k| matches!(k, ReadErrorKind::UnknownKind(_)), entry: Some("sections/geo.json"), pointer: Some("/objects/0/kind") },
        Case { name: "foreign kind", bytes: section(|s| s["objects"][0]["kind"] = "other.note".into()), kind: |k| matches!(k, ReadErrorKind::KindOutsideSection { .. }), entry: Some("sections/geo.json"), pointer: Some("/objects/0/kind") },
        Case { name: "duplicate id", bytes: section(|s| s["objects"][1]["id"] = s["objects"][0]["id"].clone()), kind: |k| matches!(k, ReadErrorKind::DuplicateObject(_)), entry: Some("sections/geo.json"), pointer: Some("/objects/1/id") },
        Case { name: "negative id", bytes: section(|s| s["objects"][0]["id"] = (-1).into()), kind: |k| matches!(k, ReadErrorKind::Shape { .. }), entry: Some("sections/geo.json"), pointer: Some("/objects/0/id") },
        Case { name: "id past counter", bytes: manifest_patched(&good, |m| m["next_object_id"] = 1.into()), kind: |k| matches!(k, ReadErrorKind::IdBeyondCounter(_)), entry: Some("sections/geo.json"), pointer: Some("/objects/0/id") },
        Case { name: "unlisted blob", bytes: section(|s| s["objects"][1]["values"]["mesh"] = serde_json::json!({"blob": "blobs/geo/9.bin"})), kind: |k| matches!(k, ReadErrorKind::BlobOutsideList), entry: Some("sections/geo.json"), pointer: Some("/objects/1/values/mesh") },
        Case { name: "stray entry", bytes: with_entry(&good, "stray.txt", b"x"), kind: |k| matches!(k, ReadErrorKind::UnlistedEntry), entry: Some("stray.txt"), pointer: None },
    ];
    for case in cases {
        let err = native::read(&case.bytes, &geo_catalog()).expect_err(case.name);
        assert!((case.kind)(&err.kind), "{}: unexpected kind {:?}", case.name, err.kind);
        assert_eq!(err.location.entry.as_deref(), case.entry, "{}", case.name);
        assert_eq!(err.location.pointer.as_deref(), case.pointer, "{}", case.name);
    }
}

#[test]
fn manifest_syntax_error_reports_line_and_column() {
    let err = native::read(&with_entry(&sample_bytes(), "manifest.json", b"{\n  \"format\": }"), &geo_catalog()).unwrap_err();
    assert_eq!((err.location.line, err.location.column.is_some()), (Some(2), true));
}

#[test]
fn broken_history_is_discarded_with_warning() {
    let bytes = with_entry(&sample_bytes(), "history.json", b"{\"undo\": 5}");
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(loaded.warnings.iter().any(|w| matches!(w, LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::Unreadable { error } } if error.location.entry.as_deref() == Some("history.json") && matches!(error.kind, ReadErrorKind::Shape { expected: "array" }))));
    let bad_key = with_entry(&sample_bytes(), "history.json", br#"{"undo": [{"label": {"key": "Not a key", "args": {}}, "ops": []}], "redo": []}"#);
    let loaded = native::read(&bad_key, &geo_catalog()).unwrap();
    assert!(loaded.warnings.iter().any(|w| matches!(w, LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::Unreadable { error } } if error.location.pointer.as_deref() == Some("/undo/0/label/key"))));
}

#[test]
fn inconsistent_history_is_discarded_on_load() {
    let ghost = serde_json::json!({"undo": [{"label": {"key": "geo.remove", "args": {}}, "ops": [{"remove": {"id": 2, "kind": "geo.note", "values": {}}}]}], "redo": []});
    let bytes = with_entry(&sample_bytes(), "history.json", &serde_json::to_vec(&ghost).unwrap());
    let loaded = native::read(&bytes, &geo_catalog()).unwrap();
    assert_eq!(loaded.history.undo_len(), 0);
    assert!(loaded.warnings.contains(&LoadWarning::HistoryDiscarded { reason: HistoryDiscardReason::Inconsistent }));
    assert_eq!(loaded.document.len(), sample_editor().document().len());
}

#[test]
fn oversized_entries_are_refused_before_reading() {
    let good = sample_bytes();
    let small = ReadLimits { max_entry_bytes: 64, ..ReadLimits::default() };
    let err = native::read_with_limits(&good, &geo_catalog(), &small).unwrap_err();
    assert_eq!(err.kind, ReadErrorKind::EntryTooLarge { limit: 64 });
    let bomb = with_entry(&good, "blobs/geo/0.bin", &vec![0u8; 8 << 20]);
    let mib = ReadLimits { max_entry_bytes: 1 << 20, ..ReadLimits::default() };
    let err = native::read_with_limits(&bomb, &geo_catalog(), &mib).unwrap_err();
    assert_eq!((err.kind, err.location.entry.as_deref()), (ReadErrorKind::EntryTooLarge { limit: 1 << 20 }, Some("blobs/geo/0.bin")));
    let few = ReadLimits { max_entries: 2, ..ReadLimits::default() };
    assert_eq!(native::read_with_limits(&good, &geo_catalog(), &few).unwrap_err().kind, ReadErrorKind::TooManyEntries { limit: 2 });
    let total = ReadLimits { max_total_bytes: 256, ..ReadLimits::default() };
    assert!(matches!(native::read_with_limits(&good, &geo_catalog(), &total).unwrap_err().kind, ReadErrorKind::TotalTooLarge { .. } | ReadErrorKind::EntryTooLarge { .. }));
}

#[test]
fn mutated_files_never_panic() {
    let good = sample_bytes();
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; state };
    let mut refused = 0;
    for _ in 0..2_000 {
        let mut bytes = good.clone();
        let len = bytes.len() as u64;
        if next() % 4 == 0 {
            bytes.truncate((next() % len) as usize);
        } else {
            for _ in 0..(1 + next() % 8) {
                let at = (next() % len) as usize;
                bytes[at] ^= (next() % 255 + 1) as u8;
            }
        }
        if native::read(&bytes, &geo_catalog()).is_err() { refused += 1; }
    }
    assert!(refused > 0);
}
```

`section_patched(bytes: &[u8], entry: &str, patch: impl FnOnce(&mut serde_json::Value)) -> Vec<u8>` is a fixture like `manifest_patched`. In `sample_editor` the shape is the second object, so `objects[1]` is the shape. The fuzz loop indexes only the test's own buffer, never parsed data.
- [ ] **Step 3: Run** `cargo test -p seamwright-doc native`. Expected: FAIL. The opaque, version, history-discard and limit paths are missing, and the cases that depend on them report wrong kinds.
- [ ] **Step 4: Implement** the behaviour listed above in the `native` modules. If a strict check from Task 5 already reports a case, keep it.
- [ ] **Step 5: Run** `cargo test -p seamwright-doc`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-doc` then `git commit -m "Keep sections of missing mods, check versions, run migrations and refuse hostile containers" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 7: Registry ids and key chords

**Files:**
- Modify: `Cargo.lock` (regenerated by cargo), `src/seamwright-cmd/Cargo.toml` (add `thiserror = { workspace = true }`; the root `Cargo.toml` already declares it), `src/seamwright-cmd/src/lib.rs`, `.claude/comment-scan-allowlist.toml` (proposed entries, Step 2)
- Create: `src/seamwright-cmd/src/ids.rs`, `src/seamwright-cmd/src/ids/tests.rs`, `src/seamwright-cmd/src/keys.rs`, `src/seamwright-cmd/src/keys/tests.rs`

**Interfaces:**
- Consumes: `seamwright_doc::{QualifiedName, Namespace, NameError}`.
- Produces: `CommandId`, `ToolId`, `PanelId`, `FormatId`, `Key`, `Modifiers`, `KeyChord` (with `normalized`), `KeyParseError` and `Platform`, as in the Public interface summary.
- Text form rules:
  - **Canonical order.** Modifiers come first, in the fixed order `Mod`, `Ctrl`, `Alt`, `Shift`, joined by `+`, then the key. `Mod` is `command` and `Ctrl` is `control`.
  - **Key names:**
    - letters `A` to `Z`;
    - digits `0` to `9` (for `Num0` to `Num9`);
    - `F` followed by the number 1 to 24 with no leading zero, written with `format!` from the number and parsed by reading the digits;
    - `Enter`, `Escape`, `Tab`, `Space`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`;
    - `Up`, `Down`, `Left`, `Right` (for the arrow keys);
    - `Minus`, `Equals`, `Plus`, `Comma`, `Period`, `Slash`, `Backslash`, `Semicolon`, `Quote`, `OpenBracket`, `CloseBracket`, `Backtick`.
  - **Parsing.** Parsing ignores ASCII case and modifier order. The modifier tokens are `Mod`, `Ctrl`, `Alt` and `Shift`; no other spelling is accepted, so each chord has one text form. The last `+`-separated token is the key. A key token that is a modifier name gives `MissingKey`. An empty last token gives `MissingKey`. A repeated modifier gives `DuplicateModifier` with the canonical name.
  - **Constructor check.** `KeyChord::new` rejects `Function(n)` outside 1 to 24 with `UnknownKey`.
  - **Normalizing.** `normalized(Platform::Windows)` and `normalized(Platform::Linux)` set `command` to `command || control` and `control` to false, because on those platforms the Control key is the main shortcut key. `normalized(Platform::MacOs)` returns the chord unchanged. `Display` never normalizes: the canonical text keeps what was written, so a keymap file round-trips on every platform.
  - **Labels on Windows and Linux.** The label of the normalized chord: modifiers print as `Ctrl+`, `Alt+`, `Shift+`, then the key name, with arrows as `Up`, `Down`, `Left`, `Right`. So `Ctrl+S` and `Mod+S` have the same label there, as they are the same keys.
  - **Labels on macOS.** Symbols in the order `⌃⌥⇧⌘` (control, alt, shift, command), then the key name, with no separators.
  - **Current platform.** `Platform::current()` uses `cfg!(target_os = "windows")` and `cfg!(target_os = "macos")`; every other target is `Linux`.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-cmd/src/ids/tests.rs`:

```rust
#[test]
fn ids_parse_qualified_names() {
    let id = CommandId::parse("seamwright.save").unwrap();
    assert_eq!(id.namespace().as_str(), "seamwright");
    assert_eq!(id.to_string(), "seamwright.save");
    assert_eq!(ToolId::parse("geo"), Err(NameError::NotQualified));
    assert!(PanelId::parse("geo.notes").is_ok());
    assert!(FormatId::parse("seamwright.native").is_ok());
}
```

`src/seamwright-cmd/src/keys/tests.rs`:

```rust
#[test]
fn chord_text_round_trips() {
    for text in ["Mod+S", "Mod+Shift+Z", "Alt+F12", "Escape", "Mod+Alt+Shift+0", "Shift+Up", "Mod+OpenBracket", "F24"] {
        assert_eq!(KeyChord::parse(text).map(|c| c.to_string()), Ok(text.to_owned()));
    }
}

#[test]
fn parse_ignores_case_and_modifier_order() {
    assert_eq!(KeyChord::parse("shift+mod+s"), KeyChord::parse("Mod+Shift+S"));
    assert_eq!(KeyChord::parse("Mod+S").map(|c| c.modifiers), Ok(Modifiers { command: true, control: false, alt: false, shift: false }));
    assert_eq!(KeyChord::parse("shift+ctrl+mod+s").map(|c| c.to_string()), Ok("Mod+Ctrl+Shift+S".to_owned()));
}

#[test]
fn single_digit_function_keys_parse_and_print_by_number() {
    assert_eq!(KeyChord::parse("F1").map(|c| c.key), Ok(Key::Function(1)));
    assert_eq!(KeyChord::new(Key::Function(9), Modifiers { command: true, ..Modifiers::default() }).map(|c| c.to_string()), Ok("Mod+F9".to_owned()));
    assert_eq!(KeyChord::parse("F0"), Err(KeyParseError::UnknownKey("F0".into())));
    assert_eq!(KeyChord::parse("F01"), Err(KeyParseError::UnknownKey("F01".into())));
}

#[test]
fn control_is_its_own_key_on_macos_and_the_main_key_elsewhere() {
    let ctrl_tab = KeyChord::parse("Ctrl+Tab").unwrap();
    let mod_tab = KeyChord::parse("Mod+Tab").unwrap();
    assert_eq!(ctrl_tab.modifiers, Modifiers { command: false, control: true, alt: false, shift: false });
    assert_eq!(ctrl_tab.to_string(), "Ctrl+Tab");
    assert_ne!(ctrl_tab, mod_tab);
    assert_eq!(ctrl_tab.normalized(Platform::MacOs), ctrl_tab);
    assert_eq!(ctrl_tab.label(Platform::MacOs), "⌃Tab");
    assert_eq!(KeyChord::parse("Mod+Ctrl+Alt+Shift+S").unwrap().label(Platform::MacOs), "⌃⌥⇧⌘S");
    for platform in [Platform::Windows, Platform::Linux] {
        assert_eq!(ctrl_tab.normalized(platform), mod_tab);
        assert_eq!(KeyChord::parse("Mod+Ctrl+Tab").unwrap().normalized(platform), mod_tab);
        assert_eq!(ctrl_tab.label(platform), "Ctrl+Tab");
        assert_eq!(mod_tab.label(platform), "Ctrl+Tab");
    }
    assert_eq!(KeyChord::parse("Ctrl+ctrl+S"), Err(KeyParseError::DuplicateModifier("Ctrl".into())));
    assert_eq!(KeyChord::parse("Control+S"), Err(KeyParseError::UnknownModifier("Control".into())));
}

#[test]
fn parse_rejects_bad_text() {
    assert_eq!(KeyChord::parse(""), Err(KeyParseError::Empty));
    assert_eq!(KeyChord::parse("Mod+"), Err(KeyParseError::MissingKey));
    assert_eq!(KeyChord::parse("Shift"), Err(KeyParseError::MissingKey));
    assert_eq!(KeyChord::parse("Hyper+S"), Err(KeyParseError::UnknownModifier("Hyper".into())));
    assert_eq!(KeyChord::parse("Mod+Mod+S"), Err(KeyParseError::DuplicateModifier("Mod".into())));
    assert_eq!(KeyChord::parse("F25"), Err(KeyParseError::UnknownKey("F25".into())));
    assert!(KeyChord::new(Key::Function(30), Modifiers::default()).is_err());
}

#[test]
fn labels_follow_platform_conventions() {
    let save_as = KeyChord::parse("Mod+Shift+S").unwrap();
    assert_eq!(save_as.label(Platform::Windows), "Ctrl+Shift+S");
    assert_eq!(save_as.label(Platform::Linux), "Ctrl+Shift+S");
    assert_eq!(save_as.label(Platform::MacOs), "⇧⌘S");
    assert_eq!(KeyChord::parse("Alt+F12").unwrap().label(Platform::MacOs), "⌥F12");
}
```

`Modifiers` derives `Default`.
- [ ] **Step 2: Propose allowlist entries for the function-key texts.** Run `pnpm lint:comments`. The test texts `F1`, `Mod+F9`, `F0` and `F01` are honest test data: they are the key names a user types. For each finding the scan reports on one of them in `src/seamwright-cmd/src/keys/tests.rs`, add a proposed entry to `.claude/comment-scan-allowlist.toml` for that file path and exact literal text, with the reason "function-key name used as key-chord test data, not a work-item reference". Use the entry layout the file already uses. Do not change the texts. Run `pnpm lint:comments` again. Expected: no finding in that file. List the entries in the task report under "Entries awaiting owner approval".
- [ ] **Step 3: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** `ids.rs` and `keys.rs`. The four id types share their parsing through `QualifiedName::parse`. Each carries its own doc comments and examples.
- [ ] **Step 5: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS. If `pnpm lint:comments` flags a literal in `keys.rs` (for example a key name in a doc example), treat it as in Step 2.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add Cargo.lock src/seamwright-cmd .claude/comment-scan-allowlist.toml` then `git commit -m "Add registry ids and portable key chords" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 8: Commands, the mod interface, the registry and the session

**Files:**
- Create: `src/seamwright-cmd/src/fixtures.rs` (test-only), `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`
- Modify: `src/seamwright-cmd/src/lib.rs` (modules, re-exports, `#[cfg(test)] mod fixtures;`)

**Interfaces:**
- Consumes:
  - `seamwright_doc::{Catalog, CatalogError, Editor, EditError, GestureId, KindSchema, LoadWarning, Message, Namespace, NameError, ParamSchema, ParamValues, QualifiedName, ReadError, SchemaError, SectionMigration, SectionSchema, Transaction, WriteError}`;
  - Task 7's ids and `KeyChord`.
- Produces:
  - `CommandDef`, `EnabledFn`, `RunFn`, `CommandError`, `CommandContext`, `Mod`, `Registrar`, `MessageDef`, `RegistryBuilder`, `Registry` and `RegistryError`;
  - `DocumentHandle`, `OpenDocument`, and the `Session` methods `new`, `registry`, `new_editor`, `add_document`, `documents`, `document`, `active`, `set_active`, `active_document`, `run` and `is_enabled`, all as in the Public interface summary.
  - `Registrar` gets `namespace`, `section`, `kind`, `command` and `message` here, and `Registry` gets `message` and `messages`. Tasks 9 and 10 add `tool`, `panel` and `format`, and the `Registry` lookups for them.
  - `CommandContext::close_active` and `CommandError::UnsavedChanges` arrive in Task 11, with the command that uses them.
  - Crate-private: `Session::active_document_mut(&mut self) -> Option<&mut OpenDocument>` and `OpenDocument::editor_mut(&mut self) -> &mut Editor`. They stay crate-private so code outside the crate edits a document only through a command.
- Behaviour:
  - **Building the registry.** `RegistryBuilder::add` validates `Mod::namespace` (`InvalidNamespace`) and rejects a namespace already added (`DuplicateMod`). It hands the mod a `Registrar` scoped to that namespace.
  - **Registrar checks.** Every id given to a `Registrar` must be in its namespace (`OutsideNamespace`). Duplicate ids give `Duplicate { what: "command", .. }`.
  - **Sections and kinds.** `section` and `kind` add to the registry's `Catalog`, and catalog errors are wrapped as `RegistryError::Catalog`.
  - **Messages.** `Registrar::message` checks that the key's namespace is the mod's (`OutsideNamespace`) and that no message has that key (`Duplicate { what: "message", .. }`). `Registrar::command` also adds `MessageDef { key: <command id's QualifiedName>, english: <label> }` through the same check, so a command and a message cannot share a key in either registration order.
  - **Build.** `build` freezes the catalog into an `Arc<Catalog>`.
  - **Running a command.** `Session::run` looks up the command (`UnknownCommand`), tests `enabled` (`Disabled`), resolves the parameters through the command schema (`Params`), and calls `run` with a `CommandContext` whose label is `Message::new(id.name().clone())`, the message keyed by the command id.
  - **One undo step per run.** When `gesture` is `None`, the context uses `GestureId::fresh()`, so several `edit_active` calls inside one run become one undo step. A given gesture is passed through, so repeated runs during a drag coalesce.
  - **Context errors.** `edit_active` and `active_editor_mut` return `NoActiveDocument` when there is no active document.
  - **Adding documents.** `add_document` assigns handles from a per-session counter that never moves back, and makes the new document active. Documents are kept in a `BTreeMap<DocumentHandle, OpenDocument>`, so `documents` iterates in handle order.
  - **Enabled check.** `is_enabled` returns false for an unknown id.
- Test fixture `src/seamwright-cmd/src/fixtures.rs`: `pub(crate) struct GeoMod;` with namespace `geo`. Its `register` adds:
  - section version 1;
  - kind `geo.note` with `text: Text { max_chars: 200 }`, default `""`;
  - command `geo.add_note`, label `"Add note"`, params `text: Text { max_chars: 200 }` default `"note"`, shortcut `Mod+Shift+N`. It inserts one note with the given text.
  - command `geo.add_two_notes`, label `"Add two notes"`. It calls `edit_active` twice, inserting one note each time.
  - command `geo.fail_after_insert`, label `"Fail"`. It inserts a note, then returns `Err(CommandError::Failed(msg("geo.refused")))` from inside the same `edit_active` closure.
  - command `geo.never`, label `"Never"`, enabled always false.
  - command `geo.set_text`, label `"Set text"`, params `note: Ref { kinds: [geo.note], optional: false }` (required) and `text: Text { max_chars: 200 }` (required). It sets the note's text.
  - message `geo.refused`, English `"The note was refused."`.
  - Helpers: `geo_session() -> Session` (a session over `Registry::from_mods([&GeoMod as &dyn Mod])` with one new active document), `cmd(&str) -> CommandId`, `pn(&str) -> ParamName`, `qn(&str) -> QualifiedName`, `msg(key: &str) -> Message` (`Message::parse(key).unwrap()`).
  - Later tasks add to this fixture.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-cmd/src/registry/tests.rs` (each test defines any extra one-off mod it needs as a documented struct in the test file):

```rust
#[test]
fn mods_register_in_order_and_resolve_by_id() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let ids: Vec<String> = registry.commands().map(|c| c.id.to_string()).collect();
    assert_eq!(ids, ["geo.add_note", "geo.add_two_notes", "geo.fail_after_insert", "geo.never", "geo.set_text"]);
    assert_eq!(registry.command(&cmd("geo.add_note")).map(|c| c.label.as_str()), Some("Add note"));
    assert_eq!(registry.namespaces().map(Namespace::as_str).collect::<Vec<_>>(), ["geo"]);
    assert!(registry.catalog().kind(&KindId::parse("geo.note").unwrap()).is_some());
}

#[test]
fn duplicate_mods_and_ids_are_rejected() {
    assert_eq!(Registry::from_mods([&GeoMod as &dyn Mod, &GeoMod]).err(), Some(RegistryError::DuplicateMod(Namespace::new("geo").unwrap())));
    assert!(matches!(Registry::from_mods([&TwiceMod as &dyn Mod]), Err(RegistryError::Duplicate { what: "command", .. })));
}

#[test]
fn a_mod_cannot_register_outside_its_namespace() {
    assert!(matches!(Registry::from_mods([&TrespassMod as &dyn Mod]), Err(RegistryError::OutsideNamespace { .. })));
}

#[test]
fn a_kind_needs_its_section_first_and_a_bad_namespace_is_refused() {
    assert!(matches!(Registry::from_mods([&KindFirstMod as &dyn Mod]), Err(RegistryError::Catalog(CatalogError::SectionMissing(_)))));
    assert!(matches!(Registry::from_mods([&BadNameMod as &dyn Mod]), Err(RegistryError::InvalidNamespace { .. })));
}

#[test]
fn messages_carry_english_text_and_every_command_label_is_one() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    assert_eq!(registry.message(&qn("geo.refused")).map(|m| m.english.as_str()), Some("The note was refused."));
    assert_eq!(registry.message(&qn("geo.add_note")).map(|m| m.english.as_str()), Some("Add note"));
    assert!(registry.message(&qn("geo.absent")).is_none());
    assert!(registry.messages().any(|m| m.key == qn("geo.set_text")));
}

#[test]
fn a_message_must_be_in_the_mod_namespace_and_unique_beside_commands() {
    assert!(matches!(Registry::from_mods([&ForeignMessageMod as &dyn Mod]), Err(RegistryError::OutsideNamespace { .. })));
    assert!(matches!(Registry::from_mods([&CommandThenMessageMod as &dyn Mod]), Err(RegistryError::Duplicate { what: "message", .. })));
    assert!(matches!(Registry::from_mods([&MessageThenCommandMod as &dyn Mod]), Err(RegistryError::Duplicate { what: "message", .. })));
}
```

The one-off mods:
- `TwiceMod` (namespace `twice`) registers `twice.a` twice.
- `TrespassMod` (namespace `mine`) registers `theirs.a`.
- `KindFirstMod` (namespace `kf`) registers kind `kf.k` before any section.
- `BadNameMod` returns namespace `"Bad-Name"`.
- `ForeignMessageMod` (namespace `fm`) registers message `other.hello`.
- `CommandThenMessageMod` (namespace `ctm`) registers command `ctm.go`, then message `ctm.go`.
- `MessageThenCommandMod` (namespace `mtc`) registers message `mtc.go`, then command `mtc.go`.

`src/seamwright-cmd/src/session/tests.rs`:

```rust
#[test]
fn run_records_one_labelled_step_that_undo_reverts() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None).unwrap();
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().len(), 1);
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.add_note")));
    s.active_document_mut().unwrap().editor_mut().undo().unwrap();
    assert_eq!(s.active_document().unwrap().editor().document().content(), original.content());
}

#[test]
fn two_edits_in_one_run_are_one_undo_step() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.run(&cmd("geo.add_two_notes"), &ParamValues::new(), None).unwrap();
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 1);
    assert_eq!(s.active_document().unwrap().editor().document().len(), 2);
    s.active_document_mut().unwrap().editor_mut().undo().unwrap();
    assert_eq!(s.active_document().unwrap().editor().document().content(), original.content());
}

#[test]
fn failed_command_leaves_the_document_unchanged() {
    let mut s = geo_session();
    assert_eq!(s.run(&cmd("geo.fail_after_insert"), &ParamValues::new(), None), Err(CommandError::Failed(msg("geo.refused"))));
    assert!(s.active_document().unwrap().editor().document().is_empty());
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 0);
}

#[test]
fn disabled_unknown_and_badly_parameterised_commands_are_refused() {
    let mut s = geo_session();
    assert_eq!(s.run(&cmd("geo.never"), &ParamValues::new(), None), Err(CommandError::Disabled(cmd("geo.never"))));
    assert!(!s.is_enabled(&cmd("geo.never")));
    assert_eq!(s.run(&cmd("geo.nothing"), &ParamValues::new(), None), Err(CommandError::UnknownCommand(cmd("geo.nothing"))));
    assert!(!s.is_enabled(&cmd("geo.nothing")));
    let extra = ParamValues::from([(pn("colour"), Value::Text("red".into()))]);
    assert!(matches!(s.run(&cmd("geo.add_note"), &extra, None), Err(CommandError::Params(SchemaError::UnknownParam { .. }))));
    assert!(matches!(s.run(&cmd("geo.set_text"), &ParamValues::new(), None), Err(CommandError::Params(SchemaError::MissingParam { .. }))));
}

#[test]
fn runs_sharing_a_gesture_coalesce_and_undo_reverts_them_together() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None).unwrap();
    let note = s.active_document().unwrap().editor().document().objects().next().unwrap().id();
    let before = s.active_document().unwrap().editor().document().clone();
    let g = GestureId::fresh();
    for text in ["a", "ab", "abc"] {
        let params = ParamValues::from([(pn("note"), Value::Ref(Some(note))), (pn("text"), Value::Text(text.into()))]);
        s.run(&cmd("geo.set_text"), &params, Some(g)).unwrap();
    }
    assert_eq!(s.active_document().unwrap().editor().history().undo_len(), 2);
    s.active_document_mut().unwrap().editor_mut().undo().unwrap();
    assert_eq!(s.active_document().unwrap().editor().document().content(), before.content());
}

#[test]
fn documents_are_tracked_and_the_newest_is_active() {
    let mut s = Session::new(Arc::new(Registry::from_mods([&GeoMod as &dyn Mod]).unwrap()));
    assert_eq!(s.run(&cmd("geo.add_note"), &ParamValues::new(), None), Err(CommandError::NoActiveDocument));
    let first = s.add_document(s.new_editor(), None, Vec::new());
    let second = s.add_document(s.new_editor(), None, Vec::new());
    assert!(second > first);
    assert_eq!(s.active(), Some(second));
    assert!(s.set_active(first));
    assert_eq!(s.documents().map(|(h, _)| h).collect::<Vec<_>>(), vec![first, second]);
}
```

- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `command.rs`, `registry.rs` and `session.rs` to the Interfaces block.
  - `CommandDef` implements `Clone`, and implements `Debug` by hand (id and label), because it holds closures. `MessageDef` derives `Debug`, `Clone` and `PartialEq`.
  - The registry keeps each table, messages included, in a `Vec` in registration order, with a `BTreeMap` index by id or key.
  - `Session::run` clones the `Arc` of the command's closures before building the `CommandContext`, so the context can borrow the session mutably.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add src/seamwright-cmd` then `git commit -m "Add the command registry, the mod interface and the session" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 9: Tools

**Files:**
- Modify: `Cargo.lock` (regenerated by cargo), `src/seamwright-cmd/Cargo.toml` (add `glam = { workspace = true }`; the root `Cargo.toml` already declares it), `src/seamwright-cmd/src/lib.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/fixtures.rs`
- Create: `src/seamwright-cmd/src/tool.rs`, `src/seamwright-cmd/src/tool/tests.rs`

**Interfaces:**
- Consumes: Task 8's `Registry`, `Registrar` (with `message`), `MessageDef`, `Session`, `CommandError`, `GeoMod` and the fixture `msg`; `seamwright_doc::{Document, KindId, Message, ObjectId, ParamName, ParamValues, Value}`; `glam::DVec2`.
- Produces:
  - the Tools items of the Public interface summary;
  - `Registrar::tool`, `Registry::tool` and `Registry::tools`;
  - the `Session` methods `start_tool`, `active_tool`, `tool_prompt`, `tool_preview`, `tool_input` and `cancel_tool`.
- Behaviour:
  - **Registry checks.** `Registrar::tool` checks the tool id's namespace and rejects duplicates. `RegistryBuilder::build` returns `ToolCommandMissing` when a tool's `command` is not registered by any mod, which lets one mod's tool issue another mod's command.
  - **Starting.** `start_tool` needs an active document (`NoActiveDocument`) and a known tool (`UnknownTool`). It resolves the options through `ToolDef::options` (`Options`), calls `create`, and replaces any active tool.
  - **Input.** `tool_input` returns `NoActiveTool` when none is active. It checks the input against `prompt().accepts` before forwarding: `Point` needs `PickKind::Point`, `Object(id)` needs a `PickKind::Object` whose kinds are empty or contain the object's kind, `Value { name }` needs a matching `PickKind::Value`, and `Confirm` needs `PickKind::Confirm`. A failed check returns `UnexpectedInput` and keeps the tool and its state.
  - **Finishing.** On `ToolStep::Finish(params)`, the tool ends and the session runs the tool's `command` with those params, with `gesture` `None`. The result maps to `Ok(ToolProgress::Finished)`, or to `Err(ToolError::Command(e))` with the tool still ended.
  - **Errors from the tool.** An `Err` from `Tool::input` keeps the tool active.
  - **Prompt and preview.** `tool_preview` and `tool_prompt` return `None` when no tool is active.
- Fixture additions to `GeoMod`:
  - kind `geo.segment`, with required `from: Point` and `to: Point`;
  - command `geo.add_segment`, label `"Add segment"`, with required params `from` and `to`, which inserts one segment;
  - tool `geo.segment`, label `"Segment"`, command `geo.add_segment`, options `closed: Bool` default `false`.
  - messages `geo.pick_start` (English `"Pick the start point"`) and `geo.pick_end` (English `"Pick the end point"`).
  - The tool type `SegmentTool` holds `first: Option<DVec2>`.
    - Prompt: `msg("geo.pick_start")` (accepts `[Point]`) before the first pick, then `msg("geo.pick_end")` (accepts `[Point]`).
    - Preview: empty before the first pick; afterwards a `Polyline { points: [first, cursor], closed: false }`.
    - Input: the second `Point` returns `Finish({from, to})`.

- [ ] **Step 1: Write the failing tests** in `src/seamwright-cmd/src/tool/tests.rs`:

```rust
#[test]
fn tool_asks_for_picks_in_order_and_issues_one_command() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new()).unwrap();
    assert_eq!(s.tool_prompt().map(|p| p.message), Some(msg("geo.pick_start")));
    assert_eq!(s.tool_preview(DVec2::new(1.0, 1.0)).map(|p| p.shapes.len()), Some(0));
    assert_eq!(s.tool_input(ToolInput::Point(DVec2::new(0.0, 0.0))), Ok(ToolProgress::Continue));
    assert_eq!(s.tool_prompt().map(|p| p.message), Some(msg("geo.pick_end")));
    assert_eq!(s.tool_preview(DVec2::new(5.0, 0.0)).map(|p| p.shapes), Some(vec![PreviewShape::Polyline { points: vec![DVec2::ZERO, DVec2::new(5.0, 0.0)], closed: false }]));
    assert_eq!(s.tool_input(ToolInput::Point(DVec2::new(10.0, 0.0))), Ok(ToolProgress::Finished));
    assert_eq!(s.active_tool(), None);
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().len(), 1);
    assert_eq!(editor.history().undo_len(), 1);
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.add_segment")));
    s.active_document_mut().unwrap().editor_mut().undo().unwrap();
    assert_eq!(s.active_document().unwrap().editor().document().content(), original.content());
}

#[test]
fn wrong_input_is_refused_and_the_tool_keeps_its_state() {
    let mut s = geo_session();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    assert_eq!(s.tool_input(ToolInput::Confirm), Err(ToolError::UnexpectedInput));
    assert_eq!(s.tool_prompt().map(|p| p.message), Some(msg("geo.pick_end")));
}

#[test]
fn cancel_ends_the_tool_without_changes() {
    let mut s = geo_session();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    assert!(s.cancel_tool());
    assert!(!s.cancel_tool());
    assert_eq!(s.tool_input(ToolInput::Point(DVec2::ZERO)), Err(ToolError::NoActiveTool));
    assert!(s.active_document().unwrap().editor().document().is_empty());
}

#[test]
fn starting_checks_options_document_and_id() {
    let mut s = geo_session();
    let tool = ToolId::parse("geo.segment").unwrap();
    let bad = ParamValues::from([(pn("closed"), Value::Int(1))]);
    assert!(matches!(s.start_tool(&tool, &bad), Err(ToolError::Options(SchemaError::TypeMismatch { .. }))));
    assert_eq!(s.start_tool(&ToolId::parse("geo.nothing").unwrap(), &ParamValues::new()), Err(ToolError::UnknownTool(ToolId::parse("geo.nothing").unwrap())));
    let mut empty = Session::new(Arc::new(Registry::from_mods([&GeoMod as &dyn Mod]).unwrap()));
    assert_eq!(empty.start_tool(&tool, &ParamValues::new()), Err(ToolError::NoActiveDocument));
}

#[test]
fn a_tool_whose_command_is_missing_fails_the_registry_build() {
    assert!(matches!(Registry::from_mods([&OrphanToolMod as &dyn Mod]), Err(RegistryError::ToolCommandMissing { .. })));
}
```

`OrphanToolMod` (namespace `orphan`) registers tool `orphan.t`, whose command `orphan.none` is never registered. `ToolError`, `ToolProgress` and `PreviewShape` derive `PartialEq`.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `tool.rs` and the registry and session additions. `ToolDef` implements `Clone`, and implements `Debug` by hand.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add Cargo.lock src/seamwright-cmd` then `git commit -m "Add interactive tools that end by issuing one command" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 10: Keymap, panels, file formats and command status

**Files:**
- Modify: `Cargo.lock` (regenerated by cargo), `src/seamwright-cmd/Cargo.toml` (add `tracing = { workspace = true }`; the root `Cargo.toml` already declares it), `src/seamwright-cmd/src/lib.rs`, `src/seamwright-cmd/src/registry.rs`, `src/seamwright-cmd/src/registry/tests.rs`, `src/seamwright-cmd/src/session.rs`, `src/seamwright-cmd/src/session/tests.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/fixtures.rs`
- Create: `src/seamwright-cmd/src/keymap.rs`, `src/seamwright-cmd/src/keymap/tests.rs`, `src/seamwright-cmd/src/panel.rs`, `src/seamwright-cmd/src/format.rs`

**Interfaces:**
- Consumes:
  - Tasks 7 to 9;
  - `seamwright_doc::{Catalog, Document, History, Loaded, Location, Message, ObjectId, ReadError, ReadErrorKind, WriteError}`.
- Produces:
  - the Panels and formats, Keymap and `CommandStatus` items of the Public interface summary;
  - `Registrar::panel` and `Registrar::format`;
  - `Registry::panel`, `panels`, `format`, `formats` and `format_for_path`;
  - the `Session` methods `keymap`, `keymap_mut`, `keymap_conflicts`, `command_statuses` and `panel_content`.
- Behaviour:
  - **One platform per keymap.** A `Keymap` holds the `Platform` it was built for. `bind`, `unbind` and `lookup` normalize the given chord with `KeyChord::normalized(platform)` first, and every stored chord is normalized. On Windows and Linux `Ctrl+S` and `Mod+S` are therefore one binding, and on macOS they are two.
  - **Keymap from the registry.** `Keymap::from_registry(&registry, platform)` binds every command's normalized default shortcut in registration order, then every tool's. A chord already bound keeps its first action and records a `KeymapConflict` holding the normalized chord.
  - **Keymap in the session.** `Session::new` builds the keymap for `Platform::current()`, stores the conflicts, and logs each one with `tracing::warn!` naming the chord and both actions.
  - **Keymap edits.** `bind` replaces and returns the displaced action. `chords_for` returns normalized chords sorted by `Ord`.
  - **Command status.** `command_statuses` lists every registered command in registration order. `shortcut` is the command's normalized default shortcut when the keymap still binds it to that command, otherwise the first of `chords_for`, otherwise `None`. `enabled` is `is_enabled`. `label` is the command's registered English label, which the interface uses only as the fallback for the command's catalogue key.
  - **Formats.** `Registrar::format` rejects a definition with no extensions (`InvalidFormat` with reason `no_extensions`), an extension that is not lowercase ASCII letters and digits (`invalid_extension`), or neither a reader nor a writer (`no_codec`). It also rejects duplicate ids.
  - **Format lookup.** `format_for_path` lowercases the path's extension. It returns the first registered format that lists it and has a reader (`Read`) or a writer (`Write`). It returns `None` for a path with no extension.
  - **Panels.** `panel_content` calls the panel's `build` with the session, and returns `None` for an unknown id.
- Fixture additions:
  - `GeoMod` registers message `geo.notes_heading` (English `"Notes"`) and panel `geo.notes` (label `"Notes"`, `DockSide::Right`). The panel builds `Heading(msg("geo.notes_heading"))` followed by one `Properties { object }` per `geo.note` in the active document.
  - `GeoMod` registers message `geo.unsupported` (English `"This file is not supported."`) and format `geo.read_only` (label `"Geo text"`, extensions `["geotxt"]`), with a reader that returns `ReadError { location: Location { entry: None, pointer: None, line: None, column: None }, kind: ReadErrorKind::Malformed { message: msg("geo.unsupported") } }` and no writer.
  - `pub(crate) struct ClashMod;` (namespace `clash`) registers command `clash.add`, label `"Clash add"`, shortcut `Mod+Shift+N`.

- [ ] **Step 1: Write the failing tests.** `src/seamwright-cmd/src/keymap/tests.rs`:

```rust
#[test]
fn defaults_come_from_registered_shortcuts() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let (keymap, conflicts) = Keymap::from_registry(&registry, Platform::current());
    let chord = KeyChord::parse("Mod+Shift+N").unwrap();
    assert_eq!(keymap.lookup(&chord), Some(&Action::Command(cmd("geo.add_note"))));
    assert!(conflicts.is_empty());
    assert_eq!(keymap.platform(), Platform::current());
}

#[test]
fn conflicting_defaults_keep_the_first_and_are_reported() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod, &ClashMod]).unwrap();
    let (keymap, conflicts) = Keymap::from_registry(&registry, Platform::current());
    let chord = KeyChord::parse("Mod+Shift+N").unwrap();
    assert_eq!(keymap.lookup(&chord), Some(&Action::Command(cmd("geo.add_note"))));
    assert_eq!(conflicts, vec![KeymapConflict { chord, kept: Action::Command(cmd("geo.add_note")), dropped: Action::Command(cmd("clash.add")) }]);
}

#[test]
fn bind_and_unbind_override_defaults() {
    let mut keymap = Keymap::default();
    let chord = KeyChord::parse("Mod+K").unwrap();
    assert_eq!(keymap.bind(chord, Action::Command(cmd("geo.add_note"))), None);
    assert_eq!(keymap.bind(chord, Action::Command(cmd("geo.never"))), Some(Action::Command(cmd("geo.add_note"))));
    assert_eq!(keymap.chords_for(&Action::Command(cmd("geo.never"))), vec![chord]);
    assert_eq!(keymap.unbind(&chord), Some(Action::Command(cmd("geo.never"))));
    assert_eq!(keymap.lookup(&chord), None);
}

#[test]
fn control_chords_are_one_binding_with_command_chords_on_windows_and_linux() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod, &ControlMod]).unwrap();
    let ctrl = KeyChord::parse("Ctrl+Shift+N").unwrap();
    let command = KeyChord::parse("Mod+Shift+N").unwrap();
    let (mac, mac_conflicts) = Keymap::from_registry(&registry, Platform::MacOs);
    assert!(mac_conflicts.is_empty());
    assert_eq!(mac.lookup(&ctrl), Some(&Action::Command(cmd("control.add"))));
    assert_eq!(mac.lookup(&command), Some(&Action::Command(cmd("geo.add_note"))));
    for platform in [Platform::Windows, Platform::Linux] {
        let (keymap, conflicts) = Keymap::from_registry(&registry, platform);
        assert_eq!(conflicts, vec![KeymapConflict { chord: command, kept: Action::Command(cmd("geo.add_note")), dropped: Action::Command(cmd("control.add")) }]);
        assert_eq!(keymap.lookup(&ctrl), Some(&Action::Command(cmd("geo.add_note"))));
        assert_eq!(keymap.chords_for(&Action::Command(cmd("geo.add_note"))), vec![command]);
        let mut edited = keymap.clone();
        assert_eq!(edited.unbind(&ctrl), Some(Action::Command(cmd("geo.add_note"))));
        assert_eq!(edited.lookup(&command), None);
    }
}
```

`ControlMod` is a documented one-off mod in this test file (namespace `control`) that registers command `control.add`, label `"Control add"`, shortcut `Ctrl+Shift+N`. `KeymapConflict` derives `PartialEq`, and `Keymap` derives `Clone`. Add to `src/seamwright-cmd/src/session/tests.rs`:

```rust
#[test]
fn command_statuses_list_label_shortcut_and_enabled_state() {
    let mut s = geo_session();
    let statuses = s.command_statuses();
    let add = statuses.iter().find(|c| c.id == cmd("geo.add_note")).unwrap();
    assert_eq!((add.label.as_str(), add.shortcut, add.enabled), ("Add note", Some(KeyChord::parse("Mod+Shift+N").unwrap()), true));
    assert!(!statuses.iter().find(|c| c.id == cmd("geo.never")).unwrap().enabled);
    s.keymap_mut().unbind(&KeyChord::parse("Mod+Shift+N").unwrap());
    assert_eq!(s.command_statuses().iter().find(|c| c.id == cmd("geo.add_note")).unwrap().shortcut, None);
}

#[test]
fn session_reports_keymap_conflicts() {
    let s = Session::new(Arc::new(Registry::from_mods([&GeoMod as &dyn Mod, &ClashMod]).unwrap()));
    assert_eq!(s.keymap_conflicts().len(), 1);
}

#[test]
fn panel_content_is_built_from_the_session() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None).unwrap();
    let note = s.active_document().unwrap().editor().document().objects().next().unwrap().id();
    let content = s.panel_content(&PanelId::parse("geo.notes").unwrap()).unwrap();
    assert_eq!(content.items, vec![PanelItem::Heading(msg("geo.notes_heading")), PanelItem::Properties { object: note }]);
    assert!(s.panel_content(&PanelId::parse("geo.none").unwrap()).is_none());
}
```

Add to `src/seamwright-cmd/src/registry/tests.rs`:

```rust
#[test]
fn format_lookup_ignores_extension_case_and_respects_direction() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let path = std::path::Path::new("drafts").join("front.GEOTXT");
    assert_eq!(registry.format_for_path(&path, FormatDirection::Read).map(|f| f.id.to_string()), Some("geo.read_only".to_owned()));
    assert!(registry.format_for_path(&path, FormatDirection::Write).is_none());
    assert!(registry.format_for_path(std::path::Path::new("front"), FormatDirection::Read).is_none());
}

#[test]
fn invalid_format_definitions_are_rejected() {
    assert!(matches!(Registry::from_mods([&NoExtensionFormatMod as &dyn Mod]), Err(RegistryError::InvalidFormat { reason: "no_extensions", .. })));
    assert!(matches!(Registry::from_mods([&DottedExtensionFormatMod as &dyn Mod]), Err(RegistryError::InvalidFormat { reason: "invalid_extension", .. })));
    assert!(matches!(Registry::from_mods([&NoCodecFormatMod as &dyn Mod]), Err(RegistryError::InvalidFormat { reason: "no_codec", .. })));
}
```

Three one-off mods, each registering one format with a reader unless named otherwise:
- `NoExtensionFormatMod`: extensions `[]`.
- `DottedExtensionFormatMod`: extensions `[".geo"]`.
- `NoCodecFormatMod`: extensions `["geo"]`, no reader and no writer.

`PanelItem` derives `PartialEq`.
- [ ] **Step 2: Run** `cargo test -p seamwright-cmd`. Expected: FAIL to compile.
- [ ] **Step 3: Implement** `keymap.rs`, `panel.rs`, `format.rs` and the registry and session additions. `PanelDef` and `FormatDef` implement `Clone`, and implement `Debug` by hand.
- [ ] **Step 4: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add Cargo.lock src/seamwright-cmd` then `git commit -m "Add the keymap, panel descriptors, file format registration and command status" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 11: Built-in document mod: new, open, save, save as, close, undo, redo, and the native format

Every built-in feature registers through `Mod`. This mod is the first, and it registers the native format through the same `Registrar::format` that an exchange-format mod will use.

**Files:**
- Create: `src/seamwright-cmd/src/builtin/mod.rs`, `src/seamwright-cmd/src/builtin/document.rs`, `src/seamwright-cmd/src/builtin/document/tests.rs`
- Modify: `Cargo.toml` (`[workspace.dependencies]`: `trash`), `src/seamwright-cmd/Cargo.toml` (add `trash = { workspace = true }`), `Cargo.lock`, `src/seamwright-cmd/src/lib.rs` (`pub mod builtin;`), `src/seamwright-cmd/src/command.rs` (`CommandError::UnsavedChanges`), `src/seamwright-cmd/src/session.rs` (`CommandContext::close_active`), `src/seamwright-cmd/src/fixtures.rs` (`scratch_dir`)

**Interfaces:**
- Consumes:
  - Tasks 8 to 10, including `Session::cancel_tool` from Task 9 and the fixtures `GeoMod`, `msg`, `pn`;
  - `seamwright_doc::native::{read, write, FILE_EXTENSION}`, `seamwright_doc::{Editor, LoadWarning, ParamDef, ParamSchema, ParamType, Value}`.
- Produces:
  - the Built-in mods items of the Public interface summary. `builtin_mods()` returns `vec![Box::new(DocumentMod)]`. `builtin_registry()` returns `Registry::from_mods` over those mods.
  - `CommandError::UnsavedChanges` and `CommandContext::close_active(&mut self) -> Result<(), CommandError>`, as in the Public interface summary.
  - The crate-private fixture `scratch_dir() -> PathBuf` in `src/seamwright-cmd/src/fixtures.rs`, to the Test scratch folders rule in Global Constraints, with the crate name `seamwright-cmd`. Later test files in this crate reuse it.

The seven commands and the format, all in namespace `seamwright`, registered in this order:

| Id | Label | Default shortcut | Params | Enabled when | Run |
|---|---|---|---|---|---|
| `seamwright.new` | `New` | `Mod+N` | none | always | `add_document(session.new_editor(), None, vec![])` |
| `seamwright.open` | `Open…` | `Mod+O` | `path`: `FilePath { save: false, extensions: ["seamwright"] }`, required | always | read and add as the active document |
| `seamwright.save` | `Save` | `Mod+S` | none | an active document exists | write to the document's path. With no path, `CommandError::NoPath`; the shell answers it by running `seamwright.save_as` |
| `seamwright.save_as` | `Save As…` | `Mod+Shift+S` | `path`: `FilePath { save: true, extensions: ["seamwright"] }`, required | an active document exists | write to `path`, then set it as the document's path |
| `seamwright.close` | `Close` | `Mod+W` | `discard`: `Bool`, label `Discard changes`, default `false` | an active document exists | see Close below |
| `seamwright.undo` | `Undo` | `Mod+Z` | none | the active document can undo | `active_editor_mut()?.undo()` |
| `seamwright.redo` | `Redo` | `Mod+Shift+Z` | none | the active document can redo | `active_editor_mut()?.redo()` |

Format `seamwright.native`: label `Seamwright document`, extensions `[FILE_EXTENSION]`, reader `native::read`, writer `native::write`.

The labels in this table are the English fallback texts; registering each command also registers its label as the message keyed by its id (Task 8), which is the undo label of any run that edits a document. `DocumentMod` composes no other user-visible text, so it registers no further messages.

- **Close:**
  - When the active document `is_modified()` and `discard` is false, the command returns `CommandError::UnsavedChanges` and changes nothing. The interface asks the user, then runs `seamwright.save` or `seamwright.save_as` and closes, or runs `seamwright.close` again with `discard` true.
  - Otherwise it calls `CommandContext::close_active`.
  - `close_active` removes the active document with its editor, history, path, load warnings and any other state kept on its `OpenDocument`. It cancels a running tool, because tools act on the active document. The new active document is the open document with the smallest handle above the closed one, else the one with the largest handle below it, else none.
  - The closed handle is never reused: `document(closed)` returns `None`, `set_active(closed)` returns false, and the next `add_document` returns a larger handle.
  - Closing adds no undo entry to any document. The closed document's history goes with it.

- **Open:**
  - The format comes from `registry.format_for_path(path, Read)` (`NoFormat`).
  - The file is read with `std::fs::read` (`Io { path, message }`) and parsed by the format's reader (`Read { path, error }`).
  - The document is added with `Editor::from_parts(loaded.document, loaded.history, catalog)` and `loaded.warnings`. Each warning is logged with `tracing::warn!`.
- **Save and save as:**
  - The format comes from `format_for_path(path, Write)` (`NoFormat`). The writer gets the document, `Some(history)` and the catalog (`Write { path, error }`).
  - The bytes go to `<file name>.tmp` in the same folder, built with `path.with_file_name(...)`. Then `std::fs::rename` moves it over the target (`Io`), and then `mark_saved` runs.
  - When writing or renaming fails, the document stays modified and the previous file is untouched. If the temporary file then exists (checked with `std::fs::symlink_metadata`), it is moved to the recycle bin through the private function `recycle(path: &Path)`. A failure to recycle is logged with `tracing::warn!` naming the path and does not change the returned error, because the save error is what the user must see.
  - `recycle` has two `cfg` bodies. `#[cfg(target_os = "macos")]` uses a `trash::TrashContext` with the `NsFileManager` delete method (set through `trash::macos::TrashContextExtMacos`), because the crate's default Finder method needs an automation permission that a headless run lacks. `#[cfg(not(target_os = "macos"))]` uses `trash::delete`.
  - Neither command adds an undo entry. The history is kept in memory and written into the file, so undo works after reopening.

- [ ] **Step 1: Add the recycle-bin crate.** Run `cargo info trash` and read the current major version. Add `trash = "<major>"` under `[workspace.dependencies]` in the root `Cargo.toml` and `trash = { workspace = true }` to `src/seamwright-cmd/Cargo.toml`. Then run `cargo tree -p seamwright-cmd -e normal` and check that no crate in it is egui, eframe or a windowing crate. Confirm in the crate's documentation for that version that `trash::macos::DeleteMethod::NsFileManager` and `TrashContextExtMacos::set_delete_method` exist; if they do not, stop and report. Record the version and the two confirmations in the task report.
- [ ] **Step 2: Write the failing tests** in `src/seamwright-cmd/src/builtin/document/tests.rs`. The fixtures in this file (documented) are:
  - `session_with_note() -> (Session, Document, Document)`: a session over `Registry::from_mods([&DocumentMod as &dyn Mod, &GeoMod])`. It runs `seamwright.new`, captures the empty document, runs `geo.add_note`, and returns the session plus the documents before and after the edit.
  - `run(s: &mut Session, id: &str, params: ParamValues) -> Result<(), CommandError>`.
  - `path_param(p: &Path) -> ParamValues`.
  - `discard(yes: bool) -> ParamValues` (the `discard` parameter).
  - `content(s: &Session) -> Document` (a clone of the active document).
  - Scratch folders come from `crate::fixtures::scratch_dir()`.

```rust
#[test]
fn every_document_command_and_the_native_format_register_through_the_mod() {
    let registry = builtin_registry().unwrap();
    let ids: Vec<String> = registry.commands().map(|c| c.id.to_string()).collect();
    assert_eq!(ids, [CMD_NEW, CMD_OPEN, CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE, CMD_UNDO, CMD_REDO]);
    assert!(registry.format(&FormatId::parse(FORMAT_NATIVE).unwrap()).is_some());
    assert_eq!(registry.namespaces().map(Namespace::as_str).collect::<Vec<_>>(), ["seamwright"]);
    let keys: Vec<String> = registry.messages().map(|m| m.key.to_string()).collect();
    assert_eq!(keys, [CMD_NEW, CMD_OPEN, CMD_SAVE, CMD_SAVE_AS, CMD_CLOSE, CMD_UNDO, CMD_REDO]);
    assert_eq!(registry.message(&QualifiedName::parse(CMD_CLOSE).unwrap()).map(|m| m.english.as_str()), Some("Close"));
}

#[test]
fn undo_and_redo_commands_follow_the_history() {
    let (mut s, before, after) = session_with_note();
    assert!(!s.is_enabled(&CommandId::parse(CMD_REDO).unwrap()));
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    assert!(!s.is_enabled(&CommandId::parse(CMD_UNDO).unwrap()));
    run(&mut s, CMD_REDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn new_adds_an_empty_active_document_and_leaves_the_other_untouched() {
    let (mut s, before, after) = session_with_note();
    let first = s.active().unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    assert_ne!(s.active(), Some(first));
    assert!(content(&s).is_empty());
    assert!(!s.is_enabled(&CommandId::parse(CMD_UNDO).unwrap()));
    assert_eq!(s.document(first).unwrap().editor().document().content(), after.content());
    s.set_active(first);
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn save_as_writes_sets_the_path_and_adds_no_undo_step() {
    let (mut s, before, after) = session_with_note();
    let path = scratch_dir().join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    assert!(path.is_file());
    assert_eq!(s.active_document().unwrap().path(), Some(path.as_path()));
    assert!(!s.active_document().unwrap().editor().is_modified());
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    assert!(s.active_document().unwrap().editor().is_modified());
}

#[test]
fn save_writes_to_the_existing_path_and_needs_one() {
    let (mut s, before, _) = session_with_note();
    assert_eq!(run(&mut s, CMD_SAVE, ParamValues::new()), Err(CommandError::NoPath));
    let path = scratch_dir().join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    run(&mut s, "geo.add_note", ParamValues::new()).unwrap();
    run(&mut s, CMD_SAVE, ParamValues::new()).unwrap();
    assert!(!s.active_document().unwrap().editor().is_modified());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn open_restores_the_document_and_its_history() {
    let (mut s, before, after) = session_with_note();
    let path = scratch_dir().join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    run(&mut s, CMD_OPEN, path_param(&path)).unwrap();
    assert_eq!(s.documents().count(), 2);
    assert_eq!(content(&s).content(), after.content());
    assert_eq!(s.active_document().unwrap().path(), Some(path.as_path()));
    assert!(!s.active_document().unwrap().editor().is_modified());
    assert!(s.active_document().unwrap().load_warnings().is_empty());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
    run(&mut s, CMD_REDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), after.content());
}

#[test]
fn open_reports_a_missing_file_an_unknown_extension_and_a_damaged_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    assert!(matches!(run(&mut s, CMD_OPEN, path_param(&dir.join("absent.seamwright"))), Err(CommandError::Io { .. })));
    assert!(matches!(run(&mut s, CMD_OPEN, path_param(&dir.join("notes.txt"))), Err(CommandError::NoFormat { .. })));
    let damaged = dir.join("damaged.seamwright");
    std::fs::write(&damaged, b"not a container").unwrap();
    assert!(matches!(run(&mut s, CMD_OPEN, path_param(&damaged)), Err(CommandError::Read { .. })));
    assert_eq!(s.documents().count(), 1);
}

#[test]
fn failed_save_keeps_the_previous_state() {
    let (mut s, _, after) = session_with_note();
    let dir = scratch_dir();
    let occupied = dir.join("taken.seamwright");
    std::fs::create_dir_all(&occupied).unwrap();
    assert!(matches!(run(&mut s, CMD_SAVE_AS, path_param(&occupied)), Err(CommandError::Io { .. })));
    assert!(occupied.is_dir());
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_eq!(s.active_document().unwrap().path(), None);
    let path = dir.join("front.seamwright");
    run(&mut s, CMD_SAVE_AS, path_param(&path)).unwrap();
    let saved = std::fs::read(&path).unwrap();
    run(&mut s, "geo.add_note", ParamValues::new()).unwrap();
    let missing_parent = dir.join("absent").join("front.seamwright");
    assert!(matches!(run(&mut s, CMD_SAVE_AS, path_param(&missing_parent)), Err(CommandError::Io { .. })));
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    assert!(s.active_document().unwrap().editor().is_modified());
    assert_ne!(content(&s).content(), after.content());
}

#[test]
fn save_leaves_no_temporary_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    run(&mut s, CMD_SAVE_AS, path_param(&dir.join("front.seamwright"))).unwrap();
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["front.seamwright"]);
}

#[test]
fn failed_save_leaves_no_temporary_file() {
    let (mut s, _, _) = session_with_note();
    let dir = scratch_dir();
    let occupied = dir.join("taken.seamwright");
    std::fs::create_dir_all(&occupied).unwrap();
    assert!(matches!(run(&mut s, CMD_SAVE_AS, path_param(&occupied)), Err(CommandError::Io { .. })));
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["taken.seamwright"]);
}

#[test]
fn close_refuses_unsaved_changes_until_told_to_discard_and_closes_the_last_document() {
    let (mut s, _, after) = session_with_note();
    let handle = s.active().unwrap();
    assert_eq!(run(&mut s, CMD_CLOSE, ParamValues::new()), Err(CommandError::UnsavedChanges));
    assert_eq!(s.active(), Some(handle));
    assert_eq!(content(&s).content(), after.content());
    assert!(s.active_document().unwrap().editor().can_undo());
    run(&mut s, CMD_CLOSE, discard(true)).unwrap();
    assert_eq!(s.documents().count(), 0);
    assert_eq!(s.active(), None);
    assert!(s.document(handle).is_none());
    assert!(!s.set_active(handle));
    assert!(!s.is_enabled(&CommandId::parse(CMD_CLOSE).unwrap()));
    assert_eq!(run(&mut s, CMD_UNDO, ParamValues::new()), Err(CommandError::Disabled(CommandId::parse(CMD_UNDO).unwrap())));
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    assert!(s.active().unwrap() > handle);
}

#[test]
fn close_activates_the_next_document_and_leaves_the_others_untouched() {
    let (mut s, before, after) = session_with_note();
    let first = s.active().unwrap();
    run(&mut s, CMD_SAVE_AS, path_param(&scratch_dir().join("front.seamwright"))).unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    let second = s.active().unwrap();
    run(&mut s, CMD_NEW, ParamValues::new()).unwrap();
    let third = s.active().unwrap();
    assert!(s.set_active(second));
    run(&mut s, CMD_CLOSE, ParamValues::new()).unwrap();
    assert_eq!(s.active(), Some(third));
    run(&mut s, CMD_CLOSE, ParamValues::new()).unwrap();
    assert_eq!(s.active(), Some(first));
    assert_eq!(s.documents().map(|(h, _)| h).collect::<Vec<_>>(), vec![first]);
    assert_eq!(content(&s).content(), after.content());
    run(&mut s, CMD_UNDO, ParamValues::new()).unwrap();
    assert_eq!(content(&s).content(), before.content());
}

#[test]
fn close_cancels_a_running_tool() {
    let (mut s, _, _) = session_with_note();
    s.start_tool(&ToolId::parse("geo.segment").unwrap(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    run(&mut s, CMD_CLOSE, discard(true)).unwrap();
    assert_eq!(s.active_tool(), None);
    assert_eq!(s.tool_input(ToolInput::Point(DVec2::ZERO)), Err(ToolError::NoActiveTool));
}
```

These tests cover the rule that every command runs, undoes and compares. For each of `new`, `open`, `save`, `save_as` and `close`, the test runs the command, then the undo command. The result must equal the state before the preceding edit, which proves the command added no undo step and left the remaining content unchanged. `undo` and `redo` are compared directly against the states before and after the edit.
- [ ] **Step 3: Run** `cargo test -p seamwright-cmd builtin`. Expected: FAIL to compile.
- [ ] **Step 4: Implement** `builtin/mod.rs`, `builtin/document.rs`, `CommandError::UnsavedChanges`, `CommandContext::close_active` and the `scratch_dir` fixture to the table and rules above.
- [ ] **Step 5: Run** `cargo test -p seamwright-cmd`. Expected: PASS. Then run the five push-tier Rust commands. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add Cargo.toml Cargo.lock src/seamwright-cmd` then `git commit -m "Register the document commands and the native format through a built-in mod" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Run the full tier.** `pnpm gate:push` (it needs the clean tree the commit just left). Expected: every step ok, and `gate:push green — receipt written`. If a step fails, fix it, commit the fix as a new commit with the same `Co-Authored-By` line, and run the tier again. Nothing is pushed.
- [ ] **Step 9: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 12: Codebase skills for the document and command crates

**Files:**
- Create: `.claude/skills/seamwright-codebase-doc/SKILL.md`, `.claude/skills/seamwright-codebase-cmd/SKILL.md`
- Modify: `.claude/skills/seamwright-codebase-core/skill-map.json`, `.claude/skills/seamwright-codebase-core/SKILL.md` (crate map rows for the two crates)
- Read: `.claude/skills/seamwright-codebase-core/SKILL.md` (section `## Creating a domain skill`), and every file under `src/seamwright-doc/` and `src/seamwright-cmd/`.

**Interfaces:**
- Consumes: the code from Tasks 3 to 11.
- Produces: two skills named `seamwright-codebase-doc` and `seamwright-codebase-cmd`.

- [ ] **Step 1: Write `.claude/skills/seamwright-codebase-doc/SKILL.md`.**
  - Frontmatter: `name: seamwright-codebase-doc`, plus a `description` saying to load it before reading, planning, implementing or reviewing code under `src/seamwright-doc/`, or code that builds on the document model, the undo history, the schema types or the native file format.
  - **Seams:** what `seamwright-cmd`, and later `seamwright-io` and `seamwright-ui`, call (`Editor`, `Transaction`, `Catalog`, `Message`, `native::read`/`write`, `Loaded`, `LoadWarning`, `HistoryDiscardReason`, the error types); what the crate calls (`glam`, `serde_json`, `zip`, `thiserror`, `tracing`).
  - **Invariants:**
    - ids come from a counter that never moves back;
    - the only way to change a `Document` is a `Transaction` inside `Editor::edit`;
    - one section per mod namespace;
    - values state their units in the file;
    - opaque sections are written back byte for byte;
    - a broken history is discarded, never fatal, with a structured `HistoryDiscardReason`;
    - readers never panic and every `ReadError` carries a `Location`;
    - the writer is deterministic;
    - no user-visible text is composed in English: labels and mod-supplied failure text are `Message` values, error `&'static str` fields are tokens from closed lists, and the file stores label keys and arguments.
  - **Gotchas:**
    - the gesture rules (the open gesture is cleared by undo and redo, not by saving);
    - the modified-flag `base_seq` rule;
    - blob deduplication by allocation identity;
    - `Remove` leaves references to the removed object in place;
    - load does not check reference targets;
    - a label argument the file cannot hold (a non-finite number, a non-UTF-8 path) is left out of the saved label rather than failing the save.
  - **Tests and fixtures:** the `fixtures` module and its `geo` catalog, and the four native suites and what each covers.
  - Point to types by name rather than copying code.
- [ ] **Step 2: Write `.claude/skills/seamwright-codebase-cmd/SKILL.md`.**
  - Frontmatter: `name: seamwright-codebase-cmd`, plus a `description` for work under `src/seamwright-cmd/`, or on commands, tools, panels, keymaps, formats, mods or the session.
  - **Seams:**
    - `Mod` and `Registrar` are the one registration path, messages included;
    - `Session::run` is the one way to change a document from outside the crate;
    - `command_statuses`, `panel_content`, `Registry::message` and the tool methods are what the shell draws from.
  - **Invariants:**
    - every built-in registers through a `Mod`;
    - ids and message keys must sit in the registering mod's namespace;
    - every command id is also a message key whose English text is the command label, and it is the undo label of each run;
    - one undo step per command run, because each run gets a fresh gesture;
    - a tool ends by running its declared command;
    - a closed document's handle is never reused;
    - a command test runs, undoes and compares.
  - **Gotchas:**
    - the keymap's first-wins conflict rule;
    - a keymap is built for one `Platform` and normalizes every chord, so `Ctrl` and `Mod` chords are one binding on Windows and Linux and two on macOS;
    - `Save` on a document with no path returns `NoPath`, which the shell answers with `seamwright.save_as`;
    - `Close` on a modified document returns `UnsavedChanges`, which the shell answers by asking the user;
    - the temporary-file rename, and the recycle-bin move of a leftover temporary file after a failed save (the `NsFileManager` method on macOS);
    - test fixtures in `fixtures` (`GeoMod`, `ClashMod`, `msg`, `scratch_dir` under the workspace `temp/`).
  - **Tests:** where the tests live.
- [ ] **Step 3: Update the maps.**
  - `skill-map.json` gains `"src/seamwright-doc/": "seamwright-codebase-doc"` and `"src/seamwright-cmd/": "seamwright-codebase-cmd"`. The hook picks the longest prefix, so these outrank `src/`.
  - In the core skill's crate map, set the `seamwright-doc` row's State to `document model, undo history, schema, messages, native format` and its owner to `seamwright-codebase-doc`. Set the `seamwright-cmd` row's State to `registries, mod interface, session, built-in document mod` and its owner to `seamwright-codebase-cmd`.
- [ ] **Step 4: Measure.** For each of the three `SKILL.md` files, run `wc -c <path>`. Expected: every count is under 20000. If one is over, move detail into a `references/` file beside it and link it.
- [ ] **Step 5: Run** `pnpm lint:settings-privacy` and `pnpm gate:commit`. Expected: PASS. The privacy gate scans every tracked file under `.claude/`, so write no user path or email address.
- [ ] **Step 6: Commit.** `git add .claude/skills` then `git commit -m "Add codebase skills for the document and command crates" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.

---

### Task 13: Tracking documents

**Files:**
- Modify: `docs/PLAN.md`, `docs/TODO.md`; `.claude/skills/seamwright-codebase-core/SKILL.md` only if Step 3 finds a gap.

**Interfaces:**
- Consumes: every earlier task. The dispatcher pastes into this brief each deferral listed in the Task 1 to 12 reports.

- [ ] **Step 1: Update `docs/PLAN.md`.** Read it. Under `## Milestone 1: Foundations`, remove exactly these list items and nothing else:
  - `- Replace the placeholder server crate with the workspace crates named in the architecture document.`
  - `- Add a CI check that only the interface crates depend on the interface toolkit.`
  - `- Build the document core: stable object ids, the undo log, labelled reversible changes, gesture coalescing.`
  - `- Build the registries: commands, tools, parameter schemas, keymaps, panels, file formats.`
  - `- Build the mod registration interface and register every built-in feature through it.`
  - `- Build the native file format with versioning, round-trip tests and malformed-input tests.`

  Keep `- Create a codebase skill for each workspace crate as the crate is created, and add it to the skill map.`: five skeleton crates have no skill yet. Keep every other line and the purpose statement unchanged.
- [ ] **Step 2: Update `docs/TODO.md`.**
  - Under `## Workspace`, add `- Add a save option that writes a document without its undo history.` The native format saves the history today, and a user sharing a file may not want its edit history inside it.
  - Add no item for the workspace dependency direction: the `lint:crate-deps` gate enforces it.
  - Add each deferral the dispatcher pasted in, phrased as work still to do, under the section it belongs to.
  - Remove any item the work made stale.
  - Leave the purpose statement unchanged. Keep bugs out of this file.
- [ ] **Step 3: Check the skills.** Read the three codebase skills against the final code. Update a skill only where it misstates a seam, an invariant or a gotcha, and say in the report which skill changed, or that none needed a change.
- [ ] **Step 4: Run** `pnpm lint:doc-sync` and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 5: Commit.** `git add docs/PLAN.md docs/TODO.md .claude/skills` then `git commit -m "Update the roadmap and backlog for the engine foundations" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 6: Recycle temporary files.** Run `test -e temp && trash temp; test -e temp && echo present || echo gone`. Expected: `gone`.
- [ ] **Step 7: Report** every document updated. Report that `docs/HISTORY.md` was not written, because its dated Milestone 1 section belongs to the plan that ends the milestone. Report that nothing was pushed. Repeat the "Entries awaiting owner approval" list from Task 7's report.

---

## Model/Effort directives

Plan written by a dispatched plan-writer agent; execution method to be recorded at handoff.
