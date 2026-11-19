// SPDX-License-Identifier: GPL-3.0-only
// Fails when the tracking documents under docs/ stop describing their own kind of content, or stop
// agreeing with the repository.
//
// A tracking document is only useful while a reader can trust its category: a roadmap that
// narrates history, or a deferral list that holds bugs, makes every entry suspect. Each document
// carries a fixed purpose statement (CANONICAL below) and the checks make its category mechanical:
//
//   roadmap          forward work only: headings and list items; no status words, history,
//                    decision justification, dates, or checked boxes.
//   history          append-only work log: dated sections in order, and every earlier version of
//                    the file is a byte prefix of the next one in git history.
//   deferral list    deferred work only: no bug entries, no finding records.
//   open/closed bugs `- [Kind] summary` entries; a summary is in exactly one of the two files.
//   findings         `- Title: … Summary: … Status: …` records of review anomalies.
//
// Referential checks bind the documents to the repository: a backticked path in a live document
// must exist, a `TODO:` comment in source must be logged in the deferral list, and no debug dump
// may be tracked. The history and closed-bug files are exempt from the path check because they
// describe things that may since have been removed.
//
// LIMIT: this verifies structure, category and referential integrity. It cannot verify that a
// document is COMPLETE or TRUE; keeping the documents current at the end of a unit of work stays
// an obligation of the author, and a green run is not evidence that nothing is missing.

import { existsSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import process from "node:process";
import { isDirectEntry } from "./lib/is-main.mjs";
import { runGit } from "./lib/run-git.mjs";
import { norm } from "./lib/gate-corpus.mjs";
import { splitLine } from "./lib/comment-span.mjs";
import { ROOTS, COVERED_EXTS } from "./check-file-lines.mjs";
import { requireScanned, resultLine, rulesetId, runSelfTest } from "./lib/checker-harness.mjs";

const CHECKER = "lint:doc-sync";

export const DOCS_DIR = "docs";
export const DUMPS_DIR = "debug/dumps";

/** The role, title and purpose blockquote of every tracking document, keyed by file name. */
export const CANONICAL = JSON.parse(readFileSync(new URL("./lib/tracking-docs.json", import.meta.url), "utf8"));

/** The category each tracking document holds; every check branches on a role, never on a file name. */
export const ROLES = ["roadmap", "history", "deferrals", "open-bugs", "closed-bugs", "findings"];

/**
 * File name of the tracking document that carries a role.
 * @param {string} role - one of `ROLES`.
 * @returns {string} the document's file name.
 * @throws {Error} naming the role when no document carries it.
 */
export function docNameForRole(role) {
  const name = Object.keys(CANONICAL).find((n) => CANONICAL[n].role === role);
  if (name === undefined) throw new Error(`no tracking document has the role "${role}"`);
  return name;
}

/**
 * Repository-relative path of the tracking document that carries a role.
 * @param {string} role - one of `ROLES`.
 * @returns {string} the path, with a forward slash.
 */
export function docPathForRole(role) {
  return `${DOCS_DIR}/${docNameForRole(role)}`;
}

export const TODO_FILE = docPathForRole("deferrals");
export const HISTORY_FILE = docPathForRole("history");

const FINDING_STATUSES = ["Needs Review", "Confirmed", "Dismissed"];
const BUG_LINE = /^- \[([^\]]+)\] (\S.*)$/;
const FINDING_LINE = /^- Title: (\S.*?) Summary: (\S.*?) Status: (.+)$/;
const HEADING = /^#{1,6}\s+\S/;
const LIST_ITEM = /^\s*(?:[-*]|\d+\.)\s+\S/;

/** Words that make a roadmap line a status report, a history narration, or a decision record. */
export const PLAN_BANNED = [
  { name: "checked box", re: /\[[xX]\]/ },
  { name: "done marker", re: /[✅✔☑]/u },
  { name: "date", re: /\b\d{4}-\d{2}-\d{2}\b/ },
  {
    name: "status word",
    re: /\b(done|completed?|finished|shipped|landed|merged|implemented|delivered|resolved|already)\b/i,
  },
  {
    name: "history narration",
    re: /\b(previously|formerly|originally|used to|no longer|was|were|had been|has been|have been|ended up)\b/i,
  },
  {
    name: "decision justification",
    re: /\b(because|rationale|reasoning|decision|decided|chose|chosen|justif\w+|trade-?offs?|instead of|why)\b/i,
  },
];

/** Header errors plus the lines after the canonical title + purpose block, with 1-based numbers. */
function bodyAfterHeader(lines, name) {
  const { title, purpose } = CANONICAL[name];
  const errors = [];
  if (lines[0] !== `# ${title}`) errors.push({ line: 1, message: `must open with "# ${title}"` });
  if (lines[1] !== "" || lines[2] !== `> ${purpose}`) {
    errors.push({ line: 3, message: "the purpose statement after the title must match the canonical text exactly" });
  }
  return { errors, body: lines.slice(3).map((text, i) => ({ text, line: i + 4 })) };
}

/** @returns {{line:number,message:string}[]} problems in a tracking document's own text. */
export function checkTrackingFile(name, text) {
  const lines = text.replace(/\r/g, "").split("\n");
  const { errors, body } = bodyAfterHeader(lines, name);
  const role = CANONICAL[name].role;
  for (const { text: t, line } of body) {
    if (t.trim() === "") continue;
    if (role === "roadmap") {
      if (!HEADING.test(t) && !LIST_ITEM.test(t) && !/^\s{2,}\S/.test(t)) {
        errors.push({ line, message: "roadmap body lines are headings or list items; a free paragraph is narration" });
      }
      for (const b of PLAN_BANNED) {
        const m = t.match(b.re);
        if (m) errors.push({ line, message: `a forward roadmap excludes this ${b.name}: "${m[0]}"` });
      }
    } else if (role === "history") {
      if (/^\s*[-*]\s*\[ \]/.test(t)) errors.push({ line, message: "the work log records finished work; no open checkbox" });
      if (/^##\s/.test(t) && !/^## \d{4}-\d{2}-\d{2} — \S/.test(t)) {
        errors.push({ line, message: 'work-log sections are headed "## YYYY-MM-DD — title"' });
      }
    } else if (role === "deferrals") {
      if (BUG_LINE.test(t) || /^\s*[-*]\s*BUG\b/i.test(t)) errors.push({ line, message: "bug entries belong in the open-bugs document" });
      if (FINDING_LINE.test(t) || /\bStatus:\s*Needs Review\b/.test(t)) {
        errors.push({ line, message: "review findings belong in the post-work findings document" });
      }
    } else if (role === "open-bugs" || role === "closed-bugs") {
      if (!HEADING.test(t) && !BUG_LINE.test(t)) errors.push({ line, message: "bug lines are `- [Kind] summary`" });
    } else if (role === "findings") {
      if (HEADING.test(t)) continue;
      const m = t.match(FINDING_LINE);
      if (!m) errors.push({ line, message: "finding lines are `- Title: … Summary: … Status: …`" });
      else if (!FINDING_STATUSES.includes(m[3].trim())) {
        errors.push({ line, message: `Status must be one of ${FINDING_STATUSES.join(" | ")}` });
      }
    }
  }
  if (role === "history") {
    const dates = body.map((b) => b.text.match(/^## (\d{4}-\d{2}-\d{2}) — /)).filter(Boolean).map((m) => m[1]);
    for (let i = 1; i < dates.length; i++) {
      if (dates[i] < dates[i - 1]) errors.push({ line: 1, message: `work-log dates must not decrease (${dates[i]} after ${dates[i - 1]})` });
    }
  }
  return errors;
}

/** Summaries that appear in both the open and closed bug files. */
export function bugOverlap(openText, closedText) {
  const summaries = (t) => new Set(t.split("\n").map((l) => l.replace(/\r$/, "").match(BUG_LINE)?.[2].trim()).filter(Boolean));
  const closed = summaries(closedText);
  return [...summaries(openText)].filter((s) => closed.has(s));
}

/** Repo-path-looking backticked tokens in `text`, with line numbers. */
export function pathReferences(text) {
  const out = [];
  text.replace(/\r/g, "").split("\n").forEach((line, i) => {
    for (const m of line.matchAll(/`([^`\s]+)`/g)) {
      const tok = m[1];
      if (!/^[\w.\-/]+$/.test(tok)) continue;
      if (!tok.includes("/") && !/\.(md|rs|ts|mjs|js|toml|ya?ml|json|svelte)$/.test(tok)) continue;
      if (/^(target|dist|dist-docs|node_modules|debug|https?:)/.test(tok)) continue;
      out.push({ line: i + 1, path: tok });
    }
  });
  return out;
}

/** `TODO:` comment texts in `source` that `todoLog` does not contain. */
export function unloggedTodos(source, todoLog) {
  const squash = (s) => s.replace(/\s+/g, " ").replace(/[\s.;,]+$/, "").trim().toLowerCase();
  const log = squash(todoLog);
  const out = [];
  let state = { inBlock: false, inHtml: false };
  source.replace(/\r/g, "").split("\n").forEach((line, i) => {
    const r = splitLine(line, state);
    state = r.state;
    // A backtick before the marker means prose quoting it, not a deferral.
    const m = r.comment.match(/(?<!`)\bTODO:\s*(\S.*)$/);
    if (m && !log.includes(squash(m[1].replace(/\*\/\s*$/, "")))) out.push({ line: i + 1, text: m[1].trim() });
  });
  return out;
}

/** Whether `prev` is a byte prefix of `next` after newline normalisation. */
export const isAppendOnly = (prev, next) => next.replace(/\r/g, "").startsWith(prev.replace(/\r/g, ""));

/** A roadmap document holding the canonical header followed by `body`. */
const roadmapWith = (body) => {
  const name = docNameForRole("roadmap");
  return [name, `# ${CANONICAL[name].title}\n\n> ${CANONICAL[name].purpose}\n${body}`];
};
const SPECIMEN_BUG = "- [Crash] Panic on start.\n";

/** @type {import("./lib/checker-harness.mjs").Specimen[]} */
export const SELF_TEST_SPECIMENS = [
  {
    label: "roadmap item with a status word",
    input: () => checkTrackingFile(...roadmapWith("\n- Work that was finished.\n")).length > 0,
    finding: true,
  },
  { label: "bug listed as open and closed", input: () => bugOverlap(SPECIMEN_BUG, SPECIMEN_BUG).length > 0, finding: true },
  { label: "deferral marker missing from the log", input: () => unloggedTodos("// TODO: do a thing", "").length > 0, finding: true },
  { label: "edited earlier content", input: () => !isAppendOnly("a\n", "b\n"), finding: true },
  {
    label: "roadmap item still to do",
    input: () => checkTrackingFile(...roadmapWith("\n- Build the registry.\n")).length > 0,
    finding: false,
  },
  { label: "deferral marker present in the log", input: () => unloggedTodos("// TODO: do a thing", "do a thing").length > 0, finding: false },
];

/** Whether one self-test input yields a finding; each input is a thunk that runs one check. */
export const selfTestJudge = (thunk) => thunk();

/** Identity of the rules this checker applies. */
export function rulesetOf() {
  return rulesetId(
    checkTrackingFile,
    bugOverlap,
    pathReferences,
    unloggedTodos,
    isAppendOnly,
    ...PLAN_BANNED.flatMap((b) => [b.name, b.re.source]),
    CANONICAL,
    FINDING_STATUSES,
    BUG_LINE,
    FINDING_LINE,
    HEADING,
    LIST_ITEM,
  );
}

const execFile = (cmd, args, opts) => execFileSync(cmd, args, { ...opts, maxBuffer: 64 * 1024 * 1024 });
function git(args, what) {
  const r = runGit(args, what, { execFile });
  if (!r.ok) {
    console.error(r.message);
    process.exit(2);
  }
  return r.stdout;
}
const tryGit = (args) => {
  const r = runGit(args, "a file revision", { execFile });
  return r.ok ? r.stdout : null;
};

function main() {
  runSelfTest(CHECKER, SELF_TEST_SPECIMENS, selfTestJudge);
  const errors = [];
  const fail = (file, line, message) => errors.push(`${file}:${line}: ${message}`);
  const texts = {};
  for (const name of Object.keys(CANONICAL)) {
    const path = join(DOCS_DIR, name);
    if (!existsSync(path)) {
      fail(norm(path), 1, "required tracking document is missing");
      continue;
    }
    texts[name] = readFileSync(path, "utf8");
    for (const e of checkTrackingFile(name, texts[name])) fail(norm(path), e.line, e.message);
  }
  const textOf = (role) => texts[docNameForRole(role)];
  if (textOf("open-bugs") && textOf("closed-bugs")) {
    for (const s of bugOverlap(textOf("open-bugs"), textOf("closed-bugs"))) {
      fail(docPathForRole("open-bugs"), 1, `"${s.slice(0, 60)}" is also listed as closed`);
    }
  }

  const tracked = git(["ls-files", "-z"], "the tracked file list").split("\0").filter(Boolean).map(norm);
  const liveDocs = [
    ...["roadmap", "deferrals", "open-bugs", "findings"].map(docPathForRole),
    ...tracked.filter((p) => p.startsWith("docs/design/") && p.endsWith(".md")),
  ];
  for (const doc of liveDocs) {
    if (!existsSync(doc)) continue;
    for (const ref of pathReferences(readFileSync(doc, "utf8"))) {
      if (!existsSync(ref.path) && !existsSync(join(DOCS_DIR, ref.path))) fail(doc, ref.line, `references missing path \`${ref.path}\``);
    }
  }

  if (existsSync(HISTORY_FILE)) {
    const revs = git(["log", "--format=%H", "--reverse", "--", HISTORY_FILE], "the revisions of the history file").split("\n").filter(Boolean);
    let prev = "";
    for (const sha of revs) {
      const cur = tryGit(["show", `${sha}:${HISTORY_FILE}`]);
      if (cur === null) continue;
      if (!isAppendOnly(prev, cur)) fail(HISTORY_FILE, 1, `commit ${sha.slice(0, 7)} edited earlier content; the file is append-only`);
      prev = cur;
    }
    const head = revs.length > 0 ? tryGit(["show", `HEAD:${HISTORY_FILE}`]) : null;
    if (head !== null && !isAppendOnly(head, textOf("history") ?? head)) {
      fail(HISTORY_FILE, 1, "the working copy edits content already committed; the file is append-only");
    }
  }

  const todoLog = textOf("deferrals") ?? "";
  const sourceFiles = tracked.filter(
    (p) => ROOTS.some((r) => p.startsWith(`${r}/`)) && COVERED_EXTS.has(p.slice(p.lastIndexOf("."))),
  );
  for (const file of sourceFiles) {
    for (const t of unloggedTodos(readFileSync(file, "utf8"), todoLog)) {
      fail(file, t.line, `deferral marker is not logged in ${TODO_FILE}: "${t.text.slice(0, 60)}"`);
    }
  }

  for (const p of tracked.filter((t) => t.startsWith(`${DUMPS_DIR}/`))) fail(p, 1, "debug dumps are ephemeral and never tracked");

  for (const e of errors) console.error(e);
  const docsRead = Object.keys(texts).length;
  requireScanned(CHECKER, docsRead + sourceFiles.length);
  console.log(
    resultLine(CHECKER, {
      ruleset: rulesetOf(),
      scanned: docsRead + sourceFiles.length,
      detail: `${Object.keys(CANONICAL).length} tracking documents, ${sourceFiles.length} source files, ${errors.length} error(s)`,
    }),
  );
  process.exit(errors.length === 0 ? 0 : 1);
}

if (isDirectEntry(import.meta.url)) main();
