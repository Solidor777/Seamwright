// SPDX-License-Identifier: GPL-3.0-only
//! Tests of the parameter prompt's Suggest button.

use glam::dvec2;
use seamwright_cmd::CommandId;
use seamwright_doc::Value;

use crate::fixtures::Shell;

/// Clicking Suggest in the reduce prompt fills the ratio field with the ratio the command's
/// suggestion function proposes for the open document and its selection.
#[test]
fn suggest_fills_the_ratio_the_command_proposes() {
    let mut shell = Shell::start();
    let samples: Vec<Value> = (0..360)
        .map(|i| {
            let angle = f64::from(i).to_radians();
            Value::Point(dvec2(50.0 * angle.cos(), 50.0 * angle.sin()))
        })
        .collect();
    let params = [
        ("samples", Value::List(samples)),
        ("tolerance", Value::mm(0.01)),
    ];
    shell.run_pattern("pattern.create_freehand", &params);
    let id = CommandId::parse("pattern.reduce_points").unwrap();
    let open = shell.app().session().active_document().unwrap();
    let suggest = shell
        .app()
        .session()
        .registry()
        .command(&id)
        .unwrap()
        .suggest
        .unwrap();
    let proposed = suggest(
        open.editor().document(),
        open.selection(),
        &seamwright_doc::ParamValues::new(),
    )
    .unwrap();
    let Some(Value::Number {
        value: expected, ..
    }) = proposed
        .get(&seamwright_doc::ParamName::new("ratio").unwrap())
        .cloned()
    else {
        panic!("the suggestion holds a ratio");
    };
    let label = shell.palette_label("pattern.reduce_points");
    shell.press("Mod+Shift+P");
    shell.type_text(&label);
    shell.press("Enter");
    assert!(shell.prompt_open());
    assert_eq!(shell.field_number("Ratio"), Some(0.5));
    shell.click("Suggest");
    let shown = shell.field_number("Ratio").unwrap();
    assert!(
        (shown - expected).abs() < 1e-6,
        "{shown} differs from {expected}"
    );
    assert!(shown < 0.5);
}
