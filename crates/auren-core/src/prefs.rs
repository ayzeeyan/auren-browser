use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::location::encode;
use crate::{Location, SearchProvider, resolve, site};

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
    /// Everything moves, but not far.
    Subtle,
    Reduced,
}

impl Motion {
    pub const ALL: [Self; 4] = [Self::System, Self::Full, Self::Subtle, Self::Reduced];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Full => "Full",
            Self::Subtle => "Subtle",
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
    /// As Sleek, and the strip above the page goes too.
    Immersive,
}

impl SidebarMode {
    pub const ALL: [Self; 4] = [Self::Pinned, Self::Compact, Self::Sleek, Self::Immersive];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pinned => "Pinned",
            Self::Compact => "Compact",
            Self::Sleek => "Sleek",
            Self::Immersive => "Immersive",
        }
    }

    /// Whether the sidebar is out of the window until it is wanted.
    pub fn hides(self) -> bool {
        matches!(self, Self::Sleek | Self::Immersive)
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

/// How much of the glass is worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    /// Opaque surfaces, which cost nothing.
    Performance,
    /// A short blur and quiet edges.
    Balanced,
    /// A deep blur, richer colour and lit edges.
    Fluid,
    /// Fluid, and Balanced while power is being saved.
    #[default]
    Adaptive,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Performance, Self::Balanced, Self::Fluid, Self::Adaptive];

    pub fn name(self) -> &'static str {
        match self {
            Self::Performance => "Performance",
            Self::Balanced => "Balanced",
            Self::Fluid => "Fluid",
            Self::Adaptive => "Adaptive",
        }
    }

    /// What it comes to. `saving` is whether power is being saved.
    pub fn resolve(self, saving: bool) -> Self {
        match self {
            Self::Adaptive if saving => Self::Balanced,
            Self::Adaptive => Self::Fluid,
            chosen => chosen,
        }
    }
}

/// How wide the strip along the window’s edge is that calls a hidden sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sense {
    Narrow,
    #[default]
    Normal,
    Wide,
}

impl Sense {
    pub const ALL: [Self; 3] = [Self::Narrow, Self::Normal, Self::Wide];

    pub fn name(self) -> &'static str {
        match self {
            Self::Narrow => "Narrow",
            Self::Normal => "Normal",
            Self::Wide => "Wide",
        }
    }

    /// In points.
    pub fn points(self) -> f32 {
        match self {
            Self::Narrow => 2.0,
            Self::Normal => 4.0,
            Self::Wide => 12.0,
        }
    }
}

/// How long the pointer may be off a hidden sidebar before it goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Linger {
    Brief,
    #[default]
    Balanced,
    Long,
}

impl Linger {
    pub const ALL: [Self; 3] = [Self::Brief, Self::Balanced, Self::Long];

    pub fn name(self) -> &'static str {
        match self {
            Self::Brief => "Brief",
            Self::Balanced => "Balanced",
            Self::Long => "Long",
        }
    }

    pub fn seconds(self) -> f64 {
        match self {
            Self::Brief => 0.12,
            Self::Balanced => 0.28,
            Self::Long => 0.7,
        }
    }
}

/// What a new tab is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Home {
    /// The time and a field.
    Minimal,
    /// Favourites, recent pages, worksets and notes.
    #[default]
    Productivity,
    /// A picture and a large clock; the field comes with typing.
    Ambient,
}

impl Home {
    pub const ALL: [Self; 3] = [Self::Minimal, Self::Productivity, Self::Ambient];

    pub fn name(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::Productivity => "Productivity",
            Self::Ambient => "Ambient",
        }
    }
}

/// What to do about power while the computer runs on its battery.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Power {
    /// The same as on mains.
    Off,
    /// When Windows is saving power.
    #[default]
    Auto,
    /// Whenever it runs on its battery.
    Battery,
}

impl Power {
    pub const ALL: [Self; 3] = [Self::Off, Self::Auto, Self::Battery];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Auto => "When saving",
            Self::Battery => "On battery",
        }
    }
}

/// A search engine somebody added: `w https://en.wikipedia.org/w/index.php?search=%s`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchEngine {
    /// Typed before what is looked for, it searches there.
    pub keyword: String,
    /// The address, with `%s` where what is looked for goes.
    pub url: String,
}

impl SearchEngine {
    const PLACE: &str = "%s";

    /// Reads a keyword and an address.
    pub fn read(typed: &str) -> Result<Self, &'static str> {
        let (keyword, url) =
            typed.trim().split_once(char::is_whitespace).ok_or("Type a keyword, a space and an address.")?;
        let engine = Self { keyword: keyword.to_lowercase(), url: url.trim().to_owned() };
        engine.check().map(|()| engine)
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.keyword.is_empty() || self.keyword.len() > 20 || !self.keyword.chars().all(char::is_alphanumeric) {
            return Err("The keyword has to be one word of letters and digits.");
        }
        let (before, _) = self.url.split_once(Self::PLACE).ok_or("The address needs %s where the search goes.")?;
        let secure = before.starts_with("https://") || before.starts_with("http://");
        // What is looked for may not decide which site is asked.
        let host = before.split_once("://").is_some_and(|(_, rest)| rest.contains(['/', '?']));
        if !secure || !host || self.url.len() > 500 || Location::from_url(&self.url).is_none() {
            return Err("The address has to begin with https:// and a site.");
        }
        Ok(())
    }

    /// The site it searches.
    pub fn name(&self) -> String {
        site(&self.url).to_owned()
    }

    fn search(&self, query: &str) -> Option<Location> {
        Location::from_url(&self.url.replacen(Self::PLACE, &encode(query), 1))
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
    /// Search engines the person added.
    pub engines: Vec<SearchEngine>,
    /// The keyword of the one used in place of `search`.
    pub engine: Option<String>,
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
    /// Hidden, the sidebar takes the strip above the page with it.
    pub sidebar_immersive: bool,
    pub sidebar_sense: Sense,
    pub sidebar_linger: Linger,
    /// Width of the open sidebar, in points.
    pub sidebar_width: f32,
    /// A close button on every tab, not only on the one in use and the one under the pointer.
    pub close_shown: bool,
    pub quality: Quality,
    pub home: Home,
    /// The date under the clock.
    pub date: bool,
    /// How much of the new tab's picture shows through, from 0 to 1.
    pub picture_light: f32,
    /// Whether new tabs have a note, and what it says.
    pub note: bool,
    pub notes: String,
    /// Whether Ctrl Tab goes to the tab used last instead of the next in the list.
    pub recent_tabs: bool,
    /// Keys chosen for actions, by the action's id, in place of the usual ones. None at all leaves the
    /// action without.
    pub keys: BTreeMap<String, Vec<String>>,
    /// Whether dragging with the right button does something.
    pub gestures: bool,
    /// What each direction does: an action's id, or nothing.
    pub gesture_actions: BTreeMap<String, String>,
    pub power: Power,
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
            engines: Vec::new(),
            engine: None,
            clock: true,
            shortcuts: true,
            wallpaper: None,
            memory: Memory::default(),
            tracking: Tracking::default(),
            download_folder: None,
            sidebar_open: true,
            sidebar_hides: false,
            sidebar_dwell: Dwell::default(),
            sidebar_immersive: false,
            sidebar_sense: Sense::default(),
            sidebar_linger: Linger::default(),
            quality: Quality::default(),
            home: Home::default(),
            date: true,
            picture_light: 0.6,
            note: false,
            notes: String::new(),
            recent_tabs: true,
            keys: BTreeMap::new(),
            gestures: false,
            gesture_actions: BTreeMap::new(),
            power: Power::default(),
            sidebar_width: Self::SIDEBAR_DEFAULT,
            close_shown: false,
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
            (false, true) if self.sidebar_immersive => SidebarMode::Immersive,
            (false, true) => SidebarMode::Sleek,
        }
    }

    /// Pinning remembers how the sidebar was folded, so that folding it goes back to that.
    pub fn set_sidebar(&mut self, mode: SidebarMode) {
        self.sidebar_open = mode == SidebarMode::Pinned;
        if !self.sidebar_open {
            self.sidebar_hides = mode.hides();
            self.sidebar_immersive = mode == SidebarMode::Immersive;
        }
    }

    pub const MOST_ENGINES: usize = 50;

    /// The name searches go by.
    pub fn search_name(&self) -> String {
        self.own_engine().map_or_else(|| self.search.name().to_owned(), SearchEngine::name)
    }

    fn own_engine(&self) -> Option<&SearchEngine> {
        let word = self.engine.as_ref()?;
        self.engines.iter().find(|engine| engine.keyword == *word)
    }

    /// Turns what someone typed into a place to go, and says who is searched if it is a search.
    pub fn find(&self, typed: &str) -> Option<(Location, Option<String>)> {
        let typed = typed.trim();
        if let Some((word, rest)) = typed.split_once(char::is_whitespace)
            && let Some(engine) = self.engines.iter().find(|engine| engine.keyword.eq_ignore_ascii_case(word))
        {
            return Some((engine.search(rest)?, Some(engine.name())));
        }
        let location = resolve(typed, self.search)?;
        if location.url() != self.search.search_url(typed) {
            return Some((location, None));
        }
        match self.own_engine() {
            Some(engine) => Some((engine.search(typed)?, Some(engine.name()))),
            None => Some((location, Some(self.search.name().to_owned()))),
        }
    }

    /// Adds a search engine, or changes the one with the same keyword.
    pub fn add_engine(&mut self, engine: SearchEngine) -> Result<(), &'static str> {
        engine.check()?;
        let known = self.engines.iter().position(|known| known.keyword == engine.keyword);
        match known {
            Some(place) => self.engines[place] = engine,
            None if self.engines.len() >= Self::MOST_ENGINES => return Err("There are too many already."),
            None => self.engines.push(engine),
        }
        Ok(())
    }

    /// The longest note kept.
    pub const MOST_NOTES: usize = 4000;

    pub(crate) fn repaired(mut self) -> Self {
        self.picture_light = if self.picture_light.is_finite() { self.picture_light.clamp(0.0, 1.0) } else { 0.6 };
        if self.notes.len() > Self::MOST_NOTES {
            self.notes = self.notes.chars().take(Self::MOST_NOTES / 4).collect();
        }
        self.engines.retain(|engine| engine.check().is_ok());
        self.engines.truncate(Self::MOST_ENGINES);
        self.engine = self.engine.take().filter(|word| self.engines.iter().any(|engine| engine.keyword == *word));
        self.sidebar_width = if self.sidebar_width.is_finite() {
            self.sidebar_width.clamp(Self::SIDEBAR_MIN, Self::SIDEBAR_MAX)
        } else {
            Self::SIDEBAR_DEFAULT
        };
        self
    }
}
