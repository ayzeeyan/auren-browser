use serde::{Deserialize, Serialize};

use crate::SearchProvider;

/// What the user asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreference {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

/// What is actually drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl ThemePreference {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn resolve(self, system_dark: bool) -> Appearance {
        match self {
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
            Self::System if system_dark => Appearance::Dark,
            Self::System => Appearance::Light,
        }
    }

    /// System → Light → Dark → System.
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    /// Follow the operating system's animation setting.
    #[default]
    System,
    Full,
    Reduced,
}

impl Motion {
    pub const ALL: [Self; 3] = [Self::System, Self::Full, Self::Reduced];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Full => "Full",
            Self::Reduced => "Reduced",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Startup {
    /// Reopen the workspaces and tabs from last time.
    #[default]
    Restore,
    /// Keep workspaces and pinned tabs, and start each with a new tab.
    NewTab,
}

impl Startup {
    pub const ALL: [Self; 2] = [Self::Restore, Self::NewTab];

    pub fn name(self) -> &'static str {
        match self {
            Self::Restore => "Last session",
            Self::NewTab => "New tab",
        }
    }
}

/// Where the window was, in physical pixels: the frame it returns to when it is not maximized.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowFrame {
    pub position: (i32, i32),
    pub size: (u32, u32),
    pub scale: f64,
    pub maximized: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: ThemePreference,
    pub motion: Motion,
    pub startup: Startup,
    pub search: SearchProvider,
    pub clock: bool,
    pub sidebar_open: bool,
    /// Width of the open sidebar, in points.
    pub sidebar_width: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            motion: Motion::default(),
            startup: Startup::default(),
            search: SearchProvider::default(),
            clock: true,
            sidebar_open: true,
            sidebar_width: Self::SIDEBAR_DEFAULT,
        }
    }
}

impl Preferences {
    pub const SIDEBAR_MIN: f32 = 184.0;
    pub const SIDEBAR_DEFAULT: f32 = 240.0;
    pub const SIDEBAR_MAX: f32 = 380.0;

    pub(crate) fn repaired(mut self) -> Self {
        self.sidebar_width = if self.sidebar_width.is_finite() {
            self.sidebar_width.clamp(Self::SIDEBAR_MIN, Self::SIDEBAR_MAX)
        } else {
            Self::SIDEBAR_DEFAULT
        };
        self
    }
}
