//! Tab groups: named, coloured runs of neighbouring tabs that can fold away.

use crate::browser::{Closed, clean_name};
use crate::{Browser, NotFound, Tab, TabId, Workspace, WorkspaceId};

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

/// The order and grouping of a workspace's tabs, to go back to if a drag is given up.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement {
    workspace: WorkspaceId,
    tabs: Vec<(TabId, Option<GroupId>)>,
    groups: Vec<Group>,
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
        let mut rows = Vec::with_capacity(self.tabs.len());
        let mut last = None;
        for tab in self.tabs.iter().filter(|tab| !tab.pinned) {
            let group = tab.group.and_then(|id| self.group(id));
            if let Some(group) = group.filter(|_| tab.group != last) {
                rows.push(Row::Group(group));
            }
            last = tab.group;
            if group.is_none_or(|group| !group.collapsed) || tab.id() == self.active {
                rows.push(Row::Tab(tab));
            }
        }
        rows
    }

    /// Where a dragged tab lands if it becomes line `row` of the list: its index among the other tabs,
    /// and its group. Past the last line it leaves its group.
    pub fn tab_place(&self, id: TabId, row: usize) -> (usize, Option<GroupId>) {
        let own = self.tabs.iter().find(|tab| tab.id() == id).and_then(|tab| tab.group);
        let rows: Vec<Row> =
            self.rows().into_iter().filter(|row| !matches!(row, Row::Tab(tab) if tab.id() == id)).collect();
        let others: Vec<&Tab> = self.tabs.iter().filter(|tab| tab.id() != id).collect();
        let past = row > rows.len();
        let row = row.min(rows.len());
        let Some(above) = row.checked_sub(1).map(|i| rows[i]) else { return (self.pinned_len(), None) };
        let first = |g| others.iter().position(|tab| tab.group == Some(g));
        let end = |g| others.iter().rposition(|tab| tab.group == Some(g)).map(|i| i + 1);
        match above {
            // A group of its own has no other tabs, and stays where it is.
            Row::Group(group) if !group.collapsed || own == Some(group.id) => {
                let here = self.tabs.iter().position(|tab| tab.id() == id).unwrap_or(0);
                (first(group.id).unwrap_or(here), Some(group.id))
            }
            Row::Group(group) => (end(group.id).unwrap_or(0), None),
            Row::Tab(tab) => {
                let index = others.iter().position(|other| other.id() == tab.id()).map_or(0, |i| i + 1);
                let Some(group) = tab.group else { return (index, None) };
                let inside = matches!(rows.get(row), Some(Row::Tab(next)) if next.group == Some(group));
                if inside || (own == Some(group) && !past) {
                    (index, Some(group))
                } else {
                    (end(group).unwrap_or(index), None)
                }
            }
        }
    }

    /// Where a dragged group starts if its header becomes line `row`, among the tabs not in it.
    pub fn group_place(&self, id: GroupId, row: usize) -> usize {
        let own = |row: &Row| match row {
            Row::Group(group) => group.id == id,
            Row::Tab(tab) => tab.group == Some(id),
        };
        let rows: Vec<Row> = self.rows().into_iter().filter(|row| !own(row)).collect();
        let others: Vec<&Tab> = self.tabs.iter().filter(|tab| tab.group != Some(id)).collect();
        let Some(above) = row.min(rows.len()).checked_sub(1).map(|i| rows[i]) else { return self.pinned_len() };
        let end = |g| others.iter().rposition(|tab| tab.group == Some(g)).map_or(0, |i| i + 1);
        match above {
            Row::Group(group) => end(group.id),
            Row::Tab(tab) => match tab.group {
                Some(group) => end(group),
                None => others.iter().position(|other| other.id() == tab.id()).map_or(0, |i| i + 1),
            },
        }
    }

    /// What to remember of the tab at `index` once it is closed. Blank and private ones leave nothing.
    pub(crate) fn closing(&self, index: usize) -> Option<Closed> {
        let tab = &self.tabs[index];
        tab.leaves_a_trace().then(|| Closed {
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

    /// Moves a tab to `index` among the others of its workspace and into `group`, which has to have
    /// a tab beside that place.
    pub fn place_tab(&mut self, id: TabId, index: usize, group: Option<GroupId>) -> Result<(), NotFound> {
        let (w, from) = self.locate(id)?;
        let workspace = &mut self.workspaces[w];
        let mut tab = workspace.tabs.remove(from);
        tab.group = group;
        let index = index.clamp(workspace.pinned_len(), workspace.tabs.len());
        workspace.tabs.insert(index, tab);
        workspace.settle();
        Ok(())
    }

    /// Moves a whole group so that it starts at `index` among the tabs that are not in it. A place
    /// inside another group becomes the one after it.
    pub fn move_group(&mut self, id: GroupId, index: usize) -> Result<(), NotFound> {
        let w = self.group_workspace(id)?;
        let workspace = &mut self.workspaces[w];
        let block: Vec<Tab> = workspace.tabs.extract_if(.., |tab| tab.group == Some(id)).collect();
        let mut index = index.clamp(workspace.pinned_len(), workspace.tabs.len());
        while index > 0
            && let (Some(before), Some(after)) = (&workspace.tabs[index - 1].group, workspace.tabs.get(index))
            && after.group == Some(*before)
        {
            index += 1;
        }
        workspace.tabs.splice(index..index, block);
        Ok(())
    }

    pub fn arrangement(&self) -> Arrangement {
        let workspace = self.workspace();
        Arrangement {
            workspace: workspace.id,
            tabs: workspace.tabs.iter().map(|tab| (tab.id(), tab.group)).collect(),
            groups: workspace.groups.clone(),
        }
    }

    /// Puts tabs back as they were. Does nothing if any has come or gone since.
    pub fn rearrange(&mut self, was: Arrangement) {
        let Some(workspace) = self.workspaces.iter_mut().find(|w| w.id == was.workspace) else { return };
        let place = |tab: &Tab| was.tabs.iter().position(|(id, _)| *id == tab.id());
        if was.tabs.len() != workspace.tabs.len() || workspace.tabs.iter().any(|tab| place(tab).is_none()) {
            return;
        }
        workspace.tabs.sort_by_key(place);
        for (tab, (_, group)) in workspace.tabs.iter_mut().zip(&was.tabs) {
            tab.group = *group;
        }
        workspace.groups = was.groups;
        workspace.settle();
    }

    fn group_workspace(&self, id: GroupId) -> Result<usize, NotFound> {
        self.workspaces.iter().position(|w| w.group(id).is_some()).ok_or(NotFound)
    }

    fn group_mut(&mut self, id: GroupId) -> Result<&mut Group, NotFound> {
        self.workspaces.iter_mut().flat_map(|w| &mut w.groups).find(|group| group.id == id).ok_or(NotFound)
    }
}
