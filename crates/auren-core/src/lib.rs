//! Auren's browser state: workspaces, tabs, locations, library and preferences.
//!
//! Plain data and synchronous transitions. This crate depends on neither the UI framework nor any
//! content engine, and reads no clock and no files, so every rule here is testable on its own.

#![forbid(unsafe_code)]

mod bookmarks;
mod browser;
mod carry;
mod group;
mod library;
mod location;
mod portable;
mod prefs;
mod reckon;
mod rest;
mod reveal;
mod session;
mod tab;
mod workset;
mod workspace;

pub use bookmarks::{read_html, write_html};
pub use browser::{Browser, NotFound};
pub use carry::{Arrangement, Cargo, Place, Section};
pub use group::{Group, GroupId, Row};
pub use library::{Beside, Bookmark, Library, Visit};
pub use location::{InternalPage, Location, SearchProvider, clean_link, display_url, resolve, site};
pub use portable::{Portable, Taken};
pub use prefs::{
    Appearance, Dwell, Home, Layout, Linger, Material, Memory, Motion, Power, Preferences, Quality, SearchEngine,
    Sense, SidebarMode, Startup, ThemePreference, Tracking, WindowFrame,
};
pub use reckon::reckon;
pub use rest::{Idle, Rest};
pub use reveal::{Phase, Reveal, Signals};
pub use session::{LibraryFile, SessionFile};
pub use tab::{Load, PageView, Step, Tab, TabId, Trust};
pub use workset::{Opened, Workset, WorksetTab};
pub use workspace::{Split, Workspace, WorkspaceId};
