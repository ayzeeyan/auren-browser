use crate::{InternalPage, Location, display_url};

/// Identifies a tab for the life of the profile. Ids are never reused, so a stale id can only miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub(crate) u64);

impl TabId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Load {
    #[default]
    Idle,
    Loading,
    /// The page did not load. The text says why, for a person.
    Failed(String),
}

/// What going back or forward amounts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The content engine moves within its own history.
    Engine,
    /// The tab moved to another of its locations.
    Moved,
}

/// Longest trail of locations a tab keeps.
const TRAIL: usize = 32;

/// One tab.
///
/// `trail` holds the places the tab has been *as Auren sees them*: internal pages, and visits to
/// the web. A run of pages inside the web is one entry, because the engine keeps that history
/// itself (with scroll positions and form state) and reports only whether it can move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    id: TabId,
    pub(crate) pinned: bool,
    trail: Vec<Location>,
    at: usize,
    title: Option<String>,
    pub load: Load,
    engine_back: bool,
    engine_forward: bool,
}

impl Tab {
    pub(crate) fn new(id: TabId, location: Location) -> Self {
        Self {
            id,
            pinned: false,
            trail: vec![location],
            at: 0,
            title: None,
            load: Load::Idle,
            engine_back: false,
            engine_forward: false,
        }
    }

    pub fn id(&self) -> TabId {
        self.id
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn location(&self) -> &Location {
        &self.trail[self.at]
    }

    /// The page's own title, or the best name available without one.
    pub fn title(&self) -> &str {
        match (self.location(), &self.title) {
            (Location::Internal(page), _) => page.title(),
            (Location::Web(_), Some(title)) => title,
            (Location::Web(url), None) => display_url(url),
        }
    }

    /// The title the page gave itself, if any.
    pub fn page_title(&self) -> Option<&str> {
        self.title.as_deref().filter(|_| self.location().is_web())
    }

    pub(crate) fn set_title(&mut self, title: &str) {
        let title = title.trim();
        self.title = (!title.is_empty()).then(|| title.chars().take(200).collect());
    }

    pub(crate) fn navigate(&mut self, location: Location) {
        self.load = Load::Idle;
        self.title = None;
        if location.is_web() && self.location().is_web() {
            self.trail[self.at] = location;
            return;
        }
        if *self.location() == location {
            return;
        }
        self.trail.truncate(self.at + 1);
        self.trail.push(location);
        if self.trail.len() > TRAIL {
            self.trail.remove(0);
        }
        self.at = self.trail.len() - 1;
    }

    /// The engine arrived somewhere: a link, a redirect, or its own back and forward.
    pub(crate) fn set_web_url(&mut self, url: &str) {
        if let (Location::Web(current), Some(Location::Web(new))) = (&mut self.trail[self.at], Location::from_url(url))
        {
            *current = new;
        }
    }

    pub(crate) fn set_engine_history(&mut self, back: bool, forward: bool) {
        self.engine_back = back;
        self.engine_forward = forward;
    }

    pub fn can_go_back(&self) -> bool {
        self.at > 0 || (self.location().is_web() && self.engine_back)
    }

    pub fn can_go_forward(&self) -> bool {
        self.at + 1 < self.trail.len() || (self.location().is_web() && self.engine_forward)
    }

    pub(crate) fn go_back(&mut self) -> Option<Step> {
        if self.location().is_web() && self.engine_back {
            return Some(Step::Engine);
        }
        self.at = self.at.checked_sub(1)?;
        self.load = Load::Idle;
        Some(Step::Moved)
    }

    pub(crate) fn go_forward(&mut self) -> Option<Step> {
        if self.location().is_web() && self.engine_forward {
            return Some(Step::Engine);
        }
        if self.at + 1 >= self.trail.len() {
            return None;
        }
        self.at += 1;
        self.load = Load::Idle;
        Some(Step::Moved)
    }

    /// A blank new tab with nowhere to go back to: closing it loses nothing.
    pub fn is_blank(&self) -> bool {
        self.trail == [Location::Internal(InternalPage::NewTab)]
    }
}
