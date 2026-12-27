//! Auren's colour, type and spacing tokens. Views take colours from here and nowhere else.

use auren_core::{Appearance, Workspace};
use rune::tok::{Family, TextStyle};
use rune::{Color, oklch, oklcha};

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
    /// Menus and the command bar.
    pub overlay: Color,
    pub hairline: Color,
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
    dark: bool,
}

impl Theme {
    pub fn new(appearance: Appearance) -> Self {
        match appearance {
            // Warm graphite, champagne accent.
            Appearance::Dark => Self {
                frame: oklcha(0.17, 0.006, 275.0, 0.55),
                stage: oklch(0.250, 0.007, 65.0),
                raised: oklch(0.300, 0.009, 65.0),
                well: oklch(0.250, 0.007, 65.0),
                field: oklch(0.285, 0.008, 65.0),
                overlay: oklch(0.285, 0.008, 65.0),
                hairline: oklcha(1.0, 0.01, 80.0, 0.09),
                hover: oklcha(1.0, 0.01, 80.0, 0.05),
                press: oklcha(1.0, 0.01, 80.0, 0.09),
                text: oklch(0.93, 0.012, 80.0),
                muted: oklch(0.70, 0.014, 75.0),
                disabled: oklch(0.46, 0.010, 70.0),
                accent: oklch(0.81, 0.105, 78.0),
                selection: oklcha(0.81, 0.105, 78.0, 0.28),
                danger: oklch(0.72, 0.13, 28.0),
                shadow: oklcha(0.0, 0.0, 0.0, 0.30),
                scrim: oklcha(0.10, 0.005, 65.0, 0.32),
                dark: true,
            },
            // Warm paper, deeper amber so the accent keeps its contrast.
            Appearance::Light => Self {
                frame: oklch(0.932, 0.008, 80.0),
                stage: oklch(0.984, 0.005, 85.0),
                raised: oklch(0.984, 0.005, 85.0),
                well: oklch(0.905, 0.010, 80.0),
                field: oklch(0.950, 0.007, 82.0),
                overlay: oklch(0.992, 0.003, 85.0),
                hairline: oklcha(0.25, 0.02, 60.0, 0.11),
                hover: oklcha(0.25, 0.02, 60.0, 0.05),
                press: oklcha(0.25, 0.02, 60.0, 0.10),
                text: oklch(0.27, 0.012, 60.0),
                muted: oklch(0.47, 0.015, 65.0),
                disabled: oklch(0.70, 0.012, 70.0),
                accent: oklch(0.63, 0.125, 65.0),
                selection: oklcha(0.70, 0.12, 72.0, 0.30),
                danger: oklch(0.53, 0.17, 28.0),
                shadow: oklcha(0.25, 0.03, 60.0, 0.12),
                scrim: oklcha(0.35, 0.02, 65.0, 0.14),
                dark: false,
            },
        }
    }

    /// A workspace's colour: one lightness and strength across six hues, so none shouts.
    pub fn workspace(&self, accent: u8) -> Color {
        const HUES: [f32; Workspace::ACCENTS as usize] = [78.0, 35.0, 145.0, 195.0, 245.0, 5.0];
        let hue = HUES[usize::from(accent) % HUES.len()];
        if self.dark { oklch(0.78, 0.095, hue) } else { oklch(0.60, 0.115, hue) }
    }
}

/// Installed with Windows 11, so Auren bundles no fonts.
pub const FAMILIES: (&str, &str) = ("Segoe UI Variable Text, Segoe UI", "Cascadia Mono, Consolas");

const DISPLAY: Family = Family::Named("Segoe UI Variable Display, Segoe UI");

pub const CLOCK: TextStyle = TextStyle::new(52.0, 300.0).family(DISPLAY).lh(60.0);
pub const TITLE: TextStyle = TextStyle::new(28.0, 400.0).family(DISPLAY).lh(36.0);
pub const HEADING: TextStyle = TextStyle::new(15.0, 600.0).family(DISPLAY).lh(22.0);
pub const WORDMARK: TextStyle = TextStyle::new(15.0, 600.0).family(DISPLAY).tracking(0.2);
pub const BODY: TextStyle = TextStyle::new(14.0, 400.0).lh(21.0);
pub const INPUT: TextStyle = TextStyle::new(15.0, 400.0).lh(22.0);
pub const LABEL: TextStyle = TextStyle::new(13.0, 400.0).lh(18.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);

pub const TOOLBAR_H: f32 = 48.0;
pub const ROW_H: f32 = 36.0;
pub const ROW_GAP: f32 = 2.0;
pub const RAIL_W: f32 = ROW_H + 2.0 * GUTTER;
pub const GUTTER: f32 = 10.0;
pub const RADIUS: f32 = 8.0;
pub const STAGE_RADIUS: f32 = 14.0;
/// Widest a page Auren draws gets.
pub const COLUMN_W: f32 = 680.0;
