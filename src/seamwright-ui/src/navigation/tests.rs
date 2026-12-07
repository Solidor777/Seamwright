// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the navigation mapping: its defaults and its conflicts.

use super::*;

/// By default the middle button pans, the secondary button orbits with no modifier or held key,
/// zoom has no drag, the wheel zooms and a side-camera orbit does nothing.
#[test]
fn the_default_orbit_is_a_plain_right_drag() {
    let n = NavigationMap::default();
    assert_eq!(
        n.orbit,
        Some(DragGesture {
            button: PointerButton::Secondary,
            modifiers: Modifiers::default(),
            held_key: None
        })
    );
    assert_eq!(n.zoom, None);
    assert_eq!(n.wheel, WheelAction::Zoom);
    assert!(!n.orbit_side_switches_free);
}

/// The default pan is a plain middle drag, and no two default gestures are equal.
#[test]
fn the_default_gestures_do_not_conflict() {
    let n = NavigationMap::default();
    assert_eq!(
        n.pan,
        Some(DragGesture {
            button: PointerButton::Middle,
            modifiers: Modifiers::default(),
            held_key: None
        })
    );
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
