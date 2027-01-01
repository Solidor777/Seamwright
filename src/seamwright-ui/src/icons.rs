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

/// The name of the font that supplies the modifier-key symbols the macOS shortcut labels use.
const SYMBOL_FONT_NAME: &str = "modifier-symbols";

/// The bytes of the bundled symbol font. It draws the command, option and shift key symbols,
/// which neither the toolkit's default fonts nor the icon font hold.
const SYMBOL_FONT: &[u8] =
    include_bytes!("../assets/noto-sans-symbols-2/NotoSansSymbols2-Regular.ttf");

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
    /// An arrow pointer, for the piece selection mode and the Select tool.
    pub const ARROW_POINTER: Icon = Icon('\u{f245}');
    /// A Bezier curve with its handles, for the point editing mode.
    pub const BEZIER_CURVE: Icon = Icon('\u{f55b}');
    /// A polygon with corner marks, for the polygon tool.
    pub const DRAW_POLYGON: Icon = Icon('\u{f5ee}');
    /// A square with sharp corners, for the rectangle tool.
    pub const SQUARE_FULL: Icon = Icon('\u{f45c}');
    /// A circle outline, for the ellipse tool.
    pub const CIRCLE: Icon = Icon('\u{f111}');
    /// A signature scribble, for the freehand tool.
    pub const SIGNATURE: Icon = Icon('\u{f5b7}');
    /// A circle with a centre dot, for the circle piece command.
    pub const CIRCLE_DOT: Icon = Icon('\u{f192}');
    /// A spiral storm symbol, for the spiral piece command.
    pub const HURRICANE: Icon = Icon('\u{f751}');

    /// A pen nib, for the internal polygon tool.
    pub const PEN_NIB: Icon = Icon('\u{f5ad}');
    /// A square with a plus, for the internal rectangle tool.
    pub const SQUARE_PLUS: Icon = Icon('\u{f0fe}');
    /// A circle with a plus, for the internal ellipse tool.
    pub const CIRCLE_PLUS: Icon = Icon('\u{f055}');
    /// A combined ruler, for the perpendicular line tool.
    pub const RULER_COMBINED: Icon = Icon('\u{f546}');

    /// A circle with one half outlined, for the round corner tool.
    pub const CIRCLE_HALF_STROKE: Icon = Icon('\u{f042}');

    /// A clipboard, for the paste tool.
    pub const PASTE: Icon = Icon('\u{f0ea}');
    /// Two chain links, for the Sew tool.
    pub const LINK: Icon = Icon('\u{f0c1}');
    /// Two arrows meeting lines, for the Free Sew tool.
    pub const ARROWS_LEFT_RIGHT_TO_LINE: Icon = Icon('\u{e4ba}');
    /// A location pin, for the add point command.
    pub const LOCATION_DOT: Icon = Icon('\u{f3c5}');
    /// A route with two end marks, for the add curve point command.
    pub const ROUTE: Icon = Icon('\u{f4d7}');
    /// A pair of scissors, for the split segment command.
    pub const SCISSORS: Icon = Icon('\u{f0c4}');
    /// A crosshair, for the add point at intersection command.
    pub const CROSSHAIRS: Icon = Icon('\u{f05b}');

    /// A caret pointing up, a triangle that reads as a cone seen from the side, for the add cone command.
    pub const CONE: Icon = Icon('\u{f0d8}');
    /// A cube, for the add cube command.
    pub const CUBE: Icon = Icon('\u{f1b2}');
    /// A pair of capsules, for the add capsule command.
    pub const CAPSULE: Icon = Icon('\u{f46b}');
    /// A globe, for the add sphere command.
    pub const SPHERE: Icon = Icon('\u{f0ac}');

    /// A magnet, for the grid snap toggle.
    pub const MAGNET: Icon = Icon('\u{f076}');

    /// Four arrows pointing up, down, left and right, for the Move tool.
    pub const UP_DOWN_LEFT_RIGHT: Icon = Icon('\u{f0b2}');
    /// Arrows up, down, left and right, for the move snap toggle.
    pub const ARROWS_UP_DOWN_LEFT_RIGHT: Icon = Icon('\u{f047}');
    /// A circular arrow, for the Rotate tool and the turn snap toggle.
    pub const ROTATE: Icon = Icon('\u{f2f1}');
    /// Two arrows pointing to opposite corners, for the Scale tool and the scale snap toggle.
    pub const UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER: Icon = Icon('\u{f424}');
    /// Arrows going round a centre, for the Transform tool.
    pub const ARROWS_SPIN: Icon = Icon('\u{e4bb}');
    /// Four arrows pointing outwards to the corners, for the Focus button.
    pub const EXPAND: Icon = Icon('\u{f065}');
    /// A right-pointing triangle, for the Simulate button.
    pub const PLAY: Icon = Icon('\u{f04b}');
    /// A bar and a triangle pointing left, back to the start, for the Reset Cloth button.
    pub const BACKWARD_STEP: Icon = Icon('\u{f048}');
    /// Thumbtack, the pin tool.
    pub const THUMBTACK: Icon = Icon('\u{f08d}');
    /// A shirt, the Fitting simulation mode.
    pub const SHIRT: Icon = Icon('\u{f553}');
    /// A walking person, the Animation simulation mode.
    pub const PERSON_WALKING: Icon = Icon('\u{f554}');

    /// Every icon the interface ships.
    pub const ALL: [Icon; 43] = [
        Icon::LINK,
        Icon::ARROWS_LEFT_RIGHT_TO_LINE,
        Icon::NEW,
        Icon::OPEN,
        Icon::SAVE,
        Icon::UNDO,
        Icon::REDO,
        Icon::PALETTE,
        Icon::PREFERENCES,
        Icon::ARROW_POINTER,
        Icon::BEZIER_CURVE,
        Icon::DRAW_POLYGON,
        Icon::SQUARE_FULL,
        Icon::CIRCLE,
        Icon::SIGNATURE,
        Icon::CIRCLE_DOT,
        Icon::HURRICANE,
        Icon::PEN_NIB,
        Icon::SQUARE_PLUS,
        Icon::CIRCLE_PLUS,
        Icon::RULER_COMBINED,
        Icon::PASTE,
        Icon::LOCATION_DOT,
        Icon::ROUTE,
        Icon::SCISSORS,
        Icon::CROSSHAIRS,
        Icon::CIRCLE_HALF_STROKE,
        Icon::CONE,
        Icon::CUBE,
        Icon::CAPSULE,
        Icon::SPHERE,
        Icon::UP_DOWN_LEFT_RIGHT,
        Icon::MAGNET,
        Icon::ARROWS_UP_DOWN_LEFT_RIGHT,
        Icon::ROTATE,
        Icon::UP_RIGHT_AND_DOWN_LEFT_FROM_CENTER,
        Icon::ARROWS_SPIN,
        Icon::EXPAND,
        Icon::PLAY,
        Icon::BACKWARD_STEP,
        Icon::THUMBTACK,
        Icon::SHIRT,
        Icon::PERSON_WALKING,
    ];
}

/// Adds the icon font to `ctx` as the font family named by `ICON_FAMILY`, and the symbol font as a
/// last-resort fallback of the proportional and monospace families. The icon font also backs
/// those two families, for the control-key symbol it holds. The default fonts stay first.
///
/// The macOS shortcut labels (`Chord::label`) are made of the control, option, shift and command
/// key symbols, so a font must hold them or the labels draw as empty boxes.
pub(crate) fn install_fonts(ctx: &egui::Context) {
    let fallback = |family| egui::epaint::text::InsertFontFamily {
        family,
        priority: egui::epaint::text::FontPriority::Lowest,
    };
    let icons = egui::epaint::text::InsertFontFamily {
        family: egui::FontFamily::Name(ICON_FAMILY.into()),
        priority: egui::epaint::text::FontPriority::Highest,
    };
    ctx.add_font(egui::FontInsert::new(
        ICON_FAMILY,
        egui::FontData::from_static(ICON_FONT),
        vec![
            icons,
            fallback(egui::FontFamily::Proportional),
            fallback(egui::FontFamily::Monospace),
        ],
    ));
    ctx.add_font(egui::FontInsert::new(
        SYMBOL_FONT_NAME,
        egui::FontData::from_static(SYMBOL_FONT),
        vec![
            fallback(egui::FontFamily::Proportional),
            fallback(egui::FontFamily::Monospace),
        ],
    ));
}
