// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the string catalogue: key coverage, language switching, placeholders and fallbacks.

use std::collections::BTreeSet;

use glam::{DVec2, DVec3};
use seamwright_cmd::builtin::builtin_registry;
use seamwright_cmd::{CommandDef, CommandId, MessageDef, Mod, Registrar, Registry, RegistryError};
use seamwright_doc::{
    Blob, ChoiceOption, KindId, KindSchema, Message, Namespace, ObjectId, ParamDef, ParamName,
    ParamSchema, ParamType, QualifiedName, Unit, Value,
};

use super::*;
use crate::canvas::CanvasShared;
use crate::fixtures::{Shell, kind_grouped};
use seamwright_sim::{ClothSolverRegistry, SimControl};

use crate::shell_mod::{CMD_TOGGLE_PANEL_PREFIX, ShellBus, assemble_registry};
use crate::view3d::View3dShared;
use crate::{AngleUnit, LengthUnit};

/// The built-in tables with English active.
fn english() -> Strings {
    Strings::new(builtin_tables().unwrap(), "en").unwrap()
}

/// The registry the program starts with: the built-in mods and the shell mod.
fn program_registry() -> Registry {
    assemble_registry(
        &[],
        &ShellBus::default(),
        &CanvasShared::default(),
        &View3dShared::default(),
        &SimControl::new(),
    )
    .unwrap()
    .0
}

/// The keys of the top bar dropdowns of the interface registry the program starts with.
fn bar_keys() -> Vec<String> {
    let shell = Shell::start();
    let names = shell.app().ui_registry().bar_dropdown_names();
    names.iter().map(|name| format!("bar.{name}")).collect()
}

/// The keys of the property buttons of the interface registry the program starts with.
fn button_keys() -> Vec<String> {
    let shell = Shell::start();
    let details = shell.app().ui_registry().details_by_kind().values();
    let commands = details.flat_map(|details| &details.commands);
    commands
        .map(|command| format!("button.{command}"))
        .collect()
}

/// The table in `json`.
fn table(json: &str) -> StringTable {
    StringTable::parse(json).unwrap()
}

/// The keys of the parameters of `params`, and of their choice options, for the owner `id` of
/// the sort `owner`.
fn schema_keys(owner: &str, id: &str, params: &ParamSchema) -> Vec<String> {
    let mut keys: Vec<String> = params
        .groups()
        .iter()
        .map(|group| format!("property.{}", group.id))
        .collect();
    for def in params.defs() {
        let name = def.name.as_str();
        keys.push(format!("param.{owner}.{id}.{name}"));
        if !def.tip.is_empty() {
            keys.push(format!("tip.param.{owner}.{id}.{name}"));
        }
        if let ParamType::Choice { options } = &def.ty {
            let option_key = |o: &ChoiceOption| format!("choice.{owner}.{id}.{name}.{}", o.id);
            keys.extend(options.iter().map(option_key));
            let tipped = options.iter().filter(|o| !o.tip.is_empty());
            keys.extend(tipped.map(|o| format!("tip.{}", option_key(o))));
        }
    }
    keys
}

/// Every catalogue key the items of `registry` derive. A show-or-hide command derives none:
/// its name is the fixed toggle string filled with the panel's name.
fn registry_keys(registry: &Registry) -> Vec<String> {
    let mut keys = Vec::new();
    let is_toggle = |id: &CommandId| id.to_string().starts_with(CMD_TOGGLE_PANEL_PREFIX);
    for command in registry.commands().filter(|c| !is_toggle(&c.id)) {
        keys.push(format!("command.{}", command.id));
        if !command.tip.is_empty() {
            keys.push(format!("tip.command.{}", command.id));
        }
        keys.extend(schema_keys(
            "command",
            &command.id.to_string(),
            &command.params,
        ));
    }
    for tool in registry.tools() {
        keys.push(format!("tool.{}", tool.id));
        if !tool.tip.is_empty() {
            keys.push(format!("tip.tool.{}", tool.id));
        }
        keys.extend(schema_keys("tool", &tool.id.to_string(), &tool.options));
        keys.extend(schema_keys("tool", &tool.id.to_string(), &tool.values));
    }
    keys.extend(registry.panels().map(|p| format!("panel.{}", p.id)));
    let tipped = registry.panels().filter(|p| !p.tip.is_empty());
    keys.extend(tipped.map(|p| format!("tip.panel.{}", p.id)));
    for kind in registry.catalog().kinds() {
        keys.push(format!("kind.{}", kind.id));
        keys.extend(schema_keys("kind", &kind.id.to_string(), &kind.params));
    }
    keys.extend(registry.formats().map(|f| format!("format.{}", f.id)));
    keys.extend(
        registry
            .namespaces()
            .map(|n| format!("namespace.{}", n.as_str())),
    );
    for message in registry.messages() {
        let key = message.key.to_string();
        let is_command = CommandId::parse(&key).is_ok_and(|id| registry.command(&id).is_some());
        if !is_command {
            keys.push(format!("message.{key}"));
        }
    }
    keys
}

/// The keys a table may hold for the tooltips of prompts. A prompt's tooltip lives in the
/// table alone, so a table need not hold one for each message.
fn message_tip_keys(registry: &Registry) -> Vec<String> {
    let messages = registry.messages();
    messages
        .map(|message| format!("tip.message.{}", message.key))
        .collect()
}

/// The keys of the built-in cloth solvers' names.
fn solver_keys() -> Vec<String> {
    let solvers = ClothSolverRegistry::builtin();
    let ids = solvers.solvers().map(|def| format!("solver.{}", def.id));
    ids.collect()
}

/// A mod no table has a line for: one kind with a length and a choice, and one command.
struct LoneMod;

impl Mod for LoneMod {
    fn namespace(&self) -> &str {
        "lone"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        let size = ParamDef {
            name: ParamName::new("size").unwrap(),
            label: "Size".into(),
            tip: String::new(),
            ty: ParamType::Number {
                unit: Unit::Millimetre,
                min: 0.0,
                max: 10.0,
            },
            default: Some(Value::mm(1.0)),
        };
        let dark = ChoiceOption {
            id: "dark".into(),
            label: "Dark".into(),
            tip: String::new(),
        };
        let shade = ParamDef {
            name: ParamName::new("shade").unwrap(),
            label: "Shade".into(),
            tip: String::new(),
            ty: ParamType::Choice {
                options: vec![dark],
            },
            default: Some(Value::Choice("dark".into())),
        };
        let lone_thing = KindId::parse("lone.thing").unwrap();
        registrar.kind(KindSchema {
            id: lone_thing.clone(),
            label: "Thing".into(),
            params: kind_grouped(
                ParamSchema::new(vec![size, shade]).unwrap(),
                &lone_thing,
                "Thing",
            ),
        })?;
        let wave = CommandId::parse("lone.wave").unwrap();
        registrar.command(CommandDef::new(wave, "Wave", |_context, _params| Ok(())))
    }
}

/// A mod with one command and messages whose English holds placeholders.
struct SayMod;

impl Mod for SayMod {
    fn namespace(&self) -> &str {
        "say"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let wave = CommandId::parse("say.wave").unwrap();
        registrar.command(CommandDef::new(wave, "Wave", |_context, _params| Ok(())))?;
        let message =
            |key: &str, english: &str| MessageDef::new(QualifiedName::parse(key).unwrap(), english);
        registrar.message(message(
            "say.sized",
            "Width {width} at {at}, {count} times, closed {closed}",
        ))?;
        registrar.message(message("say.plain", "Nothing to fill: {missing}"))?;
        registrar.message(message("say.one", "{value}"))
    }
}

/// The registry of `SayMod` alone.
fn say_registry() -> Registry {
    Registry::from_mods([&SayMod as &dyn Mod]).unwrap()
}

/// The message with the key `key` and no arguments.
fn say(key: &str) -> Message {
    Message::parse(key).unwrap()
}

/// A message's template is the registered English, and its arguments are shown in the display
/// units. A placeholder with no argument stays, and an unregistered key shows as the key.
#[test]
fn messages_use_the_registered_english_and_fill_arguments_in_display_units() {
    let s = english();
    let registry = say_registry();
    let cm = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    let m = say("say.sized")
        .with_arg(ParamName::new("width").unwrap(), Value::mm(25.0))
        .with_arg(
            ParamName::new("at").unwrap(),
            Value::Point(DVec2::new(10.0, 20.0)),
        )
        .with_arg(ParamName::new("count").unwrap(), Value::Int(3))
        .with_arg(ParamName::new("closed").unwrap(), Value::Bool(true));
    assert_eq!(
        s.message(&registry, &m, &cm),
        "Width 2.500 cm at 1.000 cm, 2.000 cm, 3 times, closed Yes"
    );
    assert_eq!(
        s.message(&registry, &say("say.plain"), &cm),
        "Nothing to fill: {missing}"
    );
    assert_eq!(s.message(&registry, &say("say.absent"), &cm), "say.absent");
}

/// A 3D point and a rotation are shown as three numbers in the display units.
#[test]
fn a_message_formats_point3_and_rotation_arguments_in_display_units() {
    let s = english();
    let registry = say_registry();
    let units = DisplayUnits {
        length: LengthUnit::Centimetre,
        angle: AngleUnit::Degree,
    };
    let shown = |value: Value| {
        let message = say("say.one").with_arg(ParamName::new("value").unwrap(), value);
        s.message(&registry, &message, &units)
    };
    assert_eq!(
        shown(Value::Point3(DVec3::new(10.0, 20.0, 30.0))),
        "1.000 cm, 2.000 cm, 3.000 cm"
    );
    assert_eq!(
        shown(Value::Rotation(DVec3::new(
            std::f64::consts::FRAC_PI_2,
            0.0,
            0.0
        ))),
        "90.00 °, 0.00 °, 0.00 °"
    );
}

/// Each kind of argument value has its own text.
#[test]
fn every_kind_of_argument_has_a_text() {
    let s = english();
    let registry = say_registry();
    let units = DisplayUnits::default();
    let shown = |value: Value| {
        let message = say("say.one").with_arg(ParamName::new("value").unwrap(), value);
        s.message(&registry, &message, &units)
    };
    let id = |raw| ObjectId::from_raw(raw).unwrap();
    assert_eq!(shown(Value::Bool(false)), "No");
    assert_eq!(shown(Value::Int(-4)), "-4");
    assert_eq!(shown(Value::rad(std::f64::consts::PI)), "180.00 °");
    assert_eq!(shown(Value::number(0.25)), "0.250");
    assert_eq!(shown(Value::Text("hem {value}".into())), "hem {value}");
    assert_eq!(shown(Value::Choice("dark".into())), "dark");
    assert_eq!(shown(Value::Ref(Some(id(7)))), "#7");
    assert_eq!(shown(Value::Ref(None)), "None");
    assert_eq!(shown(Value::RefList(vec![id(1), id(2)])), "2 items");
    assert_eq!(shown(Value::Blob(Blob::new(vec![0; 5]))), "5 bytes");
    let path = std::path::Path::new("patterns").join("skirt.seamwright");
    assert_eq!(shown(Value::Path(path.clone())), path.display().to_string());
}

/// A message whose key is a registered command reads the command's name, in the active
/// language; another message reads its own line of the active language.
#[test]
fn a_message_keyed_by_a_command_reads_the_command_label() {
    let mut tables = builtin_tables().unwrap();
    tables.push(table(
        r#"{"language":"xx","name":"Test language","strings":{"command.say.wave":"Xwave","message.say.plain":"Xplain"}}"#,
    ));
    let mut s = Strings::new(tables, "en").unwrap();
    let registry = say_registry();
    let units = DisplayUnits::default();
    assert_eq!(s.message(&registry, &say("say.wave"), &units), "Wave");
    assert!(s.set_language("xx"));
    assert_eq!(s.message(&registry, &say("say.wave"), &units), "Xwave");
    assert_eq!(s.message(&registry, &say("say.plain"), &units), "Xplain");
}

/// Each built-in table has a line for each fixed interface string.
#[test]
fn every_text_key_exists_in_every_table() {
    for t in builtin_tables().unwrap() {
        for text in Text::ALL {
            assert!(
                t.get(text.key()).is_some(),
                "{} lacks {}",
                t.language(),
                text.key()
            );
        }
    }
}

/// Each built-in table has a line for each name the built-in registry holds.
#[test]
fn every_builtin_registry_name_has_a_key_in_every_table() {
    let registry = program_registry();
    for t in builtin_tables().unwrap() {
        let keys = registry_keys(&registry).into_iter().chain(bar_keys());
        for key in keys.chain(solver_keys()) {
            assert!(t.get(&key).is_some(), "{} lacks {key}", t.language());
        }
    }
}

/// Every key a fixed string or the built-in registry uses.
fn used_keys() -> BTreeSet<String> {
    let registry = program_registry();
    Text::ALL
        .iter()
        .map(|t| t.key().to_string())
        .chain(registry_keys(&registry))
        .chain(message_tip_keys(&registry))
        .chain(bar_keys())
        .chain(button_keys())
        .chain(solver_keys())
        .collect()
}

/// The English table.
fn english_table() -> StringTable {
    builtin_tables()
        .unwrap()
        .into_iter()
        .find(|t| t.language() == "en")
        .unwrap()
}

/// Each tooltip key of the English table is that of an item that exists, and the table holds
/// tooltips for commands, parameters, choices and prompts.
#[test]
fn every_tip_key_belongs_to_an_item_that_exists() {
    let used = used_keys();
    let en = english_table();
    for sort in ["command", "param", "choice", "message"] {
        let prefix = format!("tip.{sort}.");
        let keys: Vec<&str> = en.keys().filter(|k| k.starts_with(&prefix)).collect();
        assert!(!keys.is_empty(), "no {prefix} line");
        for key in keys {
            assert!(used.contains(key), "{key}");
        }
    }
}

/// The English table holds no line that neither a fixed string nor the built-in registry uses.
#[test]
fn the_english_table_has_no_unused_keys() {
    let used = used_keys();
    let en = english_table();
    let unused: Vec<&str> = en.keys().filter(|k| !used.contains(*k)).collect();
    assert!(unused.is_empty(), "{unused:?}");
}

/// The keys of the fixed strings differ from each other and are dotted lower-case names.
#[test]
fn text_keys_are_distinct_dotted_names() {
    let keys: BTreeSet<&str> = Text::ALL.iter().map(|t| t.key()).collect();
    assert_eq!(keys.len(), Text::ALL.len());
    for key in keys {
        let parts: Vec<&str> = key.split('.').collect();
        assert!(parts.len() >= 2, "{key}");
        for part in parts {
            assert!(part.starts_with(|c: char| c.is_ascii_lowercase()), "{key}");
            assert!(
                part.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{key}"
            );
        }
    }
}

/// A language switch shows in the next lookup, and a key the language lacks comes from English.
#[test]
fn switching_language_applies_to_the_next_lookup_and_falls_back_to_english() {
    let mut tables = builtin_tables().unwrap();
    tables.push(table(
        r#"{"language":"xx","name":"Test language","strings":{"app.title":"Xapp"}}"#,
    ));
    let mut s = Strings::new(tables, "en").unwrap();
    assert_eq!(s.text(Text::AppTitle), "Seamwright");
    assert!(s.set_language("xx"));
    assert_eq!(s.text(Text::AppTitle), "Xapp");
    assert_eq!(s.text(Text::DocumentUntitled), "Untitled");
    assert!(!s.set_language("zz"));
    assert_eq!(s.language(), "xx");
    assert_eq!(
        s.languages(),
        [
            ("en".to_string(), "English".to_string()),
            ("xx".to_string(), "Test language".to_string())
        ]
    );
}

/// A placeholder takes its argument once; an argument's own braces and an unfilled placeholder
/// stay as written.
#[test]
fn format_fills_named_placeholders_once() {
    let s = english();
    assert_eq!(
        s.format(Text::DocumentModified, &[("title", "Skirt")]),
        "Skirt (modified)"
    );
    assert_eq!(
        s.format(Text::DocumentModified, &[("title", "{title}")]),
        "{title} (modified)"
    );
    assert_eq!(s.format(Text::DocumentModified, &[]), "{title} (modified)");
}

/// A property's name comes from its `property.<id>` line, else from the group's own label.
#[test]
fn property_label_reads_its_key_and_falls_back_to_the_english_label() {
    let s = english();
    let group = |id: &str, label: &str| ParamGroup {
        id: QualifiedName::parse(id).unwrap(),
        label: label.into(),
        params: vec![ParamName::new("locked").unwrap()],
    };
    assert_eq!(s.property_label(&group("pattern.lock", "Padlock")), "Lock");
    assert_eq!(
        s.property_label(&group("nowhere.thing", "Own label")),
        "Own label"
    );
}

/// A registry item's name comes from the table when it has a line, else from the mod's label.
#[test]
fn registry_names_use_the_table_then_the_mod_label() {
    let s = english();
    let builtin = builtin_registry().unwrap();
    assert_eq!(
        s.command_label(
            builtin
                .command(&CommandId::parse("seamwright.save").unwrap())
                .unwrap()
        ),
        "Save"
    );
    let lone = Registry::from_mods([&LoneMod as &dyn Mod]).unwrap();
    let wave = lone
        .command(&CommandId::parse("lone.wave").unwrap())
        .unwrap();
    assert_eq!(s.command_label(wave), "Wave");
    let kind = lone
        .catalog()
        .kind(&KindId::parse("lone.thing").unwrap())
        .unwrap();
    assert_eq!(s.kind_label(kind), "Thing");
    let size = kind.params.get(&ParamName::new("size").unwrap()).unwrap();
    assert_eq!(s.param_label(SchemaOwner::Kind(&kind.id), size), "Size");
    let shade = kind.params.get(&ParamName::new("shade").unwrap()).unwrap();
    let ParamType::Choice { options } = &shade.ty else {
        panic!("shade is a choice")
    };
    assert_eq!(
        s.choice_label(SchemaOwner::Kind(&kind.id), shade, &options[0]),
        "Dark"
    );
    assert_eq!(s.namespace_label(&Namespace::new("lone").unwrap()), "lone");
}

/// A fixed string with no line in any table shows as its key.
#[test]
fn a_key_missing_everywhere_shows_the_key() {
    let s = Strings::new(
        vec![table(r#"{"language":"en","name":"English","strings":{}}"#)],
        "en",
    )
    .unwrap();
    assert_eq!(s.text(Text::AppTitle), "app.title");
}

/// Invalid JSON, a wrong shape, a set without English and a language given twice are refused;
/// an unknown starting language selects English.
#[test]
fn malformed_tables_and_table_sets_are_refused() {
    assert!(matches!(
        StringTable::parse("{"),
        Err(StringsError::Json { .. })
    ));
    assert!(matches!(
        StringTable::parse("[]"),
        Err(StringsError::Shape { .. })
    ));
    assert!(matches!(
        StringTable::parse(r#"{"language":"en","name":"English"}"#),
        Err(StringsError::Shape { .. })
    ));
    assert!(matches!(
        StringTable::parse(r#"{"language":"en","name":"English","strings":{"a.b":1}}"#),
        Err(StringsError::Shape { .. })
    ));
    let xx = || table(r#"{"language":"xx","name":"X","strings":{}}"#);
    assert_eq!(
        Strings::new(vec![xx()], "xx").err(),
        Some(StringsError::MissingEnglish)
    );
    let mut twice = builtin_tables().unwrap();
    twice.extend(builtin_tables().unwrap());
    assert_eq!(
        Strings::new(twice, "en").err(),
        Some(StringsError::DuplicateLanguage("en".into()))
    );
    assert_eq!(
        Strings::new(builtin_tables().unwrap(), "zz")
            .unwrap()
            .language(),
        "en"
    );
}
