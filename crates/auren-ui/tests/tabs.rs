//! Closing, muting and choosing tabs in the sidebar.

mod common;

use auren_core::{Browser, SidebarMode, TabId};
use auren_ui::{Command, EngineEvent, Shell};
use common::*;
use rune::{Key, Runtime, TouchPhase};

fn ids(rt: &Runtime<Shell>) -> Vec<TabId> {
    rt.state.browser().workspace().tabs().iter().map(|tab| tab.id()).collect()
}

fn close_of(id: TabId) -> String {
    format!("tab-{}/controls/close", id.get())
}

/// Presses where the pointer is, and lets as much time pass as a quick hand needs.
fn press_at(rt: &mut Runtime<Shell>, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    moment(rt, 0.12);
}

fn point_at(rt: &mut Runtime<Shell>, key: &str) -> (f32, f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    rest(rt);
    (x, y)
}

#[test]
fn five_tabs_close_under_a_pointer_that_does_not_move() {
    let (mut rt, t) = with_tabs(8);
    let at = point_at(&mut rt, &close_of(t[1]));
    for next in &t[2..=6] {
        press_at(&mut rt, at);
        let shown = rt.presented(&close_of(*next)).unwrap().1;
        assert!(shown > 0.5, "the next one shows its button at once");
    }
    assert_eq!(ids(&rt), [t[0], t[6], t[7]]);
    assert_eq!(rt.state.browser().active(), t[7], "and the page being read stays");
}

/// Tabs 0, then 1 and 2 in a group, then 3.
fn grouped() -> (Runtime<Shell>, Vec<TabId>) {
    let (mut rt, t) = with_tabs(4);
    let (first, second) = (t[1], t[2]);
    rt.update(move |s: &mut Shell, tx| {
        s.run(Command::NewGroup(first), tx);
        let group = s.browser().tab(first).and_then(|tab| tab.group());
        s.run(Command::SetGroup(second, group), tx);
    });
    plain(&mut rt, Key::Enter);
    (rt, t)
}

#[test]
fn a_second_press_never_crosses_the_edge_of_a_group() {
    let (mut rt, t) = grouped();
    let row = |rt: &Runtime<Shell>, id: TabId| rt.presented(&format!("tab-{}", id.get())).unwrap().0[1];
    let below = row(&rt, t[3]);
    let at = point_at(&mut rt, &close_of(t[1]));
    press_at(&mut rt, at);
    press_at(&mut rt, at);
    rest(&mut rt);
    assert_eq!(ids(&rt), [t[0], t[3]], "both of the group are closed");
    assert!((row(&rt, t[3]) - below + 37.0).abs() < 0.5, "what follows has moved up by the first only");
    for _ in 0..3 {
        press_at(&mut rt, at);
    }
    assert_eq!(ids(&rt), [t[0], t[3]], "nothing else is there to be closed");
    rt.pointer_move(900.0, 400.0);
    moment(&mut rt, 0.3);
    rest(&mut rt);
    let first = row(&rt, t[0]);
    assert!((row(&rt, t[3]) - first - 37.0).abs() < 0.5, "the room goes once the pointer has left");
}

#[test]
fn closing_the_last_line_leaves_the_others_where_they_are() {
    let (mut rt, t) = with_tabs(4);
    let above = rt.presented(&format!("tab-{}", t[2].get())).unwrap().0;
    let at = point_at(&mut rt, &close_of(t[3]));
    for _ in 0..3 {
        press_at(&mut rt, at);
    }
    assert_eq!(ids(&rt), t[..3]);
    assert_eq!(rt.presented(&format!("tab-{}", t[2].get())).unwrap().0, above);
}

#[test]
fn a_press_belongs_to_the_tab_it_began_on() {
    let (mut rt, t) = with_tabs(4);
    let (x, y) = point_at(&mut rt, &close_of(t[1]));
    rt.pointer_down(x, y);
    // The page closes its own tab meanwhile, and the next one comes to the pointer.
    let gone = t[1];
    rt.update(move |s: &mut Shell, tx| s.run(Command::CloseTab(gone), tx));
    moment(&mut rt, 0.5);
    rt.pointer_up(x, y);
    moment(&mut rt, 0.2);
    assert_eq!(ids(&rt), [t[0], t[2], t[3]]);
}

#[test]
fn closing_a_tab_behind_gives_the_engine_one_order() {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example")).unwrap();
    b.open_tab(web("https://b.example"));
    let (mut rt, log) = with_engine(b);
    let t = ids(&rt);
    click(&mut rt, &format!("tab-{}", t[0].get()));
    click(&mut rt, &format!("tab-{}", t[1].get()));
    tell(&mut rt, &log, t[0], EngineEvent::Sound { playing: true, muted: false });
    log.borrow_mut().orders.clear();
    let at = point_at(&mut rt, &close_of(t[0]));
    press_at(&mut rt, at);
    press_at(&mut rt, at);
    assert_eq!(log.borrow().orders[0], format!("close {}", t[0].get()), "it is closed, and neither muted nor shown");
}

#[test]
fn closing_and_muting_other_tabs_leaves_the_caret_in_the_page() {
    let (mut rt, log, page) = one_page();
    let behind = ids(&rt)[1];
    let at = point_at(&mut rt, &close_of(behind));
    press_at(&mut rt, at);
    assert_eq!(log.borrow_mut().caret.take(), Some(page));
    tell(&mut rt, &log, page, EngineEvent::Sound { playing: true, muted: false });
    click(&mut rt, &format!("tab-{}/controls/sound", page.get()));
    assert_eq!(log.borrow_mut().caret.take(), Some(page));
}

/// The folded sidebar, with a page behind the first tab that plays.
fn folded() -> (Runtime<Shell>, Vec<TabId>) {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://0.example")).unwrap();
    for i in 1..6 {
        b.open_tab(web(&format!("https://{i}.example")));
    }
    b.prefs.set_sidebar(SidebarMode::Compact);
    let (mut rt, log) = with_engine(b);
    let t = ids(&rt);
    click(&mut rt, &format!("tab-{}", t[0].get()));
    click(&mut rt, &format!("tab-{}", t[5].get()));
    rt.pointer_move(900.0, 400.0);
    tell(&mut rt, &log, t[0], EngineEvent::Sound { playing: true, muted: false });
    moment(&mut rt, 0.3);
    (rt, t)
}

fn wing(id: TabId, what: &str) -> String {
    format!("tab-wing/of-{}/{what}", id.get())
}

#[test]
fn closing_is_the_first_thing_beside_a_folded_tab() {
    let (mut rt, t) = folded();
    let icon = format!("tab-{}", t[0].get());
    let (x, y) = rt.find(&icon).unwrap();
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    let at = |rt: &Runtime<Shell>, key: &str| rt.presented(key).map(|(rect, _)| rect);
    let (row, close, sound) = (at(&rt, &icon).unwrap(), at(&rt, &wing(t[0], "close")), at(&rt, &wing(t[0], "sound")));
    let (close, sound) = (close.expect("close is there without waiting"), sound.expect("the page plays"));
    assert!(row[0] + row[2] <= close[0] && close[0] - row[0] - row[2] < 8.0, "{close:?} touches {row:?}");
    assert!(close[0] + close[2] <= sound[0] && close[2] >= 28.0 && sound[2] >= 28.0, "{sound:?} is further out");
    assert!(rt.find("tab-name").is_none(), "the name waits");
    moment(&mut rt, 0.6);
    let name = at(&rt, "tab-name").expect("and comes once the pointer rests");
    assert!(name[0] >= sound[0] + sound[2], "beyond the buttons");
    assert_eq!(at(&rt, &wing(t[0], "close")), Some(close), "which stay where they were");
}

#[test]
fn folded_tabs_close_in_a_row_without_a_word_of_sound() {
    let (mut rt, t) = folded();
    point_at(&mut rt, &format!("tab-{}", t[0].get()));
    let at = rt.find(&wing(t[0], "close")).unwrap();
    // The way there leaves the icon for a moment.
    rt.pointer_move((at.0 + 27.0) / 2.0, at.1);
    moment(&mut rt, 0.05);
    rt.pointer_move(at.0, at.1);
    moment(&mut rt, 0.3);
    for _ in 0..4 {
        press_at(&mut rt, at);
    }
    assert_eq!(ids(&rt), t[4..], "four gone with one hand");
    assert_eq!(rt.state.browser().active(), t[5]);
    assert_eq!(rt.find(&wing(t[4], "close")).map(|(x, _)| x), Some(at.0));
    rt.pointer_move(900.0, 400.0);
    moment(&mut rt, 0.4);
    rest(&mut rt);
    assert!(rt.find("tab-wing").is_none(), "and nothing stays behind");
}

#[test]
fn the_wing_stays_under_the_pointer_while_icons_slide() {
    let (mut rt, t) = folded();
    point_at(&mut rt, &format!("tab-{}", t[0].get()));
    let at = point_at(&mut rt, &wing(t[0], "close"));
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    for _ in 0..30 {
        rt.frame(FRAME);
        assert_eq!(rt.find(&wing(t[1], "close")), Some(at), "or the next press would be the page's");
    }
}

#[test]
fn one_press_too_many_beside_the_last_folded_tab_does_nothing() {
    let (mut rt, t) = folded();
    point_at(&mut rt, &format!("tab-{}", t[4].get()));
    let at = point_at(&mut rt, &wing(t[4], "close"));
    for _ in 0..4 {
        press_at(&mut rt, at);
    }
    assert_eq!(ids(&rt), t[..4], "the last two are closed");
    let ([x, y, w, h], _) = rt.presented("tab-wing").expect("the wing lies between the pointer and the page");
    assert!((x..x + w).contains(&at.0) && (y..y + h).contains(&at.1));
    rt.pointer_move(900.0, 400.0);
    moment(&mut rt, 0.4);
    rest(&mut rt);
    assert!(rt.find("tab-wing").is_none());
}

#[test]
fn closing_with_the_keyboard_goes_on_to_the_row_beside() {
    let (mut rt, t) = grouped();
    let on = |rt: &Runtime<Shell>, id: TabId| {
        rt.presented_focus_key().is_some_and(|key| key.ends_with(&format!("tab-{}", id.get())))
    };
    focus(&mut rt, &format!("tab-{}", t[2].get()));
    plain(&mut rt, Key::Delete);
    rest(&mut rt);
    assert!(on(&rt, t[1]), "the other of its group, and not what comes after the group");
    plain(&mut rt, Key::Delete);
    rest(&mut rt);
    assert!(on(&rt, t[3]));
    plain(&mut rt, Key::Delete);
    rest(&mut rt);
    assert!(on(&rt, t[0]), "above, when nothing is below");
    assert_eq!(ids(&rt), [t[0]]);
}

#[test]
fn a_folded_tab_shows_its_wing_to_the_keyboard_too() {
    let (mut rt, t) = folded();
    rt.window_focus(true);
    focus(&mut rt, &format!("tab-{}", t[2].get()));
    rest(&mut rt);
    assert!(rt.find(&wing(t[2], "close")).is_some() && rt.find("tab-name").is_some());
    plain(&mut rt, Key::Delete);
    rest(&mut rt);
    assert!(rt.find(&wing(t[3], "close")).is_some(), "it goes on with the keyboard");
    rt.window_focus(false);
    moment(&mut rt, 0.3);
    assert!(rt.find("tab-wing").is_none(), "the page has the keyboard now");
}

/// A tap of a finger, which never hovers.
fn tap(rt: &mut Runtime<Shell>, (x, y): (f32, f32), at: f64) {
    rt.touch(7, TouchPhase::Started, x, y, at);
    rt.frame(FRAME);
    rt.touch(7, TouchPhase::Ended, x, y, at + 0.05);
    moment(rt, 0.5);
}

#[test]
fn a_finger_can_close_folded_tabs_too() {
    let (mut rt, t) = folded();
    let icon = rt.find(&format!("tab-{}", t[1].get())).unwrap();
    tap(&mut rt, icon, 1.0);
    assert_eq!(rt.state.browser().active(), t[1], "a tap chooses the tab");
    let close = rt.find(&wing(t[1], "close")).expect("and what can be done to it stays in reach");
    tap(&mut rt, close, 2.0);
    tap(&mut rt, close, 3.0);
    assert_eq!(ids(&rt), [t[0], t[3], t[4], t[5]]);
    let other = rt.find(&format!("tab-{}", t[5].get())).unwrap();
    tap(&mut rt, other, 4.0);
    assert!(rt.find(&wing(t[5], "close")).is_some() && rt.find(&wing(t[3], "close")).is_none());
    rt.update(|s: &mut Shell, tx| s.run(Command::NewTab, tx));
    moment(&mut rt, 0.4);
    assert!(rt.find("tab-wing").is_none(), "it goes with the next thing done");
}

#[test]
fn the_page_taking_the_keyboard_back_changes_nothing_under_the_pointer() {
    for fold in [false, true] {
        let (mut rt, t) = if fold { folded() } else { with_tabs(4) };
        rt.window_focus(true);
        point_at(&mut rt, &format!("tab-{}", t[2].get()));
        let close = |id| if fold { wing(id, "close") } else { close_of(id) };
        let at = point_at(&mut rt, &close(t[2]));
        // Rune forgets the pointer with the focus, and is told of it again.
        for _ in 0..3 {
            press_at(&mut rt, at);
            rt.window_focus(false);
            rt.frame(FRAME);
            rt.pointer_move(at.0, at.1);
            moment(&mut rt, 0.3);
            rt.window_focus(true);
        }
        let left = if fold { vec![t[0], t[1], t[5]] } else { vec![t[0], t[1]] };
        assert_eq!(ids(&rt), left);
    }
}

/// Three pages of one site, one of them open twice, and one elsewhere that is in use.
fn untidy() -> Browser {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example/1")).unwrap();
    for url in ["https://a.example/2", "https://a.example/1", "https://a.example/3", "https://b.example/"] {
        b.open_tab(web(url));
    }
    b
}

#[test]
fn tidying_shows_what_it_would_do_and_is_taken_back_whole() {
    let mut rt = open_with(Shell::new(untidy(), None, None), SIZE);
    let t = ids(&rt);
    drive(&mut rt, Command::PreviewTidy);
    assert!(rt.find(&format!("tidy-close-{}", t[2].get())).is_some() && rt.find("tidy-group-0").is_some());
    assert_eq!(ids(&rt), t, "nothing has happened yet");
    plain(&mut rt, Key::Enter);
    assert!(rt.find("tidy").is_some() && ids(&rt) == t, "Enter alone tidies nothing, it unticks the first line");
    click(&mut rt, "tidy-up");
    assert_eq!(ids(&rt), [t[0], t[1], t[3], t[2], t[4]], "grouped, and nothing closed");
    click(&mut rt, "note-undo");
    assert_eq!(ids(&rt), t);

    drive(&mut rt, Command::PreviewTidy);
    click(&mut rt, "tidy-group-0");
    click(&mut rt, "tidy-up");
    assert_eq!(ids(&rt), [t[0], t[1], t[3], t[4]]);
    assert!(rt.state.browser().workspace().groups().is_empty(), "it was unticked");
    click(&mut rt, "note-undo");
    assert_eq!(ids(&rt).len(), 5);

    let before = ids(&rt);
    drive(&mut rt, Command::PreviewTidy);
    click(&mut rt, "tidy-up");
    let [group] = rt.state.browser().workspace().groups() else { panic!("one group") };
    assert_eq!((group.name(), rt.state.browser().workspace().members(group.id()).count()), ("a.example", 3));
    click(&mut rt, "note-undo");
    let urls = |b: &Browser| b.workspace().tabs().iter().map(|tab| tab.location().url().to_owned()).collect::<Vec<_>>();
    assert_eq!(urls(rt.state.browser()), urls(&untidy()), "every page is back in its place");
    assert!(rt.state.browser().workspace().groups().is_empty());
    assert_eq!(rt.state.browser().active(), *before.last().unwrap());
    drive(&mut rt, Command::PreviewTidy);
    click(&mut rt, "tidy-up");
    drive(&mut rt, Command::PreviewTidy);
    assert!(rt.find("tidy-up").is_none(), "there is nothing left to do");
}

#[test]
fn only_pages_nobody_needs_are_put_to_sleep() {
    let mut b = Browser::default();
    let first = b.active();
    b.navigate(first, web("https://a.example/")).unwrap();
    let (mut rt, log) = with_engine(b);
    let open = |rt: &mut Runtime<Shell>, url: &str| {
        drive(rt, Command::NewTab);
        drive(rt, Command::Open(web(url)));
        rt.state.browser().active()
    };
    let typed = open(&mut rt, "https://b.example/");
    let loud = open(&mut rt, "https://c.example/");
    tell(&mut rt, &log, loud, EngineEvent::Sound { playing: true, muted: false });
    let late = open(&mut rt, "https://d.example/");
    // Not long enough for pages to be paused by themselves.
    drive(&mut rt, Command::SetMemory(auren_core::Memory::Performance));
    pass(&mut rt, 700);
    let shown = open(&mut rt, "https://e.example/");
    drive(&mut rt, Command::PreviewTidy);
    let line = |id: TabId| format!("tidy-sleep-{}", id.get());
    assert!(rt.find(&line(loud)).is_none() && rt.find(&line(shown)).is_none());
    assert!(rt.find(&line(late)).is_some(), "one that was seen just now is offered");
    log.borrow_mut().orders.clear();
    click(&mut rt, "tidy-up");
    assert_eq!(count(&log, "pause"), 2, "but not ticked");
    tell(&mut rt, &log, first, EngineEvent::Paused { paused: true, edited: false, scroll: [0, 90] });
    tell(&mut rt, &log, typed, EngineEvent::Paused { paused: true, edited: true, scroll: [0, 0] });
    assert_eq!(log.borrow().orders.last().unwrap(), &format!("close {}", first.get()));
    assert_eq!(count(&log, "close"), 1, "what was typed into the other stays");
    assert_eq!(rt.state.browser().tab(first).unwrap().view.scroll, [0, 90]);
}
