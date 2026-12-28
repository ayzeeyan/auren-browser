use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Location, Workset};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub url: String,
    pub title: String,
    /// The folder it is in, or nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visit {
    pub url: String,
    pub title: String,
    /// Seconds since the Unix epoch.
    pub at: u64,
}

/// Where a bookmark stands, told by the address of the one next to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    Before(String),
    Behind(String),
}

/// Bookmarks and history, shared by every workspace.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub(crate) bookmarks: Vec<Bookmark>,
    /// Oldest first.
    pub(crate) visits: Vec<Visit>,
    /// How large each site's pages are drawn, in percent, where that is not 100.
    pub(crate) zooms: BTreeMap<String, u16>,
    pub(crate) worksets: Vec<Workset>,
    /// The name of the workset that was saved or opened last.
    pub(crate) latest: Option<String>,
    /// Sites whose pages are never paused or unloaded.
    pub(crate) awake: BTreeSet<String>,
}

impl Library {
    pub const MAX_VISITS: usize = 2000;
    pub const MAX_BOOKMARKS: usize = 5000;
    const MAX_ZOOMS: usize = 500;
    const MAX_AWAKE: usize = 500;
    /// Returning to the page just visited within this many seconds is the same visit.
    const SAME_VISIT: u64 = 1800;

    pub fn bookmarks(&self) -> &[Bookmark] {
        &self.bookmarks
    }

    /// Newest first.
    pub fn visits(&self) -> impl DoubleEndedIterator<Item = &Visit> {
        self.visits.iter().rev()
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    /// Adds the page, or removes it if it was there. Returns whether it is bookmarked now.
    pub fn toggle_bookmark(&mut self, url: &str, title: &str) -> bool {
        if self.remove_bookmark(url) {
            return false;
        }
        if self.bookmarks.len() >= Self::MAX_BOOKMARKS {
            return false;
        }
        self.bookmarks.push(Bookmark { url: url.to_owned(), title: title.to_owned(), folder: String::new() });
        true
    }

    /// Adds bookmarks from elsewhere. Returns how many were new.
    pub fn add_bookmarks(&mut self, bookmarks: Vec<Bookmark>) -> usize {
        let before = self.bookmarks.len();
        let mut known: std::collections::HashSet<String> = self.bookmarks.iter().map(|b| b.url.clone()).collect();
        for bookmark in bookmarks {
            if self.bookmarks.len() < Self::MAX_BOOKMARKS && known.insert(bookmark.url.clone()) {
                self.bookmarks.push(bookmark);
            }
        }
        self.bookmarks.len() - before
    }

    /// Folders with something in them, in the order they came to be.
    pub fn folders(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for b in &self.bookmarks {
            if !b.folder.is_empty() && !out.contains(&b.folder.as_str()) {
                out.push(&b.folder);
            }
        }
        out
    }

    /// Puts a bookmark in a folder, which begins to exist if it did not. No name takes it out.
    pub fn file_bookmark(&mut self, url: &str, folder: &str) {
        if let Some(bookmark) = self.bookmarks.iter_mut().find(|b| b.url == url) {
            folder.trim().clone_into(&mut bookmark.folder);
        }
    }

    /// Renames a folder. The name of another merges them; no name leaves its bookmarks loose.
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        for bookmark in self.bookmarks.iter_mut().filter(|b| b.folder == from && !from.is_empty()) {
            to.trim().clone_into(&mut bookmark.folder);
        }
    }

    /// How large a site's pages are drawn, in percent.
    pub fn zoom(&self, site: &str) -> Option<u16> {
        self.zooms.get(site).copied()
    }

    pub fn set_zoom(&mut self, site: &str, percent: u16) {
        if percent == 100 {
            self.zooms.remove(site);
        } else if !site.is_empty() && (self.zooms.len() < Self::MAX_ZOOMS || self.zooms.contains_key(site)) {
            self.zooms.insert(site.to_owned(), percent);
        }
    }

    /// Sites whose pages are never paused or unloaded.
    pub fn awake(&self) -> impl Iterator<Item = &str> {
        self.awake.iter().map(String::as_str)
    }

    pub fn is_awake(&self, site: &str) -> bool {
        self.awake.contains(site)
    }

    pub fn set_awake(&mut self, site: &str, awake: bool) {
        if !awake {
            self.awake.remove(site);
        } else if !site.is_empty() && self.awake.len() < Self::MAX_AWAKE {
            self.awake.insert(site.to_owned());
        }
    }

    /// Forgets them all: the list says which sites were visited.
    pub fn clear_zooms(&mut self) {
        self.zooms.clear();
    }

    /// An empty title falls back to the address.
    pub fn rename_bookmark(&mut self, url: &str, title: &str) {
        if let Some(bookmark) = self.bookmarks.iter_mut().find(|b| b.url == url) {
            title.trim().clone_into(&mut bookmark.title);
        }
    }

    /// Where a bookmark is now, unless it is the only one.
    pub fn bookmark_place(&self, url: &str) -> Option<Beside> {
        let at = self.bookmarks.iter().position(|b| b.url == url)?;
        let next = self.bookmarks.get(at + 1).map(|b| Beside::Before(b.url.clone()));
        next.or_else(|| Some(Beside::Behind(self.bookmarks.get(at.checked_sub(1)?)?.url.clone())))
    }

    /// Puts a bookmark next to another. Returns whether that changed anything.
    pub fn move_bookmark(&mut self, url: &str, to: &Beside) -> bool {
        let (other, behind) = match to {
            Beside::Before(other) => (other, 0),
            Beside::Behind(other) => (other, 1),
        };
        let at = |url: &str| self.bookmarks.iter().position(|b| b.url == url);
        let (Some(from), Some(beside)) = (at(url), at(other)) else { return false };
        if from == beside {
            return false;
        }
        let to = beside + behind - usize::from(from < beside);
        let bookmark = self.bookmarks.remove(from);
        self.bookmarks.insert(to, bookmark);
        from != to
    }

    pub fn remove_bookmark(&mut self, url: &str) -> bool {
        let before = self.bookmarks.len();
        self.bookmarks.retain(|b| b.url != url);
        self.bookmarks.len() != before
    }

    pub fn record_visit(&mut self, url: &str, title: &str, now: u64) {
        if let Some(last) = self.visits.last_mut()
            && last.url == url
            && now.saturating_sub(last.at) < Self::SAME_VISIT
        {
            last.at = now;
            return;
        }
        if self.visits.len() >= Self::MAX_VISITS {
            // In blocks, so a full history does not shift on every visit.
            self.visits.drain(..Self::MAX_VISITS / 10);
        }
        self.visits.push(Visit { url: url.to_owned(), title: title.to_owned(), at: now });
    }

    /// Titles usually arrive after the visit does.
    pub fn retitle_visit(&mut self, url: &str, title: &str) {
        if let Some(visit) = self.visits.iter_mut().rev().take(20).find(|v| v.url == url) {
            title.clone_into(&mut visit.title);
        }
    }

    /// Forgets every visit at or after `from`.
    pub fn forget_since(&mut self, from: u64) {
        self.visits.retain(|v| v.at < from);
    }

    pub fn remove_visit(&mut self, url: &str, at: u64) {
        self.visits.retain(|v| v.url != url || v.at != at);
    }

    pub fn clear_visits(&mut self) {
        self.visits = Vec::new();
    }

    pub(crate) fn repaired(mut self) -> Self {
        let web = |url: &str| Location::from_url(url).is_some_and(|l| l.is_web());
        self.bookmarks.retain(|b| web(&b.url));
        self.bookmarks.truncate(Self::MAX_BOOKMARKS);
        self.visits.retain(|v| web(&v.url));
        let excess = self.visits.len().saturating_sub(Self::MAX_VISITS);
        self.visits.drain(..excess);
        self.zooms.retain(|_, zoom| (25..=500).contains(zoom));
        self.worksets = self.worksets.into_iter().filter_map(Workset::repaired).take(Self::MAX_WORKSETS).collect();
        self.awake.retain(|site| !site.is_empty());
        self
    }
}
