// SPDX-License-Identifier: GPL-3.0-only
//! The exit test of drawing: pieces drawn on the canvas save and reload identically.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::{Document, ObjectId};
use seamwright_geom::Aabb;

use crate::fixtures::Shell;

/// The selection of the active document, in selection order.
fn selection(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// A rectangle and a polygon drawn (the view zooms out first so both fit on the canvas) with the tools are box selected, saved through the shortcut and
/// opened again from the File menu; the copy has the same content and draws both pieces.
#[test]
fn pieces_drawn_on_the_canvas_save_and_reload_identically() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.press("R");
    shell.canvas_drag(dvec2(0.0, 0.0), dvec2(120.0, 60.0), Modifiers::default());
    for _ in 0..20 {
        let visible = shell.app().canvas_status().unwrap().view.visible();
        if visible.contains_box(Aabb {
            min: dvec2(-30.0, -30.0),
            max: dvec2(310.0, 120.0),
        }) {
            break;
        }
        shell.press("Mod+Minus");
    }
    shell.press("P");
    for at in [dvec2(200.0, 0.0), dvec2(280.0, 10.0), dvec2(260.0, 90.0)] {
        shell.canvas_click(at);
    }
    shell.press("Enter");
    shell.press("Escape");
    shell.press("V");
    shell.canvas_drag(
        dvec2(-20.0, -20.0),
        dvec2(300.0, 110.0),
        Modifiers::default(),
    );
    assert_eq!(selection(&shell).len(), 2);
    let path = shell.root().join("pieces.seamwright");
    dialogs.answer_save(Some(path.clone()));
    shell.press("Mod+S");
    dialogs.answer_open(Some(path));
    shell.click("File");
    shell.click("Open…");
    let docs: Vec<Document> = shell
        .app()
        .session()
        .documents()
        .map(|(_, d)| d.editor().document().clone())
        .collect();
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].content(), docs[1].content());
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 2);
}
