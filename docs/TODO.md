# TODO

> Deferred-work backlog. Deferrals only: bugs belong in `OPEN_BUGS.md` and review anomalies in `POST_WORK_FINDINGS.md`. Every `TODO:` comment in source is logged here.

## Gate machinery

- Add a hook that injects a manual check when an edit adds a function-key name to a code file, so the name is confirmed as a key and not a work-item marker; the owner approved the function-key entries in `.claude/comment-scan-allowlist.toml` on that condition.
- Let the comment scan pass the single-digit function-key names in every code file, in place of one allowlist entry per file and name.
- Confirm the generated-types exclusion in `scripts/lib/gate-corpus.mjs` against the real generated-types location once one exists; it excludes that tree from the file-size and inline-test gates.
- Add a manifest test for the derived push-tier mtime exemption once a generated-types sync gate is in the manifest.
- Add an ESLint configuration with JSDoc requirements and a lint step once the TypeScript client exists.
- Consider a check that each escalation twin under the project agents directory still matches its base agent; twins are mirrored by hand today.
- Ask the repository owner to enable required status checks for the CI jobs on the default branch of the remote; agents do not change remote settings.

## Workspace

- Build the graphify knowledge graph and add the Graphify section to the project instruction file after the 2D pattern core milestone, when the workspace crates hold enough code for cross-file questions.
- Decide then whether the graph output is committed or ignored, and whether graphify's git hooks are installed.
- Have each codebase skill point into the graph for structure once the graph exists.
- Compare `LICENSE` byte for byte with the Free Software Foundation's own copy of the GPL version 3 text once its site answers; the text in the tree came from the source mirrors of two GNU projects, which agree with each other.
- Add a save option that writes a document without its undo history.
- In the status line, translate the engine's own failures from their fields. A command or tool failure that is not a mod's message shows the engine's English text.
- Check the operations of a stored undo history against the parameter schemas and the id counter when a file is read; the reader checks only that the history applies to the loaded document.
- Wrap the tool options row in `src/seamwright-ui/src/tool_bar.rs` in a narrow window; it does not wrap, so its controls clip.
- Scroll the y field of a wrapped point editor row into view when it gains focus; the row's focus id is the x field's, so the scroll targets the x field.
- Make the keyboard reach fixtures detect a control covered by another control in the same layer, and a control clipped by its own scroll area.
- Make the surface signs in the accessibility tests read drawn content; they read application state.
- Keep saved key bindings for actions no mod registers when the keymap is edited; the first edit erases them.
- Check whether Alt-Tab closes the command palette through its focus-loss rule, and keep the palette open if it does.
- Make `begin_save` in the shell app check the result of making the document active, and say so in the status line when a close is skipped; it ignores the result, so a skipped close is silent.
- Name the scratch folders of the command crate tests from more than the process id.
- Give the file picker a parent window, so the system keeps it above the application window; make a second call of the log setup with a folder keep the live log and not rotate it.
- Run the file picker, the log file and the hidden console on Linux and macOS; none has run on those targets, and the first Linux CI run may need the packages the file picker crate links against.


- Build tooling for end-to-end tests in real windows: a test that opens the application window, uses the system clipboard and clicks the menus with real input. The paste of the system clipboard from the menus was checked by hand only.
- Give the 3D view's drawing a test seam that does not need a GPU; its picking, camera and gizmo maths are tested, the drawn result is not.
- Measure the per-frame cost of the top bars: the sizing pass draws each item twice, a built dropdown rebuilds its entries and `interface_settings` is rebuilt every frame.
- Confirm on the Windows and macOS CI runners that the shared GPU test device in the render crate's test fixtures finds an adapter.
- Show the menus in the macOS global menu bar; egui draws them inside the window, and the global bar needs another crate.

## Owner rulings pending

- Whether to add the line saying the project instruction file overrides other instructions back to that file.
- Approve or reject each entry proposed in `.claude/comment-scan-allowlist.toml`.
- Rule whether changing the active document ends a running tool; it keeps running today and acts on the newly active document.
- Approve or reject the interface details added beyond the agreed plan text: the boxed location inside the read error, the refusal of non-finite points and any-typed numbers in parameter checks, and the write error for a non-finite number.
- Rule how a specimen of a profile path, an off-domain address, a session trailer or a lint-disable directive is stored in a checker test, since the identity, settings-privacy and suppression checkers have no exemption list.

- Rule whether a project whose manifest `view` member names an entry other than the saved-view entry keeps failing the whole read, as it does, or drops only the view state as a damaged history is dropped.
- Rule whether the new canvas settings fields (pivot mode, gizmo axes, snap toggles and steps) keep reading the default on a bad value while the older fields refuse the file.

## Research

- Confirm the fabric test standard numbers in `docs/research/simulation/cloth-reference-candidates.md` that the researcher could not open, before they are cited in the fabric panel.
- Check the licences of the body-model assets, separately from their code licences, before the parametric avatar milestone.
- Search for sources on pins and tack points, fit maps and crease pressing; the reference search ran no dedicated queries for them.
- Re-read manual pages 394 to 571 in full if an inventory entry in that range is found thin; the first reader skimmed and the gap-fill covered only its listed pages plus the ten longest others.
- Recover the option lists that the manual shows only as pictures (seam allowance corner types, pattern symbols, fit map kinds, blend modes) by another route when the matching feature is planned in detail.
- Read the reference manual's downloadable guide documents that the inventory lists as stubs.
- Run the experiment that identifies the 64-character hash field in the commercial project format before any writer for that format is planned.
- Study the external geometry kernel and constraint crates that the open CAD reference depends on, before the parametric drafting milestone.

## Gate audit

- Make `pnpm docs:check-rust-examples` see items that a crate root re-exports from a private module: the rustdoc lint it runs reports a missing example only on an item declared in a public module, so a public function, struct or enum in a private module passes with no example. Needs an owner ruling between public modules and a checker script that reads the re-exports.

- Reject an allowlist entry for a dead-code or unused-item lint in `scripts/check-lint-allowances.mjs`, and list its files through git with the shared corpus module in place of its own disk walk and skip list.
- Read the suppression forms the checker misses: an allow wrapped in a conditional attribute, an attribute split across lines, a bare or block lint-disable directive, and the expect-error directive.
- Extend the manifest lint-level scan to member crate manifests, the workspace lint table and the cargo configuration file.
- Set the documentation presence lints where every cargo invocation picks them up, once the suppression checker accepts a lint table that raises levels.
- Add a scanner for documentation in the regions the presence lints skip, such as test modules.
- Pin the Node version in a tracked file that the workflow reads.
- Name the pinned Rust version of `rust-toolchain.toml` in the workflow too, so that CI does not install the newest stable version beside it, and raise both together.
- Derive the CI job timeouts from run history once enough runs exist, and record the derivation.
- Deny the remaining shell delete commands for the Bash shell in `.claude/settings.json`: the directory remove, unlink and shred commands.
- Add a guard to `scripts/cargo-doc-strict.mjs` that fails when the documentation build selects nothing, and report one by one each example it cannot resolve.
- Bring the shell hook files under `scripts/git-hooks/` into the permanent-delete test, the licence header gate and the comment scan.
- Decide whether the comment scan also reads comments in workflow, manifest and allowlist files, which its extension list leaves out.
- Make `scripts/check-file-lines.mjs` measure repository-root code files, and fail an allowlist entry with an empty reason.
- Make every checker exit with the fault code when it scans nothing or cannot read its input: the comment scan on a full run with zero files, the module-doc gate on an unreadable file list, uncaught errors in the gate-manifest and settings-privacy checkers, and the identity checker, which has no scanned-count guard.
- Widen the self-test specimen sets so each banned form has a specimen, in the suppression, comment, gate-manifest, test-seam and debug-code checkers.
- Decide whether comment-scan allowlist entries move from text and whole-file keys to item-symbol keys.
- Decide whether the hard-coded path exemption in `scripts/check-doc-sync.mjs` and the fenced-block skip in `scripts/check-tracked-settings-privacy.mjs` move into tracked registries with reasons.
- Decide whether a bare date or a time of day in a comment or string is banned; the pattern file matches only a parenthesised or as-of date.
- Skip fenced code inside doc comments in `scripts/lib/comment-span.mjs`, or record why the scans read it.
- Read a one-line inline test module and a compound test configuration in `scripts/check-inline-tests.mjs`.
- Run the text checkers of the CI checks job on one runner, since they do not depend on the operating system.
- Check that the gate order in `scripts/gates.toml` matches the step order in `.github/workflows/ci.yml`, since the tier runner follows the manifest.
- Add dependency-graph guards, feature guards and a per-configuration compile check when the workspace gains features or shipping targets.
- Add link checking for the documentation site when one is built.

- Keep Ctrl held between the calls of a 3D drag that a script splits into several calls: a call lets go of its modifiers when it ends, so the drag is not snapped; one call that holds the whole drag keeps Ctrl.

## Geometry

- Make `Curve::intersect` fast for curves that lie on each other along part of their length, or run within 1e-6 mm of each other: both subdivide along the whole stretch (tens of milliseconds at 100 mm, about a second at 1000 mm in a release build), and snapping calls it on every pointer frame. Deferred to Milestone 5 (in `docs/PLAN.md`), which adds outline offset and seam allowance.

## Pattern annotation

- Add notches placed while walking two edges, in Milestone 5 with the other notch work.

## Simulation

- Measure the graphics card's cloth solver, its linear solve and its contact work, on weak and built-in graphics, on macOS and on Linux; its speed measurements come from one discrete card on Vulkan.
- Decide whether the Automatic solver choice looks at pins between cloths; it does not. The card is slower than the processor in the two small pinned scenes measured (121 vertices with one stiff pin, two 300 mm squares with 30 pins), and larger pinned garments are unmeasured. At about 2,000 vertices (two squares pinned by 30 pins, Normal mode) the card took 1.26 times the processor's step on a loaded machine; larger sizes are unread.
- Measure whether a simulation in an unfocused window is as fast as in a focused one while the process is opted out of execution-speed throttling.
- Confirm the warp and weft order of the fabric source (Luible 2008 thesis, Annex G, cotton shirt) before a fabric panel cites its values; the solver reads the pattern x axis as warp and the y axis as weft.
- Keep the change number of a stored cloth's mesh across document edits that leave the mesh alone, so an edit does not write the cloth's index buffers again; `piece_cloths` makes a new shared mesh for a stored cloth on every call, and the 3D view tells meshes apart by that share.
- Measure the card's contact work in a run where the swept check hands pairs to the processor, and in one with a fast grab; no reading covers either.
- Measure how long the first card run holds an edit; review puts it at up to about 0.8 s, inferred and not measured.
- Tighten the card drape test, whose 0.01 mm limit does not tell a solve stopped at 0.5 from a close one (`DRAPE_TOLERANCE_MM`).
- Name the binding numbers in the card contact kernel tables, and say in the doc comment of `SOLVER_GRAPHICS_CARD` that the card also does contact work.
- Decide whether `SimControl::solver_choice` and `ClothSolverRegistry::test` stay public; only tests and usage examples call them.
- Read the graphics card on a seam run that has card pairs to compare: the card test of sewing lists none, and the card is unmeasured with ties.

## Interface

- Audit the names and descriptions in the interface: brief names, with longer text in tooltips and hover text. The audit is a report and renames nothing.
- Give the program icon to the macOS application bundle, the Linux desktop entry and the installer when they are made.
- Draw a seam in the 3D view along the cloth: its line runs straight between ties, so on a longer side it can cut across mesh parts and corners.
- Decide whether a selected seam in the 3D view keeps that view's own selection colour.
- Let `pattern.lock` and `pattern.unlock` cover seams.
- Add tests for the refusals `sewing.too_long` and `sewing.no_length`, the length notes of the sewing tools, the refusals of `UiRegistrar::kind_details`, the 2D line of a seam on an inner line, and the face of a tool slot after a tool that finishes without a click.
- Profile a drag in the 2D view that changes a draped piece with the window in front on a quiet machine, with a drag that wears the mesh enough to mesh it again; the profiles taken had the window behind another on a loaded machine and no drag meshed again. It is done in Milestone 9.
