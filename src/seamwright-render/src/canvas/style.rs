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
    /// The colour of the fill of a piece in the monochrome style: at least 20 CIE L* units from
    /// `background`.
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
            piece_fill: Rgba([198, 190, 174, 255]),
            mono_fill: Rgba([190, 190, 190, 255]),
            outline: Rgba([28, 28, 32, 255]),
            internal: Rgba([60, 80, 140, 255]),
            hole: Rgba([130, 50, 50, 255]),
            warning: Rgba([152, 84, 0, 255]),
            locked: Rgba([100, 100, 108, 255]),
            selection: Rgba([0, 95, 209, 255]),
            hover: Rgba([51, 102, 160, 255]),
            handle: Rgba([0, 114, 84, 255]),
            rubber_band: Rgba([0, 95, 209, 255]),
            guide: Rgba([152, 40, 152, 255]),
            grid_minor: Rgba([228, 228, 224, 255]),
            grid_major: Rgba([200, 200, 195, 255]),
            text: Rgba([28, 28, 32, 255]),
            preview: Rgba([0, 95, 209, 255]),
            snap: Rgba([176, 40, 40, 255]),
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
            piece_fill: Rgba([92, 88, 82, 255]),
            mono_fill: Rgba([86, 86, 86, 255]),
            outline: Rgba([238, 238, 232, 255]),
            internal: Rgba([148, 173, 234, 255]),
            hole: Rgba([234, 151, 151, 255]),
            warning: Rgba([245, 170, 50, 255]),
            locked: Rgba([173, 173, 181, 255]),
            selection: Rgba([118, 176, 255, 255]),
            hover: Rgba([140, 195, 255, 255]),
            handle: Rgba([70, 210, 160, 255]),
            rubber_band: Rgba([118, 176, 255, 255]),
            guide: Rgba([235, 147, 235, 255]),
            grid_minor: Rgba([44, 44, 50, 255]),
            grid_major: Rgba([66, 66, 74, 255]),
            text: Rgba([238, 238, 232, 255]),
            preview: Rgba([118, 176, 255, 255]),
            snap: Rgba([255, 139, 139, 255]),
        }
    }
}

/// The chroma in CIE LCh units that a random piece fill aims for before it is pulled into the sRGB
/// gamut.
const RANDOM_FILL_CHROMA: f64 = 30.0;

/// The chroma in CIE LCh units that a seam line aims for before it is pulled into the sRGB gamut.
const SEAM_CHROMA: f64 = 60.0;

/// The relative luminance Y of an opaque colour (IEC 61966-2-1 sRGB, Rec. 709 weights).
fn luminance(colour: Rgba) -> f64 {
    let lin = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(colour.0[0]) + 0.7152 * lin(colour.0[1]) + 0.0722 * lin(colour.0[2])
}

/// CIE 1976 L* of an opaque colour, from its relative luminance (CIE 15:2004).
fn lightness(colour: Rgba) -> f64 {
    let y = luminance(colour);
    if y > 216.0 / 24389.0 {
        116.0 * y.cbrt() - 16.0
    } else {
        y * 24389.0 / 27.0
    }
}

/// The linear sRGB channels of the CIE LCh colour with lightness `l`, chroma `c` and hue `hue`
/// in degrees. The white point is the sRGB one (x 0.3127, y 0.3290); Lab follows CIE 15:2004 and
/// the XYZ to RGB matrix follows IEC 61966-2-1.
fn lch_to_linear_srgb(l: f64, c: f64, hue: f64) -> [f64; 3] {
    const WHITE: [f64; 3] = [0.950_47, 1.0, 1.088_83];
    let (sin, cos) = hue.to_radians().sin_cos();
    let fy = (l + 16.0) / 116.0;
    let fx = fy + c * cos / 500.0;
    let fz = fy - c * sin / 200.0;
    let inverse = |f: f64| {
        if f.powi(3) > 216.0 / 24389.0 {
            f.powi(3)
        } else {
            (116.0 * f - 16.0) * 27.0 / 24389.0
        }
    };
    let (x, y, z) = (
        WHITE[0] * inverse(fx),
        WHITE[1] * inverse(fy),
        WHITE[2] * inverse(fz),
    );
    [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
}

/// The opaque fill of a piece in the random colour style, for a hue of `hue_degrees`.
///
/// The fill has the lightness of `palette.piece_fill`, so it keeps the gap from the background and
/// the contrast with the drawn colours that the default fill keeps, whatever the hue. The chroma
/// aims for `RANDOM_FILL_CHROMA`.
pub(super) fn random_fill(hue_degrees: u32, palette: &CanvasPalette) -> Rgba {
    let l = lightness(palette.piece_fill);
    lch_colour(l, RANDOM_FILL_CHROMA, f64::from(hue_degrees))
}

/// The opaque colour of a seam line with the hue `hue_degrees`.
///
/// The line has the lightness of `palette.selection`, which stands out from `piece_fill` in both
/// palettes, whatever the hue. The chroma aims for `SEAM_CHROMA`.
pub(super) fn seam_hue(hue_degrees: f64, palette: &CanvasPalette) -> Rgba {
    lch_colour(lightness(palette.selection), SEAM_CHROMA, hue_degrees)
}

/// The opaque sRGB colour with the CIE L* `l` and the hue `hue` in degrees. The chroma is the
/// largest up to `chroma` that stays inside the sRGB gamut, found by bisection.
fn lch_colour(l: f64, chroma: f64, hue: f64) -> Rgba {
    let in_gamut = |c: f64| {
        lch_to_linear_srgb(l, c, hue)
            .iter()
            .all(|v| (-1e-9..=1.0 + 1e-9).contains(v))
    };
    let chroma = if in_gamut(chroma) {
        chroma
    } else {
        let (mut low, mut high) = (0.0, chroma);
        for _ in 0..24 {
            let mid = 0.5 * (low + high);
            if in_gamut(mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        low
    };
    let encode = |v: f64| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    };
    let [r, g, b] = lch_to_linear_srgb(l, chroma, hue);
    Rgba([encode(r), encode(g), encode(b), 255])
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
