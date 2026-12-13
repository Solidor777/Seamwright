# The control layer

Module `control` is the one set of requests that mods, scripts and a remote server use to drive the program. A caller holds a `ControlHandle` (`send(request, on_reply)`, `release_held`; any thread, never blocks, wakes the interface through the queue's waker); the interface thread owns the `ControlQueue` (`take` oldest first, `take_release_held` once per request, `set_waker`). `control::json` holds `functions`, `request_from_json` (unknown fields are refused by name) and `ControlAnswer::to_json`; `control::server::RemoteServer` is the trait a server implements. `CommandDef::as_tool_mode` marks the commands that turn a tool mode on or off (`view3d.transform_tool`, `view3d.pin_tool`). `object_changes` diffs two documents by id and value.

Lengths are millimetres, angles radians, window positions egui points from the content's top left. A `ControlError::Refused` holds the text a person would see. Calls keep their order: a call sent after a changing call acts on the state that call left, also when sent without waiting for its answer. The interface half (`seamwright-ui`'s `control` module) serves every request except `FindPoint`, which answers `BadRequest("not served")` (ui skill, `references/control-driver.md`).

## JSON form

- A listed parameter shows `name`, `type` (the type tag), `unit` (the symbol, such as `N/m`; left out for a plain number), `min` and `max` for numbers and integers, `choices`, `default` and `write`. `write` is the one-key JSON form a value of that type is written in (`{"n_per_m": 0.0}`, `{"mm": 0.0}`, `{"number": 0.0}`, `{"choice": "<first option>"}`); a value written that way is accepted by `Value::from_json`. A blob and the any-type have no `write`: a blob cannot be written in JSON and the any-type takes every form.
- `wait`: `until` is `"input_drawn"`, `"cloth_settled"` or `{"seconds": n}` with n from 0 to 600; `limit_s` is above 0 and at most 600 (default 30). Anything else is a `ControlError::BadRequest` naming the field.
