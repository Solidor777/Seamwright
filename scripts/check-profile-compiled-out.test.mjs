// SPDX-License-Identifier: GPL-3.0-only
import { test, expect } from "vitest";
import {
  findNames,
  leaked,
  runGate,
  FILE_MARKER,
  SELF_TEST_SPECIMENS,
  selfTestJudge,
  rulesetOf,
} from "./check-profile-compiled-out.mjs";
import { selfTestFailures } from "./lib/checker-harness.mjs";

const bytes = (text) => Buffer.from(text, "utf8");

test("self-test specimens are judged as labelled and cover both outcomes", () => {
  expect(selfTestFailures(SELF_TEST_SPECIMENS, selfTestJudge)).toEqual([]);
  expect(SELF_TEST_SPECIMENS.some((s) => s.finding)).toBe(true);
  expect(SELF_TEST_SPECIMENS.some((s) => !s.finding)).toBe(true);
});

test("rulesetOf is 8 hex characters", () => {
  expect(rulesetOf()).toMatch(/^[0-9a-f]{8}$/);
});

test("findNames collects the literal of every scope, group and site", () => {
  const source = [
    'seamwright_prof::group!(pub(crate) SIM, "sim");',
    'seamwright_prof::scope!(SIM, "solver.step");',
    "seamwright_prof::scope!(",
    "    crate::prof::RENDER,",
    '    "canvas.prepare"',
    ");",
    'static CLOTH: Site = Site::new("view3d.cloth");',
    'static GPU: Group = Group::new("gpu");',
    'let label = format!("not.a.scope");',
  ].join("\n");
  expect(findNames([source]).sort()).toEqual(["canvas.prepare", "gpu", "sim", "solver.step", "view3d.cloth"]);
});

test("findNames reads CRLF text and lists a repeated name once", () => {
  const a = 'scope!(SIM, "solver.step");\r\nscope!(SIM, "solver.step");\r\n';
  expect(findNames([a, a])).toEqual(["solver.step"]);
});

test("a binary holding a dotted scope name is a finding", () => {
  expect(leaked(bytes("\0\0solver.step\0"), ["solver.step", "linear.solve"])).toEqual(["solver.step"]);
});

test("a binary without the names is clean", () => {
  expect(leaked(bytes("\0nothing here\0"), ["solver.step"])).toEqual([]);
});

test("a name without a dot is not searched for", () => {
  expect(leaked(bytes("the draw call and the sim"), ["draw", "sim"])).toEqual([]);
});

test("the first line of a profile file in the binary is a finding", () => {
  expect(leaked(bytes(`xx${FILE_MARKER} 1\n`), ["solver.step"])).toEqual([FILE_MARKER]);
});

const io = (files, read, binary, sink = {}) => ({
  listFiles: () => ({ ok: true, stdout: files.join("\0") }),
  readFile: read,
  readBinary: binary,
  log: (m) => sink.logs?.push(m),
  error: (m) => sink.errors?.push(m),
});

const SCOPED = 'seamwright_prof::scope!(SIM, "solver.step");\n';

test("runGate exits 0 for a clean binary and prints the name count", () => {
  const sink = { logs: [], errors: [] };
  expect(runGate(io(["src/a/lib.rs"], () => SCOPED, () => bytes("clean"), sink))).toBe(0);
  expect(sink.logs.at(-1)).toMatch(
    /^lint:profile-compiled-out: ruleset [0-9a-f]{8}; 1 file\(s\) scanned; 1 dotted name\(s\) of 1 searched for; 0 found$/,
  );
});

test("runGate exits 1 and names each leaked name", () => {
  const sink = { logs: [], errors: [] };
  expect(runGate(io(["src/a/lib.rs"], () => SCOPED, () => bytes("a solver.step b"), sink))).toBe(1);
  expect(sink.errors[0]).toContain("solver.step");
});

test("runGate exits 2 when no name is collected", () => {
  const sink = { logs: [], errors: [] };
  expect(runGate(io(["src/a/lib.rs"], () => "pub fn run() {}\n", () => bytes("clean"), sink))).toBe(2);
  expect(sink.errors.at(-1)).toContain("no scope name");
});

test("runGate exits 2 for zero files, a git failure and an unreadable file", () => {
  expect(runGate(io([], () => SCOPED, () => bytes("clean")))).toBe(2);
  const failing = { ...io([], () => SCOPED, () => bytes("clean")), listFiles: () => ({ ok: false, message: "boom" }) };
  expect(runGate(failing)).toBe(2);
  const unreadable = io(["src/a/lib.rs"], () => { throw new Error("gone"); }, () => bytes("clean"));
  expect(runGate(unreadable)).toBe(2);
});

test("runGate skips test files, whose names never ship", () => {
  const sink = { logs: [], errors: [] };
  const read = (p) => (p.includes("tests") ? 'scope!(T, "t.only");\n' : SCOPED);
  expect(runGate(io(["src/a/lib.rs", "src/a/tests.rs"], read, () => bytes("t.only"), sink))).toBe(0);
});

test("a missing release binary fails with the path and the fix, not a stack trace", () => {
  const sink = { logs: [], errors: [] };
  const missing = () => { throw Object.assign(new Error("ENOENT: no such file"), { code: "ENOENT" }); };
  expect(runGate(io(["src/a/lib.rs"], () => SCOPED, missing, sink))).toBe(1);
  expect(sink.errors.at(-1)).toMatch(/target[/\\]release/);
  expect(sink.errors.at(-1)).toContain("cargo build --release");
  expect(sink.errors.at(-1)).not.toContain("ENOENT");
});
