# Control layer design

## Intent

One way to control the running program, for anyone: AI assistants, scripts, mods and the project's own tests. A caller can run every command, read the project, take pictures, and click, drag and press keys as a person would.

The need showed when the Pin tool had to be shown: simulated Windows clicks did not register in the program, so a person had to do every step by hand.

The owner's decisions:

- The tools are for everyone and are not only for agents. They also serve people who write mods and scripts.
- They simulate mouse clicks and drags.
- End-to-end tests always use simulated clicks and hotkeys, as in the real program. Their set-up may use the direct functions.
- New features come with what the tools need to use them.
- One shared control layer, with MCP (the Model Context Protocol, the common way AI assistants call tools) as one front on it.
- The proof of concept is a video of the Pin tool, made through the control layer.

## Goals

1. A caller outside the program can do everything a person can do inside its window, and see the result.
2. Scripts, mods and tests use the same functions.
3. A command that the program or a mod registers is available with no extra work.
4. The user stays in charge: the connection is off until they turn it on.

## Non-goals

- Loading mods without rebuilding the program, and a scripting console inside the program. Both stay in Milestone 16 and will use this layer.
- Control from another computer.
- Operating windows that belong to the operating system, such as the file picker. A command takes the file path directly.
- A window-less program for work on files in bulk.

## Anti-goals

- A second way to change a project. Every change still goes through a command and its undo step.
- A tool per command. The list of commands grows; the list of control functions does not.
- A test that passes because it skipped the click a person would have to make.

## Approaches

- **One shared layer, MCP on top (the owner's pick).** Mods and tests call the functions directly and MCP is a front. It needs more design at the start.
- **MCP only.** Less to build, but a mod inside the program and every test would have to talk to the program as if from outside.
- **A separate program that works on files.** It cannot click, drag or show the window, so it does not meet the request.

**What already exists.** `egui_inspection`, from the makers of the interface toolkit (MIT or Apache-2.0), reads the controls on screen, feeds in mouse and key events, takes pictures, and wakes a program that is behind other windows. Its `InspectionPlugin::submit` can be called from inside the program. The layer builds on that part. It lacks commands, project reading, finding points and an access key, so its own network connection and the `egui_mcp` program on top of it are not used: that connection has no authentication, which is unsafe in a program for everyone.

## The functions

| Function | What it does |
|---|---|
| List commands | Every registered command: id, label, parameters (name, type, unit, range, default, choices), shortcut, whether it can run now and the reason when it cannot |
| Run command | Runs one command with the parameters given and returns the undo step's name and the ids of the objects added, changed and removed, or the error text a person would see. It never opens a prompt or a file picker: a missing value is an error |
| List and start tools | Every tool, the mode buttons of the 3D view (Pin, Transform) included, which one is on, and starting or stopping one |
| Read project | The open projects, the active one, its objects and their values (all, by kind or by id), the selection, the tool or view mode that is on and its prompt, an open dialog, the simulation state, the status message |
| Select | Sets the selection or the active project |
| List controls | Every button, field, menu entry and panel on screen: name, kind, position, enabled, checked |
| Mouse | Move, press, release, click, double click, drag through a list of points, wheel; any button; Shift, Ctrl and Alt held |
| Keys | Press a hotkey, hold and release a key, type text |
| Find point | Turns a place in the 2D pattern, a place in the 3D world, or a spot on a piece's cloth into a position in the window; says when it is hidden, covered or outside the view |
| Picture | The window, or one panel, as a PNG image |
| Wait | Until the last input has been handled and drawn, until the cloth settles, or for a time; always with a limit. The first kind ignores a running simulation, which draws all the time |

Lengths are millimetres and angles radians, as in the project. Window positions are the interface's points, from the top left of the window's content.

### Simulated input

- Mouse and key events enter where the real ones do, so a control that is hidden, covered, switched off or outside the window is not reached, as for a person.
- A click may name a control instead of a position. It is still delivered as a mouse click at the control's place, and it is refused with the reason when that place is hidden or covered.
- A drag takes one step per drawn frame, so previews and snapping behave as in a real drag.
- Between a simulated press and its release, the real mouse is ignored. Pressing Escape on the real keyboard, while the window has the keyboard, releases a simulated press.
- A caller that crashes or disconnects never leaves the mouse or keyboard stuck: the program releases what it held by itself, at once when the connection of a running call closes, and otherwise 30 seconds after the last call ended. The person does nothing and sees no message.
- Simulated input works while the window is behind others. It never moves the real mouse or sends keys to another program.
- A picture may need the window to be visible on some systems. It then fails with that reason, not with an old picture. The first task measures this on Windows, macOS and Linux.

### Order and waiting

- Calls that change something run one at a time, in the order they arrive. A caller that waits does not hold up the others, so pictures can be taken while the cloth falls.
- A call answers after the frame that shows its result.

## Ways in

1. **MCP.** The program listens for MCP on this computer only (Streamable HTTP, the protocol's web transport, on 127.0.0.1). Any program or script that speaks MCP can connect.
2. **Mods.** An interface mod compiled into the program gets a handle to the same functions when it registers. It sends a call and receives the answer through a function it supplies, so it never blocks the interface.
3. **Tests.** The window tests use the same simulated input.

## Safety

- Off by default. A Preferences section, Remote Control, turns it on and off and shows the address, the port and an access key with Copy and Renew buttons.
- A second preference, Keep on after a restart, decides whether it is still on when the program starts again. It is off at first, so a restart turns remote control off until the user chooses otherwise. The key stays the same until renewed.
- Every call needs the access key. A call from a web page is refused (the protocol requires a check of the request's origin).
- The section says in plain words that a program with the key can change open projects and open and save files as the user can.
- While it is on, the status bar shows it, and shows when a caller is connected.
- Project changes are undoable as usual. Saving over a file is not.

## Tests

- An end-to-end test does the steps it tests with simulated clicks and hotkeys. Only its set-up may call commands or set values directly.
- The existing end-to-end tests (the whole-window tests of the application shell, in `src/seamwright-ui/src/app/tests/`) are checked against this rule, and the ones that break it are changed.
- The window-test fixture sends its clicks, drags and keys through the same input path as the control layer.
- One test starts the real server over the window-test fixture, with no real window, connects as a caller and draws, pins and simulates. The proof of concept covers the real window.

## New features

- Commands, tools' parameters and named controls are covered with no extra work.
- A feature with a new kind of place to click adds it to Find point. This goes into the project rules as part of finishing a feature.

## Proof of concept

A script connects over MCP and draws a piece, adds a sphere, makes the three kinds of pin (to the sphere, to empty space, to the same cloth), shows the two strengths and the greyed-out one, simulates, and lets the cloth fall to the floor. All of these steps use simulated clicks and hotkeys. It takes pictures throughout, and they are joined into a video for the owner.

## Constraints

- Engine crates stay free of the interface toolkit; commands stay the only way to change a project; Windows, macOS and Linux.
- All text a user sees goes through the string catalogue.
- The release program stays under its size budget.

## Needs the owner's approval

- A new dependency: `egui_inspection` 0.37, for the part described under Approaches, without its network connection.
- A new dependency: `rmcp`, the official Rust library for MCP (Apache-2.0, which may be combined with GPL-3.0), with the parts it needs to serve over the local web transport. Its default features are switched off, because its page reports a security notice about one of them.
- A new crate, `seamwright-mcp`, that holds the MCP server. The program uses it, and it may use `seamwright-cmd`. The requests and answers are defined in `seamwright-cmd`, free of the interface toolkit, and carried out in `seamwright-ui`.

## Left to the builder

The names of the functions and their exact fields, the port number, how the server thread hands calls to the interface, the layout of the Preferences section, how pictures are encoded, and how the video is joined.
