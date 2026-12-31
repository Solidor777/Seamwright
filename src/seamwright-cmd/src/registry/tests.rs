// SPDX-License-Identifier: GPL-3.0-only
//! Tests for building a registry from mods: order, lookups, namespaces, duplicates and messages.

use std::sync::Arc;

use seamwright_doc::{
    CatalogError, KindId, KindSchema, Message, Namespace, ParamDef, ParamName, ParamSchema,
    ParamType, ParamValues, native,
};

use super::*;
use crate::AfterEditFn;
use crate::fixtures::{GeoMod, cmd, qn};
use crate::{
    DockSide, PanelContent, PointerInput, Preview, Prompt, ReadFn, Tool, ToolError, ToolInput,
    ToolStep, ToolView,
};

/// A command that does nothing, with the id `id`.
fn idle(id: &str) -> CommandDef {
    CommandDef::new(cmd(id), "Idle", |_context, _params| Ok(()))
}

/// Registers the same command twice.
struct TwiceMod;

impl Mod for TwiceMod {
    fn namespace(&self) -> &str {
        "twice"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(idle("twice.a"))?;
        registrar.command(idle("twice.a"))
    }
}

/// Registers a command in another mod's namespace.
struct TrespassMod;

impl Mod for TrespassMod {
    fn namespace(&self) -> &str {
        "mine"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(idle("theirs.a"))
    }
}

/// Registers a kind before any section.
struct KindFirstMod;

impl Mod for KindFirstMod {
    fn namespace(&self) -> &str {
        "kf"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.kind(KindSchema {
            id: KindId::parse("kf.k").unwrap(),
            label: "K".into(),
            params: ParamSchema::empty(),
        })
    }
}

/// Gives a namespace that is not a valid one.
struct BadNameMod;

impl Mod for BadNameMod {
    fn namespace(&self) -> &str {
        "Bad-Name"
    }

    fn register(&self, _registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        Ok(())
    }
}

/// Registers a message in another mod's namespace.
struct ForeignMessageMod;

impl Mod for ForeignMessageMod {
    fn namespace(&self) -> &str {
        "fm"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.message(MessageDef::new(qn("other.hello"), "Hello."))
    }
}

/// Registers a command, then a message with the command's id as its key.
struct CommandThenMessageMod;

impl Mod for CommandThenMessageMod {
    fn namespace(&self) -> &str {
        "ctm"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.command(idle("ctm.go"))?;
        registrar.message(MessageDef::new(qn("ctm.go"), "Go."))
    }
}

/// Registers a message, then a command whose id is the message's key.
struct MessageThenCommandMod;

impl Mod for MessageThenCommandMod {
    fn namespace(&self) -> &str {
        "mtc"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.message(MessageDef::new(qn("mtc.go"), "Go."))?;
        registrar.command(idle("mtc.go"))
    }
}

/// A format with the id `id` and the extensions `extensions`, with a reader if `reads`.
fn format(id: &str, extensions: &[&str], reads: bool) -> FormatDef {
    FormatDef {
        id: FormatId::parse(id).unwrap(),
        label: "Format".into(),
        extensions: extensions.iter().map(|&text| text.to_owned()).collect(),
        reader: reads.then(|| -> ReadFn { Arc::new(native::read) }),
        writer: None,
    }
}

/// Registers a format with no extensions.
struct NoExtensionFormatMod;

impl Mod for NoExtensionFormatMod {
    fn namespace(&self) -> &str {
        "noext"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.format(format("noext.f", &[], true))
    }
}

/// Registers a format whose extension starts with a dot.
struct DottedExtensionFormatMod;

impl Mod for DottedExtensionFormatMod {
    fn namespace(&self) -> &str {
        "dotted"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.format(format("dotted.f", &[".geo"], true))
    }
}

/// Registers a format with neither a reader nor a writer.
struct NoCodecFormatMod;

impl Mod for NoCodecFormatMod {
    fn namespace(&self) -> &str {
        "nocodec"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.format(format("nocodec.f", &["geo"], false))
    }
}

/// Registers a panel that docks in the centre.
struct CentreMod;

impl Mod for CentreMod {
    fn namespace(&self) -> &str {
        "centre"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        registrar.panel(PanelDef {
            id: PanelId::parse("centre.view").unwrap(),
            label: "View".into(),
            tip: String::new(),
            default_dock: DockSide::Center,
            build: Arc::new(|_session| PanelContent { items: vec![] }),
        })
    }
}

/// A panel's default dock side can be the centre.
#[test]
fn a_panel_can_dock_in_the_centre() {
    let registry = Registry::from_mods([&CentreMod as &dyn Mod]).unwrap();
    let panel = registry
        .panel(&PanelId::parse("centre.view").unwrap())
        .unwrap();
    assert_eq!(panel.default_dock, DockSide::Center);
}

/// A path's format is found by its extension in any letter case, for the direction asked.
#[test]
fn format_lookup_ignores_extension_case_and_respects_direction() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let path = Path::new("drafts").join("front.GEOTXT");
    assert_eq!(
        registry
            .format_for_path(&path, FormatDirection::Read)
            .map(|f| f.id.to_string()),
        Some("geo.read_only".to_owned())
    );
    assert!(
        registry
            .format_for_path(&path, FormatDirection::Write)
            .is_none()
    );
    assert!(
        registry
            .format_for_path(Path::new("front"), FormatDirection::Read)
            .is_none()
    );
}

/// A format with no extension, a bad extension, or no reader and writer is refused.
#[test]
fn invalid_format_definitions_are_rejected() {
    assert!(matches!(
        Registry::from_mods([&NoExtensionFormatMod as &dyn Mod]),
        Err(RegistryError::InvalidFormat {
            reason: "no_extensions",
            ..
        })
    ));
    assert!(matches!(
        Registry::from_mods([&DottedExtensionFormatMod as &dyn Mod]),
        Err(RegistryError::InvalidFormat {
            reason: "invalid_extension",
            ..
        })
    ));
    assert!(matches!(
        Registry::from_mods([&NoCodecFormatMod as &dyn Mod]),
        Err(RegistryError::InvalidFormat {
            reason: "no_codec",
            ..
        })
    ));
}

/// Commands keep their registration order and are found by id.
#[test]
fn mods_register_in_order_and_resolve_by_id() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    let ids: Vec<String> = registry.commands().map(|c| c.id.to_string()).collect();
    assert_eq!(
        ids,
        [
            "geo.add_note",
            "geo.add_two_notes",
            "geo.fail_after_insert",
            "geo.never",
            "geo.set_text",
            "geo.add_segment",
            "geo.add_marker",
            "geo.add_marker_and_select",
            "geo.add_marker_select_and_fail",
            "geo.add_marker_and_copy",
            "geo.copy_a_marker_and_fail",
            "geo.move_marker"
        ]
    );
    assert_eq!(
        registry
            .command(&cmd("geo.add_note"))
            .map(|c| c.label.as_str()),
        Some("Add note")
    );
    assert_eq!(
        registry
            .namespaces()
            .map(Namespace::as_str)
            .collect::<Vec<_>>(),
        ["geo"]
    );
    assert!(
        registry
            .catalog()
            .kind(&KindId::parse("geo.note").unwrap())
            .is_some()
    );
}

/// A mod added twice, and a command registered twice, are refused.
#[test]
fn duplicate_mods_and_ids_are_rejected() {
    assert_eq!(
        Registry::from_mods([&GeoMod as &dyn Mod, &GeoMod]).err(),
        Some(RegistryError::DuplicateMod(Namespace::new("geo").unwrap()))
    );
    assert!(matches!(
        Registry::from_mods([&TwiceMod as &dyn Mod]),
        Err(RegistryError::Duplicate {
            what: "command",
            ..
        })
    ));
}

/// An id outside the registering mod's namespace is refused.
#[test]
fn a_mod_cannot_register_outside_its_namespace() {
    assert!(matches!(
        Registry::from_mods([&TrespassMod as &dyn Mod]),
        Err(RegistryError::OutsideNamespace { .. })
    ));
}

/// A kind with no section, and a mod with an invalid namespace, are refused.
#[test]
fn a_kind_needs_its_section_first_and_a_bad_namespace_is_refused() {
    assert!(matches!(
        Registry::from_mods([&KindFirstMod as &dyn Mod]),
        Err(RegistryError::Catalog(CatalogError::SectionMissing(_)))
    ));
    assert!(matches!(
        Registry::from_mods([&BadNameMod as &dyn Mod]),
        Err(RegistryError::InvalidNamespace { .. })
    ));
}

/// Registered messages are found by key, and each command's label is a message.
#[test]
fn messages_carry_english_text_and_every_command_label_is_one() {
    let registry = Registry::from_mods([&GeoMod as &dyn Mod]).unwrap();
    assert_eq!(
        registry
            .message(&qn("geo.refused"))
            .map(|m| m.english.as_str()),
        Some("The note was refused.")
    );
    assert_eq!(
        registry
            .message(&qn("geo.add_note"))
            .map(|m| m.english.as_str()),
        Some("Add note")
    );
    assert!(registry.message(&qn("geo.absent")).is_none());
    assert!(registry.messages().any(|m| m.key == qn("geo.set_text")));
}

/// A message key lies in the mod's namespace and is shared with no command, in either order.
#[test]
fn a_message_must_be_in_the_mod_namespace_and_unique_beside_commands() {
    assert!(matches!(
        Registry::from_mods([&ForeignMessageMod as &dyn Mod]),
        Err(RegistryError::OutsideNamespace { .. })
    ));
    assert!(matches!(
        Registry::from_mods([&CommandThenMessageMod as &dyn Mod]),
        Err(RegistryError::Duplicate {
            what: "message",
            ..
        })
    ));
    assert!(matches!(
        Registry::from_mods([&MessageThenCommandMod as &dyn Mod]),
        Err(RegistryError::Duplicate {
            what: "message",
            ..
        })
    ));
}

/// A tool that never does anything.
struct IdleTool;

impl Tool for IdleTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: Message::parse("ug.pick").unwrap(),
            accepts: Vec::new(),
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
        Ok(ToolStep::Finish(ParamValues::new()))
    }
}

/// A schema of one bool parameter and no groups.
fn one_param() -> ParamSchema {
    ParamSchema::new(vec![ParamDef {
        name: ParamName::new("flag").unwrap(),
        label: "Flag".into(),
        tip: String::new(),
        ty: ParamType::Bool,
        default: None,
    }])
    .unwrap()
}

/// Registers one kind, command or tool, named by `what`, whose schema has a parameter. The schema
/// is grouped when `grouped` is true.
struct SchemaMod {
    what: &'static str,
    grouped: bool,
}

impl Mod for SchemaMod {
    fn namespace(&self) -> &str {
        "ug"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        let schema = if self.grouped {
            one_param().grouped_as_options()
        } else {
            one_param()
        };
        match self.what {
            "kind" => {
                registrar.section(1, None)?;
                registrar.kind(KindSchema {
                    id: KindId::parse("ug.thing").unwrap(),
                    label: "Thing".into(),
                    params: schema,
                })
            }
            "command" => registrar
                .command(CommandDef::new(cmd("ug.act"), "Act", |_, _| Ok(())).with_params(schema)),
            _ => {
                registrar.command(idle("ug.act"))?;
                registrar.tool(ToolDef {
                    id: ToolId::parse("ug.tool").unwrap(),
                    label: "Tool".into(),
                    default_shortcut: None,
                    options: schema,
                    values: ParamSchema::empty(),
                    places_at_pointer: false,
                    tip: String::new(),
                    escape_steps_back: false,
                    finishes_without_click: |_| false,
                    command: cmd("ug.act"),
                    create: Arc::new(|_options| Box::new(IdleTool)),
                })
            }
        }
    }
}

/// A kind, command or tool whose schema has parameters and no groups is refused, and is accepted
/// once grouped.
#[test]
fn a_kind_command_or_tool_with_ungrouped_parameters_is_refused() {
    for (what, id) in [
        ("kind", "ug.thing"),
        ("command", "ug.act"),
        ("tool", "ug.tool"),
    ] {
        let ungrouped = SchemaMod {
            what,
            grouped: false,
        };
        assert_eq!(
            Registry::from_mods([&ungrouped as &dyn Mod]).unwrap_err(),
            RegistryError::UngroupedParams { id: id.into() },
            "{what}"
        );
        let grouped = SchemaMod {
            what,
            grouped: true,
        };
        assert!(
            Registry::from_mods([&grouped as &dyn Mod]).is_ok(),
            "{what}"
        );
    }
}

/// Every kind, command and tool schema of the built-in registry that has parameters has groups.
#[test]
fn the_built_in_registry_has_groups_on_every_schema_with_parameters() {
    let registry = crate::builtin::builtin_registry().unwrap();
    let grouped = |schema: &ParamSchema| schema.defs().is_empty() || !schema.groups().is_empty();
    assert!(registry.commands().all(|c| grouped(&c.params)));
    assert!(registry.catalog().kinds().all(|k| grouped(&k.params)));
    assert!(
        registry
            .tools()
            .all(|t| grouped(&t.options) && grouped(&t.values))
    );
}

/// Registers the kind `t.a` and, in order, the delete rules for the kind lists given.
struct RuleMod {
    /// The kinds of each rule to register, as ids.
    rules: Vec<Vec<&'static str>>,
    /// The kinds to register before the rules, as ids.
    kinds: Vec<&'static str>,
}

impl Mod for RuleMod {
    fn namespace(&self) -> &str {
        "t"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.section(1, None)?;
        for id in &self.kinds {
            registrar.kind(KindSchema {
                id: KindId::parse(id).unwrap(),
                label: (*id).to_owned(),
                params: ParamSchema::empty(),
            })?;
        }
        for rule in &self.rules {
            let kinds = rule.iter().map(|id| KindId::parse(id).unwrap()).collect();
            registrar.delete_rule(DeleteRule::new(kinds, |_tx, _objects, _params| Ok(())))?;
        }
        Ok(())
    }
}

/// One rule serves each of its kinds.
#[test]
fn a_delete_rule_is_found_by_each_of_its_kinds() {
    let rule_mod = RuleMod {
        rules: vec![vec!["t.a", "t.b"]],
        kinds: vec!["t.a", "t.b"],
    };
    let registry = Registry::from_mods([&rule_mod as &dyn Mod]).unwrap();
    let a = registry
        .delete_rule(&KindId::parse("t.a").unwrap())
        .unwrap();
    let b = registry
        .delete_rule(&KindId::parse("t.b").unwrap())
        .unwrap();
    assert!(std::ptr::eq(a, b));
    assert_eq!(registry.delete_rules().count(), 1);
}

/// A rule for another namespace, an unregistered kind or a kind that has a rule is refused.
#[test]
fn a_delete_rule_for_another_namespace_an_unknown_kind_or_a_ruled_kind_is_refused() {
    let error = |rules: Vec<Vec<&'static str>>| {
        let rule_mod = RuleMod {
            rules,
            kinds: vec!["t.a"],
        };
        Registry::from_mods([&rule_mod as &dyn Mod]).unwrap_err()
    };
    assert!(matches!(
        error(vec![vec!["other.k"]]),
        RegistryError::OutsideNamespace { .. }
    ));
    assert_eq!(
        error(vec![vec!["t.missing"]]),
        RegistryError::UnknownKind(KindId::parse("t.missing").unwrap())
    );
    assert_eq!(
        error(vec![vec!["t.a"], vec!["t.a"]]),
        RegistryError::Duplicate {
            what: "delete rule",
            id: "t.a".to_owned()
        }
    );
}

/// A mod that registers the after-edit rules it is given.
struct AfterEditMod {
    /// The mod's namespace.
    namespace: &'static str,
    /// The rules, in registration order.
    rules: Vec<AfterEditFn>,
}

impl Mod for AfterEditMod {
    fn namespace(&self) -> &str {
        self.namespace
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        for rule in &self.rules {
            registrar.after_edit(Arc::clone(rule));
        }
        Ok(())
    }
}

/// Rules come back in the order they were registered, across mods.
#[test]
fn after_edit_rules_are_listed_in_registration_order() {
    let rule = || -> AfterEditFn { Arc::new(|_tx| Ok(())) };
    let (a, b, c) = (rule(), rule(), rule());
    let first = AfterEditMod {
        namespace: "first",
        rules: vec![Arc::clone(&a), Arc::clone(&b)],
    };
    let second = AfterEditMod {
        namespace: "second",
        rules: vec![Arc::clone(&c)],
    };
    let registry = Registry::from_mods([&first as &dyn Mod, &second]).unwrap();
    let listed: Vec<&AfterEditFn> = registry.after_edit_rules().collect();
    assert_eq!(listed.len(), 3);
    for (listed, expected) in listed.into_iter().zip([&a, &b, &c]) {
        assert!(Arc::ptr_eq(listed, expected));
    }
}
