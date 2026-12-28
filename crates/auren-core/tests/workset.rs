use auren_core::{Browser, LibraryFile, Location, SessionFile, TabId, Workset};

fn web(url: &str) -> Location {
    Location::Web(url.to_owned())
}

fn urls(b: &Browser) -> Vec<&str> {
    b.workspace().tabs().iter().map(|t| t.location().url()).collect()
}

/// Two grouped tabs, two side by side, and things that must not be saved.
fn busy() -> (Browser, [TabId; 4]) {
    let mut b = Browser::default();
    let ids = ["a", "b", "c", "d"].map(|name| b.open_tab(web(&format!("https://{name}.example/"))));
    let group = b.new_group(ids[0]).unwrap();
    b.rename_group(group, "Reading").unwrap();
    b.set_group(ids[1], Some(group)).unwrap();
    b.set_title(ids[0], "First").unwrap();
    b.select_tab(ids[2]).unwrap();
    b.split_with(ids[3]).unwrap();
    b.set_split_ratio(0.4);
    let private = b.open_private_tab();
    b.navigate(private, web("https://secret.example/")).unwrap();
    b.select_tab(ids[2]).unwrap();
    b.peek(ids[2], web("https://peeked.example/")).unwrap();
    (b, ids)
}

fn read(library: &str) -> Browser {
    let b = Browser::restore(SessionFile::default(), serde_json::from_str::<LibraryFile>(library).unwrap());
    assert_eq!(b.check(), Ok(()));
    b
}

#[test]
fn holds_only_what_was_chosen_and_nothing_private() {
    let (b, ids) = busy();
    let all = b.workset("All", |_| true).unwrap();
    let saved = serde_json::to_string(&all).unwrap();
    assert_eq!(all.tabs().len(), 4);
    assert!(!saved.contains("secret") && !saved.contains("peeked") && !saved.contains("auren:"));
    let some = b.workset("Some", |id| id == ids[1]).unwrap();
    assert_eq!(some.tabs().iter().map(|t| t.url.as_str()).collect::<Vec<_>>(), ["https://b.example/"]);
    assert!(b.workset("None", |_| false).is_none());
}

#[test]
fn passwords_in_addresses_are_left_out() {
    let mut b = Browser::default();
    b.open_tab(web("https://me:pass@a.example/x@y"));
    assert_eq!(b.workset("A", |_| true).unwrap().tabs()[0].url, "https://a.example/x@y");
}

#[test]
fn opens_in_a_workspace_of_its_own_once() {
    let (mut b, ids) = busy();
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    let before = (b.active(), b.workspaces().len());
    let opened = b.open_workset(0, true).unwrap();
    assert_eq!(b.check(), Ok(()));
    assert_eq!((opened.added.len(), opened.already), (4, 0));
    assert_eq!(b.workspace().name(), "Trip");
    assert_eq!(b.workspace().tabs().len(), 4);
    assert_eq!(b.workspace().groups()[0].name(), "Reading");
    assert_eq!(b.workspace().tabs()[0].title(), "First");
    let split = b.workspace().split().unwrap();
    assert_eq!(b.tab(split.right).unwrap().location().url(), "https://d.example/");
    assert_eq!(split.ratio, 0.4);
    // Opening it again goes there.
    b.select_tab(ids[0]).unwrap();
    let again = b.open_workset(0, true).unwrap();
    assert_eq!((again.added.len(), b.workspaces().len()), (0, before.1 + 1));
    // Undoing takes back the workspace, and leaves nothing among the closed tabs.
    b.undo_open(opened);
    assert_eq!(b.check(), Ok(()));
    assert_eq!((b.active(), b.workspaces().len()), before);
    assert!(!b.can_reopen());
}

#[test]
fn opening_here_repeats_nothing_and_can_be_undone() {
    let (mut b, ids) = busy();
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    b.close_tab(ids[1]).unwrap();
    b.close_tab(ids[3]).unwrap();
    b.select_tab(ids[0]).unwrap();
    let was: Vec<String> = urls(&b).into_iter().map(str::to_owned).collect();
    let opened = b.open_workset(0, false).unwrap();
    assert_eq!(b.check(), Ok(()));
    assert_eq!((opened.added.len(), opened.already), (2, 2));
    assert_eq!(b.workspace().groups().len(), 1, "the same group is joined, not made again");
    assert_eq!(b.workspace().members(b.workspace().groups()[0].id()).count(), 2);
    assert!(b.workspace().split().is_some());
    b.undo_open(opened);
    assert_eq!(b.check(), Ok(()));
    assert_eq!(urls(&b), was);
    assert_eq!(b.active(), ids[0]);
}

#[test]
fn undoing_keeps_what_was_done_since_within_reach() {
    let (mut b, _) = busy();
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    let opened = b.open_workset(0, true).unwrap();
    b.navigate(opened.added[0].0, web("https://elsewhere.example/")).unwrap();
    b.open_tab(web("https://mine.example/"));
    b.undo_open(opened);
    assert_eq!(b.check(), Ok(()));
    assert!(b.closed_tabs().any(|(_, _, location)| location.url() == "https://elsewhere.example/"));
    assert!(b.all_tabs().any(|tab| tab.location().url() == "https://mine.example/"));
}

#[test]
fn the_last_one_used_is_offered_while_a_page_of_it_is_missing() {
    let mut b = Browser::default();
    assert_eq!(b.resumable(), None);
    for name in ["a", "b", "c"] {
        let id = b.open_tab(web(&format!("https://{name}.example/")));
        b.library.add_workset(b.workset(name, |tab| tab == id).unwrap());
    }
    assert_eq!(b.resumable(), None, "everything is open");
    let other = b.add_workspace("Other");
    b.select_workspace(other).unwrap();
    assert_eq!(b.resumable(), Some((2, 0)), "the one saved last");
    b.open_workset(0, false).unwrap();
    assert_eq!(b.resumable(), Some((2, 0)), "nothing is missing from the one opened last");
    let third = b.add_workspace("Third");
    b.select_workspace(third).unwrap();
    assert_eq!(b.resumable(), Some((0, 0)));
    b.library.rename_workset(0, "Trip");
    let b = read(&serde_json::to_string(&b.library_file()).unwrap());
    assert_eq!(b.resumable(), Some((0, 0)), "under a new name and after a restart");
}

#[test]
fn names_are_not_repeated() {
    let (mut b, _) = busy();
    let set = b.workset("Trip", |_| true).unwrap();
    for _ in 0..3 {
        b.library.add_workset(set.clone());
    }
    assert_eq!(b.library.worksets().iter().map(Workset::name).collect::<Vec<_>>(), ["Trip", "Trip 2", "Trip 3"]);
    let gone = b.library.remove_workset(1).unwrap();
    b.library.restore_workset(1, gone);
    assert_eq!(b.library.worksets()[1].name(), "Trip 2");
}

#[test]
fn survives_a_restart_and_reads_older_files() {
    let (mut b, _) = busy();
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    b.library.set_awake("a.example", true);
    let again = read(&serde_json::to_string(&b.library_file()).unwrap());
    assert_eq!(again.library.worksets(), b.library.worksets());
    assert!(again.library.is_awake("a.example"));
    // From before there were any.
    let old = read(r#"{"version": 1, "bookmarks": [{"url": "https://a.example/", "title": "A"}]}"#);
    assert!(old.library.worksets().is_empty());
    assert_eq!(old.library.bookmarks().len(), 1);
}

#[test]
fn damage_costs_only_what_is_damaged() {
    let mut b = read(
        r#"{"bookmarks": [{"url": "https://kept.example/", "title": "Kept"}], "worksets": [
            7, {"name": "No tabs"}, {"name": 3, "tabs": []},
            {"name": "", "tabs": [
                {"url": "javascript:alert(1)"}, "what", {"url": "https://one.example/", "group": 9},
                {"url": "https://two.example/", "group": 0}, {"url": "https://one.example/"}],
             "groups": [{"name": "", "accent": 200}], "split": {"left": 1, "right": 2, "ratio": 99}},
            {"name": "Split", "tabs": [{"url": "https://one.example/"}], "split": "no"}]}"#,
    );
    assert_eq!(b.library.bookmarks().len(), 1);
    let sets = b.library.worksets();
    assert_eq!(sets.iter().map(|s| (s.name(), s.tabs().len())).collect::<Vec<_>>(), [("Workset", 2), ("Split", 1)]);
    for own in [true, false] {
        for index in 0..2 {
            let opened = b.open_workset(index, own).unwrap();
            assert_eq!(b.check(), Ok(()));
            b.undo_open(opened);
            assert_eq!(b.check(), Ok(()));
        }
    }
    assert!(b.open_workset(5, true).is_none());
    for broken in [r#"{"worksets": 3}"#, r#"{"worksets": null}"#, r#"{"worksets": {"a": 1}}"#] {
        assert!(read(broken).library.worksets().is_empty());
    }
}
