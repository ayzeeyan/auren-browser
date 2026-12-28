//! Tab groups: named, coloured runs of neighbouring tabs that can fold away.

use crate::browser::{Closed, clean_name};
use crate::{Browser, NotFound, Tab, TabId, Workspace, site};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GroupId(pub(crate) u64);

impl GroupId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub(crate) id: GroupId,
    pub(crate) name: String,
    /// Index into the same palette as workspaces.
    pub(crate) accent: u8,
    /// Folded away. The active tab stays in sight.
    pub(crate) collapsed: bool,
}

impl Group {
    pub fn id(&self) -> GroupId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn accent(&self) -> u8 {
        self.accent
    }

    pub fn collapsed(&self) -> bool {
        self.collapsed
    }
}

/// A line of the sidebar's list, below the pinned tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Row<'a> {
    Group(&'a Group),
    Tab(&'a Tab),
}

impl Workspace {
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn members(&self, id: GroupId) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().filter(move |tab| tab.group == Some(id))
    }

    /// What the list shows, top to bottom.
    pub fn rows(&self) -> Vec<Row<'_>> {
        self.rows_with(&[])
    }

    /// The same with these groups open, whether they are folded or not.
    pub fn rows_with(&self, open: &[GroupId]) -> Vec<Row<'_>> {
        let mut rows = Vec::with_capacity(self.tabs.len());
        let mut last = None;
        for tab in self.tabs.iter().filter(|tab| !tab.pinned) {
            let group = tab.group.and_then(|id| self.group(id));
            if let Some(group) = group.filter(|_| tab.group != last) {
                rows.push(Row::Group(group));
            }
            last = tab.group;
            let shows = |group: &Group| !group.collapsed || open.contains(&group.id);
            if group.is_none_or(shows) || tab.id() == self.active {
                rows.push(Row::Tab(tab));
            }
        }
        rows
    }

    /// What to remember of the tab at `index` once it is closed. Blank and private ones leave nothing.
    pub(crate) fn closing(&self, index: usize) -> Option<Closed> {
        let tab = &self.tabs[index];
        tab.leaves_a_trace().then(|| Closed {
            tab: tab.id(),
            workspace: self.id,
            index,
            location: tab.location().clone(),
            title: tab.page_title().map(str::to_owned),
            pinned: tab.pinned,
            group: tab.group.and_then(|id| self.group(id)).cloned(),
            active: tab.id() == self.active,
        })
    }

    /// Where a tab that comes back to `index` goes to be in its group, which starts again if it is gone.
    pub(crate) fn regroup(&mut self, index: usize, group: Group) -> (usize, Option<GroupId>) {
        let own = |tab: &Tab| tab.group == Some(group.id);
        let id = Some(group.id);
        if let Some(first) = self.tabs.iter().position(own) {
            let last = self.tabs.iter().rposition(own).unwrap_or(first);
            return (index.clamp(first, last + 1), id);
        }
        // Not inside another one.
        let inside = self.group_at(index, None);
        let end = self.tabs.iter().rposition(|tab| inside.is_some() && tab.group == inside);
        self.groups.push(group);
        (end.map_or(index, |last| last + 1), id)
    }

    /// Makes groups hold together again after tabs came, went or moved: pinned tabs are in none,
    /// a group's tabs are neighbours, and an empty group is gone.
    pub(crate) fn settle(&mut self) {
        for tab in &mut self.tabs {
            if tab.pinned || tab.group.is_some_and(|id| !self.groups.iter().any(|group| group.id == id)) {
                tab.group = None;
            }
        }
        let mut old = std::mem::take(&mut self.tabs);
        while !old.is_empty() {
            let tab = old.remove(0);
            let group = tab.group;
            self.tabs.push(tab);
            if group.is_some() {
                self.tabs.extend(old.extract_if(.., |other| other.group == group));
            }
        }
        let tabs = &self.tabs;
        self.groups.retain(|group| tabs.iter().any(|tab| tab.group == Some(group.id)));
    }

    /// The group a tab at `index` falls into: the one on both sides of it, or its own if that is
    /// next to it.
    pub(crate) fn group_at(&self, index: usize, own: Option<GroupId>) -> Option<GroupId> {
        let before = index.checked_sub(1).and_then(|i| self.tabs.get(i)).and_then(|tab| tab.group);
        let after = self.tabs.get(index).and_then(|tab| tab.group);
        if before == after { before } else { own.filter(|_| before == own || after == own) }
    }
}

/// How many tabs of one site are worth a group.
const RELATED: usize = 3;

impl Browser {
    /// Starts a group with one tab in it.
    pub fn new_group(&mut self, tab: TabId) -> Result<GroupId, NotFound> {
        let (w, index) = self.locate(tab)?;
        let id = GroupId(self.issue_id());
        let workspace = &mut self.workspaces[w];
        let uses = |accent: u8| workspace.groups.iter().filter(|g| g.accent == accent).count();
        // Not the workspace's own colour until the others are used.
        let accent = (0..Workspace::ACCENTS).min_by_key(|&a| uses(a) + usize::from(a == workspace.accent)).unwrap_or(0);
        workspace.groups.push(Group { id, name: "New group".to_owned(), accent, collapsed: false });
        let old = workspace.tabs[index].group;
        if workspace.tabs[index].pinned {
            let mut tab = workspace.tabs.remove(index);
            tab.pinned = false;
            workspace.tabs.insert(workspace.pinned_len(), tab);
        } else if let Some(old) = old {
            // It leaves its old group by the end.
            let tab = workspace.tabs.remove(index);
            let end = workspace.tabs.iter().rposition(|tab| tab.group == Some(old)).map_or(index, |last| last + 1);
            workspace.tabs.insert(end, tab);
        }
        self.tab_mut(tab)?.group = Some(id);
        self.workspaces[w].settle();
        Ok(id)
    }

    /// Moves a tab to the end of a group in its workspace, or with `None` out of its group.
    pub fn set_group(&mut self, tab: TabId, group: Option<GroupId>) -> Result<(), NotFound> {
        let (w, index) = self.locate(tab)?;
        let workspace = &mut self.workspaces[w];
        if group.is_some_and(|id| workspace.group(id).is_none()) {
            return Err(NotFound);
        }
        let old = workspace.tabs[index].group;
        if old == group {
            return Ok(());
        }
        let mut tab = workspace.tabs.remove(index);
        tab.group = group;
        tab.pinned = false;
        let beside = group.or(old);
        let end = workspace.tabs.iter().rposition(|tab| tab.group == beside && beside.is_some());
        let index = end.map_or(index, |last| last + 1).max(workspace.pinned_len());
        workspace.tabs.insert(index, tab);
        workspace.settle();
        Ok(())
    }

    /// Loose tabs of the active workspace that are of one site, by its name: `RELATED` or more, or any that belong
    /// in a group already named so. Tabs someone put somewhere are not among them, nor those open twice.
    pub fn related(&self) -> Vec<(String, Vec<TabId>)> {
        let workspace = self.workspace();
        let twice = self.duplicates();
        let mut sites: Vec<(String, Vec<TabId>)> = Vec::new();
        for tab in &workspace.tabs {
            let put = tab.pinned() || tab.private() || tab.group.is_some();
            let beside = workspace.split().is_some_and(|split| split.contains(tab.id()));
            let here = site(tab.location().url());
            let here = here.strip_prefix("www.").unwrap_or(here);
            if put || beside || here.is_empty() || !tab.location().is_web() || twice.contains(&tab.id()) {
                continue;
            }
            match sites.iter_mut().find(|(name, _)| name == here) {
                Some((_, tabs)) => tabs.push(tab.id()),
                None => sites.push((here.to_owned(), vec![tab.id()])),
            }
        }
        sites.retain(|(name, tabs)| tabs.len() >= RELATED || workspace.groups.iter().any(|group| group.name == *name));
        sites
    }

    /// Puts tabs of the active workspace into the group of that name, which is started if there is none.
    pub fn gather(&mut self, name: &str, tabs: &[TabId]) {
        let mut group = self.workspace().groups.iter().find(|group| group.name == name).map(|group| group.id);
        for &tab in tabs {
            match group {
                Some(id) => drop(self.set_group(tab, Some(id))),
                None => {
                    group = self.new_group(tab).ok();
                    group.map(|id| self.rename_group(id, name));
                }
            }
        }
    }

    /// Renames a group. A blank name is ignored.
    pub fn rename_group(&mut self, id: GroupId, name: &str) -> Result<(), NotFound> {
        let group = self.group_mut(id)?;
        if let Some(name) = clean_name(name) {
            group.name = name;
        }
        Ok(())
    }

    pub fn set_group_accent(&mut self, id: GroupId, accent: u8) -> Result<(), NotFound> {
        self.group_mut(id)?.accent = accent % Workspace::ACCENTS;
        Ok(())
    }

    pub fn set_collapsed(&mut self, id: GroupId, collapsed: bool) -> Result<(), NotFound> {
        self.group_mut(id)?.collapsed = collapsed;
        Ok(())
    }

    /// Dissolves a group. Its tabs stay.
    pub fn ungroup(&mut self, id: GroupId) -> Result<(), NotFound> {
        let w = self.group_workspace(id)?;
        self.workspaces[w].groups.retain(|group| group.id != id);
        self.workspaces[w].settle();
        Ok(())
    }

    /// Closes every tab in a group.
    pub fn close_group(&mut self, id: GroupId) -> Result<(), NotFound> {
        let w = self.group_workspace(id)?;
        self.close_where(w, |tab, _| tab.group == Some(id));
        Ok(())
    }

    fn group_workspace(&self, id: GroupId) -> Result<usize, NotFound> {
        self.workspaces.iter().position(|w| w.group(id).is_some()).ok_or(NotFound)
    }

    fn group_mut(&mut self, id: GroupId) -> Result<&mut Group, NotFound> {
        self.workspaces.iter_mut().flat_map(|w| &mut w.groups).find(|group| group.id == id).ok_or(NotFound)
    }
}
