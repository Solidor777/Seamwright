// SPDX-License-Identifier: GPL-3.0-only
//! Tests for the scopes the shell records in a build that profiles.

use crate::fixtures::Shell;

/// The lines of the summary of `text` for the frame and the thread that marks it, each cut after
/// its call count: the indentation, the scope's name, its group and its calls. The lines of other
/// threads follow these in the summary and are left out: tests that run beside this one draw
/// shells of their own.
fn summary(text: &str) -> Vec<String> {
    text.lines()
        .skip_while(|line| !line.starts_with("# summary"))
        .skip(1)
        .take_while(|line| !line.is_empty() && !line.starts_with("  ["))
        .map(|line| {
            let indent = line.len() - line.trim_start().len();
            let fields: Vec<&str> = line.split_whitespace().take(3).collect();
            format!("{}{}", &line[..indent], fields.join(" "))
        })
        .collect()
}

/// Three frames of the shell give three frames in the profile, each with the interface scope and
/// the scopes inside it, down to the panels of the dock.
#[test]
fn a_window_frame_records_the_interface_tree() {
    let mut shell = Shell::start();
    let session = seamwright_prof::start(seamwright_prof::SessionConfig {
        groups: Some(vec!["ui".to_owned()]),
        ..seamwright_prof::SessionConfig::default()
    });
    for _ in 0..3 {
        seamwright_prof::frame!();
        shell.frame();
    }
    let text = session.finish().unwrap();
    let lines = summary(&text);
    let at = |line: &str| {
        lines
            .iter()
            .position(|held| held == line)
            .unwrap_or_else(|| panic!("no line {line:?} in {lines:#?}"))
    };
    assert!(text.contains("\n# frames 3; "), "{text}");
    assert_eq!(lines[0], "frame - 3");
    assert_eq!(lines[1], "  interface ui 3");
    let draw = at("    draw ui 3");
    let dock = at("      dock ui 3");
    let canvas = at("        panel_draw.canvas.pattern ui 3");
    let answers = at("    answers ui 3");
    assert!(draw < dock && dock < canvas && canvas < answers);
    at("      menu_bar ui 3");
    at("      status_bar ui 3");
    at("      dialogs ui 3");
    at("    sim.sync ui 3");
    at("    autosave ui 3");
}
