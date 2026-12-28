use auren_core::{
    Browser, Cargo, InternalPage, Load, Location, NotFound, Place, Section, Split, Step, TabId, Workspace,
};

fn web(url: &str) -> Location {
    Location::Web(url.to_owned())
}

#[track_caller]
fn valid(b: &Browser) {
    assert_eq!(b.check(), Ok(()));
}

fn ids(b: &Browser) -> Vec<TabId> {
    b.workspace().tabs().iter().map(|t| t.id()).collect()
}

/// A browser with `n` web tabs, the last one active.
fn with_tabs(n: usize) -> (Browser, Vec<TabId>) {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://0.example")).unwrap();
    for i in 1..n {
        b.open_tab(web(&format!("https://{i}.example")));
    }
    let tabs = ids(&b);
    (b, tabs)
}

#[test]
fn starts_with_one_blank_tab_in_one_workspace() {
    let b = Browser::default();
    valid(&b);
    assert_eq!(b.workspaces().len(), 1);
    assert_eq!(b.workspace().tabs().len(), 1);
    assert_eq!(b.active_tab().title(), "New tab");
    assert!(b.active_tab().is_blank());
    assert!(!b.can_reopen());
}

#[test]
fn opening_appends_and_activates() {
    let (mut b, tabs) = with_tabs(2);
    let new = b.open_tab(Location::default());
    assert_eq!(b.active(), new);
    assert_eq!(ids(&b), [tabs[0], tabs[1], new]);
}

#[test]
fn relative_and_indexed_selection() {
    let (mut b, t) = with_tabs(3);
    b.select_relative(1);
    assert_eq!(b.active(), t[0], "wraps forward");
    b.select_relative(-1);
    assert_eq!(b.active(), t[2], "wraps back");
    b.select_relative(-7);
    assert_eq!(b.active(), t[1]);
    b.select_index(0);
    assert_eq!(b.active(), t[0]);
    b.select_index(9);
    assert_eq!(b.active(), t[0], "past the end does nothing");
    b.select_last();
    assert_eq!(b.active(), t[2]);
}

#[test]
fn closing_the_active_tab_prefers_the_right_neighbour() {
    let (mut b, t) = with_tabs(3);
    b.select_tab(t[1]).unwrap();
    b.close_tab(t[1]).unwrap();
    assert_eq!(b.active(), t[2]);
    b.close_tab(t[2]).unwrap();
    assert_eq!(b.active(), t[0], "at the end, the left neighbour");
    valid(&b);
}

#[test]
fn closing_a_background_tab_keeps_the_active_one() {
    let (mut b, t) = with_tabs(3);
    b.close_tab(t[0]).unwrap();
    assert_eq!(b.active(), t[2]);
}

#[test]
fn closing_the_last_tab_leaves_a_fresh_one() {
    let (mut b, t) = with_tabs(1);
    b.close_tab(t[0]).unwrap();
    valid(&b);
    assert_ne!(b.active(), t[0], "ids are never reused");
    assert!(b.active_tab().is_blank());
}

#[test]
fn stale_ids_are_rejected_without_changing_state() {
    let (mut b, t) = with_tabs(2);
    b.close_tab(t[1]).unwrap();
    let before = b.clone();
    let gone = t[1];
    assert_eq!(b.select_tab(gone), Err(NotFound));
    assert_eq!(b.close_tab(gone), Err(NotFound));
    assert_eq!(b.close_others(gone), Err(NotFound));
    assert_eq!(b.close_after(gone), Err(NotFound));
    assert_eq!(b.duplicate_tab(gone), Err(NotFound));
    assert_eq!(b.set_pinned(gone, true), Err(NotFound));
    let end = Place { workspace: b.workspace().id(), section: Section::Loose, before: None };
    assert_eq!(b.put(&Cargo::Tabs(vec![gone]), end), Err(NotFound));
    assert_eq!(b.split_with(gone), Err(NotFound));
    assert_eq!(b.navigate(gone, web("https://x.example")), Err(NotFound));
    assert_eq!(b.go_back(gone), None);
    assert_eq!(b, before);
}

#[test]
fn close_others_and_close_after_spare_pinned_tabs() {
    let (mut b, t) = with_tabs(5);
    b.set_pinned(t[4], true).unwrap();
    assert_eq!(ids(&b), [t[4], t[0], t[1], t[2], t[3]]);
    b.close_after(t[1]).unwrap();
    assert_eq!(ids(&b), [t[4], t[0], t[1]]);
    b.close_others(t[1]).unwrap();
    assert_eq!(ids(&b), [t[4], t[1]]);
    assert_eq!(b.active(), t[1]);
    valid(&b);
}

#[test]
fn reopening_restores_place_title_and_pin() {
    let (mut b, t) = with_tabs(3);
    b.set_title(t[1], "Middle").unwrap();
    b.close_tab(t[1]).unwrap();
    let back = b.reopen_tab().unwrap();
    assert_eq!(ids(&b), [t[0], back, t[2]]);
    assert_eq!(b.active(), back);
    assert_eq!(b.active_tab().title(), "Middle");

    b.set_pinned(back, true).unwrap();
    b.close_tab(back).unwrap();
    let again = b.reopen_tab().unwrap();
    assert!(b.tab(again).unwrap().pinned());
    valid(&b);
    assert_eq!(b.reopen_tab(), None);
}

#[test]
fn blank_tabs_are_not_worth_reopening_and_the_list_is_bounded() {
    let mut b = Browser::default();
    b.close_tab(b.active()).unwrap();
    assert!(!b.can_reopen());
    for i in 0..Browser::MAX_CLOSED + 20 {
        let id = b.open_tab(web(&format!("https://{i}.example")));
        b.close_tab(id).unwrap();
    }
    let reopened = std::iter::from_fn(|| b.reopen_tab()).count();
    assert_eq!(reopened, Browser::MAX_CLOSED);
}

#[test]
fn background_tabs_open_beside_their_opener() {
    let (mut b, t) = with_tabs(3);
    let new = b.open_behind(t[0], web("https://new.example")).unwrap();
    assert_eq!(ids(&b), [t[0], new, t[1], t[2]]);
    assert_eq!(b.active(), t[2], "focus stays");
}

#[test]
fn titles_fall_back_to_the_address() {
    let (mut b, t) = with_tabs(1);
    assert_eq!(b.active_tab().title(), "0.example");
    b.set_title(t[0], "  Zero  ").unwrap();
    assert_eq!(b.active_tab().title(), "Zero");
    b.set_title(t[0], "   ").unwrap();
    assert_eq!(b.active_tab().title(), "0.example");
}

#[test]
fn back_and_forward_cross_between_auren_and_the_engine() {
    let mut b = Browser::default();
    let id = b.active();
    assert!(!b.active_tab().can_go_back());
    b.navigate(id, web("https://a.example")).unwrap();
    // A link inside the page: the engine's history, not Auren's.
    b.set_web_url(id, "https://a.example/two").unwrap();
    b.set_engine_history(id, true, false).unwrap();
    assert_eq!(b.go_back(id), Some(Step::Engine));
    b.set_web_url(id, "https://a.example").unwrap();
    b.set_engine_history(id, false, true).unwrap();

    assert_eq!(b.go_back(id), Some(Step::Moved));
    assert!(b.active_tab().location().is_new_tab());
    assert!(!b.active_tab().can_go_back());
    assert_eq!(b.go_back(id), None);

    assert_eq!(b.go_forward(id), Some(Step::Moved));
    assert_eq!(b.active_tab().location(), &web("https://a.example"));
    assert_eq!(b.go_forward(id), Some(Step::Engine));
}

#[test]
fn navigating_clears_the_way_forward_and_the_old_error() {
    let mut b = Browser::default();
    let id = b.active();
    b.navigate(id, Location::Internal(InternalPage::History)).unwrap();
    b.navigate(id, Location::Internal(InternalPage::Settings)).unwrap();
    b.go_back(id);
    b.set_load(id, Load::Failed("offline".into())).unwrap();
    b.navigate(id, Location::Internal(InternalPage::About)).unwrap();
    assert!(!b.active_tab().can_go_forward());
    assert_eq!(b.active_tab().load, Load::Idle);
}

#[test]
fn late_engine_events_cannot_move_a_tab_off_an_internal_page() {
    let mut b = Browser::default();
    let id = b.active();
    b.set_web_url(id, "https://late.example").unwrap();
    assert!(b.active_tab().location().is_new_tab());
    b.navigate(id, web("https://a.example")).unwrap();
    b.set_web_url(id, "javascript:alert(1)").unwrap();
    assert_eq!(b.active_tab().location(), &web("https://a.example"));
}

#[test]
fn workspaces_keep_their_own_tabs_and_selection() {
    let (mut b, t) = with_tabs(2);
    let home = b.workspace().id();
    b.select_tab(t[0]).unwrap();
    let work = b.add_workspace("  Work ");
    assert_eq!(b.workspace().id(), home, "adding does not switch");
    b.select_workspace(work).unwrap();
    assert_eq!(b.workspace().name(), "Work");
    assert_ne!(b.workspaces()[0].accent(), b.workspaces()[1].accent());
    b.open_tab(web("https://work.example"));
    b.select_workspace_relative(1);
    assert_eq!(b.active(), t[0]);
    b.select_tab(b.workspaces()[1].active()).unwrap();
    assert_eq!(b.workspace().id(), work, "selecting a tab follows it to its workspace");
    valid(&b);
}

#[test]
fn deleting_workspaces() {
    let mut b = Browser::default();
    let home = b.workspace().id();
    assert_eq!(b.delete_workspace(home), Ok(false), "never the last one");
    let work = b.add_workspace("Work");
    b.select_workspace(work).unwrap();
    b.open_tab(web("https://work.example"));
    assert_eq!(b.delete_workspace(work), Ok(true));
    assert_eq!(b.workspace().id(), home);
    assert_eq!(b.delete_workspace(work), Err(NotFound));
    let back = b.reopen_tab().unwrap();
    assert_eq!(b.tab(back).unwrap().location(), &web("https://work.example"));
    assert_eq!(b.workspace().id(), home, "reopens here once its workspace is gone");
    valid(&b);
}

#[test]
fn renaming_reordering_and_moving_tabs_between_workspaces() {
    let (mut b, t) = with_tabs(1);
    let home = b.workspace().id();
    let work = b.add_workspace("");
    assert_eq!(b.workspaces()[1].name(), "Workspace");
    b.rename_workspace(work, "Research").unwrap();
    b.rename_workspace(work, "   ").unwrap();
    assert_eq!(b.workspaces()[1].name(), "Research");
    b.move_workspace(work, 0).unwrap();
    assert_eq!(b.workspaces().iter().map(Workspace::id).collect::<Vec<_>>(), [work, home]);

    b.put(&Cargo::Tabs(vec![t[0]]), Place { workspace: work, section: Section::Loose, before: None }).unwrap();
    assert_eq!(b.workspace().id(), home);
    assert!(b.active_tab().is_blank(), "the emptied workspace gets a new tab");
    assert!(!b.can_reopen(), "a moved tab was not closed");
    assert_eq!(b.workspaces()[0].tabs().len(), 2);
    valid(&b);
}

#[test]
fn a_tab_takes_one_side_and_what_was_there_stays_open() {
    let (mut b, t) = with_tabs(4);
    let panes = |b: &Browser| b.workspace().split().map(|split| (split.left, split.right));
    b.select_tab(t[0]).unwrap();
    assert_eq!(b.split_at(t[0], true), Err(NotFound), "not beside itself");
    b.split_at(t[1], true).unwrap();
    assert_eq!((panes(&b), b.active()), (Some((t[1], t[0])), t[1]));
    let was = b.arrangement();
    b.split_at(t[2], false).unwrap();
    assert_eq!((panes(&b), b.active()), (Some((t[1], t[2])), t[2]));
    assert_eq!(b.workspace().tabs().len(), 4, "nothing is closed");
    b.rearrange(was);
    b.select_tab(t[1]).unwrap();
    assert_eq!(panes(&b), Some((t[1], t[0])));
    b.set_split_ratio(0.3);
    b.split_at(t[1], false).unwrap();
    assert_eq!(panes(&b), Some((t[0], t[1])), "they change sides");
    assert!((b.workspace().split().unwrap().ratio - 0.7).abs() < 0.001);
    b.split_at(t[1], false).unwrap();
    assert_eq!(panes(&b), Some((t[0], t[1])), "it is there already");
    valid(&b);
}

#[test]
fn split_follows_focus_and_survives_leaving() {
    let (mut b, t) = with_tabs(3);
    b.select_tab(t[0]).unwrap();
    assert_eq!(b.split_with(t[0]), Err(NotFound), "not with itself");
    b.split_with(t[1]).unwrap();
    assert_eq!(b.workspace().split(), Some(Split { left: t[0], right: t[1], ratio: 0.5 }));
    b.select_tab(t[1]).unwrap();
    assert!(b.workspace().split().is_some(), "either side keeps it");
    b.select_tab(t[2]).unwrap();
    assert!(b.workspace().split().is_none(), "another tab covers it");
    b.select_tab(t[0]).unwrap();
    b.set_split_ratio(0.01);
    assert_eq!(b.workspace().split().unwrap().ratio, Split::MIN);
    b.set_split_ratio(f32::NAN);
    assert_eq!(b.workspace().split().unwrap().ratio, Split::MIN);
}

#[test]
fn closing_one_pane_leaves_the_other_active() {
    let (mut b, t) = with_tabs(3);
    b.select_tab(t[2]).unwrap();
    b.split_with(t[0]).unwrap();
    b.close_tab(t[2]).unwrap();
    assert_eq!(b.active(), t[0]);
    assert!(b.workspace().split().is_none());
    valid(&b);
    let right = b.split_new();
    assert_eq!(b.active(), right);
    b.exit_split();
    assert_eq!(b.active(), right);
    assert!(b.tab(t[0]).is_some());
    valid(&b);
}

/// A long deterministic walk over every operation, stale ids included, with a save and restore
/// thrown in.
#[test]
fn invariants_hold_under_arbitrary_operations() {
    let mut b = Browser::default();
    let mut tabs = vec![b.active()];
    let mut gone = b.new_group(b.active()).unwrap();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    for _ in 0..30_000 {
        // xorshift64
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let n = (seed >> 16) as usize;
        let id = tabs[n % tabs.len()];
        let ws = b.workspaces()[n % b.workspaces().len()].id();
        let crowded = b.all_tabs().count() > 40;
        let some = b.workspaces().iter().flat_map(|w| w.groups()).map(|g| g.id()).nth(n % 7);
        let group = some.unwrap_or(gone);
        gone = group;
        match seed % 33 {
            0..=3 if !crowded => drop(b.open_tab(web("https://a.example"))),
            4 if !crowded => drop(b.open_behind(id, Location::default())),
            5 if !crowded => drop(b.duplicate_tab(id)),
            6 if !crowded => drop(b.split_new()),
            7 if b.workspaces().len() < 5 => drop(b.add_workspace("w")),
            8 => drop(b.select_tab(id)),
            9 | 10 => drop(b.close_tab(id)),
            11 => drop(b.close_tab(b.active())),
            12 => drop(b.set_pinned(id, n.is_multiple_of(2))),
            13 | 14 => {
                let cargo = if n.is_multiple_of(2) { Cargo::Tabs(vec![id]) } else { Cargo::Group(group) };
                if let Some(place) = b.workspace().nudge(&cargo, n.is_multiple_of(3)) {
                    b.put(&cargo, place).unwrap();
                }
            }
            15 => drop(b.reopen_tab()),
            16 if n.is_multiple_of(2) => drop(b.split_at(id, n.is_multiple_of(3))),
            16 => drop(b.split_with(id)),
            17 => b.select_relative(n as isize % 9 - 4),
            18 => drop(b.select_workspace(ws)),
            19 if n.is_multiple_of(8) => drop(b.delete_workspace(ws)),
            20 if n.is_multiple_of(8) => drop(b.close_others(id)),
            21 if n.is_multiple_of(8) => drop(b.close_after(id)),
            22 if n.is_multiple_of(32) => {
                b = Browser::restore(b.session(), b.library_file());
                tabs.clear();
            }
            23 | 24 => gone = b.new_group(id).unwrap_or(gone),
            25 => drop(b.set_group(id, some)),
            26 => {
                let cargo = if n.is_multiple_of(2) { Cargo::Tabs(vec![id]) } else { Cargo::Group(group) };
                let place = b.workspace().landing(&b.workspace().rows(), &cargo, n % 50, (n % 13) as f32 / 10.0);
                b.put(&cargo, place).ok();
            }
            27 => drop(b.set_collapsed(group, n.is_multiple_of(2))),
            28 if n.is_multiple_of(4) => drop(b.ungroup(group)),
            29 if n.is_multiple_of(4) => drop(b.close_group(group)),
            30 | 31 => {
                let was = b.arrangement();
                let before = b.clone();
                let cargo = if n.is_multiple_of(3) { Cargo::Group(group) } else { Cargo::Tabs(vec![id, b.active()]) };
                let section = [Section::Pinned, Section::Loose, Section::Group(group)][n % 7 % 3];
                let workspace = b.workspaces()[n % b.workspaces().len()].id();
                let place = Place { workspace, section, before: n.is_multiple_of(2).then_some(id) };
                if b.put(&cargo, place).is_err() {
                    assert_eq!(b, before);
                }
                valid(&b);
                if seed % 33 == 30 {
                    b.rearrange(was);
                    assert_eq!(b.workspaces(), before.workspaces());
                }
            }
            _ => drop(b.go_back(id)),
        }
        valid(&b);
        if tabs.len() > 200 {
            tabs.drain(..100);
        }
        tabs.extend(b.all_tabs().map(|t| t.id()).filter(|t| !tabs.contains(t)).collect::<Vec<_>>());
    }
}

fn strings(urls: &[&str]) -> Vec<String> {
    urls.iter().map(|url| (*url).to_owned()).collect()
}

#[test]
fn history_outlives_the_page_that_made_it() {
    let (mut b, t) = with_tabs(1);
    let url = |b: &Browser| b.tab(t[0]).unwrap().location().url().to_owned();
    b.set_web_url(t[0], "https://c.example").unwrap();
    b.set_engine_history(t[0], true, true).unwrap();
    b.set_engine_trail(t[0], strings(&["https://a.example", "https://b.example"]), strings(&["https://d.example"]))
        .unwrap();
    assert_eq!(b.go_back(t[0]), Some(Step::Engine), "a living page moves by itself");

    b.rest_tab(t[0]).unwrap();
    assert!(b.tab(t[0]).unwrap().can_go_back() && b.tab(t[0]).unwrap().can_go_forward());
    assert_eq!(b.go_back(t[0]), Some(Step::Reopened));
    assert_eq!(url(&b), "https://b.example");
    assert_eq!(b.go_forward(t[0]), Some(Step::Reopened));
    assert_eq!(b.go_forward(t[0]), Some(Step::Reopened));
    assert_eq!(url(&b), "https://d.example");
    assert_eq!(b.go_forward(t[0]), None);

    // A new page takes over at the current address and is then used.
    b.go_back(t[0]);
    b.set_engine_history(t[0], false, false).unwrap();
    b.set_engine_trail(t[0], Vec::new(), Vec::new()).unwrap();
    assert!(b.tab(t[0]).unwrap().can_go_forward(), "loading it again loses nothing");
    b.set_web_url(t[0], "https://new.example").unwrap();
    b.set_engine_history(t[0], true, false).unwrap();
    b.set_engine_trail(t[0], strings(&["https://c.example"]), Vec::new()).unwrap();
    assert!(!b.tab(t[0]).unwrap().can_go_forward(), "going somewhere new ends the old way forward");
    b.rest_tab(t[0]).unwrap();
    for expected in ["https://c.example", "https://b.example", "https://a.example"] {
        assert_eq!(b.go_back(t[0]), Some(Step::Reopened));
        assert_eq!(url(&b), expected);
    }
    valid(&b);
}

#[test]
fn a_sleeping_tab_sent_elsewhere_can_come_back() {
    let (mut b, t) = with_tabs(1);
    b.navigate(t[0], web("https://other.example")).unwrap();
    assert_eq!(b.go_back(t[0]), Some(Step::Reopened));
    assert_eq!(b.tab(t[0]).unwrap().location().url(), "https://0.example");
}
