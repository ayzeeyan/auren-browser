//! The boundary between Auren and whatever renders web pages.
//!
//! An engine shows pages inside slots the interface lays out, takes the orders below, and reports
//! back through [`EngineEvent`]. It is never handed browser state, and pages can reach nothing
//! through it. Auren runs without one: web locations then say plainly that they cannot be shown.

use std::path::{Path, PathBuf};

use auren_core::{TabId, Tracking};
use auren_shield::Reason;
use rune::{NativeView, Waker};

use crate::command::Command;

/// A web address that is being dragged over Auren's own controls.
#[derive(Clone, Debug, PartialEq)]
pub struct CarriedLink {
    pub url: String,
    /// The page it comes from, or nothing if that is another program.
    pub from: Option<TabId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EngineEvent {
    /// The page's address changed, by navigation or from within.
    Url(String),
    Title(String),
    Started,
    Finished,
    /// The load was stopped before it finished.
    Stopped,
    /// The load failed. The text is for a person.
    Failed(String),
    History {
        back: bool,
        forward: bool,
    },
    /// The addresses behind and ahead of the page, in order.
    Trail {
        before: Vec<String>,
        after: Vec<String>,
    },
    /// The page asked for a new window; Auren opens a tab instead.
    OpenTab(String),
    /// Someone asked to look at this link without opening a tab for it.
    Peek(String),
    /// Someone asked for a link without what only tracks who follows it.
    CopyClean(String),
    /// A browser shortcut pressed while the page had the keyboard.
    Shortcut(Command),
    /// The page took the keyboard, by a click or by Tab.
    Focused,
    /// The page was pressed.
    Pressed,
    /// The page at this address is the one now being shown.
    Committed(String),
    /// The site's icon, or that it has none.
    Icon(Option<Icon>),
    Sound {
        playing: bool,
        muted: bool,
    },
    /// Something in the page, such as a video, wants the whole screen or is done with it.
    FullScreen(bool),
    /// A download began or moved on.
    Download(Download),
    /// It asked for the camera, the microphone or the screen, so it may be in a call.
    Capturing,
    /// It is asking for something, and Windows or the runtime is showing the question.
    Asking,
    /// What Shield has blocked on the page so far.
    Blocked(Tally),
    /// Whether something was typed or chosen in the page, for `ask_edited`.
    Edited(bool),
    /// How many parts of the page Shield hides, for `count_hidden`.
    Hidden(u32),
    /// A part of the page was pointed at to be hidden, or nothing was.
    Picked(Option<Pick>),
    /// The right button is being dragged from one place in the window to another, in physical pixels, or
    /// no longer.
    Dragging(Option<([f32; 2], [f32; 2])>),
    /// The pointer lies on the window's upper rim, which is Windows', where something is to be called out; or no
    /// longer.
    Rim(bool),
    /// The right button was dragged this way over the page.
    Gesture(Direction),
    /// Every remembered answer about permissions.
    Grants(Vec<Grant>),
    /// The picture asked for, unless it could not be read.
    Picture(Option<Icon>),
    /// Whether the page agreed to be paused, and whether someone has typed something into it.
    Paused {
        paused: bool,
        edited: bool,
        scroll: [i32; 2],
    },
    /// Where the page is scrolled to, when asked.
    Scrolled([i32; 2]),
    /// Which match is current, from 1, and how many there are.
    Matches {
        current: usize,
        count: usize,
    },
}

/// Where a drag with the right button went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    pub fn id(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// The action it runs unless another is chosen, by its id.
    pub fn usual(self) -> &'static str {
        match self {
            Self::Left => "back",
            Self::Right => "forward",
            Self::Up => "tab.switch",
            Self::Down => "tab.new",
        }
    }

    /// Which way a drag went, once it is long enough and plainly one of the four.
    pub fn of(dx: f32, dy: f32, least: f32) -> Option<Self> {
        let (across, along) = (dx.abs(), dy.abs());
        if across.max(along) < least || across.max(along) < 1.8 * across.min(along) {
            return None;
        }
        Some(match (across > along, dx > 0.0, dy > 0.0) {
            (true, true, _) => Self::Right,
            (true, false, _) => Self::Left,
            (false, _, true) => Self::Down,
            (false, _, false) => Self::Up,
        })
    }
}

/// How the computer is powered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerNow {
    pub battery: bool,
    /// Windows is saving power.
    pub saver: bool,
}

/// What Shield blocked on one page. It is gone with the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub blocked: u32,
    /// Those of them a list of trackers names.
    pub trackers: u32,
    /// Where they were headed.
    pub hosts: Vec<Stopped>,
}

/// Requests to one host that were blocked for one reason.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopped {
    pub host: String,
    pub why: Reason,
    pub times: u32,
}

/// A part of a page somebody pointed at.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub selector: String,
    /// How many parts of the page it fits.
    pub count: usize,
}

/// Straight RGBA pixels, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub id: u64,
    /// Where it is being saved.
    pub path: PathBuf,
    pub url: String,
    pub received: u64,
    /// Unknown until the server says.
    pub total: Option<u64>,
    pub state: DownloadState,
    /// Whether it can go on from where it stopped.
    pub resumable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    Running,
    Paused,
    Done,
    Cancelled,
    Failed,
}

/// Something a site may ask to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
    Clipboard,
    Sensors,
    Files,
    Fonts,
    Autoplay,
    ManyDownloads,
    Midi,
    Windows,
}

impl Permission {
    pub fn name(self) -> &'static str {
        match self {
            Self::Camera => "Camera",
            Self::Microphone => "Microphone",
            Self::Location => "Location",
            Self::Notifications => "Notifications",
            Self::Clipboard => "Read the clipboard",
            Self::Sensors => "Motion and light sensors",
            Self::Files => "Edit files you choose",
            Self::Fonts => "Installed fonts",
            Self::Autoplay => "Play sound by itself",
            Self::ManyDownloads => "Several downloads at once",
            Self::Midi => "MIDI devices",
            Self::Windows => "Place windows on your displays",
        }
    }
}

/// An answer the runtime remembers for a site.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub origin: String,
    pub permission: Permission,
    pub allowed: bool,
}

/// One of the processes Auren runs as.
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub id: u32,
    pub role: &'static str,
    /// Memory only this process uses, in bytes.
    pub memory: u64,
    /// Processor time since it started, in seconds.
    pub cpu: f64,
}

/// Where a page is.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub tab: TabId,
    /// Left, top, width and height in the window, in physical pixels.
    pub rect: [f32; 4],
    /// False while something of Auren's, such as a menu, has the pointer to itself.
    pub live: bool,
    /// Parts covered by something of Auren's, in the same terms as `rect`.
    pub covered: Vec<[f32; 4]>,
    /// Parts where Auren watches the pointer go by. Presses and the wheel there are still the page's.
    pub watched: Vec<[f32; 4]>,
    /// Whether a sliver at the left belongs to a handle beside the page.
    pub grip: bool,
    /// The rounded shape around the page, in window pixels, and how round it is.
    pub clip: Option<([f32; 4], f32)>,
    pub opacity: f32,
    /// Whether it lies over the other pages.
    pub above: bool,
}

/// A pane that blurs the pages behind it, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub rect: [f32; 4],
    pub radius: f32,
    /// Whether what lies on it is light on dark.
    pub dark: bool,
    /// Blurred further and richer in colour, which costs more.
    pub rich: bool,
}

pub trait Engine {
    /// Shown on the About page.
    fn description(&self) -> String;

    /// Gives the engine the means to have [`Engine::poll`] called when something has happened.
    fn attach(&mut self, waker: Waker);
    /// How the computer is powered. Changes wake the interface.
    fn power(&self) -> PowerNow {
        PowerNow::default()
    }

    /// Loads `url` in a tab, creating the page inside `slot` if the tab has none. A
    /// `private` page is made with cookies and storage of its own that are never written to disk, or
    /// not made at all.
    fn navigate(&mut self, tab: TabId, slot: &NativeView, url: &str, private: bool);

    /// Destroys a tab's page and frees what it held. Unknown tabs are ignored, as they are below.
    fn close(&mut self, tab: TabId);

    fn back(&mut self, tab: TabId);
    fn forward(&mut self, tab: TabId);
    fn reload(&mut self, tab: TabId);
    fn stop(&mut self, tab: TabId);
    fn set_zoom(&mut self, tab: TabId, factor: f64);
    fn set_muted(&mut self, tab: TabId, muted: bool);
    /// Scrolls a page to where it was left, waiting a little for it to grow that long.
    fn scroll_to(&mut self, tab: TabId, to: [i32; 2]);
    /// Asks where a page is scrolled to.
    fn ask_scroll(&mut self, tab: TabId);
    fn print(&mut self, tab: TabId);

    /// Marks every match of `text` in the page. Empty text clears the marks.
    fn find(&mut self, tab: TabId, text: &str);
    fn find_next(&mut self, tab: TabId, forward: bool);

    /// Asks a page that is off screen to stop running until it is shown again.
    fn pause(&mut self, tab: TabId);

    /// Asks whether something was typed into a page that would be lost with it.
    fn ask_edited(&mut self, tab: TabId);
    /// Brings the window up if it is minimized, because Auren has something to ask.
    fn bring_up(&self) {}

    /// Tells pages which appearance to prefer; `None` follows the system.
    fn set_dark(&mut self, dark: Option<bool>);

    /// How firmly to block known trackers, from now on.
    fn set_tracking(&mut self, tracking: Tracking);

    /// Every process of Auren's, itself first.
    fn processes(&self) -> Vec<Process>;

    /// The computer's memory: what is free, and all of it, in bytes.
    fn memory(&self) -> Option<(u64, u64)>;

    fn cancel_download(&mut self, id: u64);
    fn pause_download(&mut self, id: u64);
    fn resume_download(&mut self, id: u64);

    /// Where files are saved from now on.
    fn set_download_folder(&mut self, folder: Option<&Path>);

    /// Reads a picture for [`EngineEvent::Picture`], no larger than a screen needs.
    fn read_picture(&mut self, _path: &Path) {}

    /// Asks for [`EngineEvent::Grants`].
    fn list_grants(&mut self);

    /// Changes a remembered answer, or with `None` has the site ask again.
    fn set_grant(&mut self, origin: &str, permission: Permission, allowed: Option<bool>);

    /// Shows a finished download in its folder. Auren never opens the file itself.
    fn reveal(&mut self, path: &Path);

    /// Forgets cookies, storage and caches of every site, whether or not a page is open.
    fn clear_site_data(&mut self);

    /// Empties the cache and nothing else.
    fn clear_cache(&mut self);

    /// Forgets the cookies and storage of the site a tab shows.
    fn clear_site(&mut self, tab: TabId);

    /// Removes visits between two times, in seconds since 1970, from the list the engine keeps of its
    /// own accord. Auren never reads that list, so removing one too many costs nothing.
    fn forget_visits(&mut self, from: u64, to: u64);

    /// Makes every page forget where it has been.
    fn forget_trails(&mut self);

    /// Gives the page the keyboard.
    fn focus(&mut self, tab: TabId);

    /// Gives the page the keyboard if Auren has it, and leaves a page that has it alone.
    fn refocus(&mut self, tab: TabId) {
        self.focus(tab);
    }

    /// The link that is being dragged over Auren's own controls now.
    fn carried(&self) -> Option<CarriedLink> {
        None
    }

    /// Whether Esc in a page is Auren's for now, as [`Command::HideSidebar`].
    fn claim_escape(&mut self, _claim: bool) {}

    /// Whether dragging over a page with the right button is told as [`EngineEvent::Gesture`].
    fn set_gestures(&mut self, _on: bool) {}

    /// Has the person point at a part of the page, told as [`EngineEvent::Picked`].
    fn pick(&mut self, _tab: TabId) {}

    /// Calls that off.
    fn cancel_pick(&mut self, _tab: TabId) {}

    /// Asks how many parts of a page are hidden.
    fn count_hidden(&mut self, _tab: TabId) {}

    /// Hides what a selector fits for as long as it is being considered.
    fn try_hiding(&mut self, _tab: TabId, _selector: Option<&str>) {}

    /// Takes the keyboard back from whichever page has it.
    fn unfocus(&mut self);

    /// Says where the pages on screen are. Called after every drawn frame, so a page follows the
    /// interface through resizes and animations.
    fn place(&self, pages: &[Placed], glass: Option<Glass>);

    /// Whether it can blur its pages under a pane. If not, what lies over them has to hide them.
    fn has_glass(&self) -> bool {
        false
    }

    /// Says which pages are on screen. The rest may be throttled.
    fn set_visible(&mut self, tabs: &[TabId]);

    /// What has happened since last asked, oldest first. Called on every update, so it is cheap.
    fn poll(&mut self) -> Vec<(TabId, EngineEvent)>;
}
