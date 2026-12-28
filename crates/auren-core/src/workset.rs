//! Worksets: tabs, with their groups and split, saved together under a name to open again later.
//!
//! A workset holds addresses and names, and nothing of how the pages were used: no trail, no scroll
//! position, nothing typed. Private tabs, peeks and Auren's own pages are never in one.

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

use crate::browser::clean_name;
use crate::{Browser, Group, GroupId, Library, Location, Split, Tab, TabId, Workspace, WorkspaceId};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workset {
    pub(crate) name: String,
    #[serde(deserialize_with = "forgiving")]
    pub(crate) tabs: Vec<WorksetTab>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "forgiving")]
    groups: Vec<WorksetGroup>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "forgiving_one")]
    split: Option<WorksetSplit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorksetTab {
    pub url: String,
    pub title: String,
    /// Index of its group.
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct WorksetGroup {
    name: String,
    accent: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct WorksetSplit {
    left: usize,
    right: usize,
    ratio: f32,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Maybe<T> {
    Good(T),
    Bad(IgnoredAny),
}

impl<T> Maybe<T> {
    fn good(self) -> Option<T> {
        match self {
            Self::Good(value) => Some(value),
            Self::Bad(_) => None,
        }
    }
}

/// Reads a list, dropping what makes no sense in it, so that one damaged entry does not cost the file.
pub(crate) fn forgiving<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Vec<T>, D::Error> {
    let list = Maybe::<Vec<Maybe<T>>>::deserialize(from)?.good().unwrap_or_default();
    Ok(list.into_iter().filter_map(Maybe::good).collect())
}

fn forgiving_one<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<Option<T>, D::Error> {
    Ok(Maybe::<T>::deserialize(from)?.good())
}

impl Workset {
    const MOST_TABS: usize = 500;

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tabs(&self) -> &[WorksetTab] {
        &self.tabs
    }

    /// Leaves only what can be opened, with groups and the split still meaning the same tabs.
    pub(crate) fn repaired(mut self) -> Option<Self> {
        self.name = clean_name(&self.name).unwrap_or_else(|| "Workset".to_owned());
        let mut now = Vec::with_capacity(self.tabs.len());
        let mut tabs: Vec<WorksetTab> = Vec::new();
        for mut tab in std::mem::take(&mut self.tabs) {
            let Some(Location::Web(url)) = Location::from_url(&tab.url) else {
                now.push(None);
                continue;
            };
            tab.url = nameless(&url);
            tab.title = tab.title.trim().chars().take(200).collect();
            tab.group = tab.group.filter(|&index| index < self.groups.len());
            let known = tabs.iter().position(|other| other.url == tab.url);
            now.push(known.or((tabs.len() < Self::MOST_TABS).then_some(tabs.len())));
            if known.is_none() && tabs.len() < Self::MOST_TABS {
                tabs.push(tab);
            }
        }
        self.tabs = tabs;
        let at = |index: usize| now.get(index).copied().flatten();
        self.split = self.split.and_then(|split| {
            let (left, right) = (at(split.left)?, at(split.right)?);
            let ratio = if split.ratio.is_finite() { split.ratio.clamp(Split::MIN, Split::MAX) } else { 0.5 };
            (left != right).then_some(WorksetSplit { left, right, ratio })
        });
        for group in &mut self.groups {
            group.name = clean_name(&group.name).unwrap_or_else(|| "Group".to_owned());
            group.accent %= Workspace::ACCENTS;
        }
        (!self.tabs.is_empty()).then_some(self)
    }
}

/// An address without a name and password in it.
fn nameless(url: &str) -> String {
    let Some(start) = url.find("://").map(|at| at + 3) else { return url.to_owned() };
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |at| start + at);
    match url[start..end].rfind('@') {
        Some(at) => format!("{}{}", &url[..start], &url[start + at + 1..]),
        None => url.to_owned(),
    }
}

/// What opening a workset did, so that it can be undone.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    /// The tabs that came, and the addresses they came with.
    pub added: Vec<(TabId, String)>,
    /// Tabs of the set that were open already.
    pub already: usize,
    /// The workspace that was made for it.
    made: Option<WorkspaceId>,
    before: (TabId, Option<Split>),
}

impl Library {
    pub const MAX_WORKSETS: usize = 200;

    pub fn worksets(&self) -> &[Workset] {
        &self.worksets
    }

    /// Keeps a page as a workset of its own.
    pub fn add_page_workset(&mut self, url: &str, title: &str) -> Option<usize> {
        let tab = WorksetTab { url: url.to_owned(), title: title.to_owned(), group: None };
        let set = Workset { name: title.to_owned(), tabs: vec![tab], ..Workset::default() };
        self.add_workset(set.repaired()?)
    }

    /// Keeps a workset, under a name no other has. Returns its place, or nothing if there is no room.
    pub fn add_workset(&mut self, mut set: Workset) -> Option<usize> {
        if self.worksets.len() >= Self::MAX_WORKSETS {
            return None;
        }
        let taken = |name: &str| self.worksets.iter().any(|other| other.name == name);
        if taken(&set.name) {
            let name = (2..).map(|n| format!("{} {n}", set.name)).find(|name| !taken(name));
            set.name = name.unwrap_or_default();
        }
        self.latest = Some(set.name.clone());
        self.worksets.push(set);
        Some(self.worksets.len() - 1)
    }

    pub fn rename_workset(&mut self, index: usize, name: &str) {
        if let (Some(set), Some(name)) = (self.worksets.get_mut(index), clean_name(name)) {
            if self.latest.as_ref() == Some(&set.name) {
                self.latest = Some(name.clone());
            }
            set.name = name;
        }
    }

    pub fn remove_workset(&mut self, index: usize) -> Option<Workset> {
        (index < self.worksets.len()).then(|| self.worksets.remove(index))
    }

    /// Puts back one that was removed.
    pub fn restore_workset(&mut self, index: usize, set: Workset) {
        self.worksets.insert(index.min(self.worksets.len()), set);
    }
}

/// Whether a tab can be part of a workset, or kept in another way.
pub(crate) fn fits(tab: &Tab) -> bool {
    !tab.private() && tab.location().is_web()
}

impl Browser {
    /// Tabs of the workspace on screen that a workset could hold.
    pub fn workset_tabs(&self) -> impl Iterator<Item = &Tab> {
        self.workspace().tabs.iter().filter(|tab| fits(tab))
    }

    /// Makes a workset of some of the workspace's tabs. Nothing if none of them can be in one.
    pub fn workset(&self, name: &str, chosen: impl Fn(TabId) -> bool) -> Option<Workset> {
        let workspace = self.workspace();
        let tabs: Vec<&Tab> = self.workset_tabs().filter(|tab| chosen(tab.id())).collect();
        let groups: Vec<&Group> =
            workspace.groups.iter().filter(|g| tabs.iter().any(|tab| tab.group == Some(g.id))).collect();
        let at = |id: TabId| tabs.iter().position(|tab| tab.id() == id);
        Workset {
            name: name.to_owned(),
            split: workspace
                .split
                .and_then(|s| Some(WorksetSplit { left: at(s.left)?, right: at(s.right)?, ratio: s.ratio })),
            tabs: tabs
                .iter()
                .map(|tab| WorksetTab {
                    url: tab.location().url().to_owned(),
                    title: tab.page_title().unwrap_or_default().to_owned(),
                    group: tab.group.and_then(|id| groups.iter().position(|g| g.id == id)),
                })
                .collect(),
            groups: groups.iter().map(|g| WorksetGroup { name: g.name.clone(), accent: g.accent }).collect(),
        }
        .repaired()
    }

    /// The workset to go on with, and how many of its pages are open here: the one saved or opened last, or
    /// else the newest, as long as it has a page that is not.
    pub fn resumable(&self) -> Option<(usize, usize)> {
        let sets = &self.library.worksets;
        let latest = sets.iter().position(|set| self.library.latest.as_ref() == Some(&set.name));
        latest.into_iter().chain((0..sets.len()).rev()).find_map(|index| {
            let here = |tab: &&WorksetTab| self.workset_tabs().any(|open| open.location().url() == tab.url);
            let open = sets[index].tabs.iter().filter(here).count();
            (open < sets[index].tabs.len()).then_some((index, open))
        })
    }

    /// Opens a workset here, or in a workspace of its own. Tabs already open there are used as they are,
    /// and the others load once they are looked at.
    pub fn open_workset(&mut self, index: usize, own: bool) -> Option<Opened> {
        let set = self.library.worksets.get(index)?.clone();
        self.library.latest = Some(set.name.clone());
        let before = (self.active(), self.workspace().split);
        let has = |w: &Workspace, url: &str| w.tabs.iter().find(|t| fits(t) && t.location().url() == url).map(Tab::id);
        // Opened on its own before, it is gone to, not opened again.
        let there = |w: &&Workspace| w.name == set.name && set.tabs.iter().all(|tab| has(w, &tab.url).is_some());
        let (home, made) = match self.workspaces.iter().find(there).filter(|_| own) {
            Some(workspace) => (workspace.id, None),
            None if own => {
                let id = self.add_workspace(&set.name);
                (id, Some(id))
            }
            None => (self.workspace().id, None),
        };
        self.current = home;
        let blank = made.map(|_| self.active());
        let mut groups: Vec<Option<GroupId>> = vec![None; set.groups.len()];
        let (mut ids, mut added) = (Vec::with_capacity(set.tabs.len()), Vec::new());
        for saved in &set.tabs {
            if let Some(id) = has(self.workspace(), &saved.url) {
                ids.push(id);
                continue;
            }
            let group = saved.group.map(|index| {
                *groups[index].get_or_insert_with(|| {
                    let WorksetGroup { name, accent } = &set.groups[index];
                    let same = self.workspace().groups.iter().find(|g| g.name == *name && g.accent == *accent);
                    same.map(|g| g.id).unwrap_or_else(|| {
                        let id = GroupId(self.issue_id());
                        let group = Group { id, name: name.clone(), accent: *accent, collapsed: false };
                        self.workspace_mut().groups.push(group);
                        id
                    })
                })
            });
            let id = self.push_tab(Location::Web(saved.url.clone()));
            if let Ok(tab) = self.tab_mut(id) {
                tab.group = group;
                tab.set_title(&saved.title);
            }
            ids.push(id);
            added.push((id, saved.url.clone()));
        }
        let workspace = self.workspace_mut();
        if let Some(blank) = blank {
            workspace.tabs.retain(|tab| tab.id() != blank);
        }
        workspace.active = ids[0];
        if let Some(split) = &set.split {
            let (left, right) = (ids[split.left], ids[split.right]);
            workspace.split = Some(Split { left, right, ratio: split.ratio });
            workspace.active = left;
        }
        workspace.settle();
        Some(Opened { already: ids.len() - added.len(), added, made, before })
    }

    /// Takes back the opening of a workset. A tab that has gone on to another page since can be reopened.
    pub fn undo_open(&mut self, opened: Opened) {
        for (id, url) in &opened.added {
            let Ok((w, index)) = self.locate(*id) else { continue };
            if self.workspaces[w].tabs[index].location().url() == url {
                self.take_tab(w, index);
            } else {
                self.close_at(w, index);
            }
        }
        let empty = |w: &Workspace| w.tabs.iter().all(|tab| tab.location().is_new_tab());
        if let Some(id) = opened.made.filter(|id| self.workspaces.iter().any(|w| w.id == *id && empty(w))) {
            self.delete_workspace(id).ok();
        }
        let (active, split) = opened.before;
        if self.select_tab(active).is_ok() {
            let workspace = self.workspace_mut();
            let open = |id| workspace.index_of(id).is_some();
            if let Some(split) = split.filter(|s| workspace.split.is_none() && open(s.left) && open(s.right)) {
                workspace.split = Some(split);
            }
        }
    }
}
