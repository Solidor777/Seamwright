// SPDX-License-Identifier: GPL-3.0-only
//! The profile as text.

use std::fmt::Write;

use super::Dump;

/// The number of the file format, written in the first line.
pub(crate) const FORMAT_VERSION: u32 = 1;

/// `text` as one field of a line: white space becomes `_`, so fields split on spaces.
pub(crate) fn field(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_whitespace() { '_' } else { c })
        .collect()
}

/// The profile of `dump` as text: the first line, then the names, the threads and the spans.
pub(crate) fn render(dump: &Dump) -> String {
    let mut text = format!("# seamwright profile {FORMAT_VERSION}\n");
    text.push_str("\n# names: id group name\n");
    for (id, (group, name)) in dump.names.iter().enumerate() {
        let _ = writeln!(text, "{id} {} {}", field(group), field(name));
    }
    text.push_str("\n# threads: id name\n");
    for (id, track) in dump.tracks.iter().enumerate() {
        let _ = writeln!(text, "{id} {}", field(&track.name));
    }
    text.push_str("\n# spans: thread name depth start-delta-ns length-ns [sender]\n");
    for (id, track) in dump.tracks.iter().enumerate() {
        let mut last = dump.started_ns;
        for span in &track.spans {
            let delta = span.start_ns.saturating_sub(last);
            last = span.start_ns;
            let _ = writeln!(
                text,
                "{id} {} {} {delta} {}",
                span.name, span.depth, span.len_ns
            );
        }
    }
    text
}
