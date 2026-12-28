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
    ("pins", |s| {
        sample(s);
        let ids: Vec<_> =
            s.browser.workspace().tabs().iter().filter(|t| t.location().is_web()).map(|t| t.id()).collect();
        for id in &ids[1..] {
            s.browser.set_pinned(*id, true).ok();
        }
    }),
    ("tabs-light", |s| {
        sample(s);
        light(s);
    }),
    ("settings", |s| {
        dark(s);
        s.show_page(InternalPage::Settings);
    }),
    ("settings-search", |s| {
        dark(s);
        s.show_page(InternalPage::Settings);
        s.filter = rune::TextEdit::new("wallpaper");
        let mut finder = Finder::palette(None);
        finder.edit = rune::TextEdit::new("battery");
        s.overlay = Some(Overlay::Finder(Box::new(finder)));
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
        s.overlay = Some(Overlay::Finder(Box::new(Finder::palette(None))));
    }),
    ("palette-light", |s| {
        sample(s);
        light(s);
        s.overlay = Some(Overlay::Finder(Box::new(Finder::palette(None))));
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
    ("home", |s| home(s)),
    ("home-light", |s| {
        home(s);
        light(s);
    }),
    ("sound", |s| {
        sample(s);
        playing(s);
    }),
    ("shield", |s| {
        shielded(s);
        s.overlay = Some(crate::Overlay::Shield([20.0, 84.0]));
    }),
    ("tidy", |s| {
        sample(s);
        let b = &mut s.browser;
        for (url, title) in [
            ("https://garden.example/roses", "When to cut roses back"),
            ("https://garden.example/soil", "What the soil needs in March"),
            ("https://garden.example/beds", "Raised beds"),
            ("https://garden.example/roses", "When to cut roses back"),
        ] {
            let id = b.open_tab(Location::Web(url.to_owned()));
            b.set_title(id, title).ok();
        }
        for (i, tab) in b.workspace().tabs().iter().filter(|tab| tab.location().is_web()).enumerate() {
            let page = s.pages.entry(tab.id()).or_insert_with(crate::Page::new);
            page.hidden_since = Some(-200.0 * i as f64);
        }
        s.overlay = Some(Overlay::Tidy(Box::new(crate::tidy::Preview::of(s, 60.0))));
    }),
    ("site", |s| {
        shielded(s);
        playing(s);
        use crate::{Grant, Permission};
        let grant = |origin: &str, permission, allowed| Grant { origin: origin.to_owned(), permission, allowed };
        let here = s.browser.active_tab().location().url().to_owned();
        s.grants = Some(vec![grant(&here, Permission::Camera, true), grant(&here, Permission::Notifications, false)]);
        s.overlay = Some(crate::Overlay::Site([20.0, 84.0]));
    }),
    ("shield-settings", |s| {
        shielded(s);
        s.show_page(InternalPage::Shield);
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

/// A page Shield blocked something on, with lists in use.
fn shielded(s: &mut Shell) {
    use auren_shield::{ListState, Reason, Settings, Shield};
    sample(s);
    let list =
        |rules, skipped| ListState { enabled: true, updated: 1_782_000_000, rules, skipped, ..ListState::default() };
    let mut settings = Settings::default();
    settings.lists.insert("easylist".to_owned(), list(58_000, 1_900));
    settings.lists.insert("easyprivacy".to_owned(), list(49_000, 300));
    settings.rules = vec!["example.org##.promo".to_owned(), "||ads.example^".to_owned()];
    settings.sites.insert("example.edu".to_owned());
    s.shield = Shield::in_memory(settings);
    let tabs = s.browser.workspace().tabs();
    let id =
        tabs.iter().find(|tab| tab.location().is_web() && !tab.pinned()).map_or(s.browser.active(), |tab| tab.id());
    s.browser.select_tab(id).ok();
    let hosts =
        [("ads.example", Reason::Ad, 9), ("pixel.example", Reason::Tracker, 4), ("cdn.example", Reason::Own, 1)];
    let hosts = hosts.map(|(host, why, times)| crate::Stopped { host: host.to_owned(), why, times }).to_vec();
    let page = s.pages.entry(id).or_insert_with(crate::Page::new);
    (page.tally, page.hidden) = (crate::Tally { blocked: 14, trackers: 4, hosts }, Some(3));
}

/// A new tab with everything it can offer.
fn home(s: &mut Shell) {
    sample(s);
    let b = &mut s.browser;
    for (url, title) in [
        ("https://news.example/", "Morning paper"),
        ("https://maps.example/", "Maps"),
        ("https://library.example/", "Library"),
    ] {
        b.library.toggle_bookmark(url, title);
        b.library.record_visit(url, title, 1_782_000_000);
    }
    b.library.record_visit("https://garden.example/roses", "When to cut roses back", 1_782_000_100);
    b.library.record_visit("https://trains.example/", "Trains to the coast", 1_782_000_200);
    for (name, url) in [("Recipes", "https://bread.example/"), ("Trip", "https://coast.example/")] {
        let id = b.open_tab(Location::Web(url.to_owned()));
        let set = b.workset(name, |tab| tab == id || name == "Trip");
        set.map(|set| b.library.add_workset(set));
        b.close_tab(id).ok();
    }
    let blank = b.workspace().tabs().iter().find(|t| t.is_blank()).map(|t| t.id());
    blank.map(|id| b.select_tab(id));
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
