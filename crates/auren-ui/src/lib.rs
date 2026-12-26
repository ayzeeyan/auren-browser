//! Auren's native interface: draws [`auren_core::Browser`] with Rune and turns input into commands.

mod command;
mod engine;
mod finder;
mod glyph;
mod overlay;
mod pages;
mod sidebar;
mod stage;
mod theme;
mod toolbar;
mod widgets;

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use auren_core::{
    Browser, InternalPage, Load, Location, Motion, Preferences, Step, TabId, ThemePreference, WindowFrame, WorkspaceId,
};
use rune::tok::motion;
use rune::{
    App, AppSpec, ColorScheme, Cx, El, Key, KeyEvent, NativeView, NativeViewDraw, TextEdit, Titlebar, Tx,
    WindowPlacement, col, row,
};

pub use command::{Command, ZoomStep};
pub use engine::{Engine, EngineEvent, Placed};
use finder::Finder;
use overlay::{Menu, MenuKind, Overlay};
use theme::Theme;

const SIZE: (f32, f32) = (1280.0, 800.0);
const MIN_SIZE: (f32, f32) = (720.0, 480.0);
/// Changes settle for this long before they are saved, so a burst costs one write.
const SAVE_AFTER: f64 = 1.0;

/// Where the browser's state is kept. Called at most once per [`SAVE_AFTER`], and once at exit.
pub trait Store {
    fn save(&mut self, browser: &Browser);
}

/// A web page's place in the window.
struct Page {
    slot: NativeView,
    /// The address the engine is at or was last sent to.
    url: String,
    zoom: f64,
}

struct TabDrag {
    from: usize,
    start_y: f32,
}

/// The window's state. Rune owns it on the UI thread; nothing is shared or locked.
#[derive(Default)]
pub struct Shell {
    browser: Browser,
    overlay: Option<Overlay>,
    rename: Option<(WorkspaceId, TextEdit)>,
    /// What the history and bookmarks pages are filtered by.
    filter: TextEdit,
    tab_drag: Option<TabDrag>,
    clock: String,
    clock_due: f64,
    engine: Option<Box<dyn Engine>>,
    pages: HashMap<TabId, Page>,
    store: Option<Box<dyn Store>>,
    unsaved_since: Option<f64>,
    started: bool,
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.save();
    }
}

impl Shell {
    pub fn new(browser: Browser, store: Option<Box<dyn Store>>, engine: Option<Box<dyn Engine>>) -> Self {
        let mut shell = Self::default();
        shell.browser = browser;
        shell.store = store;
        shell.engine = engine;
        shell.sync_pages();
        shell
    }

    pub fn browser(&self) -> &Browser {
        &self.browser
    }

    fn has_engine(&self) -> bool {
        self.engine.is_some()
    }

    fn engine_description(&self) -> Option<String> {
        self.engine.as_ref().map(|engine| engine.description())
    }

    fn slot(&self, id: TabId) -> Option<&NativeView> {
        self.pages.get(&id).map(|page| &page.slot)
    }

    /// The single entry point for pointer, keyboard and automation.
    ///
    /// Ids come from the frame the user acted on. If what they name has gone since, the command has
    /// nothing left to do.
    pub fn run(&mut self, command: Command, tx: &mut Tx) {
        // Destructive commands ask first; `confirm` runs them.
        let asks = match &command {
            Command::ClearHistory => self.browser.library.visits().next().is_some(),
            Command::DeleteWorkspace(id) => self
                .browser
                .workspaces()
                .iter()
                .any(|w| w.id() == *id && w.tabs().iter().any(|tab| !tab.location().is_new_tab())),
            _ => false,
        };
        if asks {
            self.overlay = Some(Overlay::Confirm(command));
            tx.motion(motion::SNAP);
            tx.focus("confirm/cancel", false);
            return;
        }
        self.overlay = None;
        self.apply(command, tx);
    }

    /// Runs the command the open confirmation asks about.
    fn confirm(&mut self, tx: &mut Tx) {
        if let Some(Overlay::Confirm(command)) = self.overlay.take() {
            self.apply(command, tx);
        }
    }

    fn apply(&mut self, command: Command, tx: &mut Tx) {
        let b = &mut self.browser;
        let active = b.active();
        match command {
            Command::NewTab => drop(b.open_tab(Location::default())),
            Command::SelectTab(id) => drop(b.select_tab(id)),
            Command::SelectRelative(offset) => b.select_relative(offset),
            Command::SelectIndex(index) => b.select_index(index),
            Command::SelectLast => b.select_last(),
            Command::CloseTab(id) => drop(b.close_tab(id)),
            Command::CloseActiveTab => drop(b.close_tab(active)),
            Command::CloseOthers(id) => drop(b.close_others(id)),
            Command::CloseAfter(id) => drop(b.close_after(id)),
            Command::Duplicate(id) => drop(b.duplicate_tab(id)),
            Command::SetPinned(id, pinned) => drop(b.set_pinned(id, pinned)),
            Command::ReopenTab => drop(b.reopen_tab()),
            Command::MoveToWorkspace(id, workspace) => drop(b.move_to_workspace(id, workspace)),

            Command::Open(location) => self.go(active, location),
            Command::OpenInNewTab(location) => drop(b.open_behind(active, location)),
            Command::ShowPage(page) => self.show_page(page),
            Command::Back => match b.go_back(active) {
                Some(Step::Engine) => self.with_engine(|engine| engine.back(active)),
                Some(Step::Moved) => self.catch_up(active),
                None => {}
            },
            Command::Forward => match b.go_forward(active) {
                Some(Step::Engine) => self.with_engine(|engine| engine.forward(active)),
                Some(Step::Moved) => self.catch_up(active),
                None => {}
            },
            Command::Reload => {
                if b.active_tab().location().is_web() {
                    let failed = matches!(b.active_tab().load, Load::Failed(_));
                    b.set_load(active, Load::Idle).ok();
                    if failed {
                        self.load(active);
                    } else {
                        self.with_engine(|engine| engine.reload(active));
                    }
                }
            }
            Command::Stop => self.with_engine(|engine| engine.stop(active)),
            Command::Zoom(step) => self.zoom(active, step),

            Command::NewWorkspace => {
                let id = b.add_workspace("New workspace");
                b.select_workspace(id).ok();
                self.start_rename(id, tx);
            }
            Command::SelectWorkspace(id) => drop(b.select_workspace(id)),
            Command::SelectWorkspaceIndex(index) => {
                if let Some(id) = b.workspaces().get(index).map(|w| w.id()) {
                    b.select_workspace(id).ok();
                }
            }
            Command::RenameWorkspace(id) => self.start_rename(id, tx),
            Command::SetAccent(id, accent) => drop(b.set_workspace_accent(id, accent)),
            Command::MoveWorkspace(id, index) => drop(b.move_workspace(id, index)),
            Command::DeleteWorkspace(id) => drop(b.delete_workspace(id)),

            Command::SplitNew => {
                if b.workspace().split().is_none() {
                    b.split_new();
                }
            }
            Command::SplitWith(id) => drop(b.split_with(id)),
            Command::ExitSplit => b.exit_split(),

            Command::ToggleBookmark => {
                let tab = b.active_tab();
                if tab.location().is_web() {
                    let (url, title) = (tab.location().url().to_owned(), tab.title().to_owned());
                    b.library.toggle_bookmark(&url, &title);
                }
            }
            Command::RemoveBookmark(url) => drop(b.library.remove_bookmark(&url)),
            Command::ClearHistory => b.library.clear_visits(),

            Command::ToggleSidebar => {
                b.prefs.sidebar_open = !b.prefs.sidebar_open;
                // One spring for the whole window, so every edge moves together.
                tx.motion(motion::GLIDE);
            }
            Command::ResetSidebarWidth => {
                b.prefs.sidebar_width = Preferences::SIDEBAR_DEFAULT;
                tx.motion(motion::GLIDE);
            }
            Command::ToggleFullScreen => tx.toggle_full_screen(),
            Command::EditAddress => {
                self.overlay = Some(Overlay::Finder(Box::new(Finder::address(b.active_tab().location()))));
                tx.motion(motion::SNAP);
                tx.focus(FINDER_INPUT, false);
            }
            Command::OpenPalette => {
                self.overlay = Some(Overlay::Finder(Box::new(Finder::palette())));
                tx.motion(motion::SNAP);
                tx.focus(FINDER_INPUT, false);
            }
            Command::Dismiss => self.focus_page(),

            Command::CycleTheme => self.set_theme(self.browser.prefs.theme.next(), tx),
            Command::SetTheme(theme) => self.set_theme(theme, tx),
            Command::SetMotion(motion) => b.prefs.motion = motion,
            Command::SetStartup(startup) => b.prefs.startup = startup,
            Command::SetSearch(search) => b.prefs.search = search,
            Command::SetClock(on) => b.prefs.clock = on,
        }
        if self.browser.active() != active {
            self.filter = TextEdit::default();
        }
        self.sync_pages();
        if self.overlay.is_some() || self.rename.is_some() {
            self.with_engine(|engine| engine.unfocus());
        }
        self.changed(tx);
    }

    fn set_theme(&mut self, theme: ThemePreference, tx: &mut Tx) {
        self.browser.prefs.theme = theme;
        tx.set_color_scheme(scheme(theme));
        tx.color_motion(motion::REFLOW);
    }

    /// Shows an internal page: the tab already on it, else this tab if blank, else a new one.
    fn show_page(&mut self, page: InternalPage) {
        let location = Location::Internal(page);
        let open = self.browser.workspace().tabs().iter().find(|t| *t.location() == location).map(|t| t.id());
        match open {
            Some(id) => drop(self.browser.select_tab(id)),
            None if self.browser.active_tab().location().is_new_tab() => self.go(self.browser.active(), location),
            None => drop(self.browser.open_tab(location)),
        }
    }

    fn open_menu(&mut self, kind: MenuKind, at: [f32; 2], tx: &mut Tx) {
        self.overlay = Some(Overlay::Menu(Menu::new(kind, at)));
        tx.motion(motion::SNAP);
    }

    fn start_rename(&mut self, id: WorkspaceId, tx: &mut Tx) {
        let Some(name) = self.browser.workspaces().iter().find(|w| w.id() == id).map(|w| w.name().to_owned()) else {
            return;
        };
        if !self.browser.prefs.sidebar_open {
            self.browser.prefs.sidebar_open = true;
            tx.motion(motion::GLIDE);
        }
        // Focused through the model: a menu that is closing hands focus back to its opener.
        let mut edit = TextEdit::new(name.as_str());
        edit.focused = true;
        edit.set_selection(0, name.len());
        self.rename = Some((id, edit));
    }

    fn finish_rename(&mut self, keep: bool, tx: &mut Tx) {
        if let Some((id, edit)) = self.rename.take()
            && keep
        {
            self.browser.rename_workspace(id, &edit.text).ok();
            self.changed(tx);
        }
    }

    // Saving.

    /// Notes that there is something to save.
    fn changed(&mut self, tx: &mut Tx) {
        if self.store.is_some() && self.unsaved_since.is_none() {
            self.unsaved_since = Some(tx.clock());
            tx.wake_after(Duration::from_secs_f64(SAVE_AFTER));
        }
    }

    fn save(&mut self) {
        self.unsaved_since = None;
        if let Some(store) = &mut self.store {
            store.save(&self.browser);
        }
    }

    // Web pages.

    fn with_engine(&mut self, order: impl FnOnce(&mut dyn Engine)) {
        if let Some(engine) = &mut self.engine {
            order(engine.as_mut());
        }
    }

    fn go(&mut self, id: TabId, location: Location) {
        let web = location.is_web();
        if self.browser.navigate(id, location).is_ok() && web {
            self.load(id);
        }
    }

    /// Sends the engine to the tab's address, making a page for it if there is none.
    fn load(&mut self, id: TabId) {
        let (Some(engine), Some(tab)) = (&mut self.engine, self.browser.tab(id)) else { return };
        let url = tab.location().url().to_owned();
        let page =
            self.pages.entry(id).or_insert_with(|| Page { slot: NativeView::new(), url: String::new(), zoom: 1.0 });
        engine.navigate(id, &page.slot, &url);
        page.url = url;
        self.browser.set_load(id, Load::Loading).ok();
    }

    /// After moving through a tab's own trail, brings its page to the address it stopped at.
    fn catch_up(&mut self, id: TabId) {
        let Some(tab) = self.browser.tab(id) else { return };
        if tab.location().is_web() && self.pages.get(&id).is_none_or(|page| page.url != tab.location().url()) {
            self.load(id);
        }
    }

    /// Makes pages match tabs: loads what has come on screen, drops what has closed.
    fn sync_pages(&mut self) {
        if self.engine.is_none() {
            return;
        }
        let shown: Vec<TabId> = match self.browser.workspace().split() {
            Some(split) => vec![split.left, split.right],
            None => vec![self.browser.active()],
        };
        let shown: Vec<TabId> =
            shown.into_iter().filter(|&id| self.browser.tab(id).is_some_and(|t| t.location().is_web())).collect();
        for &id in &shown {
            if !self.pages.contains_key(&id) {
                self.load(id);
            }
        }
        let closed: Vec<TabId> = self.pages.keys().copied().filter(|&id| self.browser.tab(id).is_none()).collect();
        for id in closed {
            self.pages.remove(&id);
            self.with_engine(|engine| engine.close(id));
        }
        self.with_engine(|engine| engine.set_visible(&shown));
    }

    /// Tells the engine where this frame put its pages.
    fn place_pages(&self, drawn: &[NativeViewDraw]) {
        let Some(engine) = &self.engine else { return };
        let placed: Vec<Placed> = drawn
            .iter()
            .filter_map(|draw| {
                let (&tab, _) = self.pages.iter().find(|(_, page)| page.slot.id() == draw.view_id)?;
                Some(Placed { tab, rect: draw.rect, live: !draw.inert && self.overlay.is_none() })
            })
            .collect();
        engine.place(&placed);
    }

    fn zoom(&mut self, id: TabId, step: ZoomStep) {
        const STEPS: [f64; 13] = [0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
        let Some(page) = self.pages.get_mut(&id) else { return };
        page.zoom = match step {
            ZoomStep::In => STEPS.into_iter().find(|&z| z > page.zoom + 0.001).unwrap_or(page.zoom),
            ZoomStep::Out => STEPS.into_iter().rev().find(|&z| z < page.zoom - 0.001).unwrap_or(page.zoom),
            ZoomStep::Reset => 1.0,
        };
        let zoom = page.zoom;
        self.with_engine(|engine| engine.set_zoom(id, zoom));
    }

    /// Hands the keyboard back to the page once nothing of Auren's needs it.
    fn focus_page(&mut self) {
        let id = self.browser.active();
        if self.pages.contains_key(&id) && self.browser.active_tab().location().is_web() {
            self.with_engine(|engine| engine.focus(id));
        }
    }

    fn engine_event(&mut self, id: TabId, event: EngineEvent, tx: &mut Tx) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let b = &mut self.browser;
        // Late news of a tab that has closed finds nothing to change.
        match event {
            EngineEvent::Url(url) => {
                b.set_web_url(id, &url).ok();
                if let Some(page) = self.pages.get_mut(&id) {
                    page.url = url;
                }
            }
            EngineEvent::Title(title) => {
                b.set_title(id, &title).ok();
                if let Some(tab) = b.tab(id).filter(|t| t.location().is_web()) {
                    let url = tab.location().url().to_owned();
                    b.library.retitle_visit(&url, &title);
                }
            }
            EngineEvent::Started => drop(b.set_load(id, Load::Loading)),
            EngineEvent::Finished => {
                b.set_load(id, Load::Idle).ok();
                if let Some(tab) = b.tab(id).filter(|t| t.location().url().starts_with("http")) {
                    let (url, title) = (tab.location().url().to_owned(), tab.page_title().unwrap_or("").to_owned());
                    b.library.record_visit(&url, &title, now);
                }
            }
            EngineEvent::Stopped => drop(b.set_load(id, Load::Idle)),
            EngineEvent::Failed(reason) => drop(b.set_load(id, Load::Failed(reason))),
            EngineEvent::History { back, forward } => drop(b.set_engine_history(id, back, forward)),
            EngineEvent::OpenTab(url) => {
                if let Some(location) = Location::from_url(&url).filter(Location::is_web)
                    && let Ok(new) = b.open_behind(id, location)
                {
                    b.select_tab(new).ok();
                    self.sync_pages();
                }
            }
            EngineEvent::Shortcut(command) => return self.run(command, tx),
            EngineEvent::Focused => {
                if b.active() != id && b.workspace().split().is_some_and(|s| s.contains(id)) {
                    b.select_tab(id).ok();
                }
            }
        }
        self.changed(tx);
    }
}

const FINDER_INPUT: &str = "finder-layer/finder/finder-field/finder-input";

fn scheme(theme: ThemePreference) -> ColorScheme {
    match theme {
        ThemePreference::System => ColorScheme::System,
        ThemePreference::Light => ColorScheme::Light,
        ThemePreference::Dark => ColorScheme::Dark,
    }
}

/// Runs before the focused control sees the key.
fn on_key_capture(s: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    if s.rename.is_some() && event.key == Key::Escape {
        s.finish_rename(false, tx);
        return true;
    }
    let step = match event.key {
        Key::Up => Some(-1),
        Key::Down => Some(1),
        _ => None,
    };
    match &mut s.overlay {
        Some(Overlay::Finder(finder)) => match (&event.key, step) {
            (_, Some(step)) => {
                finder.step(step, &s.browser);
                return true;
            }
            (Key::Enter, _) => {
                if let Some(command) = finder.submit(&s.browser) {
                    s.run(command, tx);
                    s.focus_page();
                }
                return true;
            }
            _ => {}
        },
        Some(Overlay::Menu(menu)) => match (&event.key, step) {
            (_, Some(step)) => {
                menu.step(step, &s.browser);
                return true;
            }
            (Key::Enter, _) => {
                let chosen = menu.selected.and_then(|i| menu.items(&s.browser).into_iter().nth(i));
                if let Some(item) = chosen {
                    s.run(item.command, tx);
                }
                return true;
            }
            _ => {}
        },
        _ => {}
    }
    if s.overlay.is_some() && event.key == Key::Escape {
        s.run(Command::Dismiss, tx);
        return true;
    }
    let Some(command) = Command::from_key(event) else { return false };
    s.run(command, tx);
    true
}

/// Keys nothing else wanted: typing on a new tab starts an address.
fn on_key(s: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Key::Text(typed) = &event.key else { return false };
    if s.overlay.is_some()
        || event.mods.cmd
        || event.mods.alt
        || typed.trim().is_empty()
        || !s.browser.active_tab().location().is_new_tab()
    {
        return false;
    }
    s.overlay = Some(Overlay::Finder(Box::new(Finder::typed(typed))));
    tx.focus(FINDER_INPUT, false);
    true
}

fn poll(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if !s.started {
        s.started = true;
        // Caption buttons and native parts follow the saved theme from the first frame.
        tx.set_color_scheme(scheme(s.browser.prefs.theme));
    }
    if let Some(Overlay::Finder(finder)) = &mut s.overlay {
        changed |= finder.notice_typing();
    }
    let events = s.engine.as_mut().map(|engine| engine.poll()).unwrap_or_default();
    for (id, event) in events {
        s.engine_event(id, event, tx);
        changed = true;
    }
    if s.unsaved_since.is_some_and(|since| now - since >= SAVE_AFTER) {
        s.save();
    }
    // The clock only runs while it is on screen.
    if s.browser.prefs.clock && s.browser.active_tab().location().is_new_tab() && now >= s.clock_due {
        let clock = pages::clock();
        let wait = pages::until_next_minute();
        s.clock_due = now + wait as f64;
        tx.wake_after(Duration::from_secs(wait));
        changed |= clock != s.clock;
        s.clock = clock;
    }
    changed
}

fn view(s: &Shell, cx: &mut Cx<Shell>) -> El {
    let prefs = &s.browser.prefs;
    let t = Theme::new(prefs.theme.resolve(cx.system_dark()));
    cx.focus_ring(1.5, 1.0, t.accent);
    match prefs.motion {
        Motion::System => {}
        Motion::Full => cx.reduced_motion(false),
        Motion::Reduced => cx.reduced_motion(true),
    }
    let sidebar_w = sidebar::width(prefs);
    let stage_w = (cx.window_size().0 - sidebar_w).max(0.0);
    let mut root = row().w_full().h_full().fill(t.frame).child(sidebar::view(s, &t)).child(
        col()
            .key("main")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(toolbar::view(s, cx.chrome_insets(), &t))
            .child(stage::view(s, stage_w, sidebar_w, &t)),
    );
    if prefs.sidebar_open {
        root = root.child(sidebar::resizer(sidebar_w));
    }
    match overlay::view(s, sidebar_w, cx.chrome_insets(), &t) {
        Some(overlay) => root.child(overlay),
        None => root,
    }
}

/// Keeps the window's frame, so it reopens where it was.
fn on_placement(s: &mut Shell, now: WindowPlacement, tx: &mut Tx) -> bool {
    if now.minimized || now.full_screen {
        return false;
    }
    let (position, size) = now.restore.unwrap_or((now.position, now.content_size));
    let frame = Some(WindowFrame { position, size, scale: now.scale, maximized: now.maximized });
    if s.browser.window != frame {
        s.browser.window = frame;
        s.changed(tx);
    }
    false
}

/// The usual size, or what the screen has room for. Leaves room for the window's own border.
fn first_size(work_area: Option<(f32, f32)>) -> (f32, f32) {
    let Some((width, height)) = work_area else { return SIZE };
    (SIZE.0.min(width * 0.92).max(MIN_SIZE.0), SIZE.1.min(height * 0.92).max(MIN_SIZE.1))
}

/// Where the window opens.
#[derive(Clone, Copy, Debug)]
pub enum Opening {
    /// Where it was last.
    At(WindowFrame),
    /// Centred, fitting a work area of this size in points if it is known.
    Centered(Option<(f32, f32)>),
}

/// The Auren window, ready to run or to drive headlessly in a test.
pub fn app(init: impl FnOnce() -> Shell + 'static, opening: Opening) -> App<Shell> {
    let size = match opening {
        Opening::At(_) => SIZE,
        Opening::Centered(area) => first_size(area),
    };
    let app = App::new(AppSpec::<Shell> {
        min_size: Some(MIN_SIZE),
        families: theme::FAMILIES,
        scenes: scenes::SCENES,
        setup: Some(|s, waker| s.with_engine(|engine| engine.attach(waker))),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Auren", size, Shell::default, view)
    })
    .init(init)
    .titlebar(Titlebar::new(theme::TOOLBAR_H))
    .on_key_capture(on_key_capture)
    .on_placement(on_placement)
    .on_frame_drawn(|rt| rt.state.place_pages(rt.native_views()));
    match opening {
        Opening::At(frame) => app.window_placement(WindowPlacement {
            position: frame.position,
            content_position: frame.position,
            content_size: frame.size,
            scale: frame.scale,
            maximized: frame.maximized,
            ..WindowPlacement::default()
        }),
        Opening::Centered(_) => app.centered(),
    }
}

mod scenes;
