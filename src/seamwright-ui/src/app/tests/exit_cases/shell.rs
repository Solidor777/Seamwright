// SPDX-License-Identifier: GPL-3.0-only
//! The exit-test rows of the application shell's own commands and the fixture mod's commands.

use seamwright_doc::Value;

use super::pattern::{big_rectangle, pieces};
use super::{
    Before, Case, add_note, added, answer_save, click_menu, first_of_three_active, hide_notes,
    middle_document_is_active, new_document, notes_toggle, objects, only_panel_toggled,
    properties_toggle, transform_toggle,
};

/// The rows of the shell's commands, in registry order.
pub(super) fn cases() -> Vec<Case> {
    vec![
        Case::new("seamwright.new")
            .check(|s, b| s.app().session().documents().count() == b.documents + 1),
        Case::new("seamwright.open")
            .setup(|s, d| {
                let path = answer_save(s, d, "open_me.seamwright");
                s.press("Mod+S");
                d.answer_open(Some(path));
            })
            .check(|s, b| {
                let opened = s.root().join("open_me.seamwright");
                s.app().session().documents().count() == b.documents + 1
                    && Before::of(s).path == Some(opened)
            }),
        Case::new("seamwright.save")
            .setup(|s, d| {
                add_note(s);
                answer_save(s, d, "saved.seamwright");
            })
            .check(|s, b| {
                let now = Before::of(s);
                b.modified == Some(true) && now.modified == Some(false) && now.path.is_some()
            }),
        Case::new("seamwright.save_as")
            .setup(|s, d| {
                answer_save(s, d, "saved_as.seamwright");
            })
            .check(|s, b| b.path.is_none() && Before::of(s).path.is_some()),
        Case::new("seamwright.close")
            .setup(|s, _| new_document(s))
            .check(|s, b| {
                let documents = s.app().session().documents().count();
                documents + 1 == b.documents && !b.close_dialog && !s.app().close_asked()
            }),
        Case::new("seamwright.undo")
            .setup(|s, _| add_note(s))
            .check(|s, b| {
                let undo_len = Before::of(s).undo_len;
                undo_len.map(|n| n + 1) == b.undo_len && objects(s).map(|n| n + 1) == b.objects
            }),
        Case::new("seamwright.redo")
            .setup(|s, _| {
                add_note(s);
                s.press("Mod+Z");
            })
            .check(|s, b| {
                let undo_len = Before::of(s).undo_len;
                undo_len == b.undo_len.map(|n| n + 1) && objects(s) == b.objects.map(|n| n + 1)
            }),
        Case::new("seamwright.delete")
            .setup(|shell, _| big_rectangle(shell))
            .check(|shell, before| {
                pieces(shell) == 0 && Before::of(shell).undo_len == before.undo_len.map(|n| n + 1)
            }),
        Case::new("shell.command_palette")
            .check(|s, b| !b.palette && s.app().palette_labels().is_some()),
        Case::new("shell.preferences").check(|s, b| !b.preferences && s.app().preferences_open()),
        Case::new("shell.quit").check(|s, b| {
            !b.closing && !b.quit_dialog && s.app().should_close() && !s.app().quit_asked()
        }),
        Case::new("shell.next_document")
            .setup(|s, _| first_of_three_active(s))
            .check(|s, _| middle_document_is_active(s)),
        Case::new("shell.previous_document")
            .setup(|s, _| {
                new_document(s);
                new_document(s);
            })
            .check(|s, _| middle_document_is_active(s)),
        Case::new("shell.reset_layout")
            .setup(|s, _| hide_notes(s))
            .check(|s, b| s.app().visible_panels().len() == b.panels.len() + 1),
        Case::new("shell.save_layout")
            .check(|s, b| b.layouts.is_empty() && s.app().layout_names() == ["mine"])
            .values(&[("Name", "mine")]),
        Case::new("shell.use_layout")
            .setup(|s, _| {
                click_menu(s, "shell.save_layout");
                s.answer_prompt(&[("Name", "mine")]);
                hide_notes(s);
            })
            .check(|s, b| s.app().visible_panels().len() == b.panels.len() + 1)
            .values(&[("Name", "mine")]),
        Case::new("shell.focus_next_panel").check(|s, b| s.app().focused_panel() != b.focused),
        Case::new(&notes_toggle()).check(|s, b| only_panel_toggled(s, b, "pad.notes")),
        Case::new(&properties_toggle()).check(|s, b| only_panel_toggled(s, b, "shell.properties")),
        Case::new(&transform_toggle()).check(|s, b| only_panel_toggled(s, b, "canvas.transform")),
        Case::new("pad.add_note").check(|s, b| added(s, b, "pad.note", None)),
        Case::new("pad.add_pin").check(|s, b| added(s, b, "pad.pin", None)),
        Case::new("pad.fail").check(|s, _| s.status().starts_with("Fail failed")),
        Case::new("pad.label_file")
            .check(|s, b| {
                let title = Some(("title", Value::Text("tag".into())));
                added(s, b, "pad.note", title)
            })
            .values(&[("File", "note.txt"), ("Label", "tag")]),
        Case::new("pad.style_note")
            .check(|s, b| {
                let style = Some(("style", Value::Choice("bold".into())));
                added(s, b, "pad.note", style)
            })
            .values(&[("Style", "Bold")]),
    ]
}
