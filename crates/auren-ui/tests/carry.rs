//! Moving tabs and groups to another place: with the pointer, the keyboard and menus.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use auren_core::{Browser, Cargo, Place, Section, SidebarMode, TabId};
use auren_ui::{CarriedLink, Command, Shell};
use common::*;
use rune::{Key, Mods, Runtime, TouchPhase};

/// The tabs of the workspace in view by their numbers, with a bar after the pinned ones and a mark on grouped ones.
fn order(rt: &Runtime<Shell>, tabs: &[TabId]) -> String {
    rt.state.browser().check().unwrap();
    let name = |id: TabId| tabs.iter().position(|tab| *tab == id).map_or("-".to_owned(), |i| i.to_string());
    let shown = |tab: &auren_core::Tab| name(tab.id()) + if tab.group().is_some() { "'" } else { "" };
    let (pinned, rest): (Vec<_>, Vec<_>) = rt.state.browser().workspace().tabs().iter().partition(|tab| tab.pinned());
    let parts = [pinned, rest].map(|part| part.into_iter().map(shown).collect::<Vec<_>>().join(" "));
    parts.join(" | ").trim().to_owned()
}

fn tab(id: TabId) -> String {
    format!("tab-{}", id.get())
}

/// Takes hold of something and carries it to a place beside another, `by` points below its middle.
fn carry(rt: &mut Runtime<Shell>, what: &str, to: &str, by: f32) {
    let (x, y) = rt.find(what).unwrap_or_else(|| panic!("no {what}"));
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 6.0);
    rt.frame(FRAME);
    over(rt, to, by);
}

fn over(rt: &mut Runtime<Shell>, to: &str, by: f32) {
    let (x, y) = rt.find(to).unwrap_or_else(|| panic!("no {to}"));
    rt.pointer_move(x, y + by);
    rt.frame(FRAME);
    rt.frame(FRAME);
}

fn let_go(rt: &mut Runtime<Shell>, to: &str, by: f32) {
    let (x, y) = rt.find(to).unwrap_or_else(|| panic!("no {to}"));
    rt.pointer_up(x, y + by);
    rt.frame(FRAME);
    rest(rt);
}

#[test]
fn nothing_moves_until_it_is_let_go() {
    let (mut rt, t) = with_tabs(5);
    drive(&mut rt, Command::NewGroup(t[1]));
    plain(&mut rt, Key::Escape);
    let group = rt.state.browser().tab(t[1]).unwrap().group();
    drive(&mut rt, Command::SetGroup(t[2], group));
    let before = rt.state.browser().clone();
    assert_eq!(order(&rt, &t), "| 0 1' 2' 3 4");

    carry(&mut rt, &tab(t[4]), &tab(t[1]), 9.0);
    assert!(rt.find("carry-line").is_some(), "line");
    assert!(rt.app_drag_preview_rect().is_some(), "card");
    assert_eq!(*rt.state.browser(), before);
    over(&mut rt, &tab(t[0]), -9.0);
    assert_eq!(*rt.state.browser(), before);
    plain(&mut rt, Key::Escape);
    rt.pointer_up(60.0, 300.0);
    rest(&mut rt);
    assert_eq!(*rt.state.browser(), before, "Escape gives it up");
    assert!(rt.find("carry-line").is_none() && rt.app_drag_preview_rect().is_none());

    carry(&mut rt, &tab(t[4]), &tab(t[1]), 9.0);
    rt.window_focus(false);
    rt.frame(FRAME);
    let_go(&mut rt, &tab(t[1]), 9.0);
    assert_eq!(*rt.state.browser(), before, "so does another window in front");
    rt.window_focus(true);

    carry(&mut rt, &tab(t[4]), &tab(t[1]), 9.0);
    let_go(&mut rt, &tab(t[1]), 9.0);
    assert_eq!(order(&rt, &t), "| 0 1' 4' 2' 3");
    assert!(rt.find("carry-line").is_none());
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), "| 0 1' 2' 3 4");
}

#[test]
fn chosen_tabs_are_carried_together_wherever_they_are() {
    let (mut rt, t) = with_tabs(6);
    drive(&mut rt, Command::SetPinned(t[5], true));
    drive(&mut rt, Command::SelectTab(t[5]));
    for id in [t[3], t[0]] {
        drive(&mut rt, Command::ChooseTab(id));
    }
    assert_eq!(order(&rt, &t), "5 | 0 1 2 3 4");
    carry(&mut rt, &tab(t[3]), &tab(t[2]), -9.0);
    let_go(&mut rt, &tab(t[2]), -9.0);
    assert_eq!(order(&rt, &t), "| 1 5 0 3 2 4", "pinned and not, in the order they were listed");
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), "5 | 0 1 2 3 4");
    // Another one is carried alone.
    carry(&mut rt, &tab(t[4]), &tab(t[1]), -9.0);
    let_go(&mut rt, &tab(t[1]), -9.0);
    assert_eq!(order(&rt, &t), "5 | 0 4 1 2 3");
    // Onto the pinned ones.
    carry(&mut rt, &tab(t[2]), &tab(t[5]), 0.0);
    let_go(&mut rt, &tab(t[5]), 0.0);
    assert_eq!(order(&rt, &t), "5 2 | 0 4 1 3");
}

#[test]
fn a_tab_that_closes_on_the_way_moves_nothing() {
    let (mut rt, t) = with_tabs(4);
    drive(&mut rt, Command::ChooseTab(t[0]));
    carry(&mut rt, &tab(t[0]), &tab(t[1]), 9.0);
    let gone = t[3];
    rt.update(move |s, tx| s.run(Command::CloseTab(gone), tx));
    rt.frame(FRAME);
    let_go(&mut rt, &tab(t[1]), 9.0);
    assert_eq!(order(&rt, &t), "| 0 1 2");
}

#[test]
fn a_group_is_carried_whole_and_a_folded_one_takes_tabs_in() {
    let (mut rt, t) = with_tabs(5);
    drive(&mut rt, Command::NewGroup(t[1]));
    plain(&mut rt, Key::Escape);
    let id = rt.state.browser().tab(t[1]).unwrap().group().unwrap();
    let group = format!("group-{}", id.get());
    carry(&mut rt, &group, &tab(t[3]), 9.0);
    let_go(&mut rt, &tab(t[3]), 9.0);
    assert_eq!(order(&rt, &t), "| 0 2 3 1' 4");
    assert!(!rt.state.browser().workspace().group(id).unwrap().collapsed(), "it was carried, not pressed");
    drive(&mut rt, Command::SetCollapsed(id, true));
    carry(&mut rt, &tab(t[0]), &group, 0.0);
    assert!(rt.find("carry-line").is_none(), "the group itself is lit");
    let_go(&mut rt, &group, 0.0);
    assert_eq!(order(&rt, &t), "| 2 3 1' 0' 4");
}

#[test]
fn a_folded_group_opens_for_what_is_held_over_it_and_folds_again() {
    let (mut rt, t) = with_tabs(6);
    drive(&mut rt, Command::NewGroup(t[1]));
    plain(&mut rt, Key::Escape);
    let id = rt.state.browser().tab(t[1]).unwrap().group().unwrap();
    for other in &t[2..4] {
        drive(&mut rt, Command::SetGroup(*other, Some(id)));
    }
    drive(&mut rt, Command::SetCollapsed(id, true));
    let group = format!("group-{}", id.get());
    let before = rt.state.browser().clone();

    carry(&mut rt, &tab(t[5]), &group, 0.0);
    moment(&mut rt, 0.3);
    assert!(rt.find(&tab(t[2])).is_none(), "passing over it is not enough");
    moment(&mut rt, 0.5);
    assert!(rt.find(&tab(t[2])).is_some());
    assert_eq!(*rt.state.browser(), before, "that is only how it is shown");
    over(&mut rt, &tab(t[2]), 9.0);
    plain(&mut rt, Key::Escape);
    rest(&mut rt);
    assert!(rt.find(&tab(t[2])).is_none(), "given up, it folds");
    rt.pointer_up(60.0, 300.0);
    rt.frame(FRAME);

    carry(&mut rt, &tab(t[5]), &group, 0.0);
    moment(&mut rt, 0.8);
    over(&mut rt, &tab(t[2]), 9.0);
    let_go(&mut rt, &tab(t[2]), 9.0);
    assert_eq!(order(&rt, &t), "| 0 1' 2' 5' 3' 4");
    assert!(rt.state.browser().workspace().group(id).unwrap().collapsed());

    // Below the list is its end.
    let (x, _) = rt.find(&tab(t[0])).unwrap();
    carry(&mut rt, &tab(t[0]), "below-list", 0.0);
    rest(&mut rt);
    let edge = |key: &str| rt.presented(key).map(|(rect, _)| rect[1] + rect[3]).unwrap();
    let list = format!("tabs-{}", rt.state.browser().workspace().id().get());
    assert!(edge("carry-mark") <= edge(&list), "the line is in the part that shows");
    let (_, y) = rt.find("below-list").unwrap();
    rt.pointer_up(x, y);
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(order(&rt, &t), "| 1' 2' 5' 3' 4 0");
}

#[test]
fn held_at_the_edge_the_list_scrolls_and_the_line_with_it() {
    let (mut rt, t) = with_tabs(60);
    // The tools below the list make room for the shelf while something is carried.
    let foot = |rt: &Runtime<Shell>| rt.find("Settings").or(rt.find("carry-shelf"));
    // Rows far out of sight are not even built.
    let shown = |rt: &Runtime<Shell>, id| rt.find(&tab(id)).is_some_and(|(_, y)| y < foot(rt).unwrap().1 - 24.0);
    let lowest = |rt: &Runtime<Shell>| t.iter().rposition(|id| shown(rt, *id)).unwrap();
    drive(&mut rt, Command::SelectTab(t[0]));
    rest(&mut rt);
    let first = lowest(&rt);
    assert!(first < 50, "more than fit");
    carry(&mut rt, &tab(t[0]), &tab(t[first]), 2.0);
    moment(&mut rt, 6.0);
    assert_eq!(lowest(&rt), 59, "with the pointer at rest, from {first}");
    let (x, y) = rt.find(&tab(t[59])).unwrap();
    rt.pointer_move(x, y + 9.0);
    rt.frame(FRAME);
    rt.pointer_up(x, y + 9.0);
    rt.frame(FRAME);
    rest(&mut rt);
    let last = rt.state.browser().workspace().tabs().last().unwrap().id();
    assert_eq!(last, t[0], "a place that was out of sight");
}

#[test]
fn a_list_that_fits_does_not_scroll_under_what_is_carried() {
    let (mut rt, t) = with_tabs(5);
    let height = |rt: &Runtime<Shell>| rt.find(&tab(t[1])).unwrap().1;
    let before = height(&rt);
    carry(&mut rt, &tab(t[0]), &tab(t[4]), 16.0);
    moment(&mut rt, 1.0);
    assert_eq!(height(&rt), before);
    plain(&mut rt, Key::Escape);
    rt.pointer_up(60.0, 300.0);
    rest(&mut rt);
}

#[test]
fn the_keyboard_moves_what_the_pointer_can() {
    let (mut rt, t) = with_tabs(4);
    drive(&mut rt, Command::NewGroup(t[1]));
    plain(&mut rt, Key::Escape);
    drive(&mut rt, Command::SetPinned(t[0], true));
    drive(&mut rt, Command::SetPinned(t[3], true));
    assert_eq!(order(&rt, &t), "0 3 | 1' 2");
    let step = |rt: &mut Runtime<Shell>, what: &str, key| {
        focus(rt, what);
        press(rt, key, Mods { alt: true, shift: true, ..Mods::NONE });
        assert_eq!(rt.presented_focus_key(), Some(what), "it keeps the keyboard");
        order(rt, &t)
    };
    assert_eq!(step(&mut rt, &tab(t[0]), Key::Right), "3 0 | 1' 2");
    let group = format!("group-{}", rt.state.browser().tab(t[1]).unwrap().group().unwrap().get());
    assert_eq!(step(&mut rt, &group, Key::Down), "3 0 | 2 1'");
    assert_eq!(step(&mut rt, &tab(t[2]), Key::Down), "3 0 | 2' 1'");
    press(&mut rt, Key::Text("z".into()), Mods { cmd: true, ..Mods::NONE });
    assert_eq!(order(&rt, &t), "3 0 | 2 1'");
}

#[test]
fn a_finger_carries_a_tab_once_it_has_rested_on_it() {
    let (mut rt, t) = with_tabs(40);
    drive(&mut rt, Command::SelectTab(t[0]));
    moment(&mut rt, 1.0);
    let (x, y) = rt.find(&tab(t[4])).unwrap();
    let (_, to) = rt.find(&tab(t[1])).unwrap();
    let first = |rt: &Runtime<Shell>| order(rt, &t).split(' ').skip(1).take(6).collect::<Vec<_>>().join(" ");
    let finger = |rt: &mut Runtime<Shell>, phase, y, at| {
        rt.touch(7, phase, x, y, at);
        rt.frame(FRAME);
    };
    // A swipe is for the list.
    finger(&mut rt, TouchPhase::Started, y, 1.0);
    finger(&mut rt, TouchPhase::Moved, to, 1.05);
    assert!(rt.find("carry-line").is_none());
    finger(&mut rt, TouchPhase::Ended, to, 1.1);
    moment(&mut rt, 2.0);
    assert!(rt.find(&tab(t[4])).is_none_or(|(_, now)| now < y - 40.0), "which it scrolls");
    assert_eq!(first(&rt), "0 1 2 3 4 5");
    drive(&mut rt, Command::SelectTab(t[1]));
    drive(&mut rt, Command::SelectTab(t[0]));
    moment(&mut rt, 1.0);

    let y = rt.find(&tab(t[4])).unwrap().1;
    let to = rt.find(&tab(t[1])).unwrap().1;
    finger(&mut rt, TouchPhase::Started, y, 6.0);
    moment(&mut rt, 0.7);
    finger(&mut rt, TouchPhase::Moved, y - 20.0, 6.8);
    finger(&mut rt, TouchPhase::Moved, to - 9.0, 6.9);
    assert!(rt.find("carry-line").is_some());
    finger(&mut rt, TouchPhase::Ended, to - 9.0, 7.0);
    moment(&mut rt, 0.5);
    assert_eq!(first(&rt), "0 4 1 2 3 5");

    // Resting on it without going anywhere asks for its menu, as before.
    let (_, y) = rt.find(&tab(t[2])).unwrap();
    finger(&mut rt, TouchPhase::Started, y, 9.0);
    moment(&mut rt, 0.7);
    finger(&mut rt, TouchPhase::Ended, y, 9.8);
    moment(&mut rt, 0.5);
    assert!(rt.find("menu").is_some());
    assert_eq!(first(&rt), "0 4 1 2 3 5");
}

#[test]
fn a_workspace_shows_what_is_in_it_to_what_is_held_over_it() {
    let (mut rt, t) = with_tabs(4);
    let home = rt.state.browser().workspace().id();
    drive(&mut rt, Command::NewWorkspace);
    let (work, there) = (rt.state.browser().workspace().id(), rt.state.browser().active());
    drive(&mut rt, Command::SelectWorkspace(home));
    drive(&mut rt, Command::SelectTab(t[0]));
    let before = rt.state.browser().clone();
    let chip = format!("carry-workspace-{}", work.get());
    let height = rt.find(&tab(t[0])).unwrap().1;

    assert!(rt.find(&chip).is_none(), "only while something is carried");
    carry(&mut rt, &tab(t[2]), &tab(t[0]), 9.0);
    over(&mut rt, &chip, 0.0);
    assert_eq!(rt.find(&tab(t[0])).unwrap().1, height, "the list stays where it is");
    moment(&mut rt, 0.3);
    assert!(rt.find(&tab(there)).is_none(), "passing over it is not enough");
    moment(&mut rt, 0.5);
    assert!(rt.find(&tab(there)).is_some() && rt.find(&tab(t[0])).is_none());
    assert_eq!(*rt.state.browser(), before, "the page and the workspace in use stay");
    plain(&mut rt, Key::Escape);
    rest(&mut rt);
    assert!(rt.find(&tab(t[0])).is_some() && rt.find(&tab(there)).is_none(), "given up, it is as it was");
    assert_eq!(*rt.state.browser(), before);
    rt.pointer_up(60.0, 300.0);
    rt.frame(FRAME);

    // Let go at once it goes there alone.
    carry(&mut rt, &tab(t[2]), &tab(t[0]), 9.0);
    over(&mut rt, &chip, 0.0);
    let_go(&mut rt, &chip, 0.0);
    assert_eq!(order(&rt, &t), "| 0 1 3");
    assert_eq!(rt.state.browser().active(), t[0]);
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), "| 0 1 2 3");

    // Let go between the tabs there, one goes along with it.
    carry(&mut rt, &tab(t[2]), &tab(t[0]), 9.0);
    over(&mut rt, &chip, 0.0);
    moment(&mut rt, 0.8);
    over(&mut rt, &tab(there), -9.0);
    let_go(&mut rt, &tab(there), -9.0);
    assert_eq!((rt.state.browser().workspace().id(), order(&rt, &t)), (work, "| 2 -".to_owned()));
    drive(&mut rt, Command::Undo);
    assert_eq!((rt.state.browser().active(), order(&rt, &t)), (t[0], "| 0 1 2 3".to_owned()));
}

#[test]
fn compact_offers_the_workspaces_beside_the_rail() {
    let (mut rt, t) = with_tabs(3);
    let home = rt.state.browser().workspace().id();
    drive(&mut rt, Command::NewWorkspace);
    let work = rt.state.browser().workspace().id();
    drive(&mut rt, Command::SelectWorkspace(home));
    drive(&mut rt, Command::SetSidebar(SidebarMode::Compact));
    let chip = format!("carry-workspace-{}", work.get());
    carry(&mut rt, &tab(t[1]), &tab(t[0]), 9.0);
    rest(&mut rt);
    over(&mut rt, &chip, 0.0);
    let_go(&mut rt, &chip, 0.0);
    assert_eq!(order(&rt, &t), "| 0 2");
    assert!(rt.find(&chip).is_none());
}

#[test]
fn the_first_tab_is_pinned_where_new_tab_was() {
    let (mut rt, t) = with_tabs(3);
    let height = rt.find(&tab(t[0])).unwrap().1;
    carry(&mut rt, &tab(t[1]), &tab(t[0]), 9.0);
    assert_eq!(rt.find(&tab(t[0])).unwrap().1, height, "the list stays where it is");
    over(&mut rt, "carry-pin", 0.0);
    let_go(&mut rt, "carry-pin", 0.0);
    assert_eq!(order(&rt, &t), "1 | 0 2");
    // Beside a pinned one there is a place already, and a group cannot be pinned.
    carry(&mut rt, &tab(t[2]), &tab(t[0]), 9.0);
    assert!(rt.find("carry-pin").is_none() && rt.find("New tab").is_some());
    plain(&mut rt, Key::Escape);
    rt.pointer_up(60.0, 300.0);
    rest(&mut rt);
}

/// Carries a tab over the page, this far from its left side to its right one.
fn over_page(rt: &mut Runtime<Shell>, part: f32) -> (f32, f32) {
    let (rect, _) = rt.presented("stage").unwrap();
    let at = (rect[0] + rect[2] * part, rect[1] + rect[3] / 2.0);
    rt.pointer_move(at.0, at.1);
    rt.frame(FRAME);
    rt.frame(FRAME);
    at
}

#[test]
fn at_a_side_of_the_page_a_tab_opens_beside_it() {
    let (mut rt, t) = with_tabs(4);
    drive(&mut rt, Command::SelectTab(t[0]));
    let panes = |rt: &Runtime<Shell>| rt.state.browser().workspace().split().map(|split| (split.left, split.right));
    let before = rt.state.browser().clone();
    let drop_at = |rt: &mut Runtime<Shell>, id: TabId, part: f32| {
        let away = if id == t[3] { t[2] } else { t[3] };
        carry(rt, &tab(id), &tab(away), 0.0);
        let (x, y) = over_page(rt, part);
        rt.pointer_up(x, y);
        rt.frame(FRAME);
        rest(rt);
    };

    carry(&mut rt, &tab(t[1]), &tab(t[3]), 0.0);
    over_page(&mut rt, 0.1);
    assert!(rt.find("beside-left").is_some() && rt.find("beside-right").is_none());
    let (x, _) = over_page(&mut rt, 0.98);
    assert!(rt.find("beside-right").is_some());
    let card = rt.app_drag_preview_rect().unwrap();
    assert!(card[0] + card[2] <= x + 2.0, "what it says stays in the window");
    over_page(&mut rt, 0.5);
    assert!(rt.find("beside-right").is_none(), "not in the middle");
    over_page(&mut rt, 0.1);
    plain(&mut rt, Key::Escape);
    rt.pointer_up(60.0, 300.0);
    rest(&mut rt);
    assert_eq!(*rt.state.browser(), before);

    drop_at(&mut rt, t[1], 0.5);
    drop_at(&mut rt, t[0], 0.1);
    assert_eq!(*rt.state.browser(), before, "nor beside itself");

    drop_at(&mut rt, t[1], 0.1);
    assert_eq!((panes(&rt), rt.state.browser().active()), (Some((t[1], t[0])), t[1]));
    assert_eq!(order(&rt, &t), "| 0 1 2 3", "the list is as it was");
    assert!(rt.find("note").is_none());
    drop_at(&mut rt, t[2], 0.9);
    assert_eq!(panes(&rt), Some((t[1], t[2])));
    assert!(rt.find("note").is_some(), "one went out of sight");
    drive(&mut rt, Command::Undo);
    assert_eq!((panes(&rt), rt.state.browser().active()), (Some((t[1], t[0])), t[1]));
    drop_at(&mut rt, t[0], 0.1);
    assert_eq!(panes(&rt), Some((t[0], t[1])), "both in view change sides");
}

#[test]
fn a_group_or_several_tabs_do_not_open_beside_the_page() {
    let (mut rt, t) = with_tabs(4);
    drive(&mut rt, Command::SelectTab(t[0]));
    drive(&mut rt, Command::ChooseTab(t[1]));
    drive(&mut rt, Command::ChooseTab(t[2]));
    carry(&mut rt, &tab(t[1]), &tab(t[3]), 0.0);
    let (x, y) = over_page(&mut rt, 0.1);
    assert!(rt.find("beside-left").is_none());
    rt.pointer_up(x, y);
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.state.browser().workspace().split().is_none());
    assert_eq!(order(&rt, &t), "| 0 1 2 3");
}

#[test]
fn let_go_over_the_shelf_a_copy_is_kept_and_the_tab_stays() {
    let (mut rt, t) = with_tabs(4);
    let before = order(&rt, &t);
    let url = |rt: &Runtime<Shell>, id: TabId| rt.state.browser().tab(id).unwrap().location().url().to_owned();
    let height = rt.find(&tab(t[0])).unwrap().1;
    carry(&mut rt, &tab(t[1]), &tab(t[0]), 9.0);
    assert_eq!(rt.find(&tab(t[0])).unwrap().1, height);
    over(&mut rt, "carry-bookmark", 0.0);
    let_go(&mut rt, "carry-bookmark", 0.0);
    let one = url(&rt, t[1]);
    assert!(rt.state.browser().library.is_bookmarked(&one));
    assert!(rt.find("Settings").is_some(), "the tools are back");
    drive(&mut rt, Command::Undo);
    assert!(!rt.state.browser().library.is_bookmarked(&one));

    // What is kept already is neither added again nor taken away.
    drive(&mut rt, Command::Bookmark(Cargo::Tabs(vec![t[1]])));
    carry(&mut rt, &tab(t[1]), "carry-pin", 0.0);
    over(&mut rt, "carry-bookmark", 0.0);
    let_go(&mut rt, "carry-bookmark", 0.0);
    assert_eq!(rt.state.browser().library.bookmarks().len(), 1);

    for id in [t[1], t[2]] {
        drive(&mut rt, Command::ChooseTab(id));
    }
    carry(&mut rt, &tab(t[2]), &tab(t[0]), 9.0);
    over(&mut rt, "carry-workset", 0.0);
    let_go(&mut rt, "carry-workset", 0.0);
    let sets = rt.state.browser().library.worksets();
    assert_eq!((sets.len(), sets[0].tabs().len()), (1, 3), "with the one in use, which is chosen with them");
    assert_eq!(order(&rt, &t), before);
}

#[test]
fn private_tabs_are_never_kept() {
    let (mut rt, t) = with_tabs(2);
    drive(&mut rt, Command::NewPrivateTab);
    drive(&mut rt, Command::Open(web("https://secret.example/")));
    let private = rt.state.browser().active();
    assert!(rt.state.browser().active_tab().private() && rt.state.browser().active_tab().location().is_web());
    for place in ["carry-bookmark", "carry-workset"] {
        carry(&mut rt, &tab(private), &tab(t[0]), 9.0);
        over(&mut rt, place, 0.0);
        let_go(&mut rt, place, 0.0);
    }
    assert!(rt.state.browser().library.bookmarks().is_empty() && rt.state.browser().library.worksets().is_empty());
}

/// Drags an address in from outside, or from one of the pages, and lets it go in the middle of something.
fn drop_link(rt: &mut Runtime<Shell>, log: &Rc<RefCell<Log>>, url: &str, from: Option<TabId>, to: &str, by: f32) {
    log.borrow_mut().link = Some(CarriedLink { url: url.into(), from });
    rt.drag_text(Some((60.0, 300.0)));
    rt.frame(FRAME);
    rt.frame(FRAME);
    let at = rt.find(to).map(|(x, y)| (x, y + by)).unwrap_or_else(|| panic!("no {to}"));
    rt.drag_text(Some(at));
    rt.frame(FRAME);
    rt.frame(FRAME);
    // The engine is done with it before Rune hands over what it carried.
    log.borrow_mut().link = None;
    rt.frame(FRAME);
    rt.drop_text("whatever the text says", Some(at));
    rt.frame(FRAME);
    rest(rt);
    moment(rt, 0.2);
    assert!(rt.find("carry-shelf").is_none(), "it is over");
}

#[test]
fn a_link_is_opened_where_it_is_let_go_or_kept() {
    let (mut rt, log, id) = one_page();
    let link = "https://linked.example/page";
    let pages = |rt: &Runtime<Shell>| {
        let tabs = rt.state.browser().workspace().tabs().iter();
        tabs.map(|tab| format!("{}{}", tab.location().url(), if tab.private() { " private" } else { "" }))
            .collect::<Vec<_>>()
    };
    let before = pages(&rt);
    drop_link(&mut rt, &log, link, None, &tab(id), -9.0);
    assert_eq!(pages(&rt)[0], link);
    assert_eq!(rt.state.browser().active(), id, "the page in use stays");
    drive(&mut rt, Command::Undo);
    assert_eq!(pages(&rt), before);

    drop_link(&mut rt, &log, link, Some(id), "carry-bookmark", 0.0);
    assert!(rt.state.browser().library.is_bookmarked(link));
    drop_link(&mut rt, &log, link, Some(id), "carry-workset", 0.0);
    assert_eq!(rt.state.browser().library.worksets()[0].tabs()[0].url, link);
    assert_eq!(pages(&rt), before);

    // Only what the engine has read as a web address counts.
    for other in ["file:///C:/Windows/notepad.exe", "javascript:alert(1)", "auren://settings"] {
        drop_link(&mut rt, &log, other, None, &tab(id), -9.0);
        assert_eq!(pages(&rt), before, "{other}");
    }
    rt.drag_text(Some((60.0, 300.0)));
    rt.frame(FRAME);
    rt.frame(FRAME);
    assert!(rt.find("carry-shelf").is_none(), "plain text is not taken");
    let (x, y) = rt.find(&tab(id)).unwrap();
    rt.drop_text("https://typed.example", Some((x, y)));
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(pages(&rt), before);
}

#[test]
fn a_link_at_the_edge_calls_the_hidden_sidebar() {
    let (mut rt, log, id) = one_page();
    drive(&mut rt, Command::SetSidebar(SidebarMode::Sleek));
    let at_edge = |rt: &mut Runtime<Shell>| {
        rt.drag_text(Some((1.0, 400.0)));
        rt.frame(FRAME);
        moment(rt, 0.8);
        rt.find("floating").is_some()
    };
    assert!(!at_edge(&mut rt), "other text does not");
    rt.drag_files_leave();
    rt.frame(FRAME);
    log.borrow_mut().link = Some(CarriedLink { url: "https://linked.example".into(), from: None });
    assert!(at_edge(&mut rt));
    let (x, y) = rt.find(&tab(id)).unwrap();
    rt.drag_text(Some((x, y - 9.0)));
    rt.frame(FRAME);
    moment(&mut rt, 1.5);
    assert!(rt.find("carry-line").is_some(), "it stays for as long as the link is over it");
    log.borrow_mut().link = None;
    rt.drop_text("", Some((x, y - 9.0)));
    rt.frame(FRAME);
    moment(&mut rt, 1.5);
    assert_eq!(rt.state.browser().workspace().tabs()[0].location().url(), "https://linked.example");
    assert!(rt.find("floating").is_none(), "and goes afterwards");
}

#[test]
fn a_link_from_a_private_page_stays_private() {
    let (mut rt, log, id) = one_page();
    drive(&mut rt, Command::NewPrivateTab);
    let private = rt.state.browser().active();
    let link = "https://secret.example/page";
    for place in ["carry-bookmark", "carry-workset"] {
        drop_link(&mut rt, &log, link, Some(private), place, 0.0);
    }
    let library = &rt.state.browser().library;
    assert!(library.bookmarks().is_empty() && library.worksets().is_empty());
    drop_link(&mut rt, &log, link, Some(private), &tab(id), -9.0);
    let first = &rt.state.browser().workspace().tabs()[0];
    assert_eq!((first.location().url(), first.private()), (link, true));
}

#[test]
fn a_move_is_taken_back_whole_whoever_asked_for_it() {
    let (mut rt, t) = with_tabs(5);
    let home = rt.state.browser().workspace().id();
    drive(&mut rt, Command::NewGroup(t[3]));
    drive(&mut rt, Command::NewWorkspace);
    let work = rt.state.browser().workspace().id();
    drive(&mut rt, Command::SelectWorkspace(home));
    let before = order(&rt, &t);
    assert_eq!(before, "| 0 1 2 3' 4");

    // Chosen in another order than they are listed, and the one in use with them.
    for id in [t[3], t[0], t[2]] {
        drive(&mut rt, Command::ChooseTab(id));
    }
    drive(&mut rt, Command::MoveChosen(work));
    assert_eq!(order(&rt, &t), "| 1");
    assert!(rt.find("note").is_some(), "what went out of sight can be called back");
    drive(&mut rt, Command::SelectWorkspace(work));
    assert_eq!(order(&rt, &t), "| - 0 2 3 4");
    drive(&mut rt, Command::SelectWorkspace(home));
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), before);

    // One that stays in sight says nothing, and is taken back all the same, also from the palette.
    drive(&mut rt, Command::SetPinned(t[3], true));
    assert_eq!(order(&rt, &t), "3 | 0 1 2 4");
    assert!(rt.find("note").is_none());
    drive(&mut rt, Command::OpenPalette);
    type_text(&mut rt, "undo");
    plain(&mut rt, Key::Enter);
    assert_eq!(order(&rt, &t), before);

    let place = Place { workspace: home, section: Section::Loose, before: Some(t[1]) };
    drive(&mut rt, Command::Put(Cargo::Tabs(vec![t[4]]), place));
    assert_eq!(order(&rt, &t), "| 0 4 1 2 3'");
    drive(&mut rt, Command::CloseTab(t[0]));
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), "| 1 2 3' 4", "a tab closed since stays closed");
}

#[test]
fn favourites_take_another_place_among_them() {
    let mut b = Browser::default();
    for name in ["a", "b", "c", "d", "e", "f"] {
        b.library.toggle_bookmark(&format!("https://{name}.example"), "");
    }
    let mut rt = open_with(Shell::new(b, None, None), SIZE);
    let tile = |name: char| format!("favourite-https:  {name}.example");
    let order = |rt: &Runtime<Shell>| {
        let marks = rt.state.browser().library.bookmarks().iter();
        marks.map(|b| b.url.as_bytes()[8] as char).collect::<String>()
    };
    let hold = |rt: &mut Runtime<Shell>, from: char, to: char, by: f32| {
        let (x, y) = rt.find(&tile(from)).unwrap();
        rt.pointer_down(x, y);
        rt.pointer_move(x + 8.0, y);
        rt.frame(FRAME);
        let (x, y) = rt.find(&tile(to)).unwrap();
        rt.pointer_move(x + by, y);
        rt.frame(FRAME);
        rt.frame(FRAME);
        (x + by, y)
    };
    let drop = |rt: &mut Runtime<Shell>, from: char, to: char, by: f32| {
        let (x, y) = hold(rt, from, to, by);
        rt.pointer_up(x, y);
        rt.frame(FRAME);
        rest(rt);
    };
    let (x, y) = hold(&mut rt, 'a', 'c', 20.0);
    assert!(rt.find("favourites-line").is_some() && rt.find("carry-shelf").is_none());
    assert_eq!(order(&rt), "abcdef", "nothing moves before it is let go");
    plain(&mut rt, Key::Escape);
    rt.pointer_up(x, y);
    rest(&mut rt);
    assert_eq!(order(&rt), "abcdef");
    assert!(rt.find("favourites-line").is_none());

    drop(&mut rt, 'a', 'c', 20.0);
    assert_eq!(order(&rt), "bcadef");
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt), "abcdef");
    // Behind the last tile is in front of what there is no room for.
    drop(&mut rt, 'b', 'e', 20.0);
    assert_eq!(order(&rt), "acdebf");
    drop(&mut rt, 'e', 'a', -20.0);
    assert_eq!(order(&rt), "eacdbf");
    drop(&mut rt, 'c', 'a', 20.0);
    assert_eq!(order(&rt), "eacdbf", "it was there already");

    // The keyboard goes with the tile.
    focus(&mut rt, &tile('a'));
    rt.frame(FRAME);
    let step = |rt: &mut Runtime<Shell>, key| press(rt, key, Mods { alt: true, shift: true, ..Mods::NONE });
    step(&mut rt, Key::Right);
    step(&mut rt, Key::Right);
    assert_eq!(order(&rt), "ecdabf");
    step(&mut rt, Key::Left);
    assert_eq!(order(&rt), "ecadbf");
    press(&mut rt, Key::Text("z".into()), Mods { cmd: true, ..Mods::NONE });
    assert_eq!(order(&rt), "ecdabf");
}
