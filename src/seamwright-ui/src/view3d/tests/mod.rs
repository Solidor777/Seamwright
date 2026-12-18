// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the 3D view: the selection rule of a click, picking and the transform gizmo in the shell.

use seamwright_doc::ObjectId;

use super::after_click;
use super::view::after_box;

mod bar;
mod box_select;
mod camera;
mod cloth;
mod commands;
mod direct_drag;
mod focus;
mod gizmo;
mod grab;
mod hidden_line;
mod menu;
mod navigation;
mod picking;
mod pieces;
mod pin_points;
mod pins;
mod readout;
mod row;
mod sim_modes;
mod slots;
mod tools;
mod views;

/// The object with the raw id `raw`.
fn id(raw: u64) -> ObjectId {
    ObjectId::from_raw(raw).unwrap()
}

/// Without toggling, the hit alone is selected, and a click on nothing clears the selection.
#[test]
fn a_plain_click_selects_the_hit_alone() {
    let (a, b) = (id(1), id(2));
    assert_eq!(after_click(&[a], Some(b), false), vec![b]);
    assert!(after_click(&[a, b], None, false).is_empty());
}

/// Toggling adds a hit that is not selected and removes one that is, keeping the rest, and a
/// click on nothing keeps the selection.
#[test]
fn a_toggling_click_adds_or_removes_the_hit() {
    let (a, b, c) = (id(1), id(2), id(3));
    assert_eq!(after_click(&[a, b], Some(c), true), vec![a, b, c]);
    assert_eq!(after_click(&[a, b, c], Some(b), true), vec![a, c]);
    assert_eq!(after_click(&[a, b], None, true), vec![a, b]);
}

/// A box replaces the selection with the boxed objects, or with Shift adds them after it.
#[test]
fn after_box_replaces_the_selection_or_adds_to_it() {
    assert_eq!(
        after_box(&[id(1)], &[id(2), id(3)], false),
        vec![id(2), id(3)]
    );
    assert_eq!(
        after_box(&[id(1), id(2)], &[id(2), id(3)], true),
        vec![id(1), id(2), id(3)]
    );
    assert_eq!(after_box(&[id(1)], &[], false), Vec::<ObjectId>::new());
    assert_eq!(after_box(&[id(1)], &[], true), vec![id(1)]);
}
