// SPDX-License-Identifier: GPL-3.0-only
//! The JSON form of the control layer: the function list a remote program reads, the reading of a
//! call's arguments into a `ControlRequest` and the writing of an answer.
//!
//! An enum with data is an object whose one key is the case in snake case; an enum without data is
//! the case's name as a string. Values are the one-key objects of `Value::to_json`, such as
//! `{"mm": 25}`.

use std::path::PathBuf;

use glam::{DVec2, DVec3};
use serde_json::{Map, Value as Json, json};

use seamwright_doc::{
    KindId, Object, ObjectId, ParamDef, ParamName, ParamSchema, ParamType, ParamValues, Value,
};

use super::{
    CommandInfo, ControlAnswer, ControlError, ControlInfo, ControlRequest, FindPlace, FoundState,
    KeysAction, MouseAction, MouseButton, ObjectChanges, ObjectFilter, Place, ProjectInfo,
    ProjectState, ToolInfo, WaitUntil,
};
use crate::{CommandId, KeyChord, Modifiers, PanelId};

/// The wait limit used when a call gives none, in seconds.
const DEFAULT_LIMIT_S: f64 = 30.0;

/// The longest wait limit a call may give, in seconds.
const MAX_LIMIT_S: f64 = 600.0;

/// One function a remote program can call.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::control::json::functions;
///
/// let list = functions();
/// assert_eq!(list[0].name, "list_commands");
/// assert!(list[0].input_schema.is_object());
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDef {
    /// The function's name, as `request_from_json` reads it.
    pub name: &'static str,
    /// What the function does, for a reader of the function list.
    pub description: &'static str,
    /// The JSON Schema of the function's arguments object.
    pub input_schema: Json,
}

/// The JSON Schema of a place: a window position or a named control.
fn place_schema() -> Json {
    json!({
        "type": "object",
        "description": "Either {\"at\": [x, y]} in egui points from the content's top left, or {\"control\": name}.",
        "properties": { "at": point2_schema(), "control": { "type": "string" } },
    })
}

/// The JSON Schema of a window position or a pattern point: two numbers.
fn point2_schema() -> Json {
    json!({ "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 })
}

/// The JSON Schema of a place on a seam: the seam, the side and the share of the side.
fn seam_schema() -> Json {
    json!({
        "type": "object",
        "properties": {
            "seam": { "type": "integer", "minimum": 1 },
            "side": { "type": "integer", "minimum": 0, "maximum": 1 },
            "at": { "type": "number", "minimum": 0, "maximum": 1 },
        },
        "required": ["seam", "side", "at"],
    })
}

/// The JSON Schema of an object id list.
fn ids_schema() -> Json {
    json!({ "type": "array", "items": { "type": "integer", "minimum": 1 } })
}

/// The JSON Schema of a chord: text such as `Mod+Shift+Z`.
fn chord_schema() -> Json {
    json!({ "type": "string", "description": "A key chord such as Mod+Shift+Z." })
}

/// The JSON Schema of an object of parameter values.
fn params_schema() -> Json {
    json!({
        "type": "object",
        "description": "Parameter name to value, each value a one-key object such as {\"mm\": 25}.",
        "additionalProperties": { "type": "object" },
    })
}

/// Every function a remote program can call, in a fixed order.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::control::json::functions;
///
/// assert!(functions().iter().any(|function| function.name == "run_command"));
/// ```
pub fn functions() -> Vec<FunctionDef> {
    let nothing = || json!({ "type": "object", "properties": {} });
    let button = json!({ "type": "string", "enum": ["primary", "middle", "secondary"], "default": "primary" });
    let modifiers = json!({
        "type": "array",
        "items": { "type": "string", "enum": ["Mod", "Ctrl", "Alt", "Shift"] },
        "default": [],
    });
    vec![
        FunctionDef {
            name: "list_commands",
            description: "Lists every command with its label, parameters, shortcut and whether it can run now.",
            input_schema: nothing(),
        },
        FunctionDef {
            name: "run_command",
            description: "Runs a command. The answer names the undo step and the objects added, changed and removed.",
            input_schema: json!({
                "type": "object",
                "properties": { "command": { "type": "string" }, "params": params_schema() },
                "required": ["command"],
            }),
        },
        FunctionDef {
            name: "list_tools",
            description: "Lists the tool modes with their options and whether each is on.",
            input_schema: nothing(),
        },
        FunctionDef {
            name: "set_tool",
            description: "Turns a tool or tool mode on or off. A mode of which one is always on (Select, Move, Rotate, Scale, Transform) cannot be turned off: the call is refused; turn another tool on instead.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "tool": { "type": "string" },
                    "on": { "type": "boolean" },
                    "options": params_schema(),
                },
                "required": ["tool", "on"],
            }),
        },
        FunctionDef {
            name: "read_project",
            description: "Reads the open projects, the objects of the active one, the selection, the tool or 3D view mode that is on, the open dialog and the simulation.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "objects": {
                        "description": "\"all\", {\"kind\": id} or {\"ids\": [...]}; default \"all\".",
                        "default": "all",
                    },
                },
            }),
        },
        FunctionDef {
            name: "select",
            description: "Makes a project active, replaces the selection, or both.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "project": { "type": "integer", "minimum": 0 },
                    "objects": ids_schema(),
                },
            }),
        },
        FunctionDef {
            name: "list_controls",
            description: "Lists the named controls the interface shows now, with their rectangles.",
            input_schema: nothing(),
        },
        FunctionDef {
            name: "mouse",
            description: "Simulates mouse input through the interface: one of move, press, release, click, double_click, drag or wheel.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "move": place_schema(),
                    "press": place_schema(),
                    "release": place_schema(),
                    "click": place_schema(),
                    "double_click": place_schema(),
                    "drag": {
                        "type": "object",
                        "properties": {
                            "points": { "type": "array", "items": point2_schema(), "minItems": 2 },
                        },
                        "required": ["points"],
                    },
                    "wheel": {
                        "description": "A place plus \"by\": [horizontal, vertical] in egui points.",
                        "type": "object",
                        "properties": {
                            "at": point2_schema(),
                            "control": { "type": "string" },
                            "by": point2_schema(),
                        },
                        "required": ["by"],
                    },
                    "button": button,
                    "modifiers": modifiers,
                },
            }),
        },
        FunctionDef {
            name: "keys",
            description: "Simulates keyboard input: press, down or up a chord, or type text.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "press": chord_schema(),
                    "down": chord_schema(),
                    "up": chord_schema(),
                    "type": { "type": "string" },
                },
            }),
        },
        FunctionDef {
            name: "find_point",
            description: "Finds where a point of the pattern, the world, a piece's cloth, or a seam on the pattern or on the cloth, shows in the window.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "pattern": point2_schema(),
                    "world": { "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 },
                    "cloth": {
                        "type": "object",
                        "properties": { "piece": { "type": "integer", "minimum": 1 }, "at": point2_schema() },
                        "required": ["piece", "at"],
                    },
                    "seam": seam_schema(),
                    "cloth_seam": seam_schema(),
                },
            }),
        },
        FunctionDef {
            name: "picture",
            description: "Takes a picture of the window, or of one panel.",
            input_schema: json!({ "type": "object", "properties": { "panel": { "type": "string" } } }),
        },
        FunctionDef {
            name: "wait",
            description: "Waits until input is drawn, the cloth has settled, or some seconds have passed, up to a limit.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "until": {
                        "description": "\"input_drawn\", \"cloth_settled\" or {\"seconds\": n}.",
                    },
                    "limit_s": { "type": "number", "exclusiveMinimum": 0, "maximum": MAX_LIMIT_S, "default": DEFAULT_LIMIT_S },
                },
                "required": ["until"],
            }),
        },
    ]
}

/// The arguments object of one call, read member by member.
struct Args<'a> {
    /// The function's name, for error text.
    function: &'a str,
    /// The members not yet read.
    members: Map<String, Json>,
}

impl<'a> Args<'a> {
    /// The arguments of `function`; `json` must be an object.
    fn new(function: &'a str, json: &Json) -> Result<Args<'a>, ControlError> {
        let members = json
            .as_object()
            .ok_or_else(|| bad(function, "arguments", "must be an object"))?
            .clone();
        Ok(Args { function, members })
    }

    /// Removes and returns the member `key`.
    fn take(&mut self, key: &str) -> Option<Json> {
        self.members.remove(key)
    }

    /// Removes and returns the one member among `keys` that is present. Zero or several present
    /// is a bad request naming the choices.
    fn take_one_of(&mut self, keys: &[&'static str]) -> Result<(&'static str, Json), ControlError> {
        let present: Vec<&'static str> = keys
            .iter()
            .copied()
            .filter(|key| self.members.contains_key(*key))
            .collect();
        match present.as_slice() {
            [key] => Ok((*key, self.members.remove(*key).unwrap_or(Json::Null))),
            _ => Err(bad(
                self.function,
                &keys.join(" or "),
                "needs exactly one of these",
            )),
        }
    }

    /// A bad request about `field` of this function.
    fn bad(&self, field: &str, why: &str) -> ControlError {
        bad(self.function, field, why)
    }

    /// Succeeds when every member was read; otherwise names the first one left over.
    fn finish(self) -> Result<(), ControlError> {
        match self.members.keys().next() {
            None => Ok(()),
            Some(key) => Err(bad(self.function, key, "is not a field of this function")),
        }
    }
}

/// A bad request about the field of the function.
fn bad(function: &str, field: &str, why: &str) -> ControlError {
    ControlError::BadRequest(format!("{function}: '{field}' {why}"))
}

/// Reads a list of two numbers.
fn point2(function: &str, field: &str, json: &Json) -> Result<[f64; 2], ControlError> {
    match json.as_array().map(Vec::as_slice) {
        Some([x, y]) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => Ok([x, y]),
            _ => Err(bad(function, field, "must hold numbers")),
        },
        _ => Err(bad(function, field, "must be a list of two numbers")),
    }
}

/// Reads an object id.
fn object_id(function: &str, field: &str, json: &Json) -> Result<ObjectId, ControlError> {
    json.as_u64()
        .and_then(ObjectId::from_raw)
        .ok_or_else(|| bad(function, field, "must be a whole number above zero"))
}

/// Reads a list of object ids.
fn object_ids(function: &str, field: &str, json: &Json) -> Result<Vec<ObjectId>, ControlError> {
    json.as_array()
        .ok_or_else(|| bad(function, field, "must be a list of object ids"))?
        .iter()
        .map(|id| object_id(function, field, id))
        .collect()
}

/// Reads text.
fn text(function: &str, field: &str, json: &Json) -> Result<String, ControlError> {
    json.as_str()
        .map(str::to_owned)
        .ok_or_else(|| bad(function, field, "must be text"))
}

/// Reads an object of parameter values.
fn param_values(function: &str, field: &str, json: &Json) -> Result<ParamValues, ControlError> {
    let members = json
        .as_object()
        .ok_or_else(|| bad(function, field, "must be an object"))?;
    let mut values = ParamValues::new();
    for (name, value) in members {
        let at = format!("{field}.{name}");
        let key = ParamName::new(name).map_err(|error| bad(function, &at, &error.to_string()))?;
        let value =
            Value::from_json(value).map_err(|error| bad(function, &at, &error.to_string()))?;
        values.insert(key, value);
    }
    Ok(values)
}

/// Reads a place from the members, which hold either "at" or "control" and `extra` other members.
fn place(
    function: &str,
    field: &str,
    members: &Map<String, Json>,
    extra: usize,
) -> Result<Place, ControlError> {
    match (
        members.get("at"),
        members.get("control"),
        members.len() == 1 + extra,
    ) {
        (Some(at), None, true) => Ok(Place::At(point2(function, field, at)?)),
        (None, Some(name), true) => Ok(Place::Control(text(function, field, name)?)),
        _ => Err(bad(function, field, "needs exactly one of at and control")),
    }
}

/// Reads a mouse button name.
fn button(function: &str, json: &Json) -> Result<MouseButton, ControlError> {
    match json.as_str() {
        Some("primary") => Ok(MouseButton::Primary),
        Some("middle") => Ok(MouseButton::Middle),
        Some("secondary") => Ok(MouseButton::Secondary),
        _ => Err(bad(
            function,
            "button",
            "must be primary, middle or secondary",
        )),
    }
}

/// Reads a list of modifier names.
fn modifiers(function: &str, json: &Json) -> Result<Modifiers, ControlError> {
    let names = json
        .as_array()
        .ok_or_else(|| bad(function, "modifiers", "must be a list of names"))?;
    let mut held = Modifiers::default();
    for name in names {
        let name = name.as_str().map(str::to_ascii_lowercase);
        match name.as_deref() {
            Some("mod") => held.command = true,
            Some("ctrl") => held.control = true,
            Some("alt") => held.alt = true,
            Some("shift") => held.shift = true,
            _ => {
                return Err(bad(
                    function,
                    "modifiers",
                    "may hold Mod, Ctrl, Alt and Shift",
                ));
            }
        }
    }
    Ok(held)
}

/// Reads a key chord from its text.
fn chord(function: &str, field: &str, json: &Json) -> Result<KeyChord, ControlError> {
    KeyChord::parse(&text(function, field, json)?)
        .map_err(|error| bad(function, field, &error.to_string()))
}

/// Reads the mouse function.
fn mouse(mut args: Args<'_>) -> Result<ControlRequest, ControlError> {
    let button = match args.take("button") {
        None => MouseButton::Primary,
        Some(json) => button(args.function, &json)?,
    };
    let held = match args.take("modifiers") {
        None => Modifiers::default(),
        Some(json) => modifiers(args.function, &json)?,
    };
    let actions = [
        "move",
        "press",
        "release",
        "click",
        "double_click",
        "drag",
        "wheel",
    ];
    let (name, payload) = args.take_one_of(&actions)?;
    let members = payload
        .as_object()
        .ok_or_else(|| args.bad(name, "must be an object"))?;
    let function = args.function;
    let action = match name {
        "move" => MouseAction::Move(place(function, name, members, 0)?),
        "press" => MouseAction::Press(place(function, name, members, 0)?, button),
        "release" => MouseAction::Release(place(function, name, members, 0)?, button),
        "click" => MouseAction::Click(place(function, name, members, 0)?, button),
        "double_click" => MouseAction::DoubleClick(place(function, name, members, 0)?, button),
        "drag" => {
            let points = members
                .get("points")
                .and_then(Json::as_array)
                .filter(|points| members.len() == 1 && points.len() >= 2)
                .ok_or_else(|| args.bad(name, "needs points, a list of at least two positions"))?;
            let points = points
                .iter()
                .map(|point| point2(function, "drag.points", point))
                .collect::<Result<_, _>>()?;
            MouseAction::Drag { points, button }
        }
        _ => {
            let by = members
                .get("by")
                .ok_or_else(|| args.bad(name, "needs by"))?;
            MouseAction::Wheel {
                at: place(function, name, members, 1)?,
                by: point2(function, "wheel.by", by)?,
            }
        }
    };
    args.finish()?;
    Ok(ControlRequest::Mouse {
        action,
        modifiers: held,
    })
}

/// Reads the keys function.
fn keys(mut args: Args<'_>) -> Result<ControlRequest, ControlError> {
    let (name, payload) = args.take_one_of(&["press", "down", "up", "type"])?;
    let function = args.function;
    let action = match name {
        "press" => KeysAction::Press(chord(function, name, &payload)?),
        "down" => KeysAction::Down(chord(function, name, &payload)?),
        "up" => KeysAction::Up(chord(function, name, &payload)?),
        _ => KeysAction::Type(text(function, name, &payload)?),
    };
    args.finish()?;
    Ok(ControlRequest::Keys(action))
}

/// Reads the find_point function.
fn find_point(mut args: Args<'_>) -> Result<ControlRequest, ControlError> {
    let (name, payload) = args.take_one_of(&["pattern", "world", "cloth", "seam", "cloth_seam"])?;
    let function = args.function;
    let place = match name {
        "pattern" => FindPlace::Pattern(point2(function, name, &payload)?),
        "world" => match payload.as_array().map(Vec::as_slice) {
            Some([x, y, z]) => match (x.as_f64(), y.as_f64(), z.as_f64()) {
                (Some(x), Some(y), Some(z)) => FindPlace::World([x, y, z]),
                _ => return Err(args.bad(name, "must hold numbers")),
            },
            _ => return Err(args.bad(name, "must be a list of three numbers")),
        },
        "seam" => {
            let (seam, side, at) = seam_members(&args, name, &payload)?;
            FindPlace::Seam { seam, side, at }
        }
        "cloth_seam" => {
            let (seam, side, at) = seam_members(&args, name, &payload)?;
            FindPlace::ClothSeam { seam, side, at }
        }
        _ => {
            let members = payload
                .as_object()
                .filter(|members| members.len() == 2)
                .ok_or_else(|| args.bad(name, "needs piece and at"))?;
            let (Some(piece), Some(at)) = (members.get("piece"), members.get("at")) else {
                return Err(args.bad(name, "needs piece and at"));
            };
            FindPlace::Cloth {
                piece: object_id(function, "cloth.piece", piece)?,
                at: point2(function, "cloth.at", at)?,
            }
        }
    };
    args.finish()?;
    Ok(ControlRequest::FindPoint(place))
}

/// Reads the members of a place on a seam, given as the argument `name`: the seam, the side and
/// the share of the side.
fn seam_members(
    args: &Args<'_>,
    name: &str,
    payload: &Json,
) -> Result<(ObjectId, usize, f64), ControlError> {
    let function = args.function;
    let needs = "needs seam, side and at";
    let members = payload
        .as_object()
        .filter(|members| members.len() == 3)
        .ok_or_else(|| args.bad(name, needs))?;
    let (Some(seam), Some(side), Some(at)) =
        (members.get("seam"), members.get("side"), members.get("at"))
    else {
        return Err(args.bad(name, needs));
    };
    let field = |member: &str| format!("{name}.{member}");
    Ok((
        object_id(function, &field("seam"), seam)?,
        side.as_u64()
            .filter(|&side| side < 2)
            .ok_or_else(|| bad(function, &field("side"), "must be 0 or 1"))? as usize,
        at.as_f64()
            .filter(|at| (0.0..=1.0).contains(at))
            .ok_or_else(|| bad(function, &field("at"), "must be a number from 0 to 1"))?,
    ))
}

/// Reads the wait function.
fn wait(mut args: Args<'_>) -> Result<ControlRequest, ControlError> {
    let until = args
        .take("until")
        .ok_or_else(|| args.bad("until", "is required"))?;
    let until = match &until {
        Json::String(name) if name == "input_drawn" => WaitUntil::InputDrawn,
        Json::String(name) if name == "cloth_settled" => WaitUntil::ClothSettled,
        Json::Object(members) if members.len() == 1 => {
            match members.get("seconds").and_then(Json::as_f64) {
                Some(seconds) if (0.0..=MAX_LIMIT_S).contains(&seconds) => {
                    WaitUntil::Seconds(seconds)
                }
                _ => return Err(args.bad("until", "needs seconds, from 0 to 600")),
            }
        }
        _ => {
            return Err(args.bad(
                "until",
                "must be input_drawn, cloth_settled or {\"seconds\": n}",
            ));
        }
    };
    let limit_s = match args.take("limit_s") {
        None => DEFAULT_LIMIT_S,
        Some(json) => match json.as_f64() {
            Some(limit) if limit > 0.0 && limit <= MAX_LIMIT_S => limit,
            _ => return Err(args.bad("limit_s", "must be above 0 and at most 600")),
        },
    };
    args.finish()?;
    Ok(ControlRequest::Wait { until, limit_s })
}

/// Reads the arguments of the call to the function into a request.
///
/// # Examples
///
/// ```
/// use seamwright_cmd::control::{ControlRequest, json::request_from_json};
/// use serde_json::json;
///
/// assert_eq!(request_from_json("list_tools", &json!({})), Ok(ControlRequest::ListTools));
/// assert!(request_from_json("fly", &json!({})).is_err());
/// ```
pub fn request_from_json(function: &str, arguments: &Json) -> Result<ControlRequest, ControlError> {
    let mut args = Args::new(function, arguments)?;
    let request = match function {
        "list_commands" => ControlRequest::ListCommands,
        "list_tools" => ControlRequest::ListTools,
        "list_controls" => ControlRequest::ListControls,
        "run_command" => {
            let command = args
                .take("command")
                .ok_or_else(|| args.bad("command", "is required"))?;
            let command = CommandId::parse(&text(function, "command", &command)?)
                .map_err(|error| args.bad("command", &error.to_string()))?;
            let params = match args.take("params") {
                None => ParamValues::new(),
                Some(json) => param_values(function, "params", &json)?,
            };
            ControlRequest::RunCommand { command, params }
        }
        "set_tool" => {
            let tool = args
                .take("tool")
                .ok_or_else(|| args.bad("tool", "is required"))?;
            let on = args
                .take("on")
                .ok_or_else(|| args.bad("on", "is required"))?;
            let options = match args.take("options") {
                None => ParamValues::new(),
                Some(json) => param_values(function, "options", &json)?,
            };
            ControlRequest::SetTool {
                tool: text(function, "tool", &tool)?,
                on: on
                    .as_bool()
                    .ok_or_else(|| args.bad("on", "must be true or false"))?,
                options,
            }
        }
        "read_project" => ControlRequest::ReadProject {
            objects: match args.take("objects") {
                None => ObjectFilter::All,
                Some(json) => object_filter(function, &json)?,
            },
        },
        "select" => {
            let project = match args.take("project") {
                None => None,
                Some(json) => Some(
                    json.as_u64()
                        .ok_or_else(|| args.bad("project", "must be a whole number"))?,
                ),
            };
            let objects = match args.take("objects") {
                None => None,
                Some(json) => Some(object_ids(function, "objects", &json)?),
            };
            ControlRequest::Select { project, objects }
        }
        "mouse" => return mouse(args),
        "keys" => return keys(args),
        "find_point" => return find_point(args),
        "picture" => ControlRequest::Picture {
            panel: match args.take("panel") {
                None => None,
                Some(json) => Some(
                    PanelId::parse(&text(function, "panel", &json)?)
                        .map_err(|error| args.bad("panel", &error.to_string()))?,
                ),
            },
        },
        "wait" => return wait(args),
        _ => return Err(ControlError::UnknownFunction(function.to_owned())),
    };
    args.finish()?;
    Ok(request)
}

/// Reads an object filter: "all", {"kind": id} or {"ids": [...]}.
fn object_filter(function: &str, json: &Json) -> Result<ObjectFilter, ControlError> {
    let wrong = || {
        bad(
            function,
            "objects",
            "must be all, {\"kind\": id} or {\"ids\": [...]}",
        )
    };
    match json {
        Json::String(name) if name == "all" => Ok(ObjectFilter::All),
        Json::Object(members) if members.len() == 1 => match members.iter().next() {
            Some((key, value)) if key == "kind" => {
                let kind = KindId::parse(&text(function, "objects.kind", value)?)
                    .map_err(|error| bad(function, "objects.kind", &error.to_string()))?;
                Ok(ObjectFilter::Kind(kind))
            }
            Some((key, value)) if key == "ids" => Ok(ObjectFilter::Ids(object_ids(
                function,
                "objects.ids",
                value,
            )?)),
            _ => Err(wrong()),
        },
        _ => Err(wrong()),
    }
}

/// The type tag of a parameter type: the `Value::type_name` token of its values, or "any" for the
/// type that takes every form.
fn type_tag(ty: &ParamType) -> &'static str {
    ty.value_type_name().unwrap_or("any")
}

/// A value of this type with zero, empty or the first choice as its content, whose JSON form shows
/// a caller how to write one. A blob has no readable form and the any-type takes every form, so
/// neither has a sample.
fn sample_value(ty: &ParamType) -> Option<Value> {
    Some(match ty {
        ParamType::Bool => Value::Bool(false),
        ParamType::Int { .. } => Value::Int(0),
        ParamType::Number { unit, .. } => Value::Number {
            value: 0.0,
            unit: *unit,
        },
        ParamType::Text { .. } => Value::Text(String::new()),
        ParamType::Choice { options } => Value::Choice(options.first()?.id.clone()),
        ParamType::Point => Value::Point(DVec2::ZERO),
        ParamType::Point3 => Value::Point3(DVec3::ZERO),
        ParamType::Rotation => Value::Rotation(DVec3::ZERO),
        ParamType::Ref { .. } => Value::Ref(ObjectId::from_raw(1)),
        ParamType::RefList { .. } => Value::RefList(ObjectId::from_raw(1).into_iter().collect()),
        ParamType::FilePath { .. } => Value::Path(PathBuf::new()),
        ParamType::List { item, .. } => Value::List(vec![sample_value(item)?]),
        ParamType::Blob | ParamType::Any => return None,
    })
}

/// Adds `tip` to `out` under `tip`, unless it is empty.
fn insert_tip(out: &mut Map<String, Json>, tip: &str) {
    if !tip.is_empty() {
        out.insert("tip".into(), json!(tip));
    }
}

/// A parameter as JSON: its name, type tag, unit symbol (left out for a plain number), range,
/// default, choices, its tooltip when it has one and the `write` form a value of it is written in.
fn param_json(def: &ParamDef) -> Json {
    let mut out = Map::new();
    out.insert("name".into(), json!(def.name.as_str()));
    out.insert("type".into(), json!(type_tag(&def.ty)));
    insert_tip(&mut out, &def.tip);
    match &def.ty {
        ParamType::Int { min, max } => {
            out.insert("min".into(), json!(min));
            out.insert("max".into(), json!(max));
        }
        ParamType::Number { unit, min, max } => {
            if !unit.symbol().is_empty() {
                out.insert("unit".into(), json!(unit.symbol()));
            }
            out.insert("min".into(), json!(min));
            out.insert("max".into(), json!(max));
        }
        ParamType::Text { max_chars, .. } => {
            out.insert("max_chars".into(), json!(max_chars));
        }
        ParamType::Choice { options } => {
            let choices: Vec<Json> = options
                .iter()
                .map(|option| {
                    let mut choice = Map::new();
                    choice.insert("id".into(), json!(option.id));
                    choice.insert("label".into(), json!(option.label));
                    insert_tip(&mut choice, &option.tip);
                    Json::Object(choice)
                })
                .collect();
            out.insert("choices".into(), Json::Array(choices));
        }
        ParamType::List {
            item,
            min_len,
            max_len,
        } => {
            out.insert("item".into(), json!(type_tag(item)));
            out.insert("min_len".into(), json!(min_len));
            out.insert("max_len".into(), json!(max_len));
        }
        _ => {}
    }
    if let Some(sample) = sample_value(&def.ty) {
        out.insert("write".into(), sample.to_json());
    }
    out.insert(
        "default".into(),
        def.default.as_ref().map_or(Json::Null, Value::to_json),
    );
    Json::Object(out)
}

/// The parameters of a schema as JSON.
fn params_json(params: &ParamSchema) -> Json {
    Json::Array(params.defs().iter().map(param_json).collect())
}

/// A list of object ids as JSON.
fn ids_json(ids: &[ObjectId]) -> Json {
    Json::Array(ids.iter().map(|id| json!(id.raw())).collect())
}

/// Object changes as JSON.
fn changes_json(changes: &ObjectChanges) -> Json {
    json!({
        "added": ids_json(&changes.added),
        "changed": ids_json(&changes.changed),
        "removed": ids_json(&changes.removed),
    })
}

/// An object as JSON: its id, kind and values.
fn object_json(object: &Object) -> Json {
    let values: Map<String, Json> = object
        .values()
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_json()))
        .collect();
    json!({ "id": object.id().raw(), "kind": object.kind().to_string(), "values": values })
}

/// A project as JSON.
fn project_json(project: &ProjectInfo) -> Json {
    json!({
        "project": project.project,
        "name": project.name,
        "path": project.path.as_ref().map(|path| path.to_string_lossy()),
        "modified": project.modified,
        "active": project.active,
    })
}

/// A command as JSON.
fn command_json(command: &CommandInfo) -> Json {
    let mut out = json!({
        "id": command.id,
        "label": command.label,
        "params": params_json(&command.params),
        "shortcut": command.shortcut,
        "can_run": command.can_run,
        "reason": command.reason,
    });
    if let Json::Object(out) = &mut out {
        insert_tip(out, &command.tip);
    }
    out
}

/// A tool mode as JSON.
fn tool_json(tool: &ToolInfo) -> Json {
    let mut out = json!({
        "id": tool.id,
        "label": tool.label,
        "options": params_json(&tool.options),
        "on": tool.on,
    });
    if let Json::Object(out) = &mut out {
        insert_tip(out, &tool.tip);
    }
    out
}

/// A control as JSON.
fn control_json(control: &ControlInfo) -> Json {
    json!({
        "name": control.name,
        "kind": control.kind,
        "rect": control.rect,
        "enabled": control.enabled,
        "checked": control.checked,
    })
}

/// A project state as JSON.
fn state_json(state: &ProjectState) -> Json {
    json!({
        "projects": state.projects.iter().map(project_json).collect::<Vec<_>>(),
        "objects": state.objects.iter().map(object_json).collect::<Vec<_>>(),
        "selection": ids_json(&state.selection),
        "tool": state.tool.as_ref().map(|tool| json!({ "id": tool.id, "prompt": tool.prompt })),
        "dialog": state.dialog,
        "simulation": {
            "running": state.simulation.running,
            "settled": state.simulation.settled,
            "time_s": state.simulation.time_s,
        },
        "status": state.status,
    })
}

impl ControlAnswer {
    /// The answer as JSON. A picture shows only its width and height; its bytes travel apart.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_cmd::control::ControlAnswer;
    /// use serde_json::json;
    ///
    /// assert_eq!(ControlAnswer::Waited { reached: true }.to_json(), json!({ "reached": true }));
    /// ```
    pub fn to_json(&self) -> Json {
        match self {
            ControlAnswer::Done => json!({ "done": true }),
            ControlAnswer::Commands(commands) => {
                json!({ "commands": commands.iter().map(command_json).collect::<Vec<_>>() })
            }
            ControlAnswer::Ran(ran) => json!({
                "undo": ran.undo,
                "changes": changes_json(&ran.changes),
                "status": ran.status,
            }),
            ControlAnswer::Tools(tools) => {
                json!({ "tools": tools.iter().map(tool_json).collect::<Vec<_>>() })
            }
            ControlAnswer::Project(state) => state_json(state),
            ControlAnswer::Controls(controls) => {
                json!({ "controls": controls.iter().map(control_json).collect::<Vec<_>>() })
            }
            ControlAnswer::Found(found) => {
                let state = match found.state {
                    FoundState::Visible => "visible",
                    FoundState::Hidden => "hidden",
                    FoundState::Covered => "covered",
                    FoundState::Outside => "outside",
                };
                json!({ "at": found.at, "state": state })
            }
            ControlAnswer::Picture(picture) => {
                json!({ "width": picture.width, "height": picture.height })
            }
            ControlAnswer::Waited { reached } => json!({ "reached": reached }),
        }
    }
}
