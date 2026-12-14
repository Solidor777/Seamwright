// SPDX-License-Identifier: GPL-3.0-only
//! The timer groups of the renderers: processor time in `render`, GPU time in `gpu`.

seamwright_prof::group!(pub RENDER, "render");

#[cfg(feature = "profile")]
seamwright_prof::group!(pub(crate) GPU, "gpu");
