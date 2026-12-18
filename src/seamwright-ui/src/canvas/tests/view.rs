// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the canvas panel and the commands that move and configure its view.

use seamwright_doc::{Object, ObjectId, Value};

use super::assert_close;
use crate::canvas::{ACTUAL_ZOOM, Backend};
use crate::fixtures::{
    Shell, broken_and_good_pieces_file, pattern_geometry, scratch_dir, undo_len,
};

/// The canvas replaces the document area in the centre and draws on the CPU when no GPU runs.
#[test]
fn the_canvas_is_the_central_panel() {
    let shell = Shell::start();
    assert!(shell.has("Pattern canvas"));
    assert!(shell.has_panel("canvas.pattern"));
    assert!(!shell.has_panel("shell.document"));
    let status = shell.app().canvas_status().unwrap();
    assert_eq!(status.backend, Backend::Cpu);
}

/// A new piece is drawn without a GPU.
#[test]
fn the_canvas_draws_on_the_cpu_without_a_gpu() {
    let mut shell = Shell::start();
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(100.0)), ("height", Value::mm(50.0))],
    );
    let status = shell.app().canvas_status().unwrap();
    assert_eq!((status.backend, status.drawn_pieces), (Backend::Cpu, 1));
}

/// A piece with a broken outline is left out and its neighbour is still drawn.
#[test]
fn the_canvas_draws_good_pieces_beside_a_broken_one() {
    let shell = Shell::start_with_document(broken_and_good_pieces_file());
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

/// Drawing the first piece of a document first shown empty leaves the zoom and centre as they were.
#[test]
fn drawing_the_first_piece_keeps_the_view() {
    let mut shell = Shell::start();
    let before = shell.app().canvas_status().unwrap().view;
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(10.0)), ("height", Value::mm(10.0))],
    );
    let after = shell.app().canvas_status().unwrap().view;
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
    assert_close(after.zoom, before.zoom, 1e-12);
    assert_eq!(after.centre, before.centre);
}

/// Zoom Fit keeps the fitted pieces clear of the tool grid, along the right edge of the canvas
/// pane.
#[test]
fn zoom_fit_keeps_pieces_clear_of_the_tool_grid() {
    let mut shell = Shell::start();
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(600.0)), ("height", Value::mm(100.0))],
    );
    shell.run_command("canvas.zoom_fit");
    let right = shell.canvas_screen_of(glam::dvec2(600.0, 50.0)).x;
    let grid = shell.rect_of("Select Pieces").min.x;
    assert!(
        right <= grid,
        "piece ends at {right}, grid starts at {grid}"
    );
}

/// Zoom Fit keeps the fitted pieces clear of the rulers on the left and top edges of the canvas.
#[test]
fn zoom_fit_keeps_pieces_clear_of_the_rulers() {
    let mut shell = Shell::start();
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(600.0)), ("height", Value::mm(100.0))],
    );
    shell.run_command("canvas.zoom_fit");
    let view = shell.app().canvas_status().unwrap().view;
    let corner = view.to_screen(glam::dvec2(0.0, 100.0));
    let ruler = f64::from(crate::canvas::rulers::RULER_POINTS);
    assert!(
        corner.x >= ruler,
        "piece starts {} points from the left edge",
        corner.x
    );
    assert!(
        corner.y >= ruler,
        "piece top {} points from the top edge",
        corner.y
    );
}

/// A document opened with pieces is fitted on its first frame, so its zoom differs from the
/// default view's.
#[test]
fn opening_a_document_with_pieces_fits_it() {
    let empty = Shell::start().app().canvas_status().unwrap().view;
    let shell = Shell::start_with_document(broken_and_good_pieces_file());
    let opened = shell.app().canvas_status().unwrap().view;
    assert!(opened.zoom > empty.zoom * 2.0);
    assert!(
        opened
            .visible()
            .contains_box(pattern_geometry(&shell).bounds().unwrap())
    );
}

/// Zoom commands move the view and leave the document's undo log alone.
#[test]
fn view_commands_change_the_view_without_an_undo_step() {
    let mut shell = Shell::start();
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(100.0)), ("height", Value::mm(50.0))],
    );
    shell.press("Mod+0");
    let before = shell.app().canvas_status().unwrap().view;
    let undo = undo_len(&shell);
    shell.press("Mod+Equals");
    let zoomed = shell.app().canvas_status().unwrap().view.zoom;
    assert_close(zoomed, before.zoom * 1.25, 1e-9);
    shell.press("Mod+1");
    let actual = shell.app().canvas_status().unwrap().view.zoom;
    assert_close(actual, ACTUAL_ZOOM, 1e-12);
    shell.press("Mod+0");
    let fitted = shell.app().canvas_status().unwrap().view.zoom;
    assert_close(fitted, before.zoom, 1e-9);
    assert_eq!(undo_len(&shell), undo);
}

/// The grid and spacing settings are written to the config folder and read back at the next
/// start.
#[test]
fn canvas_settings_persist_across_restarts() {
    let root = scratch_dir();
    let mut shell = Shell::start_at(&root, |config| config);
    shell.run_command("canvas.toggle_grid");
    shell.answer_command("canvas.set_grid_spacing", &[("Spacing", "40")]);
    drop(shell);
    let shell = Shell::start_at(&root, |config| config);
    let settings = shell.app().canvas_settings();
    assert!(!settings.show_grid);
    assert_close(settings.grid_spacing, 40.0, 1e-12);
}

/// Returning to a document shows it with the zoom and centre it had when the user left it.
#[test]
fn returning_to_a_document_keeps_its_view() {
    let mut shell = Shell::start_with_document(broken_and_good_pieces_file());
    shell.run_command("canvas.zoom_in");
    shell.run_command("canvas.zoom_in");
    let left = shell.app().canvas_status().unwrap().view;
    let first = shell.app().session().active().unwrap();
    shell.run_command("seamwright.new");
    let other = shell.app().canvas_status().unwrap().view;
    assert!(other.zoom < left.zoom);
    shell.app_mut().session_mut().set_active(first);
    shell.step();
    let back = shell.app().canvas_status().unwrap().view;
    assert_close(back.zoom, left.zoom, 1e-9);
    assert_eq!(back.centre, left.centre);
}

/// A document first shown empty, drawn on, left and returned to is not fitted on return.
#[test]
fn returning_to_a_drawn_on_document_does_not_fit_it() {
    let mut shell = Shell::start();
    let first = shell.app().session().active().unwrap();
    let before = shell.app().canvas_status().unwrap().view;
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(10.0)), ("height", Value::mm(10.0))],
    );
    shell.run_command("seamwright.new");
    shell.app_mut().session_mut().set_active(first);
    shell.step();
    let back = shell.app().canvas_status().unwrap().view;
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
    assert_close(back.zoom, before.zoom, 1e-9);
    assert_eq!(back.centre, before.centre);
}

/// Switching the active document draws that document's pieces, also when both documents have the
/// same revision.
#[test]
fn switching_documents_draws_the_active_documents_pieces() {
    let mut shell = Shell::start();
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(50.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_pattern("pattern.create_rectangle", &size);
    shell.run_command("seamwright.new");
    shell.run_pattern("pattern.create_rectangle", &size);
    let ids: Vec<ObjectId> = {
        let open = shell.app().session().active_document().unwrap();
        open.editor().document().objects().map(Object::id).collect()
    };
    let lock = [
        ("objects", Value::RefList(ids)),
        ("param", Value::Text("locked".to_owned())),
        ("value", Value::Bool(true)),
        ("component", Value::Choice("whole".to_owned())),
    ];
    shell.run_pattern("seamwright.set_param", &lock);
    let handles: Vec<_> = shell.app().session().documents().map(|(h, _)| h).collect();
    let revisions: Vec<_> = shell
        .app()
        .session()
        .documents()
        .map(|(_, open)| open.editor().document().revision())
        .collect();
    assert_eq!(revisions[0], revisions[1]);
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
    shell.app_mut().session_mut().set_active(handles[0]);
    shell.step();
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 2);
    shell.app_mut().session_mut().set_active(handles[1]);
    shell.step();
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

/// The grid is drawn under the pieces on a layer of its own, so the overlay that is drawn over
/// them holds no grid line.
#[test]
fn the_grid_is_not_part_of_the_overlay_drawn_over_the_pieces() {
    let mut shell = Shell::start();
    shell.run_pattern(
        "pattern.create_rectangle",
        &[("width", Value::mm(100.0)), ("height", Value::mm(50.0))],
    );
    shell.run_command("canvas.zoom_fit");
    shell.select(&[]);
    let status = shell.app().canvas_status().unwrap();
    assert!(status.grid_lines > 0);
    assert_eq!(status.overlay_lines, 0);
}
