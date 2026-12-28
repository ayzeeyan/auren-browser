//! Moving tabs and groups by hand: what is carried, where it is put down, and the one step that does it.
//!
//! Everything is named by ids. What is carried leaves gaps behind, and tabs come and go while it is on its
//! way, so a position would soon mean another place.

use crate::workset::fits;
use crate::{Bookmark, Browser, Group, GroupId, Location, NotFound, Row, Split, Tab, TabId, Workspace, WorkspaceId};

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

/// Which place every tab had, to go back to.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrangement(Vec<Kept>);

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    workspace: WorkspaceId,
    tabs: Vec<(TabId, bool, Option<GroupId>)>,
    groups: Vec<Group>,
    active: TabId,
    split: Option<Split>,
}

impl Workspace {
    /// Where something goes that is let go over one of these rows of the list, `part` of the way down it: 0 is its
    /// top and 1 its end. More than that is below it, and below the group if it is the last of one.
    pub fn landing(&self, rows: &[Row], cargo: &Cargo, row: usize, part: f32) -> Place {
        let place = |section, before| Place { workspace: self.id, section, before };
        let of = |row: &Row| match row {
            Row::Group(group) => Some(group.id),
            Row::Tab(tab) => tab.group,
        };
        // In front of a group is in front of its first tab.
        let above = |row: &Row| {
            let first = of(row).and_then(|id| self.members(id).next()).map(Tab::id);
            place(Section::Loose, first.or(if let Row::Tab(tab) = row { Some(tab.id()) } else { None }))
        };
        let Some(over) = rows.get(row) else { return place(Section::Loose, None) };
        let group = of(over);
        let own = |row: &&Row| group.is_some() && of(row) == group;
        let start = row - rows[..row].iter().rev().take_while(own).count();
        let end = row + 1 + rows[row + 1..].iter().take_while(own).count();
        let below = || rows.get(end).map_or(place(Section::Loose, None), above);

        if matches!(cargo, Cargo::Group(_)) {
            // It goes past another group as a whole.
            let share = (row - start) as f32 + part.min(1.0);
            return if share < (end - start) as f32 / 2.0 { above(over) } else { below() };
        }
        match (over, group) {
            (Row::Group(group), _) => {
                let alone = end == row + 1;
                let edge = if alone { 0.3 } else { 0.5 };
                // Folded it takes things in at its end.
                let whole = self.members(group.id).count() == end - row - 1;
                let first = self.members(group.id).next().filter(|_| whole);
                match part {
                    _ if part < edge => above(over),
                    _ if alone && part > 1.0 - edge => below(),
                    _ => place(Section::Group(group.id), first.map(Tab::id)),
                }
            }
            (Row::Tab(tab), None) if part < 0.5 => place(Section::Loose, Some(tab.id())),
            (Row::Tab(tab), Some(id)) if part <= 1.0 || end > row + 1 => {
                let from = self.members(id).skip_while(|other| other.id() != tab.id());
                place(Section::Group(id), from.map(Tab::id).nth(usize::from(part >= 0.5)))
            }
            (Row::Tab(_), _) => below(),
        }
    }
}

impl Workspace {
    /// One step up or down from where something is, for moving it without a pointer. In and out of a group is a
    /// step of its own.
    pub fn nudge(&self, cargo: &Cargo, down: bool) -> Option<Place> {
        let carried = |tab: &Tab| match cargo {
            Cargo::Tabs(ids) => ids.contains(&tab.id()),
            Cargo::Group(id) => tab.group == Some(*id),
        };
        let pinned = &self.tabs[..self.pinned_len()];
        if let Some(first) = pinned.iter().position(carried) {
            let last = pinned.iter().rposition(carried)?;
            let next = if down { last + 1 } else { first.checked_sub(1)? };
            let before = pinned.get(next + usize::from(down)).map(Tab::id);
            let place = Place { workspace: self.id, section: Section::Pinned, before };
            return pinned.get(next).map(|_| place);
        }
        let rows = self.rows();
        let of = |row: &Row| match row {
            Row::Group(group) => Some(group.id),
            Row::Tab(tab) => tab.group,
        };
        let moves = |row: &Row| match (row, cargo) {
            (Row::Group(group), Cargo::Group(id)) => group.id == *id,
            (Row::Group(_), _) => false,
            (Row::Tab(tab), _) => carried(tab),
        };
        let (first, last) = (rows.iter().position(moves)?, rows.iter().rposition(moves)?);
        let own = of(&rows[if down { last } else { first }]);
        if down && matches!(cargo, Cargo::Tabs(_)) && own.is_some() && rows.get(last + 1).and_then(of) != own {
            return Some(self.landing(&rows, cargo, last, 2.0));
        }
        let next = if down { last + 1 } else { first.checked_sub(1)? };
        let over = rows.get(next)?;
        let (row, part) = match (cargo, of(over)) {
            // Past all of another group.
            (Cargo::Group(_), Some(id)) => {
                let other = |row: &Row| of(row) == Some(id);
                (if down { rows.iter().rposition(other)? } else { rows.iter().position(other)? }, f32::from(down))
            }
            (Cargo::Tabs(_), Some(id)) if !down && matches!(over, Row::Tab(_)) => (next, f32::from(own != Some(id))),
            _ => (next, f32::from(down)),
        };
        Some(self.landing(&rows, cargo, row, part))
    }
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

    /// Opens a page at a place in a list, without leaving the tab in use.
    pub fn open_at(&mut self, location: Location, place: Place, private: bool) -> Result<TabId, NotFound> {
        self.workspace_index(place.workspace).ok_or(NotFound)?;
        let id = self.push_tab(location);
        self.tab_mut(id)?.private = private;
        if let Err(gone) = self.put(&Cargo::Tabs(vec![id]), place) {
            let (w, index) = self.locate(id)?;
            self.take_tab(w, index);
            return Err(gone);
        }
        Ok(id)
    }

    /// Its pages as bookmarks: neither private ones nor those kept already. A group becomes a folder.
    pub fn as_bookmarks(&self, cargo: &Cargo) -> Vec<Bookmark> {
        let folder = match cargo {
            Cargo::Group(id) => self.workspaces.iter().find_map(|w| w.group(*id)).map(|group| group.name.clone()),
            Cargo::Tabs(_) => None,
        };
        let tabs = self.carried(cargo).unwrap_or_default().into_iter().filter_map(|id| self.tab(id));
        tabs.filter(|tab| fits(tab) && !self.library.is_bookmarked(tab.location().url()))
            .map(|tab| Bookmark {
                url: tab.location().url().to_owned(),
                title: tab.title().to_owned(),
                folder: folder.clone().unwrap_or_default(),
            })
            .collect()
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

    pub fn arrangement(&self) -> Arrangement {
        let kept = self.workspaces.iter().map(|w| Kept {
            workspace: w.id,
            tabs: w.tabs.iter().map(|tab| (tab.id(), tab.pinned, tab.group)).collect(),
            groups: w.groups.clone(),
            active: w.active,
            split: w.split,
        });
        Arrangement(kept.collect())
    }

    /// Puts tabs back where they were, and nothing else: a tab closed since stays closed, one opened since stays
    /// after the others, and a group keeps the name and colour it has by now.
    pub fn rearrange(&mut self, was: Arrangement) {
        let had = |id| was.0.iter().any(|kept| kept.tabs.iter().any(|(tab, ..)| *tab == id));
        let mut tabs: Vec<Tab> = Vec::new();
        let mut groups: Vec<Group> = Vec::new();
        let mut emptied = Vec::new();
        let left = |kept: &&Kept| {
            let there = self.workspaces.iter().find(|w| w.id == kept.workspace);
            there.is_some_and(|w| w.index_of(kept.active).is_none())
        };
        let left: Vec<TabId> = was.0.iter().filter(left).map(|kept| kept.active).collect();
        for w in &mut self.workspaces {
            let before = tabs.len();
            tabs.extend(w.tabs.extract_if(.., |tab| had(tab.id())));
            groups.extend(
                w.groups.extract_if(.., |group| was.0.iter().any(|kept| kept.groups.iter().any(|g| g.id == group.id))),
            );
            if tabs.len() == before {
                emptied.push(w.id);
            }
        }
        for kept in was.0 {
            let Some(w) = self.workspaces.iter_mut().find(|w| w.id == kept.workspace) else { continue };
            let mut back = Vec::with_capacity(kept.tabs.len());
            for (id, pinned, group) in kept.tabs {
                if let Some(at) = tabs.iter().position(|tab| tab.id() == id) {
                    let mut tab = tabs.remove(at);
                    (tab.pinned, tab.group) = (pinned, group);
                    back.push(tab);
                }
            }
            // The blank tab that kept an emptied workspace open is not needed any more.
            if !back.is_empty() && emptied.contains(&w.id) {
                w.tabs.retain(|tab| !tab.location().is_new_tab());
            }
            let pinned = w.pinned_len();
            let since = w.tabs.split_off(pinned);
            let at = back.iter().take_while(|tab| tab.pinned).count();
            back.splice(at..at, w.tabs.drain(..));
            back.extend(since);
            w.tabs = back;
            w.groups.extend(
                kept.groups
                    .into_iter()
                    .map(|was| groups.iter().find(|group| group.id == was.id).cloned().unwrap_or(was)),
            );
            w.split = kept.split.filter(|split| w.index_of(split.left).is_some() && w.index_of(split.right).is_some());
            // It was in use here until it was carried off.
            if left.contains(&kept.active) && w.index_of(kept.active).is_some() {
                w.active = kept.active;
            }
        }
        self.house(tabs);
    }

    /// Takes in tabs whose workspace is gone, and leaves none without a tab, or with one in use that is not there.
    fn house(&mut self, mut homeless: Vec<Tab>) {
        let home = self.current_index();
        for tab in &mut homeless {
            (tab.pinned, tab.group) = (false, None);
        }
        self.workspaces[home].tabs.extend(homeless);
        for w in 0..self.workspaces.len() {
            if self.workspaces[w].tabs.is_empty() {
                let blank = Tab::new(self.issue_tab_id(), crate::Location::default());
                self.workspaces[w].tabs.push(blank);
            }
            let workspace = &mut self.workspaces[w];
            if workspace.index_of(workspace.active).is_none() {
                workspace.active = workspace.tabs[0].id();
            }
            workspace.settle();
        }
    }
}
