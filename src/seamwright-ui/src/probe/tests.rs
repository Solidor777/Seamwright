// SPDX-License-Identifier: GPL-3.0-only
//! The inspection plugin inside the window-test fixture: control list, click, drag and picture.

use std::sync::mpsc;

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_inspection::{InspectionPlugin, Request, Response};

use crate::fixtures::Shell;

/// Registers the plugin, which the fixture's context does not carry.
fn plug_in(shell: &Shell) {
    shell.context().add_plugin(InspectionPlugin::new(None));
}

/// Submits `request` and returns the receiver of its one answer.
fn submit(shell: &Shell, request: Request) -> mpsc::Receiver<Response> {
    let (sender, receiver) = mpsc::channel();
    shell
        .context()
        .with_plugin::<InspectionPlugin, _>(|plugin| {
            plugin.submit(request, move |response| {
                let _ = sender.send(response);
            });
        });
    receiver
}

/// Runs up to `limit` frames and returns the answer when it arrives, with the frames it took.
fn answer(
    shell: &mut Shell,
    receiver: &mpsc::Receiver<Response>,
    limit: usize,
) -> Option<(Response, usize)> {
    for frame in 1..=limit {
        shell.frame();
        if let Ok(response) = receiver.try_recv() {
            return Some((response, frame));
        }
    }
    None
}

/// Feeds `events` into one frame and waits for the plugin to say it ran them.
fn apply(shell: &mut Shell, events: Vec<Event>) {
    let receiver = submit(shell, Request::ApplyEvents { events });
    let (response, _) = answer(shell, &receiver, 10).expect("the events were run");
    assert!(matches!(response, Response::Done));
}

/// Every named control with its rectangle, from the plugin's control list.
fn controls(shell: &mut Shell) -> Vec<(String, egui::Rect)> {
    let receiver = submit(shell, Request::GetTree);
    let (response, _) = answer(shell, &receiver, 10).expect("the tree was answered");
    let Response::Tree { accesskit, .. } = response else {
        panic!("not a tree");
    };
    let nodes = accesskit.expect("the tree has nodes").nodes;
    nodes
        .iter()
        .filter_map(|(_, node)| {
            let bounds = node.bounds()?;
            let rect = egui::Rect::from_min_max(
                Pos2::new(bounds.x0 as f32, bounds.y0 as f32),
                Pos2::new(bounds.x1 as f32, bounds.y1 as f32),
            );
            Some((node.label()?.to_owned(), rect))
        })
        .collect()
}

/// The rectangle of the control labelled `label`.
fn control(shell: &mut Shell, label: &str) -> Option<egui::Rect> {
    let named = controls(shell);
    named
        .iter()
        .find(|(name, _)| name == label)
        .map(|(_, rect)| *rect)
}

/// A pointer button event.
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    }
}

/// A key press or release.
fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::default(),
    }
}

/// A click on the File entry of the menu bar, sent through the plugin, opens the menu.
#[test]
fn a_plugin_click_opens_the_file_menu() {
    let mut shell = Shell::start();
    plug_in(&shell);
    let file = control(&mut shell, "File").expect("the control list names File");
    let at = file.center();
    let closed = controls(&mut shell).len();
    apply(&mut shell, vec![Event::PointerMoved(at)]);
    apply(&mut shell, vec![button(at, true)]);
    apply(&mut shell, vec![button(at, false)]);
    assert!(controls(&mut shell).len() > closed);
}

/// A ten point drag through the plugin, one submit per point, draws a rectangle on the canvas.
#[test]
fn a_plugin_drag_draws_a_rectangle() {
    let mut shell = Shell::start();
    plug_in(&shell);
    let canvas = control(&mut shell, "Pattern canvas").expect("the control list names the canvas");
    apply(&mut shell, vec![key(Key::R, true)]);
    apply(&mut shell, vec![key(Key::R, false)]);
    let from = canvas.lerp_inside(egui::vec2(0.3, 0.3));
    let to = canvas.lerp_inside(egui::vec2(0.6, 0.5));
    apply(&mut shell, vec![Event::PointerMoved(from)]);
    apply(&mut shell, vec![button(from, true)]);
    for step in 1..10 {
        let at = from + (to - from) * (step as f32 / 9.0);
        apply(&mut shell, vec![Event::PointerMoved(at)]);
    }
    apply(&mut shell, vec![button(to, false)]);
    shell.step();
    assert_eq!(shell.app().canvas_status().unwrap().drawn_pieces, 1);
}

/// A picture request in a fixture with no renderer gets no answer in a hundred frames.
#[test]
fn a_picture_request_has_no_answer_without_a_renderer() {
    let mut shell = Shell::start();
    plug_in(&shell);
    let receiver = submit(
        &shell,
        Request::GetScreenshot {
            pixels_per_point: Some(1.0),
        },
    );
    assert!(answer(&mut shell, &receiver, 100).is_none());
}
