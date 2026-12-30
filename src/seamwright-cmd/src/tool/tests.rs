// SPDX-License-Identifier: GPL-3.0-only
//! Tests for interactive tools: prompts, previews, input checks, finishing and cancelling.

use std::sync::Arc;

use seamwright_doc::{ParamSchema, SchemaError, Value};

use super::*;
use crate::fixtures::{GeoMod, cmd, geo_session, msg, pn};
use crate::{Mod, Registrar, Registry, RegistryError, Session};

/// The id of the fixture's segment tool.
fn segment_tool() -> ToolId {
    ToolId::parse("geo.segment").unwrap()
}

/// A tool that never asks for anything.
struct IdleTool;

impl Tool for IdleTool {
    fn prompt(&self) -> Prompt {
        Prompt {
            message: msg("orphan.idle"),
            accepts: Vec::new(),
        }
    }

    fn preview(&self, _view: &ToolView<'_>, _pointer: &PointerInput) -> Preview {
        Preview::default()
    }

    fn input(&mut self, _view: &ToolView<'_>, _input: ToolInput) -> Result<ToolStep, ToolError> {
        Ok(ToolStep::Continue)
    }
}

/// Registers a tool whose command no mod registers.
struct OrphanToolMod;

impl Mod for OrphanToolMod {
    fn namespace(&self) -> &str {
        "orphan"
    }

    fn register(&self, registrar: &mut Registrar<'_>) -> Result<(), RegistryError> {
        registrar.tool(ToolDef {
            id: ToolId::parse("orphan.t").unwrap(),
            label: "Orphan".into(),
            default_shortcut: None,
            options: ParamSchema::empty(),
            values: ParamSchema::empty(),
            places_at_pointer: false,
            tip: String::new(),
            escape_steps_back: false,
            finishes_without_click: |_| false,
            command: cmd("orphan.none"),
            create: Arc::new(|_options| Box::new(IdleTool)),
        })
    }
}

/// A tool prompts for its picks in order, previews from the cursor, and ends in one undo step.
#[test]
fn tool_asks_for_picks_in_order_and_issues_one_command() {
    let mut s = geo_session();
    let original = s.active_document().unwrap().editor().document().clone();
    s.start_tool(&segment_tool(), &ParamValues::new()).unwrap();
    assert_eq!(s.active_tool(), Some(&segment_tool()));
    assert_eq!(
        s.tool_prompt().map(|p| p.message),
        Some(msg("geo.pick_start"))
    );
    assert_eq!(
        s.tool_preview(&PointerInput::click(DVec2::new(1.0, 1.0), 0.5))
            .map(|p| p.shapes.len()),
        Some(0)
    );
    assert_eq!(
        s.tool_input(ToolInput::Point(DVec2::new(0.0, 0.0))),
        Ok(ToolProgress::Continue)
    );
    assert_eq!(
        s.tool_prompt().map(|p| p.message),
        Some(msg("geo.pick_end"))
    );
    assert_eq!(
        s.tool_preview(&PointerInput::click(DVec2::new(5.0, 0.0), 0.5))
            .map(|p| p.shapes),
        Some(vec![PreviewShape::Polyline {
            points: vec![DVec2::ZERO, DVec2::new(5.0, 0.0)],
            closed: false
        }])
    );
    assert_eq!(
        s.tool_input(ToolInput::Point(DVec2::new(10.0, 0.0))),
        Ok(ToolProgress::Finished)
    );
    assert_eq!(s.active_tool(), None);
    let editor = s.active_document().unwrap().editor();
    assert_eq!(editor.document().len(), 1);
    assert_eq!(editor.history().undo_len(), 1);
    assert_eq!(editor.history().undo_label(), Some(&msg("geo.add_segment")));
    s.active_document_mut()
        .unwrap()
        .editor_mut()
        .undo()
        .unwrap();
    assert_eq!(
        s.active_document().unwrap().editor().document().content(),
        original.content()
    );
}

/// Input the prompt does not accept is refused, and the tool stays where it was.
#[test]
fn wrong_input_is_refused_and_the_tool_keeps_its_state() {
    let mut s = geo_session();
    s.start_tool(&segment_tool(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    assert_eq!(
        s.tool_input(ToolInput::Confirm),
        Err(ToolError::UnexpectedInput)
    );
    let named = ToolInput::Value {
        name: pn("closed"),
        value: Value::Bool(true),
    };
    assert_eq!(s.tool_input(named), Err(ToolError::UnexpectedInput));
    assert_eq!(
        s.tool_prompt().map(|p| p.message),
        Some(msg("geo.pick_end"))
    );
}

/// Cancelling ends the tool and leaves the document as it was.
#[test]
fn cancel_ends_the_tool_without_changes() {
    let mut s = geo_session();
    s.start_tool(&segment_tool(), &ParamValues::new()).unwrap();
    s.tool_input(ToolInput::Point(DVec2::ZERO)).unwrap();
    assert!(s.cancel_tool());
    assert!(!s.cancel_tool());
    assert_eq!(
        s.tool_input(ToolInput::Point(DVec2::ZERO)),
        Err(ToolError::NoActiveTool)
    );
    assert!(s.tool_prompt().is_none());
    assert!(
        s.tool_preview(&PointerInput::click(DVec2::ZERO, 0.5))
            .is_none()
    );
    assert!(s.active_document().unwrap().editor().document().is_empty());
}

/// Starting needs options that fit the schema, a known tool and an active document.
#[test]
fn starting_checks_options_document_and_id() {
    let mut s = geo_session();
    let tool = segment_tool();
    let bad = ParamValues::from([(pn("closed"), Value::Int(1))]);
    assert!(matches!(
        s.start_tool(&tool, &bad),
        Err(ToolError::Options(SchemaError::TypeMismatch { .. }))
    ));
    assert_eq!(
        s.start_tool(&ToolId::parse("geo.nothing").unwrap(), &ParamValues::new()),
        Err(ToolError::UnknownTool(
            ToolId::parse("geo.nothing").unwrap()
        ))
    );
    let mut empty = Session::new(Arc::new(
        Registry::from_mods([&GeoMod as &dyn Mod]).unwrap(),
    ));
    assert_eq!(
        empty.start_tool(&tool, &ParamValues::new()),
        Err(ToolError::NoActiveDocument)
    );
}

/// An object pick is accepted only for an object of a kind the prompt names.
#[test]
fn object_picks_are_checked_against_the_kinds_the_prompt_names() {
    let mut s = geo_session();
    s.run(&cmd("geo.add_note"), &ParamValues::new(), None)
        .unwrap();
    let document = s.active_document().unwrap().editor().document();
    let note = document.objects().next().unwrap().id();
    let note_kind = document.object(note).unwrap().kind().clone();
    let other_kind = KindId::parse("geo.segment").unwrap();
    let asks = |kinds: Vec<KindId>| Prompt {
        message: msg("geo.pick_start"),
        accepts: vec![PickKind::Object { kinds }],
    };
    let pick = ToolInput::Object(note);
    assert!(asks(Vec::new()).accepts(&pick, document));
    assert!(asks(vec![other_kind.clone(), note_kind]).accepts(&pick, document));
    assert!(!asks(vec![other_kind]).accepts(&pick, document));
    assert!(!asks(Vec::new()).accepts(&pick, &Document::new()));
    assert!(!asks(Vec::new()).accepts(&ToolInput::Confirm, document));
}

/// A registry whose tool names an unregistered command does not build.
#[test]
fn a_tool_whose_command_is_missing_fails_the_registry_build() {
    assert!(matches!(
        Registry::from_mods([&OrphanToolMod as &dyn Mod]),
        Err(RegistryError::ToolCommandMissing { .. })
    ));
}
