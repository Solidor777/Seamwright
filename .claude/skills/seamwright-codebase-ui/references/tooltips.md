# Tooltips

## Where a tooltip comes from

- `CommandDef` (set with `CommandDef::with_tip`), `ToolDef`, `PanelDef`, `ParamDef` and `ChoiceOption` each have `tip: String`, English, empty for none.
- `Strings` reads the table line first and the item's own tip second: `tip.command.<id>`, `tip.tool.<id>`, `tip.panel.<id>`, `tip.param.<owner>.<owner id>.<param>` and `tip.choice.<owner>.<owner id>.<param>.<option id>`.
- A tool prompt's tooltip is the line `tip.message.<key>` of the prompt's message and has no English outside the table.
- A fixed control of the interface takes its tip from a `Text` variant, keyed by the variant's row in `define_texts!`. The key has no required form: `tip.prefs.theme_system`, `prefs.cloth_solver_tooltip`, `tool.cancel_tip`, `field.list_hint`.
- `labels::command_tip` gives a show-or-hide command the tooltip of its panel.

## Showing one

- `labels::tipped(response, tip)` shows the tip on hover, on an enabled or a disabled control, and nothing for an empty tip.
- A menu entry, a top bar list's entry, a command palette row and a data panel's command button show the reason in place of the tip while off. A tool bar or panel grid button shows its name and shortcut, then on a new line the reason when it is off, else the tip. A greyed top bar list shows its name, then on a new line the reason of its first entry that has one.
- `labels::disabled_reason` gives a command's reason translated.

## Keys

- `strings/tests.rs` requires every built-in table to hold the `tip.` line of each built-in item with a non-empty tip, and fails on an English `tip.` line whose item does not exist.
