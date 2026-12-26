use auren_core::{
    Appearance, Browser, Library, LibraryFile, Location, Preferences, SearchProvider, SessionFile, Startup,
    ThemePreference,
};

fn web(url: &str) -> Location {
    Location::Web(url.to_owned())
}

fn busy() -> Browser {
    let mut b = Browser::default();
    let pinned = b.open_tab(web("https://pinned.example"));
    b.set_title(pinned, "Pinned").unwrap();
    b.set_pinned(pinned, true).unwrap();
    let left = b.open_tab(web("https://left.example"));
    let right = b.open_tab(web("https://right.example"));
    b.select_tab(left).unwrap();
    b.split_with(right).unwrap();
    b.set_split_ratio(0.4);
    let work = b.add_workspace("Work");
    b.select_workspace(work).unwrap();
    let gone = b.open_tab(web("https://gone.example"));
    b.close_tab(gone).unwrap();
    b.prefs.theme = ThemePreference::Light;
    b.prefs.search = SearchProvider::Brave;
    b.library.toggle_bookmark("https://left.example", "Left");
    b.library.record_visit("https://left.example", "Left", 100);
    b
}

fn reload(b: &Browser) -> Browser {
    let session: SessionFile = serde_json::from_str(&serde_json::to_string(&b.session()).unwrap()).unwrap();
    let library: LibraryFile = serde_json::from_str(&serde_json::to_string(&b.library_file()).unwrap()).unwrap();
    Browser::restore(session, library)
}

#[test]
fn a_session_survives_a_restart() {
    let b = busy();
    let mut r = reload(&b);
    assert_eq!(r.check(), Ok(()));
    // Ids are reissued, so compare what they stand for.
    assert_eq!(r.session(), b.session());
    assert_eq!(r.library, b.library);
    assert_eq!(r.workspace().name(), "Work");
    let back = r.reopen_tab().unwrap();
    assert_eq!(r.tab(back).unwrap().location(), &web("https://gone.example"));
}

#[test]
fn starting_fresh_keeps_workspaces_and_pinned_tabs() {
    let mut b = busy();
    b.prefs.startup = Startup::NewTab;
    let r = reload(&b);
    assert_eq!(r.check(), Ok(()));
    assert_eq!(r.workspaces().len(), 2);
    let home = &r.workspaces()[0];
    assert_eq!(home.tabs().iter().map(|t| t.title()).collect::<Vec<_>>(), ["Pinned", "New tab"]);
    assert!(r.tab(home.active()).unwrap().is_blank());
}

#[test]
fn damaged_files_are_repaired() {
    for json in [
        "{}",
        r#"{"workspaces": []}"#,
        r#"{"workspaces": [{}], "active": 99}"#,
        r#"{"workspaces": [{"tabs": [{"url": "javascript:alert(1)"}, {"url": "", "pinned": true}], "active": 7,
            "split": {"left": 0, "right": 0, "ratio": 9.0}, "accent": 200}]}"#,
        r#"{"workspaces": [{"tabs": [{}, {}], "split": {"left": 0, "right": 50, "ratio": 0.5}}],
            "closed": [{"workspace": 40, "index": 9000, "url": "https://x.example"}]}"#,
        r#"{"preferences": {"sidebar_width": 100000.0}, "unknown": true}"#,
    ] {
        let session: SessionFile = serde_json::from_str(json).unwrap();
        let mut b = Browser::restore(session, LibraryFile::default());
        assert_eq!(b.check(), Ok(()), "{json}");
        assert!(b.prefs.sidebar_width <= Preferences::SIDEBAR_MAX);
        b.reopen_tab();
        assert_eq!(b.check(), Ok(()), "{json}");
        assert!(b.all_tabs().all(|t| !t.location().url().starts_with("javascript")));
    }
}

#[test]
fn history_merges_repeats_and_is_bounded() {
    let mut l = Library::default();
    l.record_visit("https://a.example", "A", 100);
    l.record_visit("https://a.example", "A", 200);
    assert_eq!(l.visits().count(), 1);
    l.record_visit("https://a.example", "A", 10_000);
    assert_eq!(l.visits().count(), 2, "much later is another visit");
    l.retitle_visit("https://a.example", "Better");
    assert_eq!(l.visits().next().unwrap().title, "Better");
    for i in 0..5000 {
        l.record_visit(&format!("https://{i}.example"), "", 20_000 + i);
    }
    assert!(l.visits().count() <= Library::MAX_VISITS);
    assert_eq!(l.visits().next().unwrap().url, "https://4999.example");
    l.clear_visits();
    assert_eq!(l.visits().count(), 0);
}

#[test]
fn bookmarks_toggle() {
    let mut l = Library::default();
    assert!(l.toggle_bookmark("https://a.example", "A"));
    assert!(l.is_bookmarked("https://a.example"));
    assert!(!l.toggle_bookmark("https://a.example", "A"));
    assert!(l.bookmarks().is_empty());
}

#[test]
fn theme_cycles_and_resolves() {
    use ThemePreference::{Dark, Light, System};
    assert_eq!([System.next(), Light.next(), Dark.next()], [Light, Dark, System]);
    for system_dark in [true, false] {
        assert_eq!(Light.resolve(system_dark), Appearance::Light);
        assert_eq!(Dark.resolve(system_dark), Appearance::Dark);
    }
    assert_eq!(System.resolve(true), Appearance::Dark);
    assert_eq!(System.resolve(false), Appearance::Light);
}
