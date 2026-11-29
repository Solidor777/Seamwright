// SPDX-License-Identifier: GPL-3.0-only
//! Colours, display options and the primitive records a canvas scene is made of.

#[cfg(test)]
mod tests;

/// A colour with premultiplied alpha: red, green, blue and alpha, each 0 to 255.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::Rgba;
///
/// assert_eq!(Rgba([255, 0, 0, 255]).0[0], 255);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba(pub [u8; 4]);

/// The colours the canvas draws with.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::CanvasPalette;
///
/// assert_ne!(CanvasPalette::light().background, CanvasPalette::dark().background);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasPalette {
    /// The colour of the canvas background.
    pub background: Rgba,
    /// The colour of the fill of a piece in the opaque and transparent styles.
    pub piece_fill: Rgba,
    /// The colour of the fill of a piece in the monochrome style.
    pub mono_fill: Rgba,
    /// The colour of piece outline lines.
    pub outline: Rgba,
    /// The colour of internal contour lines.
    pub internal: Rgba,
    /// The colour of hole contour lines.
    pub hole: Rgba,
    /// The colour of a contour that has a warning.
    pub warning: Rgba,
    /// The colour of a locked object.
    pub locked: Rgba,
    /// The colour of selected objects.
    pub selection: Rgba,
    /// The colour of the object under the pointer.
    pub hover: Rgba,
    /// The colour of curve handles.
    pub handle: Rgba,
    /// The colour of the selection box and lasso.
    pub rubber_band: Rgba,
    /// The colour of guide lines.
    pub guide: Rgba,
    /// The colour of grid lines between major lines.
    pub grid_minor: Rgba,
    /// The colour of every tenth grid line.
    pub grid_major: Rgba,
    /// The colour of labels.
    pub text: Rgba,
    /// The colour of a tool preview.
    pub preview: Rgba,
    /// The colour of snap markers.
    pub snap: Rgba,
}

impl CanvasPalette {
    /// The palette for a light interface: dark lines on a pale background.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_render::canvas::CanvasPalette;
    ///
    /// assert_eq!(CanvasPalette::light().background.0[3], 255);
    /// ```
    pub fn light() -> CanvasPalette {
        CanvasPalette {
            background: Rgba([250, 250, 248, 255]),
            piece_fill: Rgba([232, 226, 214, 255]),
            mono_fill: Rgba([214, 214, 214, 255]),
            outline: Rgba([28, 28, 32, 255]),
            internal: Rgba([60, 80, 140, 255]),
            hole: Rgba([130, 50, 50, 255]),
            warning: Rgba([200, 110, 0, 255]),
            locked: Rgba([120, 120, 130, 255]),
            selection: Rgba([0, 100, 220, 255]),
            hover: Rgba([80, 160, 250, 255]),
            handle: Rgba([0, 130, 95, 255]),
            rubber_band: Rgba([0, 100, 220, 255]),
            guide: Rgba([190, 50, 190, 255]),
            grid_minor: Rgba([228, 228, 224, 255]),
            grid_major: Rgba([200, 200, 195, 255]),
            text: Rgba([28, 28, 32, 255]),
            preview: Rgba([0, 100, 220, 255]),
            snap: Rgba([220, 50, 50, 255]),
        }
    }

    /// The palette for a dark interface: pale lines on a dark background.
    ///
    /// # Examples
    ///
    /// ```
    /// use seamwright_render::canvas::CanvasPalette;
    ///
    /// assert_eq!(CanvasPalette::dark().background.0[3], 255);
    /// ```
    pub fn dark() -> CanvasPalette {
        CanvasPalette {
            background: Rgba([28, 28, 32, 255]),
            piece_fill: Rgba([58, 56, 52, 255]),
            mono_fill: Rgba([70, 70, 74, 255]),
            outline: Rgba([238, 238, 232, 255]),
            internal: Rgba([130, 160, 230, 255]),
            hole: Rgba([230, 130, 130, 255]),
            warning: Rgba([245, 170, 50, 255]),
            locked: Rgba([150, 150, 160, 255]),
            selection: Rgba([90, 160, 255, 255]),
            hover: Rgba([140, 195, 255, 255]),
            handle: Rgba([70, 210, 160, 255]),
            rubber_band: Rgba([90, 160, 255, 255]),
            guide: Rgba([230, 120, 230, 255]),
            grid_minor: Rgba([44, 44, 50, 255]),
            grid_major: Rgba([66, 66, 74, 255]),
            text: Rgba([238, 238, 232, 255]),
            preview: Rgba([90, 160, 255, 255]),
            snap: Rgba([255, 110, 110, 255]),
        }
    }
}

/// How pieces are filled.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::PieceStyle;
///
/// assert_ne!(PieceStyle::Opaque, PieceStyle::Transparent);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceStyle {
    /// Every piece in the piece fill colour.
    Opaque,
    /// The piece fill colour at 35 per cent opacity.
    Transparent,
    /// Every piece in the monochrome fill colour.
    Monochrome,
    /// Each piece in a colour derived from its id.
    RandomColour,
}

/// What the canvas shows besides the outlines.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{DisplayOptions, PieceStyle};
///
/// let options = DisplayOptions::default();
/// assert_eq!(options.style, PieceStyle::Opaque);
/// assert!(options.show_names);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayOptions {
    /// How pieces are filled.
    pub style: PieceStyle,
    /// Whether vertices and via points are marked.
    pub show_vertices: bool,
    /// Whether each piece shows its name.
    pub show_names: bool,
    /// Whether each edge shows its length.
    pub show_lengths: bool,
    /// Whether guide lines are drawn.
    pub show_guides: bool,
}

impl Default for DisplayOptions {
    fn default() -> DisplayOptions {
        DisplayOptions {
            style: PieceStyle::Opaque,
            show_vertices: false,
            show_names: true,
            show_lengths: false,
            show_guides: true,
        }
    }
}

/// One corner of a fill triangle.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{FillVertex, Rgba};
///
/// let vertex = FillVertex { pos: [1.0, 2.0], colour: Rgba([0, 0, 0, 255]) };
/// assert_eq!(vertex.pos, [1.0, 2.0]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillVertex {
    /// The position in millimetres relative to the scene origin.
    pub pos: [f32; 2],
    /// The fill colour.
    pub colour: Rgba,
}

/// A straight line of constant width.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{LineInstance, Rgba};
///
/// let line = LineInstance { a: [0.0, 0.0], b: [1.0, 0.0], width: 1.5, colour: Rgba([0, 0, 0, 255]) };
/// assert_eq!(line.width, 1.5);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineInstance {
    /// The start in millimetres relative to the scene origin.
    pub a: [f32; 2],
    /// The end in millimetres relative to the scene origin.
    pub b: [f32; 2],
    /// The width in points.
    pub width: f32,
    /// The line colour.
    pub colour: Rgba,
}

/// The outline of a marker.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::PointShape;
///
/// assert_ne!(PointShape::Disc, PointShape::Square);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointShape {
    /// A filled circle.
    Disc,
    /// A filled square.
    Square,
    /// An unfilled circle.
    Ring,
}

/// A marker of constant size.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::{PointInstance, PointShape, Rgba};
///
/// let point = PointInstance {
///     at: [0.0, 0.0],
///     radius: 3.0,
///     colour: Rgba([0, 0, 0, 255]),
///     shape: PointShape::Square,
/// };
/// assert_eq!(point.radius, 3.0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointInstance {
    /// The centre in millimetres relative to the scene origin.
    pub at: [f32; 2],
    /// The radius in points.
    pub radius: f32,
    /// The marker colour.
    pub colour: Rgba,
    /// The marker shape.
    pub shape: PointShape,
}
