use crate::{Group, Material, Tab, TabId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(pub(crate) u64);

impl WorkspaceId {
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Two tabs shown side by side. Shown while either is active; the active one has the focus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    pub left: TabId,
    pub right: TabId,
    /// The left pane's share of the width.
    pub ratio: f32,
}

impl Split {
    pub const MIN: f32 = 0.25;
    pub const MAX: f32 = 0.75;

    pub fn contains(&self, id: TabId) -> bool {
        self.left == id || self.right == id
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub(crate) id: WorkspaceId,
    pub(crate) name: String,
    /// Index into the interface's accent palette.
    pub(crate) accent: u8,
    /// The window's material here, if not the usual one.
    pub(crate) material: Option<Material>,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: TabId,
    pub(crate) split: Option<Split>,
    /// In no particular order. Each has at least one tab.
    pub(crate) groups: Vec<Group>,
}

impl Workspace {
    pub const ACCENTS: u8 = 6;

    pub fn id(&self) -> WorkspaceId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn accent(&self) -> u8 {
        self.accent
    }

    pub fn material(&self) -> Option<Material> {
        self.material
    }

    /// Pinned tabs first, then the rest, in display order. Never empty.
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active(&self) -> TabId {
        self.active
    }

    /// The split on screen, if the active tab is part of one.
    pub fn split(&self) -> Option<Split> {
        self.split.filter(|split| split.contains(self.active))
    }

    pub(crate) fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    pub(crate) fn pinned_len(&self) -> usize {
        self.tabs.iter().take_while(|tab| tab.pinned).count()
    }
}
