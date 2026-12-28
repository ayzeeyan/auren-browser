//! Taking settings, worksets and tabs along.

use auren_core::{Browser, Location, Portable, Taken};

fn web(url: &str) -> Location {
    Location::from_url(url).unwrap()
}

fn sample() -> Browser {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example/")).unwrap();
    b.open_tab(web("https://b.example/"));
    b.open_private_tab();
    b.navigate(b.active(), web("https://secret.example/")).unwrap();
    b.prefs.clock = false;
    b.prefs.download_folder = Some("C:/Somewhere".into());
    let set = b.workset("Trip", |_| true).unwrap();
    b.library.add_workset(set);
    b
}

fn again(file: &Portable) -> Portable {
    serde_json::from_str(&serde_json::to_string(file).unwrap()).unwrap()
}

#[test]
fn settings_and_worksets_come_across_without_paths_of_this_pc() {
    let from = sample();
    let text = serde_json::to_string(&from.portable_settings()).unwrap();
    assert!(!text.contains("Somewhere") && !text.contains("secret"));
    let mut to = Browser::default();
    to.prefs.download_folder = Some("D:/Mine".into());
    let taken = to.take_in(again(&from.portable_settings())).unwrap();
    assert_eq!(taken, Taken { settings: true, worksets: 1, tabs: 0 });
    assert!(!to.prefs.clock);
    assert_eq!(to.prefs.download_folder.as_deref(), Some("D:/Mine".as_ref()));
    // A note comes along, but not over one that is here.
    let mut noted = sample();
    noted.prefs.notes = "Theirs".into();
    to.take_in(noted.portable_settings()).unwrap();
    assert_eq!(to.prefs.notes, "Theirs");
    to.prefs.notes = "Mine".into();
    to.take_in(noted.portable_settings()).unwrap();
    assert_eq!(to.prefs.notes, "Mine");
    // Taken in twice, nothing is doubled.
    assert_eq!(to.take_in(from.portable_settings()).unwrap().worksets, 0);
    assert_eq!(to.check(), Ok(()));
}

#[test]
fn tabs_come_beside_those_open_and_private_ones_never() {
    let from = sample();
    let text = serde_json::to_string(&from.portable_tabs()).unwrap();
    assert!(!text.contains("secret"), "{text}");
    let mut to = Browser::default();
    let before = to.workspaces().len();
    assert_eq!(to.take_in(again(&from.portable_tabs())).unwrap().tabs, 2);
    assert_eq!(to.workspaces().len(), before + 1);
    assert_eq!(to.check(), Ok(()));
    assert!(to.prefs.clock, "tabs bring no settings");
}

#[test]
fn other_files_and_newer_ones_change_nothing() {
    for text in
        ["{}", r#"{"auren":"portable","version":99}"#, r#"{"auren":"else","version":1,"preferences":{"clock":false}}"#]
    {
        let mut b = Browser::default();
        assert!(b.take_in(serde_json::from_str(text).unwrap()).is_err(), "{text}");
        assert!(b.prefs.clock);
    }
    let odd = r#"{"auren":"portable","version":1,"worksets":[5,{"tabs":[{"url":"javascript:alert(1)"}]}],
        "session":{"workspaces":[{"name":"","tabs":[{"url":"https://x.example/","group":9}],"active":40,"split":{"left":3,"right":3,"ratio":9.0}}]}}"#;
    let mut b = Browser::default();
    assert_eq!(b.take_in(serde_json::from_str(odd).unwrap()).unwrap(), Taken { settings: false, worksets: 0, tabs: 1 });
    assert_eq!(b.check(), Ok(()));
}
