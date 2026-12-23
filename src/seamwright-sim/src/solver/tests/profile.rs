// SPDX-License-Identifier: GPL-3.0-only
//! The scopes a solver step records in a build that profiles.

use glam::dvec3;

use super::{cotton_solver, piece, rectangle};

/// The lines of the summary of `text` for the frame and the thread that marks it, each cut after
/// its call count: the indentation, the scope's name, its group and its calls. The lines of other
/// threads follow these in the summary and are left out: tests that run beside this one step
/// solvers of their own.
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

/// The lines of `lines` that start with `start`.
fn starting<'a>(lines: &'a [String], start: &str) -> Vec<&'a str> {
    lines
        .iter()
        .filter(|line| line.starts_with(start))
        .map(String::as_str)
        .collect()
}

/// Five steps, one in each frame, give five frames and the tree of the step's parts. A build that
/// does not profile records nothing.
#[test]
fn a_solver_step_records_its_parts() {
    let mesh = rectangle(200.0, 200.0, 20.0);
    let mut solver = cotton_solver(piece(&mesh, |p| dvec3(p.x, p.y + 100.0, 0.0), |_| false));
    let session = seamwright_prof::start(seamwright_prof::SessionConfig {
        groups: Some(vec!["sim".to_owned()]),
        ..seamwright_prof::SessionConfig::default()
    });
    let mut newton = 0;
    let mut cg = 0;
    for _ in 0..5 {
        seamwright_prof::frame!();
        let report = solver.step();
        newton += report.newton_iterations;
        cg += report.cg_iterations;
    }
    let text = session.finish();
    assert_eq!(text.is_some(), seamwright_prof::ENABLED);
    let Some(text) = text else {
        return;
    };
    let mut lines = summary(&text);
    // A contact candidate set is built inside the search or swept check that finds the set at
    // hand too narrow, so which steps hold that scope depends on the motion.
    let built = lines.len();
    lines.retain(|l| !l.trim_start().starts_with("contact.candidates "));
    assert!(lines.len() < built, "no candidate set was built");
    assert_eq!(lines[0], "frame - 5");
    assert_eq!(lines[1], "  solver.step sim 5");
    assert_eq!(lines[2], "    predict sim 5");
    assert_eq!(lines[3], "      contact.detect sim 5");
    assert_eq!(lines[4], "      contact.sweep sim 5");
    assert_eq!(lines[5], format!("    newton sim {newton}"));
    assert_eq!(lines[6], format!("      contact.search sim {newton}"));
    assert_eq!(lines[7], format!("      contact.pairs sim {newton}"));
    assert_eq!(lines[8], format!("      assemble sim {newton}"));
    assert_eq!(
        starting(&lines, "        assemble."),
        [
            format!("        assemble.inertia_contact sim {newton}"),
            format!("        assemble.elements sim {newton}"),
            format!("        assemble.pins sim {newton}"),
            format!("        assemble.membrane sim {newton}"),
            format!("        assemble.bending sim {newton}"),
            format!("        assemble.pairs sim {newton}"),
        ]
    );
    assert_eq!(
        starting(&lines, "      linear.solve"),
        [format!("      linear.solve sim {newton}")]
    );
    // A solve multiplies, preconditions and deflates once before its loop and once in each
    // iteration.
    assert_eq!(
        starting(&lines, "        linear."),
        [
            format!("        linear.setup sim {newton}"),
            format!("        linear.multiply sim {}", newton + cg),
            format!("        linear.precondition sim {}", newton + cg),
            format!("        linear.deflate sim {}", newton + cg),
        ]
    );
    assert_eq!(
        starting(&lines, "          membrane."),
        [
            format!("          membrane.compute sim {newton}"),
            format!("          membrane.add sim {newton}"),
        ]
    );
    // The swept check of each Newton move comes right after the solve and its parts, before the
    // line search.
    assert_eq!(
        starting(&lines, "      contact.sweep"),
        [
            "      contact.sweep sim 5".to_owned(),
            format!("      contact.sweep sim {newton}")
        ]
    );
    let solve = lines
        .iter()
        .position(|l| l.starts_with("      linear.solve"));
    let sweep = lines
        .iter()
        .rposition(|l| l.starts_with("      contact.sweep"));
    let search = lines
        .iter()
        .position(|l| l.starts_with("      line_search"));
    let (Some(solve), Some(sweep), Some(search)) = (solve, sweep, search) else {
        panic!("a scope is missing: {lines:?}");
    };
    assert!(solve < sweep && sweep + 1 == search, "{lines:?}");
    assert!(
        lines[solve + 1..sweep]
            .iter()
            .all(|l| l.starts_with("        ")),
        "{lines:?}"
    );
    assert_eq!(
        starting(&lines, "      line_search"),
        [format!("      line_search sim {newton}")]
    );
    assert_eq!(starting(&lines, "        energy sim").len(), 1);
    assert_eq!(
        starting(&lines, "      update"),
        [format!("      update sim {newton}")]
    );
    assert_eq!(
        starting(&lines, "    finish_step"),
        ["    finish_step sim 5"]
    );
    let frames = text
        .lines()
        .skip_while(|line| !line.starts_with("# frames (ms)"))
        .skip(2)
        .take_while(|line| !line.is_empty())
        .count();
    assert_eq!(frames, 5);
}

/// Building a solver records the scan of its start positions. A build that does not profile
/// records nothing.
#[test]
fn building_a_solver_records_its_start_scan() {
    // Pass: a session around the build of one solver, in one frame, gives the frame and one
    // `contact.start_scan` under it.
    let mesh = rectangle(200.0, 200.0, 20.0);
    let session = seamwright_prof::start(seamwright_prof::SessionConfig {
        groups: Some(vec!["sim".to_owned()]),
        ..seamwright_prof::SessionConfig::default()
    });
    seamwright_prof::frame!();
    let _solver = cotton_solver(piece(&mesh, |p| dvec3(p.x, p.y + 100.0, 0.0), |_| false));
    let text = session.finish();
    assert_eq!(text.is_some(), seamwright_prof::ENABLED);
    let Some(text) = text else {
        return;
    };
    assert_eq!(summary(&text), ["frame - 1", "  contact.start_scan sim 1"]);
}
