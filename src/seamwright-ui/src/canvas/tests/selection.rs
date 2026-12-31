// SPDX-License-Identifier: GPL-3.0-only
//! Tests of selecting on the canvas: clicks, boxes, hover, double-click, the context menu and
//! the commands that step through objects.

use egui::Modifiers;
use glam::dvec2;
use seamwright_cmd::builtin::builtin_registry;
use seamwright_cmd::builtin::pattern::ops::{
    ContourDesc, EdgeDesc, NodeDesc, PieceDesc, insert_piece,
};
use seamwright_doc::pattern::{ContourRole, PatternGeometry};
use seamwright_doc::{Editor, Message, ObjectId, Value, native};
use seamwright_render::canvas::PickTarget;

use seamwright_cmd::{PanelId, Selection};

use crate::fixtures::Shell;
use crate::shell_mod::toggle_panel_command;

/// Creates two 100 by 100 mm rectangle pieces, one at the origin and one at (200, 0), clears
/// the selection the creation commands set and zooms to fit them. Returns their ids in id order.
fn two_pieces(shell: &mut Shell) -> (ObjectId, ObjectId) {
    let size = [("width", Value::mm(100.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &size);
    let far = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(200.0, 0.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let ids = pieces(shell);
    (ids[0], ids[1])
}

/// The ids of the pieces of the active document, in id order.
fn pieces(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    geometry.pieces().iter().map(|piece| piece.id).collect()
}

/// The selection of the active document, in selection order.
fn selection(shell: &Shell) -> Vec<ObjectId> {
    let open = shell.app().session().active_document().unwrap();
    open.selection().ids().to_vec()
}

/// The number of steps the active document can undo.
fn undo_len(shell: &Shell) -> usize {
    let open = shell.app().session().active_document().unwrap();
    open.editor().history().undo_len()
}

/// Locks `id` through the property command, then runs frames until idle.
fn lock(shell: &mut Shell, id: ObjectId) {
    let params = [
        ("objects", Value::RefList(vec![id])),
        ("param", Value::Text("locked".to_owned())),
        ("value", Value::Bool(true)),
        ("component", Value::Choice("whole".to_owned())),
    ];
    shell.run_pattern("seamwright.set_param", &params);
}

/// A modifier set with Shift held.
fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

/// A click selects the piece under it, and a click on empty canvas clears the selection.
#[test]
fn clicking_a_piece_selects_it_and_empty_canvas_clears() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![a]);
    shell.canvas_click(dvec2(150.0, 50.0));
    assert!(selection(&shell).is_empty());
}

/// Shift-click adds a piece, makes it primary, and removes a piece that is already selected.
#[test]
fn shift_click_toggles() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(50.0, 50.0));
    shell.canvas_click_with(dvec2(250.0, 50.0), shift());
    assert_eq!(selection(&shell), vec![a, b]);
    shell.canvas_click_with(dvec2(50.0, 50.0), shift());
    assert_eq!(selection(&shell), vec![b]);
}

/// A box selects only the pieces it fully encloses.
#[test]
fn box_selection_needs_full_enclosure() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_drag(
        dvec2(-10.0, -10.0),
        dvec2(250.0, 110.0),
        Modifiers::default(),
    );
    assert_eq!(selection(&shell), vec![a]);
}

/// A box with Shift adds to the selection.
#[test]
fn shift_box_adds_to_the_selection() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(250.0, 50.0));
    shell.canvas_drag(dvec2(-10.0, -10.0), dvec2(150.0, 110.0), shift());
    assert_eq!(selection(&shell), vec![b, a]);
}

/// A drag that starts on an unselected piece selects that piece alone and moves it.
#[test]
fn dragging_from_a_piece_selects_it() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_drag(dvec2(50.0, 50.0), dvec2(150.0, 150.0), Modifiers::default());
    assert_eq!(selection(&shell), vec![a]);
}

/// In point mode a click picks a point, and a double-click on a point selects its piece.
#[test]
fn points_mode_selects_points_and_double_click_selects_the_piece() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.press("D");
    shell.canvas_click(dvec2(100.0, 100.0));
    let corner = selection(&shell)[0];
    let open = shell.app().session().active_document().unwrap();
    let kind = open
        .editor()
        .document()
        .object(corner)
        .unwrap()
        .kind()
        .to_string();
    assert_eq!(kind, "pattern.point");
    shell.canvas_double_click(dvec2(100.0, 100.0));
    assert_eq!(selection(&shell), vec![a]);
}

/// The object under the pointer is the hover highlight.
#[test]
fn hover_follows_the_pointer() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_hover(dvec2(50.0, 50.0));
    let hover = shell.app().canvas_status().unwrap().hover;
    assert_eq!(hover, Some(PickTarget::Piece(a)));
    shell.canvas_hover(dvec2(150.0, 50.0));
    assert_eq!(shell.app().canvas_status().unwrap().hover, None);
}

/// A locked piece cannot be clicked or boxed.
#[test]
fn locked_pieces_are_not_selected_by_click_or_box() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    lock(&mut shell, a);
    shell.canvas_click(dvec2(50.0, 50.0));
    assert!(selection(&shell).is_empty());
    shell.canvas_drag(
        dvec2(-10.0, -10.0),
        dvec2(350.0, 110.0),
        Modifiers::default(),
    );
    assert_eq!(selection(&shell), vec![b]);
}

/// A right-click on a locked piece offers Unlock, leaves the selection alone, and Unlock clears
/// the lock in one undo step.
#[test]
fn right_click_on_a_locked_piece_offers_unlock() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    lock(&mut shell, a);
    shell.canvas_click(dvec2(250.0, 50.0));
    let undo = undo_len(&shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![b]);
    assert_eq!(
        shell.menu_labels(),
        [
            "Paste in Place",
            "Unlock",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
    shell.click("Unlock");
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    assert!(!geometry.is_locked(a));
    assert_eq!(undo_len(&shell), undo + 1);
}

/// A right-click on a point of a locked piece offers Unlock Piece, not Unlock, and running it
/// unlocks the piece in one undo step.
#[test]
fn right_click_on_a_point_of_a_locked_piece_unlocks_the_piece() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    lock(&mut shell, a);
    shell.press("D");
    let undo = undo_len(&shell);
    shell.canvas_right_click(dvec2(100.0, 100.0));
    assert!(!shell.has_in_menu("Unlock"));
    assert!(shell.has_in_menu("Unlock Piece"));
    shell.click("Unlock Piece");
    let open = shell.app().session().active_document().unwrap();
    assert!(!PatternGeometry::build(open.editor().document()).is_locked(a));
    assert_eq!(undo_len(&shell), undo + 1);
}

/// A right-click on a locked point offers Unlock and unlocks that point.
#[test]
fn right_click_on_a_locked_point_offers_unlock() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let point = geometry.piece(a).unwrap().outline.edges[1].start;
    lock(&mut shell, point);
    shell.press("D");
    shell.canvas_right_click(dvec2(100.0, 0.0));
    assert!(!shell.has_in_menu("Unlock Piece"));
    shell.click("Unlock");
    let open = shell.app().session().active_document().unwrap();
    assert!(!PatternGeometry::build(open.editor().document()).is_locked(point));
}

/// A right-click on a segment of a locked internal contour offers Unlock Contour and unlocks
/// the contour, leaving the piece as it was.
#[test]
fn right_click_on_a_segment_of_a_locked_contour_unlocks_the_contour() {
    let node = |x, y| NodeDesc {
        at: dvec2(x, y),
        smooth: false,
        edge: EdgeDesc::Line,
    };
    let outline = ContourDesc {
        role: ContourRole::Outline,
        closed: true,
        nodes: vec![
            node(0.0, 0.0),
            node(100.0, 0.0),
            node(100.0, 100.0),
            node(0.0, 100.0),
        ],
    };
    let internal = ContourDesc {
        role: ContourRole::Internal,
        closed: false,
        nodes: vec![node(20.0, 50.0), node(80.0, 50.0)],
    };
    let desc = PieceDesc {
        name: "Holder".to_owned(),
        outline,
        internals: vec![internal],
    };
    let registry = builtin_registry().unwrap();
    let mut editor = Editor::new(registry.catalog().clone());
    let label = Message::parse("pattern.create_rectangle").unwrap();
    editor
        .edit(&label, None, |tx| insert_piece(tx, &desc))
        .unwrap();
    let bytes = native::write(
        editor.document(),
        Some(editor.history()),
        None,
        editor.catalog(),
    )
    .unwrap();
    let mut shell = Shell::start_with_document(bytes);
    shell.run_command("canvas.zoom_fit");
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let piece = &geometry.pieces()[0];
    let contour = piece.internals[0].id;
    lock(&mut shell, contour);
    shell.press("D");
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert!(!shell.has_in_menu("Unlock"));
    shell.click("Unlock Contour");
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    assert!(!geometry.is_locked(contour));
}

/// A right-click on an unlocked piece opens a menu without Unlock.
#[test]
fn right_click_on_an_unlocked_piece_has_no_unlock_entry() {
    let mut shell = Shell::start();
    two_pieces(&mut shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert!(shell.has_in_menu("New"));
    assert!(!shell.has_in_menu("Unlock"));
}

/// A right-click on empty canvas offers Paste in Place and the shared entries, and leaves the
/// selection alone.
#[test]
fn right_click_on_empty_canvas_offers_paste_and_the_shared_entries() {
    let mut shell = Shell::start();
    let (_, b) = two_pieces(&mut shell);
    shell.select(&[b]);
    shell.canvas_right_click(dvec2(150.0, 50.0));
    assert_eq!(
        shell.menu_labels(),
        ["Paste in Place", "New", "Open…", "Command Palette…"]
    );
    assert_eq!(selection(&shell), vec![b]);
}

/// A right-click on an unlocked piece offers Copy, Paste in Place, Delete and Lock Selected.
#[test]
fn a_right_click_on_an_unlocked_piece_offers_copy_paste_delete_and_lock() {
    let mut shell = Shell::start();
    two_pieces(&mut shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert_eq!(
        shell.menu_labels(),
        [
            "Copy",
            "Paste in Place",
            "Delete",
            "Lock Selected",
            "New",
            "Open…",
            "Command Palette…"
        ]
    );
}

/// A right-click on a piece outside the selection selects it alone, and Delete removes only it.
#[test]
fn a_right_click_on_an_unselected_piece_selects_it_alone() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.select(&[b]);
    let undo = undo_len(&shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![a]);
    shell.click("Delete");
    assert_eq!(pieces(&shell), vec![b]);
    assert_eq!(undo_len(&shell), undo + 1);
}

/// A secondary drag that starts on an unselected piece and moves beyond the click distance is
/// not a right-click: the selection stays as it was.
#[test]
fn a_right_drag_from_an_unselected_piece_keeps_the_selection() {
    let mut shell = Shell::start();
    let (_, b) = two_pieces(&mut shell);
    shell.select(&[b]);
    shell.canvas_right_drag(dvec2(50.0, 50.0), dvec2(50.0, 20.0), 5);
    assert_eq!(selection(&shell), vec![b]);
}

/// A right-click on an unselected piece during a begun drawing action leaves the selection as it
/// was.
#[test]
fn a_right_click_during_a_begun_action_keeps_the_selection() {
    let mut shell = Shell::start();
    let (_, b) = two_pieces(&mut shell);
    shell.select(&[b]);
    shell.press("R");
    assert!(shell.app().session().active_tool().is_some());
    shell.canvas_click(dvec2(150.0, 150.0));
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![b]);
}

/// A right-click on a selected piece keeps the selection, and Lock Selected locks all of it in
/// one undo step.
#[test]
fn a_right_click_on_a_selected_piece_keeps_the_selection() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.canvas_click(dvec2(50.0, 50.0));
    shell.canvas_click_with(dvec2(250.0, 50.0), Modifiers::SHIFT);
    assert_eq!(selection(&shell), vec![a, b]);
    let undo = undo_len(&shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert_eq!(selection(&shell), vec![a, b]);
    shell.click("Lock Selected");
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    assert!(geometry.is_locked(a) && geometry.is_locked(b));
    assert!(selection(&shell).is_empty());
    assert_eq!(undo_len(&shell), undo + 1);
}

/// Copy from the menu of one piece and Paste in Place from the menu of empty canvas add a piece
/// moved 10 mm right and 10 mm down, and select it.
#[test]
fn copy_then_paste_from_the_canvas_menu_adds_an_offset_piece() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    shell.click("Copy");
    shell.canvas_right_click(dvec2(150.0, 50.0));
    shell.click("Paste in Place");
    let all = pieces(&shell);
    assert_eq!(all.len(), 3);
    let open = shell.app().session().active_document().unwrap();
    let geometry = PatternGeometry::build(open.editor().document());
    let added = *all.iter().find(|id| ![a, all[1]].contains(id)).unwrap();
    let old = geometry.piece(a).unwrap().bounds;
    let new = geometry.piece(added).unwrap().bounds;
    assert!(
        (new.min.x - old.min.x - 10.0).abs() < 1e-6,
        "{old:?} {new:?}"
    );
    assert!(
        (new.min.y - old.min.y + 10.0).abs() < 1e-6,
        "{old:?} {new:?}"
    );
    assert_eq!(selection(&shell), vec![added]);
}

/// Select next and select previous step through the pieces, wrap, and record no undo step.
#[test]
fn select_next_cycles_pieces_and_records_no_undo_step() {
    let mut shell = Shell::start();
    let (a, b) = two_pieces(&mut shell);
    shell.press("Mod+Shift+A");
    let undo = undo_len(&shell);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![a]);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![b]);
    shell.press("Mod+CloseBracket");
    assert_eq!(selection(&shell), vec![a]);
    shell.press("Mod+OpenBracket");
    assert_eq!(selection(&shell), vec![b]);
    assert_eq!(undo_len(&shell), undo);
}

/// In point mode the cycle stays inside the piece of the primary.
#[test]
fn select_next_in_points_mode_stays_in_the_primary_piece() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.press("D");
    shell.canvas_click(dvec2(100.0, 100.0));
    let owner = |shell: &Shell, id| {
        let open = shell.app().session().active_document().unwrap();
        PatternGeometry::build(open.editor().document())
            .owner(id)
            .map(|o| o.piece)
    };
    for _ in 0..6 {
        shell.press("Mod+CloseBracket");
        let now = selection(&shell)[0];
        assert_eq!(owner(&shell, now), Some(a));
    }
}

/// A right-click on empty canvas while a tool runs offers only Paste in Place and the shared
/// entries, even after an earlier right-click on a piece.
#[test]
fn right_click_on_empty_canvas_while_a_tool_runs_offers_only_paste_and_the_shared_entries() {
    let mut shell = Shell::start();
    two_pieces(&mut shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    assert!(shell.has_in_menu("New"));
    shell.canvas_click(dvec2(150.0, 50.0));
    assert!(!shell.has_in_menu("New"));
    shell.press("R");
    assert!(shell.app().session().active_tool().is_some());
    shell.canvas_right_click(dvec2(150.0, 50.0));
    assert_eq!(
        shell.menu_labels(),
        ["Paste in Place", "New", "Open…", "Command Palette…"]
    );
}

/// A box that starts on empty canvas keeps its start at the pressed pattern point while the drag
/// pans the view, so it reaches a piece that was off screen at the press.
#[test]
fn a_box_dragged_into_the_autopan_band_reaches_an_off_screen_piece() {
    let mut shell = Shell::start();
    let near = [("width", Value::mm(40.0)), ("height", Value::mm(100.0))];
    shell.run_pattern("pattern.create_rectangle", &near);
    shell.run_command("canvas.zoom_fit");
    let visible = shell.app().canvas_status().unwrap().view.visible();
    let far = [
        ("width", Value::mm(20.0)),
        ("height", Value::mm(10.0)),
        ("corner", Value::Point(dvec2(visible.max.x + 30.0, 40.0))),
    ];
    shell.run_pattern("pattern.create_rectangle", &far);
    let ids = pieces(&shell);
    shell.run_command("canvas.clear_selection");
    let handle = shell.app().session().active().unwrap();
    shell
        .app_mut()
        .session_mut()
        .set_selection(handle, Selection::from_ids([ids[0]]));
    let shown = shell.app().canvas_status().unwrap().view.visible();
    shell.canvas_hover((shown.min + shown.max) / 2.0);
    shell.run_command("view.focus");
    let view = shell.app().canvas_status().unwrap().view;
    shell.canvas_drag_holding(
        dvec2(view.visible().max.x - 10.0, 30.0),
        dvec2(view.visible().max.x - 0.5, 70.0),
        Modifiers::default(),
        120,
    );
    assert_eq!(selection(&shell), vec![ids[1]]);
}

/// A modifier set with Alt held.
fn alt() -> Modifiers {
    Modifiers {
        alt: true,
        ..Modifiers::default()
    }
}

/// With the lasso on, a loop around one piece selects it and not the piece it misses.
#[test]
fn the_lasso_selects_only_enclosed_pieces() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.press("L");
    assert!(shell.app().canvas_settings().lasso);
    let loop_around = [
        dvec2(-10.0, -10.0),
        dvec2(110.0, -10.0),
        dvec2(110.0, 110.0),
        dvec2(-10.0, 110.0),
        dvec2(-10.0, -8.0),
    ];
    shell.canvas_drag_path(&loop_around, Modifiers::default());
    assert_eq!(selection(&shell), vec![a]);
}

/// A loop that cuts through a piece selects nothing, as a box does.
#[test]
fn a_lasso_through_a_piece_does_not_select_it() {
    let mut shell = Shell::start();
    two_pieces(&mut shell);
    shell.press("L");
    let loop_through = [
        dvec2(-10.0, -10.0),
        dvec2(60.0, -10.0),
        dvec2(60.0, 110.0),
        dvec2(-10.0, 110.0),
        dvec2(-10.0, -8.0),
    ];
    shell.canvas_drag_path(&loop_through, Modifiers::default());
    assert!(selection(&shell).is_empty());
}

/// Alt-click on an overlap lists both pieces; choosing the second selects it.
#[test]
fn alt_click_lists_overlapping_hits() {
    let mut shell = Shell::start();
    // The object list shows the same names, so it is hidden: a name then has one button.
    let list = PanelId::parse("scene.objects").unwrap();
    shell.run_command(&toggle_panel_command(&list).to_string());
    let first = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("name", Value::Text("Lower".to_owned())),
    ];
    shell.run_pattern("pattern.create_rectangle", &first);
    let second = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(50.0, 0.0))),
        ("name", Value::Text("Upper".to_owned())),
    ];
    shell.run_pattern("pattern.create_rectangle", &second);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let ids = pieces(&shell);
    shell.canvas_click_with(dvec2(75.0, 50.0), alt());
    assert!(shell.has("Lower"));
    assert!(shell.has("Upper"));
    assert!(selection(&shell).is_empty());
    shell.click("Lower");
    assert_eq!(selection(&shell), vec![ids[0]]);
    assert!(!shell.has("Upper"));
}

/// Escape closes the overlap list and selects nothing.
#[test]
fn escape_closes_the_overlap_list() {
    let mut shell = Shell::start();
    let (_, _) = two_pieces(&mut shell);
    shell.canvas_click_with(dvec2(50.0, 50.0), alt());
    assert_eq!(shell.texts_drawn("Piece 1"), 3);
    shell.press("Escape");
    assert_eq!(shell.texts_drawn("Piece 1"), 2);
    assert!(selection(&shell).is_empty());
}

/// Each piece has one name: the object list, the label on the canvas and the overlap list show
/// the same text, whether the piece was given a name or not.
#[test]
fn a_piece_has_the_same_name_in_the_object_list_and_on_the_canvas() {
    let mut shell = Shell::start();
    let (_, _) = two_pieces(&mut shell);
    let named = [
        ("width", Value::mm(100.0)),
        ("height", Value::mm(100.0)),
        ("corner", Value::Point(dvec2(400.0, 0.0))),
        ("name", Value::Text("Front".to_owned())),
    ];
    shell.run_pattern("pattern.create_rectangle", &named);
    shell.run_command("canvas.clear_selection");
    shell.run_command("canvas.zoom_fit");
    let drawn = ["Piece 1", "Piece 2", "Front"].map(|name| shell.texts_drawn(name));
    assert_eq!(drawn, [2, 2, 2]);
    shell.canvas_click_with(dvec2(250.0, 50.0), alt());
    assert_eq!(shell.texts_drawn("Piece 2"), 3);
    shell.press("Escape");
    shell.canvas_click_with(dvec2(450.0, 50.0), alt());
    assert_eq!(shell.texts_drawn("Front"), 3);
}

/// A locked piece does not react to a click.
#[test]
fn locked_pieces_cannot_be_clicked() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    lock(&mut shell, a);
    shell.canvas_click(dvec2(50.0, 50.0));
    assert!(selection(&shell).is_empty());
}

/// A right-click on an unlocked piece offers Lock, which locks it in one undo step.
#[test]
fn right_click_on_an_unlocked_piece_offers_lock() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    let undo = undo_len(&shell);
    shell.canvas_right_click(dvec2(50.0, 50.0));
    shell.click("Lock Selected");
    let open = shell.app().session().active_document().unwrap();
    assert!(PatternGeometry::build(open.editor().document()).is_locked(a));
    assert_eq!(undo_len(&shell), undo + 1);
}

/// F with the pointer over the canvas frames the selected piece and leaves the other piece out of
/// view.
#[test]
fn f_frames_the_selected_piece_in_the_canvas_under_the_pointer() {
    let mut shell = Shell::start();
    let (a, _) = two_pieces(&mut shell);
    shell.select(&[a]);
    let fitted = shell.app().canvas_status().unwrap().view.zoom;
    shell.canvas_hover(dvec2(50.0, 50.0));
    shell.press("F");
    let view = shell.app().canvas_status().unwrap().view;
    assert!(view.zoom > fitted, "{} against {fitted}", view.zoom);
    assert!(view.visible().max.x < 200.0, "{:?}", view.visible());
}
