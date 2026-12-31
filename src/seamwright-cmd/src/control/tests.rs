// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the control layer: reading calls from JSON, the changes between documents and the
//! channel that carries calls to the interface thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value as Json, json};

use seamwright_doc::{
    ChoiceOption, KindId, Object, ObjectId, ParamDef, ParamSchema, ParamType, ParamValues, Unit,
    Value,
};

use super::json::{functions, request_from_json};
use super::{
    CommandInfo, CommandRan, ControlAnswer, ControlError, ControlInfo, ControlRequest, FindPlace,
    FoundPlace, FoundState, KeysAction, MouseAction, MouseButton, ObjectChanges, ObjectFilter,
    Picture, Place, ProjectInfo, ProjectState, SimulationState, ToolInfo, ToolOn, WaitUntil,
    control_channel, object_changes,
};
use crate::fixtures::{geo_session, msg, pn};
use crate::{CommandId, KeyChord, Modifiers, PanelId};

/// One JSON example per function, in the order of functions().
fn examples() -> Vec<(&'static str, Json)> {
    vec![
        ("list_commands", json!({})),
        (
            "run_command",
            json!({ "command": "pattern.add_rect", "params": { "width": { "mm": 100.0 } } }),
        ),
        ("list_tools", json!({})),
        (
            "set_tool",
            json!({ "tool": "view3d.pin_tool", "on": true, "options": {} }),
        ),
        (
            "read_project",
            json!({ "objects": { "kind": "pattern.piece" } }),
        ),
        ("select", json!({ "project": 1, "objects": [2, 3] })),
        ("list_controls", json!({})),
        (
            "mouse",
            json!({ "click": { "at": [10, 20] }, "button": "primary", "modifiers": ["Shift"] }),
        ),
        ("keys", json!({ "press": "Mod+S" })),
        (
            "find_point",
            json!({ "cloth": { "piece": 2, "at": [5, 6] } }),
        ),
        ("picture", json!({ "panel": "canvas.pattern" })),
        ("wait", json!({ "until": "input_drawn", "limit_s": 5 })),
    ]
}

/// Every function in the list reads its own example, and every example names a function.
#[test]
fn every_function_reads_its_own_example() {
    let examples = examples();
    let names: Vec<&str> = functions().iter().map(|function| function.name).collect();
    assert_eq!(
        names,
        examples.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    for (name, example) in &examples {
        assert!(request_from_json(name, example).is_ok(), "{name}");
    }
}

/// A function that does not exist and a field that does not fit are named in the error.
#[test]
fn an_unknown_function_and_a_wrong_field_are_named() {
    assert_eq!(
        request_from_json("fly", &json!({})),
        Err(ControlError::UnknownFunction("fly".into()))
    );
    assert!(matches!(
        request_from_json("wait", &json!({"until": "input_drawn", "limit_s": 0})),
        Err(ControlError::BadRequest(m)) if m.contains("limit_s")
    ));
    assert!(matches!(
        request_from_json("list_tools", &json!({"extra": 1})),
        Err(ControlError::BadRequest(m)) if m.contains("extra")
    ));
}

/// Added, changed and removed objects are told apart by id and by value.
#[test]
fn object_changes_names_added_changed_and_removed() {
    let session = geo_session();
    let mut editor = session.new_editor();
    let note = seamwright_doc::KindId::parse("geo.note").unwrap();
    let values = |text: &str| {
        seamwright_doc::ParamValues::from([(pn("text"), seamwright_doc::Value::Text(text.into()))])
    };
    let label = msg("geo.add_note");
    let (a, b) = editor
        .edit(&label, None, |tx| {
            Ok::<_, seamwright_doc::EditError>((
                tx.insert(&note, values("a"))?,
                tx.insert(&note, values("b"))?,
            ))
        })
        .unwrap();
    let before = editor.document().clone();
    let c = editor
        .edit(&label, None, |tx| {
            tx.remove(a)?;
            tx.set(
                b,
                &pn("text"),
                seamwright_doc::Value::Text("changed".into()),
            )?;
            tx.insert(&note, values("c"))
        })
        .unwrap();
    assert_eq!(
        object_changes(&before, editor.document()),
        ObjectChanges {
            added: vec![c],
            changed: vec![b],
            removed: vec![a]
        }
    );
}

/// A send from another thread wakes the queue once per call and the calls come out oldest first.
#[test]
fn a_send_from_another_thread_wakes_the_queue_and_keeps_order() {
    let (handle, mut queue) = control_channel();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    queue.set_waker(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    std::thread::spawn(move || {
        handle.send(ControlRequest::ListTools, |_| {});
        handle.send(ControlRequest::ListCommands, |_| {});
    })
    .join()
    .unwrap();
    let taken: Vec<ControlRequest> = queue.take().into_iter().map(|call| call.request).collect();
    assert_eq!(
        (woken.load(Ordering::SeqCst), taken),
        (
            2,
            vec![ControlRequest::ListTools, ControlRequest::ListCommands]
        )
    );
    assert!(queue.take().is_empty());
}

/// Asking to release the held buttons and keys wakes the queue and is seen once.
#[test]
fn a_release_request_wakes_the_queue_and_is_seen_once() {
    let (handle, mut queue) = control_channel();
    let woken = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    queue.set_waker(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    assert!(!queue.take_release_held());
    handle.release_held();
    assert_eq!(woken.load(Ordering::SeqCst), 1);
    assert!(queue.take_release_held());
    assert!(!queue.take_release_held());
}

/// An object id.
fn oid(raw: u64) -> ObjectId {
    ObjectId::from_raw(raw).unwrap()
}

/// A key chord.
fn chord(text: &str) -> KeyChord {
    KeyChord::parse(text).unwrap()
}

/// A request read from its JSON form.
fn read(function: &str, arguments: Json) -> ControlRequest {
    request_from_json(function, &arguments).unwrap_or_else(|error| panic!("{function}: {error}"))
}

/// Every form of every request reads into the request it stands for, defaults included.
#[test]
fn every_form_of_every_request_reads_into_its_request() {
    let at = Place::At([10.0, 20.0]);
    let named = || Place::Control("File".into());
    let primary = MouseButton::Primary;
    let none = Modifiers::default();
    let mouse = |action, modifiers| ControlRequest::Mouse { action, modifiers };
    let wait = |until, limit_s| ControlRequest::Wait { until, limit_s };
    let cases: Vec<(&str, Json, ControlRequest)> = vec![
        ("list_commands", json!({}), ControlRequest::ListCommands),
        ("list_tools", json!({}), ControlRequest::ListTools),
        ("list_controls", json!({}), ControlRequest::ListControls),
        (
            "run_command",
            json!({ "command": "pattern.add_rect" }),
            ControlRequest::RunCommand {
                command: CommandId::parse("pattern.add_rect").unwrap(),
                params: ParamValues::new(),
            },
        ),
        (
            "run_command",
            json!({ "command": "pattern.add_rect", "params": { "width": { "mm": 100 }, "name": { "text": "a" } } }),
            ControlRequest::RunCommand {
                command: CommandId::parse("pattern.add_rect").unwrap(),
                params: ParamValues::from([
                    (pn("width"), Value::mm(100.0)),
                    (pn("name"), Value::Text("a".into())),
                ]),
            },
        ),
        (
            "set_tool",
            json!({ "tool": "view3d.pin_tool", "on": false }),
            ControlRequest::SetTool {
                tool: "view3d.pin_tool".into(),
                on: false,
                options: ParamValues::new(),
            },
        ),
        (
            "set_tool",
            json!({ "tool": "t", "on": true, "options": { "stiffness": { "n_per_m": 80 } } }),
            ControlRequest::SetTool {
                tool: "t".into(),
                on: true,
                options: ParamValues::from([(
                    pn("stiffness"),
                    Value::Number {
                        value: 80.0,
                        unit: Unit::NewtonPerMetre,
                    },
                )]),
            },
        ),
        (
            "read_project",
            json!({}),
            ControlRequest::ReadProject {
                objects: ObjectFilter::All,
            },
        ),
        (
            "read_project",
            json!({ "objects": "all" }),
            ControlRequest::ReadProject {
                objects: ObjectFilter::All,
            },
        ),
        (
            "read_project",
            json!({ "objects": { "kind": "pattern.piece" } }),
            ControlRequest::ReadProject {
                objects: ObjectFilter::Kind(KindId::parse("pattern.piece").unwrap()),
            },
        ),
        (
            "read_project",
            json!({ "objects": { "ids": [1, 7] } }),
            ControlRequest::ReadProject {
                objects: ObjectFilter::Ids(vec![oid(1), oid(7)]),
            },
        ),
        (
            "select",
            json!({}),
            ControlRequest::Select {
                project: None,
                objects: None,
            },
        ),
        (
            "select",
            json!({ "project": 0, "objects": [] }),
            ControlRequest::Select {
                project: Some(0),
                objects: Some(vec![]),
            },
        ),
        (
            "select",
            json!({ "objects": [2, 3] }),
            ControlRequest::Select {
                project: None,
                objects: Some(vec![oid(2), oid(3)]),
            },
        ),
        (
            "mouse",
            json!({ "move": { "at": [10, 20] } }),
            mouse(MouseAction::Move(at.clone()), none),
        ),
        (
            "mouse",
            json!({ "move": { "control": "File" } }),
            mouse(MouseAction::Move(named()), none),
        ),
        (
            "mouse",
            json!({ "press": { "at": [10, 20] }, "button": "middle" }),
            mouse(MouseAction::Press(at.clone(), MouseButton::Middle), none),
        ),
        (
            "mouse",
            json!({ "release": { "at": [10, 20] }, "button": "secondary" }),
            mouse(
                MouseAction::Release(at.clone(), MouseButton::Secondary),
                none,
            ),
        ),
        (
            "mouse",
            json!({ "click": { "at": [10, 20] } }),
            mouse(MouseAction::Click(at.clone(), primary), none),
        ),
        (
            "mouse",
            json!({ "click": { "control": "File" }, "modifiers": ["Mod", "Ctrl", "Alt", "Shift"] }),
            mouse(
                MouseAction::Click(named(), primary),
                Modifiers {
                    command: true,
                    control: true,
                    alt: true,
                    shift: true,
                },
            ),
        ),
        (
            "mouse",
            json!({ "click": { "at": [10, 20] }, "modifiers": ["shift"] }),
            mouse(
                MouseAction::Click(at.clone(), primary),
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
            ),
        ),
        (
            "mouse",
            json!({ "double_click": { "at": [10, 20] }, "button": "secondary", "modifiers": [] }),
            mouse(
                MouseAction::DoubleClick(at.clone(), MouseButton::Secondary),
                none,
            ),
        ),
        (
            "mouse",
            json!({ "drag": { "points": [[1, 2], [3, 4], [5, 6]] } }),
            mouse(
                MouseAction::Drag {
                    points: vec![[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]],
                    button: primary,
                },
                none,
            ),
        ),
        (
            "mouse",
            json!({ "drag": { "points": [[1, 2], [3, 4]] }, "button": "middle" }),
            mouse(
                MouseAction::Drag {
                    points: vec![[1.0, 2.0], [3.0, 4.0]],
                    button: MouseButton::Middle,
                },
                none,
            ),
        ),
        (
            "mouse",
            json!({ "wheel": { "at": [10, 20], "by": [0, -3] } }),
            mouse(
                MouseAction::Wheel {
                    at: at.clone(),
                    by: [0.0, -3.0],
                },
                none,
            ),
        ),
        (
            "mouse",
            json!({ "wheel": { "control": "File", "by": [1, 0] } }),
            mouse(
                MouseAction::Wheel {
                    at: named(),
                    by: [1.0, 0.0],
                },
                none,
            ),
        ),
        (
            "keys",
            json!({ "press": "Mod+S" }),
            ControlRequest::Keys(KeysAction::Press(chord("Mod+S"))),
        ),
        (
            "keys",
            json!({ "down": "Shift+A" }),
            ControlRequest::Keys(KeysAction::Down(chord("Shift+A"))),
        ),
        (
            "keys",
            json!({ "up": "Shift+A" }),
            ControlRequest::Keys(KeysAction::Up(chord("Shift+A"))),
        ),
        (
            "keys",
            json!({ "type": "hello" }),
            ControlRequest::Keys(KeysAction::Type("hello".into())),
        ),
        (
            "find_point",
            json!({ "pattern": [1, 2] }),
            ControlRequest::FindPoint(FindPlace::Pattern([1.0, 2.0])),
        ),
        (
            "find_point",
            json!({ "world": [1, 2, 3] }),
            ControlRequest::FindPoint(FindPlace::World([1.0, 2.0, 3.0])),
        ),
        (
            "find_point",
            json!({ "cloth": { "piece": 4, "at": [5, 6] } }),
            ControlRequest::FindPoint(FindPlace::Cloth {
                piece: oid(4),
                at: [5.0, 6.0],
            }),
        ),
        (
            "find_point",
            json!({ "seam": { "seam": 4, "side": 1, "at": 0.5 } }),
            ControlRequest::FindPoint(FindPlace::Seam {
                seam: oid(4),
                side: 1,
                at: 0.5,
            }),
        ),
        (
            "find_point",
            json!({ "cloth_seam": { "seam": 4, "side": 1, "at": 0.5 } }),
            ControlRequest::FindPoint(FindPlace::ClothSeam {
                seam: oid(4),
                side: 1,
                at: 0.5,
            }),
        ),
        (
            "picture",
            json!({}),
            ControlRequest::Picture { panel: None },
        ),
        (
            "picture",
            json!({ "panel": "canvas.pattern" }),
            ControlRequest::Picture {
                panel: Some(PanelId::parse("canvas.pattern").unwrap()),
            },
        ),
        (
            "wait",
            json!({ "until": "input_drawn" }),
            wait(WaitUntil::InputDrawn, 30.0),
        ),
        (
            "wait",
            json!({ "until": "cloth_settled", "limit_s": 600 }),
            wait(WaitUntil::ClothSettled, 600.0),
        ),
        (
            "wait",
            json!({ "until": { "seconds": 0 }, "limit_s": 0.5 }),
            wait(WaitUntil::Seconds(0.0), 0.5),
        ),
        (
            "wait",
            json!({ "until": { "seconds": 600 } }),
            wait(WaitUntil::Seconds(600.0), 30.0),
        ),
    ];
    for (function, arguments, expected) in cases {
        assert_eq!(
            read(function, arguments.clone()),
            expected,
            "{function} {arguments}"
        );
    }
}

/// A wrong request is refused with an error that names the function and the field.
#[test]
fn a_wrong_request_is_refused_naming_the_field() {
    let cases: Vec<(&str, Json, &str)> = vec![
        ("list_tools", json!([]), "arguments"),
        ("list_commands", json!({ "extra": 1 }), "extra"),
        ("run_command", json!({}), "command"),
        ("run_command", json!({ "command": 5 }), "command"),
        (
            "run_command",
            json!({ "command": "Not A Command" }),
            "command",
        ),
        (
            "run_command",
            json!({ "command": "a.b", "params": [] }),
            "params",
        ),
        (
            "run_command",
            json!({ "command": "a.b", "params": { "width": 5 } }),
            "params.width",
        ),
        (
            "run_command",
            json!({ "command": "a.b", "params": { "Bad Name": { "mm": 1 } } }),
            "params.Bad Name",
        ),
        ("set_tool", json!({ "on": true }), "tool"),
        ("set_tool", json!({ "tool": "t" }), "on"),
        ("set_tool", json!({ "tool": "t", "on": "yes" }), "on"),
        (
            "set_tool",
            json!({ "tool": "t", "on": true, "options": 3 }),
            "options",
        ),
        ("read_project", json!({ "objects": "some" }), "objects"),
        (
            "read_project",
            json!({ "objects": { "kind": 1 } }),
            "objects.kind",
        ),
        (
            "read_project",
            json!({ "objects": { "ids": [0] } }),
            "objects.ids",
        ),
        (
            "read_project",
            json!({ "objects": { "ids": [1], "kind": "a.b" } }),
            "objects",
        ),
        ("select", json!({ "project": -1 }), "project"),
        ("select", json!({ "project": "a" }), "project"),
        ("select", json!({ "objects": [0] }), "objects"),
        ("select", json!({ "objects": 3 }), "objects"),
        ("mouse", json!({}), "click"),
        (
            "mouse",
            json!({ "click": { "at": [1, 2] }, "move": { "at": [1, 2] } }),
            "click",
        ),
        (
            "mouse",
            json!({ "click": { "at": [1, 2] }, "button": "left" }),
            "button",
        ),
        (
            "mouse",
            json!({ "click": { "at": [1, 2] }, "modifiers": ["Hyper"] }),
            "modifiers",
        ),
        (
            "mouse",
            json!({ "click": { "at": [1, 2] }, "modifiers": "Shift" }),
            "modifiers",
        ),
        ("mouse", json!({ "click": {} }), "click"),
        ("mouse", json!({ "click": { "at": [1] } }), "click"),
        ("mouse", json!({ "click": { "at": [1, "a"] } }), "click"),
        (
            "mouse",
            json!({ "click": { "at": [1, 2], "control": "File" } }),
            "click",
        ),
        ("mouse", json!({ "click": 5 }), "click"),
        ("mouse", json!({ "drag": { "points": [[1, 2]] } }), "drag"),
        ("mouse", json!({ "drag": {} }), "drag"),
        (
            "mouse",
            json!({ "drag": { "points": [[1, 2], [3]] } }),
            "drag.points",
        ),
        ("mouse", json!({ "wheel": { "at": [1, 2] } }), "wheel"),
        (
            "mouse",
            json!({ "wheel": { "at": [1, 2], "by": [1] } }),
            "wheel.by",
        ),
        ("mouse", json!({ "wheel": { "by": [1, 2] } }), "wheel"),
        (
            "mouse",
            json!({ "click": { "at": [1, 2] }, "extra": 1 }),
            "extra",
        ),
        ("keys", json!({}), "press"),
        ("keys", json!({ "press": "A", "up": "A" }), "press"),
        ("keys", json!({ "press": "Mod+" }), "press"),
        ("keys", json!({ "type": 5 }), "type"),
        ("find_point", json!({}), "pattern"),
        ("find_point", json!({ "pattern": "x" }), "pattern"),
        ("find_point", json!({ "world": [1, 2] }), "world"),
        ("find_point", json!({ "world": [1, 2, "a"] }), "world"),
        ("find_point", json!({ "cloth": { "piece": 1 } }), "cloth"),
        (
            "find_point",
            json!({ "cloth": { "piece": 0, "at": [1, 2] } }),
            "cloth.piece",
        ),
        (
            "find_point",
            json!({ "cloth": { "piece": 1, "at": [1] } }),
            "cloth.at",
        ),
        (
            "find_point",
            json!({ "seam": { "seam": 1, "side": 0 } }),
            "seam",
        ),
        (
            "find_point",
            json!({ "seam": { "seam": 0, "side": 0, "at": 0 } }),
            "seam.seam",
        ),
        (
            "find_point",
            json!({ "seam": { "seam": 1, "side": 2, "at": 0 } }),
            "seam.side",
        ),
        (
            "find_point",
            json!({ "seam": { "seam": 1, "side": 0, "at": 1.5 } }),
            "seam.at",
        ),
        ("picture", json!({ "panel": 5 }), "panel"),
        ("picture", json!({ "panel": "Not A Panel" }), "panel"),
        ("wait", json!({}), "until"),
        ("wait", json!({ "until": "later" }), "until"),
        ("wait", json!({ "until": { "seconds": -1 } }), "until"),
        ("wait", json!({ "until": { "seconds": 601 } }), "until"),
        ("wait", json!({ "until": { "seconds": 1e300 } }), "until"),
        ("wait", json!({ "until": { "seconds": "a" } }), "until"),
        (
            "wait",
            json!({ "until": "input_drawn", "limit_s": 0 }),
            "limit_s",
        ),
        (
            "wait",
            json!({ "until": "input_drawn", "limit_s": -2 }),
            "limit_s",
        ),
        (
            "wait",
            json!({ "until": "input_drawn", "limit_s": 601 }),
            "limit_s",
        ),
        (
            "wait",
            json!({ "until": "input_drawn", "limit_s": "5" }),
            "limit_s",
        ),
    ];
    for (function, arguments, field) in cases {
        match request_from_json(function, &arguments) {
            Err(ControlError::BadRequest(message)) => {
                assert!(
                    message.starts_with(&format!("{function}: ")) && message.contains(field),
                    "{function} {arguments}: {message}"
                );
            }
            other => panic!("{function} {arguments}: {other:?}"),
        }
    }
}

/// A definition of a parameter without a default.
fn def(name: &str, ty: ParamType) -> ParamDef {
    ParamDef {
        name: pn(name),
        label: name.into(),
        tip: String::new(),
        ty,
        default: None,
    }
}

/// Every parameter type shows a form in the command listing, and a value written in that form is
/// read and passes the parameter's own check; a blob and the any-type show none.
#[test]
fn a_parameter_listing_shows_the_form_a_value_is_written_in() {
    let number = |unit| ParamType::Number {
        unit,
        min: -10.0,
        max: 1000.0,
    };
    let defs = vec![
        def("flag", ParamType::Bool),
        def("count", ParamType::Int { min: -5, max: 5 }),
        def("plain", number(Unit::Dimensionless)),
        def("length", number(Unit::Millimetre)),
        def("angle", number(Unit::Radian)),
        def("stiffness", number(Unit::NewtonPerMetre)),
        def(
            "label",
            ParamType::Text {
                multiline: false,
                max_chars: 10,
            },
        ),
        def(
            "side",
            ParamType::Choice {
                options: vec![
                    ChoiceOption {
                        id: "left".into(),
                        label: "Left".into(),
                        tip: String::new(),
                    },
                    ChoiceOption {
                        id: "right".into(),
                        label: "Right".into(),
                        tip: String::new(),
                    },
                ],
            },
        ),
        def("spot", ParamType::Point),
        def("spot3", ParamType::Point3),
        def("turn", ParamType::Rotation),
        def(
            "target",
            ParamType::Ref {
                kinds: vec![],
                optional: true,
            },
        ),
        def("targets", ParamType::RefList { kinds: vec![] }),
        def(
            "file",
            ParamType::FilePath {
                save: false,
                extensions: vec![],
            },
        ),
        def("bytes", ParamType::Blob),
        def(
            "points",
            ParamType::List {
                item: Box::new(ParamType::Point),
                min_len: 0,
                max_len: 3,
            },
        ),
        def("anything", ParamType::Any),
    ];
    let schema = ParamSchema::new(defs.clone()).unwrap();
    let info = CommandInfo {
        id: "geo.all".into(),
        label: "All".into(),
        tip: String::new(),
        params: schema,
        shortcut: None,
        can_run: true,
        reason: None,
    };
    let listed = ControlAnswer::Commands(vec![info]).to_json();
    let params = listed["commands"][0]["params"].as_array().unwrap();
    assert_eq!(params.len(), defs.len());
    for (param, def) in params.iter().zip(&defs) {
        let name = def.name.as_str();
        assert_eq!(param["name"], json!(name));
        match param.get("write") {
            Some(form) => {
                let value =
                    Value::from_json(form).unwrap_or_else(|error| panic!("{name}: {error}"));
                assert_eq!(def.check(&value), Ok(()), "{name}");
            }
            None => assert!(matches!(def.ty, ParamType::Blob | ParamType::Any), "{name}"),
        }
    }
    let form = |name: &str| params.iter().find(|p| p["name"] == name).unwrap().clone();
    assert_eq!(form("stiffness")["write"], json!({ "n_per_m": 0.0 }));
    assert_eq!(form("stiffness")["unit"], json!("N/m"));
    assert_eq!(form("plain")["write"], json!({ "number": 0.0 }));
    assert!(form("plain").get("unit").is_none());
    assert_eq!(form("length")["write"], json!({ "mm": 0.0 }));
    assert_eq!(form("angle")["write"], json!({ "rad": 0.0 }));
    assert_eq!(form("side")["write"], json!({ "choice": "left" }));
    assert_eq!(
        form("points")["write"],
        json!({ "list": [{ "point_mm": [0.0, 0.0] }] })
    );
    assert_eq!(form("target")["write"], json!({ "ref": 1 }));
}

/// A parameter listing carries the type tag, range, choices and default.
#[test]
fn a_parameter_listing_carries_tag_range_choices_and_default() {
    let mut width = def(
        "width",
        ParamType::Number {
            unit: Unit::Millimetre,
            min: 1.0,
            max: 9.0,
        },
    );
    width.default = Some(Value::mm(5.0));
    let side = def(
        "side",
        ParamType::Choice {
            options: vec![ChoiceOption {
                id: "left".into(),
                label: "Left".into(),
                tip: "Which side".into(),
            }],
        },
    );
    let count = def("count", ParamType::Int { min: 0, max: 3 });
    let schema = ParamSchema::new(vec![width, side, count]).unwrap();
    let tool = ToolInfo {
        id: "geo.t".into(),
        label: "T".into(),
        tip: "What T does".into(),
        options: schema,
        on: true,
    };
    let listed = ControlAnswer::Tools(vec![tool]).to_json();
    assert_eq!(
        listed,
        json!({ "tools": [{
            "id": "geo.t", "label": "T", "tip": "What T does", "on": true,
            "options": [
                { "name": "width", "type": "number", "unit": "mm", "min": 1.0, "max": 9.0,
                  "write": { "mm": 0.0 }, "default": { "mm": 5.0 } },
                { "name": "side", "type": "choice", "choices": [{ "id": "left", "label": "Left", "tip": "Which side" }],
                  "write": { "choice": "left" }, "default": null },
                { "name": "count", "type": "int", "min": 0, "max": 3,
                  "write": { "int": 0 }, "default": null },
            ],
        }] })
    );
}

/// Every answer writes the JSON a caller reads.
#[test]
fn every_answer_writes_the_json_a_caller_reads() {
    let session = geo_session();
    let mut editor = session.new_editor();
    let id = editor
        .edit(&msg("geo.add_note"), None, |tx| {
            tx.insert(
                &KindId::parse("geo.note").unwrap(),
                ParamValues::from([(pn("text"), Value::Text("hi".into()))]),
            )
        })
        .unwrap();
    let object: Object = editor.document().object(id).unwrap().clone();
    let cases: Vec<(ControlAnswer, Json)> = vec![
        (ControlAnswer::Done, json!({ "done": true })),
        (
            ControlAnswer::Commands(vec![CommandInfo {
                id: "geo.x".into(),
                label: "X".into(),
                tip: "What X does".into(),
                params: ParamSchema::empty(),
                shortcut: Some("Mod+X".into()),
                can_run: false,
                reason: Some("No document is open.".into()),
            }]),
            json!({ "commands": [{
                "id": "geo.x", "label": "X", "tip": "What X does", "params": [], "shortcut": "Mod+X",
                "can_run": false, "reason": "No document is open.",
            }] }),
        ),
        (
            ControlAnswer::Ran(CommandRan {
                undo: Some("Add".into()),
                changes: ObjectChanges {
                    added: vec![oid(3)],
                    changed: vec![oid(1)],
                    removed: vec![oid(2)],
                },
                status: "ok".into(),
            }),
            json!({ "undo": "Add", "changes": { "added": [3], "changed": [1], "removed": [2] }, "status": "ok" }),
        ),
        (
            ControlAnswer::Ran(CommandRan {
                undo: None,
                changes: ObjectChanges::default(),
                status: String::new(),
            }),
            json!({ "undo": null, "changes": { "added": [], "changed": [], "removed": [] }, "status": "" }),
        ),
        (ControlAnswer::Tools(vec![]), json!({ "tools": [] })),
        (
            ControlAnswer::Project(ProjectState {
                projects: vec![ProjectInfo {
                    project: 1,
                    name: "a".into(),
                    path: Some("dir/a.swm".into()),
                    modified: true,
                    active: true,
                }],
                objects: vec![object],
                selection: vec![id],
                tool: Some(ToolOn {
                    id: "geo.t".into(),
                    prompt: Some("Pick".into()),
                }),
                dialog: Some("save".into()),
                simulation: SimulationState {
                    running: true,
                    settled: false,
                    time_s: 1.5,
                },
                status: "s".into(),
            }),
            json!({
                "projects": [{ "project": 1, "name": "a", "path": "dir/a.swm", "modified": true, "active": true }],
                "objects": [{ "id": id.raw(), "kind": "geo.note", "values": { "text": { "text": "hi" } } }],
                "selection": [id.raw()],
                "tool": { "id": "geo.t", "prompt": "Pick" },
                "dialog": "save",
                "simulation": { "running": true, "settled": false, "time_s": 1.5 },
                "status": "s",
            }),
        ),
        (
            ControlAnswer::Project(ProjectState {
                projects: vec![],
                objects: vec![],
                selection: vec![],
                tool: None,
                dialog: None,
                simulation: SimulationState {
                    running: false,
                    settled: true,
                    time_s: 0.0,
                },
                status: String::new(),
            }),
            json!({
                "projects": [], "objects": [], "selection": [], "tool": null, "dialog": null,
                "simulation": { "running": false, "settled": true, "time_s": 0.0 },
                "status": "",
            }),
        ),
        (
            ControlAnswer::Controls(vec![ControlInfo {
                name: "File".into(),
                kind: "menu".into(),
                rect: [1.0, 2.0, 3.0, 4.0],
                enabled: true,
                checked: Some(false),
            }]),
            json!({ "controls": [{ "name": "File", "kind": "menu", "rect": [1.0, 2.0, 3.0, 4.0], "enabled": true, "checked": false }] }),
        ),
        (
            ControlAnswer::Found(FoundPlace {
                at: Some([1.0, 2.0]),
                state: FoundState::Visible,
            }),
            json!({ "at": [1.0, 2.0], "state": "visible" }),
        ),
        (
            ControlAnswer::Found(FoundPlace {
                at: None,
                state: FoundState::Hidden,
            }),
            json!({ "at": null, "state": "hidden" }),
        ),
        (
            ControlAnswer::Found(FoundPlace {
                at: Some([0.0, 0.0]),
                state: FoundState::Covered,
            }),
            json!({ "at": [0.0, 0.0], "state": "covered" }),
        ),
        (
            ControlAnswer::Found(FoundPlace {
                at: None,
                state: FoundState::Outside,
            }),
            json!({ "at": null, "state": "outside" }),
        ),
        (
            ControlAnswer::Picture(Picture {
                width: 2,
                height: 3,
                png: vec![1, 2, 3],
            }),
            json!({ "width": 2, "height": 3 }),
        ),
        (
            ControlAnswer::Waited { reached: false },
            json!({ "reached": false }),
        ),
    ];
    for (answer, expected) in cases {
        assert_eq!(answer.to_json(), expected, "{answer:?}");
    }
}
