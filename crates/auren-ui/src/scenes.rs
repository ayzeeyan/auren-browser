//! Named states for snapshots. Development only: nothing here runs in a normal session.

use auren_core::{Browser, InternalPage, Location, ThemePreference};

use crate::Shell;
use crate::finder::Finder;
use crate::overlay::{Menu, MenuKind, Overlay};

type Scene = (&'static str, fn(&mut Shell));

pub const SCENES: &[Scene] = &[
    ("dark", |s| dark(s)),
    ("light", |s| {
        dark(s);
        light(s);
    }),
    ("collapsed", |s| {
        sample(s);
        s.browser.prefs.sidebar_open = false;
    }),
    ("sleek", |s| {
        sample(s);
        s.browser.prefs.set_sidebar(auren_core::SidebarMode::Sleek);
        s.reveal.call(0.0);
    }),
    ("tabs", |s| sample(s)),
    ("tabs-light", |s| {
        sample(s);
        light(s);
    }),
    ("settings", |s| {
        dark(s);
        s.show_page(InternalPage::Settings);
    }),
    ("settings-light", |s| {
        dark(s);
        light(s);
        s.show_page(InternalPage::Settings);
    }),
    ("history", |s| {
        sample(s);
        s.show_page(InternalPage::History);
    }),
    ("bookmarks", |s| {
        sample(s);
        s.show_page(InternalPage::Bookmarks);
    }),
    ("about", |s| {
        dark(s);
        s.show_page(InternalPage::About);
    }),
    ("address", |s| {
        sample(s);
        s.overlay = Some(Overlay::Finder(Box::new(Finder::typed("exa"))));
    }),
    ("palette", |s| {
        sample(s);
        s.overlay = Some(Overlay::Finder(Box::new(Finder::palette())));
    }),
    ("palette-light", |s| {
        sample(s);
        light(s);
        s.overlay = Some(Overlay::Finder(Box::new(Finder::palette())));
    }),
    ("menu", |s| {
        sample(s);
        s.overlay = Some(Overlay::Menu(Menu::new(MenuKind::Tab(s.browser.active()), [120.0, 180.0])));
    }),
    ("workspaces", |s| {
        sample(s);
        s.overlay = Some(Overlay::Menu(Menu::new(MenuKind::Workspaces, [10.0, 84.0])));
    }),
    ("confirm", |s| {
        sample(s);
        s.overlay = Some(Overlay::Confirm(crate::Command::ClearHistory));
    }),
    ("split", |s| {
        sample(s);
        s.show_page(InternalPage::Settings);
        s.browser.split_new();
    }),
    ("appearance", |s| {
        dark(s);
        s.show_page(InternalPage::Appearance);
    }),
    ("appearance-light", |s| {
        dark(s);
        light(s);
        s.show_page(InternalPage::Appearance);
    }),
    ("keyboard", |s| {
        dark(s);
        s.show_page(InternalPage::Keyboard);
    }),
    ("gestures", |s| {
        dark(s);
        s.browser.prefs.gestures = true;
        s.show_page(InternalPage::Keyboard);
        s.filter = rune::TextEdit::new("");
    }),
    ("ambient", |s| {
        sample(s);
        s.browser.prefs.home = auren_core::Home::Ambient;
        s.browser.prefs.date = true;
    }),
    ("sound", |s| {
        sample(s);
        playing(s);
    }),
    ("no-engine", |s| {
        sample(s);
        let id = s.browser.workspace().tabs()[0].id();
        s.browser.select_tab(id).ok();
    }),
];

/// Every scene starts from a browser of its own and saves nothing.
fn fresh(s: &mut Shell) {
    s.store = None;
    s.browser = Browser::default();
    s.clock = "10:24".to_owned();
    s.clock_due = f64::INFINITY;
}

fn dark(s: &mut Shell) {
    fresh(s);
    s.browser.prefs.theme = ThemePreference::Dark;
}

fn light(s: &mut Shell) {
    s.browser.prefs.theme = ThemePreference::Light;
}

/// One tab plays and one is muted.
fn playing(s: &mut Shell) {
    let ids: Vec<_> = s.browser.workspace().tabs().iter().map(|t| t.id()).collect();
    for (id, muted) in ids.into_iter().take(3).zip([false, true, false]) {
        let page = s.pages.entry(id).or_insert_with(crate::Page::new);
        (page.playing, page.muted) = (!muted, muted);
    }
}

fn sample(s: &mut Shell) {
    dark(s);
    let b = &mut s.browser;
    let mut open = |url: &str, title: &str| {
        let id = b.open_tab(Location::Web(url.to_owned()));
        b.set_title(id, title).ok();
        b.library.record_visit(url, title, 1_782_000_000);
        id
    };
    let pinned = open("https://example.com", "Example Domain");
    open("https://example.org/notes", "Field notes");
    open("https://example.net/a/long/path", "A page whose title is much longer than its row");
    b.set_pinned(pinned, true).ok();
    b.library.toggle_bookmark("https://example.com", "Example Domain");
    b.library.toggle_bookmark("https://example.org/notes", "Field notes");
    b.add_workspace("Research");
    let blank = b.workspace().tabs().iter().find(|t| t.is_blank()).map(|t| t.id());
    if let Some(id) = blank {
        b.select_tab(id).ok();
    }
}
