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

/// The list after something was let go over each row in turn, high on it, low on it, and below it.
fn landings(cargo: impl Fn(&[TabId], GroupId) -> Cargo, folded: bool) -> Vec<[String; 3]> {
    let (mut b, t, group) = full();
    b.set_collapsed(group, folded).unwrap();
    let rows = b.workspace().rows().len();
    let drop = |row, part| {
        let mut b = b.clone();
        let cargo = cargo(&t, group);
        b.put(&cargo, b.workspace().landing(&b.workspace().rows(), &cargo, row, part)).unwrap();
        b.set_collapsed(group, false).unwrap();
        here(&b, &t).split_once("| ").unwrap().1.to_owned()
    };
    (0..=rows).map(|row| [0.1, 0.9, 1.2].map(|part| drop(row, part))).collect()
}

#[test]
fn a_tab_lands_where_the_line_was() {
    let (inside, above) = ("2 [G] 6' 3' 4' 5", "2 6 [G] 3' 4' 5");
    let (between, last, below) = ("2 [G] 3' 6' 4' 5", "2 [G] 3' 4' 6' 5", "2 [G] 3' 4' 6 5");
    let (first, end) = ("6 2 [G] 3' 4' 5", "2 [G] 3' 4' 5 6");
    let six = |t: &[TabId], _| Cargo::Tabs(vec![t[6]]);
    let open = [
        [first, above, above],
        [above, inside, inside],
        [inside, between, between],
        [between, last, below],
        [below, end, end],
        [end, end, end],
        [end, end, end],
    ];
    assert_eq!(landings(six, false), open);
    // Into a folded group over its middle, and past it at its edges.
    let folded = landings(six, true);
    assert_eq!(folded[1], [above, below, below]);
    let (mut b, t, group) = full();
    b.set_collapsed(group, true).unwrap();
    let six = Cargo::Tabs(vec![t[6]]);
    let to = |open: &[GroupId], row, part| b.workspace().landing(&b.workspace().rows_with(open), &six, row, part);
    assert_eq!(to(&[], 1, 0.5), place(&b, Section::Group(group), None));
    // Held open it takes them between its tabs, folded as it is.
    assert_eq!(to(&[group], 1, 0.6), place(&b, Section::Group(group), Some(t[3])));
    assert_eq!(to(&[group], 2, 0.6), place(&b, Section::Group(group), Some(t[4])));
}

#[test]
fn a_group_lands_beside_another_never_in_it() {
    let (mut b, t, _) = full();
    let other = b.new_group(t[6]).unwrap();
    let cargo = Cargo::Group(other);
    let to = |row, part| b.workspace().landing(&b.workspace().rows(), &cargo, row, part);
    let (above, below) = (place(&b, Section::Loose, Some(t[3])), place(&b, Section::Loose, Some(t[5])));
    assert_eq!([to(1, 0.1), to(1, 0.9), to(2, 0.4)], [above; 3], "the upper half of all of it");
    assert_eq!([to(2, 0.6), to(3, 0.1), to(3, 1.2)], [below; 3]);
    let still = here(&b, &t);
    for row in 5..8 {
        let mut b = b.clone();
        b.put(&cargo, to(row, 0.5)).unwrap();
        assert_eq!(here(&b, &t), still, "onto itself");
    }
}

#[test]
fn steps_go_in_and_out_of_groups_and_stop_at_the_ends() {
    let (mut b, t, group) = full();
    let walk = |b: &mut Browser, cargo: &Cargo, down| {
        let mut seen = Vec::new();
        while let Some(place) = b.workspace().nudge(cargo, down) {
            b.put(cargo, place).unwrap();
            seen.push(here(b, &t).split_once("| ").unwrap().1.to_owned());
            assert!(seen.len() < 20, "it never ends: {seen:?}");
        }
        seen
    };
    let six = Cargo::Tabs(vec![t[6]]);
    let up = walk(&mut b, &six, false);
    let steps = ["2 [G] 3' 4' 6 5", "2 [G] 3' 4' 6' 5", "2 [G] 3' 6' 4' 5", "2 [G] 6' 3' 4' 5"];
    assert_eq!(up[..4], steps);
    assert_eq!(up[4..], ["2 6 [G] 3' 4' 5", "6 2 [G] 3' 4' 5"]);
    let mut down = walk(&mut b, &six, true);
    assert_eq!(down.pop().unwrap(), "2 [G] 3' 4' 5 6");
    down.reverse();
    assert_eq!(down, up[..5], "and the same way back");

    let whole = Cargo::Group(group);
    assert_eq!(walk(&mut b, &whole, true), ["2 5 [G] 3' 4' 6", "2 5 6 [G] 3' 4'"]);
    assert_eq!(walk(&mut b, &whole, false).len(), 3);
    let other = b.new_group(t[5]).unwrap();
    b.rename_group(other, "H").unwrap();
    b.set_group(t[6], Some(other)).unwrap();
    assert_eq!(walk(&mut b, &whole, true), ["2 [G] 3' 4' [H] 5' 6'", "2 [H] 5' 6' [G] 3' 4'"]);
    let pin = Cargo::Tabs(vec![t[0]]);
    assert_eq!(walk(&mut b, &pin, true).len(), 1);
    assert_eq!(walk(&mut b, &pin, false).len(), 1);
}

#[test]
fn what_is_kept_as_bookmarks_is_neither_private_nor_kept_already() {
    let (mut b, t, group) = full();
    let private = b.open_private_tab();
    b.navigate(private, Location::Web("https://secret.example".into())).unwrap();
    let page = b.open_tab(Location::default());
    b.library.toggle_bookmark("https://0.example", "");
    let kept = |b: &Browser, cargo| {
        let all = b.as_bookmarks(&cargo).into_iter().map(|b| format!("{}/{}", b.folder, &b.url[8..9]));
        all.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(kept(&b, Cargo::Tabs(vec![t[5], private, page, t[0], t[2]])), "/2 /5", "in the order of the list");
    assert_eq!(kept(&b, Cargo::Group(group)), "G/3 G/4", "in a folder of that name");
    assert_eq!(kept(&b, Cargo::Tabs(vec![private])), "");
}

#[test]
fn a_page_opens_at_a_place_in_the_list() {
    let (mut b, mut t, group) = full();
    let active = b.active();
    let new = |b: &mut Browser, place, private| b.open_at(Location::Web("https://new.example".into()), place, private);
    let at = place(&b, Section::Group(group), Some(t[4]));
    let id = new(&mut b, at, true).unwrap();
    t.push(id);
    assert_eq!(here(&b, &t), "0 1 | 2 [G] 3' 7' 4' 5 6");
    assert!(b.tab(id).unwrap().private() && b.active() == active);
    let at = place(&b, Section::Pinned, Some(t[1]));
    t.push(new(&mut b, at, false).unwrap());
    assert_eq!(here(&b, &t), "0 8 1 | 2 [G] 3' 7' 4' 5 6");
    let before = b.clone();
    let work = b.add_workspace("");
    b.delete_workspace(work).unwrap();
    assert!(new(&mut b, Place { workspace: work, section: Section::Loose, before: None }, false).is_err());
    assert_eq!(b.workspaces(), before.workspaces());
}
