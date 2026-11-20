# Exit tests

`app/tests/exit.rs` holds the shell's end-to-end tests. Read it before adding a command, a menu placement or a panel.

- **Pointer and keys only.** The tests click by position (`Shell::click`, `secondary_click`, `type_into`, `choose`), type text and press keys. They never use an accessibility action (`click_accesskit`, `set_value`, `Shell::focus`); those are for unit tests. `Node::click` sends a pointer press at the node's centre, so a node under a dialog's backdrop does not receive it.
- **Cases.** `cases()` has one `Case` per non-internal command of the registry over `PadMod`, checked against `Before`, a snapshot taken after the setup. A new command needs a case, or `every_listed_command_has_an_exit_case` fails. A command that opens a prompt gets its values in `Case::answering`, labelled as the prompt labels them.
- **Routes.** Menu (every menu and submenu opened by a click, the path from `Shell::menu_path`, which reads the menu bar's own entries), palette (opened by its shortcut, the full name typed, Enter) and shortcut (a spare `Mod+Alt+Shift+<letter>` is bound to a command with none). Each route runs in the default window and in 800 by 600 logical pixels.
- **Probe.** `a_click_on_a_control_behind_a_dialog_runs_nothing` shows the harness can fail: a click on a covered toolbar button runs nothing.
- **Fixtures.** `Shell::menu_path`, `palette_label`, `prompt_open` and `answer_prompt` are in `fixtures.rs`; they read `ShellApp::menu_path`, `command_name`, `prompt_open` and `layout_names`, and `MenuBar::path_to` finds the path.
