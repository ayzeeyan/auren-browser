use std::fmt;

use crate::{
    Group, Library, Load, Location, Material, PageView, Preferences, Split, Step, Tab, TabId, WindowFrame, Workspace,
    WorkspaceId,
};

/// The id was never issued, or what it named has closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFound;

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no such tab or workspace")
    }
}

impl std::error::Error for NotFound {}

/// A closed tab, kept so it can come back.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Closed {
    /// The id it had. It comes back under another.
    pub tab: TabId,
    pub workspace: WorkspaceId,
    pub index: usize,
    pub location: Location,
    pub title: Option<String>,
    pub pinned: bool,
    /// As it was, since it may be gone by the time the tab comes back.
    pub group: Option<Group>,
    /// It was the one in use.
    pub active: bool,
}

/// Everything one Auren window knows.
///
/// Invariants, upheld by every method and checked by [`Browser::check`]:
/// - there is at least one workspace, and the active one exists;
/// - every workspace has at least one tab, and its active tab is one of them;
/// - pinned tabs come before the rest;
/// - a split names two different open tabs;
/// - a group's tabs are unpinned neighbours, and it has at least one;
/// - a peek was opened from a tab that is open;
/// - ids are unique and never reused.
#[derive(Clone, Debug, PartialEq)]
pub struct Browser {
    pub(crate) workspaces: Vec<Workspace>,
    pub(crate) current: WorkspaceId,
    pub(crate) closed: Vec<Closed>,
    pub(crate) next_id: u64,
    /// A page looked at for a moment, and the tab it was opened from. It is in no workspace, so it is
    /// neither listed nor saved.
    pub(crate) peek: Option<(TabId, Tab)>,
    pub prefs: Preferences,
    pub library: Library,
    /// `None` until the window has been placed once.
    pub window: Option<WindowFrame>,
}

impl Default for Browser {
    fn default() -> Self {
        let mut browser = Self {
            workspaces: Vec::new(),
            current: WorkspaceId(0),
            closed: Vec::new(),
            next_id: 1,
            peek: None,
            prefs: Preferences::default(),
            library: Library::default(),
            window: None,
        };
        browser.current = browser.add_workspace("Personal");
        browser
    }
}

impl Browser {
    /// How many closed tabs can be reopened.
    pub const MAX_CLOSED: usize = 200;

    // Reading.

    /// Never empty.
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspaces[self.current_index()]
    }

    /// The active tab of the active workspace.
    pub fn active(&self) -> TabId {
        self.workspace().active
    }

    pub fn active_tab(&self) -> &Tab {
        let workspace = self.workspace();
        &workspace.tabs[workspace.index_of(workspace.active).unwrap_or(0)]
    }

    /// An open tab, or the page being peeked at.
    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.all_tabs().chain(self.peeked()).find(|tab| tab.id() == id)
    }

    /// Every tab in every workspace.
    pub fn all_tabs(&self) -> impl Iterator<Item = &Tab> {
        self.workspaces.iter().flat_map(|w| &w.tabs)
    }

    /// Closed tabs, the latest first, with the number [`Browser::reopen`] knows them by.
    pub fn closed_tabs(&self) -> impl Iterator<Item = (usize, &str, &Location)> {
        self.closed.iter().enumerate().rev().map(|(i, c)| (i, c.title.as_deref().unwrap_or_default(), &c.location))
    }

    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    // Peeking.

    /// Looks at a page without opening a tab for it. It is private if `from` is.
    pub fn peek(&mut self, from: TabId, location: Location) -> Result<TabId, NotFound> {
        let (w, index) = self.locate(from)?;
        let private = self.workspaces[w].tabs[index].private;
        let id = self.issue_tab_id();
        let mut tab = Tab::new(id, location);
        tab.private = private;
        self.peek = Some((from, tab));
        Ok(id)
    }

    pub fn peeked(&self) -> Option<&Tab> {
        self.peek.as_ref().map(|(_, tab)| tab)
    }

    /// The tab that the page being peeked at was opened from.
    pub fn peeked_from(&self) -> Option<TabId> {
        self.peek.as_ref().map(|(from, _)| *from)
    }

    pub fn end_peek(&mut self) {
        self.peek = None;
    }

    /// Makes the page being peeked at a tab, next to the one it came from, and activates it. It keeps its
    /// id, and with that its page.
    pub fn keep_peek(&mut self) -> Option<TabId> {
        let (from, mut tab) = self.peek.take()?;
        let (w, index) = self.locate(from).ok()?;
        let id = tab.id();
        let workspace = &mut self.workspaces[w];
        tab.group = workspace.tabs[index].group;
        let index = (index + 1).max(workspace.pinned_len());
        workspace.tabs.insert(index, tab);
        self.select_tab(id).ok()?;
        Some(id)
    }

    // Tabs.

    /// Opens a tab at the end of the active workspace and activates it.
    pub fn open_tab(&mut self, location: Location) -> TabId {
        let id = self.push_tab(location);
        self.workspace_mut().active = id;
        id
    }

    /// Opens a new tab whose visits are not recorded and which is not saved.
    pub fn open_private_tab(&mut self) -> TabId {
        let id = self.open_tab(Location::default());
        if let Ok(tab) = self.tab_mut(id) {
            tab.private = true;
        }
        id
    }

    /// Opens a tab next to `opener`, in the opener's workspace, without leaving the current tab. A private
    /// tab opens private ones.
    pub fn open_behind(&mut self, opener: TabId, location: Location) -> Result<TabId, NotFound> {
        let (w, index_of_opener) = self.locate(opener)?;
        let id = self.issue_tab_id();
        let workspace = &mut self.workspaces[w];
        let group = workspace.tabs[index_of_opener].group;
        let index = (index_of_opener + 1).max(workspace.pinned_len());
        let mut tab = Tab::new(id, location);
        tab.group = group;
        tab.private = workspace.tabs[index_of_opener].private;
        workspace.tabs.insert(index, tab);
        Ok(id)
    }

    /// Activates a tab, and the workspace it lives in.
    pub fn select_tab(&mut self, id: TabId) -> Result<(), NotFound> {
        let (w, _) = self.locate(id)?;
        self.workspaces[w].active = id;
        self.current = self.workspaces[w].id;
        Ok(())
    }

    /// Selects the tab `offset` places away, wrapping at both ends.
    pub fn select_relative(&mut self, offset: isize) {
        let workspace = self.workspace_mut();
        let len = workspace.tabs.len() as isize;
        let index = workspace.index_of(workspace.active).unwrap_or(0) as isize;
        workspace.active = workspace.tabs[((index + offset.rem_euclid(len)) % len) as usize].id();
    }

    /// Selects a tab by position, as Ctrl+1 to Ctrl+8 do. Past the end does nothing.
    pub fn select_index(&mut self, index: usize) {
        let workspace = self.workspace_mut();
        if let Some(tab) = workspace.tabs.get(index) {
            workspace.active = tab.id();
        }
    }

    pub fn select_last(&mut self) {
        self.select_index(self.workspace().tabs.len() - 1);
    }

    /// Closes a tab. Closing the active one activates its right neighbour, or the left one at the
    /// end of the list; closing one side of a split leaves the other. Closing a workspace's last
    /// tab leaves a new one in its place.
    pub fn close_tab(&mut self, id: TabId) -> Result<(), NotFound> {
        let (w, index) = self.locate(id)?;
        self.close_at(w, index);
        Ok(())
    }

    /// Closes every unpinned tab in `keep`'s workspace except `keep`.
    pub fn close_others(&mut self, keep: TabId) -> Result<(), NotFound> {
        let (w, _) = self.locate(keep)?;
        self.close_where(w, |tab, _| tab.id() != keep);
        self.workspaces[w].active = keep;
        Ok(())
    }

    /// Tabs of the active workspace that show what an earlier one does, or what the active one
    /// does. Pinned, grouped and private tabs are where someone put them, so they are not counted.
    pub fn duplicates(&self) -> Vec<TabId> {
        let workspace = self.workspace();
        let active = self.active_tab();
        // Beside a private tab the ordinary one is no copy: it is the one that is kept.
        let mut seen: Vec<&str> = if active.private() { Vec::new() } else { vec![active.location().url()] };
        let mut out = Vec::new();
        for tab in workspace.tabs.iter().filter(|tab| tab.location().is_web() && tab.id() != active.id()) {
            let url = tab.location().url();
            let put = tab.pinned() || tab.private() || tab.group.is_some() || tab.keep;
            if seen.contains(&url) && !put && !workspace.split().is_some_and(|split| split.contains(tab.id())) {
                out.push(tab.id());
            } else if !tab.private() {
                seen.push(url);
            }
        }
        out
    }

    /// Closes every unpinned tab after `id`.
    pub fn close_after(&mut self, id: TabId) -> Result<(), NotFound> {
        let (w, index) = self.locate(id)?;
        self.close_where(w, |_, i| i > index);
        Ok(())
    }

    /// Opens a copy of a tab beside it and activates the copy.
    pub fn duplicate_tab(&mut self, id: TabId) -> Result<TabId, NotFound> {
        let location = self.tab(id).ok_or(NotFound)?.location().clone();
        let copy = self.open_behind(id, location)?;
        self.select_tab(copy)?;
        Ok(copy)
    }

    /// Brings back the most recently closed tab, where it was if its workspace still exists.
    pub fn reopen_tab(&mut self) -> Option<TabId> {
        self.reopen(self.closed.len().checked_sub(1)?)
    }

    /// Brings back one of [`Browser::closed_tabs`].
    pub fn reopen(&mut self, index: usize) -> Option<TabId> {
        if index >= self.closed.len() {
            return None;
        }
        let closed = self.closed.remove(index);
        // Its group may have been carried to another workspace meanwhile.
        let with = |group: &Group| self.workspaces.iter().position(|w| w.group(group.id).is_some());
        let home = closed.group.as_ref().and_then(with).or_else(|| self.workspace_index(closed.workspace));
        let w = home.unwrap_or(self.current_index());
        let id = self.issue_tab_id();
        let mut tab = Tab::new(id, closed.location);
        tab.pinned = closed.pinned;
        tab.set_title(closed.title.as_deref().unwrap_or_default());
        let workspace = &mut self.workspaces[w];
        let pinned = workspace.pinned_len();
        let index =
            if closed.pinned { closed.index.min(pinned) } else { closed.index.clamp(pinned, workspace.tabs.len()) };
        let group = closed.group.filter(|_| !closed.pinned);
        let (index, group) = match group {
            Some(group) => workspace.regroup(index, group),
            None if closed.pinned => (index, None),
            None => (index, workspace.group_at(index, None)),
        };
        tab.group = group;
        workspace.tabs.insert(index, tab);
        workspace.active = id;
        self.current = workspace.id;
        Some(id)
    }

    /// The ids that the tabs in [`Browser::closed_tabs`] had, in the order they were closed.
    pub fn closed_ids(&self) -> Vec<TabId> {
        self.closed.iter().map(|closed| closed.tab).collect()
    }

    /// Takes back the closing of these tabs: they return to their places and groups, and the one that was in use is
    /// again. Otherwise the tab in use now stays. Those that came back already are left as they are.
    pub fn undo_close(&mut self, tabs: &[TabId]) {
        let mut chosen = self.active();
        while let Some(index) = self.closed.iter().rposition(|closed| tabs.contains(&closed.tab)) {
            let was_active = self.closed[index].active;
            let Some(id) = self.reopen(index) else { break };
            // The first to be closed comes back last. Only it was chosen by someone.
            if was_active {
                chosen = id;
            }
        }
        self.select_tab(chosen).ok();
    }

    /// Pinning moves a tab to the end of the pinned section; unpinning, to the start of the rest.
    pub fn set_pinned(&mut self, id: TabId, pinned: bool) -> Result<(), NotFound> {
        let (w, index) = self.locate(id)?;
        let workspace = &mut self.workspaces[w];
        if workspace.tabs[index].pinned != pinned {
            let mut tab = workspace.tabs.remove(index);
            tab.pinned = pinned;
            tab.group = None;
            workspace.tabs.insert(workspace.pinned_len(), tab);
            workspace.settle();
        }
        Ok(())
    }

    // Navigation. The content engine does the loading; this records where each tab is.

    pub fn navigate(&mut self, id: TabId, location: Location) -> Result<(), NotFound> {
        self.tab_mut(id)?.navigate(location);
        Ok(())
    }

    pub fn go_back(&mut self, id: TabId) -> Option<Step> {
        self.tab_mut(id).ok()?.go_back()
    }

    pub fn go_forward(&mut self, id: TabId) -> Option<Step> {
        self.tab_mut(id).ok()?.go_forward()
    }

    pub fn set_title(&mut self, id: TabId, title: &str) -> Result<(), NotFound> {
        self.tab_mut(id)?.set_title(title);
        Ok(())
    }

    pub fn set_load(&mut self, id: TabId, load: Load) -> Result<(), NotFound> {
        self.tab_mut(id)?.set_load(load);
        Ok(())
    }

    /// The engine began to show the page at this address in the tab.
    pub fn commit(&mut self, id: TabId, url: &str) -> Result<(), NotFound> {
        self.tab_mut(id)?.commit(url);
        Ok(())
    }

    /// Follows the engine to `url`. Ignored while the tab shows an internal page.
    pub fn set_web_url(&mut self, id: TabId, url: &str) -> Result<(), NotFound> {
        self.tab_mut(id)?.set_web_url(url);
        Ok(())
    }

    pub fn set_engine_history(&mut self, id: TabId, back: bool, forward: bool) -> Result<(), NotFound> {
        self.tab_mut(id)?.set_engine_history(back, forward);
        Ok(())
    }

    pub fn set_engine_trail(&mut self, id: TabId, before: Vec<String>, after: Vec<String>) -> Result<(), NotFound> {
        self.tab_mut(id)?.set_engine_trail(before, after);
        Ok(())
    }

    /// The tab's page is gone. It keeps its history and how it was being looked at.
    pub fn rest_tab(&mut self, id: TabId) -> Result<(), NotFound> {
        self.tab_mut(id)?.rest();
        Ok(())
    }

    /// Forgets where every tab has been, and which tabs were closed.
    pub fn forget_trails(&mut self) {
        self.closed.clear();
        self.workspaces.iter_mut().flat_map(|w| &mut w.tabs).for_each(Tab::forget_trail);
        self.peek.iter_mut().for_each(|(_, tab)| tab.forget_trail());
    }

    /// Whether a tab's page may be paused and unloaded.
    pub fn set_keep(&mut self, id: TabId, keep: bool) -> Result<(), NotFound> {
        self.tab_mut(id)?.keep = keep;
        Ok(())
    }

    pub fn set_view(&mut self, id: TabId, view: PageView) -> Result<(), NotFound> {
        self.tab_mut(id)?.view = view;
        Ok(())
    }

    // Workspaces.

    /// Adds a workspace holding one new tab. Does not switch to it.
    pub fn add_workspace(&mut self, name: &str) -> WorkspaceId {
        let id = WorkspaceId(self.issue_id());
        let tab = self.issue_tab_id();
        // The least used accent, so neighbours differ until the palette runs out.
        let uses = |accent: u8| self.workspaces.iter().filter(|w| w.accent == accent).count();
        let accent = (0..Workspace::ACCENTS).min_by_key(|&a| uses(a)).unwrap_or(0);
        self.workspaces.push(Workspace {
            id,
            name: clean_name(name).unwrap_or_else(|| "Workspace".to_owned()),
            accent,
            material: None,
            tabs: vec![Tab::new(tab, Location::default())],
            active: tab,
            split: None,
            groups: Vec::new(),
        });
        id
    }

    pub fn select_workspace(&mut self, id: WorkspaceId) -> Result<(), NotFound> {
        self.workspace_index(id).ok_or(NotFound)?;
        self.current = id;
        Ok(())
    }

    pub fn select_workspace_relative(&mut self, offset: isize) {
        let len = self.workspaces.len() as isize;
        let index = (self.current_index() as isize + offset.rem_euclid(len)) % len;
        self.current = self.workspaces[index as usize].id;
    }

    /// Renames a workspace. A blank name is ignored.
    pub fn rename_workspace(&mut self, id: WorkspaceId, name: &str) -> Result<(), NotFound> {
        let index = self.workspace_index(id).ok_or(NotFound)?;
        if let Some(name) = clean_name(name) {
            self.workspaces[index].name = name;
        }
        Ok(())
    }

    pub fn set_workspace_accent(&mut self, id: WorkspaceId, accent: u8) -> Result<(), NotFound> {
        let index = self.workspace_index(id).ok_or(NotFound)?;
        self.workspaces[index].accent = accent % Workspace::ACCENTS;
        Ok(())
    }

    pub fn set_workspace_material(&mut self, id: WorkspaceId, material: Option<Material>) -> Result<(), NotFound> {
        let index = self.workspace_index(id).ok_or(NotFound)?;
        self.workspaces[index].material = material;
        Ok(())
    }

    pub fn move_workspace(&mut self, id: WorkspaceId, index: usize) -> Result<(), NotFound> {
        let from = self.workspace_index(id).ok_or(NotFound)?;
        let workspace = self.workspaces.remove(from);
        self.workspaces.insert(index.min(self.workspaces.len()), workspace);
        Ok(())
    }

    /// Deletes a workspace; its tabs can be reopened. The last workspace cannot be deleted, and
    /// asking returns `false`.
    pub fn delete_workspace(&mut self, id: WorkspaceId) -> Result<bool, NotFound> {
        let index = self.workspace_index(id).ok_or(NotFound)?;
        if self.workspaces.len() == 1 {
            return Ok(false);
        }
        let workspace = self.workspaces.remove(index);
        for (i, tab) in workspace.tabs.iter().enumerate() {
            self.peek.take_if(|(from, _)| *from == tab.id());
            self.remember(workspace.closing(i));
        }
        if self.current == id {
            self.current = self.workspaces[index.min(self.workspaces.len() - 1)].id;
        }
        Ok(true)
    }

    // Split view.

    /// Shows `other` beside the active tab, on its right. Both must be in the active workspace.
    pub fn split_with(&mut self, other: TabId) -> Result<(), NotFound> {
        let workspace = self.workspace_mut();
        let left = workspace.active;
        if other == left || workspace.index_of(other).is_none() {
            return Err(NotFound);
        }
        workspace.split = Some(Split { left, right: other, ratio: 0.5 });
        Ok(())
    }

    /// Shows a tab on one side of what is in view and focuses it. The one that was there stays in the list, unless both
    /// are in view already: then they change sides.
    pub fn split_at(&mut self, id: TabId, left: bool) -> Result<(), NotFound> {
        let workspace = self.workspace_mut();
        let alone = Split { left: workspace.active, right: workspace.active, ratio: 0.5 };
        let Split { left: l, right: r, mut ratio } = workspace.split().unwrap_or(alone);
        let (here, mut there) = if left { (l, r) } else { (r, l) };
        if there == id {
            (there, ratio) = (here, 1.0 - ratio);
        }
        if there == id || workspace.index_of(id).is_none() {
            return Err(NotFound);
        }
        let (left, right) = if left { (id, there) } else { (there, id) };
        workspace.split = Some(Split { left, right, ratio });
        workspace.active = id;
        Ok(())
    }

    /// Splits the active tab with a new one and focuses it.
    pub fn split_new(&mut self) -> TabId {
        let left = self.active();
        let right = self.push_tab(Location::default());
        let workspace = self.workspace_mut();
        workspace.split = Some(Split { left, right, ratio: 0.5 });
        workspace.active = right;
        right
    }

    /// Leaves split view. Both tabs stay open and the focused one stays active.
    pub fn exit_split(&mut self) {
        self.workspace_mut().split = None;
    }

    /// Gives the other pane of the split on screen the focus.
    pub fn other_pane(&mut self) {
        if let Some(split) = self.workspace().split() {
            let workspace = self.workspace_mut();
            workspace.active = if workspace.active == split.left { split.right } else { split.left };
        }
    }

    pub fn swap_panes(&mut self) {
        if let Some(split) = &mut self.workspace_mut().split {
            std::mem::swap(&mut split.left, &mut split.right);
            split.ratio = 1.0 - split.ratio;
        }
    }

    pub fn set_split_ratio(&mut self, ratio: f32) {
        if let Some(split) = &mut self.workspace_mut().split
            && ratio.is_finite()
        {
            split.ratio = ratio.clamp(Split::MIN, Split::MAX);
        }
    }

    // Internals.

    /// Says which invariant is broken, if any. For tests and for restored sessions.
    pub fn check(&self) -> Result<(), &'static str> {
        let mut ids = std::collections::HashSet::new();
        if self.workspace_index(self.current).is_none() {
            return Err("the active workspace exists");
        }
        for workspace in &self.workspaces {
            if !ids.insert(workspace.id.0) {
                return Err("ids are unique");
            }
            if workspace.index_of(workspace.active).is_none() {
                return Err("the active tab is open");
            }
            if workspace.tabs[workspace.pinned_len()..].iter().any(|tab| tab.pinned) {
                return Err("pinned tabs come first");
            }
            if let Some(split) = workspace.split
                && (split.left == split.right
                    || workspace.index_of(split.left).is_none()
                    || workspace.index_of(split.right).is_none())
            {
                return Err("a split names two open tabs");
            }
            let mut settled = workspace.clone();
            settled.settle();
            if settled != *workspace {
                return Err("groups are neighbours, unpinned and not empty");
            }
            if workspace.groups.iter().any(|group| !ids.insert(group.id.0)) {
                return Err("ids are unique");
            }
            for tab in &workspace.tabs {
                if !ids.insert(tab.id().0) {
                    return Err("ids are unique");
                }
            }
        }
        if let Some((from, tab)) = &self.peek {
            if self.locate(*from).is_err() {
                return Err("a peek comes from an open tab");
            }
            if !ids.insert(tab.id().0) {
                return Err("ids are unique");
            }
        }
        if ids.iter().any(|&id| id >= self.next_id) {
            return Err("ids are never reused");
        }
        Ok(())
    }

    pub(crate) fn current_index(&self) -> usize {
        self.workspace_index(self.current).unwrap_or(0)
    }

    pub(crate) fn workspace_index(&self, id: WorkspaceId) -> Option<usize> {
        self.workspaces.iter().position(|w| w.id == id)
    }

    pub(crate) fn workspace_mut(&mut self) -> &mut Workspace {
        let index = self.current_index();
        &mut self.workspaces[index]
    }

    pub(crate) fn locate(&self, id: TabId) -> Result<(usize, usize), NotFound> {
        self.workspaces.iter().enumerate().find_map(|(w, ws)| Some((w, ws.index_of(id)?))).ok_or(NotFound)
    }

    pub(crate) fn tab_mut(&mut self, id: TabId) -> Result<&mut Tab, NotFound> {
        if self.peeked().is_some_and(|tab| tab.id() == id) {
            return self.peek.as_mut().map(|(_, tab)| tab).ok_or(NotFound);
        }
        let (w, index) = self.locate(id)?;
        Ok(&mut self.workspaces[w].tabs[index])
    }

    pub(crate) fn issue_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(crate) fn issue_tab_id(&mut self) -> TabId {
        TabId(self.issue_id())
    }

    pub(crate) fn push_tab(&mut self, location: Location) -> TabId {
        let id = self.issue_tab_id();
        self.workspace_mut().tabs.push(Tab::new(id, location));
        id
    }

    pub(crate) fn close_at(&mut self, w: usize, index: usize) {
        let closed = self.workspaces[w].closing(index);
        self.take_tab(w, index);
        self.remember(closed);
    }

    pub(crate) fn close_where(&mut self, w: usize, close: impl Fn(&Tab, usize) -> bool) {
        for index in (0..self.workspaces[w].tabs.len()).rev() {
            let tab = &self.workspaces[w].tabs[index];
            if tab.pinned || !close(tab, index) {
                continue;
            }
            let recorded = tab.leaves_a_trace();
            self.close_at(w, index);
            // Those that leave nothing behind will not be there to count when this one comes back.
            let lost = |(i, tab): &(usize, &Tab)| !tab.pinned && !tab.leaves_a_trace() && close(tab, *i);
            let lost = self.workspaces[w].tabs[..index].iter().enumerate().filter(lost).count();
            if let Some(closed) = self.closed.last_mut().filter(|_| recorded) {
                closed.index -= lost;
            }
        }
    }

    /// Removes a tab and restores every invariant around the gap.
    pub(crate) fn take_tab(&mut self, w: usize, index: usize) -> Tab {
        let tab = self.workspaces[w].tabs.remove(index);
        self.peek.take_if(|(from, _)| *from == tab.id());
        if self.workspaces[w].tabs.is_empty() {
            let id = self.issue_tab_id();
            self.workspaces[w].tabs.push(Tab::new(id, Location::default()));
        }
        let workspace = &mut self.workspaces[w];
        let split = workspace.split.take_if(|split| split.contains(tab.id()));
        if workspace.active == tab.id() {
            workspace.active = match split {
                Some(split) if split.left == tab.id() => split.right,
                Some(split) => split.left,
                None => workspace.tabs[index.min(workspace.tabs.len() - 1)].id(),
            };
        }
        workspace.settle();
        tab
    }

    fn remember(&mut self, closed: Option<Closed>) {
        let Some(closed) = closed else { return };
        if self.closed.len() == Self::MAX_CLOSED {
            self.closed.remove(0);
        }
        self.closed.push(closed);
    }
}

pub(crate) fn clean_name(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(40).collect();
    (!name.is_empty()).then_some(name)
}
