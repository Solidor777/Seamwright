// SPDX-License-Identifier: GPL-3.0-only
// Runs the command it is given (a cargo command) with cargo's compile jobs and the test threads
// limited to what the machine can spare right now, and passes on the command's exit code.
//
//   node scripts/limited-cargo.mjs cargo test -p seamwright-doc
//
// Limit = min(half of the logical processors, processors idle at this moment), never below 1.
// Half keeps a build from taking the whole machine even when it is idle; the idle count keeps it
// off processors the user's programs are using. Neither number is stored: both are read at each
// start, so the limit follows the machine and its load.
// The limit goes in as CARGO_BUILD_JOBS (cargo compile jobs) and RUST_TEST_THREADS (libtest and
// doc tests). A `-j`, `--jobs` or `--test-threads` on the given command line replaces the
// matching one.
// Idle processors come from two samples of os.cpus() times, which Node fills on Windows, macOS and
// Linux; os.loadavg() is always zero on Windows and so cannot serve.
import { spawnSync } from "node:child_process";
import { availableParallelism, cpus } from "node:os";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import process from "node:process";
import { isDirectEntry } from "./lib/is-main.mjs";

const SAMPLE_MS = 250;

/** The limit for a machine of `total` logical processors of which `idle` are idle now; at least 1. */
export function computeLimit(total, idle) {
  return Math.max(1, Math.min(Math.floor(total / 2), Math.floor(idle)));
}

/** Idle processors between two `os.cpus()` samples: the idle share of elapsed cpu time times the processor count. */
export function idleProcessors(before, after) {
  let idle = 0;
  let all = 0;
  for (let i = 0; i < before.length; i++) {
    const a = before[i].times;
    const b = after[i].times;
    idle += b.idle - a.idle;
    for (const k of Object.keys(b)) all += b[k] - a[k];
  }
  return all > 0 ? (idle / all) * before.length : before.length;
}

/** The environment additions for `args`: a limit the caller already gave on the command line is left alone. */
export function limitEnv(args, limit) {
  const own = args.slice(0, args.includes("--") ? args.indexOf("--") : args.length);
  const jobs = own.some((a) => a === "-j" || a === "--jobs" || /^-j\d+$/.test(a) || a.startsWith("--jobs="));
  const threads = args.some((a) => a === "--test-threads" || a.startsWith("--test-threads="));
  return {
    ...(jobs ? {} : { CARGO_BUILD_JOBS: String(limit) }),
    ...(threads ? {} : { RUST_TEST_THREADS: String(limit) }),
  };
}

/** The command a gate runs on a developer machine: a cargo command goes through this script; CI (the `CI` variable) runs it as written. */
export function localCommand(command, env) {
  return command.startsWith("cargo ") && !env.CI ? `node scripts/limited-cargo.mjs ${command}` : command;
}

if (isDirectEntry(import.meta.url)) {
  const [program, ...args] = process.argv.slice(2);
  if (!program) {
    console.error("usage: node scripts/limited-cargo.mjs <command> [args...]");
    process.exit(2);
  }
  const before = cpus();
  await new Promise((done) => setTimeout(done, SAMPLE_MS));
  const total = availableParallelism();
  const idle = idleProcessors(before, cpus());
  const limit = computeLimit(total, idle);
  console.log(`limited-cargo: ${total} processors, ${idle.toFixed(1)} idle, limit ${limit}`);
  const result = spawnSync(program, args, {
    stdio: "inherit",
    env: { ...process.env, ...limitEnv(args, limit) },
    // Windows finds `cargo` (no `.exe` given) only through a shell lookup of PATHEXT; any other
    // program is spawned directly so its arguments are not re-parsed by a shell.
    shell: process.platform === "win32" && program === "cargo",
  });
  process.exit(result.status ?? 1);
}
