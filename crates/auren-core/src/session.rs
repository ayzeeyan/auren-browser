//! What is written to disk. These types are the file format, kept apart from the live model so the
//! model can change without silently changing the files.
//!
//! Reading is forgiving: a missing field takes its default and a broken reference is repaired, so
//! a damaged or hand-edited file costs as little as possible and can never break an invariant.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::browser::{Closed, clean_name};
use crate::{
    Bookmark, Browser, Group, GroupId, Library, Location, Material, PageView, Preferences, Split, Startup, Tab, TabId,
    Visit, WindowFrame, Workset, Workspace, WorkspaceId,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionFile {
    pub version: u32,
    pub preferences: Preferences,
    window: Option<WindowFrame>,
    workspaces: Vec<WorkspaceEntry>,
    /// Index of the active workspace.
    active: usize,
    closed: Vec<ClosedEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct WorkspaceEntry {
    name: String,
    accent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    material: Option<Material>,
    tabs: Vec<TabEntry>,
    active: usize,
    split: Option<SplitEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<GroupEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct GroupEntry {
    name: String,
    accent: u8,
    collapsed: bool,
}

impl GroupEntry {
    fn of(group: &Group) -> Self {
        Self { name: group.name.clone(), accent: group.accent, collapsed: group.collapsed }
    }

    fn group(self, id: GroupId) -> Group {
        let name = clean_name(&self.name).unwrap_or_else(|| "Group".to_owned());
        Group { id, name, accent: self.accent % Workspace::ACCENTS, collapsed: self.collapsed }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct TabEntry {
    url: Location,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pinned: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    keep: bool,
    /// Index of its group.
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<usize>,
    /// Addresses behind and ahead of this one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    before: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    after: Vec<String>,
    #[serde(skip_serializing_if = "is_plain")]
    view: PageView,
}

fn is_plain(view: &PageView) -> bool {
    *view == PageView::default()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SplitEntry {
    left: usize,
    right: usize,
    ratio: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct ClosedEntry {
    workspace: usize,
    index: usize,
    url: Location,
    title: Option<String>,
    pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<GroupEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryFile {
    pub version: u32,
    bookmarks: Vec<Bookmark>,
    visits: Vec<Visit>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    zooms: BTreeMap<String, u16>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "crate::workset::forgiving")]
    worksets: Vec<Workset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latest: Option<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    awake: BTreeSet<String>,
}

impl SessionFile {
    pub const VERSION: u32 = 1;
}

impl SessionFile {
    /// The web pages in it, and the workspaces with any.
    pub fn size(&self) -> (usize, usize) {
        let count = |w: &WorkspaceEntry| w.tabs.iter().filter(|tab| tab.url.is_web()).count();
        (self.workspaces.iter().map(count).sum(), self.workspaces.iter().filter(|w| count(w) > 0).count())
    }

    pub(crate) fn only_tabs(mut self) -> Self {
        self.preferences = Preferences::default();
        self.closed.clear();
        self.window = None;
        self
    }
}

impl Browser {
    /// Opens the tabs of an earlier session, each workspace as a new one. They load once looked at. Returns how
    /// many came.
    pub fn open_session(&mut self, session: SessionFile) -> usize {
        let (tabs, _) = session.size();
        let first = self.workspaces.len();
        for mut entry in session.workspaces {
            if entry.tabs.iter().any(|tab| tab.url.is_web()) {
                entry.tabs.truncate(Self::MOST_TAKEN);
                self.restore_workspace(entry, false);
            }
        }
        if let Some(workspace) = self.workspaces.get(first) {
            self.current = workspace.id;
        }
        tabs
    }

    /// The most tabs one workspace takes from a file.
    const MOST_TAKEN: usize = 2000;
}

impl LibraryFile {
    pub const VERSION: u32 = 1;
}

/// Groups with something in them that is saved.
fn kept_groups(w: &Workspace) -> impl Iterator<Item = &Group> {
    w.groups.iter().filter(|g| w.tabs.iter().any(|t| t.group == Some(g.id) && !t.private))
}

impl Browser {
    pub fn session(&self) -> SessionFile {
        // Private tabs are left out, and places are counted without them.
        let at = |w: &Workspace, id: TabId| w.tabs.iter().filter(|t| !t.private).position(|t| t.id() == id);
        let near = |w: &Workspace| {
            let before = w.tabs.iter().take_while(|t| t.id() != w.active).filter(|t| !t.private).count();
            before.min(w.tabs.iter().filter(|t| !t.private).count().saturating_sub(1))
        };
        let position = |id| self.workspaces.iter().position(|w| w.id == id);
        SessionFile {
            version: SessionFile::VERSION,
            preferences: self.prefs.clone(),
            window: self.window,
            active: position(self.current).unwrap_or(0),
            workspaces: self
                .workspaces
                .iter()
                .map(|w| WorkspaceEntry {
                    name: w.name.clone(),
                    accent: w.accent,
                    material: w.material,
                    active: near(w),
                    split: w.split.and_then(|s| {
                        Some(SplitEntry { left: at(w, s.left)?, right: at(w, s.right)?, ratio: s.ratio })
                    }),
                    groups: kept_groups(w).map(GroupEntry::of).collect(),
                    tabs: w
                        .tabs
                        .iter()
                        .filter(|t| !t.private)
                        .map(|t| {
                            let (before, after) = t.kept();
                            TabEntry {
                                url: t.location().clone(),
                                title: t.page_title().map(str::to_owned),
                                pinned: t.pinned(),
                                keep: t.keep,
                                group: kept_groups(w).position(|g| Some(g.id) == t.group),
                                before,
                                after,
                                view: t.view,
                            }
                        })
                        .collect(),
                })
                .collect(),
            closed: self
                .closed
                .iter()
                .map(|c| ClosedEntry {
                    workspace: position(c.workspace).unwrap_or(usize::MAX),
                    index: c.index,
                    url: c.location.clone(),
                    title: c.title.clone(),
                    pinned: c.pinned,
                    group: c.group.as_ref().map(GroupEntry::of),
                })
                .collect(),
        }
    }

    pub fn library_file(&self) -> LibraryFile {
        LibraryFile {
            version: LibraryFile::VERSION,
            bookmarks: self.library.bookmarks.clone(),
            visits: self.library.visits.clone(),
            zooms: self.library.zooms.clone(),
            worksets: self.library.worksets.clone(),
            latest: self.library.latest.clone(),
            awake: self.library.awake.clone(),
        }
    }

    /// Rebuilds a browser from what was saved, repairing whatever does not hold together.
    pub fn restore(session: SessionFile, library: LibraryFile) -> Self {
        let mut browser = Self {
            workspaces: Vec::new(),
            current: WorkspaceId(0),
            closed: Vec::new(),
            next_id: 1,
            peek: None,
            prefs: session.preferences.repaired(),
            library: Library {
                bookmarks: library.bookmarks,
                visits: library.visits,
                zooms: library.zooms,
                worksets: library.worksets,
                latest: library.latest,
                awake: library.awake,
            }
            .repaired(),
            window: session.window.filter(|w| w.scale.is_finite() && w.scale > 0.0),
        };
        let fresh = browser.prefs.startup == Startup::NewTab;
        for entry in session.workspaces {
            browser.restore_workspace(entry, fresh);
        }
        if browser.workspaces.is_empty() {
            let id = browser.add_workspace("Personal");
            browser.current = id;
        } else {
            let index = session.active.min(browser.workspaces.len() - 1);
            browser.current = browser.workspaces[index].id;
        }
        let excess = session.closed.len().saturating_sub(Self::MAX_CLOSED);
        for c in session.closed.into_iter().skip(excess) {
            let workspace = browser.workspaces.get(c.workspace).map_or(WorkspaceId(0), |w| w.id);
            let group = c.group.map(|group| browser.known_group(workspace, group));
            let tab = browser.issue_tab_id();
            browser.closed.push(Closed {
                tab,
                workspace,
                index: c.index,
                location: c.url,
                title: c.title,
                pinned: c.pinned,
                group,
                active: false,
            });
        }
        browser
    }

    /// The group a closed tab was in, which others may be in too: the file names groups only by what they show.
    fn known_group(&mut self, workspace: WorkspaceId, entry: GroupEntry) -> Group {
        let group = entry.group(GroupId(0));
        let open = self.workspaces.iter().filter(|w| w.id == workspace).flat_map(|w| &w.groups);
        let closed = self.closed.iter().filter(|c| c.workspace == workspace).filter_map(|c| c.group.as_ref());
        let same = |g: &&Group| g.name == group.name && g.accent == group.accent;
        let id = open.chain(closed).find(same).map(|g| g.id);
        Group { id: id.unwrap_or_else(|| GroupId(self.issue_id())), ..group }
    }

    fn restore_workspace(&mut self, entry: WorkspaceEntry, fresh: bool) {
        let id = self.add_workspace(&entry.name);
        let last = self.workspaces.len() - 1;
        let blank = self.workspaces[last].tabs.remove(0);
        let groups: Vec<Group> = entry.groups.into_iter().map(|g| g.group(GroupId(self.issue_id()))).collect();
        // Positions refer to the file, so tabs keep theirs until the split and active tab are found.
        let mut tabs: Vec<Option<Tab>> = Vec::with_capacity(entry.tabs.len());
        for saved in entry.tabs {
            if fresh && !saved.pinned {
                tabs.push(None);
                continue;
            }
            let mut tab = Tab::new(TabId(self.next_id), saved.url);
            self.next_id += 1;
            tab.pinned = saved.pinned;
            tab.keep = saved.keep;
            tab.group = saved.group.and_then(|index| groups.get(index)).map(|group| group.id);
            tab.set_title(saved.title.as_deref().unwrap_or_default());
            tab.restore_kept(saved.before, saved.after, saved.view);
            tabs.push(Some(tab));
        }
        let at = |index: usize| tabs.get(index).and_then(|t| t.as_ref()).map(Tab::id);
        let active = at(entry.active).filter(|_| !fresh);
        let split = entry.split.and_then(|s| {
            let (left, right) = (at(s.left)?, at(s.right)?);
            let ratio = if s.ratio.is_finite() { s.ratio.clamp(Split::MIN, Split::MAX) } else { 0.5 };
            (left != right).then_some(Split { left, right, ratio })
        });
        let mut tabs: Vec<Tab> = tabs.into_iter().flatten().collect();
        if tabs.is_empty() || fresh {
            tabs.push(blank);
        }
        // Stable, so order within each section survives.
        tabs.sort_by_key(|tab| !tab.pinned);
        let last = tabs[tabs.len() - 1].id();
        if let Some(workspace) = self.workspaces.iter_mut().find(|w| w.id == id) {
            workspace.accent = entry.accent % Workspace::ACCENTS;
            workspace.material = entry.material;
            workspace.active = active.unwrap_or(if fresh { last } else { tabs[0].id() });
            workspace.tabs = tabs;
            workspace.split = split;
            workspace.groups = groups;
            workspace.settle();
        }
    }
}
