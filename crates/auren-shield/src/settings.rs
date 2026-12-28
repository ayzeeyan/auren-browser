//! What the person has chosen, as it is kept in `shield.json`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Off,
    #[default]
    Standard,
    Custom,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Off, Self::Standard, Self::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Standard => "Standard",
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
}

impl Parts {
    pub const NONE: Self = Self { ads: false, trackers: false, hiding: false };
    pub const STANDARD: Self = Self { ads: true, trackers: true, hiding: true };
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
    /// Blocks every frame and ping that goes to another site, whatever the lists say. Breaks embedded videos,
    /// payments and signing in.
    pub aggressive: bool,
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
            aggressive: false,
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
            Level::Custom => self.custom,
        }
    }

    pub fn list(&self, id: &str) -> Option<&ListState> {
        self.lists.get(id)
    }

    /// Reads settings as they were kept, also by versions before 1.0, where being aggressive was a level.
    pub(crate) fn read(text: &[u8]) -> serde_json::Result<Self> {
        let mut kept: Value = serde_json::from_slice(text)?;
        let strict = kept["level"] == "Strict";
        let custom = kept["level"] == "Custom" && kept["custom"]["frames"] == true;
        if let Some(kept) = kept.as_object_mut().filter(|_| strict || custom) {
            kept.insert("aggressive".into(), true.into());
            if strict {
                kept.insert("level".into(), "Standard".into());
            }
        }
        serde_json::from_value(kept).map(Self::repaired)
    }

    fn repaired(mut self) -> Self {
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
