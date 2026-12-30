// SPDX-License-Identifier: GPL-3.0-only
//! Puts the program's icon into the Windows executable file. Does nothing for other targets.

/// Compiles the icon resource and links it into the executable.
fn main() {
    embed_resource::compile("assets/app-icon.rc", embed_resource::NONE)
        .manifest_required()
        .expect("the icon resource compiles with the Windows resource compiler");
}
