// SPDX-License-Identifier: GPL-3.0-only
// Fails when the release binary holds a scope timer's name or the first line of a profile file.
//
// Scope timers are compiled out of every build without the `profile` Cargo feature: the timer
// types have no size and the functions are empty, so a scope's name is an unused string the
// compiler drops. This gate checks that outcome in the shipped artifact instead of trusting it.
// It collects the name literal of every `scope!`, `group!`, `Site::new` and `Group::new` call in
// the Rust sources under `src`, then searches the release binary's bytes for each name.
//
// Bound: only names that contain a dot are searched for. A name without one ("draw", "sim") is an
// ordinary word that the binary holds for other reasons. Bound: a name is matched as the literal
// between the call's quotes, so a name built at run time is not collected; the macros accept only
// a literal. Bound: test files are not read, since their names never reach a release binary.
// Bound: a call inside a comment is collected too, which can only add names to search for.

import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import process from "node:process";
import { isDirectEntry } from "./lib/is-main.mjs";
import { RUST_TEST_PATH, isRustSource, isRustTestPath, norm } from "./lib/gate-corpus.mjs";
import { runGit } from "./lib/run-git.mjs";
import { resultLine, rulesetId, runSelfTest } from "./lib/checker-harness.mjs";
import { BINARY_PATH } from "./check-binary-size.mjs";

const CHECKER = "lint:profile-compiled-out";

/** The start of the first line of every profile file. */
export const FILE_MARKER = "# seamwright profile";

// The name literal of a `scope!` or `group!` call (its last argument), or of a `Site::new` or
// `Group::new` call (its only argument). The arguments before the literal hold no quote.
const NAME_CALL = /\b(?:(?:scope|group)!\s*\([^";]*?|(?:Site|Group)::new\s*\(\s*)"([^"\\]+)"\s*\)/g;

/**
 * The scope, group and site names declared in Rust sources.
 * @param {string[]} sources - the text of each source file; CRLF is accepted.
 * @returns {string[]} every distinct name, in first-seen order.
 *
 * @example findNames(['scope!(SIM, "solver.step");']) // ["solver.step"]
 */
export function findNames(sources) {
  const names = new Set();
  for (const text of sources) {
    for (const m of text.matchAll(NAME_CALL)) names.add(m[1]);
  }
  return [...names];
}

/**
 * The names a binary holds that a build without timers must not.
 * @param {Uint8Array} binaryBytes - the release binary.
 * @param {string[]} names - the declared names.
 * @returns {string[]} the names that contain a dot and occur in the bytes, then `FILE_MARKER` when
 * it occurs.
 *
 * @example leaked(Buffer.from("a solver.step b"), ["solver.step", "draw"]) // ["solver.step"]
 */
export function leaked(binaryBytes, names) {
  const bytes = Buffer.from(binaryBytes.buffer, binaryBytes.byteOffset, binaryBytes.byteLength);
  const found = names.filter((name) => name.includes(".") && bytes.includes(name, 0, "utf8"));
  if (bytes.includes(FILE_MARKER, 0, "utf8")) found.push(FILE_MARKER);
  return found;
}

/** @type {import("./lib/checker-harness.mjs").Specimen[]} */
export const SELF_TEST_SPECIMENS = [
  { label: "binary holding a dotted scope name", input: "\0solver.step\0", finding: true },
  { label: "binary holding the first line of a profile file", input: `${FILE_MARKER} 1\n`, finding: true },
  { label: "binary holding neither", input: "\0solver\0step\0", finding: false },
  { label: "binary holding only a name without a dot", input: "\0draw\0", finding: false },
];

/** Whether one self-test input, the text of a fabricated binary, yields a finding. */
export const selfTestJudge = (text) =>
  leaked(Buffer.from(text, "utf8"), findNames(['scope!(SIM, "solver.step"); scope!(UI, "draw");'])).length > 0;

/** Identity of the rules this checker applies. */
export function rulesetOf() {
  return rulesetId(findNames, leaked, NAME_CALL, FILE_MARKER, RUST_TEST_PATH);
}

/** Lists the tracked Rust sources through `runGit`, with a buffer sized for a repo-wide list. */
function listTrackedFiles() {
  const execFile = (cmd, args, opts) => execFileSync(cmd, args, { ...opts, maxBuffer: 64 * 1024 * 1024 });
  return runGit(["ls-files", "-z", "--", "src"], "the tracked source file list", { execFile });
}

/**
 * Runs the gate and returns the process exit code.
 * @param {{listFiles: () => {ok: boolean, stdout?: string, message?: string}, readFile: (path: string) => string, readBinary: () => Uint8Array, log: (m: string) => void, error: (m: string) => void}} io -
 * injected effects: `listFiles` returns a `runGit`-shaped result, `readFile` reads a source path,
 * `readBinary` reads the release binary, `log`/`error` receive output lines.
 * @returns {number} 0 when the binary holds no name, 1 when it holds one or is missing, 2 when the
 * run proves nothing: the file list cannot be read, no Rust file is listed, a listed file cannot be
 * read, or no name is collected.
 */
export function runGate({ listFiles, readFile, readBinary, log, error }) {
  const listed = listFiles();
  if (!listed.ok) {
    error(`${CHECKER}: ${listed.message}`);
    return 2;
  }
  const files = listed.stdout.split("\0").filter((f) => f && isRustSource(f) && !isRustTestPath(f));
  if (files.length === 0) {
    error(`${CHECKER}: scanned no files; a run that reads nothing proves nothing`);
    return 2;
  }
  const sources = [];
  for (const path of files) {
    try {
      sources.push(readFile(path));
    } catch (e) {
      error(`${CHECKER}: cannot read tracked file ${norm(path)}: ${e.message}`);
      return 2;
    }
  }
  const names = findNames(sources);
  const dotted = names.filter((name) => name.includes("."));
  if (dotted.length === 0) {
    error(`${CHECKER}: collected no scope name with a dot; a run that searches for nothing proves nothing`);
    return 2;
  }
  let bytes;
  try {
    bytes = readBinary();
  } catch (err) {
    if (err.code === "ENOENT") {
      error(`${CHECKER}: no release binary at ${BINARY_PATH}. Run \`cargo build --release\` first.`);
      return 1;
    }
    throw err;
  }
  const found = leaked(bytes, names);
  for (const name of found) {
    error(
      `TIMER IN A SHIPPING BUILD: the release binary holds "${name}". A build without the \`profile\` feature must hold no scope timer; find what keeps the name alive.`,
    );
  }
  log(
    resultLine(CHECKER, {
      ruleset: rulesetOf(),
      scanned: files.length,
      detail: `${dotted.length} dotted name(s) of ${names.length} searched for; ${found.length} found`,
    }),
  );
  return found.length === 0 ? 0 : 1;
}

if (isDirectEntry(import.meta.url)) {
  runSelfTest(CHECKER, SELF_TEST_SPECIMENS, selfTestJudge);
  process.exit(
    runGate({
      listFiles: listTrackedFiles,
      readFile: (p) => readFileSync(p, "utf8"),
      readBinary: () => readFileSync(BINARY_PATH),
      log: console.log,
      error: console.error,
    }),
  );
}
