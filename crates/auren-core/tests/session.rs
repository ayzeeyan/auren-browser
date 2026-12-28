use auren_core::{
    Appearance, Browser, Library, LibraryFile, Location, PageView, Preferences, SearchProvider, SessionFile, Startup,
    Step, ThemePreference,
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

#[test]
fn history_and_place_survive_a_restart_within_bounds() {
    let mut b = Browser::default();
    let id = b.open_tab(web("https://here.example"));
    let mut before: Vec<String> = (0..60).map(|i| format!("https://{i}.example")).collect();
    before.push("data:text/html,secret".to_owned());
    before.push(format!("https://long.example/{}", "x".repeat(5000)));
    b.set_engine_trail(id, before, vec!["https://next.example".to_owned()]).unwrap();
    b.set_view(id, PageView { scroll: [0, 900], zoom: 125, muted: true }).unwrap();
    let mut r = reload(&b);
    let id = r.active();
    assert_eq!(r.tab(id).unwrap().view, PageView { scroll: [0, 900], zoom: 125, muted: true });
    assert!(r.tab(id).unwrap().can_go_forward());
    let mut steps = Vec::new();
    while r.go_back(id) == Some(Step::Reopened) {
        steps.push(r.tab(id).unwrap().location().url().to_owned());
    }
    assert_eq!(steps.len(), 25);
    assert_eq!(steps[0], "https://59.example");
}

#[test]
fn forgetting_leaves_no_old_address_in_the_file() {
    let mut b = Browser::default();
    let id = b.open_tab(web("https://here.example"));
    b.set_engine_trail(id, vec!["https://secret.example/a".to_owned()], Vec::new()).unwrap();
    b.rest_tab(id).unwrap();
    let gone = b.open_tab(web("https://secret.example/b"));
    b.close_tab(gone).unwrap();
    assert!(serde_json::to_string(&b.session()).unwrap().contains("secret"));
    b.forget_trails();
    let file = serde_json::to_string(&b.session()).unwrap();
    assert!(!file.contains("secret") && file.contains("here.example"));
    assert!(!b.tab(id).unwrap().can_go_back());
}

#[test]
fn private_tabs_leave_nothing_behind() {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example")).unwrap();
    let secret = b.open_private_tab();
    b.navigate(secret, web("https://secret.example")).unwrap();
    let child = b.open_behind(secret, web("https://secret.example/child")).unwrap();
    assert!(b.tab(child).unwrap().private(), "what a private tab opens is private");
    let copy = b.duplicate_tab(secret).unwrap();
    assert!(b.tab(copy).unwrap().private());
    let last = b.open_tab(web("https://b.example"));
    b.select_tab(secret).unwrap();
    b.split_with(last).unwrap();

    let saved = serde_json::to_string(&b.session()).unwrap();
    assert!(!saved.contains("secret"), "{saved}");
    let restored = Browser::restore(b.session(), b.library_file());
    let urls: Vec<&str> = restored.workspace().tabs().iter().map(|t| t.location().url()).collect();
    assert_eq!(urls, ["https://a.example", "https://b.example"]);
    assert_eq!(restored.active_tab().location().url(), "https://b.example", "its neighbour takes its place");
    assert_eq!(restored.check(), Ok(()));

    for id in [secret, child, copy] {
        b.close_tab(id).unwrap();
    }
    assert!(!b.can_reopen());
}

#[test]
fn a_session_of_only_private_tabs_opens_with_a_new_tab() {
    let mut b = Browser::default();
    let blank = b.active();
    let secret = b.open_private_tab();
    b.navigate(secret, web("https://secret.example")).unwrap();
    b.close_tab(blank).unwrap();
    let restored = Browser::restore(b.session(), b.library_file());
    assert!(restored.active_tab().is_blank() && !restored.active_tab().private());
    assert_eq!(restored.check(), Ok(()));
}

#[test]
fn closed_tabs_keep_their_group_over_a_restart() {
    let mut b = Browser::default();
    let tabs: Vec<_> = (0..4).map(|i| b.open_tab(web(&format!("https://{i}.example")))).collect();
    let group = b.new_group(tabs[1]).unwrap();
    b.rename_group(group, "Trip").unwrap();
    b.set_group(tabs[2], Some(group)).unwrap();
    b.close_group(group).unwrap();
    let mut r = reload(&b);
    assert_eq!(r.session(), b.session());
    r.reopen_tab().unwrap();
    r.reopen_tab().unwrap();
    assert_eq!(r.check(), Ok(()));
    let [trip] = r.workspace().groups() else { panic!("one group, not one for each tab") };
    assert_eq!((trip.name(), r.workspace().members(trip.id()).count()), ("Trip", 2));
}
