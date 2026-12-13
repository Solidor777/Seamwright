# The control layer

Module `control` is the one set of requests that mods, scripts and a remote server use to drive the program. A caller holds a `ControlHandle` (`send(request, on_reply)`, `release_held`; any thread, never blocks, wakes the interface through the queue's waker); the interface thread owns the `ControlQueue` (`take` oldest first, `take_release_held` once per request, `set_waker`). `control::json` holds `functions`, `request_from_json` (unknown fields are refused by name) and `ControlAnswer::to_json`; `control::server::RemoteServer` is the trait a server implements. `CommandDef::as_tool_mode` marks the commands that turn a tool mode on or off (`view3d.transform_tool`, `view3d.pin_tool`). `object_changes` diffs two documents by id and value.

Lengths are millimetres, angles radians, window positions egui points from the content's top left. A `ControlError::Refused` holds the text a person would see.
