//! Auren's colour, type and spacing tokens. Views take colours from here and nowhere else.

use auren_core::Appearance;
use rune::tok::{Family, TextStyle};
use rune::{Color, oklch, oklcha};

#[derive(Clone, Copy)]
pub struct Theme {
    /// The window itself: sidebar and toolbar sit directly on it.
    pub frame: Color,
    /// The surface that will hold page content.
    pub stage: Color,
    /// The active tab and other raised controls.
    pub raised: Color,
    pub well: Color,
    pub hover: Color,
    pub press: Color,
    pub text: Color,
    pub muted: Color,
    /// Controls that exist but cannot be used yet.
    pub disabled: Color,
    pub accent: Color,
    pub shadow: Color,
}

impl Theme {
    pub fn new(appearance: Appearance) -> Self {
        match appearance {
            // Warm graphite, champagne accent.
            Appearance::Dark => Self {
                frame: oklch(0.212, 0.006, 65.0),
                stage: oklch(0.250, 0.007, 65.0),
                raised: oklch(0.300, 0.009, 65.0),
                well: oklch(0.250, 0.007, 65.0),
                hover: oklcha(1.0, 0.01, 80.0, 0.05),
                press: oklcha(1.0, 0.01, 80.0, 0.09),
                text: oklch(0.93, 0.012, 80.0),
                muted: oklch(0.70, 0.014, 75.0),
                disabled: oklch(0.46, 0.010, 70.0),
                accent: oklch(0.81, 0.105, 78.0),
                shadow: oklcha(0.0, 0.0, 0.0, 0.30),
            },
            // Warm paper, deeper amber so the accent keeps its contrast.
            Appearance::Light => Self {
                frame: oklch(0.932, 0.008, 80.0),
                stage: oklch(0.984, 0.005, 85.0),
                raised: oklch(0.984, 0.005, 85.0),
                well: oklch(0.905, 0.010, 80.0),
                hover: oklcha(0.25, 0.02, 60.0, 0.05),
                press: oklcha(0.25, 0.02, 60.0, 0.10),
                text: oklch(0.27, 0.012, 60.0),
                muted: oklch(0.47, 0.015, 65.0),
                disabled: oklch(0.70, 0.012, 70.0),
                accent: oklch(0.63, 0.125, 65.0),
                shadow: oklcha(0.25, 0.03, 60.0, 0.12),
            },
        }
    }
}

/// Installed with Windows 11, so Auren bundles no fonts.
pub const FAMILIES: (&str, &str) = (
    "Segoe UI Variable Text, Segoe UI",
    "Cascadia Mono, Consolas",
);

const DISPLAY: Family = Family::Named("Segoe UI Variable Display, Segoe UI");

pub const HERO: TextStyle = TextStyle::new(38.0, 350.0).family(DISPLAY).lh(46.0);
pub const WORDMARK: TextStyle = TextStyle::new(15.0, 600.0).family(DISPLAY).tracking(0.2);
pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(21.0);
pub const LABEL: TextStyle = TextStyle::new(13.0, 400.0);

pub const TOOLBAR_H: f32 = 48.0;
pub const ROW_H: f32 = 36.0;
pub const SIDEBAR_W: f32 = 240.0;
/// One icon column: a row plus the gutter either side.
pub const RAIL_W: f32 = ROW_H + 2.0 * GUTTER;
pub const GUTTER: f32 = 10.0;
pub const RADIUS: f32 = 8.0;
pub const STAGE_RADIUS: f32 = 14.0;
