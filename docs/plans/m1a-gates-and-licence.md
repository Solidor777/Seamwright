# Gate Tooling Gaps and Licence Setup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close the ten gate-tooling and licence items that open Milestone 1: shared comment patterns with a write-time guard, a wider repository scan and a tracked exemption list for it, a test-seam gate, a permanent-delete test, documentation truthfulness rules, a self-test and ruleset ID on every checker, a gate audit, a remote status-check read, an SPDX header gate, and the licence file, licence metadata, provenance list and README.

**Architecture:** Every change extends an existing script under `scripts/` or adds one beside it. A new shared module `scripts/lib/checker-harness.mjs` gives every checker the same self-test, ruleset ID and zero-scan guard. The comment bans move from a JavaScript array into `.claude/comment-scan-patterns.txt`, loaded by `scripts/lib/comment-patterns.mjs` for both the repository scan and a new write-time hook. The only exemption from the comment scan is a tracked list, `.claude/comment-scan-allowlist.toml`, read by `scripts/lib/comment-scan-allowlist.mjs` and modelled on the suppression allowlist; the in-source `EXAMPLE:` line marker is removed. `scripts/lib/temp-dir.mjs` gives tests and scratch scripts a unique folder under `temp/`. New gates follow the existing pattern: pure scan function, injectable `runGate`, vitest unit tests, a `gates.toml` entry, a `package.json` script, a CI step and a row in the gate table of `.claude/CLAUDE.md`.

**Tech Stack:** Node `.mjs` scripts (Node 22 in CI), vitest, the `typescript` package already in `devDependencies` (used only to parse JavaScript in Task 11), Rust (only SPDX header lines and one manifest field touch it), GitHub Actions.

**Spec:** `docs/PLAN.md` Milestone 1, the first two bullets (lines 13 to 23); the development kit's gate specification `gate-tooling-setup.md` under `~/.claude/share/2-software-development/prompts/` (sections 1 to 8 define items 1 to 7); `.claude/CLAUDE.md` (gate table, comment rules, test layout, identity rules, licence headers, temporary files). `docs/design/ARCHITECTURE.md` section 3 fixes the licence rules. The project owner's rulings on the first draft of this plan are folded into the tasks below.

## Global Constraints

Every task brief must carry this section. An implementer starts without the project instruction file.

- Every new gate gets: an entry in `scripts/gates.toml`, a script in `package.json`, a step in the `checks` job of `.github/workflows/ci.yml`, a row in the gate table of `.claude/CLAUDE.md`, and a unit test run by `pnpm run test:scripts`. `pnpm lint:gate-manifest` fails otherwise.
- Scripts are Node `.mjs`, run on Windows, macOS and Linux, and use no OS-specific shell feature, path separator or binary suffix. Build paths with `node:path`.
- Exit codes for every checker: 0 clean, 1 findings, 2 the checker itself is unsound (broken self-test, unreadable rule file, zero files scanned).
- Every gate that lists files reads `git ls-files`, which includes staged files and excludes untracked ones. Stage a task's new files (`git add <paths>`) before running a gate to check them, or the gate does not see them.
- Gates are retroactive: a new or widened gate's first run must pass on the tree, so each gate task fixes the violations it finds. A violation is fixed by rewriting the flagged site. Never edit a pattern, an allowlist, an exclusion or an in-source exemption to clear a finding. The only exemption from the comment scan is an entry in `.claude/comment-scan-allowlist.toml`, under the rules in the next constraint.
- `scripts/check-identity.mjs` may be edited by this plan for its stated purpose only: making it testable (exported functions, a guarded `main`), adding the self-test and ruleset ID (Task 5), and deleting its first-line shebang (Task 13). Its patterns, allowlists (`PLACEHOLDER_USERS`, `RESERVED_DOMAIN`, `NOREPLY_AUTHOR`, `NOREPLY_VENDOR`), thresholds, messages, modes and exit codes do not change; Task 5's tests prove unchanged verdicts on a fixed specimen set. No other edit to that file is allowed.
- **Comment-scan exemption list.** `.claude/comment-scan-allowlist.toml` (created in Task 7) holds `[[allow]]` tables of double-quoted string values, one entry per exemption. An entry has `file` (tracked path), `reason`, and exactly one of: `text` (the exact text the scan reports as matched, copied from its report; covers every occurrence of that exact text in that file), `fixture` (the name of one top-level `const` in that `.mjs` file; covers every hit inside that declaration), or `scope = "file"` (covers every hit in that file; allowed only for a `*.test.mjs` file). Entries are never keyed by line number. The `reason` states why this site cannot be reworded, specifically enough that a reader could disagree. The `fixture` and `scope = "file"` forms are allowed only when the reason contains the words `specimen set for` followed by the path of a tracked `.mjs` checker or hook under `scripts/` or `.claude/hooks/` whose input the file or constant holds (for example `specimen set for scripts/check-comment-refs.mjs`). The scan fails on a finding with no entry and on a stale entry that matches nothing. Every entry needs the project owner's explicit approval. The owner is not available during execution, so a task that adds an entry (a) writes it into the list file with its reason, (b) copies it into a clearly marked section of its task report titled exactly "Entries awaiting owner approval", and (c) relies on the `docs/TODO.md` line under "Owner rulings pending" that Task 7 adds and that names the list file. Prefer rewriting the site; an entry is for a deliberate banned specimen in a checker test or fixture, or an honest string that matches a ban and cannot be reworded.
- **No tricks against the comment scan.** Splitting, joining, encoding, escaping or otherwise assembling a string so that the comment scan does not see it is banned, and a reviewer treats it as a defect. A specimen of a banned form is written literally and covered by an entry. Building text from real data is not a trick (for example formatting a key label from a number). The in-source `EXAMPLE:` marker does not exist after Task 7 and no replacement marker is allowed.
- **Only run-time assembly that remains.** Four specimen forms are built from parts, and only because another checker that reads every tracked line has no exemption list and its rules may not change: a user-profile path with a real-looking user segment, an address outside the reserved test domains, a session-trailer line (checked by `check-identity`), and a lint-disable directive for ESLint (checked by `check-lint-allowances`). Each such specimen has a comment naming the checker it avoids. The pieces carry no text that the comment scan bans. This is the only assembly a task may write.
- No lint suppressions of any kind (`#[allow]`, `#[expect]`, `eslint-disable`, `@ts-ignore`).
- No permanent delete in any script (`rm`, `rmSync`, `unlink`, `rmdir` and their kin). Agents remove files only with `trash`.
- **Temporary files.** Temporary files, scratch scripts and test output go under `temp/` at the repository root (git ignores it), in a subfolder per task or test run. Tests create their folder with `makeTempDir(label)` from `scripts/lib/temp-dir.mjs`, which resolves the repository root from its own module location; a scratch script lives in a subfolder named for its job, `temp/<job-name>/`, as the tasks below name them. Never use `tmpdir()`, `mkdtempSync(join(tmpdir(), ...))`, the operating system temp directory or the session scratchpad. The last step of every task moves `temp/` to the recycle bin with `trash` and confirms it is gone. Scripts themselves never delete.
- Comments, string literals, identifiers and file names carry no dates or times, work-item IDs (milestone, task, phase, ticket, review round, finding numbers), references to repository documents, history narration ("previously", "replaced X", "fixed in"), or names of proprietary software. A comment states what the code does or why, in the present tense. Cite type and function names, never line numbers or source file names. The only forward marker is a plain `TODO:` followed by the technical work, and every `TODO:` is logged in `docs/TODO.md`.
- Line 1 of every new authored source file (`.mjs`, `.js`, `.ts`, `.rs`, `.scss`) is `// SPDX-License-Identifier: GPL-3.0-only`. A `.css` file starts with `/* SPDX-License-Identifier: GPL-3.0-only */` and a `.svelte` file with `<!-- SPDX-License-Identifier: GPL-3.0-only -->`.
- Test bodies for Rust live in sibling files; `scripts/**/*.test.mjs` holds the Node tests (`vitest.config.mjs` includes only that glob).
- Exported functions in new scripts carry a JSDoc block in the style of `scripts/check-file-lines.mjs`.
- `docs/PLAN.md` body lines are headings and list items only and fail the gate on words such as done, complete, was, because, chosen, decision, instead of, why. A backticked token containing a slash in `docs/PLAN.md`, `docs/TODO.md`, the bug files or anything under `docs/design/` must be an existing path. Never write a repository owner name, a local path or an email address in a tracked file.
- Each task ends with `pnpm gate:commit` passing and one commit, then the temp-folder step. Commit messages carry no session links and end with the line `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`; every commit command in this plan passes that line as a second `-m` argument. Nothing is pushed.
- File-size limit: no code file passes 5,000 lines.
- Do not use `grep`, `sed` or heredocs in shell commands (a hook blocks them); use the Grep and Read tools.

## Review Focus

Failure modes the ten items imply but the spec does not list. Each has a test in the named task.

1. Windows checkouts leave CRLF line endings. The pattern file must parse and the header gate must accept line 1 with a trailing carriage return (Task 6, Task 13).
2. A UTF-8 byte order mark at the start of a file. The header gate treats the mark as encoding, not content (Task 13).
3. An edit to the pattern file leaves one line with an invalid expression. The repository scan must exit 2 naming the line; the write-time hook must fail open and never block an edit (Task 6, Task 9).
4. The hook and the scan run with a working directory other than the repository root. Both locate the pattern file from their own module location (Task 6, Task 9).
5. A tracked path is deleted from the working tree but still listed by git (a deletion not yet staged). The new gates exit 2 with a message instead of crashing on the read (Task 10, Task 13).
6. An exemption entry that hides more than its reason claims, or outlives its specimens. A fixture entry covers only its constant, a whole-file entry only a `*.test.mjs` file whose reason names a tracked checker, and an entry that matches nothing fails the scan (Task 7).
7. A provenance-listed binary or vendored asset must neither fail the header gate nor be read as text (Task 13).
8. A covered file type with no `//` comment form (`.css`, `.svelte`) must be accepted with its own header form (Task 13).

## Plan notes

- Tasks run in order. Each leaves the tree green and builds on the names in earlier Interfaces blocks.
- Item 7 (gate audit) output goes to `docs/TODO.md`, not inline fixes: every gap found there is a new gate, a config change or an owner ruling, which `.claude/CLAUDE.md` places behind owner consent. Task 15 states this.
- Item 8 writes nothing to the remote and records no repository slug in any tracked file (Task 16).
- No script deletes files today, so no recoverable-delete helper is built; building one without a caller would be dead code. Task 11's failure message names the rule for the first script that needs removal.
- Item 6 covers every script that scans or judges: `check-debug-code`, `check-inline-tests`, `check-module-docs`, `check-file-lines`, `check-binary-size` (Task 1); `check-tracked-settings-privacy`, `check-doc-sync`, `check-gate-manifest` (Task 3); `check-lint-allowances` (Task 4); `check-identity` (Task 5); `check-comment-refs` (Task 7); the two new gates (Tasks 10 and 13). `scripts/cargo-doc-strict.mjs` and `scripts/run-gate-tier.mjs` wrap or run other tools and hold no patterns, so the self-test and ruleset ID do not apply to them (the kit's wrapper rule). `scripts/install-git-hooks.mjs`, `scripts/git-sequencer-state.mjs` and the two files under `.claude/hooks/` that predate this plan are not checkers.
- The in-source `EXAMPLE:` marker is removed where each script is first touched: `check-debug-code` (Task 1), `check-doc-sync` (Task 3), `check-lint-allowances` (Task 4), then `check-comment-refs` and the shared corpus module (Task 7). Task 7 ends with a search proving no use remains in `scripts/`, `.claude/` or `src/`.
- The project pattern file is named `.claude/comment-scan-patterns.txt`. A user-level comment guard reads a differently named pattern file and cannot parse the case-sensitive label suffix, so the project file has its own name; the plan creates no `.claude/comment-meta-patterns.txt` and Task 6 tests that it does not exist.
- The suppression allowlist parser moves to `scripts/lib/allowlist-toml.mjs` (Task 4) so the comment-scan list (Task 7) reuses it instead of copying it.
- Task sizing: Task 7, Task 8 and Task 13 are the largest. Task 13 has a natural split at Step 5 (the header insertion) into two commits. No task is flagged as unsplittable.

---

### Task 1: Checker harness and temp-folder helper, applied to the five single-purpose checkers

Item 6, first half. Existing code reused: the checkers already export pure scan functions; this task adds the shared harness and wires `check-debug-code.mjs`, `check-inline-tests.mjs`, `check-module-docs.mjs`, `check-file-lines.mjs`, `check-binary-size.mjs`. What the existing scripts lack: a self-test, a ruleset ID, and an exit-2 path for zero files. This task also adds the `temp/` helper every later test uses, and removes the in-source `EXAMPLE:` marker from `check-debug-code.mjs` (its specimens live in files outside its `src/` scope, so nothing in the tree uses the marker).

**Files:**
- Create: `scripts/lib/checker-harness.mjs`, `scripts/lib/checker-harness.test.mjs`, `scripts/lib/temp-dir.mjs`, `scripts/lib/temp-dir.test.mjs`
- Modify: `scripts/check-debug-code.mjs`, `scripts/check-inline-tests.mjs`, `scripts/check-module-docs.mjs`, `scripts/check-file-lines.mjs`, `scripts/check-binary-size.mjs`
- Test: the matching `.test.mjs` file beside each (`scripts/check-debug-code.test.mjs`, `scripts/check-inline-tests.test.mjs`, `scripts/check-module-docs.test.mjs`, `scripts/check-file-lines.test.mjs`, `scripts/check-binary-size.test.mjs`)

**Interfaces:**
- Consumes: `isDirectEntry` from `scripts/lib/is-main.mjs`; each checker's existing pure functions (`scanDebugCode`, `scanInlineTests`, `scanModuleDocs`, `evaluate`, `checkBinarySize`).
- Produces, in `scripts/lib/checker-harness.mjs`:
  - `/** @typedef {{label: string, input: unknown, finding: boolean}} Specimen */`
  - `rulesetId(...parts: unknown[]): string` returns 8 lowercase hex characters, the start of a SHA-256 over the parts. A function part hashes as its `toString()` with `\r\n` turned into `\n`; a RegExp part as its `source` and `flags`; a `Set` as its sorted array; any other value through `JSON.stringify`.
  - `selfTestFailures(specimens: Specimen[], judge: (input: unknown) => boolean): string[]` one message per misjudged specimen: `"<label>: expected a finding, got none"` or `"<label>: expected no finding, got one"`.
  - `runSelfTest(checker: string, specimens: Specimen[], judge, io?: {error?: (message: string) => void, exit?: (code: number) => void}): void` prints each failure prefixed by `checker`, then exits 2; returns silently when none.
  - `requireScanned(checker: string, scanned: number, io?): void` exits 2 with a message when `scanned === 0`.
  - `resultLine(checker: string, info: {ruleset: string, scanned: number, detail: string}): string` returns `` `${checker}: ruleset ${ruleset}; ${scanned} file(s) scanned; ${detail}` ``.
- Produces, in `scripts/lib/temp-dir.mjs`: `export const TEMP_ROOT: string` (absolute path of `temp/` at the repository root, built from `import.meta.url`, never from the working directory) and `export function makeTempDir(label: string): string` (creates `TEMP_ROOT` when absent, then a unique subfolder named `<label>-<random suffix>` with `mkdtempSync`, and returns its absolute path; throws `Error` whose message contains `label` when `label` is empty or contains `/` or `\`; never deletes anything).
- Produces, in each of the five checkers: `export const SELF_TEST_SPECIMENS: Specimen[]`, `export const selfTestJudge`, `export function rulesetOf(): string`. The direct-entry `main` calls `runSelfTest`, then scans, then `requireScanned`, and prints `resultLine(...)` for both a clean and a failing run. Self-tests run in `main` only, never at import.
- `scanDebugCode(path, text)` returns `{findings}` only: the `exempt` count and the `EXAMPLE_MARK` pattern are removed, and a line is never exempt.

- [ ] **Step 1: Write the failing tests.** In `scripts/lib/checker-harness.test.mjs`:

```js
import { test, expect } from "vitest";
import { rulesetId, selfTestFailures, runSelfTest, requireScanned, resultLine } from "./checker-harness.mjs";

const specimens = [
  { label: "banned", input: 1, finding: true },
  { label: "clean", input: 2, finding: false },
];

test("rulesetId is 8 lowercase hex characters", () => {
  expect(rulesetId("a", /b/i, 3)).toMatch(/^[0-9a-f]{8}$/);
});
test("rulesetId ignores line-ending differences in a source string", () => {
  expect(rulesetId("a\nb")).toBe(rulesetId("a\r\nb"));
});
test("rulesetId hashes a function by its source", () => {
  expect(rulesetId(() => 1)).not.toBe(rulesetId(() => 2));
});
test("rulesetId changes with a pattern, a flag, an added part and a reordering", () => {
  expect(rulesetId(/a/)).not.toBe(rulesetId(/b/));
  expect(rulesetId(/a/)).not.toBe(rulesetId(/a/i));
  expect(rulesetId("x")).not.toBe(rulesetId("x", "y"));
  expect(rulesetId("x", "y")).not.toBe(rulesetId("y", "x"));
});
test("rulesetId hashes a Set independently of insertion order", () => {
  expect(rulesetId(new Set(["a", "b"]))).toBe(rulesetId(new Set(["b", "a"])));
});
test("selfTestFailures names each misjudged specimen", () => {
  expect(selfTestFailures(specimens, (n) => n === 1)).toEqual([]);
  expect(selfTestFailures(specimens, () => false)).toEqual(["banned: expected a finding, got none"]);
  expect(selfTestFailures(specimens, () => true)).toEqual(["clean: expected no finding, got one"]);
});
test("runSelfTest exits 2 and prints the failure when a specimen is misjudged", () => {
  const out = [];
  let code = null;
  runSelfTest("lint:x", specimens, () => false, { error: (m) => out.push(m), exit: (c) => { code = c; } });
  expect(code).toBe(2);
  expect(out.join("\n")).toContain("lint:x");
  expect(out.join("\n")).toContain("banned: expected a finding, got none");
});
test("runSelfTest stays silent when every specimen is judged as labelled", () => {
  let code = null;
  runSelfTest("lint:x", specimens, (n) => n === 1, { error: () => {}, exit: (c) => { code = c; } });
  expect(code).toBeNull();
});
test("requireScanned exits 2 for zero and not for a positive count", () => {
  let code = null;
  requireScanned("lint:x", 0, { error: () => {}, exit: (c) => { code = c; } });
  expect(code).toBe(2);
  code = null;
  requireScanned("lint:x", 3, { error: () => {}, exit: (c) => { code = c; } });
  expect(code).toBeNull();
});
test("resultLine puts the ruleset id and scanned count before the detail", () => {
  expect(resultLine("lint:x", { ruleset: "0123abcd", scanned: 7, detail: "0 error(s)" })).toBe(
    "lint:x: ruleset 0123abcd; 7 file(s) scanned; 0 error(s)",
  );
});
```

  In `scripts/lib/temp-dir.test.mjs` (imports `statSync` from `node:fs`; `dirname`, `isAbsolute`, `join`, `relative`, `resolve` from `node:path`; `fileURLToPath` from `node:url`; `spawnSync` from `node:child_process`):

```js
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

test("TEMP_ROOT is the temp folder at the repository root", () => {
  expect(TEMP_ROOT).toBe(join(REPO_ROOT, "temp"));
});
test("makeTempDir returns distinct absolute folders under TEMP_ROOT named after the label", () => {
  const a = makeTempDir("probe");
  const b = makeTempDir("probe");
  expect(a).not.toBe(b);
  expect(isAbsolute(a)).toBe(true);
  expect(relative(TEMP_ROOT, a).startsWith("probe-")).toBe(true);
  expect(statSync(a).isDirectory()).toBe(true);
});
test("makeTempDir refuses an empty label and a label holding a path separator", () => {
  expect(() => makeTempDir("")).toThrow(/label/);
  expect(() => makeTempDir("a/b")).toThrow(/label/);
  expect(() => makeTempDir("a\\b")).toThrow(/label/);
});
test("git ignores the temp folder", () => {
  expect(spawnSync("git", ["check-ignore", "-q", "temp/probe"], { cwd: REPO_ROOT }).status).toBe(0);
});
```

- [ ] **Step 2: Run to verify failure.** `pnpm exec vitest run scripts/lib/checker-harness.test.mjs scripts/lib/temp-dir.test.mjs`. Expected: FAIL, modules not found.
- [ ] **Step 3: Implement** `scripts/lib/checker-harness.mjs` with the five signatures above (`io` defaults: `error = console.error`, `exit = process.exit`) and `scripts/lib/temp-dir.mjs` with the two exports above.
- [ ] **Step 4: Re-run.** Expected: 14 tests PASS (10 harness, 4 temp-dir).
- [ ] **Step 5: Write the failing per-checker tests.** In each of the five test files add these tests (names adapted), with the specimen tables below. Specimens are written literally:

```js
test("self-test specimens are judged as labelled and cover both outcomes", () => {
  expect(selfTestFailures(SELF_TEST_SPECIMENS, selfTestJudge)).toEqual([]);
  expect(SELF_TEST_SPECIMENS.some((s) => s.finding)).toBe(true);
  expect(SELF_TEST_SPECIMENS.some((s) => !s.finding)).toBe(true);
});
test("rulesetOf is 8 hex characters", () => {
  expect(rulesetOf()).toMatch(/^[0-9a-f]{8}$/);
});
test("running the checker prints its ruleset id beside the result", () => {
  const r = spawnSync(process.execPath, [SCRIPT_PATH], { encoding: "utf8" });
  expect(r.status).not.toBe(2);
  expect(`${r.stdout}${r.stderr}`).toMatch(/ruleset [0-9a-f]{8}/);
});
```

`SCRIPT_PATH` is `fileURLToPath(new URL("./<checker>.mjs", import.meta.url))`; the spawn runs from the repository root (`cwd` is the vitest working directory). For `check-binary-size.mjs` the spawn test is omitted (it needs a release binary); its other two tests stay.

| Checker | judge input | finding specimens | clean specimens | `rulesetId` parts |
|---|---|---|---|---|
| `check-debug-code.mjs` | `{path, text}`; `selfTestJudge = ({path, text}) => scanDebugCode(path, text).findings.length > 0` | `src/a.rs` with `dbg!(x);`; `src/c.ts` with `console.log(x);`; `src/a.rs` with `// let x = compute();` | `src/a.rs` with `tracing::debug!(?x, "m");`; `src/a/tests.rs` with `println!("a");` | `scanDebugCode`, `RUST_TEST_PATH`, `SCRIPT_EXT`, `CALL_SHAPE`, `STATEMENT_SHAPE` |
| `check-inline-tests.mjs` | text; `scanInlineTests(text).length > 0` | `"#[cfg(test)]\nmod t {\n}\n"` | `"#[cfg(test)]\nmod t;\n"`; `"#[cfg(test)]\nfn helper() {}\n"` | `scanInlineTests`, `ATTR`, `ANY_ATTR`, `MOD_BODY` |
| `check-module-docs.mjs` | text; `scanModuleDocs(text).length > 0` | `"/// doc\nmod m;\n"` | `"mod m;\n"`; `"// plain\nmod m;\n"` | `scanModuleDocs`, `opensOuterDoc`, `stripAttributes`, `MOD_ITEM`, `DOC_ATTR_BODY` |
| `check-file-lines.mjs` | `{lines, allowed}`; judge calls `evaluate({files: [{path: "src/a.rs", lines}], allow: allowed ? [{path: "src/a.rs"}] : []}).length > 0` | `{lines: SOFT_LIMIT + 1, allowed: false}`; `{lines: HARD_LIMIT + 1, allowed: true}`; `{lines: SOFT_LIMIT, allowed: true}` (stale entry) | `{lines: SOFT_LIMIT, allowed: false}`; `{lines: SOFT_LIMIT + 1, allowed: true}` | `evaluate`, `countLines`, `isCovered`, `parseAllowlist`, `SOFT_LIMIT`, `HARD_LIMIT`, `ROOTS`, `COVERED_EXTS`, `GENERATED_ROOT`, `ALLOWLIST` |
| `check-binary-size.mjs` | number; `!checkBinarySize(size).ok` | `SIZE_LIMIT_BYTES` | `SIZE_LIMIT_BYTES - 1` | `checkBinarySize`, `binaryNameForPlatform`, `SIZE_LIMIT_BYTES` |

  In `scripts/check-debug-code.test.mjs` also replace the existing test that pins the marker exemption (the one whose title says the marker exempts a specimen line) with:

```js
test("a print macro outside tests is reported on every line that holds one", () => {
  const r = scanDebugCode("src/a.rs", 'println!("a");\nprintln!("b");');
  expect(r.findings.map((f) => f.line)).toEqual([1, 2]);
});
```

  Then use Grep for `exempt` over `scripts/check-debug-code.test.mjs` and delete every remaining assertion on the removed `exempt` count.
- [ ] **Step 6: Run the five suites.** Expected: FAIL (exports missing).
- [ ] **Step 7: Wire each checker.** Per the Interfaces block. In `check-debug-code.mjs` delete `EXAMPLE_MARK`, the `exempt` counter and the sentence in the header comment about the marker. Result line formats (detail text after `resultLine`'s fixed prefix): debug-code `<e> error(s)`; inline-tests `<e> error(s)`; module-docs `<e> error(s)` (its `runGate` returns 2 for zero files); file-size `<m> allowlisted, <e> error(s)`; binary-size `<size> bytes against <SIZE_LIMIT_BYTES>` with `scanned: 1`. Keep each checker's checker name prefix (`lint:debug-code`, `lint:inline-tests`, `lint:module-docs`, `lint:file-size`, `lint:binary-size`). `check-binary-size.mjs` keeps exit 1 for a missing binary and runs its self-test before measuring. Use Grep over `scripts/*.test.mjs` for the old log text and update any assertion that pins it.
- [ ] **Step 8: Run** `pnpm run test:scripts`. Expected: all PASS.
- [ ] **Step 9: Run** `pnpm lint:comments` and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 10: Commit.** `git add scripts` then `git commit -m "Add checker harness with self-test, ruleset id and zero-scan guard" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 11: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0 (the folder is gone).

---

### Task 2: Tracking-document roles in the documentation-sync gate

Prepares Task 8: the widened comment scan reads every string literal, so a gate may not spell tracking-document file names as literals. Existing code reused: `scripts/check-doc-sync.mjs` and `scripts/lib/tracking-docs.json`. Today 20 literals in the script and 23 in its test name the documents.

**Files:**
- Modify: `scripts/lib/tracking-docs.json`, `scripts/check-doc-sync.mjs`, `scripts/check-doc-sync.test.mjs`

**Interfaces:**
- Produces: each entry of `tracking-docs.json` gains `"role"`, one of `roadmap`, `history`, `deferrals`, `open-bugs`, `closed-bugs`, `findings` (PLAN.md = roadmap, HISTORY.md = history, TODO.md = deferrals, OPEN_BUGS.md = open-bugs, CLOSED_BUGS.md = closed-bugs, POST_WORK_FINDINGS.md = findings). The `title` and `purpose` text is canonical and must not change.
- In `check-doc-sync.mjs`: `export const ROLES: string[]` (the six names above, in that order); `export function docNameForRole(role: string): string` (throws `Error` naming the role when no entry has it); `export function docPathForRole(role: string): string` returns `` `${DOCS_DIR}/${name}` `` with a forward slash. `TODO_FILE` and `HISTORY_FILE` keep their names and values, now derived through `docPathForRole("deferrals")` and `docPathForRole("history")`. `checkTrackingFile(name, text)` keeps its signature and dispatches on `CANONICAL[name].role`.

- [ ] **Step 1: Write the failing tests** in `scripts/check-doc-sync.test.mjs`:

```js
import { ROLES, docNameForRole, docPathForRole, CANONICAL, TODO_FILE, HISTORY_FILE } from "./check-doc-sync.mjs";

test("every tracking document has exactly one role and every role is used once", () => {
  const roles = Object.values(CANONICAL).map((d) => d.role);
  expect([...roles].sort()).toEqual([...ROLES].sort());
});
test("docNameForRole returns the file name whose entry carries the role", () => {
  for (const role of ROLES) expect(CANONICAL[docNameForRole(role)].role).toBe(role);
});
test("docNameForRole throws on an unknown role", () => {
  expect(() => docNameForRole("nonsense")).toThrow(/nonsense/);
});
test("docPathForRole and the exported file paths agree", () => {
  expect(docPathForRole("deferrals")).toBe(TODO_FILE);
  expect(docPathForRole("history")).toBe(HISTORY_FILE);
  expect(TODO_FILE.startsWith("docs/")).toBe(true);
});
```

Then replace every tracking-document file-name literal in the existing tests of this file by `docNameForRole("<role>")` (for example the first argument of `checkTrackingFile`, `bugOverlap` inputs that build text, and `Object.keys` lookups). Expected behavior of every existing test is unchanged.
- [ ] **Step 2: Run** `pnpm exec vitest run scripts/check-doc-sync.test.mjs`. Expected: FAIL (`ROLES` undefined).
- [ ] **Step 3: Implement** the JSON roles and the exports. Replace every document-name literal in `check-doc-sync.mjs` (comparisons `name === ...`, `texts[...]` lookups, the `liveDocs` list, the `fail("docs/OPEN_BUGS.md", ...)` call, the `HISTORY.md` and `TODO.md` lookups) with role lookups. Branch tracking-document checks on the role.
- [ ] **Step 4: Run** the suite. Expected: PASS.
- [ ] **Step 5: Verify no document-name literal remains.** Run Grep with pattern `["'`][A-Za-z_/]*[A-Z_]+\.md["'`]` over `scripts/check-doc-sync.mjs` and `scripts/check-doc-sync.test.mjs`. Expected: no match inside a string literal.
- [ ] **Step 6: Run** `pnpm lint:doc-sync` and `pnpm gate:commit`. Expected: PASS, output unchanged.
- [ ] **Step 7: Commit.** `git add scripts` then `git commit -m "Derive tracking document names from roles in the documentation-sync gate" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 3: Harness applied to settings-privacy, documentation-sync and gate-manifest

Item 6, second half, first part. Existing code reused: `scanPrivacy` (`scripts/check-tracked-settings-privacy.mjs`), `checkTrackingFile`, `bugOverlap`, `unloggedTodos`, `isAppendOnly` (`scripts/check-doc-sync.mjs`), `diffManifest` (`scripts/check-gate-manifest.mjs`). This task also removes the in-source `EXAMPLE:` marker from `unloggedTodos` (a `TODO:` inside a string literal is not a comment, so no test specimen needs the marker).

**Files:**
- Modify: `scripts/check-tracked-settings-privacy.mjs`, `scripts/check-doc-sync.mjs`, `scripts/check-gate-manifest.mjs` and their `.test.mjs` files.

**Interfaces:**
- Consumes: `rulesetId`, `selfTestFailures`, `runSelfTest`, `requireScanned`, `resultLine`, `Specimen` from `scripts/lib/checker-harness.mjs` (Task 1); `docNameForRole`, `CANONICAL` from Task 2.
- Produces in each of the three: `SELF_TEST_SPECIMENS`, `selfTestJudge`, `rulesetOf()` exactly as in Task 1. `check-tracked-settings-privacy.mjs` also gains `function main(): void` (its direct-entry body moves into it). `unloggedTodos(source, todoLog)` keeps its signature and no longer skips any line by marker.

- [ ] **Step 1: Write the failing tests** in the three test files: the three tests of Task 1 Step 5 (same wording; spawn test included for all three). In `scripts/check-doc-sync.test.mjs` also replace the test titled "a quoted marker token and an EXAMPLE specimen are not deferrals" with:

```js
test("a quoted marker token is not a deferral", () => {
  expect(unloggedTodos("// the `TODO: x` form is banned", "")).toEqual([]);
});
```

Specimen tables (written literally except the profile path, which the identity checker would flag in a tracked file; that one is built from parts next to a comment naming the checker):

| Checker | judge | finding specimens | clean specimens | `rulesetId` parts |
|---|---|---|---|---|
| privacy | `{text, markdown}` → `scanPrivacy(text, {markdown}).length > 0` | text from parts `["/ho", "me/someone"].join("")` (comment: built from parts because the identity checker flags a profile path in a tracked file); text `dev@example.org`; text `password = "xxxxxxxxxx"` | markdown fenced block (`` "```\n" + path + "\n```" ``, `markdown: true`) holding the same built path text; prose `"no secrets here"` | `scanPrivacy`, each `RULES` entry (`kind`, `re.source`, `re.flags`), `[...EXCLUDED_FILES].sort()` |
| doc-sync | a thunk `() => boolean`; `selfTestJudge = (thunk) => thunk()` | roadmap document with a status word (`checkTrackingFile(docNameForRole("roadmap"), header + "\n- Work that was finished.\n").length > 0`, header built from `CANONICAL`); `bugOverlap(x, x).length > 0` for one shared bug line; `unloggedTodos("// TODO: do a thing", "").length > 0`; `!isAppendOnly("a\n", "b\n")` | roadmap with `"- Build the registry.\n"`; `unloggedTodos("// TODO: do a thing", "do a thing").length === 0` | `checkTrackingFile`, `bugOverlap`, `pathReferences`, `unloggedTodos`, `isAppendOnly`, each `PLAN_BANNED` entry (`name`, `re.source`), `CANONICAL`, `FINDING_STATUSES`, `BUG_LINE`, `FINDING_LINE`, `HEADING`, `LIST_ITEM` |
| gate-manifest | `{steps, entries}` → sum of the four `diffManifest(steps, entries)` array lengths `> 0` | a step with no entry; an entry with no step; a `setup` entry with empty `reason`; a `commit` entry whose command holds the text `${{ matrix.os }}` | one step with its matching `commit` entry | `diffManifest`, `unrunnableLocalEntries`, `parseGateManifest`, `parseWorkflowRunSteps`, `normCommand`, `listWorkflowFiles`, `UNRESOLVED_EXPRESSION`, `RUNNER_ONLY_VAR`, `TIERS`, `REASONED_TIERS`, `TOP_KEY`, `JOB`, `JOB_ENV`, `STEP_START`, `ENV_KEY`, `RUN_INLINE`, `RUN_BLOCK` |

Step and entry objects have the shapes `check-gate-manifest.test.mjs` already builds (`{workflow, job, command, line, multiline, env}` and `{workflow, job, command, tier, reason, line}`).
- [ ] **Step 2: Run** the three suites. Expected: FAIL.
- [ ] **Step 3: Wire each checker** per Task 1 Step 7: self-test first, `requireScanned` (scanned count: privacy = files, doc-sync = tracking documents plus source files read, gate-manifest = workflow files), then the existing logic, with `resultLine` on both the clean and failing path (privacy and gate-manifest print it to stderr on failure). In `check-doc-sync.mjs` delete the early return in `unloggedTodos` that skips a line carrying the marker. Keep every existing message otherwise.
- [ ] **Step 4: Run** `pnpm run test:scripts`. Expected: PASS.
- [ ] **Step 5: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 6: Commit.** `git add scripts` then `git commit -m "Add self-test and ruleset id to the privacy, documentation-sync and manifest checkers" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 7: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 4: Suppression checker made testable, with self-test and ruleset ID

Item 6, second half, second part. Existing code reused: `scripts/check-lint-allowances.mjs` (a top-level script that runs on import and has no test file). It is refactored into exported pure functions, then given tests, the self-test and the ruleset ID. Behavior stays identical except that the in-source `EXAMPLE:` marker is removed (it exempted nothing on the tree). The allowlist reader moves to a shared module so the comment-scan list in Task 7 reuses it.

**Files:**
- Create: `scripts/lib/declared-names.mjs`, `scripts/lib/declared-names.test.mjs`, `scripts/lib/allowlist-toml.mjs`, `scripts/lib/allowlist-toml.test.mjs`, `scripts/check-lint-allowances.test.mjs`
- Modify: `scripts/check-lint-allowances.mjs`

**Interfaces:**
- Consumes: harness (Task 1); `splitLine` (`scripts/lib/comment-span.mjs`); `isDirectEntry`; `ROOTS` imported from `scripts/check-file-lines.mjs` (replacing the private copy).
- Produces in `scripts/lib/allowlist-toml.mjs`: `export function parseAllowlistToml(text: string, sourceName: string): Array<Record<string, string>>`. It accepts only `[[allow]]` tables of `key = "value"` lines (keys match `[a-z_]+`, values double-quoted); blank lines and `#` lines are ignored; CRLF is accepted; `\"` and `\\` inside a value are unescaped. Any other line, or a key before the first table, throws `Error` whose message is `<sourceName>:<line>: cannot parse. Expected [[allow]] or key = "value".`
- Produces in `scripts/lib/declared-names.mjs`: `export const DECLARATION_PATTERNS: RegExp[]` (the four declaration regexes that today are `DECL[0]` to `DECL[3]`: item keywords, const and static, impl, JavaScript declarations) and `export function declName(line: string): string | null` (first declaration name on a line; `null` for comments, attributes and blank lines; the fifth loose pattern of today's `DECL` stays inside `declName` and is not exported).
- Produces in `check-lint-allowances.mjs`: `export const SUPPRESSIONS`, `export const MANIFESTS`; `export function itemOf(lines: string[], i: number): string`; `export function scanSuppressions(path: string, text: string): {hits: Array<{file: string, item: string, lint: string, line: number, text: string}>}`; `export function scanManifest(file: string, text: string): Array<{file: string, line?: number, why: string}>` (the `clippy.toml` presence case is decided by the caller: `scanManifest("clippy.toml", "")` returns the single repo-wide-thresholds finding); `export function evaluateAllowances(input: {hits, allow, lowered}): {unlisted, stale, unreasoned, malformed, lowered}`; plus `SELF_TEST_SPECIMENS`, `selfTestJudge`, `rulesetOf()`; `function main(): void` guarded by `isDirectEntry`. The `EXAMPLE_EXEMPT` pattern, the `exempted` count and the trailing marker on the ESLint pattern line are removed.

- [ ] **Step 1: Record a baseline.** Run `node scripts/check-lint-allowances.mjs` and keep the output line for comparison (expected: `No unapproved lint suppressions. <n> file(s) scanned, 0 allowlisted.`, before the ruleset text is added).
- [ ] **Step 2: Write the failing tests.** In `scripts/lib/allowlist-toml.test.mjs`:

```js
test("reads [[allow]] tables of quoted values, skipping blank and comment lines", () => {
  const text = '# c\n\n[[allow]]\nfile = "a"\nitem = "b"\n[[allow]]\nfile = "c"\n';
  expect(parseAllowlistToml(text, "x.toml")).toEqual([{ file: "a", item: "b" }, { file: "c" }]);
});
test("a CRLF file parses like an LF file", () => {
  expect(parseAllowlistToml('[[allow]]\r\nfile = "a"\r\n', "x.toml")).toEqual([{ file: "a" }]);
});
test("an escaped quote and an escaped backslash are unescaped", () => {
  const text = '[[allow]]\nfile = "a"\ntext = "say \\"hi\\" and C:\\\\x"\n';
  expect(parseAllowlistToml(text, "x.toml")[0].text).toBe('say "hi" and C:\\x');
});
test("an unparseable line and a key before the first table throw with the line number", () => {
  expect(() => parseAllowlistToml("garbage\n", "x.toml")).toThrow(/^x\.toml:1: cannot parse/);
  expect(() => parseAllowlistToml('file = "a"\n', "x.toml")).toThrow(/^x\.toml:1: cannot parse/);
  expect(() => parseAllowlistToml("[[allow]]\nfile = a\n", "x.toml")).toThrow(/^x\.toml:2: cannot parse/);
});
```

  In `scripts/check-lint-allowances.test.mjs`. Rust attribute, `@ts-ignore` and `#[expect` specimens are written literally (those patterns apply to `.rs`, `.ts` and `.svelte` files only, not to this `.mjs` file). The ESLint directive is built from parts because the suppression scan reads every line of a `.mjs` file for it; the line above `ESLINT` carries a comment saying so:

```js
const ALLOW = "#[allow(";
// Built from parts: the suppression scan matches an ESLint directive on any line of a script.
const ESLINT = ["eslint", "-disable-next-line"].join("");

test("a Rust allow attribute is reported with its item and lint", () => {
  const { hits } = scanSuppressions("src/a.rs", `${ALLOW}dead_code)]\nfn unused() {}\n`);
  expect(hits.map((h) => [h.item, h.lint])).toEqual([["unused", "dead_code"]]);
});
test("a grouped attribute yields one hit per lint", () => {
  const { hits } = scanSuppressions("src/a.rs", `${ALLOW}clippy::too_many_arguments, dead_code)]\nfn f() {}\n`);
  expect(hits.map((h) => h.lint)).toEqual(["clippy::too_many_arguments", "dead_code"]);
});
test("an expect attribute is a suppression too", () => {
  expect(scanSuppressions("src/a.rs", "#[expect(dead_code)]\nfn f() {}\n").hits).toHaveLength(1);
});
test("a module-level attribute names the module as its item", () => {
  expect(scanSuppressions("src/a.rs", "#![allow(unused)]\n").hits[0].item).toBe("<module>");
});
test("an attribute quoted in a doc comment is not a suppression", () => {
  expect(scanSuppressions("src/a.rs", `/// ${ALLOW}dead_code)]\nfn f() {}\n`).hits).toEqual([]);
});
test("an eslint directive and a ts-ignore are reported by their specific rule", () => {
  expect(scanSuppressions("scripts/a.mjs", `// ${ESLINT} no-console\nconsole.log(1);\n`).hits[0].lint).toBe("no-console");
  expect(scanSuppressions("src/a.ts", "// @ts-ignore\nconst x = 1;\n").hits[0].lint).toBe("@ts-ignore");
});
test("a file extension with no suppression form is not scanned", () => {
  expect(scanSuppressions("README.md", `${ALLOW}dead_code)]`).hits).toEqual([]);
});
test("evaluateAllowances flags unlisted, stale, unreasoned and incomplete entries", () => {
  const hit = { file: "src/a.rs", item: "f", lint: "dead_code", line: 1, text: "" };
  expect(evaluateAllowances({ hits: [hit], allow: [], lowered: [] }).unlisted).toHaveLength(1);
  const entry = { file: "src/a.rs", item: "f", lint: "dead_code", reason: "r" };
  expect(evaluateAllowances({ hits: [hit], allow: [entry], lowered: [] }).unlisted).toHaveLength(0);
  expect(evaluateAllowances({ hits: [], allow: [entry], lowered: [] }).stale).toHaveLength(1);
  expect(evaluateAllowances({ hits: [hit], allow: [{ ...entry, reason: " " }], lowered: [] }).unreasoned).toHaveLength(1);
  expect(evaluateAllowances({ hits: [], allow: [{ file: "x" }], lowered: [] }).malformed).toHaveLength(1);
});
test("scanManifest flags a lint table and a disabled rule", () => {
  expect(scanManifest("Cargo.toml", '[lints.rust]\nunused = "allow"\n')).toHaveLength(1);
  expect(scanManifest("eslint.config.js", '  "no-console": "off",\n')).toHaveLength(1);
  expect(scanManifest("Cargo.toml", "[workspace]\n")).toEqual([]);
  expect(scanManifest("clippy.toml", "")).toHaveLength(1);
});
```

  In `scripts/lib/declared-names.test.mjs`: `declName("pub fn load_file(path: &str) {")` is `"load_file"`; `declName("export const parse = () => {")` is `"parse"`; `declName("// fn commented()")` is `null`; `declName("#[derive(Debug)]")` is `null`. Add the three self-test and ruleset tests of Task 1 Step 5 to the main test file (spawn test included). Specimens: finding `{path: "src/a.rs", text: "#[allow(dead_code)]\nfn f() {}\n"}`; clean `{path: "src/a.rs", text: "fn f() {}\n"}`; clean the doc-comment form; `rulesetId` parts: `scanSuppressions`, `scanManifest`, `evaluateAllowances`, `itemOf`, `declName`, `parseAllowlistToml`, each `SUPPRESSIONS` entry (`name`, `exts`, `re.source`, `extract` source), `DECLARATION_PATTERNS`, `MANIFESTS`, `SKIP_DIRS`, `ROOTS`.
- [ ] **Step 3: Run** the three suites. Expected: FAIL.
- [ ] **Step 4: Implement** the move into `declared-names.mjs` and `allowlist-toml.mjs` and the refactor, preserving behavior. `main` loads the allowlist through `parseAllowlistToml` (a throw prints the message and exits 2), keeps `--report`, and prints the existing summary plus the `ruleset` text from `resultLine` on both the clean and failing path. Zero scanned files already exits 2 and stays so. The two-character escape `\\` is now unescaped in addition to `\"`; the suppression allowlist holds no backslash, so no verdict changes.
- [ ] **Step 5: Run** the suites and `node scripts/check-lint-allowances.mjs`. Expected: PASS; output equals the Step 1 baseline plus `ruleset <id>`.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add scripts` then `git commit -m "Make the suppression checker testable and give it a self-test and ruleset id" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 5: Identity checker made testable, with self-test and ruleset ID

Item 6, second half, third part. Existing code reused: `scripts/check-identity.mjs`, a top-level script whose functions are private and which derives personal tokens from the global git identity at import.

**Permission and limit.** The project rules say never to edit `scripts/check-identity.mjs` to pass a finding. The project owner has ruled that this plan may edit it for exactly these purposes: export its functions and move its top-level body into a guarded `main` so it can be tested; add the self-test and the ruleset ID; and (Task 13) delete its first-line shebang. Its patterns (`WIN_PROFILE`, `POSIX_PROFILE`, `EMAIL`, `SESSION_URL`), allowlists (`PLACEHOLDER_USERS`, `RESERVED_DOMAIN`, `NOREPLY_AUTHOR`, `NOREPLY_VENDOR`), `MIN_TOKEN_LEN`, messages, modes and exit codes must not change. This task's tests prove unchanged verdicts on a fixed specimen set whose expected values are captured from the script before the edit.

**Files:**
- Create: `scripts/check-identity.test.mjs`
- Modify: `scripts/check-identity.mjs`

**Interfaces:**
- Consumes: harness (Task 1), `runGit`, `makeTempDir` (Task 1).
- Produces: `export function scanText(text: string, personal?: RegExp[]): string[]` (default empty list; the personal-token regexes are built by `export function personalTokenPatterns(): RegExp[]`, called only from `main`); `export function scanPatch(patch: string, label: string, violations: string[], personal?: RegExp[]): void`; `export function scanCommitIdentity(ident: string, role: string, violations: string[], personal?: RegExp[]): void`; `SELF_TEST_SPECIMENS`, `selfTestJudge`, `rulesetOf()`; `function main(): void` guarded by `isDirectEntry` (the git hooks call `node scripts/check-identity.mjs --staged|--message|--push`, so the command line and exit codes stay as they are).

- [ ] **Step 1: Capture the baseline from the unmodified script.** Create the folder `temp/identity-baseline/` and write `temp/identity-baseline/capture.mjs`. It reads `scripts/check-identity.mjs`, cuts the text at the line that starts `const [mode, arg] =`, drops the shebang line, replaces the import specifier `./lib/run-git.mjs` with the file URL of `scripts/lib/run-git.mjs`, appends `export { scanText, scanPatch, scanCommitIdentity };`, writes the result to `temp/identity-baseline/original.mjs` and imports it. It then evaluates the specimen table of Step 2 (same labels and inputs; `scanText` for the text rows, `scanCommitIdentity` with the roles shown, `scanPatch` with label `range`) and prints the results as JSON. Run it as `CI=1 GIT_CONFIG_GLOBAL=<path of an empty file in temp/identity-baseline> node temp/identity-baseline/capture.mjs` so no personal token is derived. Expected: every result equals the expected column of the Step 2 table. If any differs, stop and report the difference; the table was derived by reading the script and the captured value wins.
- [ ] **Step 2: Write the failing tests** in `scripts/check-identity.test.mjs`. The profile paths, the off-domain addresses and the session trailer are built from parts (comment above the helpers: built from parts because the identity checker flags these forms in any tracked line):

```js
// Built from parts: the identity checker flags these forms on any tracked line.
const WIN = (user) => ["C:", "\\Users\\", user].join("");
const WIN_FWD = (user) => ["C:/Users", "/", user, "/x"].join("");
const HOME = (user) => ["/ho", "me/", user].join("");
const MAIL = (user, domain) => [user, "@", domain].join("");
const TRAILER = ["Claude", "-Session: x"].join("");
const LINK = ["https://claude.ai/code/", "session_x"].join("");

const TEXT_SPECIMENS = [
  ["windows real user", `path ${WIN("realperson")} here`, ['local profile path "re***"']],
  ["windows placeholder user", WIN("winuser"), []],
  ["windows variable user", WIN("%USERNAME%"), []],
  ["windows short user", WIN("abc"), ['local profile path "***"']],
  ["forward-slash windows path", WIN_FWD("realperson"), ['local profile path "re***"', 'local profile path "re***"']],
  ["posix home real user", HOME("realperson"), ['local profile path "re***"']],
  ["posix home placeholder", HOME("runner"), []],
  ["address outside reserved domains", MAIL("dev", "corp-mail.com"), ['email address "de***@corp-mail.com"']],
  ["reserved test domain", MAIL("dev", "example.com"), []],
  ["noreply author", MAIL("123+login", "users.noreply.github.com"), []],
  ["vendor noreply", MAIL("noreply", "anthropic.com"), []],
  ["session trailer", TRAILER, ["account-linked session URL or trailer"]],
  ["session link", LINK, ["account-linked session URL or trailer"]],
  ["path and address together", `${WIN("realperson")} ${MAIL("dev", "corp-mail.com")}`, ['local profile path "re***"', 'email address "de***@corp-mail.com"']],
  ["plain text", "ordinary text", []],
];

test.each(TEXT_SPECIMENS)("scanText verdict is unchanged: %s", (_label, text, expected) => {
  expect(scanText(text)).toEqual(expected);
});
test("a personal token passed in is flagged on a word boundary only", () => {
  const personal = [/(?<![A-Za-z0-9])zorbl(?![A-Za-z0-9])/i];
  expect(scanText("by Zorbl today", personal)).toHaveLength(1);
  expect(scanText("zorblx", personal)).toEqual([]);
});
test("scanCommitIdentity verdicts are unchanged", () => {
  const author = [];
  scanCommitIdentity(`Some Name <${MAIL("a", "corp-mail.com")}>`, "author", author);
  expect(author).toEqual(["author email is not a GitHub noreply address: a@***..."]);
  const committer = [];
  scanCommitIdentity(`Some Name <${MAIL("123+login", "users.noreply.github.com")}>`, "committer", committer);
  expect(committer).toEqual([]);
});
test("scanPatch attributes a hit to its commit, file and line", () => {
  const v = [];
  scanPatch(`@@COMMIT abcdef1234567\n+++ b/src/a.rs\n@@ -0,0 +4 @@\n+${WIN("realperson")}\n`, "range", v);
  expect(v).toEqual(['abcdef1 src/a.rs:4: local profile path "re***"']);
});
test("--message mode keeps its exit codes and output", () => {
  const dir = makeTempDir("identity-message");
  const run = (text) => {
    const file = join(dir, "msg.txt");
    writeFileSync(file, text);
    return spawnSync(process.execPath, [SCRIPT_PATH, "--message", file], { encoding: "utf8", env: { ...process.env, CI: "1" } });
  };
  const bad = run(`note ${WIN("realperson")}\n`);
  expect(bad.status).toBe(1);
  expect(bad.stderr).toContain('commit message contains local profile path "re***"');
  const good = run("ordinary subject\n");
  expect(good.status).toBe(0);
  expect(good.stdout).toMatch(/ruleset [0-9a-f]{8}/);
  expect(spawnSync(process.execPath, [SCRIPT_PATH], { encoding: "utf8" }).status).toBe(2);
});
```

  Plus the three self-test and ruleset tests of Task 1 Step 5 (no spawn test of the default run; the script reads git state). Specimens: finding profile path, finding off-domain address, finding session trailer (all built with the helpers above); clean placeholder-user path, clean reserved-domain address, clean noreply address. `rulesetId` parts: `scanText`, `scanPatch`, `scanCommitIdentity`, `isPlaceholderUser`, `WIN_PROFILE`, `POSIX_PROFILE`, `EMAIL`, `SESSION_URL`, `RESERVED_DOMAIN`, `NOREPLY_AUTHOR`, `[...NOREPLY_VENDOR].sort()`, `[...PLACEHOLDER_USERS].sort()`, `MIN_TOKEN_LEN`. Personal tokens are excluded: they depend on the machine.
- [ ] **Step 3: Run** `pnpm exec vitest run scripts/check-identity.test.mjs`. Expected: FAIL.
- [ ] **Step 4: Refactor and wire.** `main` runs `runSelfTest` first, then dispatches the four modes unchanged, and prints `resultLine("lint:identity", {ruleset, scanned, detail})` to stdout on success (scanned = number of text units: 1 for `--message`, the commit count for `--all` and `--push`, 1 for `--staged`) and the ruleset ID inside the failure banner. `requireScanned` is not called: a push that only deletes a branch scans nothing and must pass. Make no other change to patterns, allowlists, messages or exit codes.
- [ ] **Step 5: Run** `pnpm run test:scripts` and `node scripts/check-identity.mjs --all`. Expected: PASS and exit 0 with a `ruleset` line.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add scripts` then `git commit -m "Make the identity checker testable and give it a self-test and ruleset id" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 6: Shared comment pattern file and loader (item 1, pattern file)

Existing code reused: the `BANNED` array, `separatorFlexible`, `separatorOnlyClass`, `bannedMatchesIn`, `assertNoGlobalPatterns` in `scripts/check-comment-refs.mjs`. They move to a shared library so the write-time hook (Task 9) can load them without importing a gate script. The array becomes `.claude/comment-scan-patterns.txt`. This task also brings `.claude/hooks` into the gate roots, so the hook scripts are scanned. The self-test, ruleset ID and exemption list for `check-comment-refs.mjs` arrive in Task 7. The in-source marker is untouched here.

**Files:**
- Create: `.claude/comment-scan-patterns.txt`, `scripts/lib/comment-patterns.mjs`, `scripts/lib/comment-patterns.test.mjs`
- Modify: `scripts/check-comment-refs.mjs`, `scripts/check-comment-refs.test.mjs`, `scripts/check-file-lines.mjs` (`ROOTS`), `.claude/hooks/guard-git.mjs` (one comment)

**Interfaces:**
- Consumes: `norm`, `under`, `EXAMPLE_EXEMPT`, `GENERATED_ROOT` from `scripts/lib/gate-corpus.mjs`; `makeTempDir` (Task 1) in tests.
- Produces in `scripts/lib/comment-patterns.mjs`:
  - `export const PATTERN_PATH: string` absolute path of `.claude/comment-scan-patterns.txt`, built from `import.meta.url`, never from the working directory.
  - `export function parsePatternFile(text: string, sourceName: string): PatternEntry[]` where `PatternEntry = {name: string, re: RegExp, identifier: boolean, caseSensitive: boolean, line: number}`. Format: one `LABEL => REGEX` per line; blank lines and lines starting with `#` ignored; CRLF accepted. A label may end in the suffixes ` (identifier)` and ` (case-sensitive)` in either order; the suffixes are stripped from `name` and set the two flags. Entries compile with flag `i` unless `caseSensitive`. A line with no ` => `, an empty expression, or an expression that does not compile throws `Error` whose message starts `<sourceName>:<line>:`.
  - `export function loadPatterns(path?: string): PatternEntry[]` reads UTF-8 and parses; a missing or unreadable file throws.
  - `export function separatorFlexible`, `separatorOnlyClass`, `bannedMatchesIn`, `assertNoGlobalPatterns` with unchanged signatures and behavior (moved).
- Produces in `scripts/check-comment-refs.mjs`: `export const BANNED: PatternEntry[]` (the non-identifier entries of the loaded file; `name` and `re` are the fields existing tests use), `export const IDENTIFIER_PATTERNS: PatternEntry[]` (empty until Task 8). The existing exports (`scanContent`, `selectFiles`, `gateFileSet`, `instrumentComponents`, `instrumentFingerprint`, `instrumentHashInput`, `separatorFlexible`, `separatorOnlyClass`, `bannedMatchesIn`, `assertNoGlobalPatterns`) stay importable from this module (re-exports for the moved ones). If the pattern file cannot be loaded, `scanContent` throws the load error and `main` prints it and exits 2.

- [ ] **Step 1: Capture the current ban list** before any edit. Create the folder `temp/comment-patterns/` and write `temp/comment-patterns/capture-bans.mjs`, which imports `BANNED` from `scripts/check-comment-refs.mjs` and writes `[name, re.source, re.flags]` for every entry to `temp/comment-patterns/bans-before.json`. Run it.
- [ ] **Step 2: Write the failing tests** in `scripts/lib/comment-patterns.test.mjs`:

```js
test("parsePatternFile skips blank and comment lines and reads LABEL => REGEX", () => {
  const e = parsePatternFile("# note\n\nmarker word => \\bfoo\\b\n", "p.txt");
  expect(e).toHaveLength(1);
  expect(e[0]).toMatchObject({ name: "marker word", identifier: false, caseSensitive: false, line: 3 });
  expect(e[0].re.flags).toBe("i");
});
test("label suffixes set the identifier and case-sensitive flags in either order", () => {
  const e = parsePatternFile("a (identifier) (case-sensitive) => x\nb (case-sensitive) (identifier) => y\n", "p.txt");
  expect(e.map((x) => [x.name, x.identifier, x.caseSensitive, x.re.flags])).toEqual([
    ["a", true, true, ""], ["b", true, true, ""],
  ]);
});
test("a CRLF file parses like an LF file", () => {
  expect(parsePatternFile("a => x\r\nb => y\r\n", "p.txt").map((x) => x.name)).toEqual(["a", "b"]);
});
test("a line without a separator, with an empty expression or with an invalid expression throws with its line", () => {
  expect(() => parsePatternFile("ok => x\nno separator here\n", "p.txt")).toThrow(/^p\.txt:2:/);
  expect(() => parsePatternFile("a =>   \n", "p.txt")).toThrow(/^p\.txt:1:/);
  expect(() => parsePatternFile("a => (unclosed\n", "p.txt")).toThrow(/^p\.txt:1:/);
});
test("PATTERN_PATH is absolute, independent of the working directory, and named for the repository scan", () => {
  expect(isAbsolute(PATTERN_PATH)).toBe(true);
  expect(PATTERN_PATH.endsWith(join(".claude", "comment-scan-patterns.txt"))).toBe(true);
});
test("no pattern file under the user-level guard's name exists in the project", () => {
  expect(existsSync(join(dirname(PATTERN_PATH), "comment-meta-patterns.txt"))).toBe(false);
});
test("loadPatterns throws for a missing file", () => {
  expect(() => loadPatterns(join(makeTempDir("patterns"), "absent.txt"))).toThrow();
});
test("the real pattern file loads, holds no global-flag entry and has distinct labels", () => {
  const e = loadPatterns();
  expect(e.length).toBeGreaterThanOrEqual(22);
  expect(() => assertNoGlobalPatterns({ file: e })).not.toThrow();
  expect(new Set(e.map((x) => `${x.name}|${x.identifier}`)).size).toBe(e.length);
});
```

  Also move the separator and match tests (`separatorFlexible`, `separatorOnlyClass`, `bannedMatchesIn`, `assertNoGlobalPatterns`) from `scripts/check-comment-refs.test.mjs` into this file, import them from `./comment-patterns.mjs`, and keep `check-comment-refs.test.mjs` importing the rest. Their specimen lines keep whatever marker they carry now; Task 7 removes the marker and lists them.
- [ ] **Step 3: Run** both suites. Expected: FAIL (module missing).
- [ ] **Step 4: Implement** `scripts/lib/comment-patterns.mjs` (functions moved verbatim, then the three new ones).
- [ ] **Step 5: Create** `.claude/comment-scan-patterns.txt` from the Step 1 JSON. Header: `#` lines stating the format, the two label suffixes, that matching is case-insensitive unless the label says otherwise, and that blank and `#` lines are ignored. Then one line per former `BANNED` entry, in the same order: `<name> => <re.source>`, with the suffix ` (case-sensitive)` on each entry whose old flags did not contain `i`. Carry each entry's rationale (the collision it avoids, its residual limits) over as `#` lines above it, reworded as present-tense statements with no document names and without any line-marker prefix. Case-sensitivity uses a label suffix because inline regex modifiers are not available on Node 22, the version CI runs.
- [ ] **Step 6: Edit `check-comment-refs.mjs`**: delete the inline array and the moved functions, import them, load the file once (catching the error into a module variable), export `BANNED` and `IDENTIFIER_PATTERNS`, and extend `INSTRUMENT_COMPONENTS` with the loaded entries (`name`, `re.source`, `re.flags`, flags `identifier` and `caseSensitive`).
- [ ] **Step 7: Prove equivalence.** Write `temp/comment-patterns/compare-bans.mjs`, which imports the new `BANNED` and compares it with `temp/comment-patterns/bans-before.json`: same count, same order, same `name`, same `re.source`, and flags `i` exactly where the old flags had `i`. Run it. Expected output: `equal: <n> entries`.
- [ ] **Step 8: Add `".claude/hooks"` to `ROOTS`** in `scripts/check-file-lines.mjs`. Run `pnpm lint:comments` and `pnpm lint:file-size`. Expected: one finding at the typedef documentation in `.claude/hooks/guard-git.mjs` (kind `unnamed spec reference`); rewrite that comment so it names the returned structure without the flagged phrase. Re-run both. Expected: PASS.
- [ ] **Step 9: Run** `pnpm run test:scripts` (all PASS), then `pnpm gate:commit` (PASS).
- [ ] **Step 10: Commit.** `git add .claude scripts` then `git commit -m "Move the comment bans into a shared pattern file and loader" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 11: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 7: Comment-scan exemption list, removal of the in-source marker, harness for the comment scan (item 1, exemption; item 6, comment scan)

The widened scan (Task 8) reads every string literal, so honest strings and every deliberate banned specimen in a checker test trip it. The in-source `EXAMPLE:` line marker is replaced by a tracked list the owner approves. Existing code reused: `parseAllowlistToml` (Task 4); the shape of `evaluateAllowances` in `scripts/check-lint-allowances.mjs` (unlisted, stale, unreasoned, malformed) as the model; `scanContent`, `selectFiles`, `gateFileSet`, `instrumentFingerprint` in `scripts/check-comment-refs.mjs`. This task also gives `check-comment-refs.mjs` its self-test and ruleset ID.

**Files:**
- Create: `.claude/comment-scan-allowlist.toml`, `scripts/lib/comment-scan-allowlist.mjs`, `scripts/lib/comment-scan-allowlist.test.mjs`
- Modify: `scripts/check-comment-refs.mjs`, `scripts/check-comment-refs.test.mjs`, `scripts/lib/comment-patterns.test.mjs`, `scripts/lib/gate-corpus.mjs` (delete `EXAMPLE_EXEMPT`), `.claude/CLAUDE.md` (the `pnpm lint:comments` row), `docs/TODO.md`

**Interfaces:**
- Consumes: `parseAllowlistToml` (Task 4); harness (Task 1); Task 6 exports.
- Produces in `scripts/lib/comment-scan-allowlist.mjs`:
  - `export const ALLOWLIST_PATH: string` absolute path of `.claude/comment-scan-allowlist.toml`, built from `import.meta.url`.
  - `export const SPECIMEN_REASON = /\bspecimen set for ([A-Za-z0-9_./-]+\.mjs)/` (capture group 1 is the named checker path; a reason does not wrap that path in backticks).
  - `/** @typedef {{entry: number, file: string, form: "text"|"fixture"|"file", text?: string, fixture?: string, reason: string}} ScanAllowEntry */` (`entry` is the 1-based position of the `[[allow]]` table).
  - `export function parseScanAllowlist(text: string, sourceName: string): {entries: ScanAllowEntry[], problems: Array<{entry: number, kind: "INCOMPLETE ENTRY" | "EMPTY REASON", detail: string}>}`. An unparseable line throws (from `parseAllowlistToml`). A table is `INCOMPLETE ENTRY` when `file` is missing or blank, when it does not hold exactly one of `text` (non-empty), `fixture` (non-empty) and `scope` (which must equal `file`), or when it has a key other than `file`, `text`, `fixture`, `scope`, `reason`; it is `EMPTY REASON` when `reason` is missing or blank. A table with a problem is not in `entries`.
  - `export function loadScanAllowlist(path?: string): {entries: ScanAllowEntry[], problems: Array<...>}` reads UTF-8 and parses with `parseScanAllowlist`; a missing or unreadable file throws.
  - `export function fixtureSpan(text: string, name: string): {first: number, last: number} | null` (1-based inclusive line numbers). The declaration starts at the first line matching `^(?:export\s+)?const\s+<name>\b` at column 0. When that line ends with `;` the span is that line. Otherwise it ends at the first later line that starts at column 0 with `]`, `}`, `)` or a backtick and ends with `;`. No declaration or no end line gives `null`. CRLF is accepted.
  - `export function evaluateScanAllowances(input: {hits: Array<{path: string, line: number, kind: string, text: string, match: string}>, entries: ScanAllowEntry[], readText: (path: string) => string, trackedPaths: Set<string>}): {unlisted: hit[], covered: number, stale: ScanAllowEntry[], badBlanket: Array<{entry: number, problem: string}>, unresolved: ScanAllowEntry[]}`. A `text` entry covers a hit whose `path` equals `file` and whose `match` equals `text` exactly (case-sensitive). A `fixture` entry covers a hit whose `path` equals `file` and whose `line` lies inside `fixtureSpan(readText(file), fixture)`. A `file` entry covers every hit whose `path` equals `file`, including a file-name hit (line 0). A blanket entry (`fixture` or `file` form) is invalid, listed in `badBlanket`, and covers nothing when: its reason does not match `SPECIMEN_REASON`; the checker path the reason names is not in `trackedPaths` or does not start with `scripts/` or `.claude/hooks/`; its `file` form names a file that does not end `.test.mjs`; or its `fixture` form names a file that does not end `.mjs`. An entry whose `file` is not in `trackedPaths` is stale and its file is never read. A `fixture` entry whose span is `null` is in `unresolved` and covers nothing. An entry that covers zero hits is in `stale`. `covered` counts hits covered by at least one valid entry; `unlisted` holds the rest.
  - `readText` is called only for a tracked `fixture` entry.
- Produces in `scripts/check-comment-refs.mjs`: `scanContent(content: string): {hits: Array<{line: number, kind: string, text: string, match: string}>}` (the `exempted` count is gone); `SELF_TEST_SPECIMENS`, `selfTestJudge = (text) => scanContent(text).hits.length > 0`, `rulesetOf(entries?: ScanAllowEntry[]): string` (default: `loadScanAllowlist().entries`; the id is `rulesetId(instrumentFingerprint(), evaluateScanAllowances, parseScanAllowlist, fixtureSpan, SPECIMEN_REASON, entries.map((e) => [e.file, e.form, e.text ?? "", e.fixture ?? ""]))`, so adding or removing an entry changes the id). `main` loads the list first (a read or parse failure prints its message and exits 2; the `problems` it returns are reported as findings in the default report, exit 1), runs `runSelfTest`, scans, passes only the entries whose `file` is inside the `--scope` prefixes to `evaluateScanAllowances` (all entries when no scope), then reports. Every mode (`--by-area`, `--json`, `--cover`, the default report) works on `unlisted` hits. The printed label `instrument` becomes `ruleset`, and the provenance line reads `ruleset <id>; <n> file(s) scanned; <k> hit(s) covered by <m> allowlist entr(ies)`. The default failing report adds the sections `NOT LISTED`, `STALE ENTRY`, `EMPTY REASON`, `INCOMPLETE ENTRY`, `INVALID BLANKET ENTRY`, `UNRESOLVED FIXTURE`, each naming the entry number and file; any non-empty section is exit 1. The JSON output replaces `exempted` with `allowlisted` (the covered count).

- [ ] **Step 1: Write the failing library tests** in `scripts/lib/comment-scan-allowlist.test.mjs`. The matched texts used are neutral words (`alpha`, `beta`) so the file holds no banned form:

```js
const REASON = "specimen set for scripts/check-comment-refs.mjs: every string here is input text for that checker's tests and holds a banned form on purpose";
const FIXTURE_FILE = ["const OTHER = 1;", "export const SPECIMENS = [", '  "alpha",', "];", "const AFTER = 2;"].join("\n");
const TRACKED = new Set(["scripts/check-comment-refs.mjs", "scripts/a.test.mjs", "scripts/b.mjs", "src/a.rs"]);
const hit = (path, match, line = 1) => ({ path, line, kind: "k", text: "t", match });
const run = (hits, entries, extra = {}) =>
  evaluateScanAllowances({ hits, entries, readText: () => FIXTURE_FILE, trackedPaths: TRACKED, ...extra });
const textEntry = { entry: 1, file: "scripts/b.mjs", form: "text", text: "alpha", reason: "r" };
const fixtureEntry = { entry: 1, file: "scripts/check-comment-refs.mjs", form: "fixture", fixture: "SPECIMENS", reason: REASON };
const fileEntry = { entry: 1, file: "scripts/a.test.mjs", form: "file", reason: REASON };

const LIST = [
  "# header", "",
  "[[allow]]", 'file = "scripts/b.mjs"', 'text = "alpha"', 'reason = "r1"', "",
  "[[allow]]", 'file = "scripts/a.test.mjs"', 'scope = "file"', `reason = "${REASON}"`, "",
  "[[allow]]", 'file = "scripts/check-comment-refs.mjs"', 'fixture = "SPECIMENS"', `reason = "${REASON}"`, "",
].join("\n");

test("parseScanAllowlist reads the three forms in file order with 1-based entry numbers", () => {
  const { entries, problems } = parseScanAllowlist(LIST, "l.toml");
  expect(problems).toEqual([]);
  expect(entries.map((e) => [e.entry, e.form, e.file])).toEqual([
    [1, "text", "scripts/b.mjs"], [2, "file", "scripts/a.test.mjs"], [3, "fixture", "scripts/check-comment-refs.mjs"],
  ]);
  expect(entries[0].text).toBe("alpha");
  expect(entries[2].fixture).toBe("SPECIMENS");
});
test("parseScanAllowlist throws on an unparseable line with its line number", () => {
  expect(() => parseScanAllowlist("garbage\n", "l.toml")).toThrow(/^l\.toml:1: cannot parse/);
});
test("incomplete and unreasoned tables are reported by entry number and excluded", () => {
  const t = [
    "[[allow]]", 'file = "a.mjs"', 'reason = "r"',
    "[[allow]]", 'file = "a.mjs"', 'text = "x"', 'scope = "file"', 'reason = "r"',
    "[[allow]]", 'file = "a.mjs"', 'scope = "dir"', 'reason = "r"',
    "[[allow]]", 'text = "x"', 'reason = "r"',
    "[[allow]]", 'file = "a.mjs"', 'text = "x"', 'line = "3"', 'reason = "r"',
    "[[allow]]", 'file = "a.mjs"', 'text = "x"', 'reason = "  "',
    "[[allow]]", 'file = "a.mjs"', 'text = ""', 'reason = "r"',
  ].join("\n");
  const { entries, problems } = parseScanAllowlist(t, "l.toml");
  expect(problems.map((p) => [p.entry, p.kind])).toEqual([
    [1, "INCOMPLETE ENTRY"], [2, "INCOMPLETE ENTRY"], [3, "INCOMPLETE ENTRY"], [4, "INCOMPLETE ENTRY"],
    [5, "INCOMPLETE ENTRY"], [6, "EMPTY REASON"], [7, "INCOMPLETE ENTRY"],
  ]);
  expect(entries).toEqual([]);
});
test("the real list file parses with no problems", () => {
  expect(isAbsolute(ALLOWLIST_PATH)).toBe(true);
  expect(loadScanAllowlist().problems).toEqual([]);
});
test("loadScanAllowlist throws for a missing file", () => {
  expect(() => loadScanAllowlist(join(makeTempDir("scan-allowlist"), "absent.toml"))).toThrow();
});
test("fixtureSpan spans a multi-line constant from its declaration to the closing line at column 0", () => {
  expect(fixtureSpan(FIXTURE_FILE, "SPECIMENS")).toEqual({ first: 2, last: 4 });
});
test("fixtureSpan spans a one-line constant and accepts CRLF", () => {
  expect(fixtureSpan("const A = 1;\nconst B = 2;\n", "B")).toEqual({ first: 2, last: 2 });
  expect(fixtureSpan("const S = [\r\n  1,\r\n];\r\n", "S")).toEqual({ first: 1, last: 3 });
});
test("fixtureSpan matches the whole name, at column 0 only", () => {
  expect(fixtureSpan("const SPEC_MORE = [\n];\n", "SPEC")).toBeNull();
  expect(fixtureSpan("  const SPEC = [\n];\n", "SPEC")).toBeNull();
});
test("fixtureSpan ignores indented and unterminated inner closers and returns null when the end is missing", () => {
  expect(fixtureSpan('const S = [\n  ["a"],\n  { b: 1 },\n  x();\n];\nconst T = 1;\n', "S")).toEqual({ first: 1, last: 5 });
  expect(fixtureSpan("const S = [\n  1,\n", "S")).toBeNull();
});
test("a text entry covers hits with that exact text in that file and nothing else", () => {
  const r = run([hit("scripts/b.mjs", "alpha"), hit("scripts/b.mjs", "beta"), hit("src/a.rs", "alpha")], [textEntry]);
  expect(r.covered).toBe(1);
  expect(r.unlisted.map((h) => [h.path, h.match])).toEqual([["scripts/b.mjs", "beta"], ["src/a.rs", "alpha"]]);
  expect(r.stale).toEqual([]);
});
test("a text entry is case-sensitive", () => {
  expect(run([hit("scripts/b.mjs", "Alpha")], [textEntry]).unlisted).toHaveLength(1);
});
test("an entry that covers no hit is stale, whatever its form", () => {
  expect(run([], [textEntry]).stale).toHaveLength(1);
  expect(run([hit("scripts/check-comment-refs.mjs", "alpha", 9)], [fixtureEntry]).stale).toHaveLength(1);
  expect(run([], [fileEntry]).stale).toHaveLength(1);
});
test("an entry for an untracked file is stale and its file is never read", () => {
  const entry = { ...fixtureEntry, file: "scripts/gone.mjs" };
  const r = run([], [entry], { readText: () => { throw new Error("must not read"); } });
  expect(r.stale).toEqual([entry]);
});
test("a fixture entry covers only hits whose line is inside the constant", () => {
  const r = run([hit("scripts/check-comment-refs.mjs", "alpha", 3), hit("scripts/check-comment-refs.mjs", "alpha", 5)], [fixtureEntry]);
  expect(r.covered).toBe(1);
  expect(r.unlisted.map((h) => h.line)).toEqual([5]);
});
test("a file entry covers every hit in the test file, a file-name hit included", () => {
  const r = run([hit("scripts/a.test.mjs", "alpha", 7), hit("scripts/a.test.mjs", "beta", 0), hit("scripts/b.mjs", "alpha")], [fileEntry]);
  expect(r.covered).toBe(2);
  expect(r.unlisted).toHaveLength(1);
});
test("a blanket entry whose reason does not name a specimen set for a tracked checker or hook covers nothing", () => {
  for (const reason of ["fixtures", "specimen set for scripts/missing.mjs: x", "specimen set for docs/x.mjs: x"]) {
    const r = run([hit("scripts/a.test.mjs", "alpha")], [{ ...fileEntry, reason }]);
    expect(r.badBlanket).toHaveLength(1);
    expect(r.covered).toBe(0);
    expect(r.unlisted).toHaveLength(1);
  }
});
test("a file entry on a file that is not a test file is invalid, and a fixture entry on a non-mjs file is invalid", () => {
  expect(run([hit("scripts/b.mjs", "alpha")], [{ ...fileEntry, file: "scripts/b.mjs" }]).badBlanket).toHaveLength(1);
  expect(run([hit("src/a.rs", "alpha", 3)], [{ ...fixtureEntry, file: "src/a.rs" }]).badBlanket).toHaveLength(1);
});
test("a fixture whose constant is missing is reported as unresolved and covers nothing", () => {
  const r = run([hit("scripts/check-comment-refs.mjs", "alpha", 3)], [{ ...fixtureEntry, fixture: "MISSING" }]);
  expect(r.unresolved).toHaveLength(1);
  expect(r.covered).toBe(0);
});
```

- [ ] **Step 2: Run** `pnpm exec vitest run scripts/lib/comment-scan-allowlist.test.mjs`. Expected: FAIL, module not found.
- [ ] **Step 3: Implement** `scripts/lib/comment-scan-allowlist.mjs` per the Interfaces block (JSDoc on each export).
- [ ] **Step 4: Create** `.claude/comment-scan-allowlist.toml` holding only `#` header lines: the file is the only exemption from `pnpm lint:comments`; entry forms and their keys; entries are keyed by file and exact text, fixture name or whole test file, never by line number; an entry the scan no longer needs fails the scan; every entry needs the owner's explicit approval and an agent-written entry stays open until the owner rules on it under the pending-rulings list of the deferral backlog. Re-run the library suite. Expected: PASS.
- [ ] **Step 5: Write the failing checker tests** in `scripts/check-comment-refs.test.mjs`. Add the three self-test and ruleset tests of Task 1 Step 5 (spawn test included), then:

```js
test("rulesetOf changes when the exemption list changes", () => {
  const entry = { entry: 1, file: "scripts/b.mjs", form: "text", text: "alpha", reason: "r" };
  expect(rulesetOf([entry])).not.toBe(rulesetOf([]));
  expect(rulesetOf([entry])).toBe(rulesetOf([{ ...entry }]));
});
```

  Remove the in-source marker from this test file: delete every test that exists to exercise the marker (the test that destructures `exempted` and any test titled for the marker), delete every trailing `// EXAMPLE:` marker and every `EXAMPLE:` prefix on a comment line, and drop `exempted` from every destructuring. Use Grep for `EXAMPLE` and `exempted` over the file until neither matches. Do not reword specimens. Specimens are written as they are, literally.
- [ ] **Step 6: Run** the suite. Expected: FAIL (exports missing).
- [ ] **Step 7: Implement in `scripts/check-comment-refs.mjs`.** Remove the `EXAMPLE_EXEMPT` import and every use of it, the `exempted` returns of `subjectGroups` and `scanContent`, and the `EXAMPLE_EXEMPT` entry of `INSTRUMENT_COMPONENTS`; delete `EXAMPLE_EXEMPT` from `scripts/lib/gate-corpus.mjs` and rewrite the header comment of that module and the comment block in `check-comment-refs.mjs` that describe the marker so they say exemptions come from the tracked list. Add the list loading, harness wiring, `main` flow and report sections from the Interfaces block. Write the self-test specimens literally, in a top-level constant formatted so `fixtureSpan` finds it (declaration at column 0, closing `];` at column 0):

```js
export const SELF_TEST_SPECIMENS = [
  { label: "work-item id in a comment", input: "// Kept minimal for M8c-1.\n", finding: true },
  { label: "history narration in a comment", input: "// Previously this returned a list.\n", finding: true },
  { label: "plain comment", input: "// Uses a Set for O(1) lookups.\n", finding: false },
];
```

  Update the gate table in `.claude/CLAUDE.md`: the `pnpm lint:comments` row becomes ``a code comment or string literal refers to a process-assigned thing (a work-item ID, a tracking document, a date, history narration) and has no entry in `.claude/comment-scan-allowlist.toml`, or an entry is stale``. Use Grep over `scripts/*.test.mjs` for printed text that pins the old `instrument` label and update those assertions.
- [ ] **Step 8: Run** `pnpm exec vitest run scripts/check-comment-refs.test.mjs scripts/lib`. Expected: PASS.
- [ ] **Step 9: Migrate every site the removed marker covered.** Stage the task's files first (`git add .claude scripts docs`): the scan and the exemption list read the tracked list, so an unstaged new file is invisible to both. Run `pnpm lint:comments`. Expected: `NOT LISTED` findings for the lines the marker used to hide. Handle each file by this procedure: (a) a site that is accidental or can be reworded is rewritten; (b) the specimen constant `SELF_TEST_SPECIMENS` in `scripts/check-comment-refs.mjs` gets a `fixture` entry with the reason `specimen set for scripts/check-comment-refs.mjs: the strings in this constant are the self-test input for that checker and hold banned forms on purpose; reading them as findings would make the self-test fail.`; (c) a `*.test.mjs` file whose hits are deliberate banned specimens for a checker (expected: `scripts/check-comment-refs.test.mjs`, and `scripts/lib/comment-patterns.test.mjs` if it lists hits) gets a `scope = "file"` entry with the reason `specimen set for scripts/check-comment-refs.mjs: the strings in this file are input text for that checker's tests and most hold a banned form on purpose; reading them as findings would defeat the tests.`; (d) any other deliberate site gets a `text` entry copied from the report's `matched "..."` text, with a reason saying why that exact text cannot be reworded. Add an entry only for a file that actually lists hits, because an entry that matches nothing is stale and fails. Re-run until `pnpm lint:comments` prints `No ephemeral references.` with a `ruleset` line.
- [ ] **Step 10: Log the approval request.** Append under `## Owner rulings pending` in `docs/TODO.md` the item ``- Approve or reject each entry proposed in `.claude/comment-scan-allowlist.toml`.`` Run `pnpm lint:doc-sync`. Expected: PASS.
- [ ] **Step 11: Prove the marker is gone.** Use Grep for `EXAMPLE` over `scripts/`, `.claude/` and `src/` (all file types). Expected: no match. A match is a remaining use: remove it or list its site per Step 9.
- [ ] **Step 12: Run** `pnpm run test:scripts` (PASS), then `pnpm gate:commit` (PASS).
- [ ] **Step 13: Commit.** `git add .claude scripts docs` then `git commit -m "Replace the in-source comment-scan marker with a tracked exemption list" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 14: Report.** The task report ends with a section titled exactly "Entries awaiting owner approval": one item per entry in `.claude/comment-scan-allowlist.toml` (file, form, text or fixture name, reason). When no entry was added, the section says so.
- [ ] **Step 15: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 8: Extend the comment scan to string literals, declared identifiers and file names (item 2)

Existing code reused: `lineSubject`, `subjectGroups`, `scanContent`, `selectFiles`, `gateFileSet` in `scripts/check-comment-refs.mjs`, `DECLARATION_PATTERNS` from Task 4, and the exemption list from Task 7. What the scan lacks today: it reads only string literals that contain whitespace or sit in an assertion or test-name call, reads no identifiers, and reads no file names. The whitespace rule is a data-category exemption the kit forbids copying, so it is removed. Measured before Task 7: 90 whitespace-free literals match a ban (46 in `scripts/check-comment-refs.test.mjs`, 20 in `scripts/check-doc-sync.mjs` and 23 in its test, both cleared by Task 2, and 1 in `scripts/check-file-lines.test.mjs`); declared names and file names produce 0 matches with the identifier patterns below.

**Files:**
- Modify: `.claude/comment-scan-patterns.txt`, `.claude/CLAUDE.md` (the `pnpm lint:comments` row), `scripts/check-comment-refs.mjs`, `scripts/check-comment-refs.test.mjs`, `scripts/check-file-lines.test.mjs`, `scripts/lib/declared-names.mjs`, `scripts/lib/declared-names.test.mjs`

**Interfaces:**
- Consumes: Task 6 and Task 7 exports; `DECLARATION_PATTERNS`, `declName` (Task 4).
- Produces: `declaredNames(code: string): string[]` in `scripts/lib/declared-names.mjs` (every name declared on a code line: matches of the four `DECLARATION_PATTERNS` anywhere on the line, Rust `let [mut] name`, and Rust `pub name:` fields). In `check-comment-refs.mjs`: `scanContent(content: string, options?: {commentsOnly?: boolean}): {hits: Array<{line: number, kind: string, text: string, match: string}>}` (with `commentsOnly: true` only comment text is read); `scanFileName(path: string): Array<{kind: string, match: string}>` (the file base name without its last extension, against the identifier patterns); `IDENTIFIER_PATTERNS` now holds the four entries below; `gateFileSet` and `main` also report file-name hits as `path  [kind]  matched "x" in the file name`, as hits with line 0 that the exemption list can cover by `text` or `scope = "file"`.

Identifier lines appended to `.claude/comment-scan-patterns.txt` (each is one line; a trailing note says it matches identifiers and file names, not prose):

```
milestone or task id (identifier) (case-sensitive) => (?:^|[^A-Za-z0-9])(?:M\d+[a-z]?|m\d+[a-z]|[Tt]ask[-_]?\d+[a-z]?|[Mm]ilestone[-_]?\d+|[Pp]hase[-_]?\d+[a-z]?)(?![A-Za-z0-9])|(?<=[a-z])(?:M\d+[a-z]?|Task\d+[a-z]?|Milestone\d+|Phase\d+[a-z]?)(?![A-Za-z0-9])
review or tracker marker (identifier) (case-sensitive) => (?:^|[^A-Za-z0-9])(?:[Ss]weep|[Ff]inding|[Tt]icket|[Ee]pic|[Ss]print|[Ff]ix[-_]?[Rr]ound)[-_]?\d+(?![A-Za-z0-9])|(?<=[a-z])(?:Sweep|Finding|Ticket|Epic|Sprint|FixRound)\d+(?![A-Za-z0-9])
date (identifier) => (?<![0-9])20\d\d[-_]?(?:0[1-9]|1[0-2])[-_]?(?:0[1-9]|[12]\d|3[01])(?![0-9])
history narration (identifier) (case-sensitive) => (?:^|[^A-Za-z0-9])(?:(?:before|after|pre|post)[-_](?:fix|refactor|rewrite)|previously|formerly)(?![A-Za-z0-9])|(?:^|(?<=[a-z0-9]))(?:before|after|pre|post|Before|After|Pre|Post)(?:Fix|Refactor|Rewrite)(?![a-z])
```

(Lowercase `m\d+` needs a letter suffix so matrix element names such as `m00` and `m11` are not flagged; `prefix`, `postfix`, `step_two`, `phase`, `Taskbar`, `mat4`, `Vec2` and `sha256` are not flagged; each is a test below.)

- [ ] **Step 1: Write the failing tests.** In `scripts/check-comment-refs.test.mjs`. Specimens are written literally; `scripts/check-comment-refs.test.mjs` already has a whole-file entry from Task 7:

```js
test("a whitespace-free string literal is read like prose", () => {
  expect(kinds('const note = "previously";\n')).toEqual(["history narration"]);
});
test("a token-shaped literal that matches a ban is flagged", () => {
  expect(kinds('const label = "C1";\n')).toEqual(["local letter+digit marker"]);
});
test("a literal that is an import specifier or include argument is not scanned", () => {
  expect(scanContent('import x from "./docs/PLAN.md";\n').hits).toEqual([]);
  expect(scanContent('const m = await import("./docs/PLAN.md");\n').hits).toEqual([]);
  expect(scanContent('const s = include_str!("../docs/PLAN.md");\n').hits).toEqual([]);
});
test("commentsOnly skips literals and identifiers but still reads comments", () => {
  const code = 'const fixedInM8c = "previously";\n';
  expect(scanContent(code, { commentsOnly: true }).hits).toEqual([]);
  expect(scanContent("// Previously x.\n", { commentsOnly: true }).hits).toHaveLength(1);
});
test("declared identifiers matching a ban are flagged in Rust and JavaScript", () => {
  expect(kinds("fn m8c_fix() {}\n")).toEqual(["milestone or task id"]);
  expect(kinds("const fixedInM8c = 1;\n")).toEqual(["milestone or task id"]);
  expect(kinds("let previously_cached = 1;\n")).toEqual(["history narration"]);
  expect(kinds("pub struct ContactPhase2 {}\n")).toEqual(["milestone or task id"]);
  expect(kinds("const notes_20261112 = 1;\n")).toEqual(["date"]);
});
test("ordinary domain identifiers are not flagged", () => {
  for (const name of ["prefix_sum", "postfix", "step_two", "phase", "Taskbar", "mat4", "Vec2", "sha256", "m00", "m11", "round_trip", "findings"]) {
    expect(scanContent(`let ${name} = 1;\n`).hits, name).toEqual([]);
  }
});
test("scanFileName reads the base name only", () => {
  expect(scanFileName("scripts/m8c-notes.mjs").map((h) => h.kind)).toEqual(["milestone or task id"]);
  expect(scanFileName("scripts/notes-20261112.mjs").map((h) => h.kind)).toEqual(["date"]);
  expect(scanFileName("src/server/src/lib.rs")).toEqual([]);
  expect(scanFileName("m8c/clean.rs")).toEqual([]);
});
```

  Replace the existing test "a token-shaped string literal is program data, not a local marker" with the second test above. In `declared-names.test.mjs`: `declaredNames("pub fn a(b: u32) -> u32 { let mut c = 1; c }")` equals `["a", "c"]`; `declaredNames("pub struct S { pub width_mm: f64 }")` equals `["S", "width_mm"]`; `declaredNames("render(frame);")` equals `[]`.
- [ ] **Step 2: Run** both suites. Expected: FAIL.
- [ ] **Step 3: Implement.** Remove `PROSE_LITERAL` and `EXPLANATORY_STRING` and their entries in `INSTRUMENT_COMPONENTS` (and any test of them); `lineSubject` takes every literal except one that directly follows `from`, `import`, `import(`, `require(`, `include!(`, `include_str!(` or `include_bytes!(`; add `declaredNames`, the identifier pass in `scanContent` (code span per line), the `commentsOnly` option, `scanFileName`, the four pattern lines, and the `INSTRUMENT_COMPONENTS` entries for the new functions and the identifier list. In `main`, add each scanned path's `scanFileName` hits (line 0) to the hits passed to the exemption list. Update `instrumentComponents` expectations in the existing test. Update the `pnpm lint:comments` row of the gate table in `.claude/CLAUDE.md` to ``a code comment, string literal, declared identifier or file name refers to a process-assigned thing (a work-item ID, a tracking document, a date, history narration) and has no entry in `.claude/comment-scan-allowlist.toml`, or an entry is stale``.
- [ ] **Step 4: Run** `git add .claude scripts`, then `pnpm lint:comments`. Expected: findings in `scripts/check-file-lines.test.mjs` (1) and in files added by Tasks 1 to 7; the literals in `scripts/check-comment-refs.test.mjs` are covered by its whole-file entry. Fix each finding by Task 7 Step 9's procedure: rewrite the site, or for a deliberate specimen in a checker test or fixture write it literally and add an entry. In `scripts/check-file-lines.test.mjs` replace the documentation-folder path with `"assets/guide.md"`. Do not split, join or encode any string to avoid a finding.
- [ ] **Step 5: Run** `pnpm lint:comments`. Expected: `No ephemeral references.` with a `ruleset` line. Then `pnpm run test:scripts`. Expected: PASS.
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add .claude scripts` then `git commit -m "Extend the comment scan to every string literal, declared identifier and file name" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Report.** The task report ends with a section titled exactly "Entries awaiting owner approval" listing each entry this task added to `.claude/comment-scan-allowlist.toml` (file, form, text or fixture name, reason), or saying none was added.
- [ ] **Step 9: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 9: Write-time comment guard hook (item 1, hook)

Check result: `.claude/hooks/` holds `guard-git.mjs` and `skill-path-hint.mjs`; `.claude/settings.json` registers only those two. No write-time comment guard exists in the project, so this task creates it. A guard at user scope (a Python script in the user's Claude folder) reads its own pattern file when installed, but it is not part of the repository and does not exist for other contributors or fresh clones. Existing code reused: `scanContent` with `commentsOnly` (Task 8), `COVERED_EXTS` (`scripts/check-file-lines.mjs`), `isDirectEntry`, and the fail-open structure of `.claude/hooks/skill-path-hint.mjs`. The hook reads the shared pattern file only; it never reads the exemption list, so a banned comment is denied in every covered file.

**Files:**
- Create: `.claude/hooks/comment-meta-guard.mjs`, `scripts/comment-meta-guard.test.mjs`
- Modify: `.claude/settings.json`

**Interfaces:**
- Consumes: `scanContent` (Task 8); `COVERED_EXTS` (`scripts/check-file-lines.mjs`); `makeTempDir` (Task 1) in tests.
- Produces: `export function addedText(payload: unknown): {path: string, text: string} | null` (`Edit` returns `tool_input.new_string`, `Write` returns `tool_input.content`; any other tool or missing field returns `null`); `export async function hookOutput(stdinText: string, scan?: (text: string, options: {commentsOnly: boolean}) => {hits: Array<{kind: string, text: string, line: number, match: string}>}): Promise<string>` returns the JSON string `{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"..."}}` when the added text, in a file whose extension is in `COVERED_EXTS`, has a comment hit, else `""`; every error returns `""`. The reason names the kind and the offending source line and tells the writer to state the constraint as a present-tense fact. The default `scan` is a dynamic import of `scanContent` from `scripts/check-comment-refs.mjs`.

- [ ] **Step 1: Write the failing tests** in `scripts/comment-meta-guard.test.mjs` (helper `run(payload, cwd)` spawns the hook with `process.execPath` and the payload on stdin; working directories come from `makeTempDir("guard-cwd")`). Specimens are written literally:

```js
const hit = { tool_name: "Edit", tool_input: { file_path: "src/server/src/lib.rs", new_string: "// Kept minimal for M8c-1.\n" } };
test("an Edit adding a work-item id to a Rust comment is denied with the offending line", () => {
  const r = run(hit, makeTempDir("guard-cwd"));
  expect(r.status).toBe(0);
  const out = JSON.parse(r.stdout);
  expect(out.hookSpecificOutput.permissionDecision).toBe("deny");
  expect(out.hookSpecificOutput.permissionDecisionReason).toContain("M8c-1");
});
test("the guard works when started from another working directory", () => {
  expect(run(hit, makeTempDir("guard-cwd")).stdout).not.toBe("");
});
test("a Write of clean comments prints nothing", () => {
  const p = { tool_name: "Write", tool_input: { file_path: "scripts/a.mjs", content: "// Uses a Set for O(1) lookups.\n" } };
  expect(run(p, makeTempDir("guard-cwd")).stdout).toBe("");
});
test("a ban inside a string literal is not denied at write time", () => {
  const p = { tool_name: "Edit", tool_input: { file_path: "scripts/a.mjs", new_string: 'const s = "previously";\n' } };
  expect(run(p, makeTempDir("guard-cwd")).stdout).toBe("");
});
test("a non-code file is not inspected", () => {
  const p = { tool_name: "Write", tool_input: { file_path: "docs/notes.md", content: "// Kept minimal for M8c-1.\n" } };
  expect(run(p, makeTempDir("guard-cwd")).stdout).toBe("");
});
test("a tool other than Edit and Write is ignored", () => {
  expect(addedText({ tool_name: "Read", tool_input: { file_path: "src/a.rs" } })).toBeNull();
});
test("malformed input and a throwing scan fail open", async () => {
  expect(await hookOutput("not json")).toBe("");
  expect(await hookOutput(JSON.stringify(hit), () => { throw new Error("broken pattern file"); })).toBe("");
});
test("settings.json registers the guard for Edit and Write", () => {
  const s = JSON.parse(readFileSync(SETTINGS_PATH, "utf8"));
  const entry = s.hooks.PreToolUse.find((e) => e.hooks.some((h) => h.command.includes("comment-meta-guard.mjs")));
  expect(entry.matcher).toBe("Edit|Write");
});
```

- [ ] **Step 2: Run** `pnpm exec vitest run scripts/comment-meta-guard.test.mjs`. Expected: FAIL.
- [ ] **Step 3: Implement** `.claude/hooks/comment-meta-guard.mjs`. The module header comment states: it inspects only the added text, only code files, only comment text; a deny is recoverable by rewriting the comment; it exits 0 on every error so it never blocks an edit; the pattern file is the same one the repository scan reads; it does not read the exemption list. Import `isDirectEntry` statically; import the scan and `COVERED_EXTS` dynamically inside the `try` of `hookOutput`. Direct entry reads stdin, writes `hookOutput`'s string, exits 0. Do not exit 2 anywhere.
- [ ] **Step 4: Register** in `.claude/settings.json` under `hooks.PreToolUse`: `{"matcher": "Edit|Write", "hooks": [{"type": "command", "command": "node \"$CLAUDE_PROJECT_DIR/.claude/hooks/comment-meta-guard.mjs\""}]}` beside the existing entry.
- [ ] **Step 5: Run** the suite. Expected: PASS.
- [ ] **Step 6: Run** `git add .claude scripts` (the exemption list accepts only a tracked checker path, and the scan sees only tracked files), then `pnpm lint:comments`. Expected: `NOT LISTED` findings for the banned specimens in `scripts/comment-meta-guard.test.mjs`. Add one `scope = "file"` entry to `.claude/comment-scan-allowlist.toml` for that file, with the reason `specimen set for .claude/hooks/comment-meta-guard.mjs: the strings in this file are the added text the hook is tested against, and most hold a banned form on purpose; reading them as findings would defeat the tests.` Re-run. Expected: `No ephemeral references.`
- [ ] **Step 7: Run** `pnpm gate:commit` (the hook file is now inside the scanned roots). Expected: PASS.
- [ ] **Step 8: Commit.** `git add .claude scripts` then `git commit -m "Add a write-time comment guard that reads the shared pattern file" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 9: Report.** The task report ends with a section titled exactly "Entries awaiting owner approval" listing the entry added in Step 6 (and any other this task added).
- [ ] **Step 10: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 10: Test-seam gate (item 3)

A public Rust item named like a test helper must not ship. Existing code reused: `splitLine` (`scripts/lib/comment-span.mjs`), `isRustSource`/`norm`/`under` (`scripts/lib/gate-corpus.mjs`), the `RUST_TEST_PATH` pattern currently private to `scripts/check-debug-code.mjs` (moved to the shared corpus module so both gates share one definition), and the `runGate` injection shape of `scripts/check-module-docs.mjs`. The kit's dependency-graph guards for shipping targets do not apply yet: the workspace has no features or shipping targets (listed in Task 15).

**Files:**
- Create: `scripts/check-test-seams.mjs`, `scripts/check-test-seams.test.mjs`
- Modify: `scripts/lib/gate-corpus.mjs`, `scripts/check-debug-code.mjs`, `package.json`, `scripts/gates.toml`, `.github/workflows/ci.yml`, `.claude/CLAUDE.md`

**Interfaces:**
- Consumes: harness (Task 1).
- Produces: in `gate-corpus.mjs` `export const RUST_TEST_PATH: RegExp` (unchanged expression) and `export function isRustTestPath(path: string): boolean`. In `check-test-seams.mjs`: `export const TEST_SEAM_NAME = /^test_|_for_tests?$|_for_testing$/`; `export function scanTestSeams(path: string, text: string): Array<{line: number, name: string}>`; `export function runGate(io: {listFiles: () => {ok: boolean, stdout?: string, message?: string}, readFile: (path: string) => string, log: (m: string) => void, error: (m: string) => void}): number` (0 clean, 1 findings, 2 unsound: a self-test failure is reported by `main` before `runGate`; `runGate` returns 2 for zero Rust files, a git failure, or a tracked file that cannot be read, naming the path); `SELF_TEST_SPECIMENS`, `selfTestJudge`, `rulesetOf()`.
- Behavior of `scanTestSeams`: reports `pub` items (any `pub` form including `pub(crate)`; kinds `fn`, `const`, `static`, `struct`, `enum`, `trait`, `type`, `mod`, `union`, and `pub name:` fields) whose name matches `TEST_SEAM_NAME`. It reads code spans only (comments and string literals never match). It returns nothing for a path where `isRustTestPath` is true. An item is test-only, and so not reported, when it is covered by `#[cfg(test)]`: the attribute applies to the next item, and when that item opens a brace block the whole block (found by brace counting with string and char literals removed) is test-only. Any other `cfg` (for example `cfg(any(test, feature = "x"))`) is not test-only. CRLF text is handled.

- [ ] **Step 1: Write the failing tests** in `scripts/check-test-seams.test.mjs`:

```js
const names = (path, text) => scanTestSeams(path, text).map((f) => f.name);
test("a public function named like a test helper is reported with its line", () => {
  expect(scanTestSeams("src/a/lib.rs", "\npub fn test_roundtrip() {}\n")).toEqual([{ line: 2, name: "test_roundtrip" }]);
});
test("the for_test, for_tests and for_testing suffixes are reported", () => {
  expect(names("src/a/lib.rs", "pub fn load_for_test() {}\npub fn build_for_tests() {}\npub fn x_for_testing() {}\n")).toEqual(["load_for_test", "build_for_tests", "x_for_testing"]);
});
test("restricted visibility and fields are public items too", () => {
  expect(names("src/a/lib.rs", "pub(crate) fn make_for_test() {}\npub struct S { pub test_mode: bool }\n")).toEqual(["make_for_test", "test_mode"]);
});
test("a private item and a name that merely contains test are not reported", () => {
  expect(names("src/a/lib.rs", "fn test_roundtrip() {}\npub fn attest_signature() {}\npub fn contest() {}\n")).toEqual([]);
});
test("an item under cfg(test) is not reported, nor is the body of a cfg(test) module", () => {
  const text = "#[cfg(test)]\npub fn test_a() {}\n#[cfg(test)]\nmod m {\n    pub fn helper_for_test() {\n        let s = \"}\";\n    }\n}\npub fn after_for_test() {}\n";
  expect(scanTestSeams("src/a/lib.rs", text)).toEqual([{ line: 9, name: "after_for_test" }]);
});
test("a cfg that includes a shipping configuration is not test-only", () => {
  expect(names("src/a/lib.rs", '#[cfg(any(test, feature = "x"))]\npub fn test_a() {}\n')).toEqual(["test_a"]);
});
test("comments and string literals never match", () => {
  expect(names("src/a/lib.rs", '// pub fn test_x() {}\nlet s = "pub fn test_y()";\n')).toEqual([]);
});
test("a file on a test path is skipped", () => {
  expect(names("src/server/src/tests.rs", "pub fn test_x() {}\n")).toEqual([]);
  expect(names("src/a/tests/case.rs", "pub fn test_x() {}\n")).toEqual([]);
});
test("CRLF text gives the same result", () => {
  expect(names("src/a/lib.rs", "pub fn test_roundtrip() {}\r\n")).toEqual(["test_roundtrip"]);
});
test("runGate exits 2 for zero files and for an unreadable tracked file, and 1 for a finding", () => {
  const io = (files, read) => ({ listFiles: () => ({ ok: true, stdout: files.join("\0") }), readFile: read, log: () => {}, error: () => {} });
  expect(runGate(io([], () => ""))).toBe(2);
  expect(runGate(io(["src/a.rs"], () => { throw Object.assign(new Error("gone"), { code: "ENOENT" }); }))).toBe(2);
  expect(runGate(io(["src/a.rs"], () => "pub fn test_x() {}\n"))).toBe(1);
  expect(runGate(io(["src/a.rs"], () => "pub fn run() {}\n"))).toBe(0);
});
```

Plus the three self-test and ruleset tests of Task 1 Step 5 (spawn test included). Specimens (written literally): finding `"pub fn test_x() {}"`; finding `"pub fn x_for_test() {}"`; clean `"#[cfg(test)]\npub fn test_x() {}"`; clean `"fn test_x() {}"`. `rulesetId` parts: `scanTestSeams`, `TEST_SEAM_NAME`, `RUST_TEST_PATH`, the public-item pattern, `splitLine`.
- [ ] **Step 2: Run** `pnpm exec vitest run scripts/check-test-seams.test.mjs`. Expected: FAIL.
- [ ] **Step 3: Implement** the move of `RUST_TEST_PATH` into `gate-corpus.mjs` (`check-debug-code.mjs` imports it) and `scripts/check-test-seams.mjs`. `main`: self-test, `runGate` over `git ls-files -z -- src`, output via `resultLine("lint:test-seams", ...)` with detail `<n> error(s)`.
- [ ] **Step 4: Register the gate.** `package.json`: `"lint:test-seams": "node scripts/check-test-seams.mjs"`. `scripts/gates.toml`: a `[[gate]]` for `ci.yml`, job `checks`, command `pnpm lint:test-seams`, tier `commit`, after the `pnpm lint:debug-code` entry. `ci.yml`: `- run: pnpm lint:test-seams` after `pnpm lint:debug-code` in job `checks`. `.claude/CLAUDE.md` gate table: row `pnpm lint:test-seams` / commit / `a public Rust item is named like a test helper (test_*, *_for_test, *_for_tests, *_for_testing) outside a test-only build`, after the `lint:debug-code` row.
- [ ] **Step 5: Run** `pnpm run test:scripts`, `pnpm lint:test-seams` (expected: `0 error(s)`, 3 Rust files, a `ruleset` id), `pnpm lint:gate-manifest` (PASS), then `git add .claude .github scripts package.json` and `pnpm lint:comments` (PASS; a finding in this task's files is fixed by Task 7 Step 9's procedure).
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add .claude .github scripts package.json` then `git commit -m "Add a gate against public test-helper items outside test-only builds" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Report.** If this task added any entry to `.claude/comment-scan-allowlist.toml`, the report ends with a section titled exactly "Entries awaiting owner approval" listing it; otherwise it says none was added.
- [ ] **Step 9: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 11: Permanent-delete test (item 4)

A test over every tracked script fails when a script calls a permanent-delete API, resolved through real import bindings. Existing code reused: the already-installed `typescript` package parses the scripts (no new dependency); `runGit` lists tracked files. This is a test, not a gate: `pnpm run test:scripts` already runs it, so it needs no manifest entry, script or CI step. No script deletes files today, so no recoverable-delete helper is built; the failure message tells the next script author to add one then.

**Files:**
- Create: `scripts/lib/permanent-delete.mjs`, `scripts/permanent-delete.test.mjs`
- Modify: `.claude/CLAUDE.md` (the `pnpm run test:scripts` row)

**Interfaces:**
- Produces: `export function findPermanentDeletes(path: string, text: string): Array<{line: number, call: string}>`. It parses with `typescript` (`ScriptKind.JS`) and reports a call when the callee resolves to one of: `rm`, `rmSync`, `rmdir`, `rmdirSync`, `unlink`, `unlinkSync` exported by the modules `fs`, `node:fs`, `fs/promises`, `node:fs/promises` (reached by a named import including aliases, a default import, a namespace import, `fs.promises.<name>`, destructuring of `require(...)` or of `await import(...)`, or element access with a string literal), or a call to `exec`, `execSync`, `execFile`, `execFileSync`, `spawn` or `spawnSync` from `child_process` or `node:child_process` whose first argument is a string literal whose first word (basename, `.exe` removed, case-insensitive) is one of `rm`, `rmdir`, `del`, `erase`, `rd`, `ri`, `unlink`, `shred`, `remove-item`. A local function that happens to be named `rm` is not reported. A first argument that is not a string literal is not resolvable and is not reported. `call` is the name of the API reached (an alias reports the original name, so `fs.promises.rm` and `import { rm as gone }` both report `rm`; a shell-out reports the child_process function, for example `execSync`).

- [ ] **Step 1: Write the failing tests** in `scripts/permanent-delete.test.mjs`:

```js
const calls = (src) => findPermanentDeletes("x.mjs", src).map((f) => f.call);
test("named, aliased, default and namespace imports of fs are resolved", () => {
  expect(calls('import { rmSync } from "node:fs";\nrmSync("a");\n')).toEqual(["rmSync"]);
  expect(calls('import { rmSync as gone } from "fs";\ngone("a");\n')).toEqual(["rmSync"]);
  expect(calls('import fs from "node:fs";\nfs.unlinkSync("a");\n')).toEqual(["unlinkSync"]);
  expect(calls('import * as fs from "node:fs";\nfs.rmdirSync("a");\n')).toEqual(["rmdirSync"]);
});
test("promise forms are resolved", () => {
  expect(calls('import { rm } from "node:fs/promises";\nawait rm("a");\n')).toEqual(["rm"]);
  expect(calls('import fs from "node:fs";\nawait fs.promises.rm("a");\n')).toEqual(["rm"]);
  expect(calls('const { unlink } = await import("node:fs/promises");\nawait unlink("a");\n')).toEqual(["unlink"]);
  expect(calls('const { rmSync } = require("node:fs");\nrmSync("a");\n')).toEqual(["rmSync"]);
  expect(calls('import fs from "node:fs";\nfs["rmSync"]("a");\n')).toEqual(["rmSync"]);
});
test("a shell-out to a delete command is reported", () => {
  expect(calls('import { execSync } from "node:child_process";\nexecSync("rm -rf build");\n')).toEqual(["execSync"]);
  expect(calls('import { spawnSync } from "child_process";\nspawnSync("Remove-Item", ["x"]);\n')).toEqual(["spawnSync"]);
  expect(calls('import { execFileSync } from "node:child_process";\nexecFileSync("git", ["status"]);\n')).toEqual([]);
});
test("an unrelated function that shares a name is not reported", () => {
  expect(calls("function rm(x) { return x; }\nrm(1);\n")).toEqual([]);
  expect(calls('import { readFileSync } from "node:fs";\nreadFileSync("a");\n')).toEqual([]);
  expect(calls("const list = []; list.rm();\n")).toEqual([]);
});
test("a name inside a comment or a string is not a call", () => {
  expect(calls('// rmSync("a")\nconst s = "unlinkSync(x)";\n')).toEqual([]);
});
test("a finding carries its 1-based line", () => {
  expect(findPermanentDeletes("x.mjs", 'import { rmSync } from "node:fs";\n\nrmSync("a");\n')[0].line).toBe(3);
});
test("no tracked script calls a permanent-delete API", () => {
  const listed = runGit(["ls-files", "-z"], "the tracked file list");
  expect(listed.ok).toBe(true);
  const scripts = listed.stdout.split("\0").filter((p) => /\.(mjs|cjs|js)$/.test(p));
  expect(scripts.length).toBeGreaterThan(0);
  const found = scripts.flatMap((p) => findPermanentDeletes(p, readFileSync(p, "utf8")).map((f) => `${p}:${f.line} ${f.call}`));
  expect(found, "Remove files through a recoverable-delete helper (the recycle bin), never a permanent delete. Add one helper under scripts/lib when a script first needs removal.").toEqual([]);
});
```

- [ ] **Step 2: Run** `pnpm exec vitest run scripts/permanent-delete.test.mjs`. Expected: FAIL.
- [ ] **Step 3: Implement** `findPermanentDeletes` in `scripts/lib/permanent-delete.mjs` (import `typescript`; build a per-file binding table from import declarations, `require` and dynamic-import destructuring, then walk call expressions). The `runGit` import is `scripts/lib/run-git.mjs`.
- [ ] **Step 4: Run** the suite. Expected: 7 PASS (the last runs over the real tracked scripts and finds nothing).
- [ ] **Step 5: Update** the `pnpm run test:scripts` row of the `.claude/CLAUDE.md` gate table to: `a checker script's unit test fails, or a tracked script calls a permanent-delete API`.
- [ ] **Step 6: Run** `git add .claude scripts`, then `pnpm lint:comments` and `pnpm gate:commit`. Expected: PASS (a comment-scan finding in this task's files is fixed by Task 7 Step 9's procedure).
- [ ] **Step 7: Commit.** `git add .claude scripts` then `git commit -m "Add a test that fails on permanent-delete calls in tracked scripts" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Report.** If this task added any entry to `.claude/comment-scan-allowlist.toml`, the report ends with a section titled exactly "Entries awaiting owner approval" listing it; otherwise it says none was added.
- [ ] **Step 9: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 12: Documentation truthfulness rules file (item 5)

**Files:**
- Create: `.claude/doc-truthfulness-rules.md`, `scripts/project-rules.test.mjs`
- Modify: `.claude/CLAUDE.md`

**Interfaces:**
- Produces: the rules file path `.claude/doc-truthfulness-rules.md`, named in `.claude/CLAUDE.md`.

- [ ] **Step 1: Write the failing tests** in `scripts/project-rules.test.mjs`:

```js
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const rules = readFileSync(join(root, ".claude", "doc-truthfulness-rules.md"), "utf8");
const instructions = readFileSync(join(root, ".claude", "CLAUDE.md"), "utf8");
test("the project instruction file names the truthfulness rules file by path", () => {
  expect(instructions).toContain(".claude/doc-truthfulness-rules.md");
});
test("the rules file states the five rules as numbered headings", () => {
  const headings = rules.split("\n").filter((l) => /^## \d\./.test(l)).map((l) => l.slice(3));
  expect(headings).toEqual([
    "1. A citation supports the claim as worded",
    "2. Verify non-obvious claims against the enforcing code",
    "3. Enumerate an absolute before writing it",
    "4. Re-check existing prose with the same skepticism as new text",
    "5. A passing presence gate is not evidence the documentation is correct",
  ]);
});
test("the rules file says agents receive it by path", () => {
  expect(rules).toMatch(/pass this file's path/i);
});
```

- [ ] **Step 2: Run** `pnpm exec vitest run scripts/project-rules.test.mjs`. Expected: FAIL (file missing).
- [ ] **Step 3: Write** `.claude/doc-truthfulness-rules.md`: a title, one paragraph saying the file governs what a documentation sentence or doc comment may claim (it covers prose under `docs/`, README text and Rust doc comments), then the five `##` headings above, each followed by two or three sentences that state the rule and one example of breaking it:
  1. The cited source must say what the sentence says, in those words' scope; a citation for a nearby fact does not support the claim.
  2. A claim about behavior, limits or defaults is checked against the code that enforces it before it is written; reading another document's description of the code does not count.
  3. Before writing "always", "never", "all", "only", "every" or "no X", list the cases that word covers and confirm each.
  4. Prose already in the file is re-read with the same skepticism when it is touched or relied on; its age is not evidence.
  5. The documentation-presence lints (doc comment on every item, a usage example on every documented function) prove only that text exists; a green run says nothing about whether it is true.
  Close with a section `## Use by agents` saying: pass this file's path to every implementer and reviewer whose task writes or checks documentation.
- [ ] **Step 4: Edit** `.claude/CLAUDE.md`: add under `## Code Standards`, after `### Comment Citations`, a section `### Documentation Truthfulness` with the bullets: ``- What a documentation sentence or doc comment may claim is governed by `.claude/doc-truthfulness-rules.md`. Pass its path to every implementer and reviewer whose task writes or checks documentation.`` and `- A passing documentation gate is not evidence the documentation is correct.`
- [ ] **Step 5: Run** the suite and `pnpm lint:settings-privacy`. Expected: PASS (the new file under `.claude/` holds no path, address or credential).
- [ ] **Step 6: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add .claude scripts` then `git commit -m "Add the documentation truthfulness rules and name them in the project rules" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 13: Licence header gate, provenance list and SPDX headers (item 9, and the header and provenance parts of item 10)

Existing code reused: `selectFiles` from `scripts/check-comment-refs.mjs` is the corpus definition; because the new gate must not import another gate (which loads the pattern file at import), the definitions `ROOTS`, `COVERED_EXTS` and `selectFiles` move into `scripts/lib/gate-corpus.mjs` and `check-file-lines.mjs` and `check-comment-refs.mjs` re-export them. Their tests keep working through the re-exports.

The corpus (authored source) is the tracked files with a `COVERED_EXTS` extension under `ROOTS` or at the repository root, minus generated output. A bundled third-party asset (a font, an icon, an image, any file whose extension is not covered) is outside the corpus: the gate never reads it and never requires a header. A vendored file with a covered extension (for example a third-party `.css`) is in the corpus and is exempt only by a provenance row, which then requires its own original header.

**Permission.** This task deletes the first line (the shebang) of `scripts/check-identity.mjs`. That is the only edit it makes to that file, allowed by the owner's ruling quoted in Task 5; nothing else in the file changes.

**Files:**
- Create: `scripts/check-license-headers.mjs`, `scripts/check-license-headers.test.mjs`, `docs/PROVENANCE.md`
- Modify: `scripts/lib/gate-corpus.mjs`, `scripts/check-file-lines.mjs`, `scripts/check-comment-refs.mjs`, `package.json`, `scripts/gates.toml`, `.github/workflows/ci.yml`, `.claude/CLAUDE.md`, and the first line of every authored source file in the corpus (all `.mjs` under `scripts/` and `.claude/hooks/`, `vitest.config.mjs`, all `.rs` under `src/`); `scripts/check-identity.mjs` also loses its shebang line.

**Interfaces:**
- Consumes: harness (Task 1); `GENERATED_ROOT`, `norm`, `under` (`gate-corpus.mjs`).
- Produces: in `gate-corpus.mjs` `export const ROOTS`, `export const COVERED_EXTS`, `export function selectFiles(paths: string[]): {codeFiles: string[], generatedFiles: string[]}` (moved, unchanged behavior). In `check-license-headers.mjs`:
  - `export const SPDX_LINE = "// SPDX-License-Identifier: GPL-3.0-only"`.
  - `export const HEADER_FORMS: Record<string, string>` with `".css"` → `/* SPDX-License-Identifier: GPL-3.0-only */` and `".svelte"` → `<!-- SPDX-License-Identifier: GPL-3.0-only -->`.
  - `export function expectedHeader(path: string): string` returns `HEADER_FORMS[extension]` when the extension has an entry, else `SPDX_LINE`.
  - `export const PROVENANCE_FILE = "docs/PROVENANCE.md"`.
  - `export function hasLicenseHeader(path: string, text: string): boolean` (strips a leading byte order mark, takes the first line without its line ending, compares it with `expectedHeader(path)` exactly).
  - `export function parseProvenance(text: string): string[]` (the backticked path in the first cell of every table row below the header row).
  - `export function evaluateHeaders(input: {files: Array<{path: string, text: string}>, ported: string[], tracked: string[]}): Array<{kind: "MISSING HEADER" | "PORTED FILE HAS NO ORIGINAL HEADER" | "STALE PROVENANCE ENTRY", path: string}>`. `files` is the corpus with text; `tracked` is every tracked path.
  - `export function runGate(io)` with the same `io` shape and exit-code rule as Task 10's `runGate`; it reads only corpus files and the provenance file.
  - `SELF_TEST_SPECIMENS`, `selfTestJudge = ({path, text}) => !hasLicenseHeader(path, text)`, `rulesetOf()`.
- Rules of `evaluateHeaders`: a provenance path not in `tracked` is a `STALE PROVENANCE ENTRY`. A provenance path that is a corpus file is exempt from `expectedHeader` but must carry an original header: the text `Copyright` or `SPDX-License-Identifier` within its first 30 lines, else `PORTED FILE HAS NO ORIGINAL HEADER`. A provenance path that is tracked but not in the corpus (a bundled binary or other asset) is never checked and never read. A corpus file not in the provenance list without `expectedHeader(path)` on line 1 is a `MISSING HEADER`. A file whose extension is not in `COVERED_EXTS`, a file outside the roots, and generated output are outside the corpus (so config, docs, generated, vendored-asset and binary files are exempt).
- `docs/PROVENANCE.md` format: title `# Provenance`, a one-line purpose blockquote saying it lists third-party code and bundled assets, one row per file, with origin and licence, then a table with header `| File | Origin | Licence |` and a separator row, empty of data rows for now.

- [ ] **Step 1: Write the failing tests** in `scripts/check-license-headers.test.mjs`:

```js
const CSS_LINE = "/* SPDX-License-Identifier: GPL-3.0-only */";
const SVELTE_LINE = "<!-- SPDX-License-Identifier: GPL-3.0-only -->";
const provenanceWith = (path) =>
  `# Provenance\n\n> Third-party code and bundled assets.\n\n| File | Origin | Licence |\n|---|---|---|\n| \`${path}\` | Icon set project | OFL-1.1 |\n`;

test("a file whose first line is the SPDX line passes, with LF, CRLF or a byte order mark", () => {
  expect(hasLicenseHeader("src/a.rs", SPDX_LINE + "\nconst a = 1;\n")).toBe(true);
  expect(hasLicenseHeader("src/a.rs", SPDX_LINE + "\r\nconst a = 1;\r\n")).toBe(true);
  expect(hasLicenseHeader("src/a.rs", "\uFEFF" + SPDX_LINE + "\n")).toBe(true);
});
test("a missing, late, misspelled or differently licensed header fails", () => {
  expect(hasLicenseHeader("src/a.rs", "const a = 1;\n")).toBe(false);
  expect(hasLicenseHeader("src/a.rs", "#!/usr/bin/env node\n" + SPDX_LINE + "\n")).toBe(false);
  expect(hasLicenseHeader("src/a.rs", "// SPDX-License-Identifier: GPL-3.0-or-later\n")).toBe(false);
  expect(hasLicenseHeader("src/a.rs", "")).toBe(false);
});
test("a css file takes the block-comment header, with LF, CRLF or a byte order mark", () => {
  expect(expectedHeader("src/ui/a.css")).toBe(CSS_LINE);
  expect(hasLicenseHeader("src/ui/a.css", CSS_LINE + "\n.a { color: red; }\n")).toBe(true);
  expect(hasLicenseHeader("src/ui/a.css", CSS_LINE + "\r\n.a {}\r\n")).toBe(true);
  expect(hasLicenseHeader("src/ui/a.css", "\uFEFF" + CSS_LINE + "\n")).toBe(true);
});
test("a css file rejects the line-comment form, a wrong licence, and a late block comment", () => {
  expect(hasLicenseHeader("src/ui/a.css", SPDX_LINE + "\n.a {}\n")).toBe(false);
  expect(hasLicenseHeader("src/ui/a.css", "/* SPDX-License-Identifier: GPL-3.0-or-later */\n")).toBe(false);
  expect(hasLicenseHeader("src/ui/a.css", ".a {}\n" + CSS_LINE + "\n")).toBe(false);
});
test("a svelte file takes the HTML-comment header and the line-comment form is rejected there and for rust", () => {
  expect(expectedHeader("src/ui/a.svelte")).toBe(SVELTE_LINE);
  expect(hasLicenseHeader("src/ui/a.svelte", SVELTE_LINE + "\n<p>x</p>\n")).toBe(true);
  expect(hasLicenseHeader("src/ui/a.svelte", SPDX_LINE + "\n")).toBe(false);
  expect(hasLicenseHeader("src/a.rs", CSS_LINE + "\n")).toBe(false);
});
test("a scss file takes the line-comment header", () => {
  expect(expectedHeader("src/ui/a.scss")).toBe(SPDX_LINE);
});
test("parseProvenance reads backticked paths from table rows only", () => {
  const t = "# Provenance\n\n> x\n\n| File | Origin | Licence |\n|---|---|---|\n| `src/a/b.rs` | Project X | MIT |\n| not a path | y | z |\n";
  expect(parseProvenance(t)).toEqual(["src/a/b.rs"]);
});
test("a listed file with an original header is exempt, one without is reported", () => {
  const ok = { path: "src/p.rs", text: "// Copyright the Project X authors\nfn f() {}\n" };
  const bad = { path: "src/q.rs", text: "fn f() {}\n" };
  expect(evaluateHeaders({ files: [ok], ported: ["src/p.rs"], tracked: ["src/p.rs"] })).toEqual([]);
  expect(evaluateHeaders({ files: [bad], ported: ["src/q.rs"], tracked: ["src/q.rs"] })).toEqual([{ kind: "PORTED FILE HAS NO ORIGINAL HEADER", path: "src/q.rs" }]);
});
test("a vendored css file listed in the provenance list passes with its own header and fails without it", () => {
  const path = "src/ui/vendor/icons.css";
  const withHeader = { path, text: "/*! Icon Set Free\n * Copyright the Icon Set authors\n */\n.a {}\n" };
  expect(evaluateHeaders({ files: [withHeader], ported: [path], tracked: [path] })).toEqual([]);
  expect(evaluateHeaders({ files: [{ path, text: ".a {}\n" }], ported: [path], tracked: [path] })).toEqual([{ kind: "PORTED FILE HAS NO ORIGINAL HEADER", path }]);
});
test("a provenance-listed binary asset outside the corpus is neither stale nor checked", () => {
  const font = "assets/fonts/icons-solid.woff2";
  expect(evaluateHeaders({ files: [], ported: [font], tracked: [font] })).toEqual([]);
});
test("a provenance entry naming no tracked file is stale, asset or source", () => {
  expect(evaluateHeaders({ files: [], ported: ["src/gone.rs"], tracked: [] })).toEqual([{ kind: "STALE PROVENANCE ENTRY", path: "src/gone.rs" }]);
  expect(evaluateHeaders({ files: [], ported: ["assets/gone.woff2"], tracked: ["src/a.rs"] })).toEqual([{ kind: "STALE PROVENANCE ENTRY", path: "assets/gone.woff2" }]);
});
test("an unlisted file without the header is reported as missing", () => {
  expect(evaluateHeaders({ files: [{ path: "src/a.rs", text: "fn f() {}\n" }], ported: [], tracked: ["src/a.rs"] })).toEqual([{ kind: "MISSING HEADER", path: "src/a.rs" }]);
});
test("runGate exits 2 for zero files and for an unreadable tracked file, 1 for a missing header, 0 for a clean tree", () => {
  const io = (files, read, provenance = "# Provenance\n") => ({
    listFiles: () => ({ ok: true, stdout: files.join("\0") }),
    readFile: (p) => (p === PROVENANCE_FILE ? provenance : read(p)),
    log: () => {},
    error: () => {},
  });
  expect(runGate(io([], () => ""))).toBe(2);
  expect(runGate(io(["src/a.rs"], () => { throw Object.assign(new Error("gone"), { code: "ENOENT" }); }))).toBe(2);
  expect(runGate(io(["src/a.rs"], () => "fn f() {}\n"))).toBe(1);
  expect(runGate(io(["src/a.rs"], () => SPDX_LINE + "\nfn f() {}\n"))).toBe(0);
  expect(runGate(io(["src/ui/a.css"], () => CSS_LINE + "\n.a {}\n"))).toBe(0);
});
test("runGate passes a provenance-listed font and never reads it", () => {
  const font = "assets/fonts/icons-solid.woff2";
  const reads = [];
  const io = {
    listFiles: () => ({ ok: true, stdout: ["src/a.rs", font].join("\0") }),
    readFile: (p) => {
      reads.push(p);
      return p === PROVENANCE_FILE ? provenanceWith(font) : SPDX_LINE + "\nfn f() {}\n";
    },
    log: () => {},
    error: () => {},
  };
  expect(runGate(io)).toBe(0);
  expect(reads).not.toContain(font);
});
test("runGate fails when a provenance row names a file git does not track", () => {
  const io = {
    listFiles: () => ({ ok: true, stdout: "src/a.rs" }),
    readFile: (p) => (p === PROVENANCE_FILE ? provenanceWith("assets/fonts/gone.woff2") : SPDX_LINE + "\nfn f() {}\n"),
    log: () => {},
    error: () => {},
  };
  expect(runGate(io)).toBe(1);
});
test("selectFiles excludes the generated root and non-covered assets and admits root-level, hook and stylesheet files", () => {
  expect(selectFiles(["vitest.config.mjs", ".claude/hooks/a.mjs", "docs/x.md", "assets/fonts/a.woff2"]).codeFiles).toEqual(["vitest.config.mjs", ".claude/hooks/a.mjs"]);
  expect(selectFiles(["src/ui/a.css"]).codeFiles).toEqual(["src/ui/a.css"]);
});
```

Plus the three self-test and ruleset tests of Task 1 Step 5 (spawn test included). Specimens (judge input `{path, text}`; all literal): finding `{path: "src/a.rs", text: "const a = 1;\n"}`; finding header on line 2; finding `GPL-3.0-or-later`; finding `{path: "src/ui/a.css", text: SPDX_LINE + "\n"}`; clean exact line; clean exact line with CRLF; clean `{path: "src/ui/a.css", text: CSS_LINE + "\n"}`. `rulesetId` parts: `hasLicenseHeader`, `expectedHeader`, `parseProvenance`, `evaluateHeaders`, `SPDX_LINE`, `HEADER_FORMS`, `PROVENANCE_FILE`, `ROOTS`, `COVERED_EXTS` (sorted), `GENERATED_ROOT`.
- [ ] **Step 2: Run** the suite. Expected: FAIL.
- [ ] **Step 3: Implement** the corpus move, `docs/PROVENANCE.md`, and the gate. `main`: self-test, list tracked files with `git ls-files -z`, `selectFiles`, read provenance (a missing provenance file is exit 2), `runGate`; output `resultLine("lint:license-headers", ...)` with detail `<n> error(s)`. Finding lines print `path: <kind>`.
- [ ] **Step 4: Run** `pnpm lint:license-headers`. Expected: FAIL listing every authored file without the header (record the count). Check with Grep that nothing runs `check-identity.mjs` as an executable (the git hooks call `node scripts/check-identity.mjs`), then delete its shebang line and make no other edit to that file.
- [ ] **Step 5: Insert the header** into every listed file with a throwaway script in `temp/license-headers/insert-headers.mjs` (create the folder): import `expectedHeader` from `scripts/check-license-headers.mjs`, and for each file the gate lists prepend `expectedHeader(path)` plus the file's own line ending (detect `\r\n` or `\n` from the file); preserve a byte order mark if present by placing the header after it. Rust files keep their `//!` crate documentation directly below the new first line.
- [ ] **Step 6: Register the gate.** `package.json`: `"lint:license-headers": "node scripts/check-license-headers.mjs"`. `scripts/gates.toml`: entry for job `checks`, command `pnpm lint:license-headers`, tier `commit`, after the `pnpm lint:test-seams` entry. `ci.yml`: step `- run: pnpm lint:license-headers` after `pnpm lint:test-seams`. `.claude/CLAUDE.md` gate table: row `pnpm lint:license-headers` / commit / `an authored source file does not start with the SPDX licence line (the block-comment form for .css, the HTML-comment form for .svelte), a provenance entry names no tracked file, or a ported file has no original header`.
- [ ] **Step 7: Run** `pnpm lint:license-headers` (expected `0 error(s)`), `pnpm run test:scripts` (PASS), `pnpm lint:comments` (PASS), `cargo fmt --all -- --check` (PASS), `cargo test --all` (PASS: the Rust edits are comment lines).
- [ ] **Step 8: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 9: Commit** in two commits if the header insertion is large: first `git add scripts package.json .github .claude docs` then `git commit -m "Add the licence header gate and the provenance list" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`; then `git add scripts src .claude vitest.config.mjs` then `git commit -m "Add the SPDX identifier line to every authored source file" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`. If the gate cannot pass between them, make one commit.
- [ ] **Step 10: Report.** If this task added any entry to `.claude/comment-scan-allowlist.toml`, the report ends with a section titled exactly "Entries awaiting owner approval" listing it; otherwise it says none was added.
- [ ] **Step 11: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 14: Licence file, licence metadata and README (rest of item 10)

The manifests state the licence in the form the current tree uses: the workspace manifest `Cargo.toml` defines no package and no shared package table, and `src/server/Cargo.toml` sets its package fields directly, so the licence goes in that package's `[package]` table.

**Files:**
- Create: `LICENSE`, `README.md`, `scripts/license-files.test.mjs`
- Modify: `package.json`, `src/server/Cargo.toml`

**Interfaces:**
- Produces: `LICENSE` holding the GNU General Public License, version 3, verbatim; `README.md` with sections `## Licence` and `## Attribution`; the attribution section links `docs/PROVENANCE.md`; `"license": "GPL-3.0-only"` in `package.json`; `license = "GPL-3.0-only"` in the `[package]` table of every tracked Cargo manifest that defines a package (today only `src/server/Cargo.toml`).

- [ ] **Step 1: Write the failing tests** in `scripts/license-files.test.mjs`:

```js
test("LICENSE is the GNU General Public License version 3", () => {
  const t = readFileSync(join(root, "LICENSE"), "utf8");
  expect(t.trimStart().startsWith("GNU GENERAL PUBLIC LICENSE")).toBe(true);
  expect(t).toContain("Version 3, 29 June 2007");
  expect(t.trimEnd().endsWith("<https://www.gnu.org/licenses/why-not-lgpl.html>.")).toBe(true);
});
test("README states the licence and has an attribution section that links the provenance list", () => {
  const t = readFileSync(join(root, "README.md"), "utf8");
  expect(t).toContain("GPL-3.0-only");
  expect(t).toMatch(/^## Licence$/m);
  expect(t).toMatch(/^## Attribution$/m);
  expect(t).toContain("docs/PROVENANCE.md");
});
test("package.json declares the licence", () => {
  expect(JSON.parse(readFileSync(join(root, "package.json"), "utf8")).license).toBe("GPL-3.0-only");
});
test("every tracked Cargo manifest that defines a package declares the licence in its package table", () => {
  const listed = runGit(["ls-files", "-z"], "the tracked file list");
  expect(listed.ok).toBe(true);
  const manifests = listed.stdout.split("\0").filter((p) => p === "Cargo.toml" || p.endsWith("/Cargo.toml"));
  const packages = manifests.filter((p) => /^\[package\]\s*$/m.test(readFileSync(join(root, p), "utf8")));
  expect(packages.length).toBeGreaterThan(0);
  for (const p of packages) {
    const text = readFileSync(join(root, p), "utf8");
    const table = text.split(/^\[/m).find((section) => section.startsWith("package]")) ?? "";
    expect(table, p).toMatch(/^license\s*=\s*"GPL-3\.0-only"\s*$/m);
  }
});
```

- [ ] **Step 2: Run** `pnpm exec vitest run scripts/license-files.test.mjs`. Expected: FAIL.
- [ ] **Step 3: Fetch the licence text** from the FSF primary source `https://www.gnu.org/licenses/gpl-3.0.txt` (a web fetch; if no network is available, report BLOCKED rather than writing the text from memory). Write it to `LICENSE` unchanged. Unverified expectation: the canonical file is 674 lines; confirm the first line, the version line and the last line the test checks, and report the line count found.
- [ ] **Step 4: Write** `README.md`: title `# Seamwright`; two sentences saying it is open-source desktop software for drafting sewing patterns, sewing them virtually and draping them on a body with cloth simulation, built in Rust with wgpu and egui; `## Licence` stating Seamwright is licensed `GPL-3.0-only`, the full text is in `LICENSE`, every authored source file starts with the line `// SPDX-License-Identifier: GPL-3.0-only` (the block-comment form for stylesheets), and `package.json` and the Cargo package manifests declare the same licence; `## Attribution` stating that no third-party code or asset is included yet, that each ported file keeps its original copyright and licence header and gets a line in this section and an entry in `docs/PROVENANCE.md` in the same commit, that a bundled third-party asset such as a font or an icon is listed in `docs/PROVENANCE.md` with its origin and licence, and that the commercial reference program is studied only through its public manual and file format.
- [ ] **Step 5: Add the metadata.** In `package.json` add `"license": "GPL-3.0-only"` after the `description` line. In `src/server/Cargo.toml` add `license = "GPL-3.0-only"` to the `[package]` table after `description`.
- [ ] **Step 6: Run** the suite, then `cargo build --release` (PASS: the manifest still parses), `pnpm lint:identity` (the licence text holds no personal data; expected PASS) and `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 7: Commit.** `git add LICENSE README.md scripts package.json src/server/Cargo.toml` then `git commit -m "Add the GPL-3.0 licence text, licence metadata and a README with an attribution section" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 15: Gate audit against the kit specification (item 7)

Audit output goes to `docs/TODO.md`, not to inline fixes: every gap below is a new gate, a configuration change or an owner ruling, and `.claude/CLAUDE.md` makes dependencies, layouts and new gates architectural choices that need the owner's consent. The audit changes no gate.

**Files:**
- Modify: `docs/TODO.md`
- Read: the kit's gate specification (`gate-tooling-setup.md` under `~/.claude/share/2-software-development/prompts/`), `scripts/gates.toml`, `.github/workflows/ci.yml`, `package.json`, `Cargo.toml`, `rust-toolchain.toml`, `.claude/settings.json`, `.claude/comment-scan-allowlist.toml`, `.claude/suppression-allowlist.toml`, every `scripts/check-*.mjs`, `scripts/cargo-doc-strict.mjs`, `scripts/run-gate-tier.mjs`, `scripts/install-git-hooks.mjs`, `scripts/git-hooks/*`.

**Interfaces:**
- Produces: a section `## Gate audit` in `docs/TODO.md` with one list item per remaining gap, each phrased as work still to do. Items begin with a verb, never with `[`, and do not use the `- Title: ... Summary: ... Status:` shape. Every backticked token that contains a slash is an existing path.

- [ ] **Step 1: Audit.** For each requirement bullet in sections 1 to 6 of the kit specification, decide met, gap, or not applicable yet, and keep the table in the report (not in the repository). Verify each of these candidate gaps, and add any others found:
  1. The kit allows exemptions only from a tracked registry file with a reason. Confirm every exemption left in the tree is such a registry: the comment scan reads `.claude/comment-scan-allowlist.toml`, the suppression checker reads `.claude/suppression-allowlist.toml`, the file-size gate reads `.claude/file-size-allowlist.toml`, and no checker keeps an in-source exemption marker (Grep over `scripts/` and `.claude/` for a line marker that exempts a line; expected none). Expected: met.
  2. `check-lint-allowances.mjs` does not fail an allowlist entry for a dead-code or unused-item lint, and enumerates files by walking the disk, not through `git ls-files`.
  3. Documentation presence lints are passed as flags in the CI step, not set where every invocation picks them up (the kit names a lint table in the manifest).
  4. No scanner covers the regions the presence lints skip (test modules).
  5. The Node version is pinned only inside the workflow (`node-version: 22`), not in a tracked file.
  6. Job timeouts (20 and 45 minutes) are placeholders until run history exists.
  7. `.claude/settings.json` denies `rm` and the PowerShell delete commands but not `rmdir`, `unlink` or `shred` for the Bash shell.
  8. `scripts/cargo-doc-strict.mjs` has no guard that fails when the documentation build selected nothing.
  9. The shell hook files under `scripts/git-hooks/` are outside the permanent-delete test and the licence header gate (no extension, shebang first line).
  10. No dependency-graph or feature guards and no per-configuration compile check exist because the workspace has no features or shipping targets yet.
  11. Doc-site link checking does not apply: no documentation site is built.
  12. Specimens of a profile path, an off-domain address, a session trailer and an ESLint directive are built from parts in the tests of `check-identity`, `check-tracked-settings-privacy` and `check-lint-allowances`, because those checkers read every tracked line and have no exemption list.
- [ ] **Step 2: Append** `## Gate audit` to `docs/TODO.md` with one item per confirmed gap (for the confirmed items above, one line each; drop any that turn out met). Keep the file's existing sections unchanged.
- [ ] **Step 3: Run** `pnpm lint:doc-sync`. Expected: PASS (`docs/TODO.md` stays deferral-only and its path references resolve).
- [ ] **Step 4: Run** `pnpm gate:commit`. Expected: PASS.
- [ ] **Step 5: Commit.** `git add docs/TODO.md` then `git commit -m "Log the gate audit gaps in the deferral backlog" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 6: Report** the met/gap/not-applicable table in the final message.
- [ ] **Step 7: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 16: Remote status-check read (item 8)

Read-only: this task changes nothing on the remote and writes no repository owner, name or URL into any tracked file. It has no code and so no test; its deliverable is the recorded result.

**Files:**
- Modify: `docs/TODO.md` (only when the result is not ENFORCED)

**Interfaces:**
- Produces: a result of ENFORCED, NOT ENFORCED or UNKNOWN, reported in the task's final message.

- [ ] **Step 1: Confirm access.** Run `gh auth status`. If it fails, the result is UNKNOWN; skip to Step 4.
- [ ] **Step 2: Read the rules.** `gh api repos/{owner}/{repo}` placeholders resolve from the current repository. Run: `gh api repos/{owner}/{repo} --jq .default_branch`; then `gh api repos/{owner}/{repo}/branches/<default>/protection` and `gh api repos/{owner}/{repo}/rules/branches/<default>` and `gh api repos/{owner}/{repo}/rulesets`. Record for each: success with content, 404 (no protection or no rules), or 403 (plan or permission limit; classic protection on a private repository needs a paid plan).
- [ ] **Step 3: Classify.** ENFORCED when classic protection lists `required_status_checks` with at least one context, or an active ruleset or branch rule of type `required_status_checks` applies to the default branch; name the contexts and say whether they cover the `checks` and `rust` jobs on all three operating systems. NOT ENFORCED when every read succeeded or returned 404 and none requires checks. UNKNOWN when any read returned 403 or the tool is unauthenticated.
- [ ] **Step 4: Record.** For NOT ENFORCED or UNKNOWN append to `docs/TODO.md` under `## Gate machinery` the item `- Ask the repository owner to enable required status checks for the CI jobs on the default branch of the remote; agents do not change remote settings.` Run `pnpm lint:doc-sync` (PASS), `pnpm gate:commit` (PASS), then `git add docs/TODO.md` and `git commit -m "Log that required status checks need enabling on the remote" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`. For ENFORCED make no commit.
- [ ] **Step 5: Report** the classification, the HTTP outcome of each read and the contexts found.
- [ ] **Step 6: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

### Task 17: Tracking files, codebase skill and final gates

**Files:**
- Modify: `docs/PLAN.md`, `docs/HISTORY.md`, `docs/TODO.md`, `.claude/skills/seamwright-codebase-core/SKILL.md`

**Interfaces:**
- Consumes: every earlier task.

- [ ] **Step 1: Update `docs/PLAN.md`.** Read it, then remove the first two bullets of Milestone 1 and the sub-bullets of the first: from `- Close the gate tooling gaps before feature work:` through `- Add the licence file, SPDX headers, a provenance list and a README with an attribution section.` (11 lines, currently lines 13 to 23). Leave the title, purpose blockquote and every other line unchanged.
- [ ] **Step 2: Append to `docs/HISTORY.md`** a section headed `## <today's date, YYYY-MM-DD> — Gate tooling gaps and licence setup` (the date is the run date and must not be earlier than the last section's date). Bullets: the shared comment pattern file and loader, and the write-time comment guard; the comment scan now reads every string literal, declared identifier and file name; the tracked exemption list for the comment scan replacing the in-source line marker; the test-seam gate; the permanent-delete test; the documentation truthfulness rules; the checker harness giving every checker a self-test, a ruleset ID and a zero-scan exit; the licence header gate with the provenance list, SPDX headers, the GPL-3.0 text, the licence metadata in the manifests and the README; the shared folder helper for temporary files; the gate audit logged to the deferral backlog; the remote status-check result (ENFORCED, NOT ENFORCED or UNKNOWN, no repository name). Do not edit earlier sections.
- [ ] **Step 3: Update `docs/TODO.md`.** Under `## Owner rulings pending` confirm the item that names `.claude/comment-scan-allowlist.toml` (added in Task 7) is present and add it again if it is not. Add one item for the open specimen question: ``- Rule how a specimen of a profile path, an off-domain address, a session trailer or a lint-disable directive is stored in a checker test, since the identity, settings-privacy and suppression checkers have no exemption list.`` The earlier open questions about the line marker, token-shaped literals, the stylesheet header form, the licence metadata fields and the pattern file name are ruled and are not logged. Remove any item the earlier tasks made stale.
- [ ] **Step 4: Update the skill.** In `.claude/skills/seamwright-codebase-core/SKILL.md` section `## Gate pitfalls` add these bullets: `.claude/comment-scan-patterns.txt` is the single source of comment bans for the repository scan and the write-time hook, and a label suffix ` (identifier)` or ` (case-sensitive)` selects the field it applies to; the comment scan reads every string literal, declared identifier and file base name, so code never spells a tracking-document name as a literal (use the roles in `scripts/lib/tracking-docs.json`); the only exemption from the comment scan is an entry in `.claude/comment-scan-allowlist.toml` (a text, fixture or whole-test-file form, each needing the owner's approval), and splitting, joining or encoding a string to hide it from the scan is a defect; every checker uses `scripts/lib/checker-harness.mjs` (self-test, ruleset ID, exit 2 on zero files); temporary and scratch files go under `temp/` through `makeTempDir` in `scripts/lib/temp-dir.mjs` and are recycled with `trash`; a public Rust item named `test_*` or `*_for_test` fails `pnpm lint:test-seams` unless it sits under `#[cfg(test)]`; scripts never call a permanent-delete API (a test enforces it); line 1 of every authored source file is the SPDX line (the block-comment form for `.css`, the HTML-comment form for `.svelte`) and a shebang line is not allowed on a covered file; ported files and bundled third-party assets are listed in `docs/PROVENANCE.md`; `package.json` and the Cargo package manifests declare `GPL-3.0-only`; documentation claims follow `.claude/doc-truthfulness-rules.md`. Measure the file afterwards: it must stay under 20,000 characters.
- [ ] **Step 5: Run** `pnpm lint:doc-sync` (PASS), then `pnpm gate:commit` (PASS), then commit: `git add docs .claude` and `git commit -m "Update tracking documents and the core skill for the gate tooling work" -m "Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>"`.
- [ ] **Step 6: Run the full tier.** `pnpm gate:push`. Expected: every step ok and `gate:push green — receipt written`. This writes a local receipt; nothing is pushed.
- [ ] **Step 7: Report** every doc updated, the skill diff (for the spec reviewer to confirm it captures each change), that nothing was pushed, and a closing section titled exactly "Entries awaiting owner approval" that collects every entry in `.claude/comment-scan-allowlist.toml` (file, form, text or fixture name, reason), tasks 7 to 14 included.
- [ ] **Step 8: Recycle temporary files.** If `temp/` exists at the repository root, run `trash temp`. Then run `node --input-type=module -e "import { existsSync } from 'node:fs'; process.exit(existsSync('temp') ? 1 : 0)"`. Expected: exit code 0.

---

## Model/Effort directives

Plan written by a dispatched plan-writer agent; execution method to be recorded at handoff.
