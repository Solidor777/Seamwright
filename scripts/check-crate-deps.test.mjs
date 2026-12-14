// SPDX-License-Identifier: GPL-3.0-only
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
const ALL = ["seamwright-prof", "seamwright-geom", "seamwright-doc", "seamwright-cmd", "seamwright-io", "seamwright-sim", "seamwright-mcp", "seamwright-render", "seamwright-ui", "seamwright"];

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

test("every crate may use the recorder crate, and the recorder crate uses none of them", () => {
  const users = Object.fromEntries(ALL.filter((name) => name !== "seamwright-prof").map((name) => [name, ["seamwright-prof"]]));
  expect(findDirectionViolations(meta(ALL, ALL, users))).toEqual([]);
  const against = meta(ALL, ALL, { "seamwright-prof": ["seamwright-geom"] });
  expect(findDirectionViolations(against)).toEqual([{ from: "seamwright-prof", to: "seamwright-geom" }]);
});

test("the MCP crate reaches only the command crate, and the executable may use it", () => {
  const allowed = meta(ALL, ALL, { "seamwright-mcp": ["seamwright-cmd"], seamwright: ["seamwright-ui", "seamwright-mcp"] });
  expect(findDirectionViolations(allowed)).toEqual([]);
  const against = meta(ALL, ALL, { "seamwright-mcp": ["seamwright-doc"], "seamwright-ui": ["seamwright-mcp"] });
  expect(findDirectionViolations(against)).toEqual([{ from: "seamwright-mcp", to: "seamwright-doc" }, { from: "seamwright-ui", to: "seamwright-mcp" }]);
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

test("runGate prints a result line that counts the workspace members", () => {
  const logs = [];
  const code = runGate({ loadMetadata: () => ({ ok: true, metadata: meta(ALL, ALL, {}) }), log: (m) => logs.push(m), error: () => {} });
  expect(code).toBe(0);
  expect(logs.at(-1)).toMatch(/^lint:crate-deps: ruleset [0-9a-f]{8}; 10 file\(s\) scanned; 0 violation\(s\)$/);
});

test("self-test specimens are judged as labelled and cover both outcomes", () => {
  expect(selfTestFailures(SELF_TEST_SPECIMENS, selfTestJudge)).toEqual([]);
  expect(SELF_TEST_SPECIMENS.some((s) => s.finding)).toBe(true);
  expect(SELF_TEST_SPECIMENS.some((s) => !s.finding)).toBe(true);
});

test("rulesetOf is 8 hex characters", () => {
  expect(rulesetOf()).toMatch(/^[0-9a-f]{8}$/);
});
