# Strings and the comment scan

The comment scan reads every string literal, declared identifier and file base name in the crate, test code included. The shapes it refuses are in `.claude/comment-scan-patterns.txt`.

- **Banned literal shapes.** A string that is honest but trips the scan gets a proposed entry in `.claude/comment-scan-allowlist.toml` for that file and exact text, and the owner rules on it. Never reword, split or assemble a string to hide it.

- **Only some errors are translated.** `labels::command_error_text` translates `CommandError::Failed`; `tool_error_text` translates `ToolError::Rejected` and a `ToolError::Command` through the first. Every other variant shows its English `Display` text in the status line.
- **An unknown language.** `Strings::new` selects English and logs a warning for a language with no table. `Strings::set_language` returns false for one and changes nothing. `ShellApp::new` builds `Strings` for English and then calls `set_language` with the saved preference, ignoring the result, so a saved unknown language leaves the shell in English and logs nothing.
