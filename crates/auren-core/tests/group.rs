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
fn moving_between_members_joins_and_moving_away_leaves() {
    let (mut b, tabs, _) = grouped();
    b.move_tab(tabs[4], 3).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 1 4 2 3");
    b.move_tab(tabs[1], 5).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [G] 4 2 3 1");
    assert_eq!(b.tab(tabs[1]).unwrap().group(), None);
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
fn groups_move_whole_and_never_into_another() {
    let (mut b, tabs, group) = grouped();
    let other = b.new_group(tabs[3]).unwrap();
    b.rename_group(other, "H").unwrap();
    b.set_group(tabs[4], Some(other)).unwrap();
    // Between 3 and 4, which belong together.
    b.move_group(group, 3).unwrap();
    assert_eq!(list(&b, &tabs), "- 0 [H] 3 4 [G] 1 2");
    b.move_group(group, 0).unwrap();
    assert_eq!(list(&b, &tabs), "[G] 1 2 - 0 [H] 3 4");
}

#[test]
fn new_pages_from_a_grouped_tab_join_it() {
    let (mut b, tabs, group) = grouped();
    let id = b.open_behind(tabs[2], Location::Web("https://new.example".into())).unwrap();
    assert_eq!(b.tab(id).unwrap().group(), Some(group));
    b.move_to_workspace(id, b.workspace().id()).unwrap();
    let other = b.add_workspace("Other");
    b.move_to_workspace(id, other).unwrap();
    assert_eq!(b.tab(id).unwrap().group(), None);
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

/// Drags a tab to a line of the list.
fn drag(b: &mut Browser, id: TabId, row: usize) {
    let (index, group) = b.workspace().tab_place(id, row);
    b.place_tab(id, index, group).unwrap();
}

#[test]
fn a_dragged_tab_lands_where_the_pointer_is() {
    let (b, tabs, group) = grouped();
    let place = |id: TabId, row: usize| {
        let mut b = b.clone();
        drag(&mut b, id, row);
        list(&b, &tabs)
    };
    // Lines: 0 blank, 1 tab 0, 2 header, 3 tab 1, 4 tab 2, 5 tab 3, 6 tab 4.
    assert_eq!(place(tabs[4], 6), "- 0 [G] 1 2 3 4");
    assert_eq!(place(tabs[4], 5), "- 0 [G] 1 2 4 3");
    assert_eq!(place(tabs[4], 4), "- 0 [G] 1 4 2 3");
    assert_eq!(place(tabs[4], 3), "- 0 [G] 4 1 2 3");
    assert_eq!(place(tabs[4], 2), "- 0 4 [G] 1 2 3");
    assert_eq!(place(tabs[1], 4), "- 0 [G] 2 1 3 4");
    assert_eq!(place(tabs[1], 5), "- 0 [G] 2 3 1 4");
    assert_eq!(place(tabs[1], 2), "- 0 1 [G] 2 3 4");
    assert_eq!(place(tabs[1], 0), "1 - 0 [G] 2 3 4");

    let mut folded = b.clone();
    folded.set_collapsed(group, true).unwrap();
    drag(&mut folded, tabs[0], 2);
    folded.set_collapsed(group, false).unwrap();
    assert_eq!(list(&folded, &tabs), "- [G] 1 2 0 3 4", "a folded group is passed whole");
}

#[test]
fn a_tab_can_leave_a_group_at_the_end_of_the_list() {
    let mut b = Browser::default();
    let tabs = open(&mut b, 2);
    let group = b.new_group(tabs[0]).unwrap();
    b.rename_group(group, "G").unwrap();
    b.set_group(tabs[1], Some(group)).unwrap();
    drag(&mut b, tabs[1], 3);
    assert_eq!(b.tab(tabs[1]).unwrap().group(), Some(group));
    drag(&mut b, tabs[1], 4);
    assert_eq!(b.tab(tabs[1]).unwrap().group(), None);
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
    b.undo_close(2);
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
    b.undo_close(4);
    assert_eq!(titles(&b), before.replace("auren://newtab ", ""), "a blank tab is not missed");
    assert_eq!(b.active(), tabs[4]);
}

#[test]
fn a_tab_goes_back_to_its_group_wherever_that_is_now() {
    let (mut b, tabs, group) = grouped();
    b.close_tab(tabs[1]).unwrap();
    b.move_group(group, 9).unwrap();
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
