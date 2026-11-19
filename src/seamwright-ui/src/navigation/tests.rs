// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the navigation mapping: its defaults and its conflicts.

use super::*;

/// By default the middle button pans, Shift with it orbits, zoom has no drag and the wheel
/// zooms.
#[test]
fn defaults_pan_with_the_middle_button_and_orbit_with_shift() {
    let n = NavigationMap::default();
    assert_eq!(
        n.pan,
        Some(DragGesture {
            button: PointerButton::Middle,
            modifiers: Modifiers::default(),
            held_key: None
        })
    );
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert_eq!(
        n.orbit,
        Some(DragGesture {
            button: PointerButton::Middle,
            modifiers: shift,
            held_key: None
        })
    );
    assert_eq!(n.zoom, None);
    assert_eq!(n.wheel, WheelAction::Zoom);
    assert!(n.conflicts().is_empty());
}

/// Two actions with the same gesture are one conflict, listed in action order.
#[test]
fn equal_gestures_are_reported_as_conflicts() {
    let mut n = NavigationMap::default();
    n.set_gesture(NavAction::Orbit, n.pan);
    assert_eq!(n.gesture(NavAction::Orbit), n.gesture(NavAction::Pan));
    assert_eq!(n.conflicts(), [(NavAction::Pan, NavAction::Orbit)]);
    n.set_gesture(NavAction::Zoom, n.pan);
    assert_eq!(
        n.conflicts(),
        [
            (NavAction::Pan, NavAction::Zoom),
            (NavAction::Pan, NavAction::Orbit),
            (NavAction::Zoom, NavAction::Orbit)
        ]
    );
}
