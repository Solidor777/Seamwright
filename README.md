# Seamwright

Seamwright is open-source desktop software for drafting sewing patterns, sewing them virtually and draping them on a body with cloth simulation. It is built in Rust with wgpu and egui.

## Requirements

- On Linux in an X11 session, install the system library `libxkbcommon-x11` (the Debian and Ubuntu package is `libxkbcommon-x11-0`). The window toolkit loads it at start: on a Linux test machine without it, a small program built with the same toolkit stopped with the message "Library libxkbcommon-x11.so could not be loaded".

## Licence

Seamwright is licensed `GPL-3.0-only`. The full text is in `LICENSE`.

Every authored source file starts with the line `// SPDX-License-Identifier: GPL-3.0-only`; stylesheets carry the same identifier in a block comment. `package.json` and the Cargo package manifests declare the same licence.

## Attribution

Icons: Font Awesome Free 7.3.1 by Fonticons, Inc. (https://fontawesome.com). Icons CC BY 4.0, font SIL OFL 1.1.

Program icon: src/seamwright-ui/assets/app-icon/app-icon.svg, its PNG rendering beside it and src/seamwright/assets/app-icon.ico are the project's own, GPL-3.0-only.

Cloth contact: src/seamwright-sim/src/cloth_contact/distance.rs, proximity.rs, cubic.rs, barrier.rs, accd.rs and friction.rs are Rust translations of files of ppf-contact-solver by Ryoichi Ando (https://github.com/st-tech/ppf-contact-solver, branch sigasia-2024, commit 5708074184c1e3cd206b08982ada63311f32b6c4), and card/contact.wgsl there holds WGSL translations of parts of its distance and swept-check code, all Apache-2.0, changed from the original.

- Each ported file keeps its original copyright and licence header, and gets a line in this section and an entry in `docs/PROVENANCE.md` in the same commit.
- A bundled third-party asset, such as a font or an icon, is listed in `docs/PROVENANCE.md` with its origin and licence.
- The commercial reference program is studied only through its public manual and its file format.
