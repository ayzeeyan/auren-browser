use std::fmt;

use crate::{Tab, TabId, ThemePreference};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    pub const MAIN: Self = Self(1);

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sidebar {
    #[default]
    Expanded,
    Collapsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabError {
    /// The id was never issued, or its tab has closed.
    NotFound(TabId),
}

impl fmt::Display for TabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "no open tab has id {}", id.get()),
        }
    }
}

impl std::error::Error for TabError {}

/// The state of one browser window.
///
/// Invariants, upheld by every method:
/// - there is always at least one tab;
/// - the active tab is always one of them;
/// - tab ids are unique and never reused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Browser {
    window: WindowId,
    tabs: Vec<Tab>,
    active: TabId,
    next_tab: u64,
    sidebar: Sidebar,
    theme: ThemePreference,
}

impl Default for Browser {
    fn default() -> Self {
        Self::new(WindowId::MAIN)
    }
}

impl Browser {
    /// A window with one empty, active tab.
    pub fn new(window: WindowId) -> Self {
        let first = TabId(1);
        Self {
            window,
            tabs: vec![Tab::new(first)],
            active: first,
            next_tab: 2,
            sidebar: Sidebar::default(),
            theme: ThemePreference::default(),
        }
    }

    pub fn window(&self) -> WindowId {
        self.window
    }

    /// Open tabs in display order. Never empty.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id() == id)
    }

    pub fn active(&self) -> TabId {
        self.active
    }

    pub fn active_index(&self) -> usize {
        self.index_of(self.active).unwrap_or(0)
    }

    /// Opens a tab at the end of the list and activates it.
    pub fn open_tab(&mut self) -> TabId {
        let id = self.push_tab();
        self.active = id;
        id
    }

    pub fn select_tab(&mut self, id: TabId) -> Result<(), TabError> {
        self.index_of(id).ok_or(TabError::NotFound(id))?;
        self.active = id;
        Ok(())
    }

    /// Selects the tab `offset` places away, wrapping at both ends.
    pub fn select_relative(&mut self, offset: isize) {
        let len = self.tabs.len() as isize;
        let index = (self.active_index() as isize + offset.rem_euclid(len)) % len;
        self.active = self.tabs[index as usize].id();
    }

    /// Closes a tab. Closing the active one activates its right neighbour, or the left one at the
    /// end of the list. Closing the last tab leaves a fresh empty tab in its place.
    pub fn close_tab(&mut self, id: TabId) -> Result<(), TabError> {
        let index = self.index_of(id).ok_or(TabError::NotFound(id))?;
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.push_tab();
        }
        if self.active == id {
            self.active = self.tabs[index.min(self.tabs.len() - 1)].id();
        }
        Ok(())
    }

    /// Sets a tab's title. A blank title restores the default name.
    pub fn set_title(&mut self, id: TabId, title: &str) -> Result<(), TabError> {
        let index = self.index_of(id).ok_or(TabError::NotFound(id))?;
        let title = title.trim();
        self.tabs[index].title = (!title.is_empty()).then(|| title.to_owned());
        Ok(())
    }

    pub fn sidebar(&self) -> Sidebar {
        self.sidebar
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar = match self.sidebar {
            Sidebar::Expanded => Sidebar::Collapsed,
            Sidebar::Collapsed => Sidebar::Expanded,
        };
    }

    pub fn theme(&self) -> ThemePreference {
        self.theme
    }

    pub fn set_theme(&mut self, theme: ThemePreference) {
        self.theme = theme;
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    fn push_tab(&mut self) -> TabId {
        let id = TabId(self.next_tab);
        self.next_tab += 1;
        self.tabs.push(Tab::new(id));
        id
    }
}
