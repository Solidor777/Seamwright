// SPDX-License-Identifier: GPL-3.0-only
import { test, expect } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import "./parse.js";
import "./layout.js";

const { parse, rowsByDepth, visibleRange, frameAt, scopeTable, scopeSeries, spanPath, ticks, formatMs, colourIndex, stripColumns, columnOfFrame } =
  globalThis.SeamwrightProfile;

const SAMPLE_PATH = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../src/seamwright-prof/src/on/write/sample-profile.txt",
);
const profile = parse(readFileSync(SAMPLE_PATH, "utf8")).profile;
const MS = 1e6;

test("rowsByDepth splits a thread's spans into one sorted row for each depth", () => {
  const rows = rowsByDepth(profile.spans[0]);
  expect(rows).toHaveLength(2);
  expect(Array.from(rows[0].start)).toEqual([2 * MS, 10 * MS, 15 * MS, 30 * MS, 33.5 * MS, 50 * MS]);
  expect(Array.from(rows[1].start)).toEqual([11 * MS, 15.1 * MS, 30.5 * MS, 33.6 * MS]);
  expect(Array.from(rows[1].name)).toEqual([2, 4, 2, 4]);
  expect(Array.from(rows[1].length)).toEqual([2 * MS, 0.8 * MS, 2 * MS, 0.3 * MS]);
});

test("visibleRange returns the spans that overlap a time window", () => {
  const row = rowsByDepth(profile.spans[0])[0];
  expect(visibleRange(row.start, row.length, 11 * MS, 31 * MS)).toEqual([1, 4]);
  expect(visibleRange(row.start, row.length, 0, 100 * MS)).toEqual([0, 6]);
  expect(visibleRange(row.start, row.length, 100 * MS, 200 * MS)).toEqual([6, 6]);
  expect(visibleRange(row.start, row.length, 0, 1 * MS)).toEqual([0, 0]);
});

test("visibleRange leaves out a span that only touches the window", () => {
  const row = rowsByDepth(profile.spans[0])[0];
  // The first span ends at 8.5 ms and the second starts at 10 ms.
  expect(visibleRange(row.start, row.length, 8.5 * MS, 10 * MS)).toEqual([1, 1]);
});

test("visibleRange agrees with a plain scan on many spans", () => {
  const n = 1000;
  const start = Float64Array.from({ length: n }, (_, i) => i * 10);
  const length = Float64Array.from({ length: n }, (_, i) => 1 + (i % 7));
  for (const [from, to] of [[0, 5], [15, 4321], [9990, 20000], [505, 506], [3, 3]]) {
    const scan = [];
    for (let i = 0; i < n; i++) if (start[i] + length[i] > from && start[i] < to) scan.push(i);
    const [lo, hi] = visibleRange(start, length, from, to);
    expect([lo, hi]).toEqual(scan.length === 0 ? [lo, lo] : [scan[0], scan.at(-1) + 1]);
  }
});

test("frameAt finds the frame that holds a time", () => {
  const frames = profile.frames;
  expect(frameAt(frames, 5)).toBe(-1);
  expect(frameAt(frames, 10)).toBe(0);
  expect(frameAt(frames, 29.9)).toBe(0);
  expect(frameAt(frames, 30)).toBe(1);
  expect(frameAt(frames, 69)).toBe(2);
  expect(frameAt(frames, 71)).toBe(-1);
  expect(frameAt({ start: [], work: [], wait: [] }, 1)).toBe(-1);
});

test("scopeTable for one frame equals that frame's row", () => {
  const table = scopeTable(profile, 0, new Set());
  expect(table.map((row) => row.path)).toEqual(profile.columns);
  expect(table.map((row) => row.total)).toEqual(profile.rows[0]);
  const interfaceRow = table[0];
  expect(interfaceRow).toMatchObject({ name: "interface", group: "ui", depth: 1, column: 0, calls: 1, total: 4.25, mean: 4.25, min: null, max: null });
  expect(interfaceRow.self).toBeCloseTo(2.25, 9);
  expect(table[2].self).toBeCloseTo(0.2, 9);
  expect(table[9]).toMatchObject({ path: "[not-covered]", group: null, total: 0.75, self: 0.75 });
});

test("scopeTable for a frame outside the slowest list has no call counts", () => {
  const few = { ...profile, slowest: profile.slowest.slice(0, 1) };
  const table = scopeTable(few, 1, new Set());
  expect(table[0]).toMatchObject({ path: "interface", total: 3, calls: null, mean: null });
});

test("scopeTable for the whole run equals the summary totals", () => {
  const table = scopeTable(profile, null, new Set());
  const lines = profile.summary.filter((line) => line.depth > 0);
  expect(table).toHaveLength(lines.length);
  expect(table.map((row) => row.total)).toEqual(lines.map((line) => line.total));
  expect(table[1]).toMatchObject({ path: "interface/draw", name: "draw", group: "ui", calls: 2, total: 4, self: 4, mean: 2, min: 2, max: 2, column: 1 });
  expect(table.at(-1)).toMatchObject({ path: "[main]/io.load", group: "io", column: -1, total: 6.5 });
});

test("hiding a group removes its scopes", () => {
  const whole = scopeTable(profile, null, new Set(["sim"]));
  expect(whole.some((row) => row.group === "sim")).toBe(false);
  expect(whole.some((row) => row.path === "[seamwright-sim]")).toBe(true);
  const frame = scopeTable(profile, 0, new Set(["sim", "gpu"]));
  expect(frame.map((row) => row.path)).toEqual([
    "interface", "interface/draw", "render", "render/view3d.prepare", "[seamwright-sim]", "[gpu]", "[not-covered]",
  ]);
});

test("scopeSeries returns one value for each frame", () => {
  expect(scopeSeries(profile, 0)).toEqual([4.25, 3, 1]);
  expect(scopeSeries(profile, 6)).toEqual([19, 0, 0]);
});

test("spanPath names a span by the scopes around it", () => {
  const main = rowsByDepth(profile.spans[0]);
  const gpu = rowsByDepth(profile.spans[2]);
  expect(spanPath(profile, main, 0, 1, 0)).toBe("interface/draw");
  expect(spanPath(profile, main, 0, 1, 1)).toBe("render/view3d.prepare");
  expect(spanPath(profile, main, 0, 0, 3)).toBe("interface");
  expect(spanPath(profile, gpu, 2, 0, 1)).toBe("[gpu]/view3d.paint");
  expect(profile.columns).toContain(spanPath(profile, gpu, 2, 0, 0));
});

test("ticks are round numbers inside the window", () => {
  expect(ticks(0, 100, 5)).toEqual([0, 20, 40, 60, 80, 100]);
  expect(ticks(12.5, 13.4, 5)).toEqual([12.6, 12.8, 13, 13.2, 13.4]);
  expect(ticks(3, 3, 5)).toEqual([]);
});

test("formatMs picks a unit that keeps three figures", () => {
  expect(formatMs(1234.5)).toBe("1235 ms");
  expect(formatMs(21.4)).toBe("21.4 ms");
  expect(formatMs(2)).toBe("2.00 ms");
  expect(formatMs(0.75)).toBe("750 µs");
  expect(formatMs(0.0123)).toBe("12.3 µs");
  expect(formatMs(0.00031)).toBe("310 ns");
  expect(formatMs(0)).toBe("0");
});

test("colourIndex is fixed for a name and inside the palette", () => {
  const names = ["solver.step", "interface", "draw", "view3d.paint", "physics"];
  for (const name of names) {
    const index = colourIndex(name, 8);
    expect(index).toBe(colourIndex(name, 8));
    expect(index).toBeGreaterThanOrEqual(0);
    expect(index).toBeLessThan(8);
  }
  expect(new Set(names.map((name) => colourIndex(name, 8))).size).toBeGreaterThan(1);
});

test("stripColumns shows the slowest frame of each column", () => {
  expect(stripColumns([6, 4, 1], 3)).toEqual([0, 1, 2]);
  expect(stripColumns([1, 9, 2, 3, 8, 4], 3)).toEqual([1, 3, 4]);
  expect(stripColumns([5, 7], 4)).toEqual([0, 1]);
  expect(stripColumns([], 4)).toEqual([]);
});

test("columnOfFrame names the column whose run of frames holds the frame", () => {
  for (const [frames, width] of [[3, 2], [6, 3], [7, 4], [100, 7], [5, 9], [1000, 333]]) {
    const columns = Math.min(frames, width);
    const work = Array.from({ length: frames }, () => 1);
    // With equal work each column shows the first frame of its run, so the shown frames are the
    // starts of the runs.
    const starts = stripColumns(work, width);
    for (let frame = 0; frame < frames; frame++) {
      const column = columnOfFrame(frame, frames, columns);
      expect(starts[column]).toBeLessThanOrEqual(frame);
      if (column + 1 < columns) expect(starts[column + 1]).toBeGreaterThan(frame);
    }
  }
});
