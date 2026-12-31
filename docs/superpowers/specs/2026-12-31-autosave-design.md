# Autosave to numbered files or the project, in the background

**Asked for (the owner's words):** saving in the background, "and it should be an adjustable timer with a 15 minute interval by default. It should also be configurable whether each auto save gets a new numbered name, or whether it overwrites the currently loaded project." Then: "Numbered by default. Have a cap as a variable, default blank which is infinite. Piling up is fine, the user can delete older ones if they like." The separate crash copy stays, and "this should also be user configurable, default to 2 minutes".

## What the user sees

Four settings in Preferences, each with a tooltip:

| Setting | Default | |
|---|---|---|
| Autosave every | 15 min | 1 to 1,440 minutes; a change counts from now |
| Autosave to | Numbered files | or Project file |
| Keep | blank | how many numbered files a project keeps; blank keeps all; can be set only while numbered files are chosen |
| Crash copy every | 2 min | 1 to 1,440 minutes; a change counts from now |

- **Numbered files.** `Skirt.seamwright` gets `Skirt autosave 001.seamwright` beside it, then 002 and so on, one above the highest number there. The open project stays the open project: its name, its file and its mark for unsaved changes do not change.
- **Project file.** The open project's own file is written, as Save does, and its mark for unsaved changes goes away unless it was edited meanwhile.
- **What is saved.** Every open project that has a file and has changed since its last save or autosave. A project that has never been saved has no name and no folder yet, so only the crash copy covers it.
- **An opened autosave** (`Skirt autosave 003`) goes on with the numbers of `Skirt`.
- **The cap.** When it is set, each autosave moves the oldest autosaves of that project over the cap to the recycle bin. Only names this feature writes count, and an open file is never moved.
- **A failure** shows in the status line, once until an autosave works again.
- **Nothing is interrupted.** An autosave does not stop a simulation, end a drag, add an undo step or hold up drawing. A project that is simulating is saved with the drape its document holds.
- **The crash copy** goes on at its own interval, also in the background. It never touches the project's file.

## Approaches

- **One writer thread, fed with snapshots (chosen).** The interface takes a snapshot of the document and hands it over; one thread turns snapshots into files in the order they came. Two writes of one file can then never cross. A save by hand, closing a project and quitting wait for what is still being written.
- **A thread for each write.** Writes of the same file could finish in the wrong order.
- **Write a slice per frame on the interface thread.** Keeps one thread, but the time per slice depends on the disk.
