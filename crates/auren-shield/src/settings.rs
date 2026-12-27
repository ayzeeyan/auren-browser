//! What the person has chosen, as it is kept in `shield.json`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Off,
    #[default]
    Standard,
    /// Standard, and no frames or pings from other sites. Breaks embedded videos, payments and sign-in.
    Strict,
    Custom,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Off, Self::Standard, Self::Strict, Self::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Standard => "Standard",
            Self::Strict => "Strict",
            Self::Custom => "Custom",
        }
    }
}

/// What Shield does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parts {
    pub ads: bool,
    pub trackers: bool,
    /// Hides what rules name in the page itself.
    pub hiding: bool,
    /// Blocks every frame and ping that goes to another site.
    pub frames: bool,
}

impl Parts {
    pub const NONE: Self = Self { ads: false, trackers: false, hiding: false, frames: false };
    pub const STANDARD: Self = Self { ads: true, trackers: true, hiding: true, frames: false };
}

impl Default for Parts {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListState {
    pub enabled: bool,
    /// What the server calls the version that is here.
    pub etag: Option<String>,
    /// When the list last changed, and when its server was last asked, in seconds since 1970.
    pub updated: u64,
    pub checked: u64,
    pub rules: usize,
    /// Rules in it that Auren cannot read or does not carry out.
    pub skipped: usize,
    /// Why the last try to fetch it failed.
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counts {
    /// Every request blocked, trackers included.
    pub blocked: u64,
    pub trackers: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub level: Level,
    /// What Custom does.
    pub custom: Parts,
    pub lists: BTreeMap<String, ListState>,
    /// Fetches new versions of the lists in use every few days.
    pub refresh: bool,
    /// The person's own rules, one to a line.
    pub rules: Vec<String>,
    /// Sites where Shield does nothing, by registrable domain.
    pub sites: BTreeSet<String>,
    /// How much was blocked outside private tabs. Which requests they were is not kept.
    pub counts: Counts,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            level: Level::default(),
            custom: Parts::default(),
            lists: BTreeMap::new(),
            refresh: true,
            rules: Vec::new(),
            sites: BTreeSet::new(),
            counts: Counts::default(),
        }
    }
}

impl Settings {
    pub const VERSION: u32 = 1;
    pub const MOST_RULES: usize = 5000;
    pub const MOST_SITES: usize = 5000;

    pub fn parts(&self) -> Parts {
        match self.level {
            Level::Off => Parts::NONE,
            Level::Standard => Parts::STANDARD,
            Level::Strict => Parts { frames: true, ..Parts::STANDARD },
            Level::Custom => self.custom,
        }
    }

    pub fn list(&self, id: &str) -> Option<&ListState> {
        self.lists.get(id)
    }

    pub(crate) fn repaired(mut self) -> Self {
        self.version = Self::VERSION;
        self.rules.retain(|rule| crate::check_rule(rule).is_ok());
        self.rules.truncate(Self::MOST_RULES);
        self.lists.retain(|id, _| crate::lists::by_id(id).is_some());
        while self.sites.len() > Self::MOST_SITES {
            self.sites.pop_last();
        }
        self
    }
}
