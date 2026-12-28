//! Drives the real view without a window: input, time, and an engine that writes down what it is told.
#![allow(dead_code)] // Each file of tests uses a part of it.

use auren_core::{Browser, Location, SidebarMode, TabId, Tracking};
use auren_ui::{Command, Engine, EngineEvent, Opening, Permission, Placed, Process, Shell, app};
use rune::{Env, Key, KeyEvent, Mods, NativeView, Runtime, Waker};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

pub const FRAME: f64 = 1.0 / 60.0;
pub const SIZE: (f32, f32) = (1280.0, 800.0);

pub fn web(url: &str) -> Location {
    Location::from_url(url).unwrap()
}

pub fn open_with(shell: Shell, size: (f32, f32)) -> Runtime<Shell> {
    let mut rt =
        app(move || shell, Opening::Centered(None), true).headless_runtime(size, Env { system_dark: true, scale: 1.0 });
    rt.frame(0.0);
    rest(&mut rt);
    rt
}

pub fn open(size: (f32, f32)) -> Runtime<Shell> {
    open_with(Shell::default(), size)
}

/// A shell with web tabs `0.example`, `1.example`, …, the last one active, and no engine.
pub fn with_tabs(n: usize) -> (Runtime<Shell>, Vec<TabId>) {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://0.example")).unwrap();
    for i in 1..n {
        b.open_tab(web(&format!("https://{i}.example")));
    }
    let ids = b.workspace().tabs().iter().map(|t| t.id()).collect();
    (open_with(Shell::new(b, None, None), SIZE), ids)
}

/// Three pages of one site, one of them open twice, and one elsewhere that is in use.
pub fn untidy() -> Browser {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example/1")).unwrap();
    for url in ["https://a.example/2", "https://a.example/1", "https://a.example/3", "https://b.example/"] {
        b.open_tab(web(url));
    }
    b
}

/// Runs until nothing moves; returns how long that took.
#[track_caller]
pub fn rest(rt: &mut Runtime<Shell>) -> f64 {
    let mut t = 0.0;
    while rt.animating() {
        rt.frame(FRAME);
        t += FRAME;
        assert!(t < 5.0, "still animating after 5 s");
    }
    t
}

#[track_caller]
pub fn click(rt: &mut Runtime<Shell>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
    rest(rt);
}

pub fn press(rt: &mut Runtime<Shell>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(FRAME);
    rest(rt);
}

pub fn ctrl(rt: &mut Runtime<Shell>, c: char) {
    press(rt, Key::Command(c), Mods { cmd: true, ..Mods::default() });
}

pub fn ctrl_shift(rt: &mut Runtime<Shell>, c: char) {
    press(rt, Key::Command(c), Mods { cmd: true, shift: true, ..Mods::default() });
}

/// A press with keys held.
pub fn click_with(rt: &mut Runtime<Shell>, key: &str, mods: Mods) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.physical_key_input_with_modifier(rune::PhysicalInput::Modifiers(mods), None, None, None);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.physical_key_input_with_modifier(rune::PhysicalInput::Modifiers(Mods::default()), None, None, None);
    rt.frame(FRAME);
    rest(rt);
}

pub fn plain(rt: &mut Runtime<Shell>, key: Key) {
    press(rt, key, Mods::default());
}

pub fn type_text(rt: &mut Runtime<Shell>, text: &str) {
    for c in text.chars() {
        plain(rt, Key::Text(c.to_string()));
    }
}

pub fn width(rt: &Runtime<Shell>, key: &str) -> f32 {
    rt.presented(key).unwrap_or_else(|| panic!("{key} is laid out")).0[2]
}

pub fn url(rt: &Runtime<Shell>) -> String {
    rt.state.browser().active_tab().location().url().to_owned()
}

// With an engine.

#[derive(Default)]
pub struct Log {
    /// How often the keyboard was taken back from the page.
    pub unfocused: usize,
    /// The page last given the keyboard back.
    pub caret: Option<TabId>,
    pub orders: Vec<String>,
    /// What pages say at once when asked if something was typed. They do not answer if this is not set.
    pub edited: Option<bool>,
    /// The computer's memory, free and in all.
    pub memory: Option<(u64, u64)>,
    pub events: Vec<(TabId, EngineEvent)>,
    /// What is dragged over Auren's own controls.
    pub link: Option<auren_ui::CarriedLink>,
}

pub struct Fake(pub Rc<RefCell<Log>>);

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
    fn navigate(&mut self, tab: TabId, _: &NativeView, url: &str, private: bool) {
        self.note(format!("navigate {} {url}{}", tab.get(), if private { " private" } else { "" }));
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
    fn refocus(&mut self, tab: TabId) {
        self.0.borrow_mut().caret = Some(tab);
    }
    fn unfocus(&mut self) {
        self.0.borrow_mut().unfocused += 1;
    }
    fn set_muted(&mut self, tab: TabId, muted: bool) {
        self.note(format!("mute {} {muted}", tab.get()));
    }
    fn memory(&self) -> Option<(u64, u64)> {
        self.0.borrow().memory
    }
    fn pause_download(&mut self, id: u64) {
        self.note(format!("pause-download {id}"));
    }
    fn resume_download(&mut self, id: u64) {
        self.note(format!("resume-download {id}"));
    }
    fn set_download_folder(&mut self, folder: Option<&Path>) {
        self.note(format!("folder {folder:?}"));
    }
    fn list_grants(&mut self) {
        self.note("list-grants".into());
    }
    fn set_grant(&mut self, origin: &str, permission: Permission, allowed: Option<bool>) {
        self.note(format!("grant {origin} {} {allowed:?}", permission.name()));
    }
    fn forget_visits(&mut self, from: u64, to: u64) {
        self.note(format!("forget-visits {}", to - from));
    }
    fn forget_trails(&mut self) {
        self.note("forget-trails".into());
    }
    fn pick(&mut self, tab: TabId) {
        self.note(format!("pick {}", tab.get()));
    }
    fn cancel_pick(&mut self, tab: TabId) {
        self.note(format!("cancel-pick {}", tab.get()));
    }
    fn ask_edited(&mut self, tab: TabId) {
        let mut log = self.0.borrow_mut();
        match log.edited {
            Some(edited) => log.events.push((tab, EngineEvent::Edited(edited))),
            None => log.orders.push(format!("ask-edited {}", tab.get())),
        }
    }
    fn count_hidden(&mut self, tab: TabId) {
        self.note(format!("count-hidden {}", tab.get()));
    }
    fn try_hiding(&mut self, tab: TabId, selector: Option<&str>) {
        self.note(format!("hide {} {}", tab.get(), selector.unwrap_or("nothing")));
    }
    fn scroll_to(&mut self, tab: TabId, [x, y]: [i32; 2]) {
        self.note(format!("scroll {} {x} {y}", tab.get()));
    }
    fn ask_scroll(&mut self, tab: TabId) {
        self.note(format!("ask-scroll {}", tab.get()));
    }
    fn print(&mut self, _: TabId) {}
    fn find(&mut self, _: TabId, text: &str) {
        self.note(format!("find {text}"));
    }
    fn find_next(&mut self, _: TabId, forward: bool) {
        self.note(format!("find-next {forward}"));
    }
    fn pause(&mut self, tab: TabId) {
        self.note(format!("pause {}", tab.get()));
    }
    fn set_dark(&mut self, _: Option<bool>) {}
    fn carried(&self) -> Option<auren_ui::CarriedLink> {
        self.0.borrow().link.clone()
    }
    fn set_tracking(&mut self, _: Tracking) {}
    fn processes(&self) -> Vec<Process> {
        Vec::new()
    }
    fn cancel_download(&mut self, id: u64) {
        self.note(format!("cancel {id}"));
    }
    fn reveal(&mut self, path: &std::path::Path) {
        self.note(format!("reveal {}", path.display()));
    }
    fn clear_cache(&mut self) {
        self.note("clear-cache".into());
    }
    fn clear_site(&mut self, tab: TabId) {
        self.note(format!("clear-site {tab:?}"));
    }
    fn clear_site_data(&mut self) {
        self.note("clear".into());
    }
    fn place(&self, _: &[Placed], _: Option<auren_ui::Glass>) {}
    fn set_visible(&mut self, _: &[TabId]) {}
    fn poll(&mut self) -> Vec<(TabId, EngineEvent)> {
        std::mem::take(&mut self.0.borrow_mut().events)
    }
}

pub fn with_engine(browser: Browser) -> (Runtime<Shell>, Rc<RefCell<Log>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    let shell = Shell::new(browser, None, Some(Box::new(Fake(log.clone()))));
    (open_with(shell, SIZE), log)
}

/// One web tab with a page, and a blank tab after it. The web tab is active.
pub fn one_page() -> (Runtime<Shell>, Rc<RefCell<Log>>, TabId) {
    let mut b = Browser::default();
    let id = b.active();
    b.navigate(id, web("https://a.example")).unwrap();
    b.open_tab(Location::default());
    b.select_tab(id).unwrap();
    let (rt, log) = with_engine(b);
    log.borrow_mut().orders.clear();
    (rt, log, id)
}

pub fn tell(rt: &mut Runtime<Shell>, log: &Rc<RefCell<Log>>, id: TabId, event: EngineEvent) {
    log.borrow_mut().events.push((id, event));
    rt.frame(FRAME);
    rest(rt);
}

pub fn count(log: &Rc<RefCell<Log>>, order: &str) -> usize {
    log.borrow().orders.iter().filter(|o| o.starts_with(order)).count()
}

/// Lets this many seconds pass.
pub fn pass(rt: &mut Runtime<Shell>, seconds: u32) {
    for _ in 0..seconds / 10 {
        rt.frame(10.0);
    }
}

/// Two web tabs in Sleek mode, with the pointer on the page.
pub fn sleek() -> (Runtime<Shell>, Rc<RefCell<Log>>, Vec<TabId>) {
    let mut b = Browser::default();
    b.navigate(b.active(), web("https://a.example")).unwrap();
    b.open_tab(web("https://b.example"));
    b.prefs.set_sidebar(SidebarMode::Sleek);
    let ids = b.workspace().tabs().iter().map(|t| t.id()).collect();
    let (mut rt, log) = with_engine(b);
    rt.pointer_move(600.0, 400.0);
    rt.frame(FRAME);
    (rt, log, ids)
}

/// Lets a moment pass at sixty frames a second.
pub fn moment(rt: &mut Runtime<Shell>, seconds: f64) {
    for _ in 0..(seconds / FRAME).ceil() as usize {
        rt.frame(FRAME);
    }
}

pub fn left(rt: &Runtime<Shell>, key: &str) -> Option<f32> {
    rt.presented(key).map(|(rect, _)| rect[0])
}

pub fn drive(rt: &mut Runtime<Shell>, command: Command) {
    rt.update(move |s: &mut Shell, tx| s.run(command, tx));
    rt.frame(FRAME);
    rest(rt);
}

pub fn focus(rt: &mut Runtime<Shell>, key: &str) {
    let key = key.to_owned();
    rt.update(move |_: &mut Shell, tx| tx.focus(key, true));
    rt.frame(FRAME);
}
