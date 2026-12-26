//! The boundary between Auren and whatever renders web pages.
//!
//! An engine shows pages inside slots the interface lays out, takes the orders below, and reports
//! back through [`EngineEvent`]. It is never handed browser state, and pages can reach nothing
//! through it. Auren runs without one: web locations then say plainly that they cannot be shown.

use auren_core::TabId;
use rune::{NativeView, Waker};

use crate::command::Command;

#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    /// The page's address changed, by navigation or from within.
    Url(String),
    Title(String),
    Started,
    Finished,
    /// The load was stopped before it finished.
    Stopped,
    /// The load failed. The text is for a person.
    Failed(String),
    History {
        back: bool,
        forward: bool,
    },
    /// The page asked for a new window; Auren opens a tab instead.
    OpenTab(String),
    /// A browser shortcut pressed while the page had the keyboard.
    Shortcut(Command),
    /// The page took the keyboard, by a click or by Tab.
    Focused,
}

/// Where a page is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub tab: TabId,
    /// Left, top, width and height in the window, in physical pixels.
    pub rect: [f32; 4],
    /// False while something of Auren's, such as a menu, has the pointer to itself.
    pub live: bool,
}

pub trait Engine {
    /// Shown on the About page.
    fn description(&self) -> String;

    /// Gives the engine the means to have [`Engine::poll`] called when something has happened.
    fn attach(&mut self, waker: Waker);

    /// Loads `url` in a tab, creating the page inside `slot` if the tab has none.
    fn navigate(&mut self, tab: TabId, slot: &NativeView, url: &str);

    /// Destroys a tab's page and frees what it held. Unknown tabs are ignored, as they are below.
    fn close(&mut self, tab: TabId);

    fn back(&mut self, tab: TabId);
    fn forward(&mut self, tab: TabId);
    fn reload(&mut self, tab: TabId);
    fn stop(&mut self, tab: TabId);
    fn set_zoom(&mut self, tab: TabId, factor: f64);

    /// Gives the page the keyboard.
    fn focus(&mut self, tab: TabId);

    /// Takes the keyboard back from whichever page has it.
    fn unfocus(&mut self);

    /// Says where the pages on screen are. Called after every drawn frame, so a page follows the
    /// interface through resizes and animations.
    fn place(&self, pages: &[Placed]);

    /// Says which pages are on screen. The rest may be throttled.
    fn set_visible(&mut self, tabs: &[TabId]);

    /// What has happened since last asked, oldest first. Called on every update, so it is cheap.
    fn poll(&mut self) -> Vec<(TabId, EngineEvent)>;
}
