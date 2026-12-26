//! Everything the user can do, and the keys that do it.

use auren_core::TabId;
use rune::{Key, KeyEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    SelectTab(TabId),
    SelectRelative(isize),
    CloseTab(TabId),
    CloseActiveTab,
    ToggleSidebar,
    CycleTheme,
}

impl Command {
    /// Shown on the start surface.
    pub const SHORTCUTS: [(&'static str, &'static str); 5] = [
        ("Ctrl T", "New tab"),
        ("Ctrl W", "Close tab"),
        ("Ctrl Tab", "Next tab"),
        ("Ctrl B", "Toggle sidebar"),
        ("Ctrl Shift L", "Change theme"),
    ];

    pub fn from_key(event: &KeyEvent) -> Option<Self> {
        let mods = event.mods;
        // Ctrl+Alt is AltGr, which types characters.
        if !mods.cmd || mods.alt || mods.logo {
            return None;
        }
        match (&event.key, mods.shift) {
            (Key::Command('t'), false) => Some(Self::NewTab),
            (Key::Command('w'), false) => Some(Self::CloseActiveTab),
            (Key::Command('b'), false) => Some(Self::ToggleSidebar),
            (Key::Command('l'), true) => Some(Self::CycleTheme),
            (Key::Tab, false) | (Key::PageDown, false) => Some(Self::SelectRelative(1)),
            (Key::Tab, true) | (Key::PageUp, false) => Some(Self::SelectRelative(-1)),
            _ => None,
        }
    }
}
