# History

> Completed milestones and work log. Append-only: add new dated sections at the end and never edit an earlier one.

## 2026-10-14 — Project bootstrap

- Created the package manifest, the private GitHub repository and the noreply commit identity.
- Added the gate system: commit and push tiers with a tree-keyed push receipt, git hooks, CI matrix, and the file-size, inline-test, suppression, comment, module-doc, identity, privacy and documentation-sync checks.
- Added the git-bypass guard for agent sessions.
- Created the Rust workspace with the `seamwright` server binary and the Rust gate steps.
- Extended the agent guard to deny force pushes, hard resets, amends, rebases and history-destroying plumbing.
- Added the documentation-sync gate (tracking-document categories, append-only work log, logged deferrals, path references) and the debug-code gate.

## 2026-11-12 — Research, roadmap and workspace setup

- Added studies of the open reference programs under `docs/research/`: drafting (Valentina, Seamly2D), draping and UV unwrapping (Blender), Rust CAD structure (cadcraft, OpenCADStudio), and the interface of each.
- Added a specification of the commercial project file format from sample-file analysis.
- Added a capability inventory of 501 entries from the commercial program's 828 public manual pages, with a scope tag on each entry.
- Added a ranked list of cloth simulation reference candidates.
- Wrote the architecture document and a roadmap of 16 milestones mapped to the inventory.
- Rewrote the project instruction file from the development kit template, with a table of every gate.
- Added the core codebase skill, a hook that names the owning skill for a touched path, and coder, spec-reviewer and code-reviewer agents with escalation twins.
- Removed the mobile requirement from the project rules.

## 2026-11-13 — Gate tooling gaps and licence setup

- Added the shared comment pattern file and its loader, and a write-time comment guard that reads the same file.
- Widened the comment scan to every string literal, declared identifier and file name.
- Added a tracked exemption list for the comment scan and removed the in-source line marker.
- Added the test-seam gate for public items named like test helpers.
- Added a test that fails on a permanent-delete call in any tracked script.
- Added the documentation truthfulness rules and named them in the project instruction file.
- Added the checker harness: every checker has a self-test, prints a ruleset ID beside its result and exits with a fault when it scans nothing.
- Added the licence header gate with the provenance list, the SPDX line on every authored source file, the GPL-3.0 text, the licence metadata in the manifests and the README.
- Added the shared folder helper for temporary files.
- Logged the gate audit against the development kit specification to the deferral backlog.
- Read the required status checks on the remote: the result is UNKNOWN, because the hosting plan does not expose branch rules for a private repository.
