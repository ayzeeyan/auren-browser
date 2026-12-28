//! Everything the user can do. The keys that do it are in `keymap`.

use crate::engine::Permission;
use crate::tidy::{Item, Plan};
use auren_core::{
    Beside, Cargo, Dwell, GroupId, Home, InternalPage, Layout, Linger, Location, Material, Memory, Motion, Place,
    Power, Quality, SearchProvider, Sense, SidebarMode, Startup, TabId, ThemePreference, Tracking, WorkspaceId,
};
use auren_shield::{Level, Parts};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Tabs.
    NewTab,
    NewPrivateTab,
    SelectTab(TabId),
    SelectRelative(isize),
    SelectIndex(usize),
    /// Goes back through the tabs in the order they were last used, or forward again.
    CycleRecent(isize),
    SelectLast,
    CloseTab(TabId),
    CloseActiveTab,
    /// Lets a pinned tab's page go and turns to another tab. The pin stays.
    PutAway(TabId),
    DuplicateActive,
    PinActive,
    MuteActive,
    CopyActive,
    CloseOthers(TabId),
    CloseAfter(TabId),
    Duplicate(TabId),
    SetPinned(TabId, bool),
    ReopenTab,
    CloseDuplicates,
    /// Shows what could be tidied up among the tabs.
    PreviewTidy,
    /// Ticks a line of that, or unticks it.
    Tick(Item),
    /// Closes, groups and puts to sleep what was ticked.
    TidyUp(Plan),
    MoveToWorkspace(TabId, WorkspaceId),
    /// Puts tabs or a group somewhere else, all of it or nothing.
    Put(Cargo, Place),
    /// The same, and turns to the workspace it went to.
    PutAndGo(Cargo, Place),
    /// Opens an address at a place in a list, in private or not. The tab in use stays.
    OpenAt(String, Place, bool),
    /// Bookmarks an address, or keeps it as a workset.
    BookmarkLink(String),
    KeepLink(String),
    /// Shows a tab on the left side of the page in view, or on its right.
    SplitAt(TabId, bool),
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
    /// A link another program handed over, in a tab in front.
    OpenLink(Location),
    ShowPage(InternalPage),
    /// Shows the settings that have these words, or a whole section by its name.
    FindSetting(&'static str),
    /// Shows an address over the page without opening a tab for it.
    Peek(Location),
    ClosePeek,
    /// Makes the page being peeked at a tab.
    KeepPeek,
    Back,
    Forward,
    Reload,
    ReloadTab(TabId),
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
    Copy(String),
    // Several tabs at once.
    /// Adds a tab to the chosen ones, or takes it out.
    ChooseTab(TabId),
    /// Chooses every tab from the active one to this.
    ChooseTo(TabId),
    ChooseNone,
    CloseChosen,
    GroupChosen,
    MoveChosen(WorkspaceId),
    KeepChosen,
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
    /// Puts a bookmark next to another.
    MoveBookmark(String, Beside),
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
    KeepTabs(Cargo),
    /// Keeps the pages as bookmarks, those of a group in a folder.
    Bookmark(Cargo),
    /// Opens one of the worksets here, or in a workspace of its own.
    OpenWorkset(usize, bool),
    RenameWorkset(usize),
    RemoveWorkset(usize),
    /// Opens the tabs of an earlier day.
    OpenSnapshot(usize),
    /// Settings and worksets, or the open tabs, as a file to take along.
    ExportSettings,
    ExportTabs,
    ImportPortable,
    // Profiles, by their ids.
    CreateProfile,
    OpenProfile(String),
    RenameProfile(String),
    SetProfileAccent(String, u8),
    /// Removes a profile and everything in it. The name is for asking.
    RemoveProfile(String, String),
    /// Puts away what went wrong with the profile's files.
    DismissAlarm,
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
    /// Goes to Immersive mode, or back to how the sidebar was.
    ToggleImmersive,
    /// Opens what Shield did on the page being shown.
    ShowShield,
    /// Turns Shield on or off for the site being shown: for good, or in a private tab until Auren closes.
    SetShieldHere(bool),
    /// Has Shield leave the site being shown alone until Auren closes, or stop doing so, and loads the page anew.
    FixSite(bool),
    SetShieldSite(String, bool),
    SetShieldLevel(Level),
    SetShieldParts(Parts),
    SetShieldAggressive(bool),
    /// Uses a list, by its id, fetching it if it is not here.
    SetShieldList(&'static str, bool),
    /// Uses the two lists that matter most.
    GetShieldLists,
    UpdateShieldLists,
    SetShieldRefresh(bool),
    /// Adds the rule being typed.
    AddShieldRule,
    RemoveShieldRule(String),
    ImportShieldRules,
    ExportShieldRules,
    ResetShieldCounts,
    /// Has the person point at something on the page to hide.
    PickElement,
    KeepPick,
    DropPick,
    /// Sends a sidebar that is out over the page away again.
    HideSidebar,
    SetDwell(Dwell),
    SetSense(Sense),
    SetLinger(Linger),
    SetQuality(Quality),
    SetPower(Power),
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
    /// Adds the search engine being typed.
    AddEngine,
    /// Searches with one of the person's own, by its keyword.
    UseEngine(String),
    RemoveEngine(String),
    SetClock(bool),
    SetShortcuts(bool),
    SetHome(Home),
    SetDate(bool),
    SetNote(bool),
    SetRecentTabs(bool),
    SetCloseShown(bool),
    /// How much of the new tab's picture shows, in hundredths.
    SetPictureLight(u8),
    /// Waits for keys to give to an action, by its id.
    AskKeys(&'static str),
    /// Leaves an action without keys.
    ClearKeys(&'static str),
    /// Gives an action its usual keys back; without one, every action.
    ResetKeys(Option<&'static str>),
    SetGestures(bool),
    /// Sets what a direction does: an action's id, or nothing.
    SetGesture(&'static str, &'static str),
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
