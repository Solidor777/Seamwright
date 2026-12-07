# Right-click menu in the 3D view: design

Status: approved by the owner in a walkthrough (answers recorded in the run's user's-words file).

## Intent
The owner wants the right click in the 3D view to do what it does in the 2D view, "copying, locking, etc", without the 2D-only entries. Part 3.3 made a still right click in the 3D view a click that moves no camera; this gives that click a menu.

## What exists (read from the code)
- The 2D canvas menu (`CanvasView::context_menu`) offers Lock or Unlock (with Unlock Piece and Unlock Contour for a held lock) on the right-clicked object, then the shared New, Open and Command Palette from `show_context_menu_with`. It has no Copy, Paste or Delete.
- `seamwright.delete` deletes primitives through the scene mod's delete rule.
- `pattern.copy`, `pattern.paste` and `pattern.mirror_paste` carry pattern objects only.
- Lock is pattern-only: the pattern kinds carry a `locked` parameter; the four primitive kinds do not. `pattern.lock_all` and `pattern.unlock_all` walk every object.

## Goals
1. A right press released within the click distance on a 3D object opens a menu acting on that object (or on the whole selection when the object is selected): Copy, Paste, Delete, Lock or Unlock, Focus, then the shared New, Open and Command Palette.
2. The same release on empty 3D space opens Paste and the shared entries.
3. The 2D canvas menu gains Copy, Paste and Delete, so both menus match; it keeps its 2D-only entries (Mirror Paste stays off both menus unless already offered; Unlock Piece and Unlock Contour stay 2D).
4. The four primitive kinds gain a Locked setting, saved in the project file; a file without it opens with every object unlocked. A locked primitive behaves as a locked piece does in 2D: a click does not select it and the gizmo does not move it. A right-click still finds it so the menu can offer Unlock.
5. Lock, Unlock, Lock All and Unlock All cover primitives.
6. Copy and Paste carry primitives through the existing clipboard path, not a second set of commands. A pasted primitive lands at the same place as its original, as pasted pieces do in 2D.
7. Every entry is a registered command run through the shell's invoke path, as every built-in feature is.

## Non-goals
- Mirror Paste for 3D objects; cut; duplicate; new entries beyond those listed.
- A menu over named views (they are not drawn in the 3D view).

## Constraints
- Lock and paste for primitives are document edits: each is one undo step. Copy changes no document.
- A right drag still orbits; nothing about navigation changes.
- Project rules in `.claude/CLAUDE.md` hold (registries, tests in sibling files, gates).

## Approaches
- **Extend the existing commands to primitives (chosen with the owner):** one Copy, one Paste, one Lock family for every kind. Keeps one keyboard shortcut and one menu entry per action.
- Separate `scene.copy` / `scene.lock` commands: two entries per action and two shortcuts to keep in step. Rejected.

## Left to the builder
- Where the shared clipboard and lock logic live once they serve two domains (keeping the crate dependency direction).
- The undo label and the file format detail of the new Locked setting, within the format's existing rules for an absent member.
