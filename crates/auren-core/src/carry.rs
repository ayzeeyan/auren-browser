//! Moving tabs and groups by hand: what is carried, where it is put down, and the one step that does it.
//!
//! Everything is named by ids. What is carried leaves gaps behind, and tabs come and go while it is on its
//! way, so a position would soon mean another place.

use crate::{Browser, Group, GroupId, NotFound, Tab, TabId, WorkspaceId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cargo {
    Tabs(Vec<TabId>),
    /// A group with all its tabs, which stay in it.
    Group(GroupId),
}

/// The part of a workspace's tabs something is put into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Pinned,
    /// Below the pinned tabs, in no group.
    Loose,
    Group(GroupId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub workspace: WorkspaceId,
    pub section: Section,
    /// The tab it goes in front of. Without one it goes to the end of the section.
    pub before: Option<TabId>,
}

impl Browser {
    /// Puts tabs or a group down in one step, in the order they were in. Nothing changes if any of them, or
    /// the place, is gone. A group is not put into another one or among the pinned tabs.
    pub fn put(&mut self, cargo: &Cargo, place: Place) -> Result<(), NotFound> {
        let to = self.workspace_index(place.workspace).ok_or(NotFound)?;
        let carried = self.carried(cargo)?;
        if let Section::Group(id) = place.section
            && self.workspaces[to].group(id).is_none()
        {
            return Err(NotFound);
        }
        if matches!(cargo, Cargo::Group(_)) && place.section != Section::Loose {
            return Err(NotFound);
        }
        if place.before.is_some_and(|id| self.workspaces[to].index_of(id).is_none()) {
            return Err(NotFound);
        }
        let before = self.first_left(to, &carried, place);

        let own = if let Cargo::Group(id) = cargo { Some(*id) } else { None };
        if let Some(id) = own {
            self.take_group(id, to);
        }
        let mut tabs = Vec::with_capacity(carried.len());
        for id in &carried {
            let (w, index) = self.locate(*id)?;
            // Only a tab that leaves its workspace leaves a gap there: elsewhere it stays in use, and beside another.
            tabs.push(if w == to { self.workspaces[w].tabs.remove(index) } else { self.take_tab(w, index) });
        }
        for tab in &mut tabs {
            tab.pinned = place.section == Section::Pinned;
            tab.group = if let Section::Group(id) = place.section { Some(id) } else { own };
        }
        let workspace = &mut self.workspaces[to];
        let pinned = workspace.pinned_len();
        let index = before.and_then(|id| workspace.index_of(id)).unwrap_or_else(|| match place.section {
            Section::Pinned => pinned,
            Section::Loose => workspace.tabs.len(),
            Section::Group(id) => {
                workspace.tabs.iter().rposition(|tab| tab.group == Some(id)).map_or(workspace.tabs.len(), |i| i + 1)
            }
        });
        let index = if place.section == Section::Pinned { index.min(pinned) } else { index.max(pinned) };
        workspace.tabs.splice(index..index, tabs);
        workspace.settle();
        Ok(())
    }

    /// The tabs meant, in the order they are listed.
    fn carried(&self, cargo: &Cargo) -> Result<Vec<TabId>, NotFound> {
        let ids = match cargo {
            Cargo::Tabs(ids) => ids.clone(),
            Cargo::Group(id) => self.workspaces.iter().flat_map(|w| w.members(*id)).map(Tab::id).collect(),
        };
        let mut placed = ids.iter().map(|id| Ok((self.locate(*id)?, *id))).collect::<Result<Vec<_>, NotFound>>()?;
        placed.sort_unstable_by_key(|(at, _)| *at);
        placed.dedup();
        if placed.is_empty() { Err(NotFound) } else { Ok(placed.into_iter().map(|(_, id)| id).collect()) }
    }

    /// The first tab from `place.before` on that is not carried itself, within the same section.
    fn first_left(&self, w: usize, carried: &[TabId], place: Place) -> Option<TabId> {
        let workspace = &self.workspaces[w];
        let within = |tab: &Tab| match place.section {
            Section::Pinned => tab.pinned,
            Section::Loose => !tab.pinned,
            Section::Group(id) => tab.group == Some(id),
        };
        let left = |tab: &&Tab| !carried.contains(&tab.id());
        let from = place.before.and_then(|id| workspace.index_of(id));
        let next = from.and_then(|from| workspace.tabs[from..].iter().take_while(|tab| within(tab)).find(left));
        // A group carried into itself has no tab left to go by, but one that follows it.
        let last = workspace.tabs.iter().rposition(within).filter(|_| matches!(place.section, Section::Group(_)));
        let alone = !workspace.tabs.iter().any(|tab| within(tab) && left(&tab));
        let after = || last.filter(|_| alone).and_then(|last| workspace.tabs[last..].iter().find(left));
        next.or_else(after).map(Tab::id)
    }

    /// Has a group follow its tabs to another workspace.
    fn take_group(&mut self, id: GroupId, to: usize) {
        let group: Vec<Group> =
            self.workspaces.iter_mut().flat_map(|w| w.groups.extract_if(.., |g| g.id == id)).collect();
        self.workspaces[to].groups.extend(group);
    }
}
