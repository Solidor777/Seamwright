// SPDX-License-Identifier: GPL-3.0-only
// Drives a running program that listens for MCP on 127.0.0.1 and writes what it measures to a folder.
// Usage: node scripts/probe-drive.mjs --port N --out DIR --state NAME [--minimise] [--timings] [--closing]

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import os from "node:os";
import process from "node:process";

const args = new Map();
for (let i = 2; i < process.argv.length; i++) {
  const word = process.argv[i];
  if (!word.startsWith("--")) continue;
  const next = process.argv[i + 1];
  if (next === undefined || next.startsWith("--")) args.set(word.slice(2), true);
  else {
    args.set(word.slice(2), next);
    i++;
  }
}
const port = Number(args.get("port") ?? 8765);
const out = String(args.get("out") ?? "probe-out");
const state = String(args.get("state") ?? "front");
mkdirSync(out, { recursive: true });
const url = `http://127.0.0.1:${port}/`;

let sessionId = null;
let nextId = 1;

/** Reads the JSON-RPC answer with `id` out of a plain or event-stream body. */
function answerOf(text, contentType, id) {
  if (!contentType.includes("text/event-stream")) return JSON.parse(text);
  for (const line of text.split("\n")) {
    if (!line.startsWith("data:")) continue;
    const body = line.slice(5).trim();
    if (body === "") continue;
    const parsed = JSON.parse(body);
    if (parsed.id === id) return parsed;
  }
  throw new Error("no answer in the stream");
}

/** One JSON-RPC request; resolves the parsed answer and the response headers. */
async function rpc(method, params, signal) {
  const id = nextId++;
  const headers = { "content-type": "application/json", accept: "application/json, text/event-stream" };
  if (sessionId) headers["mcp-session-id"] = sessionId;
  const response = await fetch(url, {
    method: "POST",
    headers,
    body: JSON.stringify({ jsonrpc: "2.0", id, method, params }),
    signal,
  });
  const text = await response.text();
  const sid = response.headers.get("mcp-session-id");
  if (sid) sessionId = sid;
  return answerOf(text, response.headers.get("content-type") ?? "", id);
}

/** Calls a tool and returns its content, the error flag and the milliseconds the call took. */
async function call(name, toolArguments = {}, signal) {
  const started = performance.now();
  const answer = await rpc("tools/call", { name, arguments: toolArguments }, signal);
  const ms = performance.now() - started;
  if (answer.error) throw new Error(`${name}: ${JSON.stringify(answer.error)}`);
  return { content: answer.result.content, isError: answer.result.isError === true, ms };
}

/** The text of a result's first block. */
const textOf = (result) => result.content.find((block) => block.type === "text")?.text ?? "";

/** Writes the picture of a result to a file and returns its byte count. */
function savePicture(result, name) {
  const block = result.content.find((item) => item.type === "image");
  if (!block) return { saved: false, reason: textOf(result) };
  const bytes = Buffer.from(block.data, "base64");
  writeFileSync(join(out, name), bytes);
  return { saved: true, bytes: bytes.length, file: name };
}

const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

/** The named controls of the window right now. */
async function controls() {
  const result = await call("controls");
  return { ...JSON.parse(textOf(result)), ms: result.ms };
}

/** Finds the control with `label`. */
function find(list, label) {
  return list.controls.find((control) => control.label === label);
}

/** The middle of a control's rectangle. */
const middle = (control) => ({ x: (control.x0 + control.x1) / 2, y: (control.y0 + control.y1) / 2 });

/** A click as a person makes it: a move, a press and a release, each in its own frame. */
async function click(at) {
  await call("events", { events: [{ type: "move", ...at }] });
  await call("events", { events: [{ type: "button", pressed: true, ...at }] });
  await call("events", { events: [{ type: "button", pressed: false, ...at }] });
}

/** A key as a person presses it. */
async function press(key) {
  await call("events", { events: [{ type: "key", key, pressed: true }] });
  await call("events", { events: [{ type: "key", key, pressed: false }] });
}

const readings = { state, platform: process.platform, cpus: os.cpus().length, load: os.loadavg() };
await rpc("initialize", {
  protocolVersion: "2025-06-18",
  capabilities: {},
  clientInfo: { name: "probe-drive", version: "0" },
});
await fetch(url, {
  method: "POST",
  headers: { "content-type": "application/json", accept: "application/json, text/event-stream", "mcp-session-id": sessionId },
  body: JSON.stringify({ jsonrpc: "2.0", method: "notifications/initialized" }),
}).then((response) => response.text());

if (args.get("minimise")) await call("window", { minimized: true });
readings.window = JSON.parse(textOf(await call("window")));

// The File menu.
const before = await controls();
const file = find(before, "File");
readings.fileControl = file ?? null;
if (file) {
  await click(middle(file));
  const after = await controls();
  readings.menu = {
    controlsBefore: before.controls.length,
    controlsAfter: after.controls.length,
    openEntryShown: Boolean(find(after, "Open…")),
  };
  await press("Escape");
}

// A rectangle drawn with the rectangle tool and a ten point drag.
const canvas = find(await controls(), "Pattern canvas");
readings.canvasControl = canvas ?? null;
const pictureBefore = await call("picture");
readings.pictureBefore = savePicture(pictureBefore, `${state}-before.png`);
if (canvas) {
  await press("R");
  const x0 = canvas.x0 + (canvas.x1 - canvas.x0) * 0.3;
  const y0 = canvas.y0 + (canvas.y1 - canvas.y0) * 0.3;
  const dx = (canvas.x1 - canvas.x0) * 0.3;
  const dy = (canvas.y1 - canvas.y0) * 0.2;
  const points = Array.from({ length: 10 }, (_, i) => ({ x: x0 + (dx * i) / 9, y: y0 + (dy * i) / 9 }));
  await call("events", { events: [{ type: "move", ...points[0] }] });
  await call("events", { events: [{ type: "button", pressed: true, ...points[0] }] });
  for (const point of points.slice(1)) await call("events", { events: [{ type: "move", ...point }] });
  await call("events", { events: [{ type: "button", pressed: false, ...points[9] }] });
}
const immediate = await call("picture");
readings.pictureImmediate = { ...savePicture(immediate, `${state}-after.png`), ms: immediate.ms };
await new Promise((resolve) => setTimeout(resolve, 1500));
const later = await call("picture");
readings.pictureLater = { ...savePicture(later, `${state}-later.png`), ms: later.ms };
const bytesOf = (result) => result.content.find((item) => item.type === "image")?.data ?? "";
readings.pictureImmediateEqualsLater = bytesOf(immediate) === bytesOf(later);
readings.pictureChangedByDrag = bytesOf(pictureBefore) !== bytesOf(immediate);
readings.frames = JSON.parse(textOf(await call("frames")));
await press("Escape");

if (args.get("timings")) {
  readings.timings = {};
  for (const name of ["empty", "controls", "picture"]) {
    const times = [];
    for (let i = 0; i < 100; i++) times.push((await call(name)).ms);
    readings.timings[name] = { median: median(times), largest: Math.max(...times), smallest: Math.min(...times) };
  }
}

if (args.get("closing")) {
  const controller = new AbortController();
  const cut = setTimeout(() => controller.abort(), 1000);
  const started = Date.now();
  let outcome = "answered";
  try {
    await call("slow", { seconds: 8 }, controller.signal);
  } catch (error) {
    outcome = String(error.name ?? error);
  }
  clearTimeout(cut);
  readings.closing = { outcome, clientMs: Date.now() - started };
  await new Promise((resolve) => setTimeout(resolve, 3000));
  readings.closing.journal = textOf(await call("journal")).split("\n");
}

if (args.get("minimise")) await call("window", { minimized: false });
writeFileSync(join(out, `readings-${state}.json`), JSON.stringify(readings, null, 2));
process.stdout.write(JSON.stringify(readings, null, 2) + "\n");
