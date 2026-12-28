//! Auren's native interface: draws [`auren_core::Browser`] with Rune and turns input into commands.

mod care;
mod carry;
mod closing;
mod command;
mod engine;
mod favourites;
mod find;
mod finder;
mod glyph;
mod keymap;
mod leaving;
mod overlay;
mod pages;
mod peek;
mod profiles;
mod seek;
mod shield;
mod sidebar;
mod sight;
mod site_panel;
mod stage;
mod theme;
mod tidy;
mod toolbar;
mod widgets;
mod wing;
mod worksets;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use auren_core::{
    Browser, Cargo, GroupId, Idle, InternalPage, Load, Location, Memory, Motion, PageView, Place, Portable, Power,
    Preferences, Quality, Rest as Due, Reveal, SearchEngine, Section, SessionFile, SidebarMode, Signals, Step, Tab,
    TabId, Taken, ThemePreference, WindowFrame, Workset, WorkspaceId, clean_link, display_url, read_html, site,
    write_html,
};
use rune::tok::motion;
use rune::{
    App, AppSpec, ColorScheme, Cx, El, FileDialogOptions, Key, KeyEvent, NativeView, NativeViewDraw, Pixels,
    QuitReason, QuitResponse, Runtime, Shape, TextEdit, Titlebar, Tx, WakeKey, WindowPlacement, canvas, col, el, row,
};

use auren_shield::Shield;
pub use command::{Command, ZoomStep};
pub use engine::{
    CarriedLink, Direction, Download, DownloadState, Engine, EngineEvent, Glass, Grant, Icon, Permission, Pick, Placed,
    PowerNow, Process, Stopped, Tally,
};
use find::Find;
use finder::{Finder, FinderMode};
pub use keymap::command as key_command;
use overlay::{Menu, MenuKind, Overlay};
pub use profiles::{Profile, Profiles};
use theme::Theme;
use worksets::{Draft, Undo};

/// Carries the selection from one tab to another.
pub(crate) const SELECT: rune::Spring = rune::Spring::new(0.2, 0.0);

const SIZE: (f32, f32) = (1280.0, 800.0);
const MIN_SIZE: (f32, f32) = (720.0, 480.0);
/// Changes settle for this long before they are saved, so a burst costs one write.
const SAVE_AFTER: f64 = 1.0;

/// Where the browser's state is kept. Called at most once per [`SAVE_AFTER`], and once at exit.
pub trait Store {
    fn save(&mut self, browser: &Browser);
    /// Keeps the icons of sites, in place of those kept before.
    fn save_icons(&mut self, _icons: &[(&str, &Icon)]) {}
    /// Waits until everything handed over is on the disk.
    fn finish(&mut self) {}
    /// What went wrong since last asked, in words for the person.
    fn trouble(&mut self) -> Option<String> {
        None
    }
    /// The sessions of earlier days, the latest first, with when each ended.
    fn snapshots(&self) -> Vec<(u64, SessionFile)> {
        Vec::new()
    }
    fn forget_snapshots(&mut self) {}
    fn write_portable(&mut self, _file: &Portable, _path: &Path) -> Result<(), String> {
        Err("Nothing can be saved here.".to_owned())
    }
    fn take_in(&mut self, _browser: &mut Browser, _path: &Path) -> Result<Taken, String> {
        Err("Nothing can be read here.".to_owned())
    }
}

/// How fast something arrives, smoothed so the figure can be read.
struct Speed {
    at: f64,
    received: u64,
    /// Bytes a second, once two readings are far enough apart.
    rate: Option<f64>,
}

impl Speed {
    fn new(at: f64, received: u64) -> Self {
        Self { at, received, rate: None }
    }

    fn note(&mut self, now: f64, received: u64) {
        let elapsed = now - self.at;
        if elapsed < 0.5 {
            return;
        }
        let latest = received.saturating_sub(self.received) as f64 / elapsed;
        self.rate = Some(self.rate.map_or(latest, |rate| rate * 0.6 + latest * 0.4));
        (self.at, self.received) = (now, received);
    }
}

/// Whose icon a page shows. With or without `www.` is one site, as either often leads to the other.
fn icon_site(url: &str) -> &str {
    let site = site(url);
    site.strip_prefix("www.").unwrap_or(site)
}

/// A site's icon, and whether it can be seen on what it lies on.
struct SiteIcon {
    icon: Icon,
    pixels: Pixels,
    /// Its darkest and its lightest part, from 0 to 1.
    tones: (f32, f32),
}

impl SiteIcon {
    fn new(icon: Icon) -> Self {
        // Leaves out what is nearly clear, and lone pixels at either end.
        let mut tones: Vec<f32> = icon
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 96)
            .map(|p| (0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])) / 255.0)
            .collect();
        tones.sort_by(f32::total_cmp);
        let at = |share: f32| tones.get((tones.len() as f32 * share) as usize).copied().unwrap_or(0.5);
        let tones = (at(0.08), at(0.92));
        Self { pixels: pixels(icon.clone()), icon, tones }
    }

    /// Sites hand out white icons to dark browsers and black ones to light ones, and the theme can change.
    fn shows_on(&self, dark: bool) -> bool {
        if dark { self.tones.1 > 0.32 } else { self.tones.0 < 0.78 }
    }
}

/// A web page's place in the window.
struct Page {
    slot: NativeView,
    /// The address the engine is at or was last sent to.
    url: String,
    /// The site its zoom was last chosen for.
    site: Option<String>,
    zoom: f64,
    playing: bool,
    muted: bool,
    /// When the page left the screen.
    hidden_since: Option<f64>,
    rest: Rest,
    /// What it was last sent to turned out to be a file, so it stays where it was.
    became_file: bool,
    /// It asked for the camera, the microphone or the screen.
    capturing: bool,
    /// Not yet put back to how its tab was left.
    fresh: bool,
    /// To be closed once it has said where it was scrolled to.
    leaving: Option<Going>,
    /// What Shield stopped it from loading, and how many of its parts were hidden when last asked.
    tally: Tally,
    hidden: Option<u32>,
}

/// Whether a page is closed even if something was typed into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Going {
    Anyway,
    IfUntouched,
}

/// How far a page off screen has been put to rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    Running,
    /// Asked to pause, with no answer yet.
    Asked,
    Paused {
        edited: bool,
    },
}

impl Page {
    fn new() -> Self {
        Self {
            slot: NativeView::new(),
            url: String::new(),
            site: None,
            zoom: 1.0,
            playing: false,
            muted: false,
            hidden_since: None,
            rest: Rest::Running,
            became_file: false,
            capturing: false,
            fresh: true,
            leaving: None,
            tally: Tally::default(),
            hidden: None,
        }
    }
}

/// Something in the sidebar with a name to change.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    Workspace(WorkspaceId),
    Group(GroupId),
}

/// A walk through the tabs in the order they were used.
struct Cycle {
    order: Vec<TabId>,
    place: usize,
    at: f64,
}

/// Seconds after which going to the last used tab starts from the current one again.
const CYCLE: f64 = 1.2;
/// Seconds the strip of Immersive mode stays out by itself.
const ANNOUNCE: f64 = 2.8;

/// What on the bookmarks page has its name being changed.
#[derive(Clone, Debug, PartialEq)]
enum Retitled {
    /// By its address.
    Bookmark(String),
    Folder(String),
    /// By its place among them.
    Workset(usize),
    /// By its id.
    Profile(String),
}

/// The window's state. Rune owns it on the UI thread; nothing is shared or locked.
#[derive(Default)]
pub struct Shell {
    browser: Browser,
    /// The window was opened without glass, and has none until the next start.
    opaque: bool,
    /// How much larger than usual the view was last drawn.
    zoomed: std::cell::Cell<f32>,
    overlay: Option<Overlay>,
    rename: Option<(Named, TextEdit)>,
    /// What the history and bookmarks pages are filtered by.
    filter: TextEdit,
    carry: carry::Carry,
    /// A favourite on its way to another place among them.
    sorting: Option<favourites::Sorting>,
    closing: closing::Closing,
    leaving: leaving::Leaving,
    care: care::Care,
    sight: sight::Sight,
    clock: String,
    clock_due: f64,
    engine: Option<Box<dyn Engine>>,
    pages: HashMap<TabId, Page>,
    store: Option<Box<dyn Store>>,
    unsaved_since: Option<f64>,
    started: bool,
    find: Option<Find>,
    /// This session's downloads, oldest first.
    downloads: Vec<Download>,
    /// How fast each running download has been going.
    speeds: HashMap<u64, Speed>,
    /// What sites were allowed or refused, once the engine has said.
    grants: Option<Vec<Grant>>,
    grants_shown: bool,
    /// The tab whose page has the whole screen.
    immersed: Option<TabId>,
    /// When a page is next due to be paused or unloaded.
    rest_wake: f64,
    /// When memory was last found short.
    memory_seen: f64,
    /// Tabs whose pages were unloaded to save memory: when, and how often they were wanted again soon.
    unloaded: HashMap<TabId, (f64, u32)>,
    icons: HashMap<TabId, SiteIcon>,
    /// The last icon of each site, for tabs that have not loaded and for bookmarks.
    site_icons: HashMap<String, SiteIcon>,
    icons_unsaved: bool,
    retitle: Option<(Retitled, TextEdit)>,
    /// The bookmark whose folder is being chosen.
    filing: Option<String>,
    /// What came of the last import or export of bookmarks.
    outcome: String,
    /// The picture behind new tabs, and the file it was asked from.
    picture: Option<Pixels>,
    picture_from: Option<PathBuf>,
    /// Whether a hidden sidebar is out, over the page. The four below are what it goes by.
    reveal: Reveal,
    over_edge: bool,
    over_panel: bool,
    /// The sidebar's edge is being dragged.
    sizing: bool,
    /// The keyboard goes to the sidebar once it is out.
    enter_sidebar: bool,
    /// Where the address began when last drawn, for the menu of its site.
    site_at: std::cell::Cell<f32>,
    /// Whether pages are blurred behind the sidebar as last drawn, and whether it is a dark one.
    frosted: std::cell::Cell<Option<bool>>,
    /// The strip above the page in Immersive mode, which comes out as the sidebar does.
    crown: Reveal,
    /// How the sidebar was when Immersive mode began.
    before_immersive: Option<SidebarMode>,
    over_top: bool,
    /// It is on the window's rim above that.
    over_rim: bool,
    over_crown: bool,
    /// Until when the strip stays out by itself, to say whose page has come or is asking for something.
    announce: Option<f64>,
    wing: wing::Wing,
    profiles: Option<Box<dyn Profiles>>,
    /// The profiles as last read.
    people: Vec<Profile>,
    new_profile: TextEdit,
    /// What came of the last thing done with profiles.
    profile_says: String,
    /// Sessions of earlier days, read when the page that lists them opens.
    snapshots: Vec<(u64, SessionFile)>,
    /// Tabs picked out to do something with together.
    chosen: BTreeSet<TabId>,
    /// The search engine being typed, and why it was not taken.
    engine_edit: TextEdit,
    engine_says: &'static str,
    /// Something wrong with the profile's files, until it is put away.
    alarm: Option<String>,
    shield: Shield,
    /// The rule being typed, and what came of the last thing done with rules.
    rule: TextEdit,
    shield_says: String,
    /// The tab whose page was loaded under other settings than Shield has now.
    stale_shield: Option<TabId>,
    /// The tab to load anew once it is known whether something typed would be lost.
    reloading: Option<TabId>,
    /// The tab something is being pointed at in, and what was chosen there.
    picking: Option<TabId>,
    picked: Option<(TabId, Pick)>,
    /// A drag with the right button, in physical pixels, and how many of them make a point.
    dragging: Option<([f32; 2], [f32; 2])>,
    density: std::cell::Cell<f32>,
    /// The window is used with a finger and not with a pointer.
    by_finger: std::cell::Cell<bool>,
    /// Tabs in the order they were last in use, the current one first.
    recent: Vec<TabId>,
    /// Going through them, which leaves their order alone until it is over.
    cycle: Option<Cycle>,
    /// The action that the next keys pressed are for.
    asking: Option<&'static str>,
    /// What came of the last keys pressed for one.
    answer: String,
    /// Power is being saved, and so are effects.
    saving: bool,
    /// Esc in a page is Auren's for now.
    escape: bool,
    /// Only the page, over the whole screen.
    focus: bool,
    usage: Usage,
    /// The note on new tabs, as it is being typed.
    note: TextEdit,
    /// The name of the profile that is open.
    profile: String,
    /// The picture for new tabs could not be read.
    picture_missing: bool,
    /// A workset being put together.
    draft: Option<Draft>,
    /// What was last done with a workset, and until when the note about it is up.
    undo: Option<Undo>,
    note_until: Option<f64>,
    /// Why tabs whose pages were let go have none.
    asleep: HashMap<TabId, &'static str>,
}

/// Why a page out of sight is left running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    Tab,
    Site,
    Capturing,
    MayCapture,
    /// These two may end at any time.
    Playing,
    Downloading,
}

impl Kept {
    fn passes(self) -> bool {
        matches!(self, Self::Playing | Self::Downloading)
    }

    fn why(self) -> &'static str {
        match self {
            Self::Tab => "you chose to keep this tab loaded",
            Self::Site => "you chose to keep this site awake",
            Self::Capturing => "asked for the camera, microphone or screen",
            Self::MayCapture => "its site may use the camera or microphone",
            Self::Playing => "playing sound",
            Self::Downloading => "a download is running",
        }
    }
}

fn why_kept(page: &Page, tab: &Tab, b: &Browser, grants: &Option<Vec<Grant>>, busy: bool) -> Option<Kept> {
    let checks = [
        (tab.keep, Kept::Tab),
        (!tab.private() && b.library.is_awake(site(tab.location().url())), Kept::Site),
        (page.capturing, Kept::Capturing),
        (may_capture(grants, tab), Kept::MayCapture),
        (page.playing, Kept::Playing),
        (busy, Kept::Downloading),
    ];
    checks.into_iter().find(|(is, _)| *is).map(|(_, kept)| kept)
}

/// What Auren's processes use, sampled while the Resources page is on screen.
#[derive(Default)]
struct Usage {
    /// Each with its share of the whole processor since the last sample.
    processes: Vec<(Process, Option<f64>)>,
    /// The computer's memory: free, and all of it.
    memory: Option<(u64, u64)>,
    at: f64,
}

/// Whether the tab's site has standing leave to use the camera or the microphone. What it does with
/// that cannot be seen, so its pages are left running.
fn may_capture(grants: &Option<Vec<Grant>>, tab: &Tab) -> bool {
    let here = site(tab.location().url());
    grants.iter().flatten().any(|grant| {
        grant.allowed
            && matches!(grant.permission, Permission::Camera | Permission::Microphone)
            && site(&grant.origin) == here
    })
}

/// Seconds between looks at the computer's memory while a page could give some back.
const LOOK_EVERY: f64 = 30.0;
/// A page wanted again within this many seconds of being unloaded went too soon.
const SOON: f64 = 900.0;

/// Seconds between samples.
const SAMPLE_EVERY: f64 = 2.0;

/// The longest line of text that is pasted as an address or a search.
const MOST_PASTED: usize = 4096;

fn pixels(icon: Icon) -> Pixels {
    Pixels::from_rgba(icon.width, icon.height, icon.rgba)
}

fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

fn bookmarks_count(n: usize) -> String {
    if n == 1 { "1 bookmark".to_owned() } else { format!("{n} bookmarks") }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.keep();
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

    pub fn set_profiles(&mut self, profiles: Box<dyn Profiles>) {
        self.people = profiles.list();
        self.profiles = Some(profiles);
    }

    /// Says something is wrong until the person puts it away.
    pub fn set_alarm(&mut self, what: String) {
        self.alarm = Some(what);
    }

    /// Does something with the profiles, and says so if it fails.
    fn with_profiles(&mut self, order: impl FnOnce(&mut dyn Profiles) -> Result<(), String>) {
        if let Some(profiles) = &mut self.profiles {
            self.profile_says = order(profiles.as_mut()).err().unwrap_or_default();
            self.people = profiles.list();
        }
    }

    /// Gives the interface the Shield the engine goes by.
    pub fn set_shield(&mut self, shield: Shield) {
        self.shield = shield;
    }

    /// Hands over the icons kept from before.
    pub fn set_icons(&mut self, icons: Vec<(String, Icon)>) {
        self.site_icons = icons.into_iter().map(|(site, icon)| (site, SiteIcon::new(icon))).collect();
    }

    /// What to show for a tab: its own icon, else its site's.
    fn icon(&self, tab: &Tab) -> Option<&SiteIcon> {
        if !tab.location().is_web() {
            return None;
        }
        self.icons.get(&tab.id()).or_else(|| self.site_icon(tab.location().url()))
    }

    fn site_icon(&self, url: &str) -> Option<&SiteIcon> {
        self.site_icons.get(icon_site(url))
    }

    pub fn browser(&self) -> &Browser {
        &self.browser
    }

    /// What Auren's processes use right now.
    pub fn processes(&self) -> Vec<Process> {
        self.engine.as_ref().map(|engine| engine.processes()).unwrap_or_default()
    }

    /// Whether a web page is loaded behind the tab.
    pub fn has_page(&self, id: TabId) -> bool {
        self.pages.contains_key(&id)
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
        if !matches!(command, Command::SetMuted(..)) {
            self.wing.let_go();
        }
        // Settled now, since another tab may be in use by the time its page has answered.
        let command = match command {
            Command::CloseActiveTab if self.peeking().is_some() => Command::ClosePeek,
            // A pin is there to stay. Closing it lets its page go.
            Command::CloseActiveTab if self.browser.active_tab().pinned() => Command::PutAway(self.browser.active()),
            Command::CloseActiveTab => Command::CloseTab(self.browser.active()),
            Command::HideSidebar if self.peeking().is_some() && !self.reveal.shown() => Command::ClosePeek,
            command => command,
        };
        if self.looks_first(&command, tx) {
            self.overlay = None;
            return;
        }
        if self.asks(&command) {
            return self.ask(command, tx);
        }
        // What is set in a panel shows in the panel.
        let stays = match self.overlay {
            Some(Overlay::Shield(_)) => {
                matches!(command, Command::SetShieldHere(_) | Command::GetShieldLists | Command::SetShieldLevel(_))
            }
            Some(Overlay::Site(_)) => matches!(
                command,
                Command::SetShieldHere(_)
                    | Command::Zoom(_)
                    | Command::SetMuted(..)
                    | Command::SetAwake(..)
                    | Command::SetGrant(..)
            ),
            Some(Overlay::Tidy(_)) => matches!(command, Command::Tick(_)),
            _ => false,
        };
        if !stays {
            self.overlay = None;
        }
        self.apply(command, tx);
    }

    /// Destructive commands ask first; `confirm` runs them.
    fn asks(&self, command: &Command) -> bool {
        match command {
            Command::ClearHistory => self.browser.library.visits().next().is_some(),
            Command::ClearSiteData => self.has_engine(),
            Command::ClearThisSite => self.pages.contains_key(&self.browser.active()),
            Command::Quit => self.downloading(),
            Command::RemoveProfile(..) => true,
            Command::DeleteWorkspace(id) => self
                .browser
                .workspaces()
                .iter()
                .any(|w| w.id() == *id && w.tabs().iter().any(|tab| !tab.location().is_new_tab())),
            _ => false,
        }
    }

    /// Asks before running a command. The keyboard may still be in the page, where Enter would follow a link.
    fn ask(&mut self, command: Command, tx: &mut Tx) {
        if command == Command::Quit {
            // Closed from the taskbar, a minimized window would keep the question to itself.
            self.with_engine(|engine| engine.bring_up());
        }
        self.overlay = Some(Overlay::Confirm(command));
        self.with_engine(|engine| engine.unfocus());
        tx.motion(motion::SNAP);
        tx.focus("confirm/cancel", false);
    }

    /// Runs the command the open confirmation asks about.
    fn confirm(&mut self, tx: &mut Tx) {
        if let Some(Overlay::Confirm(command)) = self.overlay.take() {
            self.apply(command, tx);
        }
    }

    /// Whether a tab can be put beside the current one, which takes one in the same workspace.
    fn beside(&self, id: TabId) -> bool {
        let workspace = self.browser.workspace();
        id != workspace.active() && workspace.tabs().iter().any(|tab| tab.id() == id)
    }

    fn note_recent(&mut self, now: f64) {
        let active = self.browser.active();
        if self.cycle.as_ref().is_some_and(|c| now - c.at < CYCLE && c.order.get(c.place) == Some(&active)) {
            return;
        }
        self.cycle = None;
        if self.recent.first() != Some(&active) {
            self.recent.retain(|&id| id != active && self.browser.tab(id).is_some());
            self.recent.insert(0, active);
        }
    }

    /// The page being peeked at.
    fn peeking(&self) -> Option<TabId> {
        self.browser.peeked().map(Tab::id)
    }

    /// Ends a peek whose tab has left the screen, or that has turned out to be a file.
    fn settle_peek(&mut self) {
        let from = self.browser.peeked_from();
        let on_screen = |id| match self.browser.workspace().split() {
            Some(split) => split.contains(id),
            None => self.browser.active() == id,
        };
        let file = self.peeking().and_then(|id| self.pages.get(&id)).is_some_and(|page| page.became_file);
        if from.is_some_and(|from| !on_screen(from)) || file {
            self.browser.end_peek();
        }
    }

    fn apply(&mut self, command: Command, tx: &mut Tx) {
        let peeking = self.peeking();
        // Whoever goes elsewhere in the tab is done with looking.
        if matches!(command, Command::Open(_) | Command::ShowPage(_) | Command::FindSetting(_) | Command::PasteAndGo) {
            self.browser.end_peek();
        }
        // Whoever asks for a page wants to see it, not the sidebar it was asked from.
        let arrives = matches!(
            command,
            Command::SelectTab(_)
                | Command::SelectIndex(_)
                | Command::SelectLast
                | Command::NewTab
                | Command::OpenLink(_)
                | Command::NewPrivateTab
                | Command::Open(_)
                | Command::ShowPage(_)
                | Command::FindSetting(_)
                | Command::OpenWorkset(..)
                | Command::NewWorkset
                | Command::Reopen(_)
                | Command::ReopenTab
                | Command::SplitWith(_)
                | Command::SplitNew
                | Command::ToggleFocusMode
        );
        // Closing many at once can be taken back in one go.
        let many = matches!(
            command,
            Command::CloseChosen
                | Command::CloseOthers(_)
                | Command::CloseAfter(_)
                | Command::CloseDuplicates
                | Command::CloseGroup(_)
        );
        let sought = if let Command::FindSetting(name) = command { Some(name) } else { None };
        let goes = matches!(command, Command::PutAndGo(..) | Command::SplitAt(..));
        let moves = self.moving(&command).map(|what| (self.browser.arrangement(), what));
        let before = if many { self.browser.closed_ids() } else { Vec::new() };
        let b = &mut self.browser;
        let active = b.active();
        // What is done to a page is done to the one on top.
        let front = b.peeked().map_or(active, Tab::id);
        match command {
            Command::NewTab => drop(b.open_tab(Location::default())),
            Command::OpenLink(location) => {
                if location.is_web() {
                    b.open_tab(location);
                }
            }
            Command::NewPrivateTab => drop(b.open_private_tab()),
            Command::SelectTab(id) => {
                self.chosen.clear();
                b.select_tab(id).ok();
            }
            Command::SelectRelative(offset) => b.select_relative(offset),
            Command::SelectIndex(index) => b.select_index(index),
            Command::SelectLast => b.select_last(),
            Command::CycleRecent(by) => {
                let now = tx.clock();
                let going = self.cycle.take().filter(|c| now - c.at < CYCLE && c.order.get(c.place) == Some(&active));
                let mut cycle = going.unwrap_or_else(|| {
                    let here: Vec<TabId> = b.workspace().tabs().iter().map(Tab::id).collect();
                    let used = self.recent.iter().copied().filter(|id| *id != active && here.contains(id));
                    let mut order: Vec<TabId> = std::iter::once(active).chain(used).collect();
                    order.extend(here.into_iter().filter(|id| !self.recent.contains(id) && *id != active));
                    Cycle { order, place: 0, at: now }
                });
                cycle.order.retain(|id| b.tab(*id).is_some());
                let len = cycle.order.len().max(1) as isize;
                cycle.place = (cycle.place as isize + by).rem_euclid(len) as usize;
                cycle.at = now;
                if let Some(&id) = cycle.order.get(cycle.place) {
                    b.select_tab(id).ok();
                }
                self.cycle = Some(cycle);
            }
            Command::CloseTab(id) => drop(b.close_tab(id)),
            Command::CloseActiveTab => drop(b.close_tab(active)),
            Command::PutAway(id) => {
                if id == active {
                    let used = self.recent.iter().copied().filter(|other| *other != id);
                    let next = used
                        .chain(b.workspace().tabs().iter().map(Tab::id))
                        .find(|&other| b.workspace().tabs().iter().any(|tab| tab.id() == other && !tab.pinned()));
                    match next {
                        Some(next) => drop(b.select_tab(next)),
                        None => drop(b.open_tab(Location::default())),
                    }
                }
                self.unload(id);
            }
            Command::DuplicateActive => drop(b.duplicate_tab(active)),
            Command::PinActive => {
                let pinned = b.active_tab().pinned();
                b.set_pinned(active, !pinned).ok();
            }
            Command::MuteActive => {
                if let Some(muted) = self.pages.get(&active).map(|page| page.muted) {
                    self.with_engine(|engine| engine.set_muted(active, !muted));
                }
            }
            Command::CopyActive => tx.copy(b.active_tab().location().url()),
            Command::CloseOthers(id) => drop(b.close_others(id)),
            Command::CloseAfter(id) => drop(b.close_after(id)),
            Command::Duplicate(id) => drop(b.duplicate_tab(id)),
            Command::SetPinned(id, pinned) => drop(b.set_pinned(id, pinned)),
            Command::ReopenTab => drop(b.reopen_tab()),
            Command::CloseDuplicates => {
                for id in b.duplicates() {
                    b.close_tab(id).ok();
                }
            }
            Command::MoveToWorkspace(id, workspace) => {
                b.put(&Cargo::Tabs(vec![id]), Place { workspace, section: Section::Loose, before: None }).ok();
            }
            Command::Put(cargo, place) => drop(b.put(&cargo, place)),
            Command::PutAndGo(cargo, place) => {
                if b.put(&cargo, place).is_ok() {
                    b.select_workspace(place.workspace).ok();
                    // The page in use stays in sight if its tab was carried along.
                    if b.workspace().tabs().iter().any(|tab| tab.id() == active) {
                        b.select_tab(active).ok();
                    }
                }
            }
            Command::Reopen(index) => drop(b.reopen(index)),
            Command::NewGroup(id) => {
                if let Ok(group) = b.new_group(id) {
                    self.start_rename(Named::Group(group), tx);
                }
            }
            Command::GroupActive => {
                let tab = b.active();
                if b.active_tab().group().is_some() {
                    b.set_group(tab, None).ok();
                } else if let Ok(group) = b.new_group(tab) {
                    self.start_rename(Named::Group(group), tx);
                }
            }
            Command::SetGroup(id, group) => drop(b.set_group(id, group)),
            Command::NewTabIn(group) => {
                let last = b.workspace().members(group).last().map(Tab::id);
                if let Some(id) = last.and_then(|last| b.open_behind(last, Location::default()).ok()) {
                    b.set_collapsed(group, false).ok();
                    b.select_tab(id).ok();
                }
            }
            Command::RenameGroup(id) => self.start_rename(Named::Group(id), tx),
            Command::SetGroupAccent(id, accent) => drop(b.set_group_accent(id, accent)),
            Command::SetCollapsed(id, collapsed) => {
                b.set_collapsed(id, collapsed).ok();
                tx.motion(motion::SNAP);
            }
            Command::Ungroup(id) => drop(b.ungroup(id)),
            Command::CloseGroup(id) => drop(b.close_group(id)),

            Command::Open(location) => self.go(active, location),
            Command::OpenInNewTab(location) => drop(b.open_behind(active, location)),
            Command::ShowPage(page) => self.show_page(page),
            Command::FindSetting(_) => self.show_page(InternalPage::Settings),
            Command::Peek(location) => {
                if location.is_web() && self.immersed.is_none() && b.peek(active, location).is_ok() {
                    tx.motion(motion::SNAP);
                }
            }
            Command::ClosePeek => {
                b.end_peek();
                tx.motion(motion::SNAP);
            }
            Command::KeepPeek => self.keep_peek(tx),
            Command::Back => match b.go_back(front) {
                Some(Step::Engine) => self.with_engine(|engine| engine.back(front)),
                Some(Step::Moved) => self.catch_up(front),
                // The page is made anew when the tabs are next matched with pages.
                Some(Step::Reopened) => self.unload(front),
                None => {}
            },
            Command::Forward => match b.go_forward(front) {
                Some(Step::Engine) => self.with_engine(|engine| engine.forward(front)),
                Some(Step::Moved) => self.catch_up(front),
                // The page is made anew when the tabs are next matched with pages.
                Some(Step::Reopened) => self.unload(front),
                None => {}
            },
            Command::Reload | Command::ReloadTab(_) => {
                let front = if let Command::ReloadTab(id) = command { id } else { front };
                if !self.pages.contains_key(&front) {
                    // One that is not loaded is brought up to date by loading it.
                    if b.tab(front).is_some_and(|tab| tab.location().is_web()) && self.engine.is_some() {
                        self.load(front);
                    }
                } else if let Some(tab) = b.tab(front).filter(|tab| tab.location().is_web()) {
                    let failed = matches!(tab.load, Load::Failed(_));
                    b.set_load(front, Load::Idle).ok();
                    if failed {
                        self.load(front);
                    } else {
                        self.with_engine(|engine| engine.reload(front));
                    }
                }
            }
            Command::Stop => self.with_engine(|engine| engine.stop(front)),
            Command::Zoom(step) => self.zoom(front, step),
            Command::SetMuted(id, muted) => self.with_engine(|engine| engine.set_muted(id, muted)),
            Command::Copy(text) => tx.copy(&text),
            Command::ChooseTab(id) => {
                if self.chosen.is_empty() {
                    self.chosen.insert(active);
                }
                if !self.chosen.remove(&id) {
                    self.chosen.insert(id);
                }
            }
            Command::ChooseTo(id) => {
                let tabs = b.workspace().tabs();
                let at = |id| tabs.iter().position(|tab| tab.id() == id);
                if let (Some(from), Some(to)) = (at(active), at(id)) {
                    self.chosen = tabs[from.min(to)..=from.max(to)].iter().map(Tab::id).collect();
                }
            }
            Command::ChooseNone => self.chosen.clear(),
            Command::CloseChosen => {
                for id in std::mem::take(&mut self.chosen) {
                    b.close_tab(id).ok();
                }
            }
            Command::GroupChosen => {
                let chosen = std::mem::take(&mut self.chosen);
                let mut ids =
                    b.workspace().tabs().iter().map(Tab::id).filter(|id| chosen.contains(id)).collect::<Vec<_>>();
                if let Some(group) = ids.first().and_then(|&first| b.new_group(first).ok()) {
                    for id in ids.drain(1..) {
                        b.set_group(id, Some(group)).ok();
                    }
                    self.start_rename(Named::Group(group), tx);
                }
            }
            Command::MoveChosen(workspace) => {
                let chosen = std::mem::take(&mut self.chosen).into_iter().collect();
                b.put(&Cargo::Tabs(chosen), Place { workspace, section: Section::Loose, before: None }).ok();
            }
            Command::KeepChosen => {
                let chosen = std::mem::take(&mut self.chosen);
                let set = b.workset("Chosen tabs", |id| chosen.contains(&id));
                self.keep_workset(set, tx);
            }
            Command::CopyAddress(id) => {
                if let Some(tab) = b.tab(id) {
                    tx.copy(tab.location().url());
                }
            }
            Command::CopyCleanAddress(id) => {
                if let Some(tab) = b.tab(id) {
                    let url = tab.location().url();
                    tx.copy(clean_link(url).map_or(url.to_owned(), |(url, _)| url));
                }
            }
            Command::Unload(id) => {
                self.let_go(id, Going::Anyway);
            }
            Command::PreviewTidy => self.preview_tidy(tx),
            Command::Tick(item) => {
                if let Some(Overlay::Tidy(preview)) = &mut self.overlay {
                    preview.tick(item);
                }
            }
            Command::TidyUp(plan) => self.tidy_up(plan, tx),
            Command::PasteAndGo => tx.read_clipboard(|s: &mut Shell, content, tx| {
                let line = content.text().trim().lines().next().unwrap_or_default();
                if let Some((location, _)) = s.browser.prefs.find(line).filter(|_| line.len() <= MOST_PASTED) {
                    s.run(Command::Open(location), tx);
                    s.focus_page();
                }
            }),
            Command::Print => self.with_page(front, |engine| engine.print(front)),
            Command::Find => {
                if self.pages.contains_key(&active) && b.active_tab().location().is_web() && peeking.is_none() {
                    match &mut self.find {
                        Some(find) if find.tab == active => {
                            find.edit.focused = true;
                            let end = find.edit.text.len();
                            find.edit.set_selection(0, end);
                        }
                        _ => self.find = Some(Find::new(active)),
                    }
                    tx.motion(motion::SNAP);
                } else if pages::filtered(b.active_tab().location()) {
                    self.filter.focused = true;
                    self.filter.set_selection(0, self.filter.text.len());
                }
            }
            Command::FindNext(forward) => self.with_page(active, |engine| engine.find_next(active, forward)),
            Command::CloseFind => self.close_find(),

            Command::NewWorkspace => {
                let id = b.add_workspace("New workspace");
                b.select_workspace(id).ok();
                self.start_rename(Named::Workspace(id), tx);
            }
            Command::SelectWorkspace(id) => drop(b.select_workspace(id)),
            Command::SelectWorkspaceIndex(index) => {
                if let Some(id) = b.workspaces().get(index).map(|w| w.id()) {
                    b.select_workspace(id).ok();
                }
            }
            Command::RenameWorkspace(id) => self.start_rename(Named::Workspace(id), tx),
            Command::SetWorkspaceMaterial(id, material) => drop(b.set_workspace_material(id, material)),
            Command::SelectWorkspaceRelative(by) => b.select_workspace_relative(by),
            Command::SetAccent(id, accent) => drop(b.set_workspace_accent(id, accent)),
            Command::MoveWorkspace(id, index) => drop(b.move_workspace(id, index)),
            Command::DeleteWorkspace(id) => drop(b.delete_workspace(id)),

            Command::SplitNew => {
                if b.workspace().split().is_none() {
                    b.split_new();
                }
            }
            Command::SplitWith(id) => drop(b.split_with(id)),
            Command::SplitAt(id, left) => drop(b.split_at(id, left)),
            Command::SetKeep(id, keep) => drop(b.set_keep(id, keep)),
            Command::SetAwake(site, awake) => {
                b.library.set_awake(&site, awake);
                self.rest_wake = 0.0;
            }
            Command::ExitSplit => b.exit_split(),
            Command::OtherPane => b.other_pane(),
            Command::SwapPanes => b.swap_panes(),
            Command::EvenPanes => b.set_split_ratio(0.5),

            Command::ToggleBookmark => {
                let tab = b.tab(front).unwrap_or(b.active_tab());
                if tab.location().is_web() {
                    let (url, title) = (tab.location().url().to_owned(), tab.title().to_owned());
                    b.library.toggle_bookmark(&url, &title);
                }
            }
            Command::NewWorkset => {
                let mut name = TextEdit::new(b.workspace().name());
                name.focused = true;
                name.set_selection(0, name.text.len());
                self.draft = Some(Draft { name, left_out: Default::default() });
                self.show_page(InternalPage::Worksets);
            }
            Command::PickTab(id) => {
                if let Some(draft) = &mut self.draft
                    && !draft.left_out.remove(&id)
                {
                    draft.left_out.insert(id);
                }
            }
            Command::SaveWorkset => {
                let made = self.draft.as_ref().and_then(|draft| {
                    let name = draft.name.text.trim();
                    let name = if name.is_empty() { b.workspace().name() } else { name };
                    b.workset(name, |id| !draft.left_out.contains(&id))
                });
                if self.keep_workset(made, tx) {
                    self.draft = None;
                }
            }
            Command::CancelWorkset => self.draft = None,
            Command::KeepTabs(cargo) => {
                let (ids, name) = match &cargo {
                    Cargo::Tabs(ids) => match ids[..] {
                        [id] => (ids.clone(), b.tab(id).map(|tab| tab.title().to_owned())),
                        _ => (ids.clone(), Some("Chosen tabs".to_owned())),
                    },
                    Cargo::Group(id) => {
                        let own = b.workspace().members(*id).map(Tab::id).collect();
                        (own, b.workspace().group(*id).map(|group| group.name().to_owned()))
                    }
                };
                let set = name.and_then(|name| b.workset(&name, |id| ids.contains(&id)));
                self.keep_workset(set, tx);
            }
            Command::OpenAt(url, place, private) => {
                if let Some(location) = Location::from_outside(&url)
                    && let Ok(id) = b.open_at(location, place, private)
                {
                    let undo = Undo::Arrived(id);
                    // In the list in sight it speaks for itself.
                    if place.workspace == b.workspace().id() { self.undo = Some(undo) } else { self.can_undo(undo, tx) }
                }
            }
            Command::BookmarkLink(url) => {
                if !b.library.is_bookmarked(&url) && b.library.toggle_bookmark(&url, display_url(&url)) {
                    self.can_undo(Undo::Bookmarked(vec![url]), tx);
                }
            }
            Command::KeepLink(url) => {
                if let Some(index) = b.library.add_page_workset(&url, display_url(&url)) {
                    let name = b.library.worksets()[index].name().to_owned();
                    self.can_undo(Undo::Saved(name), tx);
                }
            }
            Command::Bookmark(cargo) => {
                let new = b.as_bookmarks(&cargo);
                let urls: Vec<String> = new.iter().map(|bookmark| bookmark.url.clone()).collect();
                if b.library.add_bookmarks(new) > 0 {
                    self.can_undo(Undo::Bookmarked(urls), tx);
                }
            }
            Command::OpenWorkset(index, own) => {
                if let Some(name) = b.library.worksets().get(index).map(|set| set.name().to_owned())
                    && let Some(opened) = b.open_workset(index, own)
                {
                    self.can_undo(Undo::Opened(name, opened), tx);
                }
            }
            Command::RenameWorkset(index) => {
                if let Some(name) = b.library.worksets().get(index).map(|set| set.name().to_owned()) {
                    self.start_retitle(Retitled::Workset(index), &name);
                }
            }
            Command::OpenSnapshot(index) => {
                if index < self.snapshots.len() {
                    b.open_session(self.snapshots.remove(index).1);
                }
            }
            Command::ExportSettings | Command::ExportTabs => {
                let tabs = command == Command::ExportTabs;
                let mut options = FileDialogOptions::new().filter("Auren", &["json"]).add_to_recent(false);
                options.file_name = Some(if tabs { "Auren tabs.json" } else { "Auren settings.json" }.to_owned());
                tx.save_file(options, move |s: &mut Shell, answer, _| {
                    if let Ok(Some(path)) = answer {
                        let file = if tabs { s.browser.portable_tabs() } else { s.browser.portable_settings() };
                        let saved = s.store.as_mut().map(|store| store.write_portable(&file, &path));
                        s.outcome = match saved {
                            Some(Err(error)) => format!("The file could not be saved. {error}"),
                            _ => "Saved.".to_owned(),
                        };
                    }
                });
            }
            Command::ImportPortable => {
                let options = FileDialogOptions::new().filter("Auren", &["json"]).add_to_recent(false);
                tx.open_file(options, |s: &mut Shell, answer, tx| {
                    if let Ok(Some(path)) = answer {
                        s.take_in(&path, tx);
                    }
                });
            }
            Command::CreateProfile => {
                let name = std::mem::take(&mut self.new_profile).text.clone();
                self.with_profiles(|profiles| {
                    let id = profiles.create(&name)?;
                    profiles.open(&id)
                });
            }
            Command::OpenProfile(id) => self.with_profiles(|profiles| profiles.open(&id)),
            Command::RenameProfile(id) => {
                if let Some(name) = self.people.iter().find(|p| p.id == id).map(|p| p.name.clone()) {
                    self.start_retitle(Retitled::Profile(id), &name);
                }
            }
            Command::SetProfileAccent(id, accent) => self.with_profiles(|profiles| profiles.set_accent(&id, accent)),
            Command::RemoveProfile(id, _) => self.with_profiles(|profiles| profiles.remove(&id)),
            Command::DismissAlarm => self.alarm = None,
            Command::RemoveWorkset(index) => {
                if let Some(set) = b.library.remove_workset(index) {
                    self.can_undo(Undo::Removed(index, set), tx);
                }
            }
            Command::Undo => {
                self.note_until = None;
                match self.undo.take() {
                    Some(Undo::Opened(_, opened)) => b.undo_open(opened),
                    Some(Undo::Saved(name)) => {
                        if let Some(index) = b.library.worksets().iter().position(|set| set.name() == name) {
                            b.library.remove_workset(index);
                        }
                    }
                    Some(Undo::Removed(index, set)) => b.library.restore_workset(index, set),
                    Some(Undo::Hidden(rule)) => self.shield.remove_rule(&rule),
                    Some(Undo::Fixed(site)) => {
                        self.shield.pause(&site, false);
                        let here = auren_shield::site_of(b.active_tab().location().url());
                        if here.as_ref() == Some(&site) {
                            self.reload_with_care(active);
                        }
                    }
                    Some(Undo::Closed(ids)) => b.undo_close(&ids),
                    Some(Undo::Tidied(_, closed, was)) => {
                        b.rearrange(was);
                        b.undo_close(&closed);
                        tx.motion(motion::SNAP);
                    }
                    Some(Undo::Arrived(id)) => drop(b.close_tab(id)),
                    Some(Undo::Sorted(url, was)) => drop(b.library.move_bookmark(&url, &was)),
                    Some(Undo::Bookmarked(urls)) => {
                        for url in &urls {
                            b.library.remove_bookmark(url);
                        }
                    }
                    Some(Undo::Moved(_, was, back)) => {
                        b.rearrange(was);
                        back.map(|id| b.select_tab(id));
                        tx.motion(motion::SNAP);
                    }
                    None => {}
                }
            }
            Command::MoveBookmark(url, to) => {
                let was = b.library.bookmark_place(&url);
                if b.library.move_bookmark(&url, &to) {
                    self.undo = was.map(|was| Undo::Sorted(url, was));
                }
            }
            Command::RenameBookmark(url) => {
                if let Some(bookmark) = b.library.bookmarks().iter().find(|b| b.url == url) {
                    let title = bookmark.title.clone();
                    self.start_retitle(Retitled::Bookmark(url), &title);
                }
            }
            Command::RenameFolder(name) => self.start_retitle(Retitled::Folder(name.clone()), &name),
            Command::ChooseFolder(url) => {
                self.filing = if self.filing.as_ref() == Some(&url) { None } else { Some(url) };
            }
            Command::FileBookmark(url, folder) => {
                b.library.file_bookmark(&url, &folder);
                self.filing = None;
            }
            Command::NewFolder(url) => {
                let taken = b.library.folders();
                let name = (1..)
                    .map(|n| if n == 1 { "New folder".to_owned() } else { format!("New folder {n}") })
                    .find(|name| !taken.contains(&name.as_str()))
                    .unwrap_or_default();
                b.library.file_bookmark(&url, &name);
                self.filing = None;
                self.start_retitle(Retitled::Folder(name.clone()), &name);
            }
            Command::ImportBookmarks => {
                let options = FileDialogOptions::new().filter("Bookmarks", &["html", "htm"]).add_to_recent(false);
                tx.open_file(options, |s: &mut Shell, answer, tx| {
                    if let Ok(Some(path)) = answer {
                        s.import_bookmarks(&path);
                        s.changed(tx);
                    }
                });
            }
            Command::ExportBookmarks => {
                let mut options = FileDialogOptions::new().filter("Bookmarks", &["html"]).add_to_recent(false);
                options.file_name = Some("Auren bookmarks.html".to_owned());
                tx.save_file(options, |s: &mut Shell, answer, _| {
                    if let Ok(Some(path)) = answer {
                        let html = write_html(s.browser.library.bookmarks());
                        s.outcome = match std::fs::write(&path, html) {
                            Ok(()) => format!("Saved {}.", bookmarks_count(s.browser.library.bookmarks().len())),
                            Err(error) => format!("The bookmarks could not be saved. {error}"),
                        };
                    }
                });
            }
            Command::RemoveBookmark(url) => drop(b.library.remove_bookmark(&url)),
            // Tabs do not know when they were where, so either choice clears all of their trails.
            Command::ClearHistory | Command::ClearLastHour => {
                let now = unix_now();
                let from = if command == Command::ClearHistory { 0 } else { now.saturating_sub(3600) };
                self.icons_unsaved = true;
                // A session of an earlier day is a list of addresses too.
                self.snapshots.clear();
                if let Some(store) = &mut self.store {
                    store.forget_snapshots();
                }
                b.library.forget_since(from);
                if from == 0 {
                    b.library.clear_zooms();
                }
                b.forget_trails();
                self.with_engine(|engine| engine.forget_visits(from, now + 1));
                self.with_engine(|engine| engine.forget_trails());
            }
            Command::RemoveVisit(url, at) => {
                b.library.remove_visit(&url, at);
                // The engine notes a visit when it begins, Auren when the page has loaded.
                self.with_engine(|engine| engine.forget_visits(at.saturating_sub(120), at + 2));
            }
            Command::ClearSiteData => self.with_engine(|engine| engine.clear_site_data()),
            Command::ClearCache => self.with_engine(|engine| engine.clear_cache()),
            Command::ClearThisSite => {
                let tab = b.active();
                self.with_engine(|engine| engine.clear_site(tab));
            }
            Command::CancelDownload(id) => self.with_engine(|engine| engine.cancel_download(id)),
            Command::RevealDownload(id) => {
                let done = |d: &&Download| d.id == id && d.state == DownloadState::Done;
                if let Some(path) = self.downloads.iter().find(done).map(|d| d.path.clone()) {
                    self.with_engine(|engine| engine.reveal(&path));
                }
            }
            Command::ClearDownloads => {
                // One that could go on is let go of first.
                for d in self.downloads.iter().filter(|d| d.state == DownloadState::Failed && d.resumable) {
                    if let Some(engine) = &mut self.engine {
                        engine.cancel_download(d.id);
                    }
                }
                self.downloads.retain(|d| matches!(d.state, DownloadState::Running | DownloadState::Paused));
            }
            Command::PauseDownload(id) => self.with_engine(|engine| engine.pause_download(id)),
            Command::ResumeDownload(id) => self.with_engine(|engine| engine.resume_download(id)),
            Command::ChooseDownloadFolder => {
                let options = FileDialogOptions::new();
                tx.open_folder(options, |s: &mut Shell, answer, tx| {
                    if let Ok(Some(folder)) = answer {
                        s.set_download_folder(Some(folder), tx);
                    }
                });
            }
            Command::ResetDownloadFolder => self.set_download_folder(None, tx),
            Command::SetGrant(origin, permission, allowed) => {
                self.with_engine(|engine| engine.set_grant(&origin, permission, allowed));
            }
            Command::Quit => {
                if self.may_leave(tx) {
                    self.keep();
                    tx.quit();
                }
            }

            Command::ToggleSidebar => match b.prefs.sidebar() {
                mode if mode.hides() && self.reveal.shown() => self.hide_sidebar(tx),
                SidebarMode::Sleek | SidebarMode::Immersive => {
                    self.reveal.call(tx.clock());
                    self.enter_sidebar = true;
                }
                SidebarMode::Compact => self.set_sidebar(SidebarMode::Pinned, tx),
                SidebarMode::Pinned if b.prefs.sidebar_hides => {
                    let immersive = b.prefs.sidebar_immersive;
                    self.set_sidebar(if immersive { SidebarMode::Immersive } else { SidebarMode::Sleek }, tx);
                }
                SidebarMode::Pinned => self.set_sidebar(SidebarMode::Compact, tx),
            },
            Command::SetSidebar(mode) => self.set_sidebar(mode, tx),
            Command::ToggleSleek => {
                let mode =
                    if b.prefs.sidebar() == SidebarMode::Sleek { SidebarMode::Pinned } else { SidebarMode::Sleek };
                self.set_sidebar(mode, tx);
            }
            Command::ToggleImmersive => {
                let leave = b.prefs.sidebar() == SidebarMode::Immersive;
                let before = self.before_immersive.replace(b.prefs.sidebar()).unwrap_or(SidebarMode::Pinned);
                self.set_sidebar(if leave { before } else { SidebarMode::Immersive }, tx);
            }
            Command::ShowShield if b.active_tab().location().is_web() => {
                self.overlay = Some(Overlay::Shield(self.under_address()));
                self.with_engine(|engine| engine.count_hidden(active));
                tx.motion(motion::SNAP);
            }
            Command::ShowShield => self.show_page(InternalPage::Shield),
            Command::SetShieldHere(on) => self.set_shield_here(on, false),
            Command::FixSite(fix) => {
                self.set_shield_here(!fix, true);
                if let Some(site) = auren_shield::site_of(self.browser.active_tab().location().url()).filter(|_| fix) {
                    self.can_undo(Undo::Fixed(site), tx);
                }
                self.reload_with_care(active);
            }
            Command::SetShieldSite(site, excepted) => self.shield.set_site(&site, excepted),
            Command::SetShieldLevel(level) => {
                self.shield.set_level(level);
                self.stale_shield = Some(active);
            }
            Command::SetShieldParts(parts) => self.shield.set_custom(parts),
            Command::SetShieldAggressive(on) => self.shield.set_aggressive(on),
            Command::SetShieldList(id, on) => self.shield.set_list(id, on),
            Command::GetShieldLists => {
                for id in ["easylist", "easyprivacy"] {
                    self.shield.set_list(id, true);
                }
            }
            Command::UpdateShieldLists => self.shield.update(),
            Command::SetShieldRefresh(on) => self.shield.set_refresh(on),
            Command::AddShieldRule => {
                self.shield_says = match self.shield.add_rule(&self.rule.text) {
                    Ok(()) => {
                        self.rule = TextEdit::default();
                        String::new()
                    }
                    Err(refused) => refused.says().to_owned(),
                };
            }
            Command::RemoveShieldRule(rule) => self.shield.remove_rule(&rule),
            Command::ImportShieldRules => {
                let options = FileDialogOptions::new().filter("Rules", &["txt"]).add_to_recent(false);
                tx.open_file(options, |s: &mut Shell, answer, _| {
                    if let Ok(Some(path)) = answer {
                        s.shield_says = s.import_rules(&path);
                    }
                });
            }
            Command::ExportShieldRules => {
                let mut options = FileDialogOptions::new().filter("Rules", &["txt"]).add_to_recent(false);
                options.file_name = Some("Auren Shield rules.txt".to_owned());
                tx.save_file(options, |s: &mut Shell, answer, _| {
                    if let Ok(Some(path)) = answer {
                        let rules = &s.shield.look().settings.rules;
                        let text = format!("! Title: My rules from Auren Shield\n{}\n", rules.join("\n"));
                        s.shield_says = match std::fs::write(&path, text) {
                            Ok(()) => "Saved.".to_owned(),
                            Err(error) => format!("The rules could not be saved. {error}"),
                        };
                    }
                });
            }
            Command::ResetShieldCounts => self.shield.reset_counts(),
            Command::PickElement => {
                if self.pages.contains_key(&active) && !b.active_tab().private() {
                    self.picking = Some(active);
                    self.with_engine(|engine| {
                        engine.pick(active);
                        engine.focus(active);
                    });
                }
            }
            Command::KeepPick => {
                if let Some((id, pick)) = self.picked.take()
                    && let Some(site) = self.browser.tab(id).and_then(|tab| auren_shield::site_of(tab.location().url()))
                {
                    let rule = format!("{site}##{}", pick.selector);
                    if self.shield.add_rule(&rule).is_ok() {
                        self.can_undo(Undo::Hidden(rule), tx);
                    }
                    self.with_engine(|engine| engine.try_hiding(id, None));
                    self.focus_page();
                }
            }
            Command::DropPick => {
                self.drop_pick();
                self.focus_page();
            }
            Command::HideSidebar => self.hide_sidebar(tx),
            Command::ShowSite if b.active_tab().location().is_web() => {
                self.overlay = Some(Overlay::Site(self.under_address()));
                self.with_engine(|engine| engine.list_grants());
                tx.motion(motion::SNAP);
            }
            Command::ShowSite => {}
            Command::SetDwell(dwell) => b.prefs.sidebar_dwell = dwell,
            Command::SetSense(sense) => b.prefs.sidebar_sense = sense,
            Command::SetLinger(linger) => b.prefs.sidebar_linger = linger,
            Command::SetQuality(quality) => {
                b.prefs.quality = quality;
                tx.color_motion(motion::REFLOW);
            }
            Command::SetPower(power) => b.prefs.power = power,
            Command::SetHome(home) => b.prefs.home = home,
            Command::SetDate(on) => b.prefs.date = on,
            Command::SetNote(on) => b.prefs.note = on,
            Command::SetPictureLight(light) => b.prefs.picture_light = f32::from(light.min(100)) / 100.0,
            Command::SetRecentTabs(on) => {
                b.prefs.recent_tabs = on;
                self.rekey();
            }
            Command::SetCloseShown(on) => b.prefs.close_shown = on,
            Command::AskKeys(id) => {
                self.asking = if self.asking == Some(id) { None } else { Some(id) };
                self.answer.clear();
            }
            Command::ClearKeys(id) => {
                b.prefs.keys.insert(id.to_owned(), Vec::new());
                self.rekey();
            }
            Command::ResetKeys(which) => {
                match which {
                    Some(id) => drop(b.prefs.keys.remove(id)),
                    None => b.prefs.keys.clear(),
                }
                self.rekey();
            }
            Command::SetGestures(on) => {
                b.prefs.gestures = on;
                self.with_engine(|engine| engine.set_gestures(on));
            }
            Command::SetGesture(direction, id) => {
                b.prefs.gesture_actions.insert(direction.to_owned(), id.to_owned());
            }
            Command::ResetSidebarWidth => {
                b.prefs.sidebar_width = Preferences::SIDEBAR_DEFAULT;
                tx.motion(motion::GLIDE);
            }
            Command::ToggleFullScreen if self.focus => {
                self.focus = false;
                tx.set_full_screen(false);
            }
            Command::ToggleFullScreen => tx.toggle_full_screen(),
            Command::ToggleFocusMode => {
                self.focus = !self.focus;
                tx.set_full_screen(self.focus);
            }
            Command::EditAddress => {
                // A new tab has a field of its own to open under.
                let new_tab = b.active_tab().location().is_new_tab();
                if self.sleek() && !new_tab {
                    self.reveal.call(tx.clock());
                }
                let b = &self.browser;
                self.overlay = Some(Overlay::Finder(Box::new(Finder::address(b.active_tab().location()))));
                tx.motion(motion::SNAP);
                tx.focus(FINDER_INPUT, false);
            }
            Command::OpenPalette => {
                let undo = self.undo.as_ref().map(Undo::says);
                self.overlay = Some(Overlay::Finder(Box::new(Finder::palette(undo))));
                tx.motion(motion::SNAP);
                tx.focus(FINDER_INPUT, false);
            }
            Command::QuickSwitch => {
                self.overlay = Some(Overlay::Finder(Box::new(Finder::switch(self.recent.clone()))));
                tx.motion(motion::SNAP);
                tx.focus(FINDER_INPUT, false);
            }
            Command::Dismiss => self.focus_page(),

            Command::CycleTheme => self.set_theme(self.browser.prefs.theme.next(), tx),
            Command::SetTheme(theme) => self.set_theme(theme, tx),
            Command::SetMotion(motion) => b.prefs.motion = motion,
            Command::SetStartup(startup) => b.prefs.startup = startup,
            Command::SetSearch(search) => {
                b.prefs.search = search;
                b.prefs.engine = None;
            }
            Command::AddEngine => {
                let added = SearchEngine::read(&self.engine_edit.text).and_then(|engine| b.prefs.add_engine(engine));
                self.engine_says = added.err().unwrap_or_default();
                if added.is_ok() {
                    self.engine_edit = TextEdit::default();
                }
            }
            Command::UseEngine(keyword) => b.prefs.engine = Some(keyword),
            Command::RemoveEngine(keyword) => {
                b.prefs.engines.retain(|engine| engine.keyword != keyword);
                b.prefs.engine.take_if(|used| *used == keyword);
            }
            Command::SetClock(on) => b.prefs.clock = on,
            Command::SetShortcuts(on) => b.prefs.shortcuts = on,
            Command::ChooseWallpaper => {
                let kinds = ["jpg", "jpeg", "png", "bmp", "webp", "heic"];
                let options = FileDialogOptions::new().filter("Pictures", &kinds).add_to_recent(false);
                tx.open_file(options, |s: &mut Shell, answer, tx| {
                    if let Ok(Some(path)) = answer {
                        s.browser.prefs.wallpaper = Some(path);
                        s.changed(tx);
                    }
                });
            }
            Command::ResetWallpaper => b.prefs.wallpaper = None,
            Command::SetMaterial(material) => {
                b.prefs.material = material;
                tx.color_motion(motion::REFLOW);
            }
            Command::SetSolid(solid) => b.prefs.solid = solid,
            Command::SetLayout(layout) => {
                b.prefs.layout = layout;
                tx.motion(motion::GLIDE);
            }
            Command::SetTracking(tracking) => {
                b.prefs.tracking = tracking;
                self.with_engine(|engine| engine.set_tracking(tracking));
            }
            Command::SetMemory(memory) => {
                b.prefs.memory = memory;
                self.rest_wake = 0.0;
            }
        }
        if many {
            let gone: Vec<TabId> = self.browser.closed_ids().into_iter().filter(|id| !before.contains(id)).collect();
            if gone.len() > 1 {
                self.can_undo(Undo::Closed(gone), tx);
            }
        }
        if let Some((was, (what, far))) = moves
            && self.browser.arrangement() != was
        {
            let undo = Undo::Moved(what, was, goes.then_some(active));
            // A tab that is still in sight needs no note about it.
            if far { self.can_undo(undo, tx) } else { self.undo = Some(undo) }
        }
        if self.browser.active() != active {
            if self.picking.is_some() || self.picked.is_some() {
                self.drop_pick();
            }
            self.asking = None;
            self.filter = TextEdit::default();
            self.show_active(tx);
        }
        if let Some(name) = sought {
            self.filter = TextEdit::new(name);
        }
        if arrives {
            self.reveal.dismiss(tx.clock());
        }
        self.settle_peek();
        self.sync_pages();
        let typing = self.overlay.is_some() || self.rename.is_some() || self.finding() || self.enter_sidebar;
        if typing || !self.browser.active_tab().location().is_web() {
            self.with_engine(|engine| engine.unfocus());
        } else if self.peeking() != peeking {
            // One that has just been opened gets the keyboard once its page is there, and Esc until then.
            match self.peeking() {
                Some(_) => self.with_engine(|engine| engine.unfocus()),
                None => self.focus_page(),
            }
        } else if self.browser.active() != active {
            // As in any browser, a tab that was switched to has the keyboard.
            self.focus_page();
        }
        self.changed(tx);
    }

    /// Has the keys go by what the preferences say now.
    fn rekey(&mut self) {
        (self.asking, self.answer) = (None, String::new());
        keymap::install(keymap::Keymap::new(&self.browser.prefs));
    }

    /// Takes keys pressed for an action, unless they are spoken for.
    fn answer_keys(&mut self, id: &'static str, event: &KeyEvent, tx: &mut Tx) {
        if event.key == Key::Escape && event.mods == rune::Mods::NONE {
            (self.asking, self.answer) = (None, String::new());
            return;
        }
        let Some(chord) = keymap::chord(event) else { return };
        let spelled = keymap::spelled(&chord);
        match keymap::check(&self.browser.prefs, id, &chord) {
            Ok(()) => {
                self.browser.prefs.keys.insert(id.to_owned(), vec![chord]);
                self.rekey();
                self.changed(tx);
            }
            Err(keymap::Refused::Reserved) => {
                self.answer = format!("{spelled} belongs to Windows or to editing text.");
            }
            Err(keymap::Refused::Taken(action)) => {
                self.answer = format!("{spelled} is already used for “{}”.", action.name);
            }
        }
    }

    fn drop_pick(&mut self) {
        if let Some(id) = self.picking.take() {
            self.with_engine(|engine| engine.cancel_pick(id));
        }
        if let Some((id, _)) = self.picked.take() {
            self.with_engine(|engine| engine.try_hiding(id, None));
        }
    }

    /// Where what belongs to the address opens.
    fn under_address(&self) -> [f32; 2] {
        let shown = !self.sleek() || self.reveal.mounted();
        if toolbar::in_sidebar(self) && shown {
            let [x, y] = sidebar::origin(self);
            [x + theme::GUTTER, y + theme::TOOLBAR_H + 36.0]
        } else if toolbar::in_sidebar(self) {
            [12.0, theme::STRIP_H]
        } else {
            [self.site_at.get(), theme::TOOLBAR_H - 4.0]
        }
    }

    /// Turns Shield on or off for the site being shown. A private tab's site is never written down.
    fn set_shield_here(&mut self, on: bool, for_now: bool) {
        let tab = self.browser.active_tab();
        let Some(site) = auren_shield::site_of(tab.location().url()) else { return };
        if for_now || tab.private() {
            self.shield.pause(&site, !on);
        } else {
            self.shield.pause(&site, false);
            self.shield.set_site(&site, !on);
        }
        self.stale_shield = Some(tab.id());
    }

    /// Loads a page anew, but asks first if something typed into it would be lost.
    fn reload_with_care(&mut self, tab: TabId) {
        self.reloading = Some(tab);
        self.with_engine(|engine| engine.ask_edited(tab));
    }

    /// Takes in settings, worksets or tabs from a file.
    fn take_in(&mut self, path: &Path, tx: &mut Tx) {
        let Some(store) = &mut self.store else { return };
        self.outcome = match store.take_in(&mut self.browser, path) {
            Ok(taken) => {
                let mut parts = Vec::new();
                if taken.settings {
                    parts.push("your settings".to_owned());
                }
                if taken.worksets > 0 {
                    parts.push(count(taken.worksets, "workset"));
                }
                if taken.tabs > 0 {
                    parts.push(count(taken.tabs, "tab"));
                }
                if parts.is_empty() {
                    "There was nothing new in the file.".to_owned()
                } else {
                    format!("Took in {}.", parts.join(" and "))
                }
            }
            Err(error) => error,
        };
        // The engine and the keys go by the settings too, as at the start.
        self.started = false;
        self.changed(tx);
    }

    fn import_rules(&self, path: &Path) -> String {
        const MOST: u64 = 2 * 1024 * 1024;
        if std::fs::metadata(path).is_ok_and(|file| file.len() > MOST) {
            return "The file is too large to be rules of your own.".to_owned();
        }
        match std::fs::read_to_string(path) {
            Ok(text) => match self.shield.add_rules(&text) {
                (added, 0) => format!("Added {added}."),
                (added, refused) => format!("Added {added}. {refused} could not be used."),
            },
            Err(error) => format!("The file could not be read. {error}"),
        }
    }

    /// What a command moves, in words, and whether it goes where it is not seen.
    fn moving(&self, command: &Command) -> Option<(String, bool)> {
        let to = |what: String, workspace| {
            let to = self
                .browser
                .workspaces()
                .iter()
                .find(|w| w.id() == workspace && w.id() != self.browser.workspace().id());
            to.map_or((format!("Moved {what}"), false), |to| (format!("Moved {what} to {}", to.name()), true))
        };
        Some(match command {
            Command::Put(Cargo::Tabs(ids), place) | Command::PutAndGo(Cargo::Tabs(ids), place) => {
                let (what, far) = to(worksets::tabs(ids.len()), place.workspace);
                (what, far || ids.len() > 1)
            }
            Command::Put(Cargo::Group(id), place) | Command::PutAndGo(Cargo::Group(id), place) => {
                let groups = self.browser.workspaces().iter().flat_map(|w| w.groups());
                let name = groups.filter(|group| group.id() == *id).map(|group| group.name().to_owned()).next()?;
                to(name, place.workspace)
            }
            Command::MoveToWorkspace(_, workspace) => to(worksets::tabs(1), *workspace),
            Command::MoveChosen(workspace) => to(worksets::tabs(self.chosen.len()), *workspace),
            Command::GroupChosen => (format!("Moved {}", worksets::tabs(self.chosen.len())), false),
            Command::SetPinned(..) | Command::PinActive | Command::SetGroup(..) => ("Moved 1 tab".to_owned(), false),
            Command::SplitAt(id, _) => {
                let split = self.browser.workspace().split();
                (format!("Opened {} beside", self.browser.tab(*id)?.title()), split.is_some_and(|s| !s.contains(*id)))
            }
            _ => return None,
        })
    }

    fn can_undo(&mut self, undo: Undo, tx: &mut Tx) {
        self.undo = Some(undo);
        self.note_until = Some(tx.clock() + worksets::NOTE);
        tx.wake_after(Duration::from_secs_f64(worksets::NOTE));
    }

    fn keep_workset(&mut self, set: Option<Workset>, tx: &mut Tx) -> bool {
        let Some(index) = set.and_then(|set| self.browser.library.add_workset(set)) else { return false };
        let name = self.browser.library.worksets()[index].name().to_owned();
        self.can_undo(Undo::Saved(name), tx);
        true
    }

    fn keep_peek(&mut self, tx: &mut Tx) {
        let Some(id) = self.browser.keep_peek() else { return };
        // It was not in the history while it was only looked at.
        if let Some(tab) = self.browser.tab(id).filter(|tab| tab.trust() != auren_core::Trust::Unknown) {
            self.record_visit(tab.id());
        }
        tx.motion(motion::SNAP);
    }

    fn record_visit(&mut self, id: TabId) {
        let Some(tab) = self.browser.tab(id).filter(|t| t.location().url().starts_with("http") && !t.private()) else {
            return;
        };
        let (url, title) = (tab.location().url().to_owned(), tab.page_title().unwrap_or("").to_owned());
        self.browser.library.record_visit(&url, &title, unix_now());
    }

    /// What dragging with the right button in a direction does.
    fn gesture(&self, direction: Direction) -> Option<&'static keymap::Action> {
        let chosen = self.browser.prefs.gesture_actions.get(direction.id());
        keymap::find(chosen.map_or(direction.usual(), String::as_str))
    }

    fn set_theme(&mut self, theme: ThemePreference, tx: &mut Tx) {
        self.browser.prefs.theme = theme;
        tx.set_color_scheme(scheme(theme));
        self.with_engine(|engine| engine.set_dark(page_scheme(theme)));
        tx.color_motion(motion::REFLOW);
    }

    /// Shows an internal page: the tab already on it, else this tab if blank, else a new one.
    fn show_page(&mut self, page: InternalPage) {
        match (page, &self.store, &self.profiles) {
            (InternalPage::Worksets, Some(store), _) => self.snapshots = store.snapshots(),
            (InternalPage::Profiles, _, Some(profiles)) => self.people = profiles.list(),
            _ => {}
        }
        let location = Location::Internal(page);
        let open = self.browser.workspace().tabs().iter().find(|t| *t.location() == location).map(|t| t.id());
        match open {
            Some(id) => drop(self.browser.select_tab(id)),
            None if self.browser.active_tab().location().is_new_tab() => self.go(self.browser.active(), location),
            None => drop(self.browser.open_tab(location)),
        }
    }

    /// The same menu as a right click opens, for the keyboard.
    fn open_menu_at_tab(&mut self, id: TabId, tx: &mut Tx) {
        self.open_menu(MenuKind::Tab(id), [0.0, 0.0], tx);
        if let Some(Overlay::Menu(menu)) = &mut self.overlay {
            menu.beside = true;
            menu.selected = Some(0);
        }
    }

    fn open_menu(&mut self, kind: MenuKind, at: [f32; 2], tx: &mut Tx) {
        let mut menu = Menu::new(kind, at);
        if let MenuKind::Tab(id) = kind {
            menu.muted = self.pages.get(&id).map(|page| page.muted);
            if self.chosen.contains(&id) {
                menu.chosen = self.chosen.iter().copied().collect();
            }
            menu.idle = self.pages.contains_key(&id) && !self.shown().contains(&id);
        }
        self.overlay = Some(Overlay::Menu(menu));
        tx.motion(motion::SNAP);
    }

    fn start_rename(&mut self, what: Named, tx: &mut Tx) {
        let mut workspaces = self.browser.workspaces().iter();
        let name = match what {
            Named::Workspace(id) => workspaces.find(|w| w.id() == id).map(|w| w.name()),
            Named::Group(id) => workspaces.find_map(|w| w.group(id)).map(|group| group.name()),
        };
        let Some(name) = name.map(str::to_owned) else { return };
        match self.browser.prefs.sidebar() {
            SidebarMode::Pinned => {}
            SidebarMode::Compact => self.set_sidebar(SidebarMode::Pinned, tx),
            SidebarMode::Sleek | SidebarMode::Immersive => self.reveal.call(tx.clock()),
        }
        // Focused through the model: a menu that is closing hands focus back to its opener.
        let mut edit = TextEdit::new(name.as_str());
        edit.focused = true;
        edit.set_selection(0, name.len());
        self.rename = Some((what, edit));
    }

    fn finish_rename(&mut self, keep: bool, tx: &mut Tx) {
        if let Some((what, edit)) = self.rename.take()
            && keep
        {
            match what {
                Named::Workspace(id) => self.browser.rename_workspace(id, &edit.text).ok(),
                Named::Group(id) => self.browser.rename_group(id, &edit.text).ok(),
            };
            self.changed(tx);
        }
    }

    // The sidebar.

    /// Whether the page has the window's width and the sidebar is out of sight until wanted.
    fn sleek(&self) -> bool {
        self.browser.prefs.sidebar().hides()
    }

    /// Whether the strip above the page is out of sight as well.
    fn immersive(&self) -> bool {
        self.browser.prefs.sidebar() == SidebarMode::Immersive
    }

    /// Brings the strip of Immersive mode out for a moment. It is Auren's own, so what it says of the
    /// page can be relied on, and no page can keep it from showing.
    fn announce(&mut self, tx: &mut Tx) {
        if self.immersive() {
            self.crown.call(tx.clock());
            self.announce = Some(tx.clock() + ANNOUNCE);
        }
    }

    fn set_sidebar(&mut self, mode: SidebarMode, tx: &mut Tx) {
        let was = self.browser.prefs.sidebar();
        self.browser.prefs.set_sidebar(mode);
        if was == mode {
            return;
        }
        (self.reveal, self.over_panel, self.sizing) = (Reveal::default(), false, false);
        (self.crown, self.over_crown, self.wing) = (Reveal::default(), false, wing::Wing::default());
        self.announce(tx);
        if mode.hides() && was == SidebarMode::Pinned {
            // The pointer may well be on it, which is not known until it has been drawn there.
            self.over_panel = true;
            // It stays where it was for a moment, over the page now, and is then seen to go.
            self.reveal.release();
        }
        if mode.hides() || was.hides() {
            // The page is given its new size once, not one for every frame of a spring.
            tx.instant();
        } else {
            // One spring for the whole window, so every edge moves together.
            tx.motion(motion::GLIDE);
        }
    }

    /// Scrolls a long list of tabs to the one in use.
    fn show_active(&self, tx: &mut Tx) {
        tx.scroll_into_view(format!("tab-{}", self.browser.active().get()));
    }

    /// Sends a sidebar that is out away, and gives the page the keyboard.
    fn hide_sidebar(&mut self, tx: &mut Tx) {
        self.reveal.dismiss(tx.clock());
        self.enter_sidebar = false;
        self.focus_page();
    }

    /// Brings the hidden sidebar in line with the pointer, the clock and what is in use.
    fn step_sidebar(&mut self, now: f64, tx: &mut Tx) -> bool {
        const TIMER: WakeKey = WakeKey::new(1);
        let crowned = self.step_crown(now, tx);
        let before = self.reveal.shown();
        let changed = if self.sleek() && !self.focus && self.immersed.is_none() {
            let busy = self.overlay.is_some() || (self.peeking().is_some() && !before);
            let signals = Signals {
                edge: self.over_edge,
                panel: self.over_panel,
                held: before && (busy || self.rename.is_some() || self.carry.under_way() || self.sizing),
                blocked: busy,
            };
            let prefs = &self.browser.prefs;
            self.reveal.step_with(now, signals, prefs.sidebar_dwell.seconds(), prefs.sidebar_linger.seconds())
        } else {
            std::mem::take(&mut self.reveal) != Reveal::default()
        };
        if !self.reveal.mounted() {
            self.over_panel = false;
        }
        match self.reveal.due() {
            Some(due) => tx.wake_at_key(TIMER, due),
            None => tx.cancel_wake(TIMER),
        }
        let shown = self.reveal.shown();
        if shown != before {
            // Nothing was pressed in this frame, so Rune has to be told that this is to be seen.
            tx.animated();
            if shown {
                self.show_active(tx);
            }
            if shown && std::mem::take(&mut self.enter_sidebar) {
                let active = self.browser.active();
                tx.focus_when_shown(format!("tab-{}", active.get()), true);
            }
            if !shown {
                self.give_back_caret();
            }
        }
        changed || crowned
    }

    /// The same for the strip above the page in Immersive mode.
    fn step_crown(&mut self, now: f64, tx: &mut Tx) -> bool {
        const TIMER: WakeKey = WakeKey::new(2);
        let before = self.crown.shown();
        let changed = if self.immersive() && !self.focus && self.immersed.is_none() {
            if self.announce.is_some_and(|until| now >= until) {
                self.announce = None;
                if !self.over_crown && !self.over_top && !self.over_rim {
                    self.crown.dismiss(now);
                }
            }
            let signals = Signals {
                edge: self.over_top || self.over_rim,
                // Whoever is at the top once it has been announced has found it, and leaving sends it away.
                panel: self.over_crown || (self.announce.is_none() && (self.over_top || self.over_rim)),
                held: before && self.overlay.is_some(),
                blocked: self.overlay.is_some() || self.peeking().is_some(),
            };
            let prefs = &self.browser.prefs;
            self.crown.step_with(now, signals, prefs.sidebar_dwell.seconds(), prefs.sidebar_linger.seconds())
        } else {
            self.announce = None;
            std::mem::take(&mut self.crown) != Reveal::default()
        };
        if !self.crown.mounted() {
            self.over_crown = false;
        }
        match self.crown.due().into_iter().chain(self.announce).reduce(f64::min) {
            Some(due) => tx.wake_at_key(TIMER, due),
            None => tx.cancel_wake(TIMER),
        }
        if self.crown.shown() != before {
            tx.animated();
        }
        changed
    }

    fn start_retitle(&mut self, what: Retitled, name: &str) {
        let mut edit = TextEdit::new(name);
        edit.focused = true;
        edit.set_selection(0, name.len());
        self.retitle = Some((what, edit));
    }

    fn finish_retitle(&mut self, keep: bool, tx: &mut Tx) {
        if let Some((what, edit)) = self.retitle.take()
            && keep
        {
            match what {
                Retitled::Bookmark(url) => self.browser.library.rename_bookmark(&url, &edit.text),
                Retitled::Folder(name) => self.browser.library.rename_folder(&name, &edit.text),
                Retitled::Workset(index) => self.browser.library.rename_workset(index, &edit.text),
                Retitled::Profile(id) => self.with_profiles(|profiles| profiles.rename(&id, &edit.text)),
            }
            self.changed(tx);
        }
    }

    fn import_bookmarks(&mut self, path: &Path) {
        // Far more than any real one, and little enough to read at once.
        const LARGEST: u64 = 64 << 20;
        let read = std::fs::metadata(path).and_then(|file| {
            if file.len() > LARGEST {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
            std::fs::read(path)
        });
        self.outcome = match read {
            Err(error) => format!("The file could not be read. {error}"),
            Ok(bytes) => {
                let found = read_html(&String::from_utf8_lossy(&bytes));
                let all = found.len();
                match (all, self.browser.library.add_bookmarks(found)) {
                    (0, _) => "There are no bookmarks in that file.".to_owned(),
                    (_, 0) => "Everything in that file was here already.".to_owned(),
                    (all, new) if all == new => format!("Added {}.", bookmarks_count(new)),
                    (all, new) => {
                        format!("Added {}. {} left out, as repeats or over the limit.", bookmarks_count(new), all - new)
                    }
                }
            }
        };
    }

    // Saving.

    /// Notes that there is something to save.
    fn changed(&mut self, tx: &mut Tx) {
        if self.store.is_some() && self.unsaved_since.is_none() {
            self.unsaved_since = Some(tx.clock());
            tx.wake_after(Duration::from_secs_f64(SAVE_AFTER));
        }
    }

    /// Writes everything that is still unwritten. The process ends without dropping anything, so this has to be
    /// called on the way out.
    fn keep(&mut self) {
        self.save();
        if let Some(store) = &mut self.store {
            store.finish();
        }
        // With what was blocked since they were last written.
        if let Err(error) = self.shield.save_now() {
            eprintln!("auren: Shield's settings could not be saved: {error}");
        }
    }

    fn save(&mut self) {
        self.unsaved_since = None;
        if let Some(store) = &mut self.store {
            store.save(&self.browser);
            if std::mem::take(&mut self.icons_unsaved) {
                // Only of sites that the saved tabs and bookmarks name anyway.
                let tabs = self.browser.workspaces().iter().flat_map(|w| w.tabs()).filter(|tab| !tab.private());
                let urls = tabs.map(|tab| tab.location().url());
                let urls = urls.chain(self.browser.library.bookmarks().iter().map(|b| b.url.as_str()));
                let kept = self.browser.library.worksets().iter().flat_map(|set| set.tabs());
                let urls = urls.chain(kept.map(|tab| tab.url.as_str()));
                let known: std::collections::HashSet<&str> = urls.map(icon_site).collect();
                self.site_icons.retain(|site, _| known.contains(site.as_str()));
                let icons: Vec<(&str, &Icon)> =
                    self.site_icons.iter().map(|(s, kept)| (s.as_str(), &kept.icon)).collect();
                store.save_icons(&icons);
            }
        }
    }

    // Web pages.

    fn with_engine(&mut self, order: impl FnOnce(&mut dyn Engine)) {
        if let Some(engine) = &mut self.engine {
            order(engine.as_mut());
        }
    }

    /// Gives an order about a tab only if a web page is showing in it.
    fn with_page(&mut self, id: TabId, order: impl FnOnce(&mut dyn Engine)) {
        if self.pages.contains_key(&id) && self.browser.tab(id).is_some_and(|t| t.location().is_web()) {
            self.with_engine(order);
        }
    }

    /// Whether the find bar has the keyboard.
    fn finding(&self) -> bool {
        self.find.as_ref().is_some_and(|f| f.tab == self.browser.active() && f.edit.focused)
    }

    fn close_find(&mut self) {
        if let Some(find) = self.find.take() {
            self.with_engine(|engine| engine.find(find.tab, ""));
            self.focus_page();
        }
    }

    /// Passes on what has been typed in the find bar. Returns whether anything changed.
    fn follow_find(&mut self) -> bool {
        let Some(find) = &mut self.find else { return false };
        if find.edit.text == find.sent {
            return false;
        }
        find.sent.clone_from(&find.edit.text);
        (find.current, find.count) = (0, 0);
        let (tab, text) = (find.tab, find.sent.clone());
        self.with_engine(|engine| engine.find(tab, &text));
        true
    }

    /// Pauses pages that have been off screen for as long as the preference allows, and later
    /// closes them; sooner if the computer runs short of memory. A page that plays, downloads, is in
    /// a call or holds something typed is left alone, and pinned and kept tabs keep their pages.
    fn rest_pages(&mut self, now: f64, tx: &mut Tx) {
        let shown = self.shown();
        let memory = self.browser.prefs.memory;
        let saving = self.saving;
        let busy = self.downloading();
        let here = self.browser.workspace().id();
        let mut next = f64::INFINITY;
        let (mut pause, mut unload) = (Vec::new(), Vec::new());
        let mut could = Vec::new();
        for (&id, page) in &mut self.pages {
            if shown.contains(&id) {
                page.hidden_since = None;
                page.rest = Rest::Running;
                page.leaving = None;
                continue;
            }
            let since = *page.hidden_since.get_or_insert(now);
            let paused = match page.rest {
                Rest::Running => false,
                Rest::Paused { edited: false } => true,
                _ => continue,
            };
            let Some(tab) = self.browser.tab(id) else { continue };
            // A pinned page can pause, but stays. So does a private one: its cookies may go with it.
            let kept = why_kept(page, tab, &self.browser, &self.grants, busy);
            if kept.is_some_and(|kept| !kept.passes()) || (paused && (tab.pinned() || tab.private())) {
                continue;
            }
            if kept.is_some() {
                next = next.min(now + LOOK_EVERY);
                continue;
            }
            let elsewhere =
                self.browser.workspaces().iter().any(|w| w.id() != here && w.tabs().iter().any(|t| t.id() == id));
            let idle = Idle {
                saving,
                hidden: now - since,
                paused,
                elsewhere,
                comebacks: self.unloaded.get(&id).map_or(0, |&(_, times)| times),
            };
            could.push((id, idle));
            match memory.rest(idle) {
                Due::Pause => pause.push(id),
                Due::Unload => unload.push(id),
                Due::Wait(seconds) => next = next.min(now + seconds),
                Due::Never => {}
            }
        }
        if pause.is_empty() && unload.is_empty() && !could.is_empty() {
            next = next.min(now + LOOK_EVERY);
            let free = self.engine.as_ref().and_then(|engine| engine.memory());
            if now >= self.memory_seen + LOOK_EVERY * 0.9
                && free.is_some_and(|(free, all)| (free as f64) < all as f64 * memory.reserve())
            {
                self.memory_seen = now;
                let idles: Vec<Idle> = could.iter().map(|(_, idle)| *idle).collect();
                if let Some(index) = Memory::give_way(&idles) {
                    let (id, idle) = could[index];
                    if idle.paused { unload.push(id) } else { pause.push(id) }
                }
            }
        }
        for id in pause {
            if let Some(page) = self.pages.get_mut(&id) {
                page.rest = Rest::Asked;
            }
            self.with_engine(|engine| engine.pause(id));
        }
        for id in unload {
            self.unload(id);
            self.asleep.insert(id, "unloaded to save memory");
            self.unloaded.entry(id).or_default().0 = unix_now() as f64;
        }
        // One timer is enough, unless something became due sooner.
        if next.is_finite() && (self.rest_wake <= now || next < self.rest_wake - 0.5) {
            self.rest_wake = next;
            tx.wake_after(Duration::from_secs_f64((next - now).max(0.1)));
        }
    }

    fn kept(&self, page: &Page, tab: &Tab) -> Option<Kept> {
        why_kept(page, tab, &self.browser, &self.grants, self.downloading())
    }

    /// Unloads a page that is off screen, once it has said where it was scrolled to.
    fn let_go(&mut self, id: TabId, going: Going) {
        let hidden = !self.shown().contains(&id);
        match self.pages.get_mut(&id).filter(|_| hidden) {
            // It says so as it pauses, and goes then.
            Some(page) if page.rest == Rest::Running => {
                (page.rest, page.leaving) = (Rest::Asked, Some(going));
                self.with_engine(|engine| engine.pause(id));
            }
            Some(page) if page.rest == Rest::Asked => page.leaving = Some(going),
            Some(page) if page.rest == (Rest::Paused { edited: true }) && going == Going::IfUntouched => {}
            Some(_) => self.unload(id),
            None => {}
        }
    }

    /// Closes a tab's page. The tab stays, and loads the page again when it is next selected.
    fn unload(&mut self, id: TabId) {
        if self.pages.remove(&id).is_some() {
            self.browser.set_load(id, Load::Idle).ok();
            self.browser.rest_tab(id).ok();
            self.asleep.insert(id, "unloaded when you asked");
            self.with_engine(|engine| engine.close(id));
        }
    }

    fn downloading(&self) -> bool {
        self.downloads.iter().any(|d| matches!(d.state, DownloadState::Running | DownloadState::Paused))
    }

    fn set_download_folder(&mut self, folder: Option<PathBuf>, tx: &mut Tx) {
        self.with_engine(|engine| engine.set_download_folder(folder.as_deref()));
        self.browser.prefs.download_folder = folder;
        self.changed(tx);
    }

    /// Whether an internal page is on screen.
    fn shows(&self, page: InternalPage) -> bool {
        let is = |id| self.browser.tab(id).is_some_and(|t| *t.location() == Location::Internal(page));
        match self.browser.workspace().split() {
            Some(split) => is(split.left) || is(split.right),
            None => is(self.browser.active()),
        }
    }

    fn sample(&mut self, now: f64) {
        let cores = std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64);
        let elapsed = now - self.usage.at;
        let before = std::mem::take(&mut self.usage.processes);
        let share = |process: &Process| {
            let last = before.iter().find(|(p, _)| p.id == process.id)?.0.cpu;
            // Too far apart to say anything about now.
            (elapsed < SAMPLE_EVERY * 3.0).then(|| (process.cpu - last).max(0.0) / elapsed / cores)
        };
        self.usage.processes = self.processes().into_iter().map(|p| (p.clone(), share(&p))).collect();
        self.usage.at = now;
        self.usage.memory = self.engine.as_ref().and_then(|engine| engine.memory());
    }

    /// Tabs on screen.
    fn shown(&self) -> Vec<TabId> {
        match self.browser.workspace().split() {
            Some(split) => vec![split.left, split.right],
            None => vec![self.browser.active()],
        }
        .into_iter()
        .chain(self.peeking())
        .filter(|&id| self.browser.tab(id).is_some_and(|t| t.location().is_web()))
        .collect()
    }

    fn go(&mut self, id: TabId, location: Location) {
        let web = location.is_web();
        if self.browser.navigate(id, location).is_ok() && web {
            self.load(id);
        }
    }

    /// Sends the engine to the tab's address, making a page for it if there is none.
    fn load(&mut self, id: TabId) {
        if !self.pages.contains_key(&id)
            && let Some((at, times)) = self.unloaded.get_mut(&id)
        {
            *times = if (unix_now() as f64) - *at < SOON { *times + 1 } else { *times / 2 };
        }
        let (Some(engine), Some(tab)) = (&mut self.engine, self.browser.tab(id)) else { return };
        let url = tab.location().url().to_owned();
        let page = self.pages.entry(id).or_insert_with(Page::new);
        engine.navigate(id, &page.slot, &url, tab.private());
        page.url = url;
        self.browser.set_load(id, Load::Loading).ok();
        self.fit_zoom(id);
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
        // Only what is in sight can be chosen, so that nothing is closed unseen.
        let here = self.browser.workspace();
        self.chosen.retain(|&id| here.tabs().iter().any(|tab| tab.id() == id));
        if self.engine.is_none() {
            return;
        }
        let shown = self.shown();
        if self.find.as_ref().is_some_and(|f| !shown.contains(&f.tab)) {
            self.close_find();
        }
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
        self.unloaded.retain(|&id, _| self.browser.tab(id).is_some());
        self.icons.retain(|&id, _| self.browser.tab(id).is_some());
        self.asleep.retain(|&id, _| self.browser.tab(id).is_some());
        self.with_engine(|engine| engine.set_visible(&shown));
    }

    fn quality(&self) -> Quality {
        self.browser.prefs.quality.resolve(self.saving)
    }

    /// Tells the engine where this frame put its pages.
    fn place_pages(&self, rt: &Runtime<Shell>) {
        let drawn: &[NativeViewDraw] = rt.native_views();
        let Some(engine) = &self.engine else { return };
        let scale = rt.env().scale;
        self.density.set(scale);
        self.site_at.set(rt.presented("address").map_or(0.0, |(rect, _)| rect[0]));
        let place = |key| rt.presented(key).map(|(rect, _)| rect.map(|v| v * scale));
        let mut watched = Vec::new();
        let peeking = self.peeking();
        if self.sleek() && self.overlay.is_none() && peeking.is_none() {
            watched.extend(place(sidebar::EDGE));
            watched.extend(place(toolbar::TOP).filter(|_| self.immersive()));
            watched.extend(place(sidebar::FLOATING).filter(|_| self.reveal.shown()));
        }
        let placed: Vec<Placed> = drawn
            .iter()
            .filter_map(|draw| {
                let (&tab, _) = self.pages.iter().find(|(_, page)| page.slot.id() == draw.view_id)?;
                Some(Placed {
                    tab,
                    rect: draw.rect,
                    live: !draw.inert && self.overlay.is_none() && peeking.is_none_or(|peek| peek == tab),
                    covered: draw.occluders.iter().map(|o| o.rect).collect(),
                    watched: watched.clone(),
                    grip: peeking.is_none() && (!self.sleek() || draw.rect[0] > 1.0),
                    clip: draw.rounded_clip.map(|clip| (clip.rect, clip.radii[0].max(clip.radii[1]))),
                    opacity: draw.opacity,
                    above: peeking == Some(tab),
                })
            })
            .collect();
        let out = || rt.presented("panel").filter(|_| self.reveal.mounted());
        let glass = self.frosted.get().filter(|_| !placed.is_empty()).and_then(|dark| {
            let (rect, _) = out()?;
            let rich = self.quality() == Quality::Fluid;
            Some(Glass { rect: rect.map(|v| v * scale), radius: theme::PANEL_RADIUS * scale, dark, rich })
        });
        engine.place(&placed, glass);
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
        let percent = (zoom * 100.0).round() as u16;
        let Some(tab) = self.browser.tab(id) else { return };
        let here = site(tab.location().url()).to_owned();
        let mut same = vec![id];
        // What a private tab does stays with it, and files have no site to share a zoom.
        if !tab.private() && !here.is_empty() {
            self.browser.library.set_zoom(&here, percent);
            let tabs = self.browser.workspaces().iter().flat_map(|w| w.tabs());
            same = tabs.filter(|t| !t.private() && site(t.location().url()) == here).map(Tab::id).collect();
        }
        for id in same {
            self.keep_view(id, |view| view.zoom = percent);
            if let Some(page) = self.pages.get_mut(&id) {
                page.zoom = zoom;
                self.with_engine(|engine| engine.set_zoom(id, zoom));
            }
        }
    }

    /// Draws a page as large as its site was last left, once it has come to another site.
    fn fit_zoom(&mut self, id: TabId) {
        let (Some(page), Some(tab)) = (self.pages.get_mut(&id), self.browser.tab(id)) else { return };
        let here = site(tab.location().url());
        if page.site.as_deref() == Some(here) {
            return;
        }
        // A page that is back as it was left may be a file, or private.
        let left = if page.site.is_none() { tab.view.zoom } else { 100 };
        let percent = self.browser.library.zoom(here).unwrap_or(left);
        page.site = Some(here.to_owned());
        let zoom = f64::from(percent) / 100.0;
        if (page.zoom - zoom).abs() > 0.001 {
            page.zoom = zoom;
            self.with_engine(|engine| engine.set_zoom(id, zoom));
        }
        self.keep_view(id, |view| view.zoom = percent);
    }

    fn keep_view(&mut self, id: TabId, change: impl FnOnce(&mut PageView)) {
        if let Some(mut view) = self.browser.tab(id).map(|tab| tab.view) {
            change(&mut view);
            self.browser.set_view(id, view).ok();
        }
    }

    /// Hands the keyboard back to the page once nothing of Auren's needs it.
    fn focus_page(&mut self) {
        let id = self.peeking().unwrap_or(self.browser.active());
        if self.pages.contains_key(&id) && self.browser.tab(id).is_some_and(|tab| tab.location().is_web()) {
            self.with_engine(|engine| engine.focus(id));
        }
    }

    /// After a press on a control that is done with at once, such as the one that closes another tab: whoever
    /// was writing in the page goes on writing.
    fn give_back_caret(&mut self) {
        let web = self.browser.active_tab().location().is_web();
        if web && self.overlay.is_none() && self.rename.is_none() && !self.finding() && self.peeking().is_none() {
            let active = self.browser.active();
            self.with_engine(|engine| engine.refocus(active));
        }
    }

    fn engine_event(&mut self, id: TabId, event: EngineEvent, tx: &mut Tx) {
        let b = &mut self.browser;
        // Late news of a tab that has closed finds nothing to change.
        match event {
            EngineEvent::Url(url) => {
                b.set_web_url(id, &url).ok();
                if let Some(page) = self.pages.get_mut(&id) {
                    page.url = url;
                }
                self.fit_zoom(id);
            }
            EngineEvent::Committed(url) => {
                let elsewhere = b.tab(id).is_some_and(|tab| site(tab.location().url()) != site(&url));
                let first = b.tab(id).is_some_and(|tab| tab.trust() == auren_core::Trust::Unknown);
                b.commit(id, &url).ok();
                if first && self.peeking() == Some(id) && self.overlay.is_none() {
                    self.focus_page();
                }
                if let Some(page) = self.pages.get_mut(&id) {
                    page.url = url;
                }
                self.fit_zoom(id);
                if (first || elsewhere) && self.browser.active() == id {
                    self.announce(tx);
                }
            }
            EngineEvent::Title(title) => {
                b.set_title(id, &title).ok();
                let peek = b.peeked().is_some_and(|tab| tab.id() == id);
                if let Some(tab) = b.tab(id).filter(|t| t.location().is_web() && !t.private() && !peek) {
                    let url = tab.location().url().to_owned();
                    b.library.retitle_visit(&url, &title);
                }
            }
            EngineEvent::Started => {
                self.shield.tend();
                self.stale_shield.take_if(|tab| *tab == id);
                self.picking.take_if(|tab| *tab == id);
                self.picked.take_if(|(tab, _)| *tab == id);
                b.set_load(id, Load::Loading).ok();
                if let Some(page) = self.pages.get_mut(&id) {
                    page.became_file = false;
                    page.capturing = false;
                }
                if self.grants.is_none() {
                    self.with_engine(|engine| engine.list_grants());
                }
                let b = &mut self.browser;
                let muted = b.tab(id).is_some_and(|tab| tab.view.muted);
                if muted && self.pages.get(&id).is_some_and(|page| page.fresh && !page.muted) {
                    self.with_engine(|engine| engine.set_muted(id, true));
                }
                return;
            }
            EngineEvent::Icon(icon) => {
                let Some(icon) = icon else {
                    self.icons.remove(&id);
                    return;
                };
                if let Some(tab) = b.tab(id).filter(|tab| tab.location().is_web() && !tab.private()) {
                    let here = icon_site(tab.location().url());
                    if !here.is_empty() && self.site_icons.get(here).is_none_or(|known| known.icon != icon) {
                        self.site_icons.insert(here.to_owned(), SiteIcon::new(icon.clone()));
                        self.icons_unsaved = true;
                    }
                }
                self.icons.insert(id, SiteIcon::new(icon));
                self.changed(tx);
                return;
            }
            EngineEvent::Sound { playing, muted } => {
                if let Some(page) = self.pages.get_mut(&id) {
                    (page.playing, page.muted) = (playing, muted);
                }
                self.keep_view(id, |view| view.muted = muted);
                return;
            }
            EngineEvent::FullScreen(on) => {
                if on && b.active() == id {
                    self.immersed = Some(id);
                    tx.set_full_screen(true);
                } else if !on && self.immersed == Some(id) {
                    self.immersed = None;
                    tx.set_full_screen(false);
                }
                return;
            }
            EngineEvent::Asking => {
                // Whoever is asked something has to see who asks.
                if self.browser.active() == id || self.peeking() == Some(id) {
                    self.announce(tx);
                }
                return;
            }
            EngineEvent::Blocked(tally) => {
                if let Some(page) = self.pages.get_mut(&id) {
                    if tally.blocked == 0 {
                        page.hidden = None;
                    }
                    page.tally = tally;
                }
                return;
            }
            EngineEvent::Edited(edited) => {
                self.care.hear(id, edited);
                if self.reloading.take_if(|tab| *tab == id).is_none() {
                    return;
                }
                if !edited {
                    self.apply(Command::ReloadTab(id), tx);
                } else if b.active() == id {
                    self.ask(Command::ReloadTab(id), tx);
                }
                return;
            }
            EngineEvent::Hidden(count) => {
                if let Some(page) = self.pages.get_mut(&id) {
                    page.hidden = Some(count);
                }
                return;
            }
            EngineEvent::Picked(pick) => {
                if self.picking.take_if(|tab| *tab == id).is_some()
                    && let Some(pick) = pick
                {
                    let selector = pick.selector.clone();
                    self.picked = Some((id, pick));
                    self.with_engine(|engine| engine.try_hiding(id, Some(&selector)));
                }
                return;
            }
            EngineEvent::Rim(on) => {
                self.over_rim = on;
                return;
            }
            EngineEvent::Dragging(drag) => {
                self.dragging = drag;
                return;
            }
            EngineEvent::Gesture(direction) => {
                self.dragging = None;
                if let Some(action) = self.gesture(direction).filter(|_| self.browser.prefs.gestures) {
                    self.run(action.command.clone(), tx);
                }
                return;
            }
            EngineEvent::Capturing => {
                if let Some(page) = self.pages.get_mut(&id) {
                    page.capturing = true;
                }
                return;
            }
            EngineEvent::Grants(mut grants) => {
                grants.sort_by(|a, b| a.origin.cmp(&b.origin).then(a.permission.name().cmp(b.permission.name())));
                self.grants = Some(grants);
                return;
            }
            EngineEvent::Picture(picture) => {
                self.picture_missing = picture.is_none();
                self.picture = picture.map(pixels);
                return;
            }
            EngineEvent::Download(download) => {
                if download.state == DownloadState::Running {
                    let now = tx.clock();
                    self.speeds
                        .entry(download.id)
                        .or_insert(Speed::new(now, download.received))
                        .note(now, download.received);
                } else {
                    self.speeds.remove(&download.id);
                }
                match self.downloads.iter_mut().find(|d| d.id == download.id) {
                    Some(known) => *known = download,
                    None => {
                        // The engine calls the visit a failure, before or after it says this.
                        if let Some(page) = self.pages.get_mut(&id) {
                            page.became_file = true;
                        }
                        self.downloads.push(download);
                        self.settle_peek();
                        self.sync_pages();
                    }
                }
                return;
            }
            EngineEvent::Trail { before, after } => {
                b.set_engine_trail(id, before, after).ok();
                return;
            }
            EngineEvent::Paused { paused, edited, scroll } => {
                self.keep_view(id, |view| view.scroll = scroll);
                match self.pages.get_mut(&id).and_then(|page| page.leaving.take()) {
                    Some(Going::IfUntouched) if edited => {}
                    Some(_) if self.shown().contains(&id) => return,
                    Some(_) => return self.unload(id),
                    None => {}
                }
                if let Some(page) = self.pages.get_mut(&id).filter(|page| page.rest == Rest::Asked) {
                    page.rest = if paused { Rest::Paused { edited } } else { Rest::Running };
                    if !paused {
                        // Asked again after as long as before.
                        page.hidden_since = Some(tx.clock());
                    }
                }
                return;
            }
            EngineEvent::Scrolled(scroll) => return self.scrolled(id, scroll),
            EngineEvent::Matches { current, count } => {
                if let Some(find) = self.find.as_mut().filter(|f| f.tab == id) {
                    (find.current, find.count) = (current, count);
                }
                return;
            }
            EngineEvent::Finished => {
                b.set_load(id, Load::Idle).ok();
                let fresh = self.pages.get_mut(&id).is_some_and(|page| std::mem::take(&mut page.fresh));
                let scroll = b.tab(id).map_or([0, 0], |tab| tab.view.scroll);
                if fresh && scroll != [0, 0] {
                    self.with_engine(|engine| engine.scroll_to(id, scroll));
                }
                if self.peeking() != Some(id) {
                    self.record_visit(id);
                }
            }
            EngineEvent::Stopped => drop(b.set_load(id, Load::Idle)),
            EngineEvent::Failed(reason) => {
                // The page from before is gone, and its icon with it.
                self.icons.remove(&id);
                b.set_load(id, Load::Failed(reason)).ok();
            }
            EngineEvent::History { back, forward } => drop(b.set_engine_history(id, back, forward)),
            EngineEvent::OpenTab(url) => {
                let opener = b.peeked_from().filter(|_| b.peeked().is_some_and(|tab| tab.id() == id)).unwrap_or(id);
                if let Some(location) = linked(b, id, &url)
                    && let Ok(new) = b.open_behind(opener, location)
                {
                    b.select_tab(new).ok();
                    self.settle_peek();
                    self.sync_pages();
                }
            }
            EngineEvent::Peek(url) => {
                // From within a peek, it goes there in the peek.
                if let Some(location) = linked(b, id, &url) {
                    if self.peeking() == Some(id) {
                        self.go(id, location);
                    } else if self.browser.active() == id {
                        self.run(Command::Peek(location), tx);
                    }
                }
            }
            EngineEvent::CopyClean(url) => {
                tx.copy(clean_link(&url).map_or(url, |(url, _)| url));
                return;
            }
            EngineEvent::Shortcut(command) => return self.run(command, tx),
            EngineEvent::Pressed => {
                self.wing.let_go();
                self.reveal.dismiss(tx.clock());
                return;
            }
            EngineEvent::Focused => {
                if let Some(find) = &mut self.find {
                    find.edit.focused = false;
                }
                if b.active() != id && b.workspace().split().is_some_and(|s| s.contains(id)) {
                    b.select_tab(id).ok();
                }
            }
        }
        self.changed(tx);
    }
}

/// Where a link in a tab's page may lead. Only a page from this PC may open another file on it.
fn linked(b: &Browser, from: TabId, url: &str) -> Option<Location> {
    let local = |url: &str| url.starts_with("file:");
    let from_file = b.tab(from).is_some_and(|tab| local(tab.location().url()));
    Location::from_url(url)
        .filter(Location::is_web)
        .filter(|location| from_file || !local(&location.url().to_ascii_lowercase()))
}

const FINDER_INPUT: &str = "finder-layer/finder/finder-field/finder-input";

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What pages are told to prefer.
fn page_scheme(theme: ThemePreference) -> Option<bool> {
    match theme {
        ThemePreference::System => None,
        ThemePreference::Light => Some(false),
        ThemePreference::Dark => Some(true),
    }
}

fn scheme(theme: ThemePreference) -> ColorScheme {
    match theme {
        ThemePreference::System => ColorScheme::System,
        ThemePreference::Light => ColorScheme::Light,
        ThemePreference::Dark => ColorScheme::Dark,
    }
}

/// Runs before the focused control sees the key.
fn on_key_capture(s: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(id) = s.asking {
        s.answer_keys(id, event, tx);
        return true;
    }
    if s.rename.is_some() && event.key == Key::Escape {
        s.finish_rename(false, tx);
        return true;
    }
    if s.retitle.is_some() && event.key == Key::Escape {
        s.finish_retitle(false, tx);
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
            // The key that opened the list goes on through it.
            (Key::Command('a'), _) if event.mods.shift && finder.mode == FinderMode::Switch => {
                finder.step(1, &s.browser);
                return true;
            }
            (Key::Tab, _) if finder.mode == FinderMode::Switch => {
                finder.step(if event.mods.shift { -1 } else { 1 }, &s.browser);
                return true;
            }
            (Key::Enter, _) if event.mods.cmd && finder.mode == FinderMode::Switch => {
                if let Some(id) = finder.chosen_tab(&s.browser).filter(|id| s.beside(*id)) {
                    s.run(Command::SplitWith(id), tx);
                }
                return true;
            }
            (Key::Command('v'), _) if event.mods.shift => {
                s.run(Command::PasteAndGo, tx);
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
    if !s.chosen.is_empty() && event.key == Key::Escape {
        s.run(Command::ChooseNone, tx);
        return true;
    }
    if (s.picking.is_some() || s.picked.is_some()) && event.key == Key::Escape {
        s.run(Command::DropPick, tx);
        return true;
    }
    if s.reveal.shown() && event.key == Key::Escape && !s.carry.under_way() {
        s.run(Command::HideSidebar, tx);
        return true;
    }
    if s.peeking().is_some() && event.key == Key::Escape {
        s.run(Command::ClosePeek, tx);
        return true;
    }
    if s.finding() {
        match event.key {
            Key::Enter => {
                s.apply(Command::FindNext(!event.mods.shift), tx);
                return true;
            }
            Key::Escape => {
                s.run(Command::CloseFind, tx);
                return true;
            }
            _ => {}
        }
    }
    let Some(command) = keymap::command(event) else { return false };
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

/// Closing the window would end downloads and lose what was typed, so it asks. Windows shutting down is never held up.
fn on_quit(s: &mut Shell, reason: QuitReason, tx: &mut Tx) -> QuitResponse {
    if reason.is_session_end() {
        s.keep();
        return QuitResponse::Quit;
    }
    if s.looks_first(&Command::Quit, tx) {
        s.overlay = None;
    } else if s.downloading() {
        s.ask(Command::Quit, tx);
    } else if s.may_leave(tx) {
        s.keep();
        return QuitResponse::Quit;
    }
    QuitResponse::Defer
}

fn poll(s: &mut Shell, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if !s.started {
        s.started = true;
        s.show_active(tx);
        s.rekey();
        s.note = TextEdit::new(s.browser.prefs.notes.as_str());
        let gestures = s.browser.prefs.gestures;
        s.with_engine(|engine| engine.set_gestures(gestures));
        // Caption buttons and native parts follow the saved theme from the first frame.
        let theme = s.browser.prefs.theme;
        tx.set_color_scheme(scheme(theme));
        s.with_engine(|engine| engine.set_dark(page_scheme(theme)));
        let tracking = s.browser.prefs.tracking;
        s.with_engine(|engine| engine.set_tracking(tracking));
        if let Some(folder) = s.browser.prefs.download_folder.clone() {
            s.with_engine(|engine| engine.set_download_folder(Some(&folder)));
        }
    }
    // Read only once a new tab needs it, and let go of when it is no longer wanted.
    if s.picture_from != s.browser.prefs.wallpaper && s.shows(InternalPage::NewTab) {
        s.picture_from.clone_from(&s.browser.prefs.wallpaper);
        s.picture = None;
        s.picture_missing = false;
        if let Some(path) = s.picture_from.clone() {
            s.with_engine(|engine| engine.read_picture(&path));
        }
        changed = true;
    }
    let now_powered = s.engine.as_ref().map(|engine| engine.power()).unwrap_or_default();
    let saving = match s.browser.prefs.power {
        Power::Off => false,
        Power::Auto => now_powered.saver,
        Power::Battery => now_powered.saver || now_powered.battery,
    };
    changed |= std::mem::replace(&mut s.saving, saving) != saving;
    if s.alarm.is_none()
        && let Some(trouble) = s.store.as_mut().and_then(|store| store.trouble())
    {
        s.alarm = Some(trouble);
        changed = true;
    }
    let grants_shown = s.shows(InternalPage::Permissions);
    if grants_shown && !s.grants_shown {
        s.with_engine(|engine| engine.list_grants());
    }
    s.grants_shown = grants_shown;
    if let Some(Overlay::Finder(finder)) = &mut s.overlay {
        changed |= finder.notice_typing();
    }
    let events = s.engine.as_mut().map(|engine| engine.poll()).unwrap_or_default();
    for (id, event) in events {
        s.engine_event(id, event, tx);
        changed = true;
    }
    leaving::step(s, now, tx);
    changed |= care::step(s, now, tx);
    changed |= s.follow_find();
    if s.note.text != s.browser.prefs.notes {
        if s.note.text.len() > Preferences::MOST_NOTES {
            let cut = s.note.text.floor_char_boundary(Preferences::MOST_NOTES);
            s.note = TextEdit::new(&s.note.text[..cut]);
        }
        s.browser.prefs.notes.clone_from(&s.note.text);
        s.changed(tx);
    }
    s.note_recent(now);
    if s.note_until.is_some_and(|until| now >= until) {
        s.note_until = None;
        changed = true;
    }
    if s.immersed.is_some_and(|id| id != s.browser.active()) {
        s.immersed = None;
        tx.set_full_screen(false);
    }
    changed |= s.step_sidebar(now, tx);
    changed |= closing::step(s, now, tx);
    changed |= carry::follow_link(s, now, tx);
    changed |= carry::step(s, now, tx);
    let escape = s.reveal.shown() || s.peeking().is_some();
    if s.escape != escape {
        s.escape = escape;
        s.with_engine(|engine| engine.claim_escape(escape));
    }
    s.rest_pages(now, tx);
    if s.unsaved_since.is_some_and(|since| now - since >= SAVE_AFTER) {
        s.save();
    }
    if s.shows(InternalPage::Resources) && now >= s.usage.at + SAMPLE_EVERY {
        s.sample(now);
        tx.wake_after(Duration::from_secs_f64(SAMPLE_EVERY));
        changed = true;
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
    s.by_finger.set(cx.touch_controls());
    let prefs = &s.browser.prefs;
    let material = s.browser.workspace().material().unwrap_or(prefs.material);
    let contrast = cx.system_contrast();
    let solid = prefs.solid
        || prefs.quality == Quality::Performance
        || s.opaque
        || contrast.is_some()
        || cx.system_reduced_transparency();
    let mut t = Theme::new(prefs.theme.resolve(cx.system_dark()), material, solid);
    if let Some(system) = contrast {
        t = t.contrast(&system);
    }
    // Windows' text size scales everything together, as far as the window has room for it.
    let width = cx.window_size().0 * s.zoomed.get().max(1.0);
    let zoom = cx.system_text_scale().min(width / MIN_SIZE.0).max(1.0);
    s.zoomed.set(zoom);
    cx.zoom(zoom);
    let glass = !solid && s.engine.as_ref().is_some_and(|engine| engine.has_glass());
    s.frosted.set(glass.then_some(t.dark));
    let sleek = s.sleek() && !s.focus;
    cx.titlebar_height(
        if sleek || (!s.focus && toolbar::in_sidebar(s)) { theme::STRIP_H } else { theme::TOOLBAR_H } * zoom,
    );
    cx.focus_ring(if contrast.is_some() { 3.0 } else { 1.5 }, 1.0, t.accent);
    match prefs.motion {
        Motion::System => {}
        Motion::Full | Motion::Subtle => cx.reduced_motion(false),
        Motion::Reduced => cx.reduced_motion(true),
    }
    if let Some(slot) = s.immersed.filter(|&id| id == s.browser.active()).and_then(|id| s.slot(id)) {
        return match overlay::view(s, 0.0, cx.window_size().1, cx.chrome_insets(), &t) {
            Some(overlay) => row().w_full().h_full().child(stage::alone(slot)).child(overlay),
            None => stage::alone(slot),
        };
    }
    if s.focus {
        let stage = stage::view(s, cx.window_size().0, 0.0, &t);
        let root = row().w_full().h_full().fill(t.frame).child(stage).children(peek::view(s, cx.window_size(), &t));
        return root.children(overlay::view(s, 0.0, cx.window_size().1, cx.chrome_insets(), &t));
    }
    let sidebar_w = sidebar::width(prefs);
    // In Sleek mode the page goes to the window's edges, and nothing the sidebar does moves it.
    let margin = if sleek { 0.0 } else { theme::MARGIN };
    let crown = sleek && s.immersive();
    if crown {
        // The window's own buttons come and go with the strip they stand on.
        let out = s.crown.shown();
        cx.set_titlebar(Titlebar::new(if out { theme::STRIP_H } else { 1.0 } * zoom).controls(out));
    }
    let bar = match () {
        () if crown => None,
        () if sleek => Some(toolbar::strip(s, cx.chrome_insets(), &t)),
        () => Some(toolbar::view(s, cx.chrome_insets(), &t)),
    };
    let stage_w = (cx.window_size().0 - sidebar_w - margin).max(0.0);
    let mut root = row().w_full().h_full().fill(t.frame).children((!sleek).then(|| sidebar::view(s, &t))).child(
        col().key("main").grow(1.0).min_w(0.0).h_full().children(bar).child(
            row()
                .key("stage-room")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .pr(margin)
                .pb(margin)
                .child(stage::view(s, stage_w, sidebar_w, &t)),
        ),
    );
    if prefs.sidebar_open {
        root = root.child(sidebar::resizer(sidebar_w));
    }
    if sleek {
        let height = cx.window_size().1;
        // The edge lies on top, or the panel arriving would take the pointer from it.
        root = root.children(s.reveal.mounted().then(|| sidebar::floating(s, height, &t))).child(sidebar::edge(s));
        if crown {
            root = root.children(toolbar::crown(s, cx.chrome_insets(), &t)).child(toolbar::top(s));
        }
    }
    root = root.children(wing::view(s, cx.window_focused(), &t)).children(carry::beside_rail(s, &t));
    root = root.children(trail(s, cx.window_size(), &t));
    root = root.children(peek::view(s, cx.window_size(), &t));
    root = root.children(worksets::note(s, cx.window_size(), &t));
    root = root.children(shield::picking(s, cx.window_size(), &t));
    root = root.children(worksets::alarm(s, cx.window_size(), &t));
    match overlay::view(s, sidebar_w, cx.window_size().1, cx.chrome_insets(), &t) {
        Some(overlay) => root.child(overlay),
        None => root,
    }
}

/// The way of a drag with the right button, and what letting go would do.
fn trail(s: &Shell, (width, height): (f32, f32), t: &Theme) -> Option<El> {
    let (from, to) = s.dragging?;
    let point = |p: [f32; 2]| p.map(|v| v / (s.density.get() * s.zoomed.get()).max(0.1));
    let ([x, y], [u, v]) = (point(from), point(to));
    let action = Direction::of(u - x, v - y, 48.0).and_then(|direction| s.gesture(direction));
    let ink = if action.is_some() { t.accent } else { t.muted };
    let line = Shape::new().stroke([[x, y], [u, v]].to_vec(), 9.0, ink.alpha(0.18)).stroke(
        [[x, y], [u, v]].to_vec(),
        3.0,
        ink.alpha(0.9),
    );
    let label = action.map(|action| {
        widgets::overlay(t)
            .key("gesture")
            .absolute((u + 16.0).min(width - 190.0), (v + 16.0).min(height - 50.0))
            .px(12.0)
            .py(7.0)
            .child(rune::text(action.name).font(theme::LABEL).color(t.text))
    });
    let whole = el().key("trail").absolute(0.0, 0.0).w_full().h_full().inert();
    Some(whole.child(canvas(line).absolute(0.0, 0.0).size(width, height)).children(label))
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
///
/// `glass` opens a window that Windows can show through. It has to wait for the graphics processor
/// before its first frame, which an opaque window does not.
pub fn app(init: impl FnOnce() -> Shell + 'static, opening: Opening, glass: bool) -> App<Shell> {
    let size = match opening {
        Opening::At(_) => SIZE,
        Opening::Centered(area) => first_size(area),
    };
    let app = App::new(AppSpec::<Shell> {
        min_size: Some(MIN_SIZE),
        fonts: theme::FONTS,
        families: theme::FAMILIES,
        scenes: scenes::SCENES,
        setup: Some(|s, waker| {
            s.shield.on_change({
                let waker = waker.clone();
                move || waker()
            });
            s.with_engine(|engine| engine.attach(waker));
        }),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Auren", size, Shell::default, view)
    })
    .init(move || {
        let mut shell = init();
        shell.opaque = !glass;
        shell
    })
    // Pages sit under Rune's canvas in the window's own composition target. A transparent window
    // only gets one in the topmost slot; without it pages load but never appear.
    .window_options(rune::WindowOptions::default().transparent(glass).windows(|w| w.composition_topmost(glass)))
    .titlebar(Titlebar::new(theme::TOOLBAR_H))
    .on_key_capture(on_key_capture)
    .on_placement(on_placement)
    .on_quit_request_with_reason(on_quit)
    .on_frame_drawn(|rt| rt.state.place_pages(rt));
    let app = if glass { app.window_backdrop(rune::WindowBackdrop::Acrylic) } else { app };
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
