//! Everything the user can do, and the keys that do it.

use crate::engine::Permission;
use auren_core::{
    Dwell, GroupId, InternalPage, Layout, Location, Material, Memory, Motion, SearchProvider, SidebarMode, Startup,
    TabId, ThemePreference, Tracking, WorkspaceId,
};
use rune::{Key, KeyEvent};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Tabs.
    NewTab,
    NewPrivateTab,
    SelectTab(TabId),
    SelectRelative(isize),
    SelectIndex(usize),
    SelectLast,
    CloseTab(TabId),
    CloseActiveTab,
    CloseOthers(TabId),
    CloseAfter(TabId),
    Duplicate(TabId),
    SetPinned(TabId, bool),
    ReopenTab,
    CloseDuplicates,
    MoveToWorkspace(TabId, WorkspaceId),
    /// Brings back one of the closed tabs.
    Reopen(usize),
    // Groups.
    NewGroup(TabId),
    /// Groups the active tab, or takes it out of its group.
    GroupActive,
    SetGroup(TabId, Option<GroupId>),
    NewTabIn(GroupId),
    RenameGroup(GroupId),
    SetGroupAccent(GroupId, u8),
    SetCollapsed(GroupId, bool),
    Ungroup(GroupId),
    CloseGroup(GroupId),
    // Navigation.
    Open(Location),
    OpenInNewTab(Location),
    ShowPage(InternalPage),
    /// Shows an address over the page without opening a tab for it.
    Peek(Location),
    ClosePeek,
    /// Makes the page being peeked at a tab.
    KeepPeek,
    Back,
    Forward,
    Reload,
    Stop,
    Zoom(ZoomStep),
    SetMuted(TabId, bool),
    CopyAddress(TabId),
    /// Copies the address without what is known only to track who opens it.
    CopyCleanAddress(TabId),
    /// Opens the address on the clipboard, or searches for what it says.
    PasteAndGo,
    /// Closes the page behind a tab until the tab is next selected.
    Unload(TabId),
    /// Whether a tab's page is exempt from pausing and unloading.
    SetKeep(TabId, bool),
    /// Whether a site's pages are exempt from pausing and unloading.
    SetAwake(String, bool),
    Print,
    // Finding text in the page.
    Find,
    FindNext(bool),
    CloseFind,
    // Workspaces.
    NewWorkspace,
    SelectWorkspace(WorkspaceId),
    SelectWorkspaceIndex(usize),
    RenameWorkspace(WorkspaceId),
    SetAccent(WorkspaceId, u8),
    SetWorkspaceMaterial(WorkspaceId, Option<Material>),
    SelectWorkspaceRelative(isize),
    MoveWorkspace(WorkspaceId, usize),
    DeleteWorkspace(WorkspaceId),
    // Split view.
    SplitNew,
    SplitWith(TabId),
    ExitSplit,
    /// Gives the other pane the focus.
    OtherPane,
    SwapPanes,
    EvenPanes,
    // Library.
    ToggleBookmark,
    RemoveBookmark(String),
    RenameBookmark(String),
    /// Shows or hides the choice of folders under a bookmark.
    ChooseFolder(String),
    /// Puts a bookmark in a folder; no name takes it out.
    FileBookmark(String, String),
    /// Puts a bookmark in a folder of its own, and asks for the name.
    NewFolder(String),
    RenameFolder(String),
    ImportBookmarks,
    /// Asks which tabs to keep together, and under what name.
    NewWorkset,
    /// Takes a tab into the workset being made, or out of it.
    PickTab(TabId),
    SaveWorkset,
    CancelWorkset,
    /// Keeps a group's tabs as a workset.
    KeepGroup(GroupId),
    /// Opens one of the worksets here, or in a workspace of its own.
    OpenWorkset(usize, bool),
    RenameWorkset(usize),
    RemoveWorkset(usize),
    /// Takes back what was last done with a workset.
    Undo,
    ExportBookmarks,
    ClearHistory,
    ClearLastHour,
    RemoveVisit(String, u64),
    ClearSiteData,
    ClearCache,
    /// Clears what the site in the active tab has stored.
    ClearThisSite,
    CancelDownload(u64),
    RevealDownload(u64),
    PauseDownload(u64),
    ResumeDownload(u64),
    ChooseDownloadFolder,
    ResetDownloadFolder,
    /// Changes a site's remembered answer; `None` has it ask again.
    SetGrant(String, Permission, Option<bool>),
    /// Closes Auren, asking first if that would end a download.
    Quit,
    ClearDownloads,
    // Window.
    /// Folds the sidebar or pins it. In Sleek mode, brings it out over the page or sends it away.
    ToggleSidebar,
    SetSidebar(SidebarMode),
    /// Opens what there is to know and do about the site being shown.
    ShowSite,
    /// Goes to Sleek mode, or from it to a pinned sidebar.
    ToggleSleek,
    /// Sends a sidebar that is out over the page away again.
    HideSidebar,
    SetDwell(Dwell),
    ResetSidebarWidth,
    ToggleFullScreen,
    ToggleFocusMode,
    EditAddress,
    OpenPalette,
    /// Lists tabs, the last used first.
    QuickSwitch,
    Dismiss,
    // Preferences.
    CycleTheme,
    SetTheme(ThemePreference),
    SetMotion(Motion),
    SetStartup(Startup),
    SetSearch(SearchProvider),
    SetClock(bool),
    SetShortcuts(bool),
    ChooseWallpaper,
    ResetWallpaper,
    SetMemory(Memory),
    SetTracking(Tracking),
    SetMaterial(Material),
    SetSolid(bool),
    SetLayout(Layout),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomStep {
    In,
    Out,
    Reset,
}

impl Command {
    /// Listed on the About page.
    pub const SHORTCUTS: [(&'static str, &'static str); 31] = [
        ("Ctrl T", "New tab"),
        ("Ctrl Shift N", "New private tab"),
        ("Ctrl W", "Close tab"),
        ("Ctrl Shift T", "Reopen closed tab"),
        ("Ctrl Tab", "Next tab"),
        ("Ctrl 1–8, 9", "Go to tab, last tab"),
        ("Ctrl L", "Edit address"),
        ("Ctrl K", "Command palette"),
        ("Ctrl Shift A", "Quick switch between tabs"),
        ("Shift click", "Peek at a link"),
        ("Ctrl Shift O", "Open the peek as a tab"),
        ("Alt ←, Alt →", "Back, forward"),
        ("Ctrl R", "Reload"),
        ("Ctrl +, −, 0", "Zoom page"),
        ("Ctrl D", "Bookmark page"),
        ("Ctrl Shift B", "Bookmarks"),
        ("Ctrl H", "History"),
        ("Ctrl J", "Downloads"),
        ("Ctrl F", "Find in page"),
        ("Ctrl P", "Print"),
        ("Ctrl Shift F", "Focus mode"),
        ("Ctrl B", "Toggle sidebar"),
        ("Ctrl Shift E", "Sleek mode"),
        ("Ctrl Shift S", "Split view"),
        ("F6", "Other pane"),
        ("Ctrl Shift G", "Group this tab"),
        ("Ctrl Shift W", "Save tabs as a workset"),
        ("Ctrl Alt ↑, ↓", "Previous, next workspace"),
        ("Alt 1–9", "Go to workspace"),
        ("Ctrl Shift L", "Change theme"),
        ("F11", "Full screen"),
    ];

    pub fn from_key(event: &KeyEvent) -> Option<Self> {
        let mods = event.mods;
        if mods.logo {
            return None;
        }
        // Ctrl+Alt is AltGr, which types characters, but no arrows.
        match (mods.cmd, mods.alt) {
            (true, true) => match event.key {
                Key::Up => Some(Self::SelectWorkspaceRelative(-1)),
                Key::Down => Some(Self::SelectWorkspaceRelative(1)),
                _ => None,
            },
            (true, false) => Self::from_ctrl(&event.key, mods.shift),
            (false, true) if !mods.shift => match &event.key {
                Key::Left => Some(Self::Back),
                Key::Right => Some(Self::Forward),
                Key::Text(text) => digit(text).map(|n| Self::SelectWorkspaceIndex(n - 1)),
                _ => None,
            },
            (false, false) if !mods.shift => match event.key {
                Key::Function(5) => Some(Self::Reload),
                Key::Function(6) => Some(Self::OtherPane),
                Key::Function(11) => Some(Self::ToggleFullScreen),
                Key::BrowserBack => Some(Self::Back),
                Key::BrowserForward => Some(Self::Forward),
                _ => None,
            },
            _ => None,
        }
    }

    fn from_ctrl(key: &Key, shift: bool) -> Option<Self> {
        Some(match (key, shift) {
            (Key::Command('t'), false) => Self::NewTab,
            (Key::Command('t'), true) => Self::ReopenTab,
            (Key::Command('n'), true) => Self::NewPrivateTab,
            (Key::Command('w'), false) => Self::CloseActiveTab,
            (Key::Command('w'), true) => Self::NewWorkset,
            (Key::Command('l'), false) => Self::EditAddress,
            (Key::Command('l'), true) => Self::CycleTheme,
            (Key::Command('k'), false) => Self::OpenPalette,
            (Key::Command('b'), false) => Self::ToggleSidebar,
            (Key::Command('e'), true) => Self::ToggleSleek,
            (Key::Command('b'), true) => Self::ShowPage(InternalPage::Bookmarks),
            (Key::Command('h'), false) => Self::ShowPage(InternalPage::History),
            (Key::Command(','), false) => Self::ShowPage(InternalPage::Settings),
            (Key::Command('j'), false) => Self::ShowPage(InternalPage::Downloads),
            (Key::Command('f'), false) => Self::Find,
            (Key::Command('f'), true) => Self::ToggleFocusMode,
            (Key::Command('p'), false) => Self::Print,
            (Key::Command('d'), false) => Self::ToggleBookmark,
            (Key::Command('r'), _) => Self::Reload,
            (Key::Command('s'), true) => Self::SplitNew,
            (Key::Command('g'), true) => Self::GroupActive,
            (Key::Command('a'), true) => Self::QuickSwitch,
            (Key::Command('o'), true) => Self::KeepPeek,
            (Key::Command('='), _) | (Key::Command('+'), _) => Self::Zoom(ZoomStep::In),
            (Key::Command('-'), _) => Self::Zoom(ZoomStep::Out),
            (Key::Command('0'), false) => Self::Zoom(ZoomStep::Reset),
            (Key::Command('9'), false) => Self::SelectLast,
            (Key::Command(c @ '1'..='8'), false) => Self::SelectIndex(*c as usize - '1' as usize),
            (Key::Tab, false) | (Key::PageDown, false) => Self::SelectRelative(1),
            (Key::Tab, true) | (Key::PageUp, false) => Self::SelectRelative(-1),
            _ => return None,
        })
    }
}

fn digit(text: &str) -> Option<usize> {
    text.parse::<usize>().ok().filter(|n| (1..=9).contains(n))
}
