//! Drives the real view headlessly: layout, input and state together.

use auren_core::{Appearance, Browser, InternalPage, Location, TabId, ThemePreference};
use auren_ui::{Command, Engine, EngineEvent, Opening, Placed, Shell, app};
use rune::{Env, Key, KeyEvent, Mods, NativeView, Runtime, Waker};
use std::cell::RefCell;
use std::rc::Rc;

const FRAME: f64 = 1.0 / 60.0;
const SIZE: (f32, f32) = (1280.0, 800.0);

fn web(url: &str) -> Location {
    Location::from_url(url).unwrap()
}

fn open_with(shell: Shell, size: (f32, f32)) -> Runtime<Shell> {
    let mut rt =
        app(move || shell, Opening::Centered(None)).headless_runtime(size, Env { system_dark: true, scale: 1.0 });
    rt.frame(0.0);
    rest(&mut rt);
    rt
}

fn open(size: (f32, f32)) -> Runtime<Shell> {
    open_with(Shell::default(), size)
}

/// A shell with web tabs `0.example`, `1.example`, …, the last one active, and no engine.
fn with_tabs(n: usize) -> (Runtime<Shell>, Vec<TabId>) {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://0.example")).unwrap();
    for i in 1..n {
        b.open_tab(web(&format!("https://{i}.example")));
    }
    let ids = b.workspace().tabs().iter().map(|t| t.id()).collect();
    (open_with(Shell::new(b, None, None), SIZE), ids)
}

/// Runs until nothing moves; returns how long that took.
#[track_caller]
fn rest(rt: &mut Runtime<Shell>) -> f64 {
    let mut t = 0.0;
    while rt.animating() {
        rt.frame(FRAME);
        t += FRAME;
        assert!(t < 5.0, "still animating after 5 s");
    }
    t
}

#[track_caller]
fn click(rt: &mut Runtime<Shell>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
    rest(rt);
}

fn press(rt: &mut Runtime<Shell>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(FRAME);
    rest(rt);
}

fn ctrl(rt: &mut Runtime<Shell>, c: char) {
    press(rt, Key::Command(c), Mods { cmd: true, ..Mods::default() });
}

fn ctrl_shift(rt: &mut Runtime<Shell>, c: char) {
    press(rt, Key::Command(c), Mods { cmd: true, shift: true, ..Mods::default() });
}

fn plain(rt: &mut Runtime<Shell>, key: Key) {
    press(rt, key, Mods::default());
}

fn type_text(rt: &mut Runtime<Shell>, text: &str) {
    for c in text.chars() {
        plain(rt, Key::Text(c.to_string()));
    }
}

fn width(rt: &Runtime<Shell>, key: &str) -> f32 {
    rt.presented(key).unwrap_or_else(|| panic!("{key} is laid out")).0[2]
}

fn url(rt: &Runtime<Shell>) -> String {
    rt.state.browser().active_tab().location().url().to_owned()
}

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
    assert!((width(&rt, "stage") - (SIZE.0 - shut)).abs() < 0.5, "the stage takes what the sidebar gave up");
}

#[test]
fn dragging_the_sidebar_edge_resizes_within_limits() {
    let mut rt = open(SIZE);
    rt.pointer_down(240.0, 400.0);
    for x in [250.0, 300.0, 320.0] {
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
    click(&mut rt, &format!("tab-{}/close", t[0].get()));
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
    let mut rt = open(SIZE);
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
        assert!((stage[0] + stage[2] - size.0).abs() < 0.5, "{size:?}: {stage:?}");
        assert!((stage[1] + stage[3] - size.1).abs() < 0.5, "{size:?}: {stage:?}");
    }
}

// With an engine.

#[derive(Default)]
struct Log {
    orders: Vec<String>,
    events: Vec<(TabId, EngineEvent)>,
}

struct Fake(Rc<RefCell<Log>>);

impl Fake {
    fn note(&self, order: String) {
        self.0.borrow_mut().orders.push(order);
    }
}

impl Engine for Fake {
    fn description(&self) -> String {
        "Fake".into()
    }
    fn attach(&mut self, _: Waker) {}
    fn navigate(&mut self, tab: TabId, _: &NativeView, url: &str) {
        self.note(format!("navigate {} {url}", tab.get()));
    }
    fn close(&mut self, tab: TabId) {
        self.note(format!("close {}", tab.get()));
    }
    fn back(&mut self, tab: TabId) {
        self.note(format!("back {}", tab.get()));
    }
    fn forward(&mut self, tab: TabId) {
        self.note(format!("forward {}", tab.get()));
    }
    fn reload(&mut self, tab: TabId) {
        self.note(format!("reload {}", tab.get()));
    }
    fn stop(&mut self, _: TabId) {}
    fn set_zoom(&mut self, tab: TabId, factor: f64) {
        self.note(format!("zoom {} {factor}", tab.get()));
    }
    fn focus(&mut self, _: TabId) {}
    fn unfocus(&mut self) {}
    fn place(&self, _: &[Placed]) {}
    fn set_visible(&mut self, _: &[TabId]) {}
    fn poll(&mut self) -> Vec<(TabId, EngineEvent)> {
        std::mem::take(&mut self.0.borrow_mut().events)
    }
}

fn with_engine(browser: Browser) -> (Runtime<Shell>, Rc<RefCell<Log>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    let shell = Shell::new(browser, None, Some(Box::new(Fake(log.clone()))));
    (open_with(shell, SIZE), log)
}

#[test]
fn pages_load_when_shown_and_close_with_their_tab() {
    let mut b = Browser::default();
    let blank = b.active();
    let hidden = b.open_tab(web("https://hidden.example"));
    b.select_tab(blank).unwrap();
    let (mut rt, log) = with_engine(b);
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
