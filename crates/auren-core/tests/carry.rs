use auren_core::{Browser, Cargo, GroupId, Location, Place, Row, Section, TabId, WorkspaceId};

/// Pinned 0 and 1, loose 2, a group G of 3 and 4, loose 5 and 6.
fn full() -> (Browser, Vec<TabId>, GroupId) {
    let mut b = Browser::default();
    let blank = b.active();
    let tabs: Vec<TabId> = (0..7).map(|i| b.open_tab(Location::Web(format!("https://{i}.example")))).collect();
    b.close_tab(blank).unwrap();
    for id in &tabs[..2] {
        b.set_pinned(*id, true).unwrap();
    }
    let group = b.new_group(tabs[3]).unwrap();
    b.rename_group(group, "G").unwrap();
    b.set_group(tabs[4], Some(group)).unwrap();
    (b, tabs, group)
}

/// A workspace as text: pinned tabs, a bar, and then the list.
fn show(b: &Browser, tabs: &[TabId], workspace: WorkspaceId) -> String {
    b.check().unwrap();
    let w = b.workspaces().iter().find(|w| w.id() == workspace).unwrap();
    let name = |id: TabId| tabs.iter().position(|tab| *tab == id).map_or("-".to_owned(), |i| i.to_string());
    let pinned = w.tabs().iter().filter(|tab| tab.pinned()).map(|tab| name(tab.id()));
    let rows = w.rows().into_iter().map(|row| match row {
        Row::Group(group) => format!("[{}]", group.name()),
        Row::Tab(tab) => format!("{}{}", name(tab.id()), if tab.group().is_some() { "'" } else { "" }),
    });
    pinned.chain(["|".to_owned()]).chain(rows).collect::<Vec<_>>().join(" ")
}

fn here(b: &Browser, tabs: &[TabId]) -> String {
    show(b, tabs, b.workspace().id())
}

fn place(b: &Browser, section: Section, before: Option<TabId>) -> Place {
    Place { workspace: b.workspace().id(), section, before }
}

#[test]
fn tabs_move_together_in_their_order() {
    let (mut b, t, group) = full();
    assert_eq!(here(&b, &t), "0 1 | 2 [G] 3' 4' 5 6");
    // Named in another order than listed, from a group, the pinned ones and the list.
    let several = Cargo::Tabs(vec![t[6], t[3], t[1]]);
    b.put(&several, place(&b, Section::Loose, Some(t[2]))).unwrap();
    assert_eq!(here(&b, &t), "0 | 1 3 6 2 [G] 4' 5");
    b.put(&several, place(&b, Section::Group(group), Some(t[4]))).unwrap();
    assert_eq!(here(&b, &t), "0 | 2 [G] 1' 3' 6' 4' 5");
    b.put(&several, place(&b, Section::Pinned, Some(t[0]))).unwrap();
    assert_eq!(here(&b, &t), "1 3 6 0 | 2 [G] 4' 5");
    b.put(&several, place(&b, Section::Loose, None)).unwrap();
    assert_eq!(here(&b, &t), "0 | 2 [G] 4' 5 1 3 6");
}

#[test]
fn a_move_downwards_or_into_itself_lands_where_it_was_meant() {
    let (mut b, t, group) = full();
    b.put(&Cargo::Tabs(vec![t[2]]), place(&b, Section::Loose, Some(t[6]))).unwrap();
    assert_eq!(here(&b, &t), "0 1 | [G] 3' 4' 5 2 6");
    let still = here(&b, &t);
    b.put(&Cargo::Tabs(vec![t[2]]), place(&b, Section::Loose, Some(t[2]))).unwrap();
    b.put(&Cargo::Tabs(vec![t[5], t[2]]), place(&b, Section::Loose, Some(t[5]))).unwrap();
    b.put(&Cargo::Group(group), place(&b, Section::Loose, Some(t[3]))).unwrap();
    b.put(&Cargo::Tabs(vec![t[3], t[4]]), place(&b, Section::Group(group), None)).unwrap();
    assert_eq!(here(&b, &t), still);
}

#[test]
fn a_group_moves_whole_and_joins_nothing() {
    let (mut b, t, group) = full();
    b.set_collapsed(group, true).unwrap();
    let other = b.new_group(t[6]).unwrap();
    b.rename_group(other, "H").unwrap();
    b.put(&Cargo::Group(group), place(&b, Section::Loose, None)).unwrap();
    assert_eq!(here(&b, &t), "0 1 | 2 5 [H] 6' [G]");
    let before = b.clone();
    for section in [Section::Pinned, Section::Group(other)] {
        assert!(b.put(&Cargo::Group(group), place(&b, section, None)).is_err());
    }
    assert_eq!(b, before, "what is refused changes nothing");
    // In front of a tab inside another group is in front of that group, or behind it, but never in it.
    b.put(&Cargo::Group(group), place(&b, Section::Loose, Some(t[6]))).unwrap();
    assert_eq!(here(&b, &t), "0 1 | 2 5 [G] [H] 6'");
}

#[test]
fn what_is_gone_stops_the_whole_move() {
    let (mut b, t, group) = full();
    b.close_tab(t[5]).unwrap();
    let before = b.clone();
    let loose = |before| Place { workspace: b.workspace().id(), section: Section::Loose, before };
    let (gone, fine) = (loose(Some(t[5])), loose(None));
    let ungrouped = Place { section: Section::Group(group), ..fine };
    assert!(b.put(&Cargo::Tabs(vec![t[2], t[5]]), fine).is_err());
    assert!(b.put(&Cargo::Tabs(vec![t[2]]), gone).is_err());
    assert!(b.put(&Cargo::Tabs(Vec::new()), fine).is_err());
    assert_eq!(b, before);
    b.ungroup(group).unwrap();
    assert!(b.put(&Cargo::Tabs(vec![t[2]]), ungrouped).is_err());
}

#[test]
fn a_move_to_another_workspace_can_be_taken_back() {
    let (mut b, t, group) = full();
    let home = b.workspace().id();
    b.select_tab(t[4]).unwrap();
    b.split_with(t[5]).unwrap();
    let work = b.add_workspace("Work");
    b.select_workspace(home).unwrap();
    let was = b.clone();

    let there = Place { workspace: work, section: Section::Loose, before: None };
    b.put(&Cargo::Group(group), there).unwrap();
    assert_eq!(here(&b, &t), "0 1 | 2 5 6");
    assert_eq!(show(&b, &t, work), "| - [G] 3' 4'");
    assert_eq!(b.active(), t[5], "the other pane stays");
    b.rearrange(was.arrangement());
    assert_eq!(b, was, "the group, the split and the tab in use are back");

    // What was done since is not part of the move.
    b.put(&Cargo::Group(group), Place { workspace: home, section: Section::Loose, before: Some(t[2]) }).unwrap();
    b.rename_group(group, "New").unwrap();
    b.select_tab(t[6]).unwrap();
    b.rearrange(was.arrangement());
    assert_eq!(here(&b, &t), "0 1 | 2 [New] 3' 4' 5 6");
    assert_eq!(b.active(), t[6]);
    b.rename_group(group, "G").unwrap();

    // All of them, which leaves a blank tab behind until they return.
    b.put(&Cargo::Tabs(t.clone()), Place { section: Section::Pinned, ..there }).unwrap();
    assert_eq!(here(&b, &t), "| -");
    let opened = b.open_tab(Location::Web("https://since.example".into()));
    b.close_tab(t[6]).unwrap();
    b.rearrange(was.arrangement());
    assert_eq!(here(&b, &t), "0 1 | 2 [G] 3' 4' 5 -", "closed since and opened since are left as they are");
    assert!(b.tab(opened).is_some() && b.tab(t[6]).is_none());
}
