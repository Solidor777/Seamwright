---
name: seamwright-codebase-prof
description: Use before reading, planning, implementing or reviewing code under src/seamwright-prof/ or tools/profile-viewer/, before wrapping code in a scope timer or adding a timer group in any crate, and before answering any question about how long part of the program takes. Holds how to take and read a profile, the recorder's seams, the invariants every change must keep, the gotchas that are not obvious from the code, and where the tests are.
---

# Seamwright codebase: scope timers and profiles

`seamwright-prof` records how long named scopes take. A build with the Cargo feature `profile` writes a text profile; `tools/profile-viewer/` shows it. Load `seamwright-codebase-core` first.

## Answering a timing question

A timing question is answered with a profile, not with a loop written for the occasion.

1. Build: `node scripts/limited-cargo.mjs cargo build --release -p seamwright --features profile`.
2. Run the program and do the thing. The executable starts the session (`start_from_env` in `main`). Environment: `SEAMWRIGHT_PROFILE` lists the groups to record, comma-separated (unset, empty or `all` records every group); `SEAMWRIGHT_PROFILE_OUT` names the file (unset: `debug/dumps/profile.txt` under the current directory). The file is written when the window closes, and by the panic hook.
3. Read the file's summary and slowest-frames sections (they are the first lines; the `# sections:` line gives each section's line number), or open `tools/profile-viewer/index.html` in a browser and open the file there.
4. To time code that has no scope yet, wrap it (below), rebuild and run again.

The window draws at most `frame_rate_cap` frames a second (a preference, 60 by default), so at the default a frame has 16.7 ms. A frame whose work passes that on an otherwise idle machine is a red flag: find the scope that grew. A window without focus, with no control call in progress, draws at most 10 frames a second, and a profile taken then shows that spacing. Check the 16.7 ms at a cap the display reaches: with a cap above the display's rate the wait for the next screen image (`get_current_texture`) is inside the frame and counts as work.

To drive the program without a person, use the control layer (MCP server; mcp skill). Give the run its own settings folders (on Windows the `APPDATA` and `LOCALAPPDATA` variables, with a `preferences.json` that has remote control on): the program opens the project of the last run again, so a second run in the same folders starts with the first run's objects. Quit is refused while a run is on or a project is unsaved: stop the run, save, then run `shell.quit`.

In a test, start a session directly: `seamwright_prof::start(SessionConfig { groups, output, span_budget })`, then `Session::finish` returns the profile text (`None` in a build without the feature). `cargo test --features seamwright/profile` turns the recorder on for the whole workspace.

To compare two builds, run them in turn (first, second, first, second; three runs each) and note beside each run the processor time other programs used. Compare sums over the same work, read from the spans section (the first N `solver.step` spans and the scopes inside them), not means over runs of different lengths: a step costs more once the cloth has wrinkled. Equal counts of inner calls show both builds took the same path. One run on a busy machine has overstated a one-thread loop threefold, and a loop in tasks moves with the machine's load far more than a one-thread loop does.

## Wrapping code

- `seamwright_prof::scope!(GROUP, "name")` times the rest of the enclosing block. Two `scope!` lines in one block nest (the second is inside the first); a sub-step gets its own `{ … }` block.
- A group is declared once with `group!(pub(crate) NAME, "name")`, in the crate's `prof` module. The groups: `cmd` (command crate), `io` (the native file format, in the document crate), `sim` and `mesh` (simulation crate), `render` and `gpu` (render crate; `RENDER` is public and the interface crate uses it), `ui` (interface crate), `toolkit` (interface crate, with the feature only: the interface toolkit's own timers; see Seams).
- A scope whose name is picked at run time uses a `static Site` made with `seamwright_prof::site!("name")` and `ScopeGuard::enter(&GROUP, &SITE)` (the panel scopes in the interface crate's `prof` module do this). `Group::recorded()` says whether the running session records the group; use it to skip work that only feeds a scope.
- `frame!()` marks the start of a frame. The window marks one in `ShellWindow::start_frame`, at the first pass of each frame it draws and after the wait for the frame rate cap (a window that is not shown marks none); the thread that marks a session's first frame is its frame thread.
- A span measured elsewhere (on the GPU) is added with `record_track_span(track, group, site, depth, start_ns, len_ns)`; times are on the recorder's clock (`now_ns`).
- GPU scopes are opened through `seamwright_render::gpu_timer::GpuTimer` (render skill).
- Code that runs inside a task of a parallel loop opens no scope. A parallel loop is one scope on the thread that asked for it.

## Seams

- **Two bodies, one interface.** `lib.rs` holds the macros, `SessionConfig`, `GpuTiming`, `ENABLED`, `FORMAT_VERSION` and `DEFAULT_SPAN_BUDGET`. Without the feature `off.rs` supplies `Group`, `Site`, `ScopeGuard`, `Session` and the functions as types with no size and functions with empty bodies; with it `on/` supplies the recorder under the same names and signatures. A function added to one is added to the other.
- **Feature forwarding.** `seamwright`'s `profile` turns on `seamwright-prof/profile` and `seamwright-ui/profile`; the interface crate's turns on the recorder's and the render crate's, and its optional dependencies `profiling` and `tracing-subscriber`; the render crate's turns on the recorder's. The command, document and simulation crates depend on the recorder with no feature of their own. The GPU timer and the timed paint paths exist only under the feature.
- **The recorder** (`on/mod.rs`). A session has a generation number; 0 means none runs, and a scope reads that first. A `Group` caches whether the session of a generation records it and a `Site` caches its name id for a generation. Each thread keeps its spans in a buffer of its own; `STATE` holds the rest. One session runs at a time in a process: a second `start` waits.
- **Frames and folding** (`on/fold.rs`, `on/aggregate.rs`). A frame runs from its mark to the next. Its work ends where the frame thread's last top-level span ends; the rest is wait. Spans before the first mark go under the root `none`. Other threads and tracks appear under `[name]` and a span belongs to the frame it starts in.
- **The file** (`on/write.rs`). Text, format number 1: four header lines, then the sections summary, slowest frames, frames (one line a frame, one column a scope path, plus `[not-covered]`), names, threads, spans. Sibling scopes are listed in the order they first ran. `on/write/sample-profile.txt` is the file the writer's test compares with, and the viewer's tests read the same file.
- **The span budget.** `DEFAULT_SPAN_BUDGET` is 2,000,000 spans (24 bytes each). Past it, at a frame mark, the spans of the fastest finished frames are folded into the totals and dropped until half the budget is left; those frames keep their line in the frames table and the header counts them.
- **The viewer** (`tools/profile-viewer/`). `parse.js` and `layout.js` are classic scripts (no `import` or `export`, so the page opens from disk) that add functions to the global `SeamwrightProfile`; `viewer.js` draws. It fetches nothing and uses no library. `SeamwrightProfile.open(text, name)` shows a profile from a script.
- **Toolkit timers** (`toolkit_timers.rs` in the interface crate, feature only). The interface toolkit marks its steps through the `profiling` crate; the interface crate's `profile` feature turns on that crate's `profile-with-tracing`, which makes each mark a `tracing` span. The layer `toolkit_timers()`, which the executable adds to its subscriber, opens a scope of the group `toolkit` for each span whose target starts with `eframe` or `egui`. A scope's name is the last two parts of the toolkit's label in lower case (`queue.submit`, `painter.paint_and_update_textures`). Recording runs from `begin_frame`, called right after the frame mark, until the outermost entered span ends. Hidden coupling: the layer keeps one stack a thread and relies on spans being entered and left on one thread, last in first out. The executable's `log_filter` uses `is_toolkit_timer` to keep the spans and the toolkit's own frame-mark event out of the log.
- **The name tag.** The macros put `NAME_TAG` in front of every group and scope name (`tagged!`), and `Group::new` and `Site::new` take only a tagged name: a static built from any other name does not compile. The recorder strips the tag, so the file and the `SEAMWRIGHT_PROFILE` list use plain names.
- **The gates.** `pnpm lint:profile-compiled-out` searches the shipping binary for the name tag and for the file's first line; it stops with exit 2 when the macros in `lib.rs` do not build names with the tag it searches for. Clippy and the tests also run with `--features seamwright/profile` (push tier).

## Invariants

- A build without the feature is to hold no timer code, data or names: the timer types have no size and the functions are empty there. Work done only to feed a scope (a lookup, a formatted name) sits behind `Group::recorded()` or the feature. The gate proves it for names: every name carries the tag the gate searches for. It does not look for timer code.
- A scope or group name is a literal: the macros take nothing else, and they join it to the tag at compile time. Declare groups and sites with the macros only. The one exception is `ToolkitTimers::site` (feature only), which makes a `Site` at run time from the toolkit's label with the tag in front and leaks it, one for each place in the toolkit that makes a span; a wrong name there panics instead of failing the build.
- The summary's totals stay whole when spans are dropped: dropping only removes span lines.
- The profile file is not shown in the program. The viewer is a separate page.
- A change to the file's layout raises `FORMAT_VERSION` and the viewer's `FORMAT` together; the viewer refuses another number with a message.

## Gotchas

- Sessions are process-wide, so in a test run other tests' threads show up as extra `[thread]` tracks in a summary. A test reads the frame thread's lines only, and uses group and scope names of its own.
- The header's scope cost is measured at each session start (20,000 scopes in a session that is thrown away): about 75 ns recorded on the development machine; a scope of a switched-off group costs about 2.5 ns and a scope with no session about 1.3 ns.
- Measured in two runs of one scene (Windows reported 59 Hz for the display adapter): at the default cap the frame thread's unnamed time (`[not-covered]`) was 1.0 ms of 1,855 ms over 1,064 frames and `get_current_texture` took 0.03 ms a frame; at a cap of 1000 that scope took 14.3 ms a frame (15,304 ms of the painter's 15,876 ms) and the frame rate stayed near 60 (inferred: held by the display).
- A toolkit span outside a frame opens no scope: what the toolkit does for a window event that draws nothing is not in a profile. A resize reconfigured the surface in 7 and 9 ms in one measured run.
- A frame's toolkit scopes hang under the event that led to the redraw (`userevent.window_event`, `userevent.user_event`, `event.resumed`), so the frames table holds the toolkit's tree three times: 264 columns, and a file of 2.6 MB for 1,064 frames (88 spans a frame), in the measured run.
- The window tests run `ShellApp::frame` without the window's wrapper: they mark no frame and record no toolkit scope. No test runs `ShellWindow`.
- A long scope on another thread (a solver step) is counted whole in the frame it starts in, so a frame's `[thread]` column can be larger than the frame.
- The 3D view's scopes: on the frame thread `view3d.scene` (with `view3d.cloth_build` and its parts), `view3d.submit` and `view3d.prepare` (with `upload.overlay`); on the track `[seamwright-render]`, `render.scene` with `render.solids` and `render.cloth` (`cloth.indices`, `cloth.vertices`, `cloth.write`). A `render.scene` span can start in a later frame than the one that handed its scene over.
- The viewer's table of one frame reads totals from the frames table and counts calls, smallest and largest call from the frame's spans (`frameCalls` in `layout.js`). A frame whose spans were dropped at the span budget shows totals only. A frame's start is written to the nanosecond (six decimals) for this: a top-level span belongs to the frame it starts in.
- Two sibling scopes with the same name in different groups share one column of the frames table; give siblings different names.
- `cargo build --release -p seamwright --features profile` writes the same file the size gate and the compiled-out gate read. Run them through `pnpm gate:push`, which builds the shipping binary first, or build without the feature before running one alone.
- The recorder's scope depth and oldest-open-scope mark of a thread outlive a session: a scope held open across the end of one session makes that thread's scopes in the next session orphans (dropped) until it closes. The program runs one session, so only tests can meet this.
- Past the span budget, a thread that keeps a top-level scope open stops frames from being dropped, and every frame mark then gathers and sorts all spans again. No scope of the program stays open that long today; do not wrap a thread's whole loop in one scope.
- The GPU track covers our own draw calls inside the interface library's pass, not the library's drawing. A frame's GPU times are resolved by the next timed frame and read by a later one: the frames painted last before the window goes idle get their spans when it redraws, the last frames before it closes get none, and neither does the frame before a frame the window skips.
- A scope that starts in the clock tick its top-level scope ends in (both shorter than a tick, 100 ns on Windows) is left out of the file: by its times it cannot be told from the first scope under the next, still open, top-level scope.

## Tests

- `src/seamwright-prof/src/on/tests.rs` (recorder), `on/aggregate/tests.rs`, `on/write/tests.rs` (the writer, against the sample file), `off/tests.rs` (the empty build).
- `src/seamwright-sim/src/solver/tests/profile.rs` checks the scope tree of a solver step and runs in both builds (without the feature it checks that nothing is recorded). `src/seamwright-ui/src/app/tests/profile.rs` checks the scope tree of a window frame and `src/seamwright-ui/src/toolkit_timers/tests.rs` the toolkit timers; both are compiled only with the feature.
- `src/seamwright-render/src/gpu_timer/tests.rs` is compiled only with the feature. On a machine whose adapter lacks the timestamp features its timer tests pass without checking anything, so a green run there says nothing about the timer.
- The recorder's file tests write under `temp/prof-tests/` at the workspace root; recycle that folder with `trash` when a body of work ends.
- `tools/profile-viewer/parse.test.mjs` and `layout.test.mjs` run with `pnpm run test:scripts`.
- `scripts/check-profile-compiled-out.test.mjs` covers the gate.
