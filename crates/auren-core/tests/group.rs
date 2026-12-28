use auren_core::{Browser, Cargo, GroupId, Location, Place, Row, Section, TabId};

fn open(b: &mut Browser, n: usize) -> Vec<TabId> {
    (0..n).map(|i| b.open_tab(Location::Web(format!("https://{i}.example")))).collect()
}

/// The list as text: `[Name]` for a header, a tab's number otherwise.
fn list(b: &Browser, tabs: &[TabId]) -> String {
    let rows = b.workspace().rows();
    let shown = rows.iter().map(|row| match row {
        Row::Group(group) => format!("[{}]", group.name()),
        Row::Tab(tab) => tabs.iter().position(|id| *id == tab.id()).map_or("-".to_owned(), |i| i.to_string()),
    });
    b.check().unwrap();
    shown.collect::<Vec<_>>().join(" ")
}

fn grouped() -> (Browser, Vec<TabId>, GroupId) {
    let mut b = Browser::default();
    let tabs = open(&mut b, 5);
    let group = b.new_group(tabs[1]).unwrap();
    b.rename_group(group, "G").unwrap();
    b.set_group(tabs[2], Some(group)).unwrap();
    (b, tabs, group)
}

#[test]
fn tabs_join_and_leave_a_group() {
    let (mut b, tabs, group) = grouped();
    assert_eq!(list(&b, &tabs), "- 0 [G] 1 2 3 4");
    b.set_group(tabs[4], Some(group)).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 1 2 4 3");
    b.set_group(tabs[1], None).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 2 4 1 3");
    b.set_pinned(tabs[2], true).unwrap();
    b.close_tab(tabs[4]).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 1 3", "a group ends with its last tab");
    assert!(b.set_group(tabs[0], Some(group)).is_err());
}

#[test]
fn a_folded_group_still_shows_the_active_tab() {
    let (mut b, tabs, group) = grouped();
    b.set_collapsed(group, true).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 3 4");
    b.select_tab(tabs[2]).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 2 3 4");
}

#[test]
fn new_pages_from_a_grouped_tab_join_it() {
    let (mut b, tabs, group) = grouped();
    let id = b.open_behind(tabs[2], Location::Web("https://new.example".into())).unwrap();
    assert_eq!(b.tab(id).unwrap().group(), Some(group));
}

#[test]
fn closing_and_dissolving() {
    let (mut b, tabs, group) = grouped();
    let mut c = b.clone();
    b.close_group(group).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 3 4");
    c.ungroup(group).unwrap();
    assert_eq!(list(&c, &tabs), "- 0 1 2 3 4");
}

#[test]
fn groups_survive_a_restart() {
    let (mut b, _, group) = grouped();
    b.set_group_accent(group, 3).unwrap();
    b.set_collapsed(group, true).unwrap();
    let file = serde_json::to_string(&b.session()).unwrap();
    let r = Browser::restore(serde_json::from_str(&file).unwrap(), b.library_file());
    r.check().unwrap();
    let g = &r.workspace().groups()[0];
    assert_eq!((g.name(), g.accent(), g.collapsed()), ("G", 3, true));
    assert_eq!(r.workspace().members(g.id()).count(), 2);
}

/// The list with titles for tabs, which come back under other ids.
fn titles(b: &Browser) -> String {
    b.check().unwrap();
    let rows = b.workspace().rows();
    let shown = rows.iter().map(|row| match row {
        Row::Group(group) => format!("[{}]", group.name()),
        Row::Tab(tab) => tab.location().url().trim_start_matches("https://").replace(".example", ""),
    });
    shown.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_closed_group_comes_back_whole() {
    let (mut b, tabs, group) = grouped();
    b.set_group_accent(group, 3).unwrap();
    b.select_tab(tabs[2]).unwrap();
    let before = titles(&b);
    b.close_group(group).unwrap();
    assert_eq!(titles(&b), before.replace("[G] 1 2 ", ""));
    b.undo_close(&b.closed_ids());
    assert_eq!(titles(&b), before);
    assert_eq!(b.active_tab().location().url(), "https://2.example", "the tab that was in use is again");
    let [back] = b.workspace().groups() else { panic!("one group") };
    assert_eq!((back.name(), back.accent(), back.collapsed()), ("G", 3, false));
}

#[test]
fn closing_others_is_undone_across_groups_and_leaves_the_tab_in_use() {
    let (mut b, tabs, _) = grouped();
    b.select_tab(tabs[4]).unwrap();
    let before = titles(&b);
    b.close_others(tabs[4]).unwrap();
    b.undo_close(&b.closed_ids());
    assert_eq!(titles(&b), before.replace("auren://newtab ", ""), "a blank tab is not missed");
    assert_eq!(b.active(), tabs[4]);
}

#[test]
fn taking_back_a_closing_brings_those_tabs_and_no_others() {
    let (mut b, tabs, group) = grouped();
    b.close_tab(tabs[0]).unwrap();
    let before = b.closed_ids();
    b.close_group(group).unwrap();
    let gone: Vec<TabId> = b.closed_ids().into_iter().filter(|id| !before.contains(id)).collect();
    assert_eq!(gone.len(), 2);
    // One is closed after them, and one of them is brought back by hand.
    b.close_tab(tabs[3]).unwrap();
    b.reopen(2).unwrap();
    b.undo_close(&gone);
    let shown = titles(&b);
    assert!(shown.contains("[G] 1 2"), "{shown}");
    assert!(!shown.contains('0') && !shown.contains('3'), "the others stay closed: {shown}");
    b.undo_close(&gone);
    assert_eq!(titles(&b), shown, "once");
}

#[test]
fn a_tab_goes_back_to_its_group_wherever_that_is_now() {
    let (mut b, tabs, group) = grouped();
    b.close_tab(tabs[1]).unwrap();
    let end = Place { workspace: b.workspace().id(), section: Section::Loose, before: None };
    b.put(&Cargo::Group(group), end).unwrap();
    b.reopen_tab().unwrap();
    assert!(titles(&b).ends_with("0 3 4 [G] 1 2"), "{}", titles(&b));

    let (mut b, tabs, group) = grouped();
    b.close_tab(tabs[1]).unwrap();
    let work = b.add_workspace("Work");
    b.put(&Cargo::Group(group), Place { workspace: work, section: Section::Loose, before: None }).unwrap();
    b.reopen_tab().unwrap();
    assert_eq!((b.workspace().id(), titles(&b)), (work, "auren://newtab [G] 2 1".to_owned()), "in another workspace");

    // Its group is gone, and another lies around its old place.
    let (mut b, tabs, group) = grouped();
    b.set_group(tabs[2], None).unwrap();
    b.close_group(group).unwrap();
    let other = b.new_group(tabs[0]).unwrap();
    b.set_group(tabs[2], Some(other)).unwrap();
    b.reopen_tab().unwrap();
    assert!(titles(&b).ends_with("[New group] 0 2 [G] 1 3 4"), "{}", titles(&b));
}

#[test]
fn tabs_of_one_site_are_gathered_and_let_go_again() {
    let mut b = Browser::default();
    let urls = ["https://a.example/1", "https://b.example/", "https://www.a.example/2", "https://a.example/3"];
    let tabs: Vec<TabId> = urls.iter().map(|url| b.open_tab(Location::Web((*url).to_owned()))).collect();
    let again = b.open_tab(Location::Web(urls[0].to_owned()));
    b.select_tab(tabs[1]).unwrap();
    assert_eq!(b.duplicates(), [again]);
    assert_eq!(b.related(), [("a.example".to_owned(), vec![tabs[0], tabs[2], tabs[3]])], "not one that is open twice");
    b.close_tab(again).unwrap();
    let was = b.arrangement();
    b.gather("a.example", &[tabs[0], tabs[2], tabs[3]]);
    assert_eq!(list(&b, &tabs), "- [a.example] 0 2 3 1");
    assert!(b.related().is_empty());
    b.rearrange(was);
    b.undo_close(&[again]);
    assert_eq!(list(&b, &tabs), "- 0 1 2 3 -", "both steps are taken back");
}

#[test]
fn a_tab_is_gathered_into_the_group_its_site_has() {
    let mut b = Browser::default();
    let tabs = [1, 2].map(|i| b.open_tab(Location::Web(format!("https://a.example/{i}"))));
    assert!(b.related().is_empty(), "two are not worth a group");
    b.gather("a.example", &tabs[..1]);
    assert_eq!(b.related(), [("a.example".to_owned(), vec![tabs[1]])]);
    b.gather("a.example", &tabs[1..]);
    assert_eq!(list(&b, &tabs), "- [a.example] 0 1");
    assert_eq!(b.workspace().groups().len(), 1);
}
