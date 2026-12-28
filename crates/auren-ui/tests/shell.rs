//! Drives the real view headlessly: layout, input and state together.

mod common;

use auren_core::{
    Appearance, Browser, InternalPage, Layout, Load, Location, Memory, SessionFile, SidebarMode, TabId, ThemePreference,
};
use auren_shield::{ListState, Reason, Shield};
use auren_ui::{
    Command, Download, DownloadState, EngineEvent, Grant, Permission, Pick, Profile, Profiles, Shell, Stopped, Store,
    Tally,
};
use common::*;
use rune::{Key, KeyEvent, Mods, Runtime};
use std::cell::RefCell;
use std::rc::Rc;

/// Glass showing right of and below the page.
const MARGIN: f32 = 8.0;

#[test]
fn starts_at_rest() {
    let mut rt = open(SIZE);
    assert!(!rt.animating());
    assert_eq!(rest(&mut rt), 0.0);
}

#[test]
fn the_sidebar_springs_shut_and_stops() {
    let mut rt = open(SIZE);
    let open_w = width(&rt, "sidebar");
    let (x, y) = rt.find("toggle-sidebar").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..5 {
        rt.frame(FRAME);
    }
    let mid = width(&rt, "sidebar");
    let took = rest(&mut rt);
    let shut = width(&rt, "sidebar");
    assert!(shut < mid && mid < open_w, "travels through {open_w} > {mid} > {shut}");
    assert_eq!(shut, 56.0);
    assert!(took < 1.0, "settles within a second, took {took:.2}");
    assert!((width(&rt, "stage") - (SIZE.0 - shut - MARGIN)).abs() < 0.5, "the stage takes what the sidebar gave up");
}

#[test]
fn dragging_the_sidebar_edge_resizes_within_limits() {
    let mut rt = open(SIZE);
    rt.pointer_down(272.0, 400.0);
    for x in [280.0, 300.0, 320.0] {
        rt.pointer_move(x, 400.0);
        rt.frame(FRAME);
    }
    assert!((width(&rt, "sidebar") - 320.0).abs() < 1.0, "{}", width(&rt, "sidebar"));
    rt.pointer_move(900.0, 400.0);
    rt.pointer_up(900.0, 400.0);
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(width(&rt, "sidebar"), 380.0);
}

#[test]
fn tabs_open_select_and_close_with_the_pointer() {
    let (mut rt, t) = with_tabs(2);
    click(&mut rt, &format!("tab-{}", t[0].get()));
    assert_eq!(rt.state.browser().active(), t[0]);
    click(&mut rt, &format!("tab-{}/controls/close", t[0].get()));
    assert_eq!(rt.state.browser().active(), t[1]);
    click(&mut rt, "New tab");
    assert_eq!(rt.state.browser().workspace().tabs().len(), 2);
}

#[test]
fn dragging_reorders_tabs_and_a_press_still_selects() {
    let (mut rt, t) = with_tabs(3);
    let order = |rt: &Runtime<Shell>| rt.state.browser().workspace().tabs().iter().map(|t| t.id()).collect::<Vec<_>>();
    let (x, y) = rt.find(&format!("tab-{}", t[0].get())).unwrap();
    rt.pointer_down(x, y);
    for dy in [10.0, 25.0, 45.0, 76.0] {
        rt.pointer_move(x, y + dy);
        rt.frame(FRAME);
    }
    rt.pointer_up(x, y + 76.0);
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(order(&rt), [t[1], t[2], t[0]]);
    click(&mut rt, &format!("tab-{}", t[1].get()));
    assert_eq!(rt.state.browser().active(), t[1]);
    assert_eq!(order(&rt), [t[1], t[2], t[0]]);
}

#[test]
fn shortcuts_drive_the_same_commands() {
    let (mut rt, t) = with_tabs(3);
    ctrl(&mut rt, '1');
    assert_eq!(rt.state.browser().active(), t[0]);
    ctrl(&mut rt, '9');
    assert_eq!(rt.state.browser().active(), t[2]);
    press(&mut rt, Key::Tab, Mods { cmd: true, ..Mods::default() });
    assert_eq!(rt.state.browser().active(), t[0]);
    ctrl(&mut rt, 'w');
    assert_eq!(rt.state.browser().workspace().tabs().len(), 2);
    ctrl_shift(&mut rt, 't');
    assert_eq!(url(&rt), "https://0.example");
    ctrl(&mut rt, 'd');
    assert!(rt.state.browser().library.is_bookmarked("https://0.example"));
    ctrl(&mut rt, 'h');
    assert_eq!(url(&rt), InternalPage::History.url());
    ctrl_shift(&mut rt, 'l');
    assert_eq!(rt.state.browser().prefs.theme, ThemePreference::Light);
    assert_eq!(rt.state.browser().prefs.theme.resolve(true), Appearance::Light);
}

#[test]
fn the_address_bar_edits_submits_and_cancels() {
    let mut rt = open(SIZE);
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "example.com/a");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://example.com/a");
    assert!(rt.find("finder").is_none(), "submitting closes it");

    // The whole address starts selected, so typing replaces it.
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "two words");
    plain(&mut rt, Key::Escape);
    assert_eq!(url(&rt), "https://example.com/a", "Escape changes nothing");
    assert!(rt.find("finder").is_none());

    click(&mut rt, "address");
    type_text(&mut rt, "two words");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://duckduckgo.com/?q=two+words");
}

#[test]
fn shortcuts_do_not_steal_from_the_address_bar() {
    let mut rt = open(SIZE);
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "abc");
    // Select all, then replace.
    ctrl(&mut rt, 'a');
    type_text(&mut rt, "x.org");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://x.org");
}

#[test]
fn typing_on_a_new_tab_starts_an_address() {
    let mut rt = open(SIZE);
    type_text(&mut rt, "rust");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://duckduckgo.com/?q=rust");
}

#[test]
fn the_palette_finds_commands_and_tabs() {
    let (mut rt, t) = with_tabs(3);
    ctrl(&mut rt, 'k');
    type_text(&mut rt, "0.exam");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), t[0]);
    ctrl(&mut rt, 'k');
    type_text(&mut rt, "settings");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), InternalPage::Settings.url());
}

#[test]
fn settings_take_effect() {
    // Tall enough to show every setting without scrolling.
    let mut rt = open((SIZE.0, 1700.0));
    ctrl(&mut rt, ',');
    click(&mut rt, "Theme/Light");
    assert_eq!(rt.state.browser().prefs.theme, ThemePreference::Light);
    click(&mut rt, "Search with/Bing");
    assert_eq!(rt.state.browser().prefs.search.name(), "Bing");
}

#[test]
fn deleting_a_used_workspace_asks_first() {
    let (mut rt, _) = with_tabs(2);
    click(&mut rt, "workspace");
    // Existing workspace, then New workspace.
    click(&mut rt, "menu-1");
    assert_eq!(rt.state.browser().workspaces().len(), 2);
    type_text(&mut rt, "Work");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().workspace().name(), "Work", "naming starts at once");

    press(&mut rt, Key::Text("1".into()), Mods { alt: true, ..Mods::default() });
    let used = rt.state.browser().workspace().id();
    let ask = |rt: &mut Runtime<Shell>| {
        rt.update(move |s: &mut Shell, tx| s.run(Command::DeleteWorkspace(used), tx));
        rt.frame(FRAME);
        rest(rt);
    };
    ask(&mut rt);
    assert_eq!(rt.state.browser().workspaces().len(), 2, "not yet");
    plain(&mut rt, Key::Escape);
    assert_eq!(rt.state.browser().workspaces().len(), 2);
    ask(&mut rt);
    click(&mut rt, "proceed");
    assert_eq!(rt.state.browser().workspaces().len(), 1);
}

#[test]
fn split_view_shows_both_and_focus_follows_the_pointer() {
    let mut rt = open(SIZE);
    let left = rt.state.browser().active();
    ctrl_shift(&mut rt, 's');
    let right = rt.state.browser().active();
    assert_ne!(left, right);
    let (l, r) = (width(&rt, &format!("pane-{}", left.get())), width(&rt, &format!("pane-{}", right.get())));
    assert!((l - r).abs() <= 1.0, "{l} and {r}");
    let [x, y, ..] = rt.presented(&format!("pane-{}", left.get())).unwrap().0;
    rt.pointer_down(x + 20.0, y + 20.0);
    rt.pointer_up(x + 20.0, y + 20.0);
    rt.frame(FRAME);
    assert_eq!(rt.state.browser().active(), left);
    click(&mut rt, "split");
    assert!(rt.state.browser().workspace().split().is_none());
}

#[test]
fn the_selection_travels_between_tabs_and_can_turn_back() {
    let (mut rt, t) = with_tabs(6);
    let y = |rt: &Runtime<Shell>| rt.presented("selection").unwrap().0[1];
    let low = y(&rt);
    let first = t[0];
    rt.update(move |s, tx| s.run(Command::SelectTab(first), tx));
    for _ in 0..4 {
        rt.frame(FRAME);
    }
    let turn = y(&rt);
    let last = t[5];
    rt.update(move |s, tx| s.run(Command::SelectTab(last), tx));
    rt.frame(FRAME);
    assert!(y(&rt) < low && turn < low, "on its way from {low}, at {turn}");
    assert!((y(&rt) - turn).abs() < (low - turn), "turns from where it was");
    assert!(rest(&mut rt) < 0.6);
    assert!((y(&rt) - low).abs() < 0.5);
}

#[test]
fn pinned_tabs_make_a_grid_that_can_be_rearranged() {
    let (mut rt, t) = with_tabs(5);
    for id in &t {
        let id = *id;
        rt.update(move |s, tx| s.run(Command::SetPinned(id, true), tx));
        rt.frame(FRAME);
    }
    rest(&mut rt);
    let at = |rt: &Runtime<Shell>, id: TabId| rt.find(&format!("tab-{}", id.get())).unwrap();
    let (first, second, fifth) = (at(&rt, t[0]), at(&rt, t[1]), at(&rt, t[4]));
    assert!(first.1 == second.1 && first.0 < second.0, "side by side");
    assert!(fifth.1 > first.1 && fifth.0 == first.0, "the fifth starts a second line");
    // Past the middle of the second is behind it.
    rt.pointer_down(first.0, first.1);
    rt.pointer_move(second.0 + 4.0, second.1);
    rt.frame(FRAME);
    rt.pointer_up(second.0 + 4.0, second.1);
    rt.frame(FRAME);
    let order: Vec<TabId> = rt.state.browser().workspace().tabs().iter().take(2).map(|tab| tab.id()).collect();
    assert_eq!(order, [t[1], t[0]]);
}

#[test]
fn few_pinned_tabs_share_the_whole_line() {
    let (mut rt, t) = with_tabs(3);
    let tab = |id: TabId| format!("tab-{}", id.get());
    let pin = |rt: &mut Runtime<Shell>, id: TabId| {
        rt.update(move |s, tx| s.run(Command::SetPinned(id, true), tx));
        rt.frame(FRAME);
        rest(rt);
    };
    let line = width(&rt, "workspace");
    pin(&mut rt, t[0]);
    assert_eq!(width(&rt, &tab(t[0])), line, "one alone has all of it");
    // Let go over its left half, the next one comes before it.
    let one = rt.find(&tab(t[0])).unwrap();
    let from = rt.find(&tab(t[2])).unwrap();
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(one.0 - 40.0, one.1 + 12.0);
    rt.frame(FRAME);
    rt.pointer_up(one.0 - 40.0, one.1 + 12.0);
    rt.frame(FRAME);
    rest(&mut rt);
    let (left, right) = (rt.presented(&tab(t[2])).unwrap().0, rt.presented(&tab(t[0])).unwrap().0);
    assert!(left[1] == right[1] && left[0] < right[0], "side by side");
    assert_eq!((left[2], right[0] + right[2] - left[0]), (right[2], line), "and equal");
}

/// Where the middles of what stands in the sidebar are, from its left edge or its right one.
#[test]
fn the_sidebar_keeps_two_axes() {
    let (mut rt, t) = with_tabs(3);
    rt.update({
        let id = t[0];
        move |s, tx| s.run(Command::SetPinned(id, true), tx)
    });
    rt.frame(FRAME);
    rest(&mut rt);
    let side = width(&rt, "sidebar");
    let middle = |key: &str| {
        let rect = rt.presented(key).unwrap_or_else(|| panic!("{key}")).0;
        rect[0] + rect[2] / 2.0
    };
    assert_eq!(middle("Settings"), 28.0);
    for key in ["toggle-sidebar", "split", &format!("tab-{}/controls/close", t[1].get())] {
        assert_eq!(side - middle(key), 28.0, "{key}");
    }
}

#[test]
fn the_address_has_one_home_in_each_layout() {
    let mut rt = open(SIZE);
    let sidebar = width(&rt, "sidebar");
    assert!(rt.find("address").unwrap().0 < sidebar);
    rt.update(|s, tx| s.run(Command::SetLayout(Layout::Toolbar), tx));
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.find("address").unwrap().0 > sidebar);
}

#[test]
fn many_tabs_scroll_instead_of_pushing_controls_away() {
    let mut rt = open((720.0, 480.0));
    for _ in 0..40 {
        ctrl(&mut rt, 't');
    }
    let (_, y) = rt.find("Settings").unwrap();
    assert!(y < 480.0, "Settings stays inside the window, at {y}");
}

#[test]
fn the_frame_fills_every_window_size() {
    for size in [(720.0, 480.0), SIZE, (1920.0, 1200.0), (3840.0, 2160.0)] {
        let rt = open(size);
        let stage = rt.presented("stage").unwrap().0;
        assert!((stage[0] + stage[2] + MARGIN - size.0).abs() < 0.5, "{size:?}: {stage:?}");
        assert!((stage[1] + stage[3] + MARGIN - size.1).abs() < 0.5, "{size:?}: {stage:?}");
    }
}

#[test]
fn pages_load_when_shown_and_close_with_their_tab() {
    let mut b = Browser::default();
    let blank = b.active();
    let hidden = b.open_tab(web("https://hidden.example"));
    b.select_tab(blank).unwrap();
    let (mut rt, log) = with_engine(b);
    log.borrow_mut().edited = Some(false);
    let orders = || std::mem::take(&mut log.borrow_mut().orders);
    ctrl(&mut rt, 't');
    assert!(orders().is_empty(), "a tab never shown costs nothing");

    rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(hidden), tx));
    rt.frame(FRAME);
    assert_eq!(orders(), [format!("navigate {} https://hidden.example", hidden.get())]);

    log.borrow_mut().events = vec![
        (hidden, EngineEvent::Title("Hidden".into())),
        (hidden, EngineEvent::History { back: true, forward: false }),
        (hidden, EngineEvent::Finished),
    ];
    rt.frame(FRAME);
    let b = rt.state.browser();
    assert_eq!(b.active_tab().title(), "Hidden");
    assert_eq!(b.library.visits().next().unwrap().title, "Hidden");

    press(&mut rt, Key::Left, Mods { alt: true, ..Mods::default() });
    ctrl(&mut rt, 'r');
    ctrl(&mut rt, '=');
    ctrl(&mut rt, 'w');
    let n = hidden.get();
    assert_eq!(orders(), [format!("back {n}"), format!("reload {n}"), format!("zoom {n} 1.1"), format!("close {n}")]);
}

#[test]
fn a_restored_web_tab_loads_at_startup_and_failures_can_be_retried() {
    let mut b = Browser::default();
    let id = b.active();
    b.navigate(id, web("https://a.example")).unwrap();
    let (mut rt, log) = with_engine(b);
    let load = format!("navigate {} https://a.example", id.get());
    assert_eq!(log.borrow().orders, std::slice::from_ref(&load));
    log.borrow_mut().events = vec![(id, EngineEvent::Failed("No connection.".into()))];
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.state.browser().library.visits().next().is_none(), "a failure is not a visit");
    click(&mut rt, "retry");
    assert_eq!(log.borrow().orders, [load.clone(), load]);
}

#[test]
fn find_sends_what_is_typed_and_escape_clears_it() {
    let (mut rt, log, id) = one_page();
    ctrl(&mut rt, 'f');
    type_text(&mut rt, "ab");
    assert_eq!(log.borrow().orders, ["find a", "find ab"]);
    tell(&mut rt, &log, id, EngineEvent::Matches { current: 1, count: 3 });
    log.borrow_mut().orders.clear();
    plain(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter, Mods { shift: true, ..Mods::default() });
    plain(&mut rt, Key::Escape);
    assert_eq!(log.borrow().orders, ["find-next true", "find-next false", "find "]);
    assert!(rt.find("find-input").is_none());
}

#[test]
fn leaving_the_tab_closes_find() {
    let (mut rt, log, _) = one_page();
    ctrl(&mut rt, 'f');
    type_text(&mut rt, "a");
    press(&mut rt, Key::Tab, Mods { cmd: true, ..Mods::default() });
    assert_eq!(log.borrow().orders, ["find a", "find "]);
    // There is nothing to search on a blank tab.
    ctrl(&mut rt, 'f');
    assert!(rt.find("find-input").is_none());
}

fn hide_page(rt: &mut Runtime<Shell>, memory: Memory) {
    rt.update(|s, tx| s.run(Command::SetMemory(memory), tx));
    pass(rt, 100);
    rt.update(|s, tx| s.run(Command::SelectLast, tx));
}

#[test]
fn a_page_rests_only_out_of_sight_and_in_silence() {
    let (mut rt, log, id) = one_page();
    tell(&mut rt, &log, id, EngineEvent::Sound { playing: true, muted: false });
    hide_page(&mut rt, Memory::Saver);
    pass(&mut rt, 2000);
    assert_eq!(count(&log, "pause"), 0);
    tell(&mut rt, &log, id, EngineEvent::Sound { playing: false, muted: false });
    pass(&mut rt, 100);
    assert_eq!(count(&log, "pause"), 1);
}

#[test]
fn a_paused_page_is_unloaded_later_and_loads_again_when_selected() {
    let (mut rt, log, id) = one_page();
    hide_page(&mut rt, Memory::Saver);
    pass(&mut rt, 100);
    tell(&mut rt, &log, id, EngineEvent::Paused { paused: true, edited: false, scroll: [0, 640] });
    assert_eq!(count(&log, "close"), 0);
    pass(&mut rt, 1000);
    assert_eq!(count(&log, "close"), 1);
    assert_eq!(count(&log, "navigate"), 0);
    rt.update(|s, tx| s.run(Command::SelectTab(id), tx));
    assert_eq!(count(&log, "navigate"), 1);
    tell(&mut rt, &log, id, EngineEvent::Finished);
    assert!(log.borrow().orders.contains(&format!("scroll {} 0 640", id.get())), "back where it was");
    tell(&mut rt, &log, id, EngineEvent::Finished);
    assert_eq!(count(&log, "scroll"), 1, "only once");
}

#[test]
fn going_back_past_an_unload_makes_a_new_page() {
    let (mut rt, log, id) = one_page();
    log.borrow_mut().edited = Some(false);
    let before = vec!["https://earlier.example/".to_owned()];
    tell(&mut rt, &log, id, EngineEvent::History { back: true, forward: false });
    tell(&mut rt, &log, id, EngineEvent::Trail { before, after: Vec::new() });
    ctrl(&mut rt, 't');
    rt.update(|s, tx| s.run(Command::Unload(id), tx));
    rt.frame(FRAME);
    assert_eq!((count(&log, "pause"), count(&log, "close")), (1, 0), "first it says where it was");
    tell(&mut rt, &log, id, EngineEvent::Paused { paused: false, edited: true, scroll: [0, 10] });
    rt.update(|s, tx| s.run(Command::SelectTab(id), tx));
    rt.update(|s, tx| s.run(Command::Back, tx));
    rt.frame(FRAME);
    assert_eq!(url(&rt), "https://earlier.example/");
    assert_eq!(log.borrow().orders.last().unwrap(), &format!("navigate {} https://earlier.example/", id.get()));
}

#[test]
fn a_page_with_something_typed_is_never_unloaded() {
    let (mut rt, log, id) = one_page();
    hide_page(&mut rt, Memory::Saver);
    pass(&mut rt, 100);
    tell(&mut rt, &log, id, EngineEvent::Paused { paused: true, edited: true, scroll: [0, 640] });
    pass(&mut rt, 10_000);
    assert_eq!(count(&log, "close"), 0);
}

#[test]
fn a_pinned_page_is_never_unloaded() {
    let (mut rt, log, id) = one_page();
    rt.update(|s, tx| s.run(Command::SetPinned(id, true), tx));
    hide_page(&mut rt, Memory::Saver);
    pass(&mut rt, 100);
    tell(&mut rt, &log, id, EngineEvent::Paused { paused: true, edited: false, scroll: [0, 640] });
    pass(&mut rt, 10_000);
    assert_eq!(count(&log, "close"), 0);
}

#[test]
fn performance_never_rests_a_page() {
    let (mut rt, log, _) = one_page();
    hide_page(&mut rt, Memory::Performance);
    pass(&mut rt, 20_000);
    assert_eq!(count(&log, "pause"), 0);
}

#[test]
fn a_bookmark_can_be_renamed() {
    let (mut rt, _, _) = one_page();
    ctrl(&mut rt, 'd');
    rt.update(|s, tx| s.run(Command::ShowPage(InternalPage::Bookmarks), tx));
    rt.frame(FRAME);
    rest(&mut rt);
    click(&mut rt, "row-0/rename");
    type_text(&mut rt, "Mine");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().library.bookmarks()[0].title, "Mine");
}

#[test]
fn settings_are_filtered() {
    let (mut rt, _, _) = one_page();
    ctrl(&mut rt, ',');
    assert!(rt.find("Theme").is_some());
    click(&mut rt, "filter");
    type_text(&mut rt, "cookies");
    assert!(rt.find("Theme").is_none());
    assert!(rt.find("clear-site-data").is_some());
    // By a word it does not use itself, with the field taken by the keyboard.
    ctrl(&mut rt, 'f');
    type_text(&mut rt, "wallpaper");
    assert!(rt.find("Picture brightness").is_some() && rt.find("clear-site-data").is_none());
    click(&mut rt, "section-Privacy");
    assert!(rt.find("Tracking prevention").is_some() && rt.find("Theme").is_none());
    click(&mut rt, "section-Privacy");
    assert!(rt.find("Tracking prevention").is_some() && rt.find("Theme").is_some());
}

#[test]
fn the_palette_finds_a_setting_by_another_word() {
    let (mut rt, _, _) = one_page();
    ctrl(&mut rt, 'k');
    type_text(&mut rt, "battery");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active_tab().title(), "Settings");
    assert!(rt.find("Save power").is_some() && rt.find("Theme").is_none());
}

#[test]
fn focus_mode_leaves_only_the_page() {
    let (mut rt, _, _) = one_page();
    ctrl_shift(&mut rt, 'f');
    assert!(rt.find("sidebar").is_none() && rt.find("toolbar").is_none());
    press(&mut rt, Key::Function(11), Mods::default());
    assert!(rt.find("sidebar").is_some());
}

#[test]
fn a_page_that_plays_can_be_muted_from_its_tab() {
    let (mut rt, log, id) = one_page();
    let key = format!("tab-{}/controls/sound", id.get());
    assert!(rt.find(&key).is_none());
    tell(&mut rt, &log, id, EngineEvent::Sound { playing: true, muted: false });
    click(&mut rt, &key);
    assert_eq!(log.borrow().orders, [format!("mute {} true", id.get())]);
}

#[test]
fn downloads_are_listed_cancelled_and_revealed() {
    let (mut rt, log, id) = one_page();
    let mut download = Download {
        id: 7,
        path: "C:/d/file.zip".into(),
        url: "https://a.example/file.zip".into(),
        received: 10,
        total: Some(100),
        state: DownloadState::Running,
        resumable: false,
    };
    tell(&mut rt, &log, id, EngineEvent::Download(download.clone()));
    click(&mut rt, "downloads");
    assert_eq!(url(&rt), "auren://downloads");
    click(&mut rt, "download-7/cancel");
    download.state = DownloadState::Done;
    tell(&mut rt, &log, id, EngineEvent::Download(download));
    click(&mut rt, "download-7/reveal");
    let orders = log.borrow().orders.clone();
    assert_eq!(orders[orders.len() - 2..], ["cancel 7", "reveal C:/d/file.zip"]);
    click(&mut rt, "clear-downloads");
    assert!(rt.find("download-7").is_none());
}

#[test]
fn full_screen_video_has_the_window_to_itself() {
    let (mut rt, log, id) = one_page();
    tell(&mut rt, &log, id, EngineEvent::FullScreen(true));
    assert!(rt.find("sidebar").is_none());
    ctrl(&mut rt, 'k');
    assert!(rt.find("finder").is_some(), "the palette shows over the video");
    rt.update(|s, tx| s.run(Command::Dismiss, tx));
    tell(&mut rt, &log, id, EngineEvent::FullScreen(false));
    assert!(rt.find("sidebar").is_some());
}

#[test]
fn site_data_is_cleared_only_after_asking() {
    let (mut rt, log, _) = one_page();
    rt.update(|s, tx| s.run(Command::ClearSiteData, tx));
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(log.borrow().orders.is_empty());
    click(&mut rt, "confirm/proceed");
    assert_eq!(log.borrow().orders, ["clear"]);
}

#[test]
fn a_website_cannot_open_files_on_this_pc() {
    let (mut rt, log, id) = one_page();
    let tabs = |rt: &Runtime<Shell>| rt.state.browser().workspace().tabs().len();
    for url in ["file:///C:/secret.txt", "FILE:///C:/secret.txt", "auren://settings", "mailto:a@b.example"] {
        tell(&mut rt, &log, id, EngineEvent::OpenTab(url.into()));
        assert_eq!(tabs(&rt), 2, "{url}");
    }
    tell(&mut rt, &log, id, EngineEvent::OpenTab("https://b.example".into()));
    assert_eq!(tabs(&rt), 3);
}

fn arriving(received: u64, state: DownloadState) -> EngineEvent {
    EngineEvent::Download(Download {
        id: 7,
        path: "C:/d/file.zip".into(),
        url: "https://a.example/file.zip".into(),
        received,
        total: Some(1000),
        state,
        resumable: state == DownloadState::Paused,
    })
}

#[test]
fn quitting_during_a_download_asks_and_otherwise_does_not() {
    let (mut rt, log, id) = one_page();
    log.borrow_mut().edited = Some(false);
    tell(&mut rt, &log, id, arriving(10, DownloadState::Running));
    rt.update(|s, tx| s.run(Command::Quit, tx));
    rt.frame(FRAME);
    assert!(rt.find("confirm").is_some() && rt.find("see-downloads").is_some());
    click(&mut rt, "confirm/cancel");
    assert!(rt.find("confirm").is_none());
    tell(&mut rt, &log, id, arriving(1000, DownloadState::Done));
    rt.update(|s, tx| s.run(Command::Quit, tx));
    rt.frame(FRAME);
    assert!(rt.find("confirm").is_none());
}

#[test]
fn a_paused_download_can_go_on() {
    let (mut rt, log, id) = one_page();
    tell(&mut rt, &log, id, arriving(10, DownloadState::Running));
    ctrl(&mut rt, 'j');
    click(&mut rt, "download-7/pause");
    tell(&mut rt, &log, id, arriving(10, DownloadState::Paused));
    click(&mut rt, "download-7/resume");
    assert_eq!((count(&log, "pause-download 7"), count(&log, "resume-download 7")), (1, 1));
    rt.update(|s, tx| s.run(Command::ClearDownloads, tx));
    rt.frame(FRAME);
    assert!(rt.find("download-7").is_some(), "clearing the list keeps what is not over");
}

#[test]
fn site_permissions_are_listed_and_changed() {
    let (mut rt, log, id) = one_page();
    rt.update(|s, tx| s.run(Command::ShowPage(InternalPage::Permissions), tx));
    rt.frame(FRAME);
    assert_eq!(count(&log, "list-grants"), 1);
    let grant = Grant { origin: "https://a.example".into(), permission: Permission::Camera, allowed: true };
    tell(&mut rt, &log, id, EngineEvent::Grants(vec![grant]));
    click(&mut rt, "grant-0/switch");
    click(&mut rt, "grant-0/reset");
    let orders = log.borrow().orders.clone();
    assert!(orders.contains(&"grant https://a.example Camera Some(false)".to_owned()));
    assert!(orders.contains(&"grant https://a.example Camera None".to_owned()));
}

#[test]
fn a_link_to_a_file_leaves_the_page_as_it_was() {
    let (mut rt, log, id) = one_page();
    let before = url(&rt);
    tell(&mut rt, &log, id, EngineEvent::Committed(before.clone()));
    drive(&mut rt, Command::Open(web("https://files.example/a.zip")));
    // The engine calls the visit a failure, then says what it was and what is still on show.
    for event in [
        EngineEvent::Started,
        EngineEvent::Failed("aborted".into()),
        arriving(1, DownloadState::Running),
        EngineEvent::Committed(before.clone()),
        EngineEvent::Stopped,
    ] {
        tell(&mut rt, &log, id, event);
    }
    assert_eq!(url(&rt), before, "the address is that of the page on show");
    assert_eq!(rt.state.browser().tab(id).unwrap().load, Load::Idle);
    // A later failure is still a failure.
    tell(&mut rt, &log, id, EngineEvent::Started);
    tell(&mut rt, &log, id, EngineEvent::Failed("no such site".into()));
    assert_eq!(rt.state.browser().tab(id).unwrap().load, Load::Failed("no such site".into()));
}

#[test]
fn one_site_can_be_cleared_after_asking() {
    let (mut rt, log, id) = one_page();
    rt.update(|s, tx| s.run(Command::ClearThisSite, tx));
    rt.frame(FRAME);
    let order = format!("clear-site {id:?}");
    assert_eq!(count(&log, &order), 0);
    click(&mut rt, "confirm/proceed");
    assert_eq!(count(&log, &order), 1);
}

#[test]
fn a_group_is_made_named_folded_and_dissolved() {
    let (mut rt, tabs) = with_tabs(2);
    let b = tabs[1];
    ctrl_shift(&mut rt, 'g');
    type_text(&mut rt, "Work");
    plain(&mut rt, Key::Enter);
    let group = rt.state.browser().workspace().groups()[0].clone();
    assert_eq!(group.name(), "Work");
    let row = format!("group-{}", group.id().get());
    let tab = format!("tab-{}", b.get());

    // The active tab stays in sight when its group folds.
    click(&mut rt, &row);
    assert!(rt.state.browser().workspace().groups()[0].collapsed());
    assert!(rt.find(&tab).is_some());
    rt.update(|s, tx| s.run(Command::SelectTab(tabs[0]), tx));
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.find(&tab).is_none());

    rt.update(|s, tx| s.run(Command::Ungroup(group.id()), tx));
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.find(&row).is_none() && rt.find(&tab).is_some());
}

#[test]
fn the_palette_finds_closed_tabs_history_and_loose_spellings() {
    let (mut rt, log, id) = one_page();
    tell(&mut rt, &log, id, EngineEvent::Title("Quarterly numbers".into()));
    rt.update(|s, tx| s.run(Command::CloseTab(id), tx));
    ctrl(&mut rt, 'k');
    type_text(&mut rt, "quarterly");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active_tab().title(), "Quarterly numbers");
    ctrl(&mut rt, 'k');
    type_text(&mut rt, "dwnl");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "auren://downloads");
}

#[test]
fn f6_moves_between_panes() {
    let mut rt = open(SIZE);
    rt.update(|s, tx| s.run(Command::SplitNew, tx));
    let split = rt.state.browser().workspace().split().unwrap();
    assert_eq!(rt.state.browser().active(), split.right);
    plain(&mut rt, Key::Function(6));
    assert_eq!(rt.state.browser().active(), split.left);
    rt.update(|s, tx| s.run(Command::SwapPanes, tx));
    let swapped = rt.state.browser().workspace().split().unwrap();
    assert_eq!((swapped.left, swapped.right), (split.right, split.left));
}

#[test]
fn menus_stay_inside_the_window() {
    for size in [SIZE, (900.0, 420.0)] {
        let mut rt = open(size);
        rt.update(|s, tx| s.run(Command::OpenInNewTab(web("https://a.example")), tx));
        rt.frame(FRAME);
        rest(&mut rt);
        let id = rt.state.browser().active();
        let (x, y) = rt.find(&format!("tab-{}", id.get())).unwrap();
        rt.secondary_down(x, y);
        rt.secondary_up(x, y);
        rt.frame(FRAME);
        rest(&mut rt);
        let [_, top, _, h] = rt.presented("menu").unwrap().0;
        assert!(top >= 0.0 && top + h <= size.1, "{top} + {h} in {size:?}");
    }
}

#[test]
fn short_of_memory_pages_rest_early() {
    let (mut rt, log, id) = one_page();
    log.borrow_mut().memory = Some((8 << 30, 16 << 30));
    hide_page(&mut rt, Memory::Balanced);
    pass(&mut rt, 200);
    assert_eq!(count(&log, "pause"), 0, "there is plenty");
    log.borrow_mut().memory = Some((1 << 30, 16 << 30));
    pass(&mut rt, 100);
    assert_eq!(count(&log, "pause"), 1);
    tell(&mut rt, &log, id, EngineEvent::Paused { paused: true, edited: false, scroll: [0, 0] });
    pass(&mut rt, 100);
    assert_eq!(count(&log, "close"), 1);
}

#[test]
fn calls_and_kept_tabs_are_never_disturbed() {
    let grant = |allowed| Grant { origin: "https://a.example".into(), permission: Permission::Microphone, allowed };
    let protect = [
        ("asked for the microphone", Some(EngineEvent::Capturing), true),
        ("may use the microphone", Some(EngineEvent::Grants(vec![grant(true)])), true),
        ("may not", Some(EngineEvent::Grants(vec![grant(false)])), false),
        ("kept", None, true),
    ];
    for (why, event, spared) in protect {
        let (mut rt, log, id) = one_page();
        log.borrow_mut().memory = Some((0, 16 << 30));
        match event {
            Some(event) => tell(&mut rt, &log, id, event),
            None => rt.update(|s, tx| s.run(Command::SetKeep(id, true), tx)),
        }
        hide_page(&mut rt, Memory::Saver);
        pass(&mut rt, 2000);
        assert_eq!(count(&log, "pause") == 0, spared, "{why}");
    }
}

#[test]
fn private_tabs_use_private_pages_and_leave_no_history() {
    let (mut rt, log) = with_engine(Browser::default());
    ctrl_shift(&mut rt, 'n');
    let tab = rt.state.browser().active();
    assert!(rt.state.browser().active_tab().private());
    assert!(rt.find("search").is_some(), "its new tab page has the address field");
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "secret.example");
    plain(&mut rt, Key::Enter);
    let sent = format!("navigate {} https://secret.example private", tab.get());
    assert!(log.borrow().orders.contains(&sent), "{:?}", log.borrow().orders);
    log.borrow_mut().events.push((tab, EngineEvent::Title("Secret".into())));
    log.borrow_mut().events.push((tab, EngineEvent::Finished));
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(rt.state.browser().active_tab().title(), "Secret");
    assert_eq!(rt.state.browser().library.visits().count(), 0);
}

#[test]
fn clearing_history_reaches_the_engines_own_list() {
    let mut b = Browser::default();
    b.library.record_visit("https://a.example", "A", 1_000);
    let (mut rt, log) = with_engine(b);
    rt.update(|s, tx| s.run(Command::RemoveVisit("https://a.example".into(), 1_000), tx));
    assert!(log.borrow().orders.contains(&"forget-visits 122".to_owned()), "{:?}", log.borrow().orders);
    rt.update(|s, tx| s.run(Command::ClearLastHour, tx));
    assert!(log.borrow().orders.contains(&"forget-visits 3601".to_owned()), "{:?}", log.borrow().orders);
}

#[test]
fn large_text_scales_everything_and_leaves_room() {
    let (mut rt, _) = with_tabs(3);
    let usual = rt.presented("sidebar").unwrap().0[2];
    rt.set_system_text_scale(1.5);
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!(rt.presented("sidebar").unwrap().0[2], usual, "laid out as before, drawn larger");
    // Drawn 1.5 times as large, the window holds that much less.
    let stage = rt.presented("stage-room").unwrap().0;
    assert!((stage[0] + stage[2] - SIZE.0 / 1.5).abs() < 1.0, "{stage:?}");
    click(&mut rt, "toggle-sidebar");
    assert!(!rt.state.browser().prefs.sidebar_open);

    // Far too large for the window: as large as fits the smallest layout.
    rt.set_system_text_scale(2.25);
    rt.frame(FRAME);
    rest(&mut rt);
    let stage = rt.presented("stage-room").unwrap().0;
    assert!((stage[0] + stage[2] - 720.0).abs() < 1.0, "{stage:?}");
    rt.set_system_text_scale(1.0);
    rt.frame(FRAME);
    rest(&mut rt);
    let stage = rt.presented("stage-room").unwrap().0;
    assert!((stage[0] + stage[2] - SIZE.0).abs() < 1.0, "{stage:?}");
}

/// Presses, commands and resizes in no sensible order, which must never break an invariant.
#[test]
fn nothing_breaks_under_haste() {
    let (mut rt, log) = with_engine(Browser::default());
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut pick = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    for step in 0..1_500 {
        let tabs: Vec<TabId> = rt.state.browser().all_tabs().map(|t| t.id()).collect();
        let tab = tabs[pick(tabs.len() as u64) as usize];
        let spaces: Vec<_> = rt.state.browser().workspaces().iter().map(|w| w.id()).collect();
        let space = spaces[pick(spaces.len() as u64) as usize];
        let command = match pick(35) {
            0..=2 if tabs.len() < 40 => Command::NewTab,
            3 if tabs.len() < 40 => Command::NewPrivateTab,
            4 if tabs.len() < 40 => Command::Duplicate(tab),
            5..=7 => Command::CloseTab(tab),
            8 => Command::ReopenTab,
            9..=11 => Command::SelectTab(tab),
            12 => Command::SetPinned(tab, step % 2 == 0),
            13 => Command::GroupActive,
            14 => Command::SplitWith(tab),
            15 => Command::ExitSplit,
            16 => Command::SwapPanes,
            17 if spaces.len() < 6 => Command::NewWorkspace,
            18 => Command::SelectWorkspace(space),
            19 => Command::DeleteWorkspace(space),
            20 if step % 3 == 0 => Command::SetSidebar(SidebarMode::ALL[pick(3) as usize]),
            20 => Command::ToggleSidebar,
            21 => Command::ToggleFocusMode,
            22 => Command::CycleTheme,
            23..=26 => Command::Open(web(&format!("https://{}.example", pick(50)))),
            27 => Command::Unload(tab),
            28 => Command::OpenPalette,
            29 => Command::EditAddress,
            30 => Command::ShowPage(InternalPage::ALL[pick(InternalPage::ALL.len() as u64) as usize]),
            31 => Command::Back,
            32 => Command::Find,
            33 => Command::PreviewTidy,
            _ => Command::SelectRelative(1),
        };
        rt.update(|s, tx| s.run(command.clone(), tx));
        match pick(12) {
            0 => log.borrow_mut().events.push((tab, EngineEvent::Finished)),
            1 => log.borrow_mut().events.push((tab, EngineEvent::Failed("no".into()))),
            2 if tabs.len() < 40 => {
                log.borrow_mut().events.push((tab, EngineEvent::OpenTab("https://new.example".into())))
            }
            3 => log.borrow_mut().events.push((tab, EngineEvent::Icon(None))),
            4 => {
                rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
            }
            5 => {
                rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            }
            6 => rt.set_viewport((720.0 + pick(900) as f32, 480.0 + pick(600) as f32), 1.0),
            _ => {}
        }
        rt.frame(FRAME * (1 + pick(4)) as f64);
        if command == Command::PreviewTidy && rt.find("tidy-up").is_some() {
            click(&mut rt, "tidy-up");
            if step % 2 == 0 {
                rt.update(|s, tx| s.run(Command::Undo, tx));
            }
        }
        assert_eq!(rt.state.browser().check(), Ok(()), "step {step} after {command:?}");
    }
    // A workspace of private tabs alone is saved without any, and comes back with a new one.
    let private = |w: &&auren_core::Workspace| w.tabs().iter().all(|tab| tab.private());
    let bare: Vec<_> = rt.state.browser().workspaces().iter().filter(private).map(|w| w.id()).collect();
    for id in bare {
        rt.update(|s, tx| s.run(Command::SelectWorkspace(id), tx));
        rt.update(|s, tx| s.run(Command::NewTab, tx));
    }
    let saved = rt.state.browser().session();
    let again = Browser::restore(saved.clone(), rt.state.browser().library_file());
    assert_eq!(again.check(), Ok(()));
    assert!(again.session() == saved, "what is saved comes back the same");
    rest(&mut rt);
}

#[test]
fn a_contrast_theme_replaces_every_colour_without_trouble() {
    use rune::{Color, SystemContrast};
    let rgb = Color::srgb_u8;
    let (mut rt, _) = with_tabs(3);
    let (black, white, yellow) = (rgb(0, 0, 0), rgb(255, 255, 255), rgb(255, 255, 0));
    rt.set_system_contrast(Some(SystemContrast {
        window: black,
        text: white,
        highlight: yellow,
        highlight_text: black,
        disabled: rgb(0, 255, 0),
        button: black,
        button_text: white,
        link: yellow,
    }));
    rt.frame(FRAME);
    rest(&mut rt);
    ctrl(&mut rt, 'k');
    plain(&mut rt, Key::Escape);
    click(&mut rt, "toggle-sidebar");
    assert!(!rt.state.browser().prefs.sidebar_open);
}

#[test]
fn bookmarks_can_be_put_in_folders() {
    let mut b = Browser::default();
    b.library.toggle_bookmark("https://a.example/", "A page");
    b.library.toggle_bookmark("https://b.example/", "B page");
    b.navigate(b.active(), Location::Internal(InternalPage::Bookmarks)).unwrap();
    let mut rt = open_with(Shell::new(b, None, None), SIZE);
    click(&mut rt, "row-0/file");
    click(&mut rt, "new-folder");
    type_text(&mut rt, "Work");
    plain(&mut rt, Key::Enter);
    let folder = |rt: &Runtime<Shell>, i: usize| rt.state.browser().library.bookmarks()[i].folder.clone();
    assert_eq!(folder(&rt, 0), "Work");
    click(&mut rt, "row-1/file");
    click(&mut rt, "to-Work");
    assert_eq!(folder(&rt, 1), "Work");
    click(&mut rt, "row-0/file");
    click(&mut rt, "no-folder");
    assert_eq!((folder(&rt, 0), folder(&rt, 1)), (String::new(), "Work".to_owned()));
}

#[test]
fn bookmarks_go_out_to_a_file_and_come_back() {
    let path = std::env::temp_dir().join(format!("auren-bookmarks-{}.html", std::process::id()));
    let mut b = Browser::default();
    b.library.toggle_bookmark("https://a.example/", "A & B");
    b.navigate(b.active(), Location::Internal(InternalPage::Bookmarks)).unwrap();
    let mut rt = open_with(Shell::new(b, None, None), SIZE);
    click(&mut rt, "export");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(FRAME);
    click(&mut rt, "row-0/remove");
    assert!(rt.state.browser().library.bookmarks().is_empty());
    click(&mut rt, "import");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(FRAME);
    std::fs::remove_file(path).ok();
    let marks = rt.state.browser().library.bookmarks();
    assert_eq!((marks.len(), marks[0].title.as_str()), (1, "A & B"));
}

fn whole_page(rt: &Runtime<Shell>) {
    let stage = rt.presented("stage").unwrap().0;
    assert_eq!([stage[0], stage[2]], [0.0, SIZE.0], "the page keeps the window's width");
}

#[test]
fn sleek_brings_the_sidebar_out_over_a_page_that_does_not_move() {
    let (mut rt, _, _) = sleek();
    whole_page(&rt);
    assert!(rt.find("panel").is_none() && rt.find("sidebar").is_none());
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.05);
    rt.pointer_move(300.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none(), "a quick pass does nothing");

    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.15);
    let midway = left(&rt, "panel").unwrap();
    assert!(midway < 10.0 && midway > -290.0, "on its way at {midway}");
    whole_page(&rt);
    moment(&mut rt, 1.0);
    assert!((left(&rt, "panel").unwrap() - 10.0).abs() < 0.5);
    assert!(!rt.animating(), "and then rests");
    // The gap between the edge and the panel belongs to it too.
    rt.pointer_move(7.0, 300.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_some());
    whole_page(&rt);

    rt.pointer_move(700.0, 400.0);
    moment(&mut rt, 0.2);
    assert!((left(&rt, "panel").unwrap() - 10.0).abs() < 0.5, "it waits a little");
    moment(&mut rt, 0.15);
    let going = left(&rt, "panel").unwrap();
    assert!(going < 9.0);
    // Back while it goes: it turns round from where it is.
    rt.pointer_move(2.0, 400.0);
    rt.frame(FRAME);
    assert!((left(&rt, "panel").unwrap() - going).abs() < 70.0, "no jump");
    moment(&mut rt, 1.0);
    assert!((left(&rt, "panel").unwrap() - 10.0).abs() < 0.5);
    rt.pointer_move(700.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none());
    assert!(!rt.animating());
}

#[test]
fn choosing_a_tab_in_sleek_goes_back_to_reading() {
    let (mut rt, _, ids) = sleek();
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.6);
    let key = format!("tab-{}", ids[0].get());
    let (x, y) = rt.find(&key).unwrap();
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    assert_eq!(rt.state.browser().active(), ids[1], "the pointer alone chooses nothing");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
    assert_eq!(rt.state.browser().active(), ids[0]);
    rt.pointer_move(2.0, y);
    moment(&mut rt, 2.0);
    assert!(rt.find("panel").is_none(), "a pointer that stays at the edge does not bring it back");
    rt.pointer_move(600.0, y);
    rt.frame(FRAME);
    rt.pointer_move(2.0, y);
    moment(&mut rt, 0.6);
    assert!(rt.find("panel").is_some());
}

#[test]
fn sleek_stays_out_for_a_menu_and_escape_closes_the_deepest_first() {
    let (mut rt, _, _) = sleek();
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.6);
    click(&mut rt, "workspace");
    assert!(rt.find("menu").is_some());
    rt.pointer_move(900.0, 600.0);
    moment(&mut rt, 3.0);
    assert!(rt.find("panel").is_some() && rt.find("menu").is_some());
    rt.pointer_move(100.0, 600.0);
    plain(&mut rt, Key::Escape);
    assert!(rt.find("menu").is_none() && rt.find("panel").is_some(), "the menu goes first");
    plain(&mut rt, Key::Escape);
    moment(&mut rt, 0.5);
    assert!(rt.find("panel").is_none());
}

#[test]
fn sleek_works_from_the_keyboard() {
    let (mut rt, log, ids) = sleek();
    ctrl(&mut rt, 'b');
    moment(&mut rt, 5.0);
    assert!(rt.find("panel").is_some(), "it waits for as long as it takes");
    plain(&mut rt, Key::Escape);
    moment(&mut rt, 0.5);
    assert!(rt.find("panel").is_none());

    ctrl(&mut rt, 'l');
    moment(&mut rt, 0.5);
    assert!(rt.find("finder").is_some() && rt.find("panel").is_some());
    let (card, panel) = (rt.presented("finder").unwrap().0, rt.presented("panel").unwrap().0);
    assert!(card[0] >= panel[0] && card[0] < panel[0] + 30.0, "{card:?} opens at {panel:?}");
    type_text(&mut rt, "c.example");
    plain(&mut rt, Key::Enter);
    moment(&mut rt, 0.5);
    assert_eq!(url(&rt), "https://c.example");
    assert!(rt.find("panel").is_none(), "and leaves the page to be read");

    // A press on the page sends it away at once.
    ctrl(&mut rt, 'b');
    moment(&mut rt, 0.5);
    log.borrow_mut().events.push((ids[1], EngineEvent::Pressed));
    moment(&mut rt, 0.3);
    assert!(rt.find("panel").is_none());
}

#[test]
fn pinning_and_folding_keep_the_width_and_the_mode() {
    let (mut rt, _, _) = sleek();
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.6);
    // Its edge drags like that of a pinned one, and it stays out meanwhile.
    rt.pointer_move(278.0, 400.0);
    rt.pointer_down(278.0, 400.0);
    rt.pointer_move(326.0, 400.0);
    moment(&mut rt, 1.0);
    rt.pointer_up(326.0, 400.0);
    rt.frame(FRAME);
    assert_eq!(width(&rt, "panel"), 320.0);
    click(&mut rt, "pin-sidebar");
    assert_eq!(rt.state.browser().prefs.sidebar(), SidebarMode::Pinned);
    assert_eq!(width(&rt, "sidebar"), 320.0);
    assert!(rt.find("panel").is_none());
    ctrl(&mut rt, 'b');
    assert_eq!(rt.state.browser().prefs.sidebar(), SidebarMode::Sleek, "folded as it was before");
    whole_page(&rt);
    moment(&mut rt, 1.5);
    assert!(rt.find("panel").is_none());
    ctrl_shift(&mut rt, 'e');
    assert_eq!(rt.state.browser().prefs.sidebar(), SidebarMode::Pinned);
}

#[test]
fn the_edge_is_dead_in_focus_mode_and_under_the_palette() {
    let (mut rt, log, ids) = sleek();
    ctrl(&mut rt, 'k');
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none());
    plain(&mut rt, Key::Escape);
    rt.pointer_move(500.0, 400.0);
    ctrl_shift(&mut rt, 'f');
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none() && rt.find("strip").is_none());
    press(&mut rt, Key::Function(11), Mods::default());
    rt.pointer_move(500.0, 400.0);
    tell(&mut rt, &log, ids[1], EngineEvent::FullScreen(true));
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none());
}

#[test]
fn the_address_offers_its_site_and_a_bookmark() {
    let (mut rt, _, _) = sleek();
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 0.6);
    let page = url(&rt);
    click(&mut rt, "bookmark");
    assert!(rt.state.browser().library.is_bookmarked(&page));
    click(&mut rt, "site");
    assert!(rt.find("site-about").is_some());
    assert!(rt.find("finder").is_none(), "the address itself was not pressed");
    plain(&mut rt, Key::Escape);
    moment(&mut rt, 0.5);
    assert!(rt.find("site-about").is_none());
    assert_eq!(url(&rt), page);
}

#[test]
fn one_panel_holds_all_there_is_to_set_about_a_site() {
    let (mut rt, log, id, shield) = shielded();
    click(&mut rt, "site");
    assert_eq!(count(&log, "list-grants"), 1, "asked anew, for the site itself may have asked since");
    let grant = |origin: &str, allowed| Grant { origin: origin.into(), permission: Permission::Camera, allowed };
    let grants = vec![grant("https://b.example", false), grant("https://a.example", true)];
    tell(&mut rt, &log, id, EngineEvent::Grants(grants));
    click(&mut rt, "Camera");
    assert_eq!(count(&log, "grant https://a.example Camera Some(false)"), 1);
    assert!(rt.find("site-grant-1").is_none(), "another site is not shown");
    click(&mut rt, "zoom-in");
    assert_eq!(rt.state.browser().tab(id).unwrap().view.zoom, 110);
    click(&mut rt, "zoom-reset");
    click(&mut rt, "Sound in this tab");
    assert_eq!(count(&log, &format!("mute {} true", id.get())), 1);
    click(&mut rt, "Keep this site awake");
    assert!(rt.state.browser().library.is_awake("a.example"));
    click(&mut rt, "Shield on this site");
    assert!(shield.look().settings.sites.contains("a.example"));
    assert!(rt.find("shield-stale").is_some() && rt.find("site-panel").is_some());
    click(&mut rt, "clear-site");
    assert!(rt.find("confirm").is_some() && rt.find("site-panel").is_none());
}

#[test]
fn a_private_tabs_site_panel_writes_nothing_down() {
    let (mut rt, log, _) = one_page();
    drive(&mut rt, Command::NewPrivateTab);
    drive(&mut rt, Command::Open(web("https://a.example/")));
    let id = rt.state.browser().active();
    let grant = Grant { origin: "https://a.example".into(), permission: Permission::Camera, allowed: true };
    drive(&mut rt, Command::ShowSite);
    tell(&mut rt, &log, id, EngineEvent::Grants(vec![grant]));
    assert!(rt.find("site-permissions").is_some() && rt.find("Camera").is_none());
    assert!(rt.find("Keep this site awake").is_none());
}

#[test]
fn an_open_sidebar_has_its_tools_at_its_foot() {
    let mut rt = open(SIZE);
    for (key, page) in [
        ("history", InternalPage::History),
        ("downloads", InternalPage::Downloads),
        ("Settings", InternalPage::Settings),
    ] {
        click(&mut rt, key);
        assert_eq!(url(&rt), page.url());
    }
    click(&mut rt, "split");
    assert!(rt.state.browser().workspace().split().is_some());
}

#[test]
fn a_hidden_sidebar_asks_for_no_frames() {
    let (mut rt, _, _) = sleek();
    for _ in 0..5 {
        rt.pointer_move(2.0, 400.0);
        moment(&mut rt, 0.8);
        rt.pointer_move(700.0, 400.0);
        moment(&mut rt, 1.0);
        assert!(!rt.animating());
        assert!(rt.find("panel").is_none());
    }
}

#[test]
fn a_sites_zoom_is_shared_and_kept() {
    let mut b = Browser::default();
    let first = b.active();
    b.navigate(first, web("https://a.example/one")).unwrap();
    b.open_tab(web("https://a.example/two"));
    let (mut rt, log) = with_engine(b);
    rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(first), tx));
    rt.frame(FRAME);
    log.borrow_mut().orders.clear();
    ctrl(&mut rt, '=');
    let zooms = |log: &Rc<RefCell<Log>>| log.borrow().orders.iter().filter(|o| o.starts_with("zoom")).count();
    assert_eq!(zooms(&log), 2, "both pages of the site");
    assert!(rt.state.browser().workspace().tabs().iter().all(|tab| tab.view.zoom == 110));
    log.borrow_mut().events = vec![(first, EngineEvent::Url("https://b.example/".into()))];
    rt.frame(FRAME);
    assert_eq!(rt.state.browser().tab(first).unwrap().view.zoom, 100, "another site is not enlarged");
    rt.update(|s: &mut Shell, tx| s.run(Command::NewTab, tx));
    rt.update(|s: &mut Shell, tx| s.run(Command::Open(web("https://a.example/three")), tx));
    rt.frame(FRAME);
    assert_eq!(rt.state.browser().active_tab().view.zoom, 110);
    rt.update(|s: &mut Shell, tx| s.run(Command::NewPrivateTab, tx));
    rt.update(|s: &mut Shell, tx| s.run(Command::Open(web("https://a.example/four")), tx));
    ctrl(&mut rt, '=');
    assert_eq!(rt.state.browser().library.zoom("a.example"), Some(110), "a private tab leaves no trace");
}

#[test]
fn paste_and_go_opens_only_the_first_line_and_never_a_script() {
    let mut rt = open(SIZE);
    for (copied, opened) in [
        ("  https://a.example/x  \nsecond line", "https://a.example/x"),
        ("glass browsers", "https://duckduckgo.com/?q=glass+browsers"),
    ] {
        rt.update(|s: &mut Shell, tx| s.run(Command::PasteAndGo, tx));
        let asked = rt.take_clipboard_read_requests();
        rt.complete_clipboard_read(asked[0].id, rune::ClipboardContent::new(copied));
        rt.frame(FRAME);
        assert_eq!(url(&rt), opened);
    }
    let before = url(&rt);
    for copied in ["", "javascript:alert(1)", &"a".repeat(5000)] {
        rt.update(|s: &mut Shell, tx| s.run(Command::PasteAndGo, tx));
        let asked = rt.take_clipboard_read_requests();
        rt.complete_clipboard_read(asked[0].id, rune::ClipboardContent::new(copied));
        rt.frame(FRAME);
        assert!(url(&rt) == before || url(&rt).starts_with("https://duckduckgo.com/?q=javascript"));
    }
}

#[test]
fn icons_are_kept_for_open_and_bookmarked_sites_only() {
    #[derive(Default)]
    struct Kept(Rc<RefCell<Vec<String>>>);
    impl auren_ui::Store for Kept {
        fn save(&mut self, _: &Browser) {}
        fn save_icons(&mut self, icons: &[(&str, &auren_ui::Icon)]) {
            *self.0.borrow_mut() = icons.iter().map(|(site, _)| site.to_string()).collect();
        }
    }
    let kept = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::new(RefCell::new(Log::default()));
    let mut b = Browser::default();
    let first = b.active();
    b.navigate(first, web("https://www.a.example/")).unwrap();
    let secret = b.open_private_tab();
    b.navigate(secret, web("https://secret.example/")).unwrap();
    let last = b.open_tab(web("https://b.example/"));
    let shell = Shell::new(b, Some(Box::new(Kept(kept.clone()))), Some(Box::new(Fake(log.clone()))));
    let mut rt = open_with(shell, SIZE);
    for id in [first, secret, last] {
        rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(id), tx));
        let icon = auren_ui::Icon { width: 1, height: 1, rgba: vec![9; 4] };
        log.borrow_mut().events = vec![(id, EngineEvent::Icon(Some(icon)))];
        rt.frame(FRAME);
    }
    rt.frame(2.0);
    rt.frame(FRAME);
    kept.borrow_mut().sort();
    assert_eq!(*kept.borrow(), ["a.example", "b.example"]);
    log.borrow_mut().edited = Some(false);
    rt.update(move |s: &mut Shell, tx| s.run(Command::CloseTab(last), tx));
    rt.frame(FRAME);
    rt.update(|s: &mut Shell, tx| s.run(Command::ClearHistory, tx));
    rt.frame(FRAME);
    if rt.find("confirm/ok").is_some() {
        click(&mut rt, "confirm/ok");
    }
    rt.frame(2.0);
    rt.frame(FRAME);
    assert_eq!(*kept.borrow(), ["a.example"]);
}

#[test]
fn the_workspace_menu_opens_under_its_row() {
    let (mut rt, ids) = with_tabs(6);
    for pinned in [0, 1, 5] {
        for &id in &ids[..pinned] {
            rt.update(move |s, tx| s.run(Command::SetPinned(id, true), tx));
        }
        rt.frame(FRAME);
        rest(&mut rt);
        let row = rt.presented("workspace").unwrap().0;
        click(&mut rt, "workspace");
        let menu = rt.presented("menu").unwrap().0;
        let gap = menu[1] - (row[1] + row[3]);
        assert!((0.0..12.0).contains(&gap), "{pinned} pinned: {gap}");
        plain(&mut rt, Key::Escape);
    }
}

#[test]
fn a_link_is_peeked_at_and_leaves_no_trace() {
    let (mut rt, log, ids) = sleek();
    log.borrow_mut().edited = Some(false);
    let (tab, orders) = (ids[1], || std::mem::take(&mut log.borrow_mut().orders));
    orders();
    tell(&mut rt, &log, tab, EngineEvent::Peek("https://c.example/x".into()));
    let peek = rt.state.browser().peeked().unwrap().id();
    assert_eq!(orders(), [format!("navigate {} https://c.example/x", peek.get())]);
    assert!(rt.find("peek").is_some());
    assert_eq!(rt.state.browser().active(), tab);
    tell(&mut rt, &log, peek, EngineEvent::Committed("https://c.example/y".into()));
    tell(&mut rt, &log, peek, EngineEvent::Title("C".into()));
    tell(&mut rt, &log, peek, EngineEvent::Finished);
    assert_eq!(rt.state.browser().library.visits().count(), 0, "looking is not visiting");
    // What is done to a page is done to this one.
    orders();
    ctrl(&mut rt, 'r');
    assert_eq!(orders(), [format!("reload {}", peek.get())]);
    // The edge is dead meanwhile.
    rt.pointer_move(2.0, 400.0);
    moment(&mut rt, 1.0);
    assert!(rt.find("panel").is_none());
    plain(&mut rt, Key::Escape);
    assert!(rt.state.browser().peeked().is_none() && rt.find("peek").is_none());
    assert_eq!(orders(), [format!("close {}", peek.get())]);
    assert_eq!(rt.state.browser().all_tabs().count(), 2);

    // Closing the tab closes the peek first, and leaving the tab ends it.
    tell(&mut rt, &log, tab, EngineEvent::Peek("https://c.example/".into()));
    ctrl(&mut rt, 'w');
    assert_eq!((rt.state.browser().peeked(), rt.state.browser().all_tabs().count()), (None, 2));
    tell(&mut rt, &log, tab, EngineEvent::Peek("https://c.example/".into()));
    let first = ids[0];
    rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(first), tx));
    rt.frame(FRAME);
    assert!(rt.state.browser().peeked().is_none());
    // Neither a page's own scheme nor a file on this PC.
    for url in ["javascript:alert(1)", "file:///C:/x.html", "auren://settings"] {
        tell(&mut rt, &log, first, EngineEvent::Peek(url.into()));
        assert!(rt.state.browser().peeked().is_none(), "{url}");
    }
}

#[test]
fn a_kept_peek_keeps_its_page() {
    let (mut rt, log, ids) = sleek();
    tell(&mut rt, &log, ids[1], EngineEvent::Peek("https://c.example/".into()));
    let peek = rt.state.browser().peeked().unwrap().id();
    tell(&mut rt, &log, peek, EngineEvent::Committed("https://c.example/".into()));
    log.borrow_mut().orders.clear();
    click(&mut rt, "keep-peek");
    assert!(log.borrow().orders.is_empty(), "neither closed nor loaded again: {:?}", log.borrow().orders);
    assert_eq!((rt.state.browser().active(), rt.state.browser().all_tabs().count()), (peek, 3));
    assert!(rt.state.has_page(peek));
    assert_eq!(rt.state.browser().library.visits().count(), 1);
    // A link that opens a tab from a peek ends it.
    tell(&mut rt, &log, peek, EngineEvent::Peek("https://d.example/".into()));
    let second = rt.state.browser().peeked().unwrap().id();
    tell(&mut rt, &log, second, EngineEvent::OpenTab("https://e.example/".into()));
    assert!(rt.state.browser().peeked().is_none() && !rt.state.has_page(second));
    assert_eq!(url(&rt), "https://e.example/");
}

#[test]
fn quick_switch_lists_the_last_used_first() {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example")).unwrap();
    b.open_tab(web("https://b.example"));
    b.open_tab(web("https://c.example"));
    let work = b.add_workspace("Work");
    let ids: Vec<TabId> = b.workspace().tabs().iter().map(|t| t.id()).collect();
    b.select_workspace(work).unwrap();
    let far = b.active();
    b.navigate(far, web("https://far.example")).unwrap();
    let (mut rt, _) = with_engine(b);
    for id in [ids[0], ids[2], ids[1]] {
        rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(id), tx));
        rt.frame(FRAME);
    }
    // Twice is there and back.
    ctrl_shift(&mut rt, 'a');
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), ids[2]);
    ctrl_shift(&mut rt, 'a');
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), ids[1]);
    // Pressing it again goes further back, and Esc leaves everything as it was.
    ctrl_shift(&mut rt, 'a');
    ctrl_shift(&mut rt, 'a');
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), ids[0]);
    ctrl_shift(&mut rt, 'a');
    plain(&mut rt, Key::Escape);
    assert_eq!(rt.state.browser().active(), ids[0]);
    assert!(rt.find("finder").is_none());
    // Typing narrows it down at once, across workspaces.
    ctrl_shift(&mut rt, 'a');
    type_text(&mut rt, "far");
    let elsewhere = Mods { cmd: true, ..Mods::default() };
    press(&mut rt, Key::Enter, elsewhere);
    assert!(rt.state.browser().workspace().split().is_none(), "only tabs of one workspace go side by side");
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), far);
    let first = ids[0];
    rt.update(move |s: &mut Shell, tx| s.run(Command::SelectTab(first), tx));
    rt.frame(FRAME);
    ctrl_shift(&mut rt, 'a');
    type_text(&mut rt, "c.ex");
    press(&mut rt, Key::Enter, elsewhere);
    assert!(rt.state.browser().workspace().split().is_some_and(|split| split.right == ids[2]));
}

#[test]
fn quick_switch_keeps_private_tabs_to_themselves() {
    let (mut rt, _) = with_tabs(2);
    rt.update(|s: &mut Shell, tx| s.run(Command::NewPrivateTab, tx));
    rt.frame(FRAME);
    let private = rt.state.browser().active();
    rt.update(|s: &mut Shell, tx| s.run(Command::Open(web("https://secret.example")), tx));
    rt.frame(FRAME);
    ctrl_shift(&mut rt, 'a');
    assert!(rt.find("offer-0").is_none(), "no other private tab");
    plain(&mut rt, Key::Escape);
    rt.update(|s: &mut Shell, tx| s.run(Command::SelectIndex(0), tx));
    rt.frame(FRAME);
    ctrl_shift(&mut rt, 'a');
    type_text(&mut rt, "secret");
    plain(&mut rt, Key::Enter);
    assert_ne!(rt.state.browser().active(), private);
}

#[test]
fn a_workset_is_picked_saved_opened_and_undone() {
    let (mut rt, t) = with_tabs(4);
    ctrl_shift(&mut rt, 'w');
    assert_eq!(url(&rt), InternalPage::Worksets.url());
    // The workspace's name is there to be typed over.
    type_text(&mut rt, "Trip");
    click(&mut rt, &format!("pick-{}", t[1].get()));
    click(&mut rt, "save-workset");
    let sets = rt.state.browser().library.worksets();
    assert_eq!((sets.len(), sets[0].name(), sets[0].tabs().len()), (1, "Trip", 3));
    assert!(rt.find("making").is_none());

    click(&mut rt, "workset-0/open-own");
    assert_eq!(rt.state.browser().workspace().name(), "Trip");
    assert_eq!(rt.state.browser().workspace().tabs().len(), 3);
    click(&mut rt, "note-undo");
    assert_eq!(rt.state.browser().workspaces().len(), 1);
    assert!(rt.find("note").is_none());

    // Everything is open here already, so nothing comes twice.
    let before = rt.state.browser().workspace().tabs().len();
    click(&mut rt, "workset-0/open-here");
    assert_eq!(rt.state.browser().workspace().tabs().len(), before);

    rt.update(|s: &mut Shell, tx| s.run(Command::RemoveWorkset(0), tx));
    assert!(rt.state.browser().library.worksets().is_empty());
    rt.frame(FRAME);
    rest(&mut rt);
    click(&mut rt, "note-undo");
    assert_eq!(rt.state.browser().library.worksets()[0].name(), "Trip");
}

#[test]
fn the_note_leaves_by_itself() {
    let (mut rt, _) = with_tabs(2);
    ctrl_shift(&mut rt, 'w');
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().library.worksets()[0].name(), "Personal");
    assert!(rt.find("note").is_some());
    pass(&mut rt, 20);
    rest(&mut rt);
    assert!(rt.find("note").is_none());
}

#[test]
fn tabs_of_an_opened_workset_load_when_shown() {
    let mut b = Browser::default();
    for name in ["a", "b", "c"] {
        b.open_tab(web(&format!("https://{name}.example")));
    }
    b.library.add_workset(b.workset("Three", |_| true).unwrap());
    let (mut rt, log) = with_engine(b);
    log.borrow_mut().orders.clear();
    rt.update(|s: &mut Shell, tx| s.run(Command::OpenWorkset(0, true), tx));
    rt.frame(FRAME);
    assert_eq!(count(&log, "navigate"), 1);
}

#[test]
fn taking_back_what_was_opened_asks_when_something_was_typed_since() {
    let mut b = Browser::default();
    let ids = ["a", "b"].map(|name| b.open_tab(web(&format!("https://{name}.example/"))));
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    for id in ids {
        b.close_tab(id).unwrap();
    }
    let (mut rt, log) = with_engine(b);
    let there = |rt: &Runtime<Shell>| rt.state.browser().all_tabs().filter(|tab| tab.location().is_web()).count();
    drive(&mut rt, Command::OpenWorkset(0, false));
    assert_eq!(there(&rt), 2);
    let shown = rt.state.browser().active();
    drive(&mut rt, Command::Undo);
    tell(&mut rt, &log, shown, EngineEvent::Edited(true));
    assert!(rt.find("confirm").is_some(), "they could not be reopened");
    click(&mut rt, "confirm/cancel");
    assert_eq!(there(&rt), 2);
    drive(&mut rt, Command::Undo);
    tell(&mut rt, &log, shown, EngineEvent::Edited(true));
    click(&mut rt, "confirm/proceed");
    assert_eq!(there(&rt), 0, "it can still be taken back after a no");

    drive(&mut rt, Command::OpenWorkset(0, false));
    let shown = rt.state.browser().active();
    drive(&mut rt, Command::Undo);
    tell(&mut rt, &log, shown, EngineEvent::Edited(false));
    assert_eq!((there(&rt), rt.find("confirm").is_some()), (0, false), "nothing typed, nothing asked");
}

#[test]
fn a_new_tab_offers_to_go_on_with_a_workset() {
    let mut b = Browser::default();
    let ids = ["a", "b"].map(|name| b.open_tab(web(&format!("https://{name}.example/"))));
    b.library.add_workset(b.workset("Trip", |_| true).unwrap());
    b.close_tab(ids[0]).unwrap();
    b.open_tab(Location::from_url("auren://newtab").unwrap());
    let (mut rt, _) = with_engine(b);
    assert!(rt.find_by_role("button", "Resume Trip, 1 of 2 tabs open").is_ok());
    click(&mut rt, "resume");
    let open: Vec<&str> = rt.state.browser().workspace().tabs().iter().map(|tab| tab.location().url()).collect();
    assert_eq!(open.iter().filter(|url| **url == "https://a.example/").count(), 1);
    assert_eq!(open.iter().filter(|url| **url == "https://b.example/").count(), 1);
    ctrl(&mut rt, 't');
    rest(&mut rt);
    assert!(rt.find("resume").is_none(), "nothing of it is missing");
}

#[test]
fn a_low_window_scrolls_to_the_rest_of_a_new_tab() {
    let mut b = Browser::default();
    for name in ["a", "b", "c", "d"] {
        b.library.record_visit(&format!("https://{name}.example/"), name, 1_782_000_000);
        b.library.toggle_bookmark(&format!("https://{name}.example/"), name);
    }
    b.library.record_visit("https://e.example/", "e", 1_782_000_000);
    b.prefs.note = true;
    let mut rt = open_with(Shell::new(b, None, None), (720.0, 480.0));
    let place = |rt: &Runtime<Shell>, key: &str| rt.presented(key).unwrap().0;
    assert!(place(&rt, "clock")[1] > 32.0, "the top is in view");
    let end = |rt: &Runtime<Shell>| place(rt, "note-card")[1] + place(rt, "note-card")[3];
    let stage = place(&rt, "stage")[1] + place(&rt, "stage")[3];
    assert!(end(&rt) > stage, "the end is not");
    let (x, y) = rt.find("clock").unwrap();
    rt.wheel(x, y, -2000.0);
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(end(&rt) < stage, "but can be scrolled to");
}

#[test]
fn a_site_kept_awake_never_pauses_until_let_go() {
    let (mut rt, log, id) = one_page();
    let here = auren_core::site(rt.state.browser().tab(id).unwrap().location().url()).to_owned();
    let (on, off) = (Command::SetAwake(here.clone(), true), Command::SetAwake(here, false));
    rt.update(move |s: &mut Shell, tx| s.run(on, tx));
    hide_page(&mut rt, Memory::Saver);
    pass(&mut rt, 5000);
    assert_eq!(count(&log, "pause"), 0);
    rt.update(move |s: &mut Shell, tx| s.run(off, tx));
    pass(&mut rt, 100);
    assert_eq!(count(&log, "pause"), 1);
}

#[test]
fn new_tabs_can_go_without_shortcuts() {
    let mut b = Browser::default();
    b.library.toggle_bookmark("https://a.example", "A");
    let mut rt = open_with(Shell::new(b, None, None), SIZE);
    assert!(rt.find("favourites").is_some());
    rt.update(|s: &mut Shell, tx| s.run(Command::SetShortcuts(false), tx));
    rt.frame(FRAME);
    rest(&mut rt);
    assert!(rt.find("favourites").is_none());
}

/// Rune's own rules: names, roles, sizes to press, one thing in focus.
#[test]
fn every_surface_passes_the_accessibility_audit() {
    let mut wrong = Vec::new();
    let mut look = |rt: &mut Runtime<Shell>, place: &str| {
        rt.frame(FRAME);
        rest(rt);
        // Rows of the palette and of menus are reached with the arrows while the field or the menu keeps the keyboard.
        let rows = |issue: &str| {
            issue.contains("FocusRoleMismatch") && (issue.contains("\"offer-") || issue.contains("\"menu-"))
        };
        let found = rt.a11y_audit().into_iter().map(|issue| format!("{place}: {issue:?}"));
        wrong.extend(found.filter(|issue| !rows(issue)));
    };
    let (mut rt, log, ids) = sleek();
    look(&mut rt, "page alone");
    ctrl(&mut rt, 'b');
    look(&mut rt, "floating sidebar");
    ctrl(&mut rt, 'b');
    tell(&mut rt, &log, ids[1], EngineEvent::Peek("https://c.example/".into()));
    look(&mut rt, "peek");
    plain(&mut rt, Key::Escape);

    let (mut rt, log, id, _) = shielded();
    let grant = |permission, allowed| Grant { origin: "https://a.example".into(), permission, allowed };
    let grants = vec![grant(Permission::Camera, true), grant(Permission::Windows, false)];
    tell(&mut rt, &log, id, EngineEvent::Grants(grants));
    for (command, card) in
        [(Command::ShowSite, "site-panel"), (Command::ShowShield, "shield-panel"), (Command::ClearThisSite, "confirm")]
    {
        drive(&mut rt, command);
        assert!(rt.find(card).is_some(), "{card}");
        look(&mut rt, card);
        plain(&mut rt, Key::Escape);
    }
    click(&mut rt, "workspace");
    look(&mut rt, "workspace menu");
    plain(&mut rt, Key::Escape);
    let (x, y) = rt.find(&format!("tab-{}", id.get())).unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    look(&mut rt, "tab menu");
    assert!(rt.find("menu-0").is_some());

    let (mut rt, _) = with_tabs(3);
    look(&mut rt, "sidebar");
    for (key, place) in [('k', "palette"), ('l', "address"), ('f', "find")] {
        ctrl(&mut rt, key);
        look(&mut rt, place);
        plain(&mut rt, Key::Escape);
    }
    ctrl_shift(&mut rt, 'a');
    look(&mut rt, "quick switch");
    plain(&mut rt, Key::Escape);
    for page in InternalPage::ALL {
        rt.update(move |s: &mut Shell, tx| s.run(Command::ShowPage(page), tx));
        look(&mut rt, page.url());
    }
    for browser in [untidy(), Browser::default()] {
        let mut rt = open_with(Shell::new(browser, None, None), SIZE);
        drive(&mut rt, Command::PreviewTidy);
        look(&mut rt, "tidy");
    }
    assert!(wrong.is_empty(), "{} found:\n{}", wrong.len(), wrong.join("\n"));
}

/// Every state a tab can be in keeps its close button, beside the sound button and never under it.
#[test]
fn a_tab_that_plays_can_still_be_closed() {
    let (mut rt, log) = with_engine({
        let mut b = Browser::default();
        b.navigate(b.active(), web("https://a.example")).unwrap();
        b.open_tab(web("https://b.example"));
        b
    });
    let ids: Vec<TabId> = rt.state.browser().workspace().tabs().iter().map(|t| t.id()).collect();
    log.borrow_mut().edited = Some(false);
    let controls = format!("tab-{}/controls", ids[0].get());
    click(&mut rt, &format!("tab-{}", ids[0].get()));
    click(&mut rt, &format!("tab-{}", ids[1].get()));
    let mut column = None;
    for (playing, muted) in [(true, false), (true, true), (false, true), (false, false)] {
        tell(&mut rt, &log, ids[0], EngineEvent::Sound { playing, muted });
        let (close, _) = rt.presented(&format!("{controls}/close")).expect("close is always there");
        assert!(close[2] >= 28.0 && close[3] >= 28.0, "large enough to hit: {close:?}");
        assert_eq!(*column.get_or_insert(close), close, "the page's sound moves nothing");
        if let Some((sound, _)) = rt.presented(&format!("{controls}/sound")) {
            assert!(sound[2] >= 28.0 && sound[0] + sound[2] <= close[0], "{sound:?} overlaps {close:?}");
        }
    }
    tell(&mut rt, &log, ids[0], EngineEvent::Sound { playing: true, muted: false });
    log.borrow_mut().orders.clear();
    click(&mut rt, &format!("{controls}/close"));
    assert_eq!(rt.state.browser().active(), ids[1], "closing a tab behind does not choose it");
    assert!(rt.state.browser().tab(ids[0]).is_none());
    assert_eq!(log.borrow().orders, [format!("close {}", ids[0].get())], "and mutes nothing");
}

#[test]
fn close_shows_on_the_tab_in_use_under_the_pointer_and_with_the_keyboard() {
    let (mut rt, t) = with_tabs(3);
    let seen = |rt: &Runtime<Shell>, id: TabId| rt.presented(&format!("tab-{}/controls/close", id.get())).unwrap().1;
    assert_eq!([seen(&rt, t[0]), seen(&rt, t[1]), seen(&rt, t[2])], [0.0, 0.0, 1.0], "the one in use");
    let (x, y) = rt.find(&format!("tab-{}", t[0].get())).unwrap();
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    rest(&mut rt);
    assert_eq!([seen(&rt, t[0]), seen(&rt, t[1])], [1.0, 0.0], "and the one under the pointer");
    focus(&mut rt, &format!("tab-{}", t[1].get()));
    rest(&mut rt);
    assert_eq!(seen(&rt, t[1]), 1.0, "and the one the keyboard is on");
    rt.pointer_move(900.0, 400.0);
    drive(&mut rt, Command::SetCloseShown(true));
    assert!(seen(&rt, t[0]) > 0.5, "or every one, for whoever wants that");
}

#[test]
fn close_buttons_come_to_the_pointer_when_tabs_close_in_a_row() {
    let (mut rt, t) = with_tabs(5);
    let place = rt.find(&format!("tab-{}/controls/close", t[1].get())).unwrap();
    for _ in 0..3 {
        rt.pointer_move(place.0, place.1);
        rt.frame(FRAME);
        rest(&mut rt);
        rt.pointer_down(place.0, place.1);
        rt.pointer_up(place.0, place.1);
        rt.frame(FRAME);
        rest(&mut rt);
    }
    let left: Vec<TabId> = rt.state.browser().workspace().tabs().iter().map(|t| t.id()).collect();
    assert_eq!(left, [t[0], t[4]]);
    assert_eq!(rt.state.browser().active(), t[4]);
}

#[test]
fn a_press_on_close_or_mute_never_drags_the_tab() {
    let (mut rt, t) = with_tabs(3);
    let (x, y) = rt.find(&format!("tab-{}/controls/close", t[0].get())).unwrap();
    rt.pointer_down(x, y);
    for dy in [20.0, 50.0, 80.0] {
        rt.pointer_move(x, y + dy);
        rt.frame(FRAME);
    }
    rt.pointer_up(x, y + 80.0);
    rt.frame(FRAME);
    rest(&mut rt);
    let order: Vec<TabId> = rt.state.browser().workspace().tabs().iter().map(|t| t.id()).collect();
    assert_eq!(order, t, "nothing moved and nothing closed");
}

#[test]
fn a_pinned_tab_is_not_lost_by_closing_it() {
    let (mut rt, log, id) = one_page();
    log.borrow_mut().edited = Some(false);
    drive(&mut rt, Command::SetPinned(id, true));
    tell(&mut rt, &log, id, EngineEvent::Finished);
    log.borrow_mut().orders.clear();
    ctrl(&mut rt, 'w');
    assert!(rt.state.browser().tab(id).is_some(), "it keeps its place");
    assert_eq!(log.borrow().orders, [format!("close {}", id.get())], "and gives up its page");
    click(&mut rt, &format!("tab-{}", id.get()));
    assert_eq!(rt.state.browser().active(), id);
}

#[test]
fn tabs_answer_to_the_keyboard() {
    let (mut rt, t) = with_tabs(3);
    let key = format!("tab-{}", t[1].get());
    click(&mut rt, &key);
    let alt_shift = Mods { alt: true, shift: true, ..Mods::NONE };
    focus(&mut rt, &key);
    press(&mut rt, Key::Up, alt_shift);
    assert_eq!(rt.state.browser().workspace().tabs()[0].id(), t[1]);
    focus(&mut rt, &key);
    press(&mut rt, Key::Function(10), Mods { shift: true, ..Mods::NONE });
    assert!(rt.find("menu-0").is_some(), "Shift F10 opens the menu");
    plain(&mut rt, Key::Escape);
    focus(&mut rt, &key);
    plain(&mut rt, Key::Delete);
    assert!(rt.state.browser().tab(t[1]).is_none());
}

#[test]
fn ctrl_tab_goes_back_through_the_last_used() {
    let (mut rt, t) = with_tabs(4);
    for i in [0, 2, 1] {
        click(&mut rt, &format!("tab-{}", t[i].get()));
    }
    let next = |rt: &mut Runtime<Shell>| press(rt, Key::Tab, Mods { cmd: true, ..Mods::NONE });
    next(&mut rt);
    assert_eq!(rt.state.browser().active(), t[2]);
    next(&mut rt);
    assert_eq!(rt.state.browser().active(), t[0], "again soon goes further back");
    moment(&mut rt, 1.5);
    next(&mut rt);
    assert_eq!(rt.state.browser().active(), t[1], "later it is the one the walk began from");
}

#[test]
fn shortcuts_can_be_changed_cleared_and_restored() {
    let (mut rt, t) = with_tabs(3);
    let alt = Mods { alt: true, ..Mods::NONE };
    drive(&mut rt, Command::AskKeys("tab.close"));
    ctrl(&mut rt, 't');
    assert_eq!(rt.state.browser().workspace().tabs().len(), 3, "keys being asked for do nothing");
    plain(&mut rt, Key::Escape);
    drive(&mut rt, Command::AskKeys("tab.close"));
    press(&mut rt, Key::Text("q".into()), alt);
    press(&mut rt, Key::Text("q".into()), alt);
    assert!(rt.state.browser().tab(t[2]).is_none(), "the new keys close a tab");
    ctrl(&mut rt, 'w');
    assert_eq!(rt.state.browser().workspace().tabs().len(), 2, "the old ones no longer do");
    drive(&mut rt, Command::ResetKeys(None));
    ctrl(&mut rt, 'w');
    assert_eq!(rt.state.browser().workspace().tabs().len(), 1);
}

#[test]
fn gestures_do_what_they_are_set_to() {
    let (mut rt, log, id) = one_page();
    let drag = EngineEvent::Gesture(auren_ui::Direction::Down);
    tell(&mut rt, &log, id, drag.clone());
    assert_eq!(rt.state.browser().workspace().tabs().len(), 2, "off until asked for");
    drive(&mut rt, Command::SetGestures(true));
    tell(&mut rt, &log, id, EngineEvent::Dragging(Some(([600.0, 300.0], [604.0, 420.0]))));
    assert!(rt.find("gesture").is_some(), "says what letting go does");
    tell(&mut rt, &log, id, EngineEvent::Dragging(None));
    assert!(rt.find("trail").is_none());
    tell(&mut rt, &log, id, drag.clone());
    assert_eq!(rt.state.browser().workspace().tabs().len(), 3);
    drive(&mut rt, Command::SetGesture("down", ""));
    drive(&mut rt, Command::SelectTab(id));
    tell(&mut rt, &log, id, drag);
    assert_eq!(rt.state.browser().workspace().tabs().len(), 3);
}

#[test]
fn immersive_leaves_only_the_page_and_brings_the_address_on_demand() {
    let (mut rt, log, _) = sleek();
    drive(&mut rt, Command::ToggleImmersive);
    moment(&mut rt, 4.0);
    whole_page(&rt);
    assert!(rt.find("crown").is_none(), "nothing is over the page");
    let id = rt.state.browser().active();
    tell(&mut rt, &log, id, EngineEvent::Asking);
    moment(&mut rt, 0.5);
    assert!(rt.find("crown").is_some(), "a page that asks for something is named");
    whole_page(&rt);
    moment(&mut rt, 4.0);
    assert!(rt.find("crown").is_none());
    rt.pointer_move(640.0, 1.0);
    moment(&mut rt, 0.8);
    assert!(rt.find("crown").is_some(), "the top edge brings it");
    rt.pointer_move(640.0, 500.0);
    moment(&mut rt, 1.5);
    assert!(rt.find("crown").is_none());
    // On the window's rim Windows has the pointer, and the engine tells of it.
    tell(&mut rt, &log, id, EngineEvent::Rim(true));
    moment(&mut rt, 0.8);
    assert!(rt.find("crown").is_some());
    tell(&mut rt, &log, id, EngineEvent::Rim(false));
    moment(&mut rt, 1.5);
    assert!(rt.find("crown").is_none());
    // Announced while the pointer is there, it still goes once the pointer does.
    tell(&mut rt, &log, id, EngineEvent::Asking);
    tell(&mut rt, &log, id, EngineEvent::Rim(true));
    moment(&mut rt, 4.0);
    assert!(rt.find("crown").is_some());
    tell(&mut rt, &log, id, EngineEvent::Rim(false));
    moment(&mut rt, 1.5);
    assert!(rt.find("crown").is_none());
    assert_eq!(rt.state.browser().prefs.sidebar(), SidebarMode::Immersive);
    drive(&mut rt, Command::ToggleImmersive);
    assert_eq!(rt.state.browser().prefs.sidebar(), SidebarMode::Sleek);
}

#[test]
fn closing_many_tabs_can_be_undone() {
    let (mut rt, t) = with_tabs(6);
    drive(&mut rt, Command::CloseOthers(t[5]));
    assert_eq!(rt.state.browser().workspace().tabs().len(), 1);
    click(&mut rt, "note-undo");
    assert_eq!(rt.state.browser().workspace().tabs().len(), 6);
}

/// A page with a Shield whose handle the test keeps.
fn shielded() -> (Runtime<Shell>, Rc<RefCell<Log>>, TabId, Shield) {
    let (mut rt, log, id) = one_page();
    let shield = Shield::in_memory(auren_shield::Settings::default());
    let given = shield.clone();
    rt.update(move |s: &mut Shell, _| s.set_shield(given));
    rt.frame(FRAME);
    (rt, log, id, shield)
}

#[test]
fn shield_shows_what_it_blocked_and_can_be_turned_off_for_a_site() {
    let (mut rt, log, id, shield) = shielded();
    let stopped = |host: &str, why, times| Stopped { host: host.into(), why, times };
    let hosts = vec![stopped("ads.example", Reason::Ad, 7), stopped("t.example", Reason::Tracker, 5)];
    tell(&mut rt, &log, id, EngineEvent::Blocked(Tally { blocked: 12, trackers: 5, hosts }));
    click(&mut rt, "shield");
    assert_eq!(std::mem::take(&mut log.borrow_mut().orders), [format!("count-hidden {}", id.get())]);
    tell(&mut rt, &log, id, EngineEvent::Hidden(3));
    assert!(["blocked", "trackers", "hidden"].iter().all(|figure| rt.find(figure).is_some()));
    assert!(rt.find("shield-panel").is_some());
    assert!(rt.find("blocked-hosts").is_some());
    assert!(rt.find("shield-stale").is_none());
    click(&mut rt, "Shield on this site");
    assert!(shield.look().settings.sites.contains("a.example"));
    assert!(shield.filter().excepts("https://a.example/"));
    click(&mut rt, "shield-reload");
    assert_eq!(log.borrow().orders, [format!("reload {}", id.get())]);
    tell(&mut rt, &log, id, EngineEvent::Started);
    drive(&mut rt, Command::ShowShield);
    assert!(rt.find("shield-stale").is_none(), "the new page was loaded under the new settings");
    click(&mut rt, "Shield on this site");
    assert!(shield.look().settings.sites.is_empty());
    plain(&mut rt, Key::Escape);
    assert!(rt.find("shield-panel").is_none());
}

#[test]
fn the_panel_says_why_a_list_is_late() {
    let (mut rt, ..) = one_page();
    let late = |error: Option<&str>| {
        let mut settings = auren_shield::Settings::default();
        let error = error.map(str::to_owned);
        let state = ListState { enabled: true, updated: 1_782_000_000, error, ..ListState::default() };
        settings.lists.insert("easylist".into(), state);
        Shield::in_memory(settings)
    };
    for (shield, says) in [(late(None), false), (late(Some("The server could not be reached.")), true)] {
        rt.update(move |s: &mut Shell, _| s.set_shield(shield));
        drive(&mut rt, Command::ShowShield);
        assert_eq!(rt.find("shield-late").is_some(), says);
        drive(&mut rt, Command::Dismiss);
    }
}

#[test]
fn a_site_is_fixed_in_one_click_and_nothing_typed_is_lost() {
    let (mut rt, log, id, shield) = shielded();
    let n = id.get();
    let orders = |log: &Rc<RefCell<Log>>| std::mem::take(&mut log.borrow_mut().orders);
    let paused = || shield.filter().excepts("https://a.example/") && shield.look().settings.sites.is_empty();
    drive(&mut rt, Command::ShowShield);
    orders(&log);
    click(&mut rt, "shield-fix");
    assert!(paused(), "for now, and written nowhere");
    assert_eq!(orders(&log), [format!("ask-edited {n}")]);
    tell(&mut rt, &log, id, EngineEvent::Edited(false));
    assert_eq!(orders(&log), [format!("reload {n}")]);
    // An answer nobody waits for changes nothing.
    tell(&mut rt, &log, id, EngineEvent::Edited(false));
    assert!(orders(&log).is_empty());
    click(&mut rt, "note-undo");
    assert!(!paused());
    let before = log.borrow().unfocused;
    tell(&mut rt, &log, id, EngineEvent::Edited(true));
    assert!(log.borrow().unfocused > before, "or Enter would go to the page under the question");
    assert_eq!(orders(&log), [format!("ask-edited {n}")], "something was typed, so it asks first");
    click(&mut rt, "confirm/cancel");
    assert!(orders(&log).is_empty());
    drive(&mut rt, Command::FixSite(true));
    tell(&mut rt, &log, id, EngineEvent::Edited(true));
    orders(&log);
    click(&mut rt, "confirm/proceed");
    assert_eq!(orders(&log), [format!("reload {n}")]);
    drive(&mut rt, Command::ShowShield);
    click(&mut rt, "shield-restore");
    assert!(!paused());
}

#[test]
fn closing_many_asks_only_when_something_typed_would_be_lost() {
    // Nothing is typed, something is, or a page does not answer.
    for case in 0..3 {
        let (mut rt, log, first) = one_page();
        for i in 0..2 {
            drive(&mut rt, Command::OpenInNewTab(web(&format!("https://{i}.example"))));
            drive(&mut rt, Command::SelectRelative(1));
        }
        let ids: Vec<TabId> = rt.state.browser().workspace().tabs().iter().map(|tab| tab.id()).collect();
        let loaded: Vec<TabId> = ids.iter().copied().filter(|id| *id != first && rt.state.has_page(*id)).collect();
        assert_eq!(loaded.len(), 2);
        let there = |rt: &Runtime<Shell>| rt.state.browser().workspace().tabs().len();
        drive(&mut rt, Command::CloseOthers(first));
        assert_eq!((count(&log, "ask-edited"), there(&rt)), (2, ids.len()), "it looks first");
        tell(&mut rt, &log, loaded[0], EngineEvent::Edited(false));
        if case < 2 {
            tell(&mut rt, &log, loaded[1], EngineEvent::Edited(case == 1));
        } else {
            rt.frame(0.4);
        }
        assert_eq!(rt.find("confirm").is_some(), case > 0);
        if case > 0 {
            assert_eq!(there(&rt), ids.len());
            click(&mut rt, "confirm/cancel");
            assert_eq!(there(&rt), ids.len());
            drive(&mut rt, Command::CloseOthers(first));
            loaded.iter().for_each(|id| tell(&mut rt, &log, *id, EngineEvent::Edited(true)));
            click(&mut rt, "confirm/proceed");
        }
        assert_eq!(there(&rt), 1);
    }
}

#[test]
fn a_private_tab_writes_no_site_into_shield() {
    let (mut rt, log, _, shield) = shielded();
    drive(&mut rt, Command::NewPrivateTab);
    drive(&mut rt, Command::Open(web("https://secret.example")));
    let id = rt.state.browser().active();
    tell(&mut rt, &log, id, EngineEvent::Started);
    drive(&mut rt, Command::SetShieldHere(false));
    assert!(shield.is_paused("secret.example"), "off until Auren closes");
    assert!(shield.look().settings.sites.is_empty(), "and written nowhere");
    drive(&mut rt, Command::PickElement);
    assert!(rt.find("picking").is_none(), "a rule would name the site");
}

#[test]
fn something_pointed_at_is_tried_out_kept_and_taken_back() {
    let (mut rt, log, id, shield) = shielded();
    let n = id.get();
    let pick = || EngineEvent::Picked(Some(Pick { selector: "div.promo".into(), count: 2 }));
    drive(&mut rt, Command::PickElement);
    assert!(rt.find("picking").is_some());
    tell(&mut rt, &log, id, pick());
    assert!(rt.find("picked").is_some());
    plain(&mut rt, Key::Escape);
    assert!(rt.find("picked").is_none());
    assert!(shield.look().settings.rules.is_empty(), "called off");
    assert_eq!(log.borrow().orders, [format!("pick {n}"), format!("hide {n} div.promo"), format!("hide {n} nothing")]);
    drive(&mut rt, Command::PickElement);
    tell(&mut rt, &log, id, pick());
    click(&mut rt, "pick-keep");
    assert_eq!(shield.look().settings.rules, ["a.example##div.promo"]);
    click(&mut rt, "note-undo");
    assert!(shield.look().settings.rules.is_empty());
    // An answer nobody waits for any more changes nothing.
    tell(&mut rt, &log, id, pick());
    assert!(rt.find("picked").is_none());
    // Leaving the tab calls it off.
    drive(&mut rt, Command::PickElement);
    log.borrow_mut().orders.clear();
    drive(&mut rt, Command::NewTab);
    assert!(log.borrow().orders.contains(&format!("cancel-pick {n}")));
}

#[test]
fn shields_page_sets_levels_and_rules() {
    let shield = Shield::in_memory(auren_shield::Settings::default());
    let mut shell = Shell::default();
    shell.set_shield(shield.clone());
    // Tall enough for the whole page.
    let mut rt = open_with(shell, (1280.0, 2400.0));
    drive(&mut rt, Command::ShowPage(InternalPage::Shield));
    assert!(rt.find("notice").is_none());
    click(&mut rt, "Aggressive");
    assert!(shield.look().settings.aggressive);
    assert!(rt.find("notice").is_some(), "it says what it breaks");
    click(&mut rt, "Aggressive");
    assert!(!shield.look().settings.aggressive);
    click(&mut rt, "rule");
    type_text(&mut rt, "||ads.example^");
    plain(&mut rt, Key::Enter);
    assert_eq!(shield.look().settings.rules, ["||ads.example^"]);
    click(&mut rt, "rule");
    type_text(&mut rt, "a.example##+js(evil)");
    plain(&mut rt, Key::Enter);
    assert_eq!(shield.look().settings.rules.len(), 1, "a script is not a rule Auren takes");
    drive(&mut rt, Command::RemoveShieldRule("||ads.example^".into()));
    assert!(shield.look().settings.rules.is_empty());
}

/// Profiles kept in memory, with what was asked of them.
#[derive(Clone, Default)]
struct People(Rc<RefCell<(Vec<Profile>, Vec<String>)>>);

impl Profiles for People {
    fn list(&self) -> Vec<Profile> {
        self.0.borrow().0.clone()
    }
    fn create(&mut self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("A profile needs a name.".into());
        }
        let id = format!("p{}", self.0.borrow().0.len());
        let made = Profile { id: id.clone(), name: name.into(), accent: 1, here: false, first: false };
        self.0.borrow_mut().0.push(made);
        Ok(id)
    }
    fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.0.borrow_mut().0.iter_mut().filter(|p| p.id == id).for_each(|p| p.name = name.into());
        Ok(())
    }
    fn set_accent(&mut self, id: &str, accent: u8) -> Result<(), String> {
        self.0.borrow_mut().0.iter_mut().filter(|p| p.id == id).for_each(|p| p.accent = accent);
        Ok(())
    }
    fn remove(&mut self, id: &str) -> Result<(), String> {
        self.0.borrow_mut().0.retain(|p| p.id != id);
        Ok(())
    }
    fn open(&mut self, id: &str) -> Result<(), String> {
        self.0.borrow_mut().1.push(id.into());
        Ok(())
    }
}

#[test]
fn profiles_are_made_opened_renamed_and_removed_only_after_asking() {
    let people = People::default();
    people.0.borrow_mut().0.push(Profile {
        id: "first".into(),
        name: "Personal".into(),
        accent: 0,
        here: true,
        first: true,
    });
    let mut shell = Shell::default();
    shell.set_profiles(Box::new(people.clone()));
    let mut rt = open_with(shell, SIZE);
    assert!(rt.find("profile").is_none(), "one profile needs no sign");
    drive(&mut rt, Command::ShowPage(InternalPage::Profiles));
    assert!(rt.find("open-profile").is_none(), "this window is open already");
    click(&mut rt, "create-profile");
    assert!(rt.find("profile-says").is_some(), "and says why nothing came of it");
    click(&mut rt, "new-profile");
    type_text(&mut rt, "Work");
    plain(&mut rt, Key::Enter);
    assert_eq!(people.0.borrow().1, ["p1"], "made and opened");
    assert!(rt.find("profile").is_some());
    click(&mut rt, "rename-profile");
    drive(&mut rt, Command::Dismiss);
    drive(&mut rt, Command::RemoveProfile("p1".into(), "Work".into()));
    assert_eq!(people.0.borrow().0.len(), 2, "asks first");
    plain(&mut rt, Key::Escape);
    assert_eq!(people.0.borrow().0.len(), 2);
    drive(&mut rt, Command::RemoveProfile("p1".into(), "Work".into()));
    click(&mut rt, "confirm/proceed");
    assert_eq!(people.0.borrow().0.len(), 1);
}

/// A store that remembers whether it was told to finish, and has one earlier day.
struct Shelf {
    log: Rc<RefCell<Vec<&'static str>>>,
    day: Option<SessionFile>,
    trouble: Option<String>,
}

impl Store for Shelf {
    fn save(&mut self, _: &Browser) {
        self.log.borrow_mut().push("save");
    }
    fn finish(&mut self) {
        self.log.borrow_mut().push("finish");
    }
    fn trouble(&mut self) -> Option<String> {
        self.trouble.take()
    }
    fn snapshots(&self) -> Vec<(u64, SessionFile)> {
        self.day.iter().map(|day| (1_782_000_000, day.clone())).collect()
    }
    fn forget_snapshots(&mut self) {
        self.day = None;
        self.log.borrow_mut().push("forget");
    }
}

#[test]
fn quitting_waits_a_moment_for_pages_to_say_where_they_are() {
    // They answer, they do not, or the person will not wait.
    for case in 0..3 {
        let (files, log) = (Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Log::default())));
        let mut b = Browser::default();
        let page = b.active();
        b.navigate(page, web("https://a.example/")).unwrap();
        let secret = b.open_private_tab();
        b.navigate(secret, web("https://b.example/")).unwrap();
        let shelf = Shelf { log: files.clone(), day: None, trouble: None };
        let mut rt = open_with(Shell::new(b, Some(Box::new(shelf)), Some(Box::new(Fake(log.clone())))), SIZE);
        log.borrow_mut().edited = Some(false);
        for id in [secret, page] {
            drive(&mut rt, Command::SelectTab(id));
            tell(&mut rt, &log, id, EngineEvent::Finished);
        }
        drive(&mut rt, Command::Quit);
        assert_eq!(count(&log, &format!("ask-scroll {}", page.get())), 1);
        assert_eq!(count(&log, "ask-scroll"), 1, "nothing of a private page is kept");
        assert!(!files.borrow().contains(&"finish"));
        match case {
            0 => tell(&mut rt, &log, page, EngineEvent::Scrolled([0, 900])),
            1 => drop(rt.frame(0.4)),
            _ => drive(&mut rt, Command::Quit),
        }
        assert_eq!(files.borrow().iter().filter(|done| **done == "finish").count(), 1, "case {case}");
        let kept = rt.state.browser().tab(page).unwrap().view.scroll;
        assert_eq!(kept, if case == 0 { [0, 900] } else { [0, 0] });
    }
}

#[test]
fn an_earlier_day_can_be_opened_and_goes_with_the_history() {
    let mut old = Browser::default();
    old.navigate(old.active(), web("https://old.example")).unwrap();
    old.open_tab(web("https://older.example"));
    let log = Rc::new(RefCell::new(Vec::new()));
    let shelf = Shelf { log: log.clone(), day: Some(old.session()), trouble: Some("The disk is full.".into()) };
    let mut b = Browser::default();
    b.library.record_visit("https://a.example", "A", 1);
    let mut rt = open_with(Shell::new(b, Some(Box::new(shelf)), None), SIZE);
    assert!(rt.find("alarm").is_some(), "trouble with files is not kept from anybody");
    click(&mut rt, "dismiss-alarm");
    assert!(rt.find("alarm").is_none());
    drive(&mut rt, Command::ShowPage(InternalPage::Worksets));
    click(&mut rt, "snapshot-0/open-snapshot");
    assert_eq!(rt.state.browser().workspaces().len(), 2);
    assert_eq!(rt.state.browser().workspace().tabs().len(), 2);
    drive(&mut rt, Command::ShowPage(InternalPage::Worksets));
    assert!(rt.find("snapshot-0").is_some());
    drive(&mut rt, Command::ClearHistory);
    click(&mut rt, "confirm/proceed");
    assert!(log.borrow().contains(&"forget"));
    drive(&mut rt, Command::Quit);
    let log = log.borrow();
    assert_eq!(log[log.len() - 2..], ["save", "finish"], "what is unsaved is on the disk before the process ends");
}

#[test]
fn several_tabs_are_chosen_and_handled_together() {
    let (mut rt, t) = with_tabs(6);
    let key = |id: TabId| format!("tab-{}", id.get());
    let ctrl = Mods { cmd: true, ..Mods::default() };
    click_with(&mut rt, &key(t[1]), ctrl);
    click_with(&mut rt, &key(t[3]), ctrl);
    assert_eq!(rt.state.browser().active(), t[5], "choosing does not go there");
    click_with(&mut rt, &key(t[3]), ctrl);
    drive(&mut rt, Command::CloseChosen);
    let left = |rt: &Runtime<Shell>| rt.state.browser().workspace().tabs().iter().map(|t| t.id()).collect::<Vec<_>>();
    assert_eq!(left(&rt), [t[0], t[2], t[3], t[4]], "the active one and the chosen one went, the other stayed");
    click(&mut rt, "note-undo");
    assert_eq!(left(&rt).len(), 6);
    // From the active one to another.
    drive(&mut rt, Command::SelectTab(t[2]));
    click_with(&mut rt, &key(t[4]), Mods { shift: true, ..Mods::default() });
    drive(&mut rt, Command::GroupChosen);
    plain(&mut rt, Key::Escape);
    let grouped = rt.state.browser().workspace().tabs().iter().filter(|t| t.group().is_some()).count();
    assert!(grouped >= 3, "{grouped}");
    // Going somewhere, or Escape, lets go of the choice.
    click_with(&mut rt, &key(t[0]), ctrl);
    plain(&mut rt, Key::Escape);
    let before = left(&rt).len();
    drive(&mut rt, Command::CloseChosen);
    assert_eq!(left(&rt).len(), before);
    click_with(&mut rt, &key(t[0]), ctrl);
    drive(&mut rt, Command::NewWorkspace);
    drive(&mut rt, Command::CloseChosen);
    assert_eq!(rt.state.browser().workspaces()[0].tabs().len(), before, "nothing out of sight is closed");
}

#[test]
fn the_address_field_does_sums_and_searches_with_own_engines() {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example")).unwrap();
    b.prefs.add_engine(auren_core::SearchEngine::read("w https://wiki.example/?q=%s").unwrap()).unwrap();
    let (mut rt, log) = with_engine(b);
    log.borrow_mut().orders.clear();
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "12 * 4");
    assert!(rt.find("offer-1").is_some());
    plain(&mut rt, Key::Down);
    plain(&mut rt, Key::Enter);
    assert!(log.borrow().orders.is_empty(), "the answer is copied and goes nowhere");
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "w rust");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://wiki.example/?q=rust");
    drive(&mut rt, Command::UseEngine("w".into()));
    ctrl(&mut rt, 'l');
    type_text(&mut rt, "just words");
    plain(&mut rt, Key::Enter);
    assert_eq!(url(&rt), "https://wiki.example/?q=just+words");
    drive(&mut rt, Command::RemoveEngine("w".into()));
    assert_eq!(rt.state.browser().prefs.search_name(), "DuckDuckGo");
}

/// Run by hand: `cargo test --release -p auren-ui --test shell what_a_frame_costs -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn what_a_frame_costs() {
    for tabs in [5, 50, 500] {
        let mut b = Browser::default();
        let marks = (0..5000).map(|i| auren_core::Bookmark {
            url: format!("https://site-{i}.example/page"),
            title: format!("Bookmark {i}"),
            folder: String::new(),
        });
        b.library.add_bookmarks(marks.collect());
        for i in 0..2000 {
            b.library.record_visit(&format!("https://site-{i}.example/page"), "A page", i * 4000);
        }
        for i in 0..tabs {
            b.open_tab(web(&format!("https://site-{i}.example/page")));
        }
        let (mut rt, _) = with_engine(b);
        rest(&mut rt);
        let time = |rt: &mut Runtime<Shell>, act: &mut dyn FnMut(&mut Runtime<Shell>, usize)| {
            let mut times: Vec<f64> = (0..200)
                .map(|i| {
                    act(rt, i);
                    let start = std::time::Instant::now();
                    rt.frame(FRAME);
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            (times[100], times[190])
        };
        let ids: Vec<TabId> = rt.state.browser().workspace().tabs().iter().map(|tab| tab.id()).collect();
        let fold = time(&mut rt, &mut |rt, i| {
            if i % 40 == 0 {
                rt.update(|s: &mut Shell, tx| s.run(Command::ToggleSidebar, tx));
            }
        });
        let switch = time(&mut rt, &mut |rt, i| {
            rt.update(|s: &mut Shell, tx| s.run(Command::SelectTab(ids[i % ids.len()]), tx));
        });
        println!(
            "{tabs} tabs: sidebar moving {:.2} ms, 95% {:.2}; switching {:.2}, 95% {:.2}",
            fold.0, fold.1, switch.0, switch.1
        );
    }
}

#[test]
fn a_link_from_another_program_opens_in_front_and_is_only_ever_a_page() {
    let mut rt = open(SIZE);
    let before = rt.state.browser().workspace().tabs().len();
    let link = |url: &str| Command::OpenLink(Location::from_url(url).unwrap());
    drive(&mut rt, link("https://a.example/"));
    let b = rt.state.browser();
    assert_eq!(b.workspace().tabs().len(), before + 1);
    assert_eq!(b.tab(b.active()).unwrap().location().url(), "https://a.example/");
    drive(&mut rt, link("auren://settings"));
    assert_eq!(rt.state.browser().workspace().tabs().len(), before + 1);
}
