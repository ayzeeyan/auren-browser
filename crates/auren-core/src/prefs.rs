use std::path::PathBuf;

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

/// What becomes of web pages that are off screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Memory {
    /// They keep running.
    Performance,
    /// They are paused after a while, and closed after hours.
    #[default]
    Balanced,
    /// They are paused soon, and closed after minutes.
    Saver,
}

impl Memory {
    pub const ALL: [Self; 3] = [Self::Performance, Self::Balanced, Self::Saver];

    pub fn name(self) -> &'static str {
        match self {
            Self::Performance => "Keep running",
            Self::Balanced => "Balanced",
            Self::Saver => "Save memory",
        }
    }

    /// Seconds off screen before a page is paused.
    pub fn pause_after(self) -> Option<f64> {
        match self {
            Self::Performance => None,
            Self::Balanced => Some(600.0),
            Self::Saver => Some(30.0),
        }
    }

    /// Seconds off screen before a paused page is closed. Its tab stays, and loads it again when
    /// selected.
    pub fn unload_after(self) -> Option<f64> {
        match self {
            Self::Performance => None,
            Self::Balanced => Some(7200.0),
            Self::Saver => Some(900.0),
        }
    }
}

/// How firmly the engine blocks sites known to follow people around the web.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tracking {
    Basic,
    #[default]
    Balanced,
    Strict,
}

impl Tracking {
    pub const ALL: [Self; 3] = [Self::Basic, Self::Balanced, Self::Strict];

    pub fn name(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Balanced => "Balanced",
            Self::Strict => "Strict",
        }
    }
}

/// The tint of the glass around the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Obsidian,
    #[default]
    Graphite,
    Midnight,
    Espresso,
    Mist,
}

impl Material {
    pub const ALL: [Self; 5] = [Self::Obsidian, Self::Graphite, Self::Midnight, Self::Espresso, Self::Mist];

    pub fn name(self) -> &'static str {
        match self {
            Self::Obsidian => "Obsidian",
            Self::Graphite => "Graphite",
            Self::Midnight => "Midnight",
            Self::Espresso => "Espresso",
            Self::Mist => "Mist",
        }
    }
}

/// Where navigation and the address live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// In the sidebar, leaving the page more height. A folded sidebar hands them to the top bar.
    #[default]
    Sidebar,
    /// In a bar above the page.
    Toolbar,
}

impl Layout {
    pub const ALL: [Self; 2] = [Self::Sidebar, Self::Toolbar];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sidebar => "Sidebar",
            Self::Toolbar => "Top bar",
        }
    }
}

/// How the sidebar shares the window with the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMode {
    /// Beside the page, with labels.
    Pinned,
    /// Beside the page, folded to icons.
    Compact,
    /// Out of the window, and over the page when it is wanted.
    Sleek,
}

impl SidebarMode {
    pub const ALL: [Self; 3] = [Self::Pinned, Self::Compact, Self::Sleek];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pinned => "Pinned",
            Self::Compact => "Compact",
            Self::Sleek => "Sleek",
        }
    }
}

/// How long the pointer rests at the window's edge before a hidden sidebar comes out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dwell {
    Quick,
    #[default]
    Balanced,
    Relaxed,
}

impl Dwell {
    pub const ALL: [Self; 3] = [Self::Quick, Self::Balanced, Self::Relaxed];

    pub fn name(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::Balanced => "Balanced",
            Self::Relaxed => "Relaxed",
        }
    }

    pub fn seconds(self) -> f64 {
        match self {
            Self::Quick => 0.05,
            Self::Balanced => 0.1,
            Self::Relaxed => 0.25,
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
    pub material: Material,
    /// Opaque surfaces instead of glass.
    pub solid: bool,
    pub layout: Layout,
    pub motion: Motion,
    pub startup: Startup,
    pub search: SearchProvider,
    pub clock: bool,
    /// Bookmarks and recent pages on new tabs.
    pub shortcuts: bool,
    /// A picture behind new tabs.
    pub wallpaper: Option<PathBuf>,
    pub memory: Memory,
    pub tracking: Tracking,
    /// Where downloads go; the runtime's usual folder if unset.
    pub download_folder: Option<PathBuf>,
    pub sidebar_open: bool,
    /// Folded, the sidebar leaves the window and comes out when the pointer reaches the edge.
    pub sidebar_hides: bool,
    pub sidebar_dwell: Dwell,
    /// Width of the open sidebar, in points.
    pub sidebar_width: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            material: Material::default(),
            solid: false,
            layout: Layout::default(),
            motion: Motion::default(),
            startup: Startup::default(),
            search: SearchProvider::default(),
            clock: true,
            shortcuts: true,
            wallpaper: None,
            memory: Memory::default(),
            tracking: Tracking::default(),
            download_folder: None,
            sidebar_open: true,
            sidebar_hides: false,
            sidebar_dwell: Dwell::default(),
            sidebar_width: Self::SIDEBAR_DEFAULT,
        }
    }
}

impl Preferences {
    pub const SIDEBAR_MIN: f32 = 224.0;
    pub const SIDEBAR_DEFAULT: f32 = 272.0;
    pub const SIDEBAR_MAX: f32 = 380.0;

    pub fn sidebar(&self) -> SidebarMode {
        match (self.sidebar_open, self.sidebar_hides) {
            (true, _) => SidebarMode::Pinned,
            (false, false) => SidebarMode::Compact,
            (false, true) => SidebarMode::Sleek,
        }
    }

    /// Pinning remembers how the sidebar was folded, so that folding it goes back to that.
    pub fn set_sidebar(&mut self, mode: SidebarMode) {
        self.sidebar_open = mode == SidebarMode::Pinned;
        if !self.sidebar_open {
            self.sidebar_hides = mode == SidebarMode::Sleek;
        }
    }

    pub(crate) fn repaired(mut self) -> Self {
        self.sidebar_width = if self.sidebar_width.is_finite() {
            self.sidebar_width.clamp(Self::SIDEBAR_MIN, Self::SIDEBAR_MAX)
        } else {
            Self::SIDEBAR_DEFAULT
        };
        self
    }
}
