// SPDX-License-Identifier: GPL-3.0-only
//! The exit test of pattern editing: a bodice block drawn on the canvas, edited, saved and
//! reloaded.

use egui::Modifiers;
use glam::dvec2;
use seamwright_doc::pattern::{PatternGeometry, SegmentShape};
use seamwright_doc::{Document, ObjectId};

use crate::fixtures::{Shell, shell_segment_near, shell_vertex_near};

/// The selection of the active document, in selection order.
fn selection(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// A front bodice block is clicked out with the polygon tool, its shoulder tip is dragged 20 mm
/// right and 12 mm down (far enough to pass the drag threshold at this zoom), its waist is split
/// by running the split command with its defaults, its side is bent 20 mm inwards with the
/// curvature mode and an internal shape is drawn; the file saved through the shortcut and opened
/// again has the same content and flattened outline.
#[test]
fn a_bodice_block_drawn_on_the_canvas_saves_and_reloads_identically() {
    let (mut shell, dialogs) = Shell::start_with_dialogs();
    shell.canvas_wheel(dvec2(120.0, 210.0), -200.0);
    shell.canvas_pan_drag(egui::vec2(0.0, 120.0));
    shell.press("P");
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let corners = [
        ((0.0, 0.0), false),
        ((230.0, 0.0), false),
        ((245.0, 220.0), false),
        ((200.0, 260.0), true),
        ((185.0, 395.0), false),
        ((75.0, 420.0), false),
        ((30.0, 395.0), true),
        ((0.0, 350.0), false),
    ];
    for (at, curve) in corners {
        let at = dvec2(at.0, at.1);
        if curve {
            shell.canvas_click_with(at, alt);
        } else {
            shell.canvas_click(at);
        }
    }
    shell.canvas_click(dvec2(0.0, 0.0));
    let piece = selection(&shell)[0];
    shell.press("D");
    let tip = shell_vertex_near(&shell, piece, dvec2(185.0, 395.0));
    let command = Modifiers {
        command: true,
        ..Modifiers::default()
    };
    shell.canvas_drag(tip, tip + dvec2(20.0, -12.0), command);
    let moved = shell_vertex_near(&shell, piece, dvec2(205.0, 383.0));
    assert!(moved.abs_diff_eq(dvec2(205.0, 383.0), 0.05), "{moved}");
    let waist = shell_segment_near(&shell, piece, dvec2(115.0, 0.0));
    shell.select(&[waist]);
    shell.run_command("pattern.split_segment");
    shell.press("C");
    shell.canvas_drag(
        dvec2(237.5, 110.0),
        dvec2(217.5, 110.0),
        Modifiers::default(),
    );
    let side = shell_segment_near(&shell, piece, dvec2(237.5, 110.0));
    let bent = crate::fixtures::pattern_geometry(&shell);
    assert_ne!(bent.edge(side).unwrap().shape, SegmentShape::Line);
    shell.press("Shift+P");
    for at in [(100.0, 50.0), (150.0, 50.0), (125.0, 100.0), (100.0, 50.0)] {
        shell.canvas_click_with(dvec2(at.0, at.1), command);
    }
    let path = shell.root().join("bodice.seamwright");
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
    let (a, b) = (
        PatternGeometry::build(&docs[0]),
        PatternGeometry::build(&docs[1]),
    );
    assert_eq!(a.pieces().len(), 1);
    assert_eq!(a.pieces()[0].internals.len(), 1);
    assert_eq!(a.pieces()[0].outline.vertices().len(), 7);
    assert_eq!(
        a.pieces()[0].outline.path.flatten(0.01),
        b.pieces()[0].outline.path.flatten(0.01)
    );
}
