//! Auren's colour, type and spacing tokens. Views take colours from here and nowhere else.

use auren_core::{Appearance, Material, Workspace};
use rune::tok::TextStyle;
use rune::{Color, SystemContrast, oklch, oklcha};

#[derive(Clone, Copy)]
pub struct Theme {
    /// The window itself: sidebar and toolbar sit directly on it.
    pub frame: Color,
    /// The surface that holds page content.
    pub stage: Color,
    /// The active tab and other raised controls.
    pub raised: Color,
    /// Recessed fields on the frame.
    pub well: Color,
    /// Recessed fields on the stage.
    pub field: Color,
    /// Menus and the command bar. Opaque: a page beneath cannot be blurred, and its text would show.
    pub overlay: Color,
    /// A sidebar over a page. Nearly opaque, so its labels read over anything.
    pub panel: Color,
    /// The same with the page behind it blurred.
    pub frosted: Color,
    pub hairline: Color,
    /// Light along the top edge of glass, and what is left of it at the bottom.
    pub edge: (Color, Color),
    /// A raised piece of glass from its top to its bottom.
    pub lit: (Color, Color),
    /// Light that a pane catches at its top, and the shade gathered at its foot.
    pub sheen: (Color, Color),
    pub hover: Color,
    pub press: Color,
    pub text: Color,
    pub muted: Color,
    /// Controls that exist but cannot be used now.
    pub disabled: Color,
    pub accent: Color,
    pub selection: Color,
    pub danger: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub dark: bool,
    /// Whether surfaces may be lit with colour.
    pub glows: bool,
}

impl Theme {
    pub fn new(appearance: Appearance, material: Material, solid: bool) -> Self {
        // Hue, strength, and how much of what is behind the window the frame hides.
        let (hue, chroma, cover) = match material {
            Material::Obsidian => (265.0, 0.004, 0.86),
            Material::Graphite => (268.0, 0.006, 0.70),
            Material::Midnight => (266.0, 0.026, 0.74),
            Material::Espresso => (55.0, 0.014, 0.76),
            Material::Mist => (240.0, 0.010, 0.52),
        };
        match appearance {
            Appearance::Dark => {
                let base = match material {
                    Material::Obsidian => 0.135,
                    Material::Mist => 0.235,
                    Material::Graphite => 0.195,
                    _ => 0.185,
                };
                let tone = |lift: f32| oklch(base + lift, chroma, hue);
                Self {
                    frame: if solid { tone(0.0) } else { oklcha(base, chroma, hue, cover) },
                    stage: tone(0.020),
                    raised: oklcha(1.0, 0.004, hue, 0.115),
                    lit: (oklcha(1.0, 0.004, hue, 0.165), oklcha(1.0, 0.004, hue, 0.085)),
                    sheen: (oklcha(1.0, 0.004, hue, 0.060), oklcha(0.0, 0.0, hue, 0.10)),
                    well: oklcha(1.0, 0.004, hue, 0.060),
                    field: oklcha(1.0, 0.004, hue, 0.055),
                    overlay: tone(0.070),
                    panel: oklcha(base + 0.045, chroma, hue, if solid { 1.0 } else { 0.93 }),
                    frosted: oklcha(base + 0.035, chroma * 1.3, hue, 0.54),
                    hairline: oklcha(1.0, 0.004, hue, 0.085),
                    edge: (oklcha(1.0, 0.004, hue, 0.26), oklcha(1.0, 0.004, hue, 0.050)),
                    hover: oklcha(1.0, 0.004, hue, 0.060),
                    press: oklcha(1.0, 0.004, hue, 0.100),
                    text: oklch(0.962, 0.004, hue),
                    muted: oklch(0.790, 0.010, hue),
                    disabled: oklch(0.560, 0.010, hue),
                    accent: oklch(0.815, 0.108, 68.0),
                    selection: oklcha(0.815, 0.100, 68.0, 0.28),
                    danger: oklch(0.740, 0.125, 25.0),
                    shadow: oklcha(0.0, 0.0, 0.0, 0.38),
                    scrim: oklcha(0.05, 0.004, hue, 0.34),
                    dark: true,
                    glows: true,
                }
            }
            Appearance::Light => {
                let tint = chroma * 0.6;
                let ink = |alpha: f32| oklcha(0.24, chroma, hue, alpha);
                Self {
                    frame: if solid { oklch(0.925, tint, hue) } else { oklcha(0.955, tint, hue, 0.80 + cover * 0.14) },
                    stage: oklch(0.985, tint * 0.4, hue),
                    raised: oklcha(1.0, 0.0, hue, 0.86),
                    lit: (oklcha(1.0, 0.0, hue, 0.94), oklcha(1.0, 0.0, hue, 0.74)),
                    sheen: (oklcha(1.0, 0.0, hue, 0.34), oklcha(0.4, 0.0, hue, 0.045)),
                    well: ink(0.060),
                    field: ink(0.045),
                    overlay: oklch(0.990, tint * 0.4, hue),
                    panel: oklcha(0.965, tint, hue, if solid { 1.0 } else { 0.94 }),
                    frosted: oklcha(0.975, tint, hue, 0.58),
                    hairline: ink(0.105),
                    edge: (oklcha(1.0, 0.0, hue, 0.95), ink(0.10)),
                    hover: ink(0.050),
                    press: ink(0.095),
                    text: oklch(0.230, chroma, hue),
                    muted: oklch(0.440, chroma, hue),
                    disabled: oklch(0.620, chroma, hue),
                    accent: oklch(0.545, 0.115, 52.0),
                    selection: oklcha(0.740, 0.105, 66.0, 0.34),
                    danger: oklch(0.530, 0.170, 27.0),
                    shadow: oklcha(0.20, chroma, hue, 0.16),
                    scrim: oklcha(0.30, chroma, hue, 0.16),
                    dark: false,
                    glows: true,
                }
            }
        }
    }

    /// The same in the colours of a Windows contrast theme, which are all it may use.
    pub fn contrast(self, system: &SystemContrast) -> Self {
        Self {
            frame: system.window,
            stage: system.window,
            raised: system.window,
            well: system.window,
            field: system.window,
            overlay: system.window,
            panel: system.window,
            frosted: system.window,
            hairline: system.text,
            edge: (system.highlight, system.highlight),
            lit: (system.window, system.window),
            sheen: (system.window.alpha(0.0), system.window.alpha(0.0)),
            hover: system.highlight.alpha(0.35),
            press: system.highlight.alpha(0.5),
            text: system.text,
            muted: system.text,
            disabled: system.disabled,
            accent: system.highlight,
            selection: system.highlight.alpha(0.5),
            danger: system.text,
            shadow: system.window.alpha(0.0),
            scrim: system.window.alpha(0.6),
            glows: false,
            ..self
        }
    }

    /// A workspace's colour: one lightness and strength across six hues, so none shouts.
    pub fn workspace(&self, accent: u8) -> Color {
        const HUES: [f32; Workspace::ACCENTS as usize] = [68.0, 35.0, 145.0, 195.0, 245.0, 5.0];
        let hue = HUES[usize::from(accent) % HUES.len()];
        if self.dark { oklch(0.78, 0.095, hue) } else { oklch(0.60, 0.115, hue) }
    }
}

/// Inter, with its weight and optical size axes. Licence: `licenses/Inter-OFL.txt`.
pub const FONTS: &[&[u8]] = &[include_bytes!("../fonts/Inter.ttf")];
pub const FAMILIES: (&str, &str) = ("Inter", "Cascadia Mono, Consolas");

pub const CLOCK: TextStyle = TextStyle::new(76.0, 350.0).lh(84.0).tracking(-2.4);
/// A number that is the point of a card.
pub const FIGURE: TextStyle = TextStyle::new(24.0, 550.0).lh(30.0).tracking(-0.4);
pub const CLOCK_LARGE: TextStyle = TextStyle::new(124.0, 300.0).lh(132.0).tracking(-5.0);
/// The letter on a favourite's tile.
pub const MONOGRAM: TextStyle = TextStyle::new(21.0, 600.0).lh(26.0).tracking(-0.3);
pub const TITLE: TextStyle = TextStyle::new(28.0, 600.0).lh(36.0).tracking(-0.6);
pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0).lh(22.0).tracking(-0.1);
pub const WORDMARK: TextStyle = TextStyle::new(16.5, 600.0).lh(20.0).tracking(-0.32);
pub const BODY: TextStyle = TextStyle::new(14.0, 450.0).lh(21.0);
pub const INPUT: TextStyle = TextStyle::new(17.0, 450.0).lh(24.0).tracking(-0.2);
pub const LABEL: TextStyle = TextStyle::new(13.5, 450.0).lh(18.0);
/// The workspace.
pub const STRONG: TextStyle = TextStyle::new(13.75, 550.0).lh(18.0).tracking(-0.08);
pub const GROUP: TextStyle = TextStyle::new(13.0, 500.0).lh(18.0).tracking(-0.04);
/// A tab, and the selected one.
pub const TAB: TextStyle = TextStyle::new(13.5, 425.0).lh(18.0).tracking(-0.05);
pub const TAB_ON: TextStyle = TextStyle::new(13.5, 500.0).lh(18.0).tracking(-0.05);
pub const ADDRESS: TextStyle = TextStyle::new(13.5, 450.0).lh(18.0).tracking(-0.05);
pub const SMALL: TextStyle = TextStyle::new(12.0, 425.0).lh(16.0);

pub const TOOLBAR_H: f32 = 44.0;
/// The strip above the page in Sleek mode: the window's own buttons, and whose page it is.
pub const STRIP_H: f32 = 32.0;
/// Between a floating sidebar and the window's edges.
pub const INSET: f32 = 10.0;
pub const PANEL_RADIUS: f32 = 20.0;
/// Where a floating sidebar begins: under the strip, which stays whole and in reach.
pub const PANEL_TOP: f32 = STRIP_H + 8.0;
/// How far past a floating sidebar the pointer may stray.
pub const REACH: f32 = 12.0;
pub const ROW_H: f32 = 34.0;
pub const ROW_GAP: f32 = 3.0;
pub const TILE_H: f32 = 40.0;
pub const TILE_GAP: f32 = 6.0;
pub const TILES: usize = 4;
/// An icon with the room a row gives it, so that it stands in the middle.
pub const RAIL_W: f32 = 36.0 + 2.0 * GUTTER;
pub const GUTTER: f32 = 10.0;
pub const RADIUS: f32 = 9.0;
/// Glass left showing around the page.
pub const MARGIN: f32 = 8.0;
pub const STAGE_RADIUS: f32 = 12.0;
/// Widest a page Auren draws gets.
pub const COLUMN_W: f32 = 680.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn ratio(ink: Color, ground: Color) -> f32 {
        let (a, b) = (ink.luminance() + 0.05, ground.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    /// What Windows makes of a colour over a grey: it mixes them as they are encoded.
    fn over(top: Color, grey: f32) -> Color {
        let encode = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        let decode = |v: f32| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let mix = |v: f32| decode(encode(v) * top.a + grey * (1.0 - top.a));
        Color { r: mix(top.r), g: mix(top.g), b: mix(top.b), a: 1.0 }
    }

    #[test]
    fn everything_can_be_read_on_every_surface() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            for material in Material::ALL {
                let t = Theme::new(appearance, material, false);
                let solid = Theme::new(appearance, material, true);
                // The blur hands on a black page and a white one as these greys at the least and the most.
                let [black, white] = if t.dark { [0.03, 0.446] } else { [0.54, 1.0] };
                let grounds = [
                    ("stage", t.stage),
                    ("overlay", t.overlay),
                    ("frame", solid.frame),
                    ("panel", t.panel.alpha(1.0)),
                    ("glass over black", over(t.frosted, black)),
                    ("glass over white", over(t.frosted, white)),
                ];
                for (name, ground) in grounds {
                    for (what, ink, least) in
                        [("text", t.text, 7.0), ("muted", t.muted, 4.5), ("accent", t.accent, 3.0)]
                    {
                        let got = ratio(ink, ground);
                        assert!(got >= least, "{what} on {name}, {appearance:?} {material:?}: {got:.2}");
                    }
                }
            }
        }
    }
}
