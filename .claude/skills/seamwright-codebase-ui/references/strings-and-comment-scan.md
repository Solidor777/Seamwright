# Strings and the comment scan

The comment scan reads every string literal, declared identifier and file base name in the crate, test code included. The shapes it refuses are in `.claude/comment-scan-patterns.txt`.

- **Banned literal shapes.** A string that is honest but trips the scan gets a proposed entry in `.claude/comment-scan-allowlist.toml` for that file and exact text, and the owner rules on it. Never reword, split or assemble a string to hide it.
