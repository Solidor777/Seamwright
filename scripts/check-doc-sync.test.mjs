// SPDX-License-Identifier: GPL-3.0-only
import { test, expect } from "vitest";
import {
  CANONICAL,
  ROLES,
  TODO_FILE,
  HISTORY_FILE,
  docNameForRole,
  docPathForRole,
  checkTrackingFile,
  bugOverlap,
  pathReferences,
  unloggedTodos,
  isAppendOnly,
  SELF_TEST_SPECIMENS,
  selfTestJudge,
  rulesetOf,
} from "./check-doc-sync.mjs";
import { spawnSync } from "node:child_process";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { selfTestFailures } from "./lib/checker-harness.mjs";

const SCRIPT_PATH = fileURLToPath(new URL("./check-doc-sync.mjs", import.meta.url));

test("self-test specimens are judged as labelled and cover both outcomes", () => {
  expect(selfTestFailures(SELF_TEST_SPECIMENS, selfTestJudge)).toEqual([]);
  expect(SELF_TEST_SPECIMENS.some((s) => s.finding)).toBe(true);
  expect(SELF_TEST_SPECIMENS.some((s) => !s.finding)).toBe(true);
});

test("rulesetOf is 8 hex characters", () => {
  expect(rulesetOf()).toMatch(/^[0-9a-f]{8}$/);
});

// The checker reads every tracking document and every source file. Alone it measures 9000 ms on an
// idle machine and 28900 ms while another build runs, so this test has its own limit of 120000 ms.
test("running the checker prints its ruleset id beside the result", { timeout: 120000 }, () => {
  const r = spawnSync(process.execPath, [SCRIPT_PATH], { encoding: "utf8" });
  expect(r.status).not.toBe(2);
  expect(`${r.stdout}${r.stderr}`).toMatch(/ruleset [0-9a-f]{8}/);
});

const ROADMAP = docNameForRole("roadmap");
const HISTORY = docNameForRole("history");
const DEFERRALS = docNameForRole("deferrals");
const OPEN_BUGS = docNameForRole("open-bugs");
const CLOSED_BUGS = docNameForRole("closed-bugs");
const FINDINGS = docNameForRole("findings");

const doc = (name, body = "") => `# ${CANONICAL[name].title}\n\n> ${CANONICAL[name].purpose}\n${body}`;
const messages = (name, body) => checkTrackingFile(name, doc(name, body)).map((e) => e.message);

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

test("every canonical document passes with an empty body", () => {
  for (const name of Object.keys(CANONICAL)) expect(checkTrackingFile(name, doc(name))).toEqual([]);
});

test("a wrong title or an edited purpose statement fails", () => {
  expect(checkTrackingFile(ROADMAP, "# Roadmap\n\n> x\n").length).toBe(2);
  const edited = doc(ROADMAP).replace("unbuilt work only", "anything");
  expect(checkTrackingFile(ROADMAP, edited)[0].message).toMatch(/purpose statement/);
});

test("the roadmap accepts headings and future-tense list items", () => {
  expect(messages(ROADMAP, "\n## Roadmap\n\n- Add the renderer.\n  Continuation line.\n1. Build the client.\n")).toEqual([]);
});

test("the roadmap rejects narration paragraphs", () => {
  expect(messages(ROADMAP, "\nWe will eventually build this.\n")[0]).toMatch(/narration/);
});

test.each([
  ["- [x] Add the renderer.", "checked box"],
  ["- Add the renderer (done).", "status word"],
  ["- Renderer completed.", "status word"],
  ["- Add the renderer on 2026-10-14.", "date"],
  ["- The renderer was rewritten.", "history narration"],
  ["- Use wgpu because it is portable.", "decision justification"],
  ["- Decision: use wgpu.", "decision justification"],
  ["- Use wgpu instead of OpenGL.", "decision justification"],
])("the roadmap rejects %s", (line, kind) => {
  expect(messages(ROADMAP, `\n${line}\n`).join("\n")).toContain(kind);
});

test("history accepts dated sections in order and rejects bad headings, open boxes, and decreasing dates", () => {
  expect(messages(HISTORY, "\n## 2026-01-02 — First\n\n- Did a thing.\n\n## 2026-01-03 — Second\n")).toEqual([]);
  expect(messages(HISTORY, "\n## First\n").join()).toMatch(/YYYY-MM-DD/);
  expect(messages(HISTORY, "\n## 2026-01-02 — A\n\n- [ ] later\n").join()).toMatch(/open checkbox/);
  expect(messages(HISTORY, "\n## 2026-01-03 — A\n\n## 2026-01-02 — B\n").join()).toMatch(/must not decrease/);
});

test("the deferral list rejects bug entries and review findings", () => {
  expect(messages(DEFERRALS, "\n- Extract input parsing.\n")).toEqual([]);
  expect(messages(DEFERRALS, "\n- [Crash] Panic on Esc.\n").join()).toMatch(/open-bugs/);
  expect(messages(DEFERRALS, "\n- BUG: crashes on start.\n").join()).toMatch(/open-bugs/);
  expect(messages(DEFERRALS, "\n- Title: A Summary: B Status: Needs Review\n").join()).toMatch(/findings/);
});

test("bug files accept only bullet entries of the documented shape", () => {
  expect(messages(OPEN_BUGS, "\n- [Crash] Unhandled panic on Esc.\n")).toEqual([]);
  expect(messages(OPEN_BUGS, "\n- Crash on Esc.\n").join()).toMatch(/Kind/);
  expect(messages(CLOSED_BUGS, "\nSome prose.\n").join()).toMatch(/Kind/);
});

test("findings need Title, Summary and a known Status", () => {
  expect(messages(FINDINGS, "\n- Title: Tick. Summary: Async. Status: Needs Review\n")).toEqual([]);
  expect(messages(FINDINGS, "\n- Title: Tick. Summary: Async. Status: Maybe\n").join()).toMatch(/Status must be/);
  expect(messages(FINDINGS, "\n- Just a note.\n").join()).toMatch(/Title/);
});

test("an entry cannot be both open and closed", () => {
  const open = doc(OPEN_BUGS, "\n- [Crash] Panic on Esc.\n- [UI] Misaligned label.\n");
  const closed = doc(CLOSED_BUGS, "\n- [Crash] Panic on Esc.\n");
  expect(bugOverlap(open, closed)).toEqual(["Panic on Esc."]);
  expect(bugOverlap(open, doc(CLOSED_BUGS))).toEqual([]);
});

test("pathReferences returns repo-looking backticked paths and skips output dirs, urls and code", () => {
  const text = "See `src/a/b.rs` and `scripts/lib/x.mjs`, `Cargo.toml`, `target/x`, `https://x.y/z`, `let a = 1`, `foo`.";
  expect(pathReferences(text).map((r) => r.path)).toEqual(["src/a/b.rs", "scripts/lib/x.mjs", "Cargo.toml"]);
});

test("a deferral marker comment must be present in the deferral log", () => {
  const log = "- Implement exponential backoff for network timeout retries.";
  expect(unloggedTodos("// TODO: Implement exponential backoff for network timeout retries.", log)).toEqual([]);
  const missing = unloggedTodos("fn f() {}\n// TODO: Parse the header.", log);
  expect(missing).toEqual([{ line: 2, text: "Parse the header." }]);
});

test("a quoted marker token is not a deferral", () => {
  expect(unloggedTodos("// the `TODO: x` form is banned", "")).toEqual([]);
});

test("append-only holds for extension and fails for edits, ignoring newline style", () => {
  expect(isAppendOnly("a\nb\n", "a\nb\nc\n")).toBe(true);
  expect(isAppendOnly("a\r\nb\r\n", "a\nb\nc\n")).toBe(true);
  expect(isAppendOnly("a\nb\n", "a\nB\nc\n")).toBe(false);
  expect(isAppendOnly("a\nb\n", "a\n")).toBe(false);
});
