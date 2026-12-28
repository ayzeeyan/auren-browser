use serde::{Deserialize, Serialize};

use crate::{GroupId, InternalPage, Location, display_url};

/// Identifies a tab for the life of the profile. Ids are never reused, so a stale id can only miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub(crate) u64);

impl TabId {
    /// Never issued: stands for no tab in particular.
    pub const NONE: Self = Self(0);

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

/// What is known of the page a tab shows, as against the address it was sent to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trust {
    /// On its way, stopped or failed: the address says where the tab is going, not whose page it is.
    #[default]
    Unknown,
    /// The page came, over a connection nobody can read or change.
    Encrypted,
    /// The page came in some other way.
    Open,
}

/// What going back or forward amounts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The content engine moves within its own history.
    Engine,
    /// The tab moved to another of its locations.
    Moved,
    /// The place is from an earlier life of the page, so it needs a new one. It is loaded by its
    /// address alone: a form sent back then is not sent again.
    Reopened,
}

/// How a page was being looked at, kept while the tab has no page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageView {
    pub scroll: [i32; 2],
    /// In percent.
    pub zoom: u16,
    pub muted: bool,
}

impl Default for PageView {
    fn default() -> Self {
        Self { scroll: [0, 0], zoom: 100, muted: false }
    }
}

/// Scheme, host and port, as written.
fn origin(url: &str) -> &str {
    let start = url.find("://").map_or(0, |at| at + 3);
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |at| start + at);
    &url[..end]
}

/// Pages kept on each side of the current one, and the longest address worth keeping.
const KEPT: usize = 25;
const KEPT_URL: usize = 4096;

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
    pub(crate) group: Option<GroupId>,
    /// Leaves no trace: not saved, not in history, and its page has cookies of its own.
    pub(crate) private: bool,
    /// Its page is never paused or unloaded.
    pub keep: bool,
    trail: Vec<Location>,
    at: usize,
    title: Option<String>,
    pub load: Load,
    trust: Trust,
    engine_back: bool,
    engine_forward: bool,
    /// Addresses the engine holds behind and ahead of the current one, nearest last and first.
    engine_trail: (Vec<String>, Vec<String>),
    /// The same from earlier lives of the page, beyond what the engine holds.
    before: Vec<String>,
    after: Vec<String>,
    /// No engine page stands behind this tab.
    resting: bool,
    pub view: PageView,
}

impl Tab {
    pub(crate) fn new(id: TabId, location: Location) -> Self {
        Self {
            id,
            pinned: false,
            group: None,
            private: false,
            keep: false,
            trail: vec![location],
            at: 0,
            title: None,
            load: Load::Idle,
            trust: Trust::Unknown,
            engine_back: false,
            engine_forward: false,
            engine_trail: Default::default(),
            before: Vec::new(),
            after: Vec::new(),
            resting: true,
            view: PageView::default(),
        }
    }

    pub fn id(&self) -> TabId {
        self.id
    }

    pub fn group(&self) -> Option<GroupId> {
        self.group
    }

    /// Whether it is remembered once closed. Blank and private tabs are not.
    pub(crate) fn leaves_a_trace(&self) -> bool {
        !self.location().is_new_tab() && !self.private
    }

    pub fn private(&self) -> bool {
        self.private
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

    pub fn trust(&self) -> Trust {
        self.trust
    }

    /// The engine began to show the page at this address.
    pub(crate) fn commit(&mut self, url: &str) {
        self.set_web_url(url);
        self.trust = match self.location() {
            Location::Web(url) if url.starts_with("https:") => Trust::Encrypted,
            Location::Web(_) => Trust::Open,
            Location::Internal(_) => Trust::Unknown,
        };
    }

    pub(crate) fn set_load(&mut self, load: Load) {
        if matches!(load, Load::Failed(_)) {
            self.trust = Trust::Unknown;
        }
        self.load = load;
    }

    pub(crate) fn navigate(&mut self, location: Location) {
        self.load = Load::Idle;
        self.trust = Trust::Unknown;
        self.title = None;
        if location != *self.location() {
            self.view.scroll = [0, 0];
        }
        if location.is_web() && self.location().is_web() {
            if self.resting && location != *self.location() {
                self.before.push(self.location().url().to_owned());
                self.after.clear();
                self.trim();
            }
            self.trail[self.at] = location;
            return;
        }
        if *self.location() == location {
            return;
        }
        self.forget_kept();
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
            // Within a site a page may change its own address. Elsewhere is another page.
            if origin(current) != origin(&new) {
                self.trust = Trust::Unknown;
            }
            *current = new;
        }
    }

    pub(crate) fn set_engine_history(&mut self, back: bool, forward: bool) {
        self.resting = false;
        self.engine_back = back;
        self.engine_forward = forward;
    }

    /// What the engine says lies behind and ahead of the page it shows.
    pub(crate) fn set_engine_trail(&mut self, before: Vec<String>, after: Vec<String>) {
        self.resting = false;
        // The page began at the current address, so anything behind it was visited since then, and
        // that ends the old way forward.
        if !before.is_empty() {
            self.after.clear();
        }
        self.engine_trail = (before, after);
    }

    /// The engine's page is gone: what it knew becomes the tab's to keep.
    pub(crate) fn rest(&mut self) {
        let (before, mut after) = std::mem::take(&mut self.engine_trail);
        self.before.extend(before);
        after.append(&mut self.after);
        self.after = after;
        self.trim();
        (self.engine_back, self.engine_forward, self.resting) = (false, false, true);
        self.trust = Trust::Unknown;
    }

    fn trim(&mut self) {
        let keep = |url: &String| url.len() <= KEPT_URL && Location::from_url(url).is_some_and(|l| l.is_web());
        self.before.retain(keep);
        self.after.retain(keep);
        self.before.drain(..self.before.len().saturating_sub(KEPT));
        self.after.truncate(KEPT);
    }

    /// Forgets where the tab has been, but not where it is.
    pub(crate) fn forget_trail(&mut self) {
        self.forget_kept();
        self.engine_trail = Default::default();
        self.trail = vec![self.location().clone()];
        self.at = 0;
        (self.engine_back, self.engine_forward) = (false, false);
    }

    fn forget_kept(&mut self) {
        self.before.clear();
        self.after.clear();
    }

    /// Every address behind and ahead of this one, for saving.
    pub(crate) fn kept(&self) -> (Vec<String>, Vec<String>) {
        let mut all = self.clone();
        all.rest();
        if self.location().is_web() { (all.before, all.after) } else { Default::default() }
    }

    pub(crate) fn restore_kept(&mut self, before: Vec<String>, after: Vec<String>, view: PageView) {
        (self.before, self.after) = (before, after);
        self.view = PageView { zoom: view.zoom.clamp(25, 500), ..view };
        self.trim();
    }

    /// Moves to a kept address, leaving the current one on the other side.
    fn reopen(&mut self, back: bool) -> Option<Step> {
        self.rest();
        let url = if back { self.before.pop() } else { (!self.after.is_empty()).then(|| self.after.remove(0)) }?;
        let here = self.location().url().to_owned();
        if back {
            self.after.insert(0, here)
        } else {
            self.before.push(here)
        }
        self.trail[self.at] = Location::from_url(&url)?;
        self.load = Load::Idle;
        self.title = None;
        self.view.scroll = [0, 0];
        Some(Step::Reopened)
    }

    pub fn can_go_back(&self) -> bool {
        self.at > 0 || (self.location().is_web() && (self.engine_back || !self.before.is_empty()))
    }

    pub fn can_go_forward(&self) -> bool {
        self.at + 1 < self.trail.len() || (self.location().is_web() && (self.engine_forward || !self.after.is_empty()))
    }

    pub(crate) fn go_back(&mut self) -> Option<Step> {
        if self.location().is_web() && self.engine_back {
            return Some(Step::Engine);
        }
        if self.location().is_web() && !self.before.is_empty() {
            return self.reopen(true);
        }
        self.at = self.at.checked_sub(1)?;
        self.forget_kept();
        self.load = Load::Idle;
        self.trust = Trust::Unknown;
        Some(Step::Moved)
    }

    pub(crate) fn go_forward(&mut self) -> Option<Step> {
        if self.location().is_web() && self.engine_forward {
            return Some(Step::Engine);
        }
        if self.location().is_web() && !self.after.is_empty() {
            return self.reopen(false);
        }
        if self.at + 1 >= self.trail.len() {
            return None;
        }
        self.at += 1;
        self.forget_kept();
        self.load = Load::Idle;
        self.trust = Trust::Unknown;
        Some(Step::Moved)
    }

    /// A blank new tab with nowhere to go back to: closing it loses nothing.
    pub fn is_blank(&self) -> bool {
        self.trail == [Location::Internal(InternalPage::NewTab)]
    }
}
