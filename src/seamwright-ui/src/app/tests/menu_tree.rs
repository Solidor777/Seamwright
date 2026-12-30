// SPDX-License-Identifier: GPL-3.0-only
//! Pins the built-in menu tree: each menu's entries, their order, the separators between groups
//! and which submenu holds what.

use seamwright_cmd::{Action, PanelId};

use crate::Menu;
use crate::fixtures::Shell;
use crate::menu::MenuEntry;

/// The lines of `entries`, one per entry, each indented two spaces per submenu level. An item
/// reads `text [command id]` or `text [tool id]`, a separator `---`, and a submenu its label
/// followed by its entries one level deeper.
fn outline(entries: &[MenuEntry], depth: usize, lines: &mut Vec<String>) {
    let pad = "  ".repeat(depth);
    for entry in entries {
        match entry {
            MenuEntry::Item { action, text, .. } => {
                let (kind, id) = match action {
                    Action::Command(id) => ("command", id.to_string()),
                    Action::Tool(id) => ("tool", id.to_string()),
                };
                lines.push(format!("{pad}{text} [{kind} {id}]"));
            }
            MenuEntry::Layout { name } => lines.push(format!("{pad}layout {name}")),
            MenuEntry::Document { text, .. } => lines.push(format!("{pad}document {text}")),
            MenuEntry::Recent { text, .. } => lines.push(format!("{pad}recent {text}")),
            MenuEntry::Note { text } => lines.push(format!("{pad}note {text}")),
            MenuEntry::Separator => lines.push(format!("{pad}---")),
            MenuEntry::Group { label, entries } => {
                lines.push(format!("{pad}{label} >"));
                outline(entries, depth + 1, lines);
            }
        }
    }
}

/// The outline of `menu` in a freshly started shell.
fn menu_outline(menu: Menu) -> Vec<String> {
    let shell = Shell::start();
    let mut lines = Vec::new();
    outline(&shell.app().menu_entries(menu), 0, &mut lines);
    lines
}

/// The File menu: documents, save, close, quit.
#[test]
fn the_file_menu_is_laid_out_as_designed() {
    let expected = [
        "New [command seamwright.new]",
        "Open… [command seamwright.open]",
        "Open Recent >",
        "  note No recent files",
        "---",
        "Save [command seamwright.save]",
        "Save As… [command seamwright.save_as]",
        "---",
        "Close [command seamwright.close]",
        "---",
        "Quit [command shell.quit]",
    ];
    assert_eq!(menu_outline(Menu::File), expected);
}

/// The Edit menu: history, clipboard, delete, selection, preferences.
#[test]
fn the_edit_menu_is_laid_out_as_designed() {
    let expected = [
        "Undo [command seamwright.undo]",
        "Redo [command seamwright.redo]",
        "---",
        "Copy [command pattern.copy]",
        "Paste [tool pattern.paste_here]",
        "Paste in Place [command pattern.paste]",
        "Mirror Paste [command pattern.mirror_paste]",
        "---",
        "Delete [command seamwright.delete]",
        "---",
        "Select All Pieces [command pattern.select_all_pieces]",
        "Clear Selection [command canvas.clear_selection]",
        "Invert Selection [command pattern.invert_selection]",
        "Select Same… [command pattern.select_same]",
        "Select Next [command canvas.select_next]",
        "Select Previous [command canvas.select_previous]",
        "---",
        "Preferences… [command shell.preferences]",
    ];
    assert_eq!(menu_outline(Menu::Edit), expected);
}

/// The View menu: zoom, navigation, the Show and Snapping submenus, the panel list.
#[test]
fn the_view_menu_is_laid_out_as_designed() {
    let expected = [
        "Zoom In [command canvas.zoom_in]",
        "Zoom Out [command canvas.zoom_out]",
        "Zoom to Fit [command canvas.zoom_fit]",
        "Focus [command view.focus]",
        "Actual Size [command canvas.zoom_actual]",
        "Zoom To… [command canvas.zoom_to]",
        "---",
        "Pan at Edges While Dragging [command canvas.toggle_autopan]",
        "---",
        "Show >",
        "  Show Grid [command canvas.toggle_grid]",
        "  Grid Follows Zoom [command canvas.toggle_grid_auto]",
        "  Show Rulers [command canvas.toggle_rulers]",
        "  Show Guides [command canvas.toggle_guides]",
        "  Show Piece Names [command canvas.toggle_names]",
        "  Show Segment Lengths [command canvas.toggle_lengths]",
        "  Show Original Outline While Editing [command canvas.toggle_reference_outline]",
        "  Show Seams [command canvas.toggle_seams]",
        "  Check Seams [command canvas.toggle_check_seams]",
        "  ---",
        "  Grid Spacing… [command canvas.set_grid_spacing]",
        "  Piece Style… [command canvas.set_piece_style]",
        "  Internal Distances… [command canvas.set_distance_display]",
        "  Seam Difference… [command canvas.set_seam_difference]",
        "Snapping >",
        "  Snap to Pattern [command canvas.toggle_snap]",
        "  Snap to Grid [command canvas.toggle_grid_snap]",
        "  Snap to Guides [command canvas.toggle_guide_snap]",
        "  Smart Guides [command canvas.toggle_smart_guides]",
        "  Snap Moves [command view3d.toggle_move_snap]",
        "  Snap Turns [command view3d.toggle_turn_snap]",
        "  Snap Scaling [command view3d.toggle_scale_snap]",
        "  ---",
        "  Snap Step… [command canvas.set_snap_step]",
        "  Move Snap Step… [command view3d.set_move_step]",
        "  Turn Snap Step… [command view3d.set_turn_step]",
        "  Scale Snap Step… [command view3d.set_scale_step]",
        "---",
        "Camera >",
        "  Free Camera [command view3d.camera_free]",
        "  Top [command view3d.camera_top]",
        "  Bottom [command view3d.camera_bottom]",
        "  Front [command view3d.camera_front]",
        "  Back [command view3d.camera_back]",
        "  Left [command view3d.camera_left]",
        "  Right [command view3d.camera_right]",
        "  ---",
        "  Perspective [command view3d.projection_perspective]",
        "  Orthographic [command view3d.projection_orthographic]",
        "  ---",
        "  Origin Pivot [command view3d.pivot_origin]",
        "  Selection Pivot [command view3d.pivot_selection]",
        "  Smart Pivot [command view3d.pivot_smart]",
        "Named Views >",
        "  Save Current View [command scene.save_view]",
        "  Update to Current View [command scene.update_view]",
        "  Rename View… [command scene.rename_view]",
        "  Delete View [command scene.delete_view]",
        "Display Mode >",
        "  Wireframe [command view3d.display_wireframe]",
        "  Shaded [command view3d.display_shaded]",
        "  Lit [command view3d.display_lit]",
        "---",
        "Panels >",
        "  Objects [command shell.toggle_panel_0eed2b625a9219b5]",
        "  Properties [command shell.toggle_panel_48652a6b99658674]",
        "  Transform [command shell.toggle_panel_0aadb43ab331b403]",
        "  Notes [command shell.toggle_panel_069605bf42c39251]",
    ];
    assert_eq!(menu_outline(Menu::View), expected);
}

/// The Tools menu: modes, the Transform submenu, drawing tools, options, the Walk submenu and each test mod's automatic submenu.
#[test]
fn the_tools_menu_is_laid_out_as_designed() {
    let expected = [
        "Select Pieces [command canvas.mode_pieces]",
        "Edit Points [command canvas.mode_points]",
        "Edit Curvature [command canvas.mode_curvature]",
        "Measure [command canvas.mode_measure]",
        "Walk Pieces [command canvas.mode_walk]",
        "Transform >",
        "  Select Tool [command view3d.select_tool]",
        "  Move Tool [command view3d.gizmo_move]",
        "  Rotate Tool [command view3d.gizmo_rotate]",
        "  Scale Tool [command view3d.gizmo_scale]",
        "  Transform Tool [command view3d.gizmo_transform]",
        "  ---",
        "  World Axes [command view3d.axes_world]",
        "  Relative Axes [command view3d.axes_relative]",
        "---",
        "Polygon Piece [tool pattern.polygon]",
        "Rectangle Piece [tool pattern.rectangle]",
        "Ellipse Piece [tool pattern.ellipse]",
        "Freehand Piece [tool pattern.freehand]",
        "---",
        "Internal Polygon [tool pattern.internal_polygon]",
        "Internal Rectangle [tool pattern.internal_rectangle]",
        "Internal Ellipse [tool pattern.internal_ellipse]",
        "Perpendicular Line [tool pattern.perpendicular_line]",
        "---",
        "Round Corner [tool pattern.round_corner]",
        "---",
        "Lasso Selection [command canvas.toggle_lasso]",
        "---",
        "Walk >",
        "  Walk Forward [command canvas.walk_forward]",
        "  Walk Back [command canvas.walk_back]",
        "  Reverse Walk Direction [command canvas.walk_reverse]",
        "  Mirror Walking Piece [command canvas.walk_mirror]",
        "---",
        "pad >",
        "  Stamp [tool pad.stamp]",
        "  Trace [tool pad.trace]",
        "  Add Note [command pad.add_note]",
        "  Label File… [command pad.label_file]",
        "  Style Note… [command pad.style_note]",
        "  Add Pin [command pad.add_pin]",
        "  Fail [command pad.fail]",
    ];
    assert_eq!(menu_outline(Menu::Tools), expected);
}

/// Simulate, Reset Cloth, and the pin tool are in the 3D view's grid and in no menu; Simulate and
/// Reset Cloth are its last two items.
#[test]
fn simulate_reset_and_pin_are_in_the_3d_grid_and_no_menu() {
    let lines = menu_outline(Menu::Tools);
    assert!(!lines.iter().any(|line| line.contains("sim.")));
    assert!(!lines.iter().any(|line| line.contains("pin_tool")));
    let shell = Shell::start();
    let panel = PanelId::parse("view3d.main").unwrap();
    let items = shell.app().ui_registry().panel_toolbar_items(&panel);
    let grid: Vec<String> = items
        .iter()
        .map(|(action, _)| match action {
            Action::Command(id) => id.to_string(),
            Action::Tool(id) => id.to_string(),
        })
        .collect();
    let tail = ["sim.simulate", "sim.reset"].map(str::to_owned);
    assert!(grid.ends_with(&tail));
    assert!(grid.contains(&"view3d.pin_tool".to_owned()));
}

/// The Piece menu: creation, transforms with the Nudge submenu, locking.
#[test]
fn the_piece_menu_is_laid_out_as_designed() {
    let expected = [
        "New Piece >",
        "  New Rectangle Piece… [command pattern.create_rectangle]",
        "  New Ellipse Piece… [command pattern.create_ellipse]",
        "  New Circle Piece… [command pattern.create_circle]",
        "  New Polygon Piece… [command pattern.create_polygon]",
        "  New Spiral Piece… [command pattern.create_spiral]",
        "  New Freehand Piece… [command pattern.create_freehand]",
        "Internal >",
        "  Add Internal Rectangle… [command pattern.add_internal_rectangle]",
        "  Add Internal Ellipse… [command pattern.add_internal_ellipse]",
        "  Add Internal Circle… [command pattern.add_internal_circle]",
        "  Add Internal Polygon… [command pattern.add_internal_polygon]",
        "  Add Perpendicular Line… [command pattern.add_perpendicular_line]",
        "  Make Hole or Shape… [command pattern.set_contour_role]",
        "---",
        "Add Primitive >",
        "  Add Cone [command scene.add_cone]",
        "  Add Cube [command scene.add_cube]",
        "  Add Capsule [command scene.add_capsule]",
        "  Add Sphere [command scene.add_sphere]",
        "---",
        "Move… [command pattern.move]",
        "Rotate… [command pattern.rotate]",
        "Scale… [command pattern.scale]",
        "Flip… [command pattern.flip]",
        "Align… [command pattern.align]",
        "Distribute… [command pattern.distribute]",
        "Nudge >",
        "  Nudge Left [command canvas.nudge_left]",
        "  Nudge Right [command canvas.nudge_right]",
        "  Nudge Up [command canvas.nudge_up]",
        "  Nudge Down [command canvas.nudge_down]",
        "  ---",
        "  Nudge Left Far [command canvas.nudge_left_large]",
        "  Nudge Right Far [command canvas.nudge_right_large]",
        "  Nudge Up Far [command canvas.nudge_up_large]",
        "  Nudge Down Far [command canvas.nudge_down_large]",
        "  ---",
        "  Nudge Steps… [command canvas.set_nudge_steps]",
        "---",
        "Lock Selected [command pattern.lock_selection]",
        "Lock All… [command pattern.lock_all]",
        "Unlock All [command pattern.unlock_all]",
    ];
    assert_eq!(menu_outline(Menu::Piece), expected);
}

/// The Draft menu: points, curves and the Guides submenu.
#[test]
fn the_draft_menu_is_laid_out_as_designed() {
    let expected = [
        "Add Point… [command pattern.add_point]",
        "Split Segment… [command pattern.split_segment]",
        "Add Point at Intersection… [command pattern.add_point_at_intersection]",
        "Add Curve Point… [command pattern.add_curve_point]",
        "Convert Point… [command pattern.convert_point]",
        "Set Handle… [command pattern.set_handle]",
        "---",
        "Bend Segment… [command pattern.bend_segment]",
        "Scale Curvature… [command pattern.scale_curvature]",
        "Round Corner… [command pattern.smooth_corner]",
        "Reduce Curve Points… [command pattern.reduce_points]",
        "Straighten Segment [command pattern.straighten_segment]",
        "Bezier to Curve Points… [command pattern.curve_to_curve_points]",
        "---",
        "Guides >",
        "  Add Guide… [command pattern.add_guide]",
        "  Guide Along Segment [command pattern.add_guide_along_segment]",
        "  Guide Through Points [command pattern.add_guide_through_points]",
        "  Move Guide… [command pattern.move_guide]",
        "  Flip Guide [command pattern.flip_guide]",
        "  Offset Guide… [command pattern.offset_guides]",
        "  Delete All Guides [command pattern.delete_all_guides]",
    ];
    assert_eq!(menu_outline(Menu::Draft), expected);
}

/// The Sewing menu: the tools that sew, then the command that changes seams.
#[test]
fn the_sewing_menu_is_laid_out_as_designed() {
    let expected = [
        "Sew [tool sewing.sew_tool]",
        "Free Sew [tool sewing.free_sew_tool]",
        "Reverse Seam [command sewing.reverse]",
    ];
    assert_eq!(menu_outline(Menu::Sewing), expected);
}

/// The Window menu: document switching, the Layouts submenu, panel focus.
#[test]
fn the_window_menu_is_laid_out_as_designed() {
    let expected = [
        "Next Document [command shell.next_document]",
        "Previous Document [command shell.previous_document]",
        "document 1. Untitled",
        "---",
        "Layouts >",
        "  note No saved layouts",
        "  ---",
        "  Save Layout… [command shell.save_layout]",
        "  Reset Layout [command shell.reset_layout]",
        "Focus Next Panel [command shell.focus_next_panel]",
    ];
    assert_eq!(menu_outline(Menu::Window), expected);
}

/// The Help menu: the command palette.
#[test]
fn the_help_menu_is_laid_out_as_designed() {
    let expected = ["Command Palette… [command shell.command_palette]"];
    assert_eq!(menu_outline(Menu::Help), expected);
}
