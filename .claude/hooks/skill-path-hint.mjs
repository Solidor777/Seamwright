// SPDX-License-Identifier: GPL-3.0-only
// Names the codebase skill that owns a path the first time a tool touches it in a session.
//
// Runs after a file tool call. It reads the directory-to-skill map, picks the longest matching
// prefix for the touched path, and returns one line of added context naming that skill. Each skill
// is named once per session; the names already given are kept in a file in the system temp folder.
// Every failure exits silently with status 0, so a broken map never blocks a tool call.

import { readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { isAbsolute, join, relative } from "node:path";
import process from "node:process";
import { isDirectEntry } from "../../scripts/lib/is-main.mjs";

/** Location of the directory-to-skill map, relative to the project root. */
export const MAP_PATH = ".claude/skills/seamwright-codebase-core/skill-map.json";

/**
 * Returns the skill owning `path`, or null. `map` keys are directory prefixes with forward
 * slashes; the longest matching prefix wins so a crate's own skill outranks the core skill.
 *
 * @example owningSkill({ "src/": "core", "src/geom/": "geom" }, "src/geom/curve.rs") // "geom"
 */
export function owningSkill(map, path) {
  const p = path.replace(/\\/g, "/").replace(/^\.\//, "");
  let best = null;
  for (const prefix of Object.keys(map)) {
    if (p.startsWith(prefix) && (best === null || prefix.length > best.length)) best = prefix;
  }
  return best === null ? null : map[best];
}

/**
 * Returns the path a tool call touched, relative to `root` with forward slashes, or null when the
 * call names no path or the path lies outside `root`.
 *
 * @example touchedPath({ file_path: "/repo/src/a.rs" }, "/repo") // "src/a.rs"
 */
export function touchedPath(toolInput, root) {
  const raw = toolInput?.file_path ?? toolInput?.path ?? toolInput?.notebook_path;
  if (typeof raw !== "string" || raw === "") return null;
  const rel = isAbsolute(raw) ? relative(root, raw) : raw;
  if (rel.startsWith("..") || isAbsolute(rel)) return null;
  return rel.replace(/\\/g, "/");
}

/** Reads hook input from stdin, and prints added context when a new skill applies. */
function main() {
  const input = JSON.parse(readFileSync(0, "utf8"));
  const root = process.env.CLAUDE_PROJECT_DIR ?? input.cwd ?? process.cwd();
  const path = touchedPath(input.tool_input, root);
  if (path === null) return;
  const skill = owningSkill(JSON.parse(readFileSync(join(root, MAP_PATH), "utf8")), path);
  if (skill === null) return;
  const session = String(input.session_id ?? "none").replace(/[^\w-]/g, "");
  const stateFile = join(tmpdir(), `seamwright-skill-hint-${session}.json`);
  let named = [];
  try {
    named = JSON.parse(readFileSync(stateFile, "utf8"));
  } catch {
    named = [];
  }
  if (named.includes(skill)) return;
  writeFileSync(stateFile, JSON.stringify([...named, skill]));
  const additionalContext = `The path ${path} is owned by the codebase skill "${skill}". Invoke that skill before substantive work here, unless it is loaded in this session.`;
  process.stdout.write(JSON.stringify({ hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext } }));
}

if (isDirectEntry(import.meta.url)) {
  try {
    main();
  } catch {
    process.exitCode = 0;
  }
}
