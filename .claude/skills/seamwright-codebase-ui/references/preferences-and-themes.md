# The preferences window and the themes

Files: `prefs_window` (the window), `theme` (colours), `prefs` (the data and its JSON), `settings_file`.

## Seams

- `ShellApp` holds `preferences_window: Option<PrefsWindow>`, `preferences_file: SettingsFile` and `applied_theme`. The `shell.preferences` command (`Mod+Comma`, in `Edit` after redo) posts `ShellRequest::OpenPreferences`; a second request keeps the open window.
- `PrefsWindow::show` is drawn while the session is borrowed read-only. It returns a `PrefsAnswer` (changes as data, and whether to close). `ShellApp::answer_preferences` applies each `PrefsChange` in order, then syncs the theme, saves `preferences.json` once and requests a repaint (a change made after the draw needs one more frame to show).
- The file is saved through the `SettingsFile` kept from start. A file found unusable at start has `writable == false`, so `save` writes nothing and the start message stands. A save error is logged only.
- Keymap changes go to `Session::keymap_mut`; `preferences.keymap` is then `KeymapOverrides::diff(defaults, current)` with `defaults = Keymap::from_registry(registry, Platform::current()).0`. Reset rebuilds the keymap from the same defaults.
- The Units preference (`DisplayUnits`) is the default of every property's unit list: a property with no pick shows its lengths in the preference's length unit, and the angle unit is never overridden (`references/schema-editors.md`, `references/dock.md`). `preferences.json` stays at settings version 1.
- The Simulation page (`Page::Simulation`, `prefs_window.rs`) holds one check box, `resume_simulation` (default off, `PrefsChange::ResumeSimulation`): whether Simulate resumes after a 2D edit that changes a piece. `ShellApp::frame` passes it to `SimControl::sync` before the frame's commands. It has no control for `simulation_mode`.
- `simulation_mode` (`normal`, `fitting` or `animation`; default `normal`) is set by the three `sim.mode_*` commands, not by the window. `ShellApp::new` applies the stored value with `SimControl::set_mode`; each frame `keep_simulation_mode_preference` copies a changed `SimControl::mode` into the preferences and saves `preferences.json`. Both keys are optional in the file (a missing key takes the default) and a value of the wrong form refuses the file.
- `frame_rate_cap` (frames a second, 10 to 1000, default 60; `PrefsChange::FrameRateCap`) is the number field on the Appearance page; the field gives its value when typing ends or a drag is let go (`PrefsWindow::cap_drag` holds the value during a drag; closing the window during a drag drops it). `ShellWindow::start_frame` reads it at each frame the window draws and sleeps until the frame is due (`FramePacer`); the window reads a value outside the range as the nearest end of it. The key is optional in the file; a value outside the range or of the wrong form refuses the file. The window tests run `ShellApp::frame` without `ShellWindow`, so they are not paced.
- `labels::command_name`, `tool_name` and `action_text` name an action; the window and `ShellApp` both use them.

- **Remote control.** `Preferences.remote` is `RemotePreferences { on, keep_on, key }` (the optional JSON object `remote`; absent reads as off with no key, a malformed one is refused by name). `ShellConfig::with_remote_server` gives the shell a `RemoteServer`; only then does the window list the page `Page::RemoteControl` (`RemoteView` is its input, `None` hides the page). The page: "Allow remote control" (`PrefsChange::RemoteOn`), "Keep on after a restart" (`RemoteKeepOn`), a reason under them when the start failed (`NoFreePort` and `Failed` each have their own capitalised `Text`), the full address a caller connects to while the server runs (`endpoint_url` of the server's address, for example `http://127.0.0.1:47630/mcp`, as selectable text with Copy Address below it, because the shell takes the copy shortcut for the selected objects before a label sees it; the status bar still shows the bare address), the key with Copy (`CopyKey`, `Context::copy_text`) and Renew (`RenewKey`), and the note on what a key allows. `ShellApp` keeps `Remote { server, address, error }`. The key is made by `RemoteServer::new_key` at the first turn-on and stays until Renew; Renew while on is `stop_remote` then `start_remote` with the new key; both end every queued or running mouse, key, run command, set tool and select call (`Driver::end_input_calls`; `references/control-driver.md`). At start `on` becomes off unless `on` and `keep_on` were both stored. A start that fails leaves `on` off. The status bar (`status::show` takes `(canvas, remote)` texts) shows `StatusRemoteOn`, and `StatusRemoteCaller` while `RemoteServer::last_call` is under 30 s old (`McpServer::start` clears it, so a caller of an earlier run does not show after turning on again or renewing; real `Instant`, so a test sets the recording server's last call to now minus 29 s or 31 s) with a repaint requested for when it ends. `start` can know only the failures that happen before it returns: a listener that fails later (the runtime build, the listener hand-over) is logged by the server and not shown on the page.

## Invariants

- `SettingsFile::save` (every settings file, preferences included, which holds the remote access key) writes through `write_owner_only`: on macOS and Linux the temporary file is made with mode 0600 and set to 0600 again before its first byte, so the renamed file is owner-only even over an older wider file; on Windows it is the default access. The unix test in `settings_file/tests.rs` runs only on the unix test machines.

- While `PrefsWindow::is_capturing`, `dispatch_shortcuts` starts nothing. The capture takes the first press (`press_of`, so Cmd or Ctrl with C, X, V works) out of the frame's events. Escape cancels the capture and leaves the window open; Escape otherwise closes the window, but only when no prompt, palette or recovery, quit or close dialog is open (`escape_closes`).
- A chord another action has is not bound until the user presses Replace (`Taken`). A chord the same action already has changes nothing.
- The navigation page has no checkbox for `Modifiers::control`; a gesture keeps the value it was loaded with.
- `theme::apply_theme` installs `shell_visuals` for both looks every time and sets the preference. The focus outline is the `active` widget stroke (see `SKILL.md`).

## Gotchas

- Radio buttons have role `RadioButton`; the `Shell` fixture lists it in `INTERACTIVE`.
- A combo box is named with `combo.response.accessible_name(..)` and its options are `selectable_label` buttons, so a test uses `Shell::choose(combo, option)`.
- The add-shortcut button shows the `PrefsAddShortcutFace` text (`+`); its accessible name and
  hover text are the full `PrefsAddShortcut` text.
- Changing the page ends a capture and drops a pending `Taken`. A capture ignores plain Enter,
  Space and Tab, shows `PrefsKeyReserved` and keeps waiting. A chord the action already has ends
  the capture with no message and no change.
- The harness starts dark, so a theme test chooses Light and asserts `!is_dark()`.
- Fixture `ClashMod` (namespace `clash`) gives `Mod+N` to a second command so the registry-conflict list is not empty.
