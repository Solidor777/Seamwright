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
- A trial build with the crate's `profile-with-tracing` feature and a `tracing` layer of ours recorded the toolkit's steps. In a run of 828 frames with no cap the toolkit's painter took 12,136 ms, of which 11,760 ms was `get_current_texture`, the wait for the next screen image.

## Approaches

**Toolkit time.**

1. Turn the toolkit's own marks into scopes (chosen). The interface crate's `profile` feature turns on `profiling` with `profile-with-tracing`; a `tracing` layer in the interface crate opens a recorder scope for each toolkit span. Every step the toolkit marks gets a name, and a new toolkit version brings its new marks along. Cost: one optional dependency edge (`profiling`, already in the lock file through the toolkit) and `tracing-subscriber` in the interface crate, both only with the feature.
2. Scopes of our own around the gaps between our callbacks. No dependency, but three coarse blocks with made-up names, and no way to tell the wait for the screen from the toolkit's work.
3. A patched copy of the toolkit with our macros inside. Names everything, and has to be carried forward at each toolkit version.

**Frame cap.**

1. Wait at the start of a frame until the frame is due (chosen). It caps every redraw, whatever asked for it.
2. Ask for the next redraw only after a delay. It does not cap redraws the toolkit asks for itself (input, animations).
3. Rely on the screen's refresh. The cap would be the refresh rate (359 Hz on the development machine), not a setting.

## Design

### Toolkit timers

- Module `toolkit_timers` of the interface crate, compiled only with the feature `profile`. It exports `toolkit_timers()`, the layer, and `is_toolkit_timer(metadata)`, which the executable's log filter uses to leave the toolkit's spans and its frame-mark event out of the log.
- The layer takes spans whose target starts with `eframe` or `egui`. Each place that makes a span gets one scope site in the group `toolkit`. The scope name is the last two parts of the toolkit's label, in lower case: `Queue::submit` becomes `queue.submit`.
- The window marks a frame from inside toolkit spans that are already entered. `begin_frame` opens their scopes at the mark, and recording stops when the outermost of them ends. A toolkit span outside a frame opens no scope, so the time between two frames stays wait.
- The frame mark moves from the window's `ui` to the first pass of the toolkit's frame (`ShellWindow::start_frame`), once a frame. The toolkit runs `logic` and `ui` once for each pass, and a frame can have two passes.

### Frame cap

- `Preferences::frame_rate_cap`, frames a second, 10 to 1000, default 60. Stored as `frame_rate_cap` in the preferences file; a file without it reads 60. A number field on the Appearance page of the preferences sets it.
- `FramePacer` (module `frame_pacer`) keeps the time the next frame is due. `ShellWindow::start_frame` sleeps until then, before the frame mark. A frame that starts late by less than one interval leaves the schedule as it is, so the next wait is shorter and the rate over many frames is the cap. After a gap of an interval or more the schedule starts again.

## Measured after

A drape run of 958 frames with the cap at 60, release build with the feature, development machine:

- Time between frames while the window drew without a pause (943 frames): median 16.54 ms, mean 16.67 ms, 99 % within 17.11 ms.
- Frame work: mean 1.86 ms, median 1.54 ms. Unnamed time on the frame thread: 1.0 ms of 1,782.5 ms.
- The file: 2.5 MB, 94 spans a frame, 265 columns in the frames table.

## Limits

- The wait blocks the thread that also takes input, so an input event that arrives during the wait is seen one frame later. The render thread of the threading design removes this.
- What the toolkit does for a window event that draws no frame is not recorded. A resize reconfigured the surface in 7 and 9 ms in the trial run.
- A frame's toolkit scopes hang under the event that led to the redraw, of which there are three kinds, so the frames table holds the toolkit's tree three times.
- The window tests run the shell's frame directly, without the window's wrapper: they are not paced and record no toolkit scopes.

## Calls made without the owner

- The range of the cap (10 to 1000) and its place on the Appearance page.
- Toolkit spans outside a frame are left out, to keep a frame's work the time of one redraw. Recording them needs a rule for what a frame's work is.
- The interface crate holds the layer, because the window that marks frames lives there.
