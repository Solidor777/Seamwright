// SPDX-License-Identifier: GPL-3.0-only
//! The preferences as the body of a settings file.
//!
//! The body holds `theme`, `language`, `units`, `keymap`, `navigation`, `resume_simulation`,
//! `simulation_mode`, `remote`, `frame_rate_cap`, `cloth_solver`, `autosave_minutes`,
//! `autosave_to`, `autosave_keep` and `crash_copy_minutes`. A chord is written as
//! `KeyChord`'s canonical text, an action as `command:<id>` or `tool:<id>`, a cloth solver
//! as `automatic` or its id, which holds a dot and so is never that word, and a cap of no limit
//! as null.

use seamwright_cmd::{Action, CommandId, Key, KeyChord, Modifiers, ToolId};
use seamwright_doc::QualifiedName;
use serde_json::json;
use serde_json::{Map, Value as Json};

use seamwright_sim::{SimMode, SolverChoice};

use super::{
    AutosaveTarget, DEFAULT_AUTOSAVE_MINUTES, DEFAULT_CRASH_COPY_MINUTES, DEFAULT_FRAME_RATE_CAP,
    FRAME_RATE_CAP_RANGE, INTERVAL_MINUTES_RANGE, KeymapOverrides, Preferences, RemotePreferences,
    ThemeChoice,
};
use crate::{
    AngleUnit, DisplayUnits, DragGesture, LengthUnit, NavigationMap, PointerButton, WheelAction,
};

/// The name of the preferences file in the config folder.
pub(crate) const PREFERENCES_FILE: &str = "preferences.json";

/// The `format` field of the preferences file.
pub(crate) const PREFERENCES_TAG: &str = "seamwright-preferences";

/// Every theme choice.
const THEMES: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

/// Every pointer button.
const BUTTONS: [PointerButton; 3] = [
    PointerButton::Primary,
    PointerButton::Middle,
    PointerButton::Secondary,
];

/// Every wheel action.
const WHEELS: [WheelAction; 2] = [WheelAction::Zoom, WheelAction::Pan];

/// The file text of the automatic choice of cloth solver.
const AUTOMATIC_SOLVER: &str = "automatic";

/// The name of `theme` in the file.
fn theme_id(theme: ThemeChoice) -> &'static str {
    match theme {
        ThemeChoice::System => "system",
        ThemeChoice::Light => "light",
        ThemeChoice::Dark => "dark",
    }
}

/// The name of `button` in the file.
fn button_id(button: PointerButton) -> &'static str {
    match button {
        PointerButton::Primary => "primary",
        PointerButton::Middle => "middle",
        PointerButton::Secondary => "secondary",
    }
}

/// The name of `wheel` in the file.
fn wheel_id(wheel: WheelAction) -> &'static str {
    match wheel {
        WheelAction::Zoom => "zoom",
        WheelAction::Pan => "pan",
    }
}

/// `action` as `command:<id>` or `tool:<id>`.
fn action_text(action: &Action) -> String {
    match action {
        Action::Command(id) => format!("command:{id}"),
        Action::Tool(id) => format!("tool:{id}"),
    }
}

/// The action written as `text`.
fn action_from(text: &str) -> Option<Action> {
    match text.split_once(':')? {
        ("command", id) => CommandId::parse(id).ok().map(Action::Command),
        ("tool", id) => ToolId::parse(id).ok().map(Action::Tool),
        _ => None,
    }
}

/// `gesture` as an object of its button, its four modifiers and its held key, or null.
fn gesture_json(gesture: Option<&DragGesture>) -> Json {
    let Some(gesture) = gesture else {
        return Json::Null;
    };
    // A held key is written as the text of the chord of that key alone, which is the one
    // public spelling of a key.
    let held_key = gesture.held_key.map(|key| {
        let alone = KeyChord {
            key,
            modifiers: Modifiers::default(),
        };
        alone.to_string()
    });
    json!({
        "button": button_id(gesture.button),
        "command": gesture.modifiers.command,
        "control": gesture.modifiers.control,
        "alt": gesture.modifiers.alt,
        "shift": gesture.modifiers.shift,
        "held_key": held_key,
    })
}

/// The gesture in the field `field` of `navigation`: `Some(None)` for null, and `None` when
/// the field is absent or has a value outside its set.
fn gesture_from(navigation: &Map<String, Json>, field: &str) -> Option<Option<DragGesture>> {
    let json = navigation.get(field)?;
    if json.is_null() {
        return Some(None);
    }
    let button = json.get("button")?.as_str()?;
    let held = |modifier: &str| json.get(modifier)?.as_bool();
    let held_key = match json.get("held_key")? {
        Json::Null => None,
        key => Some(key_from(key.as_str()?)?),
    };
    Some(Some(DragGesture {
        button: BUTTONS.into_iter().find(|b| button_id(*b) == button)?,
        modifiers: Modifiers {
            command: held("command")?,
            control: held("control")?,
            alt: held("alt")?,
            shift: held("shift")?,
        },
        held_key,
    }))
}

/// The key written as `text`: the text of a chord with no modifiers.
fn key_from(text: &str) -> Option<Key> {
    let chord = KeyChord::parse(text).ok()?;
    (chord.modifiers == Modifiers::default()).then_some(chord.key)
}

/// The body of a settings file that holds `preferences`.
pub(crate) fn to_json(preferences: &Preferences) -> Map<String, Json> {
    let Preferences {
        theme,
        language,
        units,
        keymap,
        navigation,
        resume_simulation,
        simulation_mode,
        remote,
        frame_rate_cap,
        cloth_solver,
        autosave_minutes,
        autosave_to,
        autosave_keep,
        crash_copy_minutes,
    } = preferences;
    let bound = keymap.bound.iter().map(
        |(chord, action)| json!({ "chord": chord.to_string(), "action": action_text(action) }),
    );
    let unbound = keymap.unbound.iter().map(
        |(chord, action)| json!({ "chord": chord.to_string(), "action": action_text(action) }),
    );
    let unbound_chords = keymap
        .unbound_chords
        .iter()
        .map(|chord| json!(chord.to_string()));
    let mut body = Map::new();
    body.insert("theme".to_owned(), Json::from(theme_id(*theme)));
    body.insert("language".to_owned(), Json::from(language.as_str()));
    body.insert(
        "units".to_owned(),
        json!({ "length": units.length.id(), "angle": units.angle.id() }),
    );
    body.insert(
        "keymap".to_owned(),
        json!({
            "bound": bound.collect::<Vec<_>>(),
            "unbound": unbound.chain(unbound_chords).collect::<Vec<_>>(),
        }),
    );
    body.insert(
        "navigation".to_owned(),
        json!({
            "pan": gesture_json(navigation.pan.as_ref()),
            "zoom": gesture_json(navigation.zoom.as_ref()),
            "orbit": gesture_json(navigation.orbit.as_ref()),
            "wheel": wheel_id(navigation.wheel),
            "orbit_side_switches_free": navigation.orbit_side_switches_free,
        }),
    );
    body.insert(
        "resume_simulation".to_owned(),
        Json::from(*resume_simulation),
    );
    body.insert(
        "simulation_mode".to_owned(),
        Json::from(mode_id(*simulation_mode)),
    );
    body.insert(
        "remote".to_owned(),
        json!({ "on": remote.on, "keep_on": remote.keep_on, "key": remote.key }),
    );
    body.insert("frame_rate_cap".to_owned(), Json::from(*frame_rate_cap));
    let solver = match cloth_solver {
        SolverChoice::Automatic => AUTOMATIC_SOLVER.to_owned(),
        SolverChoice::Solver(id) => id.to_string(),
    };
    body.insert("cloth_solver".to_owned(), Json::from(solver));
    body.insert("autosave_minutes".to_owned(), Json::from(*autosave_minutes));
    body.insert(
        "autosave_to".to_owned(),
        Json::from(target_id(*autosave_to)),
    );
    body.insert("autosave_keep".to_owned(), json!(autosave_keep));
    body.insert(
        "crash_copy_minutes".to_owned(),
        Json::from(*crash_copy_minutes),
    );
    body
}

/// The theme in `body`.
fn theme_from(body: &Map<String, Json>) -> Option<ThemeChoice> {
    let id = body.get("theme")?.as_str()?;
    THEMES.into_iter().find(|theme| theme_id(*theme) == id)
}

/// The display units in `body`.
fn units_from(body: &Map<String, Json>) -> Option<DisplayUnits> {
    let units = body.get("units")?;
    Some(DisplayUnits {
        length: LengthUnit::from_id(units.get("length")?.as_str()?)?,
        angle: AngleUnit::from_id(units.get("angle")?.as_str()?)?,
    })
}

/// The keymap changes in `body`.
fn keymap_from(body: &Map<String, Json>) -> Option<KeymapOverrides> {
    let keymap = body.get("keymap")?;
    let chord = |json: &Json| KeyChord::parse(json.as_str()?).ok();
    let pair = |json: &Json| {
        let action = action_from(json.get("action")?.as_str()?)?;
        Some((chord(json.get("chord")?)?, action))
    };
    let bound = keymap.get("bound")?.as_array()?.iter().map(pair);
    let mut unbound = Vec::new();
    let mut unbound_chords = Vec::new();
    // A removal is a chord and an action, or a chord alone that removes every action on it.
    for entry in keymap.get("unbound")?.as_array()? {
        if entry.is_string() {
            unbound_chords.push(chord(entry)?);
        } else {
            unbound.push(pair(entry)?);
        }
    }
    Some(KeymapOverrides {
        bound: bound.collect::<Option<_>>()?,
        unbound,
        unbound_chords,
    })
}

/// The navigation mapping in `body`.
fn navigation_from(body: &Map<String, Json>) -> Option<NavigationMap> {
    let navigation = body.get("navigation")?.as_object()?;
    let wheel = navigation.get("wheel")?.as_str()?;
    // The one member allowed to be absent, so a file saved before it existed keeps its other
    // values.
    let orbit_side_switches_free = match navigation.get("orbit_side_switches_free") {
        None => false,
        Some(member) => member.as_bool()?,
    };
    Some(NavigationMap {
        pan: gesture_from(navigation, "pan")?,
        zoom: gesture_from(navigation, "zoom")?,
        orbit: gesture_from(navigation, "orbit")?,
        wheel: WHEELS.into_iter().find(|w| wheel_id(*w) == wheel)?,
        orbit_side_switches_free,
    })
}

/// The resume-simulation choice in `body`: `Some(false)` when it is absent, so a file saved
/// before the choice existed keeps its other values, and `None` when it is not a boolean.
fn resume_simulation_from(body: &Map<String, Json>) -> Option<bool> {
    match body.get("resume_simulation") {
        None => Some(false),
        Some(member) => member.as_bool(),
    }
}

/// The file text of the simulation mode `mode`.
fn mode_id(mode: SimMode) -> &'static str {
    match mode {
        SimMode::Normal => "normal",
        SimMode::Fitting => "fitting",
        SimMode::Animation => "animation",
    }
}

/// The simulation mode in `body`: Normal when it is absent, so a file saved before the choice
/// existed keeps its other values, and `None` when it is not one of the three mode names.
fn simulation_mode_from(body: &Map<String, Json>) -> Option<SimMode> {
    match body.get("simulation_mode") {
        None => Some(SimMode::Normal),
        Some(member) => SimMode::ALL
            .into_iter()
            .find(|mode| member.as_str() == Some(mode_id(*mode))),
    }
}

/// The remote-control choices in `body`: off, with no key, when they are absent, so a file saved
/// before the choices existed keeps its other values, and `None` when they are malformed.
fn remote_from(body: &Map<String, Json>) -> Option<RemotePreferences> {
    let Some(remote) = body.get("remote") else {
        return Some(RemotePreferences::default());
    };
    let key = match remote.get("key")? {
        Json::Null => None,
        key => Some(key.as_str()?.to_owned()),
    };
    Some(RemotePreferences {
        on: remote.get("on")?.as_bool()?,
        keep_on: remote.get("keep_on")?.as_bool()?,
        key,
    })
}

/// The frame rate cap in `body`, in frames per second: the default when it is absent, so a file
/// saved before the choice existed keeps its other values, and `None` when it is not a whole
/// number in `FRAME_RATE_CAP_RANGE`.
fn frame_rate_cap_from(body: &Map<String, Json>) -> Option<u32> {
    let Some(member) = body.get("frame_rate_cap") else {
        return Some(DEFAULT_FRAME_RATE_CAP);
    };
    let cap = u32::try_from(member.as_u64()?).ok()?;
    FRAME_RATE_CAP_RANGE.contains(&cap).then_some(cap)
}

/// The cloth solver choice in `body`: Automatic when it is absent, so a file saved before the
/// choice existed keeps its other values, and `None` when it is neither `automatic` nor an id.
fn cloth_solver_from(body: &Map<String, Json>) -> Option<SolverChoice> {
    let Some(member) = body.get("cloth_solver") else {
        return Some(SolverChoice::Automatic);
    };
    match member.as_str()? {
        AUTOMATIC_SOLVER => Some(SolverChoice::Automatic),
        id => QualifiedName::parse(id).ok().map(SolverChoice::Solver),
    }
}

/// The id of `target` in the file.
fn target_id(target: AutosaveTarget) -> &'static str {
    match target {
        AutosaveTarget::NumberedFiles => "numbered",
        AutosaveTarget::ProjectFile => "project",
    }
}

/// The autosave target in `body`: numbered files when it is absent, so a file saved before the
/// choice existed keeps its other values, and `None` when it is another value.
fn autosave_to_from(body: &Map<String, Json>) -> Option<AutosaveTarget> {
    let Some(member) = body.get("autosave_to") else {
        return Some(AutosaveTarget::NumberedFiles);
    };
    [AutosaveTarget::NumberedFiles, AutosaveTarget::ProjectFile]
        .into_iter()
        .find(|target| member.as_str() == Some(target_id(*target)))
}

/// The cap on numbered autosaves in `body`: none when it is absent or null, and `None` when it
/// is not a whole number from 1.
fn autosave_keep_from(body: &Map<String, Json>) -> Option<Option<u32>> {
    match body.get("autosave_keep") {
        None | Some(Json::Null) => Some(None),
        Some(member) => {
            let keep = u32::try_from(member.as_u64()?).ok()?;
            (keep > 0).then_some(Some(keep))
        }
    }
}

/// The interval in minutes in the field `field` of `body`: `default` when it is absent, and
/// `None` when it is not a whole number from 1 to 1440.
fn minutes_from(body: &Map<String, Json>, field: &str, default: u32) -> Option<u32> {
    let Some(member) = body.get(field) else {
        return Some(default);
    };
    let minutes = u32::try_from(member.as_u64()?).ok()?;
    INTERVAL_MINUTES_RANGE.contains(&minutes).then_some(minutes)
}

/// The preferences in the body of a settings file.
///
/// A field with a value outside its set is an error that names the field. So is a field that is
/// absent, unless its reader gives a default for a file saved before the field existed.
pub(crate) fn from_json(body: &Map<String, Json>) -> Result<Preferences, String> {
    let refused = |field: &str| format!("the `{field}` field is absent or not a value it allows");
    let language = body.get("language").and_then(Json::as_str);
    Ok(Preferences {
        theme: theme_from(body).ok_or_else(|| refused("theme"))?,
        language: language.ok_or_else(|| refused("language"))?.to_owned(),
        units: units_from(body).ok_or_else(|| refused("units"))?,
        keymap: keymap_from(body).ok_or_else(|| refused("keymap"))?,
        navigation: navigation_from(body).ok_or_else(|| refused("navigation"))?,
        resume_simulation: resume_simulation_from(body)
            .ok_or_else(|| refused("resume_simulation"))?,
        simulation_mode: simulation_mode_from(body).ok_or_else(|| refused("simulation_mode"))?,
        remote: remote_from(body).ok_or_else(|| refused("remote"))?,
        frame_rate_cap: frame_rate_cap_from(body).ok_or_else(|| refused("frame_rate_cap"))?,
        cloth_solver: cloth_solver_from(body).ok_or_else(|| refused("cloth_solver"))?,
        autosave_minutes: minutes_from(body, "autosave_minutes", DEFAULT_AUTOSAVE_MINUTES)
            .ok_or_else(|| refused("autosave_minutes"))?,
        autosave_to: autosave_to_from(body).ok_or_else(|| refused("autosave_to"))?,
        autosave_keep: autosave_keep_from(body).ok_or_else(|| refused("autosave_keep"))?,
        crash_copy_minutes: minutes_from(body, "crash_copy_minutes", DEFAULT_CRASH_COPY_MINUTES)
            .ok_or_else(|| refused("crash_copy_minutes"))?,
    })
}
