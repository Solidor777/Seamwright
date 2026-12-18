# Seamwright: Agent Instructions

## Project
- Seamwright is open-source desktop software for drafting sewing patterns, sewing them virtually, and draping them on a body with cloth simulation. Its users are pattern makers and garment designers.
- Built to be extended by other developers: every built-in feature registers through the same registries a mod uses.
- Stack: Rust, wgpu, egui. Licence: GPL-3.0.
- Source lives in `src/`. Build output goes to `dist/`.

## Reference Docs
| Doc | Role |
|---|---|
| `docs/design/ARCHITECTURE.md` | Source of truth: invariants, technology choices, code style, testing rules |
| `docs/PLAN.md` | Forward roadmap: only unbuilt work |
| `docs/HISTORY.md` | Completed milestones and work log. Append-only |
| `docs/OPEN_BUGS.md` | Currently open bugs |
| `docs/CLOSED_BUGS.md` | Fixed bugs and their resolutions |
| `docs/TODO.md` | Deferred-work backlog |
| `docs/POST_WORK_FINDINGS.md` | Living record of post-work review issues. NOT a to-do list |
| `docs/design/` | Per-system design documents |
| `docs/research/` | Studies of reference software, file formats and literature |

## Validation
- Work is done only when every gate below passes:

```bash
pnpm gate:commit
pnpm gate:push
```

- `pnpm gate:commit` runs the commit tier. `pnpm gate:push` runs the commit tier and then the push tier. `scripts/gates.toml` lists every gate and its tier. A gate marked CI runs only in CI, on every push; neither local command runs it.

| Gate | Tier | Fails when |
|---|---|---|
| `pnpm lint:gate-manifest` | commit | a CI workflow step has no entry in `scripts/gates.toml`, an entry has no step, or a commit or push entry cannot run locally |
| `pnpm lint:allowances` | commit | code suppresses a lint without an entry in `.claude/suppression-allowlist.toml`, or an entry is stale |
| `pnpm lint:file-size` | commit | a tracked code file passes 5,000 lines without an entry in `.claude/file-size-allowlist.toml`, passes 10,000 lines, or an entry is stale |
| `pnpm lint:inline-tests` | commit | a Rust file under `src/` holds an inline test-module body |
| `pnpm lint:settings-privacy` | commit | a tracked file under `.claude/` carries a user path, an email address or a credential |
| `pnpm lint:identity` | commit | a commit or tracked file carries personal identity, a local profile path, a session link, or a non-noreply author |
| `pnpm lint:comments` | commit | a code comment, string literal, declared identifier or file name refers to a process-assigned thing (a work-item ID, a tracking document, a date, history narration) and has no entry in `.claude/comment-scan-allowlist.toml`, or an entry is stale |
| `pnpm lint:module-docs` | commit | a Rust `mod` item carries an outer doc comment |
| `pnpm lint:doc-sync` | commit | a tracking document breaks its category rules, cites a missing path, or a source `TODO:` is not logged |
| `pnpm lint:debug-code` | commit | `dbg!`, a print macro outside test files, `console.log`, `debugger`, or commented-out code is under `src/` or `tools/` |
| `pnpm lint:test-seams` | commit | a public Rust item is named like a test helper (`test_*`, `*_for_test`, `*_for_tests`, `*_for_testing`) outside a test-only build |
| `pnpm lint:license-headers` | commit | an authored source file does not start with the SPDX licence line (the block-comment form for .css, the HTML-comment form for .svelte and .html), a provenance entry names no tracked file, or a ported file has no original header |
| `pnpm run test:scripts` | commit | a unit test of a checker script or of a page under `tools/` fails, or a tracked script calls a permanent-delete API |
| `cargo fmt --all -- --check` | commit | Rust code is not formatted |
| `pnpm lint:crate-deps` | commit | a crate other than `seamwright-ui` and `seamwright` depends, directly or through other crates, on egui, eframe or a windowing crate; or a workspace crate depends on a workspace crate the approved direction does not allow |
| `cargo clippy --all-targets -- -D warnings` | push | clippy reports any warning |
| `cargo clippy --all-targets -- -D missing-docs -D clippy::missing-docs-in-private-items` | push | any public or private item lacks a doc comment |
| `cargo test --all -- --skip timed_` | push | a test that is not a timing test fails |
| `cargo test --all --tests timed_ -- --test-threads=1` | CI | a timing test fails |
| `pnpm docs:api:rust` | push | the documentation build reports a warning |
| `pnpm docs:check-rust-examples` | push | a documented function lacks a usage example |
| `cargo build --release` | push | the release build fails |
| `pnpm lint:binary-size` | push | the release binary passes its size budget |
| `pnpm lint:profile-compiled-out` | push | the release binary holds the tag every scope timer name starts with, or the first line of a profile file |
| `cargo clippy --all-targets --features seamwright/profile -- -D warnings -D missing-docs -D clippy::missing-docs-in-private-items` | push | clippy reports a warning, or an item lacks a doc comment, in the build that records scope timers |
| `cargo test --all --features seamwright/profile -- --skip timed_` | push | a test that is not a timing test fails in the build that records scope timers |
| `cargo test --all --tests --features seamwright/profile timed_ -- --test-threads=1` | CI | a timing test fails in that build |

- Run every cargo build, test, clippy and doc command as `node scripts/limited-cargo.mjs cargo <args>`. It limits compile jobs and test threads to the idle processors, at most half of the machine; a `-j` or `--test-threads` you give wins. `pnpm gate:commit` and `pnpm gate:push` do this on a developer machine; CI runs plain cargo.
- Gates are retroactive. Nothing is grandfathered: a violation already in the tree is a defect to fix, not a precedent.
- A gate that changes the state other checks read (a compile, a migration, an asset validation that recompiles) runs after them.
- The test run at the end of a phase covers the phase's own tests plus the earlier tests that read what it changed, and finishes within 20 minutes. Trim or combine tests to fit.
- The 20-minute limit is an estimate. Once real phase runs are timed, calibrate it to them.
- On a crash, read the crash output yourself before reporting.

## Cross-Platform
- Every artifact runs on Windows, macOS and Linux. This is a build-time invariant verified in CI, not a later port.
- Build and test on every target via a CI matrix. A green pipeline on one OS is no evidence for the others.
- No hardcoded path separators, drive letters, or OS-specific directories. Build paths with `std::path` and resolve user, config and data locations through a portable abstraction.
- Gate OS-specific code behind `#[cfg(...)]` with an implementation for every target.
- CI and build scripts must not depend on one OS's shell builtins, flags, or binary suffixes.
- **Good:** `dir.join("seamwright.db")`
- **Bad:** `format!("{dir}\\seamwright.db")`

## Collaboration

### Immutable History
- Never destroy, rewrite, or drop git commits. No `push --force`, `reset --hard`, or history-dropping rebases. Prefer `revert` or new commits.

### Architectural Consent
- Before non-trivial work, summarize the intended change and check it against `docs/design/ARCHITECTURE.md`, `docs/PLAN.md`, and the design docs.
- Dependencies, file and crate layouts, and public APIs are architectural choices. Get the user's consent first.
- Never deviate from an agreed spec unilaterally.
- Treat a null result (blank screen, empty output) as an implementation failure until the code shows otherwise. Assume a flawed implementation before a flawed spec.
- **Good:** "Blank viewport: treating as an implementation failure and debugging. Proposed: add `glam` to the geometry crate. Consent?"
- **Bad:** "The pass produced nothing, so I removed that phase from the spec and added a dependency."

### Complications
- Fix small, clear follow-ups inline, with unit tests.
- Defer only work that conflicts with the current goal, and log every deferral to `docs/TODO.md`.
- Surface complications the moment you find them, not at the end of a run.
- Warn when an instruction conflicts with the design, and get confirmation before proceeding.

## Code Standards

### Lint Suppression
- Every suppression silences a diagnostic without fixing what it describes. No agent adds one on its own authority.
- Dead-code and unused-item suppressions are never approvable, in any form. There should be no dead code, so there is no sign-off to ask for.
- Every other suppression needs the user's explicit, per-instance approval, recorded in `.claude/suppression-allowlist.toml`, keyed by file and item symbol, never line number. Each entry states why this site cannot be fixed, specifically enough that a reader could disagree.
- Covered forms: `#[allow(...)]` and `#[expect(...)]` of any lint, `eslint-disable`, `@ts-ignore`, `@ts-nocheck`.
- Other routes around the diagnostic are banned: conditional or wrapped suppression, module- or crate-level suppression, lint levels lowered in a manifest or linter config, throwaway bindings, fake call sites.
- Fix the cause:
  - **Genuinely unused:** delete it.
  - **Used only in one build configuration:** scope it to that configuration (`#[cfg(test)]` for test-only code).
  - **Read only through reflection or a derive:** verify that is true, then make the consumer real (export it, test it).
  - **None of these:** ask the user.
- **Good:** a field threaded onto the file format so the lint no longer fires.
- **Bad:** a dead-code suppression with a comment explaining why it is "needed".

### File Size
- Over 5,000 lines is a defect; over 10,000 is a build failure. Test lines count.
- Past 5,000 lines the gate fails unless `.claude/file-size-allowlist.toml` has an entry. Every entry needs the user's explicit, per-file approval. A stale entry also fails the gate.
- Past 10,000 lines there is no override. Split the file.

### Test Layout
- Test bodies live in sibling files, not inline in production files. Declare `#[cfg(test)] mod tests;` and put the body in `<stem>/tests.rs`, or `tests.rs` beside a `mod.rs`.
- A test file that outgrows the size limit splits by subject under `<stem>/tests/<subject>.rs`, with shared fixtures in `<stem>/tests/mod.rs`.
- Test seams never ship. A public item named like a test helper sits behind `#[cfg(test)]`.
- **Good:** `#[cfg(test)] mod tests;`
- **Bad:** `#[cfg(test)] mod tests { /* test bodies */ }`

### Timing Tests
- A test that a limit of 10 seconds or less in real time can fail on a slow machine has a name that starts with `timed_`. So does a test that compares real times that close together.
- They run apart, one at a time, in CI on every push. `pnpm gate:push` leaves them out, because their verdict depends on how busy the machine is.
- Run by hand on a developer machine, `limited-cargo.mjs` first waits until the machine is 80% idle for 10 seconds, and gives up after 10 minutes with a failure.
- A wait that is only set-up for another check gets a limit of 60 seconds and no prefix.
- **Good:** `fn timed_a_settled_run_stops_stepping()`
- **Bad:** a 5-second wait for the worker in a test with no prefix, which fails when another build is running.

### Control Layer
- The control layer (`control` in `seamwright-cmd`, carried out in `seamwright-ui`, served to other programs by `seamwright-mcp`) is the one way agents, mods, scripts and end-to-end tests drive the running program. Commands, tool options and named controls are covered with no extra work.
- A feature with a new kind of place to click (a view, a canvas, a handle, a marker) adds that place to Find point (`control/find.rs` in `seamwright-ui`) before the feature is finished.
- An end-to-end test does the steps it tests with simulated clicks, drags and hotkeys. Only its set-up may call commands or set values directly.
- **Good:** a pin test sets up the piece and the sphere with commands, then clicks the Pin tool button and clicks the cloth and the sphere through the control layer.
- **Bad:** a pin test that runs `sim.add_pin` to make the pin it claims to test, so the click a person would make is never made.

### Comments
- Optimize for machine context and exact state. Lead with load-bearing facts: invariants, constraints, hidden coupling. No narrative.
- State what the code does or why it exists, in the present tense. Express historical reasons as present constraints.
- Cite the source and justify the choice for every algorithmic or data-flow decision.
- State the unit of every physical value.
- Use a `TODO:` prefix followed by the technical work. No assignee, date, or ticket ID. Log every `TODO:` in `docs/TODO.md`.
- Treat existing comments as stale until verified against the code. Update or delete any comment that contradicts changed logic.
- **Good:** `// Algorithm: hinge bending energy. Source: [Grinspun et al. 2003]. Chosen over a spring model so stiffness does not depend on mesh density.`
- **Good:** `// Implicit coupling: depends on the seam pass welding vertices before triangles are indexed.`
- **Bad:** `// Previously we used an Array here, but it caused O(n) lookups in v2.1.`
- **Bad:** `// Per TICKET-842: add padding to the struct.`

### Banned Comment Content
- The ban covers comments, string literals (assert messages, debug labels, manifest descriptions), and identifiers (test names included).
- Banned in every code file:
  - **Dates and times.**
  - **Work-item IDs and names:** milestones, tasks, phases, tickets, review rounds. Say what the thing is.
  - **References to any repository document:** plans, specs, design docs. Comments stand alone.
  - **History narration:** what it used to be or what was tried first. Commit messages hold that.
  - **Bare local numbering** defined only in the project's own comments. Name the invariant by what it asserts.
  - **Process reasons for a choice** (which plan, which review round). Keep the standing technical reason.
  - **Names of proprietary software.**
- Kept: literature citations with their years; a section of a named published external standard; copyright and licence headers; paths that are functionally code (include arguments, import lines, fenced commands).
- A flagged site is rewritten or handed to the user. No self-granted exemptions.
- **Good:** `// 5 mm particle distance: resolves a 10 mm pleat with two triangles per fold.`
- **Bad:** `// M7.3 (2026-05-24): per the simulation design doc §4, the mesh uses 5 mm particles.`

### Comment Citations
- Cite type names and members, never source line numbers or source file names. Positional references rot silently; symbol names travel with the code.
- A file with no symbols (a manifest, a workflow) is named by path.
- **Good:** `// mirrors flatten_bezier_adaptive`
- **Bad:** `// mirrors curve.rs's flatten_bezier_adaptive at line 412`

### Documentation Truthfulness
- What a documentation sentence or doc comment may claim is governed by `.claude/doc-truthfulness-rules.md`. Pass its path to every implementer and reviewer whose task writes or checks documentation.
- A passing documentation gate is not evidence the documentation is correct.

### Licence Headers
- Line 1 of every authored source file is `// SPDX-License-Identifier: GPL-3.0-only`. Exempt: config, docs, generated, and vendored files.
- A ported file keeps its original copyright and licence header, and gets a line in the README attribution section and the provenance list in the same commit.
- Check a file's own licence header before porting it. Code with no licence, or a non-commercial or non-profit-only licence, is read for ideas only.

## Security & IP

### Clean-Room Implementations
- Never ingest, reproduce, or reference proprietary, copyrighted, or leaked code. Never mention proprietary software in source files.
- Implement required algorithms from academic papers, standard formulas, public API documentation, or open-source code whose licence permits it, and cite the source.
- The commercial reference program is studied only through its public manual and its file format. Research documents under `docs/research/` describe it in our own words; none of its text, icons or layouts enter the repository.

### Secrets & PII
- Code, config, tests, and debug dumps contain no PII, real user data, or hardcoded secrets. Inject secrets through environment variables or a credential manager.
- Test fixtures are deterministic and obviously synthetic. Use reserved test values (`example.com`, `555` numbers).
- If logs or instructions contain PII or secrets, scrub them on contact. Never echo them into tracking files, dumps, or commit messages.

### Repository Identity
- Nothing pushed to GitHub may identify the author's real name, personal email, machine, or local environment. This covers commit author and committer metadata, messages, trailers, file contents, and tracked paths.
- Use the repo-local git identity: the GitHub noreply address (`<id>+<login>@users.noreply.github.com`). Never the global git identity.
- Commit trailers must not include session URLs or other account-tied links.
- No absolute local paths (`C:\Users\<name>\...`), hostnames, or machine usernames in tracked files, docs, or logs.
- Never edit `scripts/check-identity.mjs` or its allowlists to pass a finding; fix the content. Fix by new commits, never history rewrite. If an identifying commit already exists on the remote, stop and ask.
- **Good:**
  ```
  Author: example-dev <1234567+example-dev@users.noreply.github.com>
  docs/HISTORY.md: "built from the repository root"
  ```
- **Bad:**
  ```
  Author: HOSTNAME\winuser <realname@personal-mail.example>
  a trailer linking an account-tied chat session
  docs/HISTORY.md: "built from C:\Users\winuser\dev\..."
  ```

## Workflow

### Debug Dumps
- Write all debug artifacts to `debug/dumps/` at the workspace root. Never commit them.
- Empty it with `trash` when the bug family is resolved.
- Reference material that must not be committed (sample files, saved manual pages) lives in `reference-samples/`, which git ignores.

### Temporary Files
- Temporary files go in `temp/` at the workspace root, which git ignores. Use a subfolder per task or test run.
- When done with them, move them to the recycle bin with `trash`.

### Release Builds
- Debug code never reaches release builds. Anything not needed in a shipping build is compiled out by a build-time gate. A runtime flag, naming convention, or comment is not enough.
- Before committing, strip temporary instrumentation. Persistent diagnostics go through a leveled logging facility that release builds silence or remove: `tracing` levels, `debug_assert!`, `#[cfg(debug_assertions)]`.
- **Good:** `tracing::debug!(?piece_id, "meshing piece")`
- **Bad:** `println!("DEBUG mesh {piece_id:?}")`

### Timing Questions
- Answer a question about how long something takes with a profile, not with a timing loop written for the occasion: build with the Cargo feature `profile`, run, and read the file. `seamwright-codebase-prof` holds the steps.
- Code worth timing gets a scope timer that stays in the source (`seamwright_prof::scope!`). A build without the feature compiles it out.
- The window draws at most 60 frames a second by default. A frame that takes longer than 16.7 ms on an otherwise idle machine is a red flag: take a profile and find the cause.
- **Good:** wrapping the pin assembly in a scope, running the profiling build, and reading the per-frame numbers.
- **Bad:** a test that calls the solver a thousand times and prints the elapsed time.

### Commits & Pushes
- Commit each logical work-unit as soon as the local gates pass, without asking. Do not batch unrelated concerns into one commit.
- Push only when a full milestone completes. Run `pnpm gate:push` first; a commit made after the last green run invalidates its receipt. Then watch CI (`gh run watch`).
- Tracked git hooks run the commit tier on every commit and verify the push receipt on every push. `pnpm install` arms them.
- No hook bypass (`--no-verify`). An agent that cannot pass a gate stops and reports.
- If CI goes red after a push, fix forward from the topmost error.

### Plan Execution
- Once a multi-phase plan is approved, drive it task to task without asking permission to continue.
- Task size, session length, and context usage are never reasons to stop.

### Tracking Files
- The last step of every plan, and the last step before clearing or compacting context, is updating every tracking file. The plan is incomplete until they are current.
- `docs/PLAN.md`: unbuilt work only, as headings and list items. Remove completed items. Status words, past-tense narration, dates, checked boxes and justification words fail the gate.
- `docs/HISTORY.md`: append a dated section for each completed milestone. Earlier content is never edited.
- `docs/TODO.md`: log deferrals. Remove completed and stale items. Bugs never go here.
- `docs/OPEN_BUGS.md`: add new bugs as `- [Kind] summary`, update in-progress ones, and move verified-fixed ones to `docs/CLOSED_BUGS.md`.
- `docs/POST_WORK_FINDINGS.md`: log mid-run anomalies that need review as `- Title: … Summary: … Status: …`.
- The purpose statement under each tracking document's title is canonical; do not edit it.
- Report every doc update.

## Codebase Skills & Agents

### Codebase Skills
- Load the owning skill before substantive work in its domain. `seamwright-codebase-core` is the entry point and holds the map from directories to skills and agents.
- Activation is by description and by the path hook in `.claude/settings.json`, which names the owning skill the first time a tool touches its directories. Subagents do not get the hook and must invoke skills explicitly.
- Never do sustained work in a crate no skill covers. Create its skill by the core skill's procedure and add it to `.claude/skills/seamwright-codebase-core/skill-map.json` and the core skill's crate map.

### Skill Update Gate
- Whenever a plan finishes, or an inline change alters a subsystem's seam, invariant, or gotcha, update the affected skill before merge or clear. This blocks completion at the same level as Tracking Files.
- Have the spec reviewer confirm each skill diff captures the change.
- A trivial change that touches no subsystem knowledge needs no edit, but say so.
- **Good:** "Plan done. Updated `seamwright-codebase-core` (new crate in the map, new invariant). Spec reviewer on the skill diff: PASS."
- **Bad:** "Plan done, merging." (a subsystem changed; its skill was never updated)

### Agent Dispatch
- Subagents do not auto-activate skills. Use the project agents, each of which invokes the relevant skill first.

| Agent | Use for | Effort (set by the agent file) | Escalation |
|---|---|---|---|
| `seamwright-coder` | Implementation | medium | `seamwright-coder-opus` |
| `seamwright-spec-reviewer` | Does the diff match the spec, fully | high | `seamwright-spec-reviewer-opus` |
| `seamwright-code-reviewer` | Bugs, security, conventions, simplification | high | `seamwright-code-reviewer-opus` |

- Any review checkpoint uses the spec reviewer and the code reviewer as a pair.
- Reviewers can write one review file and nothing else. Name the file in the dispatch when a durable copy is wanted; the final message is still the whole report.
- Never pass `model` or `effort` on a dispatch: each agent's frontmatter fixes them.
- On BLOCKED, or DONE_WITH_CONCERNS citing real difficulty, re-dispatch to the escalation twin before involving the human. Never re-dispatch the same tier hoping for a different result.
- A change to an agent's body is mirrored to its twin. A twin differs from its base only in name, model, effort and the last sentence of its description.
- Work outside these agents' scope (research, harvests, plan writing, the final whole-branch review) uses the global `sdd-*` agents.
- **Good:** Coder dispatched with no model or effort passed; on BLOCKED, re-dispatched to its `-opus` twin before asking the user.
- **Bad:** A `general-purpose` agent dispatched to implement a feature.
