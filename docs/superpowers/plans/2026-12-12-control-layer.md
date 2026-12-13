# Control Layer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task by task, or parallel-subagent-development when the owner picks parallel. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One way for AI assistants, scripts, mods and the project's tests to control the running program: run commands, read the project, take pictures, and click, drag and press keys as a person does.

**Architecture:** `seamwright-cmd` defines the requests, the answers and the handle that carries them, free of the toolkit. `seamwright-ui` carries them out inside its frame loop, with `egui_inspection` feeding in input and reading the controls. A new crate, `seamwright-mcp`, serves the same requests over MCP. The executable joins the two.

**Tech Stack:** Rust, egui/eframe/egui_kittest 0.37, egui_inspection 0.37, rmcp 3.12, tokio 1, and the crates under "The owner's approvals".

**Spec:** `docs/superpowers/specs/2026-12-13-control-layer-design.md` (approved)

## Global Constraints

The dispatcher copies this section into every brief.

- The user asked for "mcp tools for you to be able to do these steps", "for everyone", "so that people can make mods and scripts", that "simulate mouse click and drag events". Add nothing that this or the task does not name; report an idea instead of building it.
- Run Cargo only as `node scripts/limited-cargo.mjs cargo <args>`; it limits the processor use. "Test X" below means `node scripts/limited-cargo.mjs cargo test X` with every test passing.
- No lint suppression, no allowlist entry, no `--no-verify`. A gate you cannot pass is a stop: report it.
- Engine crates (all but `seamwright-ui` and `seamwright`) never depend on the toolkit. Commands stay the only way to change a project.
- Text a person sees is a `Text` from `define_texts!` with its entry in `src/seamwright-ui/strings/en.json`. Names and descriptions that only programs read stay out of it.
- Lengths are millimetres, angles radians, window positions egui points from the content's top left.
- Never use `egui_inspection`'s `serve` or eframe's inspection feature: both open a connection with no access key.
- Run the new behaviour once, end to end, and put its output in your report before writing its tests. Check that each test fails without the change.
- No local path or personal name enters a tracked file. Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and hold no session link.

## Review Focus

1. A caller that waits (cloth settling, a picture) must not hold up another caller's change. Task 3, `a_waiting_caller_does_not_hold_up_a_change`.
2. Turning remote control off, or renewing the key, while a call runs or a button is held: the call ends, the button comes up, the old key stops working. Task 7, `turning_off_releases_a_held_button` and `a_renewed_key_replaces_the_old_one`.
3. A person acts during a simulated drag (real Escape, closing the project): the drag ends with the button up and the caller gets a reason. Task 3, `real_escape_ends_a_simulated_drag` and `a_project_closed_during_a_drag_leaves_no_button_down`.
4. A named control that shares its name, is scrolled out of view, or lies under a menu or dialog is refused, never clicked through. Task 3, the three `..._is_refused` tests.
5. A picture asked for while the window cannot be drawn fails with the reason, never with an old picture. Task 4, `a_picture_that_cannot_be_drawn_is_refused`.

## File Structure

- `src/seamwright-cmd/src/control/`: `mod.rs` (requests, answers, the handle, the queue), `json.rs` (the twelve functions and their JSON), `server.rs` (the `RemoteServer` trait).
- `src/seamwright-ui/src/control/`: `mod.rs` (the driver: order of calls, when each is answered) and one file per group of functions: `input`, `controls`, `commands`, `read`, `picture`, `wait`, `find`.
- `src/seamwright-mcp/src/`: `lib.rs` (`McpServer`), `serve.rs` (listener, key check, MCP handler).
- `src/seamwright/tests/remote.rs`: the test through the real server.

Calls this plan makes where the design left room:

- Values travel in the project file's own JSON form (`{"mm": 300}`, `{"point_mm": [0, 10]}`, `{"ref": 4}`), because it names its unit and also fits parameters that take any value.
- A tool mode of the 3D view is a command marked as one, so a mod's own modes are listed too.
- The server tries ports 47630 to 47639 in turn and shows the one it got, so a second running copy works.
- "A caller is connected" means a call with the key is running or ended within 30 seconds, because MCP callers often open one connection per call.

---

### Task 1: Readings

Serves "simulate mouse click and drag events" and the proof of concept. Readings only: numbers and pictures, no verdict and no fix.

**Files:**
- Create (ignored by git): `temp/pins-and-floor-run/control-readings.md` in the main checkout, and the probe in a throwaway worktree on a branch `control-probe` that is never merged.

**Interfaces:** Consumes nothing. Produces the readings file, with one heading per reading below.

- [ ] **Step 1:** In the probe, register `egui_inspection::InspectionPlugin` in the real program and drive it from a timer thread. Add rmcp, tokio and the crates under "The owner's approvals", with a listener on 127.0.0.1 that answers one MCP tool.
- [ ] **Step 2:** On Windows, with the window in front, behind another window and minimised, record for each: whether a simulated click on "File" opens the menu; whether a ten-point drag draws a rectangle; whether `Context::request_screenshot` returns a picture, whether it shows the latest state, and after how long; whether `ViewportCommand::RequestPaintWhileHidden` makes a frame run.
- [ ] **Step 3:** Record the time of 100 calls each over MCP for an empty answer, the control list and a picture: median and largest, in milliseconds, with the machine otherwise idle.
- [ ] **Step 4:** Record the release program's size in bytes before and after (limit 62,914,560).
- [ ] **Step 5:** In the window-test harness (`Shell` in `src/seamwright-ui/src/fixtures.rs`), record whether the plugin's click, drag and control list work and what a picture request does with no renderer.
- [ ] **Step 6:** Record whether the server learns that a caller's connection closed while its call was running, and how soon. Then run Step 2 on the macOS and Linux CI runners (Linux under a virtual display). Record "not taken" and why for any state CI cannot reach.

Done when every heading has a number, a picture path or "not taken" with its reason. **Stop, everything:** if a simulated click or drag does not work behind another window on Windows, report it; the design promises it.

### Task 2: Requests, answers and the handle

Serves "they are for everyone, and should support more than just agents", and the owner's pick of one shared layer with MCP on top.

**Files:**
- Modify: `src/seamwright-doc/src/native/values.rs`, `src/seamwright-cmd/src/command.rs`, `src/seamwright-cmd/src/lib.rs`, `src/seamwright-ui/src/view3d/mod.rs` (mark the two tool modes)
- Create: `src/seamwright-cmd/src/control/{mod,json,server,tests}.rs`

**Interfaces:**
- Consumes: `Value`, `ParamValues`, `ObjectId`, `Document`, `CommandId`, `PanelId`, `KeyChord`, `Modifiers`.
- Produces, in `seamwright_doc`: `Value::to_json(&self) -> serde_json::Value` and `Value::from_json(&serde_json::Value) -> Result<Value, ReadError>`, built on the existing `value_to_json` and `value_from_json`. A blob is written as its byte count and cannot be read.
- Produces, in `seamwright_cmd`: `CommandDef::as_tool_mode(self) -> CommandDef` and the field `tool_mode: bool`, used by `view3d.transform_tool` and `view3d.pin_tool`, and:

```rust
// Every type derives Debug, Clone, PartialEq where its fields allow; every field is public.
pub fn control_channel() -> (ControlHandle, ControlQueue);
pub type ControlReply = Result<ControlAnswer, ControlError>;
impl ControlHandle { // Clone + Send + Sync; send never blocks; on_reply runs on the interface thread
    pub fn send(&self, request: ControlRequest, on_reply: impl FnOnce(ControlReply) + Send + 'static);
}
struct PendingCall { request: ControlRequest, on_reply: Box<dyn FnOnce(ControlReply) + Send> }
impl ControlQueue {
    pub fn take(&mut self) -> Vec<PendingCall>;                        // oldest first
    pub fn set_waker(&self, wake: impl Fn() + Send + Sync + 'static);  // called by every send
}
enum ControlRequest {
    ListCommands, RunCommand { command: CommandId, params: ParamValues },
    ListTools, SetTool { tool: String, on: bool, options: ParamValues },
    ReadProject { objects: ObjectFilter }, Select { project: Option<u64>, objects: Option<Vec<ObjectId>> },
    ListControls, Mouse { action: MouseAction, modifiers: Modifiers }, Keys(KeysAction),
    FindPoint(FindPlace), Picture { panel: Option<PanelId> }, Wait { until: WaitUntil, limit_s: f64 },
}
enum ObjectFilter { All, Kind(KindId), Ids(Vec<ObjectId>) }
enum MouseAction {
    Move(Place), Press(Place, MouseButton), Release(Place, MouseButton), Click(Place, MouseButton),
    DoubleClick(Place, MouseButton), Drag { points: Vec<[f64; 2]>, button: MouseButton }, Wheel { at: Place, by: [f64; 2] },
}
enum Place { At([f64; 2]), Control(String) }
enum MouseButton { Primary, Middle, Secondary }
enum KeysAction { Press(KeyChord), Down(KeyChord), Up(KeyChord), Type(String) }
enum FindPlace { Pattern([f64; 2]), World([f64; 3]), Cloth { piece: ObjectId, at: [f64; 2] } }  // at: pattern plane
enum WaitUntil { InputDrawn, ClothSettled, Seconds(f64) }
enum ControlAnswer {
    Done, Commands(Vec<CommandInfo>), Ran(CommandRan), Tools(Vec<ToolInfo>), Project(ProjectState),
    Controls(Vec<ControlInfo>), Found(FoundPlace), Picture(Picture), Waited { reached: bool },
}
struct CommandInfo { id: String, label: String, params: ParamSchema, shortcut: Option<String>, can_run: bool, reason: Option<String> }
struct CommandRan { undo: Option<String>, changes: ObjectChanges, status: String }
struct ObjectChanges { added: Vec<ObjectId>, changed: Vec<ObjectId>, removed: Vec<ObjectId> }
struct ToolInfo { id: String, label: String, options: ParamSchema, on: bool }
struct ProjectState { projects: Vec<ProjectInfo>, objects: Vec<Object>, selection: Vec<ObjectId>, tool: Option<ToolOn>, dialog: Option<String>, simulation: SimulationState, status: String }
struct ProjectInfo { project: u64, name: String, path: Option<PathBuf>, modified: bool, active: bool }
struct ToolOn { id: String, prompt: Option<String> }
struct SimulationState { running: bool, settled: bool, time_s: f64 }
struct ControlInfo { name: String, kind: String, rect: [f64; 4], enabled: bool, checked: Option<bool> }  // left, top, width, height
struct FoundPlace { at: Option<[f64; 2]>, state: FoundState }
enum FoundState { Visible, Hidden, Covered, Outside }
struct Picture { width: u32, height: u32, png: Vec<u8> }
enum ControlError { UnknownFunction(String), BadRequest(String), Refused(String) }  // Refused: the text a person would see
pub fn object_changes(before: &Document, after: &Document) -> ObjectChanges;
// control::json
struct FunctionDef { name: &'static str, description: &'static str, input_schema: serde_json::Value }
pub fn functions() -> Vec<FunctionDef>;
pub fn request_from_json(function: &str, arguments: &serde_json::Value) -> Result<ControlRequest, ControlError>;
impl ControlAnswer { pub fn to_json(&self) -> serde_json::Value; }  // of a picture, only width and height
// control::server
pub trait RemoteServer {
    fn new_key(&self) -> Result<String, RemoteServerError>;
    fn start(&mut self, key: &str, calls: ControlHandle) -> Result<SocketAddr, RemoteServerError>;
    fn stop(&mut self);                        // returns once the port is free
    fn last_call(&self) -> Option<Instant>;    // now, while a call is running
}
enum RemoteServerError { NoFreePort { first: u16, last: u16 }, Failed(String) }
```

The functions are `list_commands`, `run_command`, `list_tools`, `set_tool`, `read_project`, `select`, `list_controls`, `mouse`, `keys`, `find_point`, `picture`, `wait`. In JSON an enum is an object with its case in snake case (`{"click": {"at": [10, 20]}, "button": "primary", "modifiers": ["Shift"]}`; a named control is `{"control": "File"}`), the button defaults to `primary`, modifiers to none, object filter to all, and `limit_s` to 30; `limit_s` must be above 0 and at most 600. Each parameter of a command shows its name, type tag, unit, range, default and choices.

- [ ] **Step 1:** Write the types, then run `request_from_json` and `to_json` once for each function and paste the output into your report.
- [ ] **Step 2:** Write the tests:

```rust
// seamwright-doc: every_value_kind_but_a_blob_round_trips_through_json
assert_eq!(Value::from_json(&value.to_json()).unwrap(), value);
// seamwright-cmd/src/control/tests.rs
// every_function_reads_its_own_example: one JSON example per name in functions()
assert!(request_from_json(name, &example).is_ok());
// an_unknown_function_and_a_wrong_field_are_named
assert_eq!(request_from_json("fly", &json!({})), Err(ControlError::UnknownFunction("fly".into())));
assert!(matches!(request_from_json("wait", &json!({"until": "input_drawn", "limit_s": 0})), Err(ControlError::BadRequest(m)) if m.contains("limit_s")));
// object_changes_names_added_changed_and_removed
assert_eq!(object_changes(&before, &after), ObjectChanges { added: vec![c], changed: vec![b], removed: vec![a] });
// a_send_from_another_thread_wakes_the_queue_and_keeps_order
assert_eq!((woken, taken), (2, vec![ControlRequest::ListTools, ControlRequest::ListCommands]));
```

- [ ] **Step 3:** Test `-p seamwright-doc -p seamwright-cmd`. Commit.

### Task 3: Simulated mouse and keys, and the order of calls

Serves "simulate mouse click and drag events … as if they are in the real program".

**Files:**
- Modify: `Cargo.toml`, `src/seamwright-ui/Cargo.toml` (`egui_inspection` 0.37, feature `plugin` only), `src/seamwright-ui/src/lib.rs`, `src/seamwright-ui/src/app.rs`, `src/seamwright-ui/src/strings.rs`, `src/seamwright-ui/strings/en.json`
- Create: `src/seamwright-ui/src/control/{mod,input,controls}.rs` and `control/tests/{mod,input}.rs`

**Interfaces:**
- Consumes: Task 2's `control_channel`, `ControlRequest`, `ControlReply`; `InspectionPlugin::submit`, whose `ApplyEvents` adds its events to the next frame's input.
- Produces: `ShellApp` makes the channel in `ShellApp::new` before `UiRegistry::build` and keeps the `ControlHandle` in the field `control`; `ShellApp::serve_control(&mut self, ctx: &egui::Context)`, called in `ShellApp::frame` before input is dispatched; `Driver::release_all(&mut self)`; `ControlQueue::take_release_held`, read every frame, makes the driver do the same when `ControlHandle::release_held` was called; `#[cfg(test)] ShellApp::control(&self) -> ControlHandle`; and in `control/tests/mod.rs` `call(shell: &mut Shell, request: ControlRequest) -> ControlReply`, which sends and steps frames until answered.

Behaviour:

- Changing requests (run command, set tool, select, mouse, keys) run one at a time in order of arrival. All others run beside them. A change is answered after one full frame drawn after its last event; a drag sends one point per frame.
- Both plugins are registered at the first call, the gate first: while a simulated button is held the gate drops the real pointer's events, and a real Escape releases the button, is used up, and ends a running drag with `Refused`. `reply` functions run inside plugin hooks, so they only store results; calling `with_plugin` there would lock up.
- A held button or key comes up by itself 30 seconds after the last call ended, counted over all callers and not while a call is running, and the real mouse works again. A repaint is asked for at that time, since an idle window draws no frame.
- A named control is found in the last frame's AccessKit list by exact name. It is refused, with a text, when no control or several have the name, it is switched off, its centre is outside the widget's `interact_rect`, or `ctx.layer_id_at(centre)` is not the widget's layer. The widget is the one in `prev_pass.widgets` whose `id.accesskit_id()` matches. The root node's transform holds the pixel scale; divide bounds by it.
- Each step sends the held modifiers again (`Event::ModifiersChanged`), since losing the window focus clears them.
- The toolkit turns the copy, cut and paste chords into `Event::Copy`, `Event::Cut` and, after `ViewportCommand::RequestPaste`, `Event::Paste`; send them the same way.
- Two separate clicks at one place are kept apart by egui's double-click time, so only `DoubleClick` makes a double click.
- The queue's waker sends `ViewportCommand::RequestPaintWhileHidden` to the root viewport and `ShellWindow` gains `eframe::App::logic`, which repeats it while calls wait, because a hidden window runs only `logic`.
- `Wait` serves `InputDrawn`, reached when every change sent before it is answered, running simulation or not, and `Seconds`. The requests of Tasks 4 and 5 answer `BadRequest("not served")` until those tasks; Task 5 removes that arm.

- [ ] **Step 1:** Build it and, through `call`, open File, choose New and drag out a rectangle with the rectangle tool; paste the control list and the resulting objects into your report.
- [ ] **Step 2:** Write the tests (`click(name)` and `press(chord)` build requests; `shell.send(event)` stands for real input; the other lower-case helpers are small functions of the test files):

```rust
// a_click_on_a_named_control_presses_it
assert_eq!(call(&mut shell, click("File")), Ok(ControlAnswer::Done)); assert!(shell.has_in_menu("New"));
// a_control_under_a_dialog_is_refused, a_name_two_controls_share_is_refused, a_control_scrolled_out_of_view_is_refused
assert!(matches!(reply, Err(ControlError::Refused(_)))); assert_eq!(objects_and_documents(&shell), before);
// a_drag_takes_one_step_per_frame: the canvas cursor recorded each frame
assert_eq!(seen, points);
// the_real_mouse_is_ignored_while_a_simulated_button_is_held: after shell.send(PointerMoved(elsewhere))
assert_eq!(pointer_position(&shell), simulated);
// real_escape_ends_a_simulated_drag, a_project_closed_during_a_drag_leaves_no_button_down
assert!(matches!(reply, Err(ControlError::Refused(_))) && !any_button_down(&shell));   // Escape
assert!(reply.is_some() && !any_button_down(&shell));                                   // project closed
// a_button_left_held_comes_up_after_thirty_seconds_without_a_call, and not while a call is running
assert_eq!((held_at_29_s, held_at_31_s, real_mouse_moves_at_31_s), (true, false, true));
// only_a_double_click_is_a_double_click
assert_eq!((double_clicks_after_two_clicks, double_clicks_after_one_double), (0, 1));
// hotkeys_typed_text_and_the_clipboard_chords_reach_the_shell
assert_eq!(documents_after(press("Mod+N")), 2); assert_eq!(field_after(type_text("12")), "12"); assert_eq!(objects_after_copy_and_paste, 2);
// a_waiting_caller_does_not_hold_up_a_change: Wait { Seconds(1.0) }, then a click
assert_eq!(answer_order, ["click", "wait"]);
// waiting_for_input_ends_after_the_changes_sent_before_it, with a simulation running
assert_eq!(answer_order, ["drag", "wait"]);
```

- [ ] **Step 3:** Test `-p seamwright-ui`. Commit.

### Task 4: Commands, tools, reading, selecting, waiting, pictures

Serves "be able to do these steps" and "set up can be done with mcp tools".

**Files:**
- Modify: `src/seamwright-ui/src/app.rs`, `control/mod.rs`, `dock.rs`, `strings.rs`, `en.json`
- Create: `src/seamwright-ui/src/control/{commands,read,picture,wait}.rs`, `control/tests/{commands,read,wait,picture}.rs`

**Interfaces:**
- Consumes: Task 3's driver and `call`; `ShellApp::run_noting_recent` (runs through `Session::run` with no prompt), `labels::command_error_text`, `unavailable_text`, `Session::{command_statuses, start_tool, cancel_tool, tool_prompt, set_selection, set_active}`, `SimControl::{snapshot, is_running}`, `EncodedPng::from_color_image_scaled`.
- Produces: the requests `ListCommands`, `RunCommand`, `ListTools`, `SetTool`, `ReadProject`, `Select`, `Picture` and `Wait` for `ClothSettled`; `Dock::panel_rect(&self, panel: &PanelId) -> Option<egui::Rect>`, `None` when the panel is not drawn.

Behaviour: run command never goes through `ShellApp::invoke`, which opens prompts. Its `status` is the status bar's text one frame later, since some commands report only there. `undo` is the label of the undo step it added, if any. The accessors now under `#[cfg(test)]` that reading needs (status, open dialog) become ordinary `pub(crate)` ones. `ClothSettled` with no running simulation is refused. A picture comes from `Context::request_screenshot` for a frame requested after the call, cropped for a panel; no answer within 5 seconds is refused with "The window could not be drawn".

- [ ] **Step 1:** Run `scene.add_sphere`, read the project, simulate a cloth until it settles, and take one picture of the real window with the program in front; paste the JSON and look at the picture.
- [ ] **Step 2:** Write the tests:

```rust
// run_command_answers_its_undo_step_and_the_object_ids
assert_eq!((ran.undo.is_some(), ran.changes.added.len()), (true, 1));
// a_missing_value_is_an_error_and_opens_no_prompt
assert!(matches!(reply, Err(ControlError::Refused(_)))); assert!(!shell.app().prompt_open());
// a_command_that_cannot_run_gives_the_reason_a_person_sees
assert_eq!(info.reason, Some(tooltip_text)); assert!(!info.can_run);
// a_command_that_reports_in_the_status_bar_returns_that_text: shell.use_layout "Ghost"
assert_eq!(ran.status, "No layout named Ghost");
// tools_and_view_modes_are_listed_started_and_stopped: a drawing tool, view3d.pin_tool and a test mod's mode
assert_eq!(on_after_start, [id]); assert!(on_after_stop.is_empty());
// the_project_is_read_whole_by_kind_and_by_id, with the selection, dialog and status
assert_eq!(by_kind.objects, [sphere]); assert_eq!(state.dialog.as_deref(), Some("Unsaved Changes"));  // use the dialog's real title
// select_sets_the_selection_and_the_active_project
assert_eq!((selected, active), (vec![sphere], first));
// waiting_ends_when_the_cloth_settles_or_at_the_limit
assert_eq!((settled, cut_short), (Ok(Waited { reached: true }), Ok(Waited { reached: false })));
// a_panel_picture_is_the_panels_part_of_the_window: the crop on a made-up image at scale 2
assert_eq!((crop.width(), crop.height()), (200, 100));
// a_picture_that_cannot_be_drawn_is_refused: the harness has no renderer
assert!(matches!(reply, Err(ControlError::Refused(_))));
```

- [ ] **Step 3:** Test `-p seamwright-ui`. Commit.

### Task 5: Find point

Serves "simulate mouse click and drag events": a caller must know where to click. Starts after the branch `drawing-previews` lands, which changes `canvas/`.

**Files:**
- Modify: `src/seamwright-ui/src/canvas/shared.rs`, `canvas/view.rs`, `view3d/mod.rs`, `view3d/view.rs`, `control/mod.rs`
- Create: `src/seamwright-ui/src/control/find.rs`, `control/tests/find.rs`

**Interfaces:**
- Consumes: `Viewport::to_screen`, `Camera::{from_pose, project, ray}`, `ClothLayer::{new, build, spot, pick_nearest}` with the running `Snapshot`, `View3dShared::rect`.
- Produces: the request `FindPoint`; `CanvasStatus.rect: Option<egui::Rect>`; a frame number beside both views' rectangles.

Behaviour: `Hidden` when the panel was not drawn in the last frame (the recorded frame number is older); `Outside` when the point is behind the camera or beyond the rectangle; `Covered` when another layer lies over the position, or in 3D the nearest thing on the ray is more than 1 mm in front of the point; else `Visible`. `at` is given whenever the point projects. A cloth spot is the drawn vertex nearest the pattern point, the rule pins use. An unknown piece is `Refused`.

- [ ] **Step 1:** Find a place on the canvas, on a sphere and on a draped cloth, click each through `call`, and paste what got selected.
- [ ] **Step 2:** Write the tests:

```rust
// a_pattern_place_found_and_clicked_hits_that_place
assert!((drawn_point - DVec2::new(40.0, 25.0)).length() < 0.5);
// a_place_on_a_sphere_is_visible_in_front_and_covered_behind
assert_eq!((front.state, back.state), (FoundState::Visible, FoundState::Covered));
// a_cloth_spot_follows_the_running_cloth
assert_ne!(before.at, after.at); assert_eq!(clicked_piece, piece);
// a_place_under_an_open_menu_is_covered, off_the_canvas_is_outside, in_a_hidden_panel_is_hidden
assert_eq!([menu.state, off.state, hidden.state], [FoundState::Covered, FoundState::Outside, FoundState::Hidden]);
```

- [ ] **Step 3:** Test `-p seamwright-ui`. Commit.

### Task 6: The MCP server

Serves "we should also have mcp tools".

**Files:**
- Create: `src/seamwright-mcp/{Cargo.toml,src/lib.rs,src/serve.rs,src/tests.rs}`, `.claude/skills/seamwright-codebase-mcp/SKILL.md`
- Modify: `Cargo.toml`, `scripts/check-crate-deps.mjs` and its test, `.claude/skills/seamwright-codebase-core/skill-map.json`

**Interfaces:**
- Consumes: Task 2's `ControlHandle`, `functions`, `request_from_json`, `ControlAnswer::to_json`, `RemoteServer`, `RemoteServerError`.
- Produces: `pub struct McpServer` with `pub fn new() -> McpServer` and `impl RemoteServer for McpServer`.

Behaviour:

- `start` binds 127.0.0.1 on the first free port of 47630 to 47639, then serves on its own thread with a one-thread tokio runtime. The range is a parameter of an inner function, so tests that run together use ranges of their own. The path is `/mcp`. `new_key` is 32 random bytes as hex.
- Every request needs `Authorization: Bearer <key>`. The check comes before rmcp sees the request, compares in constant time, and answers 401 with an empty body.
- rmcp: `default-features = false`, features `server` and `transport-streamable-http-server`; `StreamableHttpServerConfig` with `with_legacy_session_mode(false)`, `with_json_response(true)` and `enforce_origin_validation()` with no allowed origin, so any call that carries an Origin header is refused. Keep its default loopback Host check.
- Each function is one MCP tool made by `Tool::new`. An answer is structured JSON; a picture is also an image block (PNG, base64). A `ControlError` is a tool error with its text. When the program drops the call, the text is "Seamwright is closing or remote control was turned off".
- When the connection of a running call closes before its answer, the server calls `ControlHandle::release_held`, so a crashed caller's held button comes up at once.
- The crate table gains `"seamwright-mcp": ["seamwright-cmd"]`, and `seamwright` may use `seamwright-ui` and `seamwright-mcp`; correct the self-test label that says eight members.
- Create the skill by the procedure in `seamwright-codebase-core`: the crate's seams, the key and origin rules, and where its tests are.

- [ ] **Step 1:** Serve a `ControlQueue` answered by a small loop, connect with a plain HTTP request, list the tools and call one; paste both answers.
- [ ] **Step 2:** Write the tests, with a `std::net::TcpStream` client:

```rust
// a_call_without_the_key_or_with_a_wrong_one_is_refused
assert_eq!((no_key.status, wrong_key.status, calls_seen), (401, 401, 0));
// a_call_from_a_web_page_is_refused_even_with_the_key: Origin: https://example.com
assert_eq!((page.status, calls_seen), (403, 0));
// the_twelve_functions_are_listed_and_a_call_reaches_the_queue
assert_eq!(listed, functions().iter().map(|f| f.name).collect::<Vec<_>>()); assert_eq!(answer["structuredContent"], expected);
// a_refusal_is_a_tool_error_with_its_text
assert_eq!((answer["isError"].as_bool(), text), (Some(true), "The button is covered"));
// a_waiting_call_does_not_hold_up_another_caller
assert!(second_answered_first);
// a_taken_port_moves_to_the_next, and ten taken ports are named
assert_ne!(second.port(), first.port()); assert_eq!(full, Err(RemoteServerError::NoFreePort { first, last }));
// a_connection_closed_during_a_call_releases_what_was_held
assert_eq!(releases_seen, 1);
// stopping_frees_the_port_and_ends_a_running_call
assert!(TcpListener::bind(address).is_ok() && running_call.is_closed());
```

- [ ] **Step 3:** Test `-p seamwright-mcp`; `pnpm lint:crate-deps` and `pnpm run test:scripts` exit 0. Commit.

### Task 7: Preferences, status bar and start-up

Serves "for everyone" and "this should be a user preference to keep it on after a restart".

**Files:**
- Modify: `src/seamwright-ui/src/{app,prefs,prefs_window,status,strings}.rs`, `prefs/json.rs`, `en.json`, `src/seamwright/{Cargo.toml,src/main.rs}`
- Create: `src/seamwright-ui/src/app/tests/remote.rs`, declared in `app/tests/mod.rs`

**Interfaces:**
- Consumes: `RemoteServer` (Task 2), `Driver::release_all` (Task 3), `McpServer::new` (Task 6).
- Produces: `ShellConfig::with_remote_server(self, server: Box<dyn RemoteServer>) -> ShellConfig`, used in `main.rs`; `Preferences.remote: RemotePreferences { on: bool, keep_on: bool, key: Option<String> }`; `Page::RemoteControl`, shown when a server was given.

Behaviour: the page has "Allow remote control", "Keep on after a restart", the address, the port, the key with Copy and Renew, and the text "A program with this key can change open projects and open and save files, as you can." Both choices are off at first. The key is made when remote control is first turned on and stays until Renew, which restarts the server with the new one. At start the server runs only when both are on; otherwise `on` becomes off. Turning off stops the server and calls `release_all`. A server that cannot start leaves `on` off and shows its reason on the page. The status bar shows "Remote control on (127.0.0.1:47630)" and adds "caller connected" from `last_call` for 30 seconds, with a repaint when that ends.

- [ ] **Step 1:** Turn it on in the real program, call it with the key from a terminal, and take a picture of the page and of the status bar.
- [ ] **Step 2:** Write the tests, with clicks in the Preferences window and a recording `RemoteServer`:

```rust
// remote_control_is_off_at_first
assert!(server.starts().is_empty() && !shell.has("Remote control on"));
// turning_it_on_starts_the_server_with_a_key_and_shows_it
assert_eq!(server.starts(), [shown_key]); assert!(shell.has("Remote control on (127.0.0.1:47630)"));
// a_restart_turns_it_off_unless_keep_on_is_chosen: the key is the same both times
assert_eq!((starts_without_keep_on, starts_with_keep_on), (0, 1)); assert_eq!(key_after, key_before);
// a_renewed_key_replaces_the_old_one
assert_eq!(server.log(), ["start k1", "stop", "start k2"]);
// turning_off_releases_a_held_button
assert!(!any_button_down(&shell));
// a_server_that_cannot_start_says_why_and_stays_off
assert!(shell.has("No free port from 47630 to 47639")); assert!(!preferences.remote.on);
// a_caller_shows_in_the_status_bar_for_thirty_seconds
assert_eq!((at_29_s, at_31_s), (true, false));
```

- [ ] **Step 3:** Test `-p seamwright-ui -p seamwright`. Commit.

### Task 8: The proof of concept video

Serves "make a video for me of it when this is done. We can use it for a proof of concept."

**Files:**
- Create (ignored by git, in the main checkout): `temp/pins-and-floor-run/control-video/run.mjs`, its pictures, and `pin-tool.mp4`

**Interfaces:** Consumes the release program from Tasks 2 to 7 and the readings of Task 1. Produces the video. No tracked file changes.

- [ ] **Step 1:** Write `run.mjs` with Node's own `fetch` as the MCP caller. It starts the release program with `APPDATA` and `LOCALAPPDATA` pointing into the run folder, so the owner's own preferences are untouched, and a preferences file there with remote control and keep-on set.
- [ ] **Step 2:** Do these steps only with `mouse`, `keys`, `find_point` and `wait`: draw a piece; add a sphere from the menu; turn the Pin tool on; pin the cloth to the sphere, to empty space, and to another spot of the same cloth; select the cloth pin and show both strengths; select the sphere pin and show the greyed-out one; simulate until the cloth hangs on its pins; delete the pins with clicks and the Delete key; let the cloth fall to the floor. `read_project` checks each step: one piece, one sphere, three pins with targets sphere, none and the piece, then no pins, then, with the run stopped, the stored `sim.cloth` positions show the cloth on the floor (lowest vertex within 5 mm of height 0) and none below it.
- [ ] **Step 3:** Take a `picture` about ten times a second throughout and join them with ffmpeg (H.264, 1280 wide or more, at real speed while simulating). Watch the result before reporting: every step above is visible.

**Stop, everything:** the owner watches the video. Tasks 9 to 12 start after their answer. A step that cannot be done by clicks is reported, not replaced by a command.

### Task 9: The handle for mods

Serves "so that people can make mods".

**Files:**
- Modify: `src/seamwright-ui/src/ui_registry.rs`, `src/seamwright-ui/src/app.rs`
- Test: `src/seamwright-ui/src/ui_registry/tests.rs`

**Interfaces:** Consumes `ControlHandle` and the order in `ShellApp::new` from Task 3. Produces `UiRegistrar::control(&self) -> ControlHandle`, with a doc example that sends `RunCommand` and takes the answer in a function.

- [ ] **Step 1:** Run the doc example as a mod once and paste its answer.
- [ ] **Step 2:** Write the test:

```rust
// a_mod_controls_the_program_through_the_handle_it_got_at_registration: no remote server given
assert_eq!(shell.app().session().documents().count(), 2); assert!(matches!(answer, Some(Ok(ControlAnswer::Ran(_)))));
```

- [ ] **Step 3:** Test `-p seamwright-ui`. Commit.

### Task 10: The window tests use the same input

Serves "those tests should always use simulated clicks / hotkeys as if they are in the real program. Set up can be done with mcp tools." Starts after `drawing-previews` lands.

**Files:**
- Modify: `src/seamwright-ui/src/fixtures.rs`, `src/seamwright-ui/src/app/tests/{layouts,menus,primitives}.rs`

**Interfaces:** Consumes `ShellApp::control` (Task 3). Produces no new name: `Shell`'s methods keep their signatures.

- [ ] **Step 1:** Make `Shell`'s clicks, double clicks, drags, wheel, hotkeys and typing send `ControlRequest::Mouse` and `Keys`, with the position the fixture finds today, and step frames until answered. A `Refused` fails the test with its text. `Shell::send` stays for real events, and `Shell::request_close` stands for the operating system's close button.
- [ ] **Step 2:** Change the steps below, found by reading the folder, to clicks or keys. Use `Shell::click_menu_entry`, `answer_prompt`, `press` or `run_from_palette`.

| Test | The tested step that skips the click |
|---|---|
| `layouts.rs` `a_saved_layout_is_offered_in_the_layouts_menu_and_applies` | saves the layout, then checks the message |
| `layouts.rs` `an_unknown_layout_is_reported` | uses the layout "Ghost"; by palette and prompt, the only route for a name not in the menu |
| `layouts.rs` `saving_a_layout_over_an_unusable_file_reports_it` | saves the layout |
| `layouts.rs` `the_focus_command_outlines_the_next_panel` | runs the focus command |
| `menus.rs` `the_status_bar_names_the_active_document` | adds a note, makes a document, closes both |
| `menus.rs` `the_document_list_follows_a_closed_document` | closes the document |
| `primitives.rs` `a_cone_from_the_menu_typed_and_moved_saves_and_reopens_the_same` | undoes the move |

The other direct calls in that folder are set-up and stay.

- [ ] **Step 3:** Prove the path is shared: with the driver's mouse arm made to answer without sending events, `a_click_on_a_named_control_presses_it` and the seven tests above fail. Put the count in your report and undo the change.
- [ ] **Step 4:** Test `-p seamwright-ui`. Commit.

### Task 11: One test through the real server

Serves "this supports e2e tests as well".

**Files:**
- Create: `src/seamwright/tests/remote.rs`
- Modify: `src/seamwright/Cargo.toml` (development dependencies `egui_kittest`, `serde_json`, `seamwright-cmd` if needed, all already in the workspace)

**Interfaces:** Consumes `ShellApp::new`, `ShellApp::frame`, `ShellConfig::with_remote_server`, `McpServer::new`, `AppDirs::at`. It lives here, over its own small `egui_kittest` harness, because the `Shell` fixture is private to `seamwright-ui` and that crate may not use `seamwright-mcp`.

- [ ] **Step 1:** Write `a_caller_draws_pins_and_simulates_over_mcp`: a preferences file with remote control on and kept on, in a temporary profile; the harness runs frames while a second thread calls over HTTP. The address comes from the status bar. The caller draws a rectangle, adds a sphere, pins the cloth to it and presses Simulate, all with `mouse` and `keys`.

```rust
assert_eq!((pieces, spheres, pins), (1, 1, 1));
assert!(time_s > 0.0 && cloth_after != cloth_before);
assert_eq!(wrong_key_status, 401);
```

- [ ] **Step 2:** Test `-p seamwright`; the new test ends within a minute. Commit.

### Task 12: Rules, architecture, skills and tracking

Serves "lets make sure to build them along with the features".

**Files:**
- Modify: `.claude/CLAUDE.md`, `docs/design/ARCHITECTURE.md`, `docs/HISTORY.md`, `docs/PLAN.md`, `docs/TODO.md`, the skills `seamwright-codebase-core`, `-doc`, `-cmd`, `-ui`, `-scene` and `-mcp` under `.claude/skills/`

**Interfaces:** Consumes the landed code. Every sentence follows `.claude/doc-truthfulness-rules.md` and is checked against the code.

- [ ] **Step 1:** In `.claude/CLAUDE.md` under Code Standards add a section "Control Layer": a feature with a new kind of place to click adds it to Find point before it is finished; an end-to-end test does its tested steps with simulated clicks and hotkeys, and only its set-up may call commands or set values. Give one good and one bad example.
- [ ] **Step 2:** In `ARCHITECTURE.md` add the crate row and the edges of `seamwright-mcp` and `seamwright` (section 4), the control layer (a subsection of section 6, with the safety rules), and the new dependencies (section 13).
- [ ] **Step 3:** Update the skills: crate map; the JSON form of a value; the control types and `as_tool_mode`; the driver's order, gate and hidden-window rules in a new reference file `references/control.md` of the ui skill, whose `SKILL.md` is 136 characters under its 20,000 limit; the rectangles and frame numbers in the scene skill.
- [ ] **Step 4:** Append the `HISTORY.md` section, remove finished items from `PLAN.md` and `TODO.md`, and say in Milestone 16 of `PLAN.md` that its scripting console uses this layer.
- [ ] **Step 5:** Run `pnpm gate:commit`, commit, then `pnpm gate:push`; expect both green, the binary-size gate included.

## Lanes

| Task | Writes | Shared resources | Waits on | Review group | Review timing | Risky |
|---|---|---|---|---|---|---|
| 1 Readings | run folder only | program window; machine for timings | none | none (no code lands) | none | no |
| 2 Types | `seamwright-doc/src/native/values.rs`, `seamwright-cmd/src/{command,lib}.rs`, `seamwright-cmd/src/control/`, `seamwright-ui/src/view3d/mod.rs` | none | 1 | A | on landing | yes: calls cross threads |
| 3 Input | root and ui `Cargo.toml`, ui `{lib,app,strings}.rs`, `en.json`, `control/` | none | 2 | B | on landing | yes: ordering |
| 4 Functions | ui `{app,dock,strings}.rs`, `en.json`, `control/` | program window (step 1) | 3 | B | on landing | yes: ordering |
| 5 Find point | ui `canvas/{shared,view}.rs`, `view3d/{mod,view}.rs`, `control/` | none | 4, `drawing-previews` | C | on landing | no |
| 6 Server | root `Cargo.toml`, `seamwright-mcp/`, `scripts/check-crate-deps*`, the mcp skill, `skill-map.json` | none | 2; lands after 3 | D | on landing | yes: security, threads |
| 7 Preferences | ui `{app,prefs,prefs_window,status,strings}.rs`, `prefs/json.rs`, `en.json`, `app/tests/`, `seamwright/` | program window (step 1) | 4, 6 | D | on landing | yes: security |
| 8 Video | run folder only | program window; machine | 1, 5, 7 | none (the owner reviews) | none | no |
| 9 Mods | ui `ui_registry.rs`, `ui_registry/tests.rs`, `app.rs` | none | 8 | E | phase end | no |
| 10 Window tests | ui `fixtures.rs`, `app/tests/{layouts,menus,primitives}.rs` | none | 8, `drawing-previews` | E | phase end | no |
| 11 Server test | `seamwright/{Cargo.toml,tests/}` | none | 8 | E | phase end | yes: threads |
| 12 Documents | `.claude/`, `docs/` | machine (gates) | 9, 10, 11 | E | phase end | no |

`Cargo.lock` is written by 3, 6, 7 and 11: on landing keep the branch's copy and let Cargo add the missing entries. The root `Cargo.toml` is written by 3 and 6, so 6 lands second.

| Stop | Where | Kind |
|---|---|---|
| A simulated click or drag fails behind another window | Task 1 | stops everything |
| `drawing-previews` has not landed | before Tasks 5 and 10 | stops this lane |
| The owner watches the video | Task 8 | stops everything |

## Model/Effort directives

- Implementers: `seamwright-coder` (escalation `seamwright-coder-opus`). Reviewers: `seamwright-spec-reviewer` and `seamwright-code-reviewer` as a pair per group (escalations with `-opus`). Final whole-branch review: `sdd-final-reviewer`. Pass no model or effort.
- Execution method: parallel, the owner's choice, because the server (6) can be built beside the interface work (3, 4), Find point (5) beside Preferences (7), and Tasks 9 to 11 together, with no shared source files.

## Buddy-check directives

- Plan buddy check: not offered.
- Flagged tasks: 3, 4, 6, 7. A buddy check replaces the task review.
- Unflagged tasks showing risk signals: ask.

## The owner's approvals

The owner approved all four items below, with the recommended choice in each, and `tokio` as a direct dependency.

1. **Three crates to listen for local connections:** `hyper` (features `server`, `http1`), `hyper-util` (feature `tokio`) and `http-body-util`. The MCP library handles messages but does not open the port. `http-body-util` comes with it already; the other two are new. Alternative: `axum`, one direct crate and less code of ours, but it brings more crates in. Recommended: the three, as the smallest set.
2. **`getrandom` for the access key.** It is already in the program through other crates. Alternative: `uuid`, also there, with a shorter key. Recommended: `getrandom`.
3. **`base64` for pictures.** MCP sends pictures as text in this form. Alternative: about twenty lines of our own. Recommended: the crate.
4. **One push of a throwaway probe branch to GitHub for the macOS and Linux readings.** The project rules allow a push only when a milestone ends. Without it those readings are not taken, and the first macOS and Linux proof is the milestone's own CI run.
