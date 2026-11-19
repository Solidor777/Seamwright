// SPDX-License-Identifier: GPL-3.0-only
import { test, expect } from "vitest";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { execPath } from "node:process";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";
import { MAP_PATH, owningSkill, touchedPath } from "../.claude/hooks/skill-path-hint.mjs";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const HOOK_PATH = resolve(REPO_ROOT, ".claude", "hooks", "skill-path-hint.mjs");

/** Runs the hook as a child process with `input` on stdin and returns its stdout. */
function runHook(input) {
  const result = spawnSync(execPath, [HOOK_PATH], {
    input: JSON.stringify(input),
    encoding: "utf8",
    env: { ...process.env, CLAUDE_PROJECT_DIR: REPO_ROOT },
  });
  return { status: result.status, stdout: result.stdout };
}

test("the longest matching prefix wins", () => {
  const map = { "src/": "core", "src/geom/": "geom" };
  expect(owningSkill(map, "src/geom/curve.rs")).toBe("geom");
  expect(owningSkill(map, "src/doc/lib.rs")).toBe("core");
  expect(owningSkill(map, "README.md")).toBe(null);
});

test("backslash paths match forward-slash prefixes", () => {
  expect(owningSkill({ "src/geom/": "geom" }, "src\\geom\\curve.rs")).toBe("geom");
});

test("a path outside the project root is ignored", () => {
  expect(touchedPath({ file_path: resolve(REPO_ROOT, "..", "elsewhere.rs") }, REPO_ROOT)).toBe(null);
  expect(touchedPath({}, REPO_ROOT)).toBe(null);
  expect(touchedPath({ file_path: join(REPO_ROOT, "src", "a.rs") }, REPO_ROOT)).toBe("src/a.rs");
});

test("every skill the map names exists", () => {
  const map = JSON.parse(readFileSync(join(REPO_ROOT, MAP_PATH), "utf8"));
  for (const skill of new Set(Object.values(map))) {
    expect(existsSync(join(REPO_ROOT, ".claude", "skills", skill, "SKILL.md")), skill).toBe(true);
  }
});

test("the hook names a skill once per session and stays silent after", () => {
  const session = `test-${process.pid}-${Date.now()}`;
  const input = { session_id: session, tool_input: { file_path: join(REPO_ROOT, "src", "x.rs") } };
  const first = runHook(input);
  expect(first.status).toBe(0);
  expect(JSON.parse(first.stdout).hookSpecificOutput.additionalContext).toContain("seamwright-codebase-core");
  const second = runHook(input);
  expect(second.status).toBe(0);
  expect(second.stdout).toBe("");
});

test("malformed input exits 0 with no output", () => {
  const result = spawnSync(execPath, [HOOK_PATH], { input: "not json", encoding: "utf8" });
  expect(result.status).toBe(0);
  expect(result.stdout).toBe("");
});
