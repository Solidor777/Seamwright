// SPDX-License-Identifier: GPL-3.0-only
//! The bundled icon font and the icons the interface draws from it.
//!
//! The font is the solid style of the free edition of an open icon set, shipped under the
//! assets folder with its licence. Each icon is one private-use code point of that font.

#[cfg(test)]
mod tests;

/// The name of the font family that holds the icon font.
pub(crate) const ICON_FAMILY: &str = "icons";

/// The bytes of the bundled icon font.
const ICON_FONT: &[u8] = include_bytes!("../assets/font-awesome/fa-solid-900.otf");

/// An icon: the code point of its glyph in the bundled icon font.
///
/// # Examples
///
/// ```
/// use seamwright_ui::Icon;
///
/// assert_eq!(Icon::SAVE.0, '\u{f0c7}');
/// assert!(Icon::ALL.contains(&Icon::SAVE));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon(pub char);

impl Icon {
    /// A blank file, for the new command.
    pub const NEW: Icon = Icon('\u{f15b}');
    /// An open folder, for the open command.
    pub const OPEN: Icon = Icon('\u{f07c}');
    /// A floppy disk, for the save command.
    pub const SAVE: Icon = Icon('\u{f0c7}');
    /// An arrow turning left, for the undo command.
    pub const UNDO: Icon = Icon('\u{f2ea}');
    /// An arrow turning right, for the redo command.
    pub const REDO: Icon = Icon('\u{f2f9}');
    /// A magnifying glass, for the command palette.
    pub const PALETTE: Icon = Icon('\u{f002}');
    /// A gear, for the preferences window.
    pub const PREFERENCES: Icon = Icon('\u{f013}');

    /// Every icon the interface ships.
    pub const ALL: [Icon; 7] = [
        Icon::NEW,
        Icon::OPEN,
        Icon::SAVE,
        Icon::UNDO,
        Icon::REDO,
        Icon::PALETTE,
        Icon::PREFERENCES,
    ];
}

/// Adds the icon font to `ctx` as the font family named by `ICON_FAMILY`. The default fonts of
/// the other families stay.
pub(crate) fn install_fonts(ctx: &egui::Context) {
    let family = egui::epaint::text::InsertFontFamily {
        family: egui::FontFamily::Name(ICON_FAMILY.into()),
        priority: egui::epaint::text::FontPriority::Highest,
    };
    let data = egui::FontData::from_static(ICON_FONT);
    ctx.add_font(egui::FontInsert::new(ICON_FAMILY, data, vec![family]));
}
