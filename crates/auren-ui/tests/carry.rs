//! Moving tabs and groups to another place: with the pointer, the keyboard and menus.

mod common;

use auren_core::{Cargo, Place, Section, TabId};
use auren_ui::{Command, Shell};
use common::*;
use rune::Runtime;

/// The tabs of the workspace in view by their numbers, with a bar after the pinned ones and a mark on grouped ones.
fn order(rt: &Runtime<Shell>, tabs: &[TabId]) -> String {
    rt.state.browser().check().unwrap();
    let name = |id: TabId| tabs.iter().position(|tab| *tab == id).map_or("-".to_owned(), |i| i.to_string());
    let shown = |tab: &auren_core::Tab| name(tab.id()) + if tab.group().is_some() { "'" } else { "" };
    let (pinned, rest): (Vec<_>, Vec<_>) = rt.state.browser().workspace().tabs().iter().partition(|tab| tab.pinned());
    let parts = [pinned, rest].map(|part| part.into_iter().map(shown).collect::<Vec<_>>().join(" "));
    parts.join(" | ").trim().to_owned()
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

    // One that stays in sight says nothing, and is taken back all the same.
    drive(&mut rt, Command::SetPinned(t[3], true));
    assert_eq!(order(&rt, &t), "3 | 0 1 2 4");
    assert!(rt.find("note").is_none());
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), before);

    let place = Place { workspace: home, section: Section::Loose, before: Some(t[1]) };
    drive(&mut rt, Command::Put(Cargo::Tabs(vec![t[4]]), place));
    assert_eq!(order(&rt, &t), "| 0 4 1 2 3'");
    drive(&mut rt, Command::CloseTab(t[0]));
    drive(&mut rt, Command::Undo);
    assert_eq!(order(&rt, &t), "| 1 2 3' 4", "a tab closed since stays closed");
}
