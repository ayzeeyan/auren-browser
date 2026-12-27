//! Auren's own line icons and brand mark, drawn as vectors. No icon font and no image files.

use rune::{Color, El, FillRule, LineCap, Path, Shape, ShapeGradient, canvas};

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Glyph {
    Sidebar,
    Stack,
    Back,
    Forward,
    Reload,
    Plus,
    Close,
    Page,
    Globe,
    Theme,
    Settings,
    Gear,
    History,
    Bookmark,
    Bookmarked,
    Info,
    Search,
    Pin,
    Split,
    Lock,
    More,
    Download,
    Sound,
    Muted,
    Up,
    Edit,
    Gauge,
    Chevron,
    Check,
    Warning,
    /// An eye that is shut out.
    Private,
    Folder,
    Shield,
    #[expect(dead_code)]
    ShieldOff,
    Keyboard,
    Person,
    /// Not loaded.
    Moon,
    /// On its way.
    Wait,
    #[expect(dead_code)]
    Picker,
}

const RIBBON: &str = "M4.5 3.5 A1 1 0 0 1 5.5 2.5 H10.5 A1 1 0 0 1 11.5 3.5 V13 L8 10.4 L4.5 13 Z";

const SHIELD: &str = "M8 1.9 L13 3.7 V7.6 C13 10.8 10.9 13 8 14.2 C5.1 13 3 10.8 3 7.6 V3.7 Z";

impl Glyph {
    /// Paths on a 16-point grid.
    fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Shield => &[SHIELD, "M8 5.2 L10.6 11 M8 5.2 L5.4 11 M6.3 9.1 H9.7"],
            Self::ShieldOff => &[SHIELD, "M5.9 6.1 L10.1 10.3"],
            Self::Keyboard => &[
                "M3 4 H13 A1.2 1.2 0 0 1 14.2 5.2 V10.8 A1.2 1.2 0 0 1 13 12 H3 A1.2 1.2 0 0 1 1.8 10.8 V5.2 A1.2 1.2 0 0 1 3 4 Z",
                "M4.6 6.8 V6.85 M7 6.8 V6.85 M9.2 6.8 V6.85 M11.5 6.8 V6.85 M5.4 9.6 H10.6",
            ],
            Self::Person => &[
                "M10.6 5.4 A2.6 2.6 0 1 1 5.4 5.4 A2.6 2.6 0 1 1 10.6 5.4 Z",
                "M3.2 13.2 C3.6 10.8 5.6 9.8 8 9.8 C10.4 9.8 12.4 10.8 12.8 13.2",
            ],
            Self::Moon => &["M12.9 9.9 A5.4 5.4 0 1 1 6.1 3.1 A4.4 4.4 0 0 0 12.9 9.9 Z"],
            Self::Wait => &[
                "M4.6 2.8 H11.4",
                "M4.6 13.2 H11.4",
                "M5.4 2.8 V4.6 L8 8 L10.6 4.6 V2.8",
                "M5.4 13.2 V11.4 L8 8 L10.6 11.4 V13.2",
            ],
            Self::Picker => {
                &["M3 3 H6 M3 3 V6 M13 3 H10 M13 3 V6 M3 13 V10 M3 13 H6", "M8 8 L13.4 10 L11 11 L10 13.4 Z"]
            }
            Self::Folder => &[
                "M2.5 4.5 A1 1 0 0 1 3.5 3.5 H6.3 L7.8 5 H12.5 A1 1 0 0 1 13.5 6 V11.5 A1 1 0 0 1 12.5 12.5 H3.5 A1 1 0 0 1 2.5 11.5 Z",
            ],
            Self::Sidebar => &[
                "M4 3 H12 A1.5 1.5 0 0 1 13.5 4.5 V11.5 A1.5 1.5 0 0 1 12 13 H4 A1.5 1.5 0 0 1 2.5 11.5 V4.5 A1.5 1.5 0 0 1 4 3 Z",
                "M6.5 3 V13",
            ],
            Self::Split => &[
                "M4 3 H12 A1.5 1.5 0 0 1 13.5 4.5 V11.5 A1.5 1.5 0 0 1 12 13 H4 A1.5 1.5 0 0 1 2.5 11.5 V4.5 A1.5 1.5 0 0 1 4 3 Z",
                "M8 3 V13",
            ],
            Self::Stack => {
                &["M8 2.8 L13.4 5.6 L8 8.4 L2.6 5.6 Z", "M2.6 8.4 L8 11.2 L13.4 8.4", "M2.6 11 L8 13.8 L13.4 11"]
            }
            Self::Back => &["M12.9 8 H3.4", "M7.3 4.1 L3.4 8 L7.3 11.9"],
            Self::Forward => &["M3.1 8 H12.6", "M8.7 4.1 L12.6 8 L8.7 11.9"],
            Self::Reload => &["M12.6 6.2 A5 5 0 1 0 13 8.6", "M13 3.4 V6.4 H10"],
            Self::Plus => &["M8 3.5 V12.5", "M3.5 8 H12.5"],
            Self::Close => &["M4.75 4.75 L11.25 11.25", "M11.25 4.75 L4.75 11.25"],
            Self::Page => &["M3 12.5 C4.8 6.8 6.2 3.75 8 3.75 C9.8 3.75 11.2 6.8 13 12.5"],
            Self::Globe => &[
                "M13.5 8 A5.5 5.5 0 1 1 2.5 8 A5.5 5.5 0 1 1 13.5 8 Z",
                "M2.5 8 H13.5",
                "M8 2.5 C10.6 5.2 10.6 10.8 8 13.5 C5.4 10.8 5.4 5.2 8 2.5 Z",
            ],
            Self::Theme => &["M12.9 9.6 A5.3 5.3 0 1 1 6.6 3.1 A4.3 4.3 0 0 0 12.9 9.6 Z"],
            Self::Settings => &[
                "M2.5 5 H8.2",
                "M11.8 5 H13.5",
                "M11.8 5 A1.8 1.8 0 1 1 8.2 5 A1.8 1.8 0 1 1 11.8 5 Z",
                "M2.5 11 H4.2",
                "M7.8 11 H13.5",
                "M7.8 11 A1.8 1.8 0 1 1 4.2 11 A1.8 1.8 0 1 1 7.8 11 Z",
            ],
            Self::Gear => &[
                "M6.96 3.52 L7.19 1.95 L8.81 1.95 L9.04 3.52 L10.43 4.10 L11.70 3.15 L12.85 4.30 L11.90 5.57 L12.48 6.96 L14.05 7.19 L14.05 8.81 L12.48 9.04 L11.90 10.43 L12.85 11.70 L11.70 12.85 L10.43 11.90 L9.04 12.48 L8.81 14.05 L7.19 14.05 L6.96 12.48 L5.57 11.90 L4.30 12.85 L3.15 11.70 L4.10 10.43 L3.52 9.04 L1.95 8.81 L1.95 7.19 L3.52 6.96 L4.10 5.57 L3.15 4.30 L4.30 3.15 L5.57 4.10 Z",
                "M9.9 8 A1.9 1.9 0 1 1 6.1 8 A1.9 1.9 0 1 1 9.9 8 Z",
            ],
            Self::History => &["M13.5 8 A5.5 5.5 0 1 1 2.5 8 A5.5 5.5 0 1 1 13.5 8 Z", "M8 4.9 V8 L10.2 9.4"],
            Self::Bookmark | Self::Bookmarked => &[RIBBON],
            Self::Info => &["M13.5 8 A5.5 5.5 0 1 1 2.5 8 A5.5 5.5 0 1 1 13.5 8 Z", "M8 7.4 V10.9", "M8 5.1 V5.2"],
            Self::Search => &["M11.4 7 A4.4 4.4 0 1 1 2.6 7 A4.4 4.4 0 1 1 11.4 7 Z", "M10.2 10.2 L13.4 13.4"],
            Self::Pin => &["M5.6 2.8 H10.4", "M6.4 2.8 V6.6 L4.6 9.4 H11.4 L9.6 6.6 V2.8", "M8 9.4 V13.2"],
            Self::Lock => &[
                "M4.8 7.2 H11.2 A1 1 0 0 1 12.2 8.2 V12 A1 1 0 0 1 11.2 13 H4.8 A1 1 0 0 1 3.8 12 V8.2 A1 1 0 0 1 4.8 7.2 Z",
                "M5.6 7.2 V5.4 A2.4 2.4 0 0 1 10.4 5.4 V7.2",
            ],
            Self::Download => &["M8 2.8 V9.8", "M4.9 6.9 L8 10 L11.1 6.9", "M3 13 H13"],
            Self::Sound => &[
                "M2.8 6.2 H5 L8 3.6 V12.4 L5 9.8 H2.8 Z",
                "M10.4 6 A3 3 0 0 1 10.4 10",
                "M12.2 4.4 A5.4 5.4 0 0 1 12.2 11.6",
            ],
            Self::Muted => &["M2.8 6.2 H5 L8 3.6 V12.4 L5 9.8 H2.8 Z", "M10.4 6.3 L13.6 9.7", "M13.6 6.3 L10.4 9.7"],
            Self::Edit => &["M3.5 12.5 L4.1 9.9 L10.6 3.4 L12.6 5.4 L6.1 11.9 Z"],
            Self::Gauge => &["M3.2 11.6 A5.6 5.6 0 1 1 12.8 11.6", "M8 9.2 L10.6 6"],
            Self::Up => &["M5 9.5 L8 6.5 L11 9.5"],
            Self::More => &["M3.6 8 V8.05", "M8 8 V8.05", "M12.4 8 V8.05"],
            Self::Chevron => &["M5 6.5 L8 9.5 L11 6.5"],
            Self::Check => &["M3.8 8.4 L6.8 11.2 L12.4 5"],
            Self::Private => &["M2.2 8 C4.6 4.2 11.4 4.2 13.8 8 C11.4 11.8 4.6 11.8 2.2 8 Z", "M3.6 12.6 L12.4 3.4"],
            Self::Warning => &["M8 2.8 L13.8 12.8 H2.2 Z", "M8 6.6 V9.4", "M8 11.2 V11.25"],
        }
    }
}

pub fn glyph(glyph: Glyph, color: Color) -> El {
    let mut shape = Shape::new().view_box(16.0, 16.0);
    if glyph == Glyph::Bookmarked {
        shape = shape.fill_svg(RIBBON, color);
    }
    let width = if glyph == Glyph::More { 1.8 } else { 1.25 };
    let shape = glyph.paths().iter().fold(shape, |shape, path| shape.stroke_svg(path, width, LineCap::Round, color));
    canvas(shape).size(16.0, 16.0).a11y_hidden()
}

/// The Auren mark: the sun as a disc, an A cut out of it, and the horizon for the A's crossbar. The
/// same shapes as `brand/auren-mark.svg`, and as `auren-mark-small.svg` where it is small.
pub fn mark(size: f32, t: &Theme) -> El {
    const DISC: &str = "M128 10 A118 118 0 0 1 196 224.500 L181 181 C165 173.500 147 170 128 170 C109 170 91 173.500 75 181 L60 224.500 A118 118 0 0 1 128 10 Z";
    const EYE: &str = "M116.500 66 L89 143 C101 138.500 114 136 128 136 C142 136 155 138.500 167 143 L139.500 66 C135.500 55 120.500 55 116.500 66 Z";
    const HORIZON: &str = "M89 143 C101 138.500 114 136 128 136 C142 136 155 138.500 167 143 L181 181 C165 173.500 147 170 128 170 C109 170 91 173.500 75 181 Z";
    const SMALL: &str = "M128 4 A124 124 0 0 1 200 229 L184 184 H72 L56 229 A124 124 0 0 1 128 4 Z M112 62 L84 144 H172 L144 62 C139 48 117 48 112 62 Z";
    let shape = Shape::new().view_box(256.0, 256.0);
    let hex = |r: u8, g: u8, b: u8| Color::srgb_u8(r, g, b);
    let disc = if size <= 24.0 { SMALL.to_owned() } else { format!("{DISC} {EYE}") };
    let shape = if t.glows {
        let dawn = [(0.0, hex(0xFF, 0xDB, 0x9C)), (0.48, hex(0xF7, 0xA9, 0x5E)), (1.0, hex(0xDD, 0x5F, 0x4C))];
        let shape = shape.fill_path_gradient_with(
            &Path::from_svg(&disc),
            FillRule::EvenOdd,
            ShapeGradient::linear([66.0, 18.0], [196.0, 236.0], dawn),
        );
        if size <= 24.0 {
            shape
        } else {
            let light = [(0.0, hex(0xFF, 0xF1, 0xD6)), (1.0, hex(0xFF, 0xC9, 0x87))];
            let across = ShapeGradient::linear([75.0, 0.0], [181.0, 0.0], light);
            shape.fill_path_gradient(&Path::from_svg(HORIZON), across)
        }
    } else {
        shape.fill_svg_with(&disc, FillRule::EvenOdd, t.text)
    };
    canvas(shape).size(size, size).shrink_by(0.0).a11y_hidden()
}
