# Scope profiler: design

## Intent

The owner wants to see where the program spends its time. In the owner's words: "We should have a dev or profiling build that allows us to declare named scoped cycle macros that last for as long as the scope lasts and that supports nested scope cycles so that we can see how long each part of the program takes." The model is a game engine's stat timers and its timing viewer.

The reason: timing has been measured with one-off loops written by hand for each question (the solver timing test wraps a whole step in one clock reading). The owner called this inefficient. Such a loop gives one number for a whole step, is noisy, and cannot say which part is slow.

The owner's picture of the result: "I would imagine the program has a certain number of frames per second. That's 1 frame. Within that frame we have a certain amount of time spent rendering, solving physics, updating the interface, etc. Then within those we have smaller buckets for things like drawing textures, calculating pin force, and showing highlighted buttons, etc. Thats what I want to be able to break down, so that whenever the program slows down, we can see exactly where. This should include gpu and processor time."

## Goals

- Any block of code can be wrapped in a named timer that runs for as long as the block runs. Timers nest.
- The wrapping code is always in the source. A shipping build compiles it to nothing (owner: "the ability to wrap blocks of code should always be there. But in shipping builds, it should be compiled out").
- Every timer belongs to a declared group. Groups are switched on or off for a run (owner: "so that when debugging, these can be enabled or disabled as appropriate").
- The unit of the report is the frame: one redraw of the window. Each frame breaks down into big buckets (interface, rendering, physics) and then smaller ones.
- Every timed scope is kept as a span, per frame, not only as a summary (owner: "I want to be able to view it in spans. And I want us to be able to check how long each scope took at each frame, rather than just a generalized summary").
- Processor time and GPU time are both measured.
- A run saves text data that is cheap for an agent to read (owner: "context efficient textual data").
- A small page outside the program reads that file and shows it as a timeline with a table, in the manner of the owner's reference screenshot (`reference-samples/profiling/timing-insights-timeline.png`, not committed).

## Non-goals

- Anything shown inside Seamwright (owner: "This shouldn't be in the program"). No panel, no overlay, no menu entry.
- Changing which groups record while the program runs. Groups are chosen when the run starts.
- A separate render thread, a task system, or any other threading change. The owner agreed this is its own design, after this one. The same holds for the question of an entity-component system.
- Memory counters, or any counter that is not a time.
- Timer names built at run time. A timer's name is fixed text in the source.
- Rewriting the existing timing tests. They stay as they are.

## Anti-goals

- A timer that costs anything in a shipping build.
- A report so large that an agent must read thousands of lines to find a slow frame.
- Timers so costly that a profiling build misleads about where the time goes.
- Source code or comments that name proprietary software.

## Constraints

- Engine crates stay free of interface dependencies. The recorder crate depends on the standard library only.
- Cross-platform: clocks, paths and environment variables through `std`. GPU timing is used where the graphics card offers it and reported as absent where it does not.
- Debug code never reaches a release build by a run-time flag; the gate is at build time.
- Every item needs a doc comment and every documented function an example; tests live in sibling files; the suppression rules apply (no dead-code allowances, so the off-state must not leave unused items).

## What exists today (read from the code)

- `tracing` is used for log lines only; no code uses its spans. The log is unchanged by this work.
- Two threads do work: the main thread (interface and all drawing) and one cloth worker thread that steps the solver at its own pace.
- The window redraws on demand. During a simulation the 3D view asks for a redraw every 4 ms.
- Our drawing code runs in the interface library's paint callbacks: `prepare` (given a command encoder) and `paint` (given a render pass), one pair for the 2D canvas and one for the 3D view. The interface library owns the pass, the submit and the present.
- The device is created by the interface library with default options. Its set-up type has a `device_descriptor` function through which features can be requested.
- GPU timing in wgpu uses timestamp queries. Writing a timestamp inside a render pass needs `TIMESTAMP_QUERY` and `TIMESTAMP_QUERY_INSIDE_PASSES`; on an encoder it needs `TIMESTAMP_QUERY_INSIDE_ENCODERS`. The wgpu feature documentation lists Vulkan, DX12, Metal (not Apple GPUs) and OpenGL with a timer extension as supported.
- The crate dependency gate (`scripts/check-crate-deps.mjs`) lists which workspace crate may depend on which.

## Approaches considered

- **Our own small recorder crate (chosen; the owner left the choice to the designer).** One crate with the macros, a per-thread span buffer and the file writer. Groups, frames and compiling out are part of it. No outside dependency. Cost: a few hundred lines of our own to write and test.
- **Spans of the `tracing` library.** Already a dependency, and spans nest. Rejected: it can be compiled out only by level, which would also remove log lines, so our own macro would still be needed around it; groups and frames would be a second layer; and the log (rare events for bug reports) and the timers (hot loops in a developer build) need different switches.
- **The `puffin` crate.** Has scope macros. Rejected: a new dependency, switched off at run time by a flag instead of compiled out, and its data is made for its own viewer, so a converter to our text format would still be written.

## Design

### The crate and the build switch

- A new crate, `seamwright-prof`, in `src/seamwright-prof/`. Every workspace crate may depend on it; it depends on no workspace crate. In the dependency gate's table and the architecture document's crate table it is a new row, and every other row gains it as an allowed dependency.
- A Cargo feature `profile` on that crate, off by default. The executable crate's `profile` feature turns it on. The render and interface crates carry a forwarding `profile` feature as well, because they hold profiling-only code that is more than a macro call (the GPU timestamp queries and the device feature request), and that code is compiled only with the feature. Cargo builds one copy of the recorder crate for the whole program, so one flag gives a profiling build of everything: `cargo run --release -p seamwright --features profile`. The remaining crates declare no feature; their tests turn the recorder on by naming its feature on the command line (`--features seamwright-prof/profile`).
- The switch lives inside the recorder crate: the macros always expand to calls into it, and with the feature off those calls are empty, inlined, and take no space. This is a build-time gate, and it keeps the other crates' manifests free of feature plumbing.
- The feature works with any build profile. No new Cargo profile is added. Numbers worth trusting come from an optimised build.
- With the feature off, the macros still type-check their arguments, and the optimiser leaves nothing behind. A test shows the off-state guard has zero size, and a check on the release binary shows it holds none of the group or scope names. If that check fails, the switch moves into the macros of each crate (a forwarding feature per crate). As built, the check searches for the names that contain a dot: a name without one, such as `draw`, is an ordinary word the binary holds for other reasons, so the check is evidence that the names are gone and not a proof for every name.
- A new gate builds and tests the workspace with the feature on, so the profiling build cannot rot.

### What a developer writes

```rust
seamwright_prof::group!(SIM, "sim");

fn step(&mut self) {
    seamwright_prof::scope!(SIM, "solver.step");
    {
        seamwright_prof::scope!(SIM, "assemble");
        // ...
    }
}
```

- `group!(IDENT, "name")` declares a group once. Any crate may declare groups.
- `scope!(GROUP, "name")` times from that line to the end of the enclosing block.
- `frame!()` marks the start of a frame. It is called once, at the top of the window's update. It belongs to no group and is always recorded, so frames exist whichever groups are on.
- Names are fixed text. Dots in a name are only a naming habit; nesting comes from the code.

### Groups

- A run records the groups named in the environment variable `SEAMWRIGHT_PROFILE`, a comma-separated list. Unset or `all` records every group. A name that matches no group is listed in the file header.
- A scope in a group that is off records nothing; its cost is one flag read. A recorded scope inside it attaches to the nearest recorded scope above it.
- The first groups: `ui`, `render`, `gpu`, `sim`, `mesh`, `io`. More are added as code is wrapped.

### Frames

- A frame is one window redraw. The window redraws on demand, so the time between two redraws can be long while nothing moves. A frame therefore has two parts: its work, from `frame!()` to the end of the last main-thread span of that redraw (the end of our last paint callback, or of the update when nothing of ours is painted), and its wait, from there to the next `frame!()`.
- A frame's time is its work. The wait is stored beside it and never counts toward frame time, the slowest frames, the means or "not covered". The interface library's own submit and present fall in the wait; this is the stated limit on what can be wrapped.
- Spans on the main thread fall in a frame by position. A span on another thread belongs to the frame in whose work or wait it starts. So a solver step on the worker thread counts in the frame that was drawn last when it began.
- The worker runs at its own pace, so a slow solver step does not make a frame long. To make it findable, each scope's summary line names the frame that held its longest call, and the frames table has a column per top-level scope on every thread.
- Spans before the first frame (start-up, loading) are kept under frame "none".
- A run with no window (a test) has no frames unless the test marks them; a solver test may call `frame!()` once per step so that each step is a frame.

### Recording

- Each thread keeps its own buffer of spans: name id, depth, start and length in nanoseconds from the run's start, read from `std::time::Instant`. Threads are named from the operating system thread name.
- A run begins when the program (or a test) starts a recording session naming the output file, and the file is written when the session ends. There is one session per process at a time; a second start waits for the first to end, and it records every thread of the process. Tests that check recorded content use scope names of their own. The file is written on a normal exit (closing the window returns from the event loop) and from the panic hook. A process killed from outside leaves no file. The executable starts one at launch when the feature is on. The output path comes from `SEAMWRIGHT_PROFILE_OUT`; unset, it is `debug/dumps/profile.txt` under the current directory.
- Memory is bounded by a span budget. When it is reached, the spans of the fastest finished frames are dropped first; their line in the frames table stays. Slow frames therefore always keep their spans. The header says how many frames lost their spans.
- At the start of a run the recorder times a batch of empty scopes and writes the cost per scope in the header, so a reader knows the noise floor.

### GPU time

- The render crate owns the timestamp queries, since it owns the wgpu code. It reports finished GPU spans to the recorder as plain numbers. The recorder crate does not depend on wgpu.
- A profiling build asks for the timestamp features when the graphics card has them. The interface crate creates the device, so it passes a `device_descriptor` that adds the features a render-crate function names for that adapter. The render crate creates the query set, resolves it in `prepare`, and reads the results back in a later frame's `prepare`. A shipping build asks for nothing new.
- If the first measurement shows that timestamps inside the interface library's pass do not work on this machine, GPU timing comes back to the owner; it is not dropped silently. (Timestamps on encoders alone would time nothing, since none of our work runs on an encoder.)
- GPU scopes are written around our own draws inside `paint`. Our `prepare` code only uploads buffers through the queue, which is processor work and gets processor scopes; nothing of ours runs on an encoder today.
- Results come back a few frames late; each carries the number of the frame that issued it and is filed there.
- GPU spans sit on their own track. Their lengths are exact. Their position inside the frame is approximate, because the GPU clock is not the processor clock.
- When the card lacks the features, the header says so and the GPU track is empty.
- Known limit: the interface library's own drawing (its widgets, the submit and the present) cannot be wrapped. On the processor side it shows as frame time not covered by any scope. On the GPU side it is not measured.

### The file

One text file, sections in this order. The header gives the first line of each section, so a reader can jump to one.

```
# seamwright profile 1
# build release, groups sim,render,gpu,ui, scope cost 31 ns, gpu timing yes
# frames 5400, frames without spans 0, unknown groups none
# sections: summary 6, slowest 40, frames 170, names 5580, spans 5620

# summary (ms)              group  calls   total    self    mean     min     max  worst frame
frame                       -       5400  61020   1210   11.30    6.90   21.40  212
  ui.update                 ui      5400  14900   3100    2.76    1.90    6.20
  render                    render  5400  10800    900    2.00    1.20    4.10
  solver.step  [thread sim] sim     5120  42496   2100    8.30    7.10   14.10
    assemble                sim    15480  18700    ...

# slowest frames (10)
frame 212: 21.4 ms
  ui.update            3.1
  render               2.0
  gpu                  4.8
    cloth pass         3.9
  solver.step         14.1   [thread sim, 1 call]
    assemble           3.7
      pin force        0.3
    linear.solve       9.5
  not covered          0.4

# frames (ms): frame, start, work, wait, then one column per scope of the summary tree
0    0.0    8.3   0.4   2.7  2.0  4.1  8.3
...

# names: id, group, name
# threads: id, name
# spans: thread, name id, depth, start ns (difference from the previous span on that thread), length ns, sender
```

The numbers above show the shape only.

- **Summary:** the whole run as one tree, with calls, total, self time (total minus children), mean, min, max, and the frame that held the longest call.
- **Slowest frames:** the full tree for the ten slowest frames. This is what an agent reads to answer "where did it slow down".
- A frame's start is written with six decimals, which is the exact nanosecond, so a reader can place each span in its frame as the recorder did. Every other time has three decimals.
- **Frames:** one line per frame with a column for every scope of the summary tree, so one line is one frame's whole breakdown, and slow frames can be found by reading or searching one column. (The owner asked to "check how long each scope took at each frame"; a table of the top levels only would not answer that for a frame outside the ten slowest.)
- The top of the tree follows the owner's buckets: on the main thread every frame has `interface` and `render`; the worker thread's bucket is `physics`; GPU spans sit under a `gpu` track. Tracks other than the main thread show in the tree as a bracketed line (`[sim]`, `[gpu]`) with their scopes below.
- **Spans:** every recorded span. Only the viewer reads this section.
- The span line has a last field, sender, for a span that runs on a worker on behalf of a scope on another thread. It is empty in this work. It is in the format now so that worker tasks can be counted under the bucket that sent them when the threading work arrives, without a format change.
- The first line carries a format number. The viewer refuses a number it does not know.

### The viewer

A page in `tools/profile-viewer/`, opened from disk in a browser. No server, no install, no build step, no network access, no outside library. The file is dropped on the page or picked with a file button.

The repository's checks do not reach a `tools/` folder today: the script test run covers `scripts/` only, and the shared list of scanned folders (`scripts/lib/gate-corpus.mjs`) has no `tools` entry and no `.html` type. This work adds `tools/` to both, so the viewer gets the licence header, comment, file size and debug-code checks and its parser tests run in `pnpm run test:scripts`. An `.html` file takes the HTML-comment form of the licence line.

```
+----------------------------------------------------------+------------------+
| frame strip: one bar per frame, height = frame time      | groups           |
| ▂▂▃▂▂▂█▂▂▃▂▂▂▂▂▂▅▂▂▂        [selected: frame 212]        | [x] sim [x] gpu  |
+----------------------------------------------------------+ [x] ui  [ ] io   |
| main   |[frame 212 ........................ 21.4 ms]     +------------------+
|        | [ui.update 3.1][render 2.0]                     | scope  calls  ms |
| gpu    |      [cloth pass 3.9]                           | solver.step 1 14.1|
| sim    | [solver.step ................ 14.1]             | linear.solve 3 9.5|
|        |  [assemble 3.7][linear.solve 9.5]               | assemble   3  3.7|
+----------------------------------------------------------+ ...              |
| graph: the selected scope's time in every frame          |                  |
+----------------------------------------------------------+------------------+
```

- Frame strip along the top. Clicking a frame selects it and moves the timeline to it.
- One track per thread, plus the GPU track, with nested bars labelled with name and time. Zoom and pan with the mouse. Hover shows name, group, start and length.
- A table of scopes for the selected frame, or for the whole run when no frame is selected: calls, total, self, mean, min, max. Sortable, with a search box.
- Selecting a scope draws its time in every frame as a graph, so a spike stands out.
- Group checkboxes hide and show groups in a file that is already recorded.
- The file parser has unit tests in the existing script test run.

### What gets wrapped in this work

The first set of scopes, so the first report is useful:

- The frame, and under it: the interface update with one scope per panel (dock, 2D canvas, 3D view, property panel, object list, top bars), command execution, and the pending edit that writes a run's result.
- Rendering: `prepare` and `paint` of the canvas and the 3D view, and the buffer builds inside them, on the processor and on the GPU.
- Physics: the solver step, and inside it assembly split by energy (membrane, bending, pins, contact, grab), the linear solve, the line search, contact detection, and the snapshot hand-over. Also the worker's wait.
- Meshing a piece, and loading and saving a file.

The rule for more: a frame's time not covered by any scope is shown as "not covered", so a missing scope is visible and can be added.

Known limit: drawing inside the interface library's own widgets (a button's hover highlight, for example) is not ours to wrap. It appears inside the panel scope that holds the widget, or as "not covered".

### Documents and skills

- `docs/design/ARCHITECTURE.md`: the crate table gains `seamwright-prof`, and a short section states the rule that timing questions are answered with the profiler.
- A codebase skill for the new crate, added to the skill map. The other skills gain a line on wrapping new code.
- `docs/PLAN.md` gains the threading design as unbuilt work.

## Owner decisions

- Timers are always in the source and compiled out of shipping builds.
- Timers belong to groups that can be switched on and off.
- Not shown in the program; text data read by a small separate page.
- Spans are kept, per frame.
- One frame is one redraw; rendering, physics and interface are buckets inside it.
- Processor and GPU time are both in this work.
- The choice of recorder was left to the designer.
- Agreed ("Agreed."): threading is a separate design after this one; and the new crate `seamwright-prof`, the feature `profile` and the folder `tools/profile-viewer/`.

## Designer's calls (for the owner to check)

- One frame kind, the window redraw. A frame's time is its work; the wait until the next redraw is stored apart. A span on another thread belongs to the frame in whose work or wait it starts.
- Frame marks belong to no group and are always recorded.
- The build switch is one feature inside the recorder crate, with a check that a shipping binary holds no timer names.
- One recording session per process; the file is written on a normal exit and on a panic, not on a kill.
- The `tools/` folder is added to the repository's checks and to the script test run.
- If GPU timestamps cannot be made to work on this machine, the question comes back to the owner.
- Groups are chosen by an environment variable at the start of a run; unset records all.
- The file has a summary, the ten slowest frames in full, a frames table with a column per scope, and the spans.
- A span budget drops the spans of the fastest frames first.
- The header states the measured cost of one scope.
- GPU positions inside a frame are approximate; lengths are exact.
- The default output path is `debug/dumps/profile.txt`.
- Times are stored in nanoseconds and shown in milliseconds.
- No program control and no agent tool is added, since nothing is shown or switched inside the program.
- The existing timing tests are left alone.

## Left to the builder

- The internal layout of the recorder (how names get ids, how thread buffers are gathered at the end).
- The exact off-state expansion of the macros, within the rule that nothing is left in a shipping build and no lint is suppressed.
- The default span budget, chosen from a measured run.
- The exact scopes inside each listed area.
- How the viewer's script is split into files, within the rule that it opens from disk with no server and its parser is tested.
- The licence header form for the viewer's files, per the licence header gate.

## Measured first, before the plan builds on them

- Whether this machine's graphics card reports the three timestamp features, and whether a timestamp written inside the interface library's pass resolves correctly.
- The cost of one recorded scope and of one switched-off scope in a release build.
- The span count and file size of a one-minute simulation run with every group on.

### What was measured

Machine: the development machine, a discrete graphics card on Vulkan, release builds.

- **Timestamp features.** The card reports all three, with one nanosecond a tick. Two timestamps around one canvas draw inside the interface library's pass were 3,296, 1,504 and 1,472 ns apart in three frames.
- **Cost of a scope.** A probe that opens and closes a scope in a loop, less the bare loop:
  - recorded: 75 ns (the profile header's own figure for the same build: 77 and 78 ns);
  - its group switched off while a session runs: 2.5 ns;
  - no session running: 1.3 ns;
  - a build without the feature: no difference from the bare loop (0.19 ns each).
- **The real run.** The program was driven through the control layer: a 500 mm square piece (20 mm particles) laid flat 400 mm above a 200 mm cube, Simulate pressed, 60 seconds waited, then closed. Every group on.
  - 190 s from start to close, 25,938 frames, 826,554 spans (701,609 on the interface thread, 15,624 on the solver thread, 109,321 on the GPU track), a 21.9 MB file. The viewer's parser reads it in 0.4 s.
  - Spans a second in the seconds that had any: 13,000 at the busiest, 11,200 at the median. Two minutes at the busiest rate is 1,560,000 spans, so the default span budget is 2,000,000 (48 MB at 24 bytes a span).
  - The cloth settled after 645 solver steps (2.69 s of simulated time, 9.7 s of solver time, 15.0 ms a step). Inside a step: assembling the membrane term 50 %, the linear solve 35 %, bending 8 %, the line search's energy 3 %.
  - GPU spans are present. Our own drawing in the 3D view takes about 1 µs of GPU time a frame in this scene.
  - 70 % of the frame thread's work time (40.6 s of 57.7 s) is not covered by a scope. 35.5 s of it lies between our prepare callback and our paint callback and 5.1 s between the end of the interface scope and the prepare callback. Both gaps are inside the interface library's painter (it tessellates, uploads, asks for the next screen image, and opens the pass there), so no scope of ours can wrap them.
  - While a run was on, the window drew a frame every 2.8 ms at the median.
- **One group only.** A second run with only the `io` group on wrote a file with the load and the save and no other scope.
