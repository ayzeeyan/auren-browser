/// Identifies a tab for the life of the process. Ids are never reused, so a stale id can only miss.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(pub(crate) u64);

impl TabId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    id: TabId,
    pub(crate) title: Option<String>,
}

impl Tab {
    pub(crate) fn new(id: TabId) -> Self {
        Self { id, title: None }
    }

    pub fn id(&self) -> TabId {
        self.id
    }

    /// The page's own title, or the name of the start surface when it has none.
    pub fn title(&self) -> &str {
        self.title.as_deref().unwrap_or("Start")
    }
}
