//! Auren's own line icons and brand mark, drawn as vectors. No icon font and no image files.

use rune::{Color, El, LineCap, Path, Shape, canvas};

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Sidebar,
    Back,
    Forward,
    Reload,
    Plus,
    Close,
    Page,
    Theme,
}

impl Glyph {
    /// Paths on a 16-point grid.
    fn paths(self) -> &'static [&'static str] {
        match self {
            Self::Sidebar => &[
                "M4 3 H12 A1.5 1.5 0 0 1 13.5 4.5 V11.5 A1.5 1.5 0 0 1 12 13 H4 A1.5 1.5 0 0 1 2.5 11.5 V4.5 A1.5 1.5 0 0 1 4 3 Z",
                "M6.5 3 V13",
            ],
            Self::Back => &["M9.75 3.75 L5.5 8 L9.75 12.25"],
            Self::Forward => &["M6.25 3.75 L10.5 8 L6.25 12.25"],
            Self::Reload => &["M12.6 6.2 A5 5 0 1 0 13 8.6", "M13 3.4 V6.4 H10"],
            Self::Plus => &["M8 3.5 V12.5", "M3.5 8 H12.5"],
            Self::Close => &["M4.75 4.75 L11.25 11.25", "M11.25 4.75 L4.75 11.25"],
            Self::Page => &["M3 12.5 C4.8 6.8 6.2 3.75 8 3.75 C9.8 3.75 11.2 6.8 13 12.5"],
            Self::Theme => &["M12.9 9.6 A5.3 5.3 0 1 1 6.6 3.1 A4.3 4.3 0 0 0 12.9 9.6 Z"],
        }
    }
}

pub fn glyph(glyph: Glyph, color: Color) -> El {
    let shape = glyph
        .paths()
        .iter()
        .fold(Shape::new().view_box(16.0, 16.0), |shape, path| {
            shape.stroke_svg(path, 1.25, LineCap::Round, color)
        });
    canvas(shape).size(16.0, 16.0).a11y_hidden()
}

/// The Auren mark: a sun held under an arch, which together read as an A.
pub fn mark(size: f32, arch: Color, sun: Color) -> El {
    // Built at its final size, not through a view box, so the curve stays smooth when large.
    let at = |x: f32, y: f32| [x * size / 24.0, y * size / 24.0];
    let path = Path::new()
        .move_to(at(3.5, 20.0))
        .cubic_to(at(6.4, 9.6), at(8.8, 4.0), at(12.0, 4.0))
        .cubic_to(at(15.2, 4.0), at(17.6, 9.6), at(20.5, 20.0));
    let [r, d] = at(3.0, 6.0);
    let [x, y] = at(9.0, 13.2);
    let shape = Shape::new()
        .stroke_path(&path, size * 0.08, LineCap::Round, arch)
        .rounded_rect([x, y, d, d], r, sun);
    canvas(shape).size(size, size).a11y_hidden()
}
