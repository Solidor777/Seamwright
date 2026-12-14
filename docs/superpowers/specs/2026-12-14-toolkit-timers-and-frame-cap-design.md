# Toolkit timers and the frame rate cap: design

## Intent

The first profiles left most of a frame unnamed: in the measured drape run 71 % of the frame thread's work time lay between our interface scope and our paint scopes, inside the interface toolkit. The owner's ruling: "We should add scope timers to determine this. If its in the library then it should be reflected in whatever invokes the library. We also want a frame cap of 60 fps (configurable). If frames ever get below 60fps on an otherwise idle machine, that's a red flag to investigate."

## Goals

- A profile names the time the toolkit spends in a frame, step by step, nested with the program's own scopes.
- The window draws at most a set number of frames a second. The number is a preference, 60 by default.
- A shipping build holds none of the timer code.

## Non-goals

- Timing the graphics library below the toolkit, or the toolkit's own drawing on the GPU.
- Recording what the toolkit does for a window event that draws no frame.
- A count of slow frames in the profile header or a budget line in the viewer. They wait for the owner's answer.

## What was measured first

- Read from the toolkit's source: it marks its steps with the macros of the `profiling` crate, which do nothing until one of that crate's features is on. It has a frame rate limit for web pages only.
- A trial build with the crate's `profile-with-tracing` feature and a `tracing` layer of ours recorded the toolkit's steps. In its one run (828 frames, no cap) the toolkit's painter took 12,136 ms, of which 11,760 ms was `get_current_texture`, the wait for the next screen image. That trial also counted the time between frames as work, which the design below does not.

## Approaches

**Toolkit time.**

1. Turn the toolkit's own marks into scopes (chosen). The interface crate's `profile` feature turns on `profiling` with `profile-with-tracing`; a `tracing` layer in the interface crate opens a recorder scope for each toolkit span. Every step the toolkit marks gets a name, and a new toolkit version brings its new marks along. Cost: one optional dependency edge (`profiling`, already in the lock file through the toolkit) and `tracing-subscriber` in the interface crate, both only with the feature.
2. Scopes of our own around the gaps between our callbacks. No dependency, but three coarse blocks with made-up names, and no way to tell the wait for the screen from the toolkit's work.
3. A patched copy of the toolkit with our macros inside. Names everything, and has to be carried forward at each toolkit version.

**Frame cap.**

1. Wait at the start of a frame until the frame is due (chosen). It caps every redraw, whatever asked for it.
2. Ask for the next redraw only after a delay. It does not cap redraws the toolkit asks for itself (input, animations).
3. Rely on the screen's refresh. The cap would be the display's rate, not a setting, and the wait would sit inside the frame's work (see Measured after).

## Design

### Toolkit timers

- Module `toolkit_timers` of the interface crate, compiled only with the feature `profile`. It exports `toolkit_timers()`, the layer, and `is_toolkit_timer(metadata)`, which the executable's log filter uses to leave the toolkit's spans and its frame-mark event out of the log.
- The layer takes spans whose target starts with `eframe` or `egui`. Each place that makes a span gets one scope site in the group `toolkit`. The scope name is the last two parts of the toolkit's label, in lower case: `Queue::submit` becomes `queue.submit`.
- The window marks a frame from inside toolkit spans that are already entered. `begin_frame` opens their scopes at the mark, and recording stops when the outermost of them ends. A toolkit span outside a frame opens no scope, so the time between two frames stays wait.
- The window marks a frame at the first pass of each frame it draws (`ShellWindow::start_frame`, called from `ui`), once a frame. The toolkit runs `ui` once for each pass, and a frame can have two passes. A window that is not shown runs no pass and marks no frame.

### Frame cap

- `Preferences::frame_rate_cap`, frames a second, 10 to 1000, default 60. Stored as `frame_rate_cap` in the preferences file; a file without it reads 60. A number field on the Appearance page of the preferences sets it.
- `FramePacer` (module `frame_pacer`) keeps the time the next frame is due. `ShellWindow::start_frame` sleeps until then, before the frame mark. A frame that starts late by less than one interval leaves the schedule as it is, so the next wait is shorter and the rate over many frames is the cap. After a gap of an interval or more the schedule starts again, and so it does when the due time is more than one interval away (the cap was raised).
- The number field gives its value when typing ends or a drag is let go. A drag cut off by closing the window changes nothing.
- A preferences file whose `frame_rate_cap` is not a whole number from 10 to 1000 is refused, as a file with any other value outside its set is.

## Measured after

Two drape runs of the same scene, one after the other, with the same release build with the feature, on the development machine. Windows reported a refresh rate of 59 Hz for the display adapter (`CurrentRefreshRate`, read once after the runs). Each number is from one run.

| | Cap 60 (the default) | Cap 1000 |
|---|---|---|
| Frames | 1,064 | 1,071 |
| Time between frames, median, over the gaps shorter than 40 ms (14 longer gaps in each run are left out) | 16.54 ms | 16.66 ms |
| The same, mean | 16.67 ms | 16.14 ms |
| Frame work, median | 1.52 ms | 16.45 ms |
| Frame work, mean (at 1000 it includes the run's last frame of 4,068 ms) | 1.74 ms | 19.62 ms |
| `get_current_texture`, mean | 0.03 ms | 14.32 ms |
| Frames whose work passed a sixtieth of a second (16.667 ms) | 3 | 345 |
| Unnamed time on the frame thread | 1.0 ms of 1,855 ms | 0.5 ms of 21,011 ms |

- The window drew about 60 frames a second at a cap of 60 and at a cap of 1000. Inferred: at 1000 the display held the rate, because the frame then spent 14.3 ms waiting for the next screen image. The cap moved the wait: at 60 the frame sleeps before its mark and the screen image is ready at once; at 1000 the frame waits inside `get_current_texture`, which counts as work.
- An earlier profile, from a build before this work, had a median of 2.8 ms between frames in the same scene. These runs do not explain that rate, and no run here shows the cap lowering a frame rate. The pacer's tests cover the schedule on made-up times.
- The file of the run at cap 60: 2.6 MB, 88 spans a frame, 264 columns in the frames table.

## Limits

- The wait blocks the thread that also takes input, so an input event that arrives during the wait is seen one frame later. The render thread of the threading design removes this.
- With a cap above the display's rate the wait for the screen image is inside the frame and counts as work, so the 16.7 ms check fires for many frames (345 of 1,071 in the run at 1000). Subtract `get_current_texture`, or measure at a cap the display reaches.
- What the toolkit does for a window event that draws no frame is not recorded. A resize reconfigured the surface in 7 and 9 ms in the trial run.
- A frame's toolkit scopes hang under the event that led to the redraw, of which there are three kinds, so the frames table holds the toolkit's tree three times.
- The window tests run the shell's frame directly, without the window's wrapper: they are not paced and record no toolkit scopes. Nothing tests `ShellWindow` itself; it runs only inside the toolkit's event loop.
- The cap was run on Windows only.

## Calls made without the owner

- Dependencies: the workspace dependency `profiling` (feature `profile-with-tracing`), optional in the interface crate, which brings `profiling-procmacros` and an edge from `profiling` to `tracing` into the lock file; and `tracing-subscriber` as an optional dependency of the interface crate. Until now only the executable listed `tracing-subscriber`.
- Public items: `seamwright_ui::toolkit_timers` and `seamwright_ui::is_toolkit_timer` (with the feature only), and the field `Preferences::frame_rate_cap`. For the name tag: `seamwright_prof::NAME_TAG` and the macros `site!` and `tagged!`; `Group::new` and `Site::new` now refuse a name without the tag (a compile error in a static, a panic elsewhere).
- The interface crate holds the layer, because the window that marks frames lives there. The executable adds the layer to its subscriber and filters the toolkit's spans out of the log.
- Toolkit spans outside a frame are left out, to keep a frame's work the time of one redraw. Recording them needs a rule for what a frame's work is.
- The wait for the cap is a sleep on the interface thread, before the frame's mark.
- The range of the cap (10 to 1000, no "unlimited"), its place on the Appearance page, and that a file with a cap outside the range is refused.
- One `Site` is made at run time and leaked for each place in the toolkit that makes a span.
- CI runs the Rust gates as three jobs. The release and profiling jobs do not install the nightly toolchain, and the release job does not install the Mesa driver.
