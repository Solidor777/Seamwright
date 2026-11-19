// SPDX-License-Identifier: GPL-3.0-only
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { test, expect } from "vitest";
import { PROVENANCE_FILE } from "./check-license-headers.mjs";
import { runGit } from "./lib/run-git.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

test("LICENSE is the GNU General Public License version 3", () => {
  const t = readFileSync(join(root, "LICENSE"), "utf8");
  expect(t.trimStart().startsWith("GNU GENERAL PUBLIC LICENSE")).toBe(true);
  expect(t).toContain("Version 3, 29 June 2007");
  expect(t.trimEnd().endsWith("<https://www.gnu.org/licenses/why-not-lgpl.html>.")).toBe(true);
});

test("README states the licence and has an attribution section that links the provenance list", () => {
  const t = readFileSync(join(root, "README.md"), "utf8");
  expect(t).toContain("GPL-3.0-only");
  expect(t).toMatch(/^## Licence\r?$/m);
  expect(t).toMatch(/^## Attribution\r?$/m);
  expect(t).toContain(PROVENANCE_FILE);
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
