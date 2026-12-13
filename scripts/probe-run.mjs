// SPDX-License-Identifier: GPL-3.0-only
// Starts the release program with its probe server on a free local port, drives it through
// scripts/probe-drive.mjs for each state, and stops the copy it started.
// Usage: node scripts/probe-run.mjs OUT_DIR

import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, statSync } from "node:fs";
import { join } from "node:path";
import net from "node:net";
import os from "node:os";
import process from "node:process";

const out = process.argv[2] ?? "probe-out";
mkdirSync(out, { recursive: true });
const port = 48731;
const binary = join("target", "release", process.platform === "win32" ? "seamwright.exe" : "seamwright");
const home = mkdtempSync(join(os.tmpdir(), "probe-home-"));
const env = {
  ...process.env,
  SEAMWRIGHT_PROBE_PORT: String(port),
  HOME: home,
  USERPROFILE: home,
  APPDATA: join(home, "roaming"),
  LOCALAPPDATA: join(home, "local"),
  XDG_CONFIG_HOME: join(home, "config"),
  XDG_DATA_HOME: join(home, "data"),
};
process.stdout.write(`binary bytes: ${statSync(binary).size}\n`);
const child = spawn(binary, [], { env, stdio: "inherit" });
let exited = null;
child.on("exit", (code, signal) => {
  exited = { code, signal };
});

/** Resolves when the port accepts a connection, or false after `seconds`. */
async function waitForPort(seconds) {
  const until = Date.now() + seconds * 1000;
  while (Date.now() < until && exited === null) {
    const open = await new Promise((resolve) => {
      const socket = net.connect(port, "127.0.0.1");
      socket.on("connect", () => {
        socket.destroy();
        resolve(true);
      });
      socket.on("error", () => resolve(false));
    });
    if (open) return true;
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  return false;
}

let failed = false;
if (await waitForPort(120)) {
  await new Promise((resolve) => setTimeout(resolve, 5000));
  const runs = [
    ["--state", "front", "--timings", "--closing"],
    ["--state", "minimised", "--minimise"],
  ];
  for (const extra of runs) {
    const result = spawnSync(process.execPath, ["scripts/probe-drive.mjs", "--port", String(port), "--out", out, ...extra], {
      stdio: "inherit",
    });
    if (result.status !== 0) failed = true;
  }
} else {
  process.stdout.write(`the program did not open its port; exited: ${JSON.stringify(exited)}\n`);
  failed = true;
}
child.kill();
process.exit(failed ? 1 : 0);
