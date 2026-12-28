use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use auren_core::{Location, TabId, Tracking, clean_link};
use auren_shield::Shield;
use auren_ui::{
    CarriedLink, Command, Download, DownloadState, Engine, EngineEvent, Glass, Grant, Icon, Permission, Placed,
    PowerNow, Process,
};
use rune::{NativeView, Waker};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::DirectComposition::IDCompositionDevice;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GW_OWNER, GetWindow, IsWindowVisible};
use windows::core::{BOOL, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result};

use crate::drags::Drag;
use crate::drops;
use crate::glass::{Scene, Shape, Sheet};
use crate::guard::Guard;
use crate::icon;
use crate::input::{self, Target};
use crate::keys;
use crate::{power, usage};

pub struct WebView2 {
    dark: Option<bool>,
    tracking: Tracking,
    folder: Option<HSTRING>,
    /// A page nobody sees, there only to reach the profile when no other page is open.
    errand: Option<Ready>,
    errand_asked: bool,
    /// Where a picture being read arrives.
    picture: Option<Receiver<Option<Icon>>>,
    data: PathBuf,
    version: String,
    runtime: Runtime,
    tabs: HashMap<TabId, Page>,
    /// How many pages there have been.
    lives: u64,
    /// Where pages are drawn when Windows can blur them. Without it they draw into Rune's own slots.
    scene: Option<Scene>,
    shared: Rc<RefCell<Shared>>,
    shield: Shield,
    /// Which of Shield's rules the pages go by.
    edition: u64,
    power: Option<power::Watch>,
    /// The window whose drag and drop goes through here.
    drops: Option<HWND>,
}

enum Runtime {
    /// Not started: the browser processes cost nothing until a page needs them.
    Idle,
    Starting,
    Ready(ICoreWebView2Environment),
    Failed(String),
}

struct Page {
    life: u64,
    slot: NativeView,
    view: View,
    /// Where to go once there is a view.
    pending: Option<String>,
    zoom: f64,
    visible: bool,
    private: bool,
}

enum View {
    None,
    Creating,
    Ready(Ready),
}

struct Ready {
    controller: ICoreWebView2Controller,
    composition: ICoreWebView2CompositionController,
    core: ICoreWebView2,
    /// The same, for handlers that need it once a page has answered. The runtime keeps those of a page that closes
    /// before it does, so they hold this weakly.
    lent: Rc<ICoreWebView2>,
    /// Which of the slot's surfaces the page draws into. Rune makes a new one if the GPU is reset.
    bound: Cell<u64>,
    bounds: Cell<[i32; 4]>,
    sheet: Option<Sheet>,
    guard: Option<Rc<Guard>>,
    /// Whether the runtime shows a page, rather than the blank left by one that failed.
    arrived: Rc<Cell<bool>>,
}

type ProfileOrder = Box<dyn FnOnce(&ICoreWebView2Profile)>;

/// What callbacks may touch. They run on the interface thread, from its message loop, so they only
/// leave notes here and wake Auren to read them.
#[derive(Default)]
struct Shared {
    /// Downloads in progress, which keeps them going and lets them be cancelled.
    downloads: HashMap<u64, Going>,
    next_download: u64,
    /// The profile every page shares that is not private, while there is such a page.
    profile: Option<ICoreWebView2Profile>,
    /// Orders for the profile that came before there was one.
    waiting: Vec<ProfileOrder>,
    /// One of them cannot wait for the next page.
    urgent: bool,
    /// Clearings that have begun and not ended.
    clearing: usize,
    /// Which start of the runtime this is, and which one was lost.
    generation: u64,
    lost: Option<u64>,
    /// The keyboard is Auren's until a page is pressed or handed it.
    typing: bool,
    /// Esc sends Auren's sidebar away instead of going to the page.
    escape: bool,
    /// Pages told to stop, whose visit then ends as if the connection had failed.
    stopped: HashSet<Origin>,
    /// Pages sent somewhere whose visit has not begun. What they still say is about the one before.
    awaited: HashSet<Origin>,
    /// Pages whose visit turned out to be a file to save.
    files: HashSet<Origin>,
    /// Pages whose visit failed, for news of the file that explains it.
    failed: HashSet<Origin>,
    events: VecDeque<(Origin, EngineEvent)>,
    environment: Option<Result<ICoreWebView2Environment>>,
    controllers: Vec<(Origin, Result<ICoreWebView2CompositionController>)>,
    waker: Option<Waker>,
    window: Option<HWND>,
    /// The link that is dragged over Auren's own controls.
    link: Option<CarriedLink>,
    /// What a page is dragging.
    drag: Option<Drag>,
}

/// Which page something came from. A tab can have several one after the other, and late news of one that is
/// gone must not be taken for the next one's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Origin {
    tab: TabId,
    life: u64,
}

impl Origin {
    /// Not from a page.
    const NONE: Self = Self { tab: TabId::NONE, life: 0 };
}

impl Shared {
    fn tell(&mut self, from: Origin, event: EngineEvent) {
        if !(self.awaited.contains(&from) && of_a_visit(&event)) {
            self.events.push_back((from, event));
        }
    }

    /// The page is being sent elsewhere, and nothing more about its last visit matters.
    fn leave(&mut self, page: Origin) {
        self.events.retain(|(from, event)| *from != page || !of_a_visit(event));
        self.awaited.insert(page);
    }

    fn forget(&mut self, page: Origin) {
        self.awaited.remove(&page);
        self.stopped.remove(&page);
        self.files.remove(&page);
        self.failed.remove(&page);
    }
}

/// Whether it tells how one visit is going, rather than something about the page as a whole.
fn of_a_visit(event: &EngineEvent) -> bool {
    use EngineEvent::{Committed, Failed, Finished, Icon, Started, Stopped, Title, Url};
    matches!(event, Url(_) | Committed(_) | Title(_) | Icon(_) | Started | Finished | Stopped | Failed(_))
}

fn note(shared: &Rc<RefCell<Shared>>, change: impl FnOnce(&mut Shared)) {
    let waker = {
        let mut shared = shared.borrow_mut();
        change(&mut shared);
        shared.waker.clone()
    };
    if let Some(wake) = waker {
        wake();
    }
}

impl WebView2 {
    pub fn new(data: &Path, shield: Shield) -> Option<Self> {
        let mut version = PWSTR::null();
        // SAFETY: `version` receives a string this function then owns and frees.
        let version = unsafe {
            GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version).ok()?;
            take_pwstr(version)
        };
        Some(Self {
            data: data.to_owned(),
            version,
            runtime: Runtime::Idle,
            tabs: HashMap::new(),
            lives: 0,
            scene: None,
            shared: Rc::default(),
            dark: None,
            tracking: Tracking::default(),
            folder: None,
            errand: None,
            errand_asked: false,
            picture: None,
            edition: shield.edition(),
            shield,
            power: None,
            drops: None,
        })
    }

    fn origin(&self, tab: TabId) -> Origin {
        Origin { tab, life: self.tabs.get(&tab).map_or(0, |page| page.life) }
    }

    fn page(&self, tab: TabId) -> Option<(&ICoreWebView2Controller, &ICoreWebView2)> {
        match &self.tabs.get(&tab)?.view {
            View::Ready(ready) => Some((&ready.controller, &ready.core)),
            _ => None,
        }
    }

    fn guard(&self, tab: TabId) -> Option<&Rc<Guard>> {
        match &self.tabs.get(&tab)?.view {
            View::Ready(ready) => ready.guard.as_ref(),
            _ => None,
        }
    }

    /// Gives an order to the profile, now or as soon as a first page brings it.
    fn with_profile(&self, order: impl FnOnce(&ICoreWebView2Profile) + 'static) {
        let profile = self.shared.borrow().profile.clone();
        match profile {
            Some(profile) => order(&profile),
            None => self.shared.borrow_mut().waiting.push(Box::new(order)),
        }
    }

    /// Clears data of these kinds, all of it or what came between two times.
    fn clear(&self, kinds: COREWEBVIEW2_BROWSING_DATA_KINDS, between: Option<(u64, u64)>) {
        let shared = self.shared.clone();
        let order = move |profile: &ICoreWebView2Profile| {
            let Ok(profile) = profile.cast::<ICoreWebView2Profile2>() else { return };
            shared.borrow_mut().clearing += 1;
            let ended = shared.clone();
            let done = ClearBrowsingDataCompletedHandler::create(Box::new(move |_| {
                // An order from before the engine went down may still end after it, when none is counted.
                note(&ended, |s| s.clearing = s.clearing.saturating_sub(1));
                Ok(())
            }));
            // SAFETY: a live profile on its own thread.
            let begun = unsafe {
                match between {
                    Some((from, to)) => profile.ClearBrowsingDataInTimeRange(kinds, from as f64, to as f64, &done),
                    None => profile.ClearBrowsingData(kinds, &done),
                }
            };
            if begun.is_err() {
                shared.borrow_mut().clearing -= 1;
            }
        };
        let private = self.tabs.values().filter(|page| page.private).find_map(|page| page.view.core());
        if let Some(profile) = private.and_then(|core| profile(core).ok()) {
            order.clone()(&profile);
        }
        self.with_profile(order);
        note(&self.shared, |s| s.urgent = !s.waiting.is_empty());
    }

    /// Moves everything that is waiting one step on.
    fn advance(&mut self) {
        let (environment, controllers) = {
            let mut shared = self.shared.borrow_mut();
            (shared.environment.take(), std::mem::take(&mut shared.controllers))
        };
        let (lost, generation) = {
            let mut shared = self.shared.borrow_mut();
            (shared.lost.take(), shared.generation)
        };
        if lost == Some(generation) {
            self.restart();
        }
        match environment {
            Some(Ok(environment)) => self.runtime = Runtime::Ready(environment),
            Some(Err(error)) => self.runtime = Runtime::Failed(error.message()),
            None => {}
        }
        for (from, controller) in controllers {
            self.adopt(from, controller);
        }
        self.run_errand();
        if matches!(self.runtime, Runtime::Idle) && (!self.tabs.is_empty() || self.shared.borrow().urgent) {
            self.runtime = match self.start() {
                Ok(()) => Runtime::Starting,
                Err(error) => Runtime::Failed(error.message()),
            };
        }
        let mut failures = Vec::new();
        for (&tab, page) in &mut self.tabs {
            if page.pending.is_none() || !matches!(page.view, View::None) {
                continue;
            }
            match &self.runtime {
                Runtime::Failed(reason) => failures.push((tab, reason.clone())),
                Runtime::Ready(environment) => {
                    // The slot has a window only once the page has been laid out on screen.
                    let Some(parent) = main_window() else { continue };
                    self.shared.borrow_mut().window = Some(parent);
                    input::attach(parent);
                    if self.scene.is_none() {
                        // SAFETY: a live window of this thread.
                        let scale = unsafe { GetDpiForWindow(parent) }.max(96) as f32 / 96.0;
                        self.scene = Scene::new(parent, scale).ok();
                    }
                    page.view = View::Creating;
                    if let Err(error) =
                        create(environment, parent, Origin { tab, life: page.life }, page.private, &self.shared)
                    {
                        failures.push((tab, error.message()));
                    }
                }
                Runtime::Idle | Runtime::Starting => {}
            }
        }
        for (tab, reason) in failures {
            self.fail(tab, &reason);
        }
    }

    /// The runtime's main process is gone and took every page with it. Each says so and can be loaded
    /// again, which starts a new one.
    fn restart(&mut self) {
        self.runtime = Runtime::Idle;
        (self.errand, self.errand_asked) = (None, false);
        let mut shared = self.shared.borrow_mut();
        shared.profile = None;
        shared.clearing = 0;
        shared.downloads.clear();
        shared.awaited.clear();
        shared.stopped.clear();
        shared.files.clear();
        shared.failed.clear();
        for (&tab, page) in &mut self.tabs {
            page.view = View::None;
            page.pending = None;
            let from = Origin { tab, life: page.life };
            shared.tell(from, EngineEvent::Failed("The page stopped working.".to_owned()));
        }
    }

    /// Clearing data must not wait until a page happens to open, so without one a page is made for it.
    fn run_errand(&mut self) {
        let (urgent, clearing) = {
            let shared = self.shared.borrow();
            (shared.urgent, shared.clearing)
        };
        if self.errand.is_some() && clearing == 0 {
            self.errand_asked = false;
            self.errand.take().iter().for_each(Ready::close);
            self.forget_profile();
        }
        if let Runtime::Ready(environment) = &self.runtime
            && urgent
            && !self.errand_asked
            && let Some(parent) = main_window()
        {
            self.errand_asked = create(environment, parent, Origin::NONE, false, &self.shared).is_ok();
        }
    }

    /// Lets go of the profile once no page is left to reach it through.
    fn forget_profile(&self) {
        let lives = |page: &Page| !page.private && page.view.core().is_some();
        if self.errand.is_none() && !self.tabs.values().any(lives) {
            self.shared.borrow_mut().profile = None;
        }
    }

    fn fail(&mut self, tab: TabId, reason: &str) {
        if let Some(page) = self.tabs.get_mut(&tab) {
            page.view = View::None;
            page.pending = None;
        }
        let text = format!("The web engine couldn’t start. {reason}");
        self.say(tab, EngineEvent::Failed(text));
    }

    /// Something about a page that Auren found out itself.
    fn say(&self, tab: TabId, event: EngineEvent) {
        let from = self.origin(tab);
        note(&self.shared, |s| {
            s.awaited.remove(&from);
            s.tell(from, event);
        });
    }

    fn start(&self) -> Result<()> {
        self.shared.borrow_mut().generation += 1;
        let options = CoreWebView2EnvironmentOptions::default();
        // SAFETY: nothing else has the options yet. Crash reports then stay on this PC.
        unsafe { options.set_is_custom_crash_reporting_enabled(true) };
        let options = ICoreWebView2EnvironmentOptions::from(options);
        let shared = self.shared.clone();
        let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |status, environment| {
            let result = status.and_then(|()| environment.ok_or_else(windows::core::Error::empty));
            note(&shared, |s| s.environment = Some(result));
            Ok(())
        }));
        let data = HSTRING::from(self.data.as_os_str());
        // SAFETY: called on the interface thread. COM keeps the handler alive until it has run, and
        // the strings are read before the call returns.
        unsafe {
            // Already initialised by the window system in practice; a repeat is harmless.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &data, &options, &done)
        }
    }

    /// Takes in a controller the runtime has finished making.
    fn adopt(&mut self, from: Origin, made: Result<ICoreWebView2CompositionController>) {
        let tab = from.tab;
        if from != Origin::NONE && self.origin(tab) != from {
            // Its page closed while it was being made, whether or not the tab has another by now.
            if let Ok(composition) = made
                && let Ok(controller) = composition.cast::<ICoreWebView2Controller>()
            {
                // SAFETY: a live controller on its own thread, which nothing uses afterwards.
                unsafe { controller.Close().ok() };
            }
            return;
        }
        let ready = made.and_then(|composition| prepare(composition, from, &self.shared));
        let mut ready = match ready {
            Ok(ready) if tab == TabId::NONE => {
                self.meet_profile(&ready.core);
                self.errand = Some(ready);
                return;
            }
            Err(_) if tab == TabId::NONE => {
                // It is done when a page next opens.
                self.errand_asked = false;
                self.shared.borrow_mut().urgent = false;
                return;
            }
            Ok(ready) => ready,
            Err(error) => return self.fail(tab, &error.message()),
        };
        let Some(page) = self.tabs.get_mut(&tab) else { return ready.close() };
        if let Some(scene) = &self.scene {
            ready.sheet = scene.sheet().ok().filter(|sheet| {
                // SAFETY: a live controller, and a visual of this thread that it keeps.
                unsafe { ready.composition.SetRootVisualTarget(&sheet.visual) }.is_ok()
            });
        }
        // A private page has a profile of its own, so what follows is set on every page's.
        prefer(&ready.core, self.dark).ok();
        block_trackers(&ready.core, self.tracking).ok();
        if let (Some(folder), Ok(profile)) = (&self.folder, profile(&ready.core)) {
            // SAFETY: a live profile on its own thread.
            unsafe { profile.SetDefaultDownloadFolderPath(folder).ok() };
        }
        // Before the first address, so that nothing is asked for unseen.
        self.shield.settle(RULES);
        let news = self.shared.clone();
        ready.guard = Guard::new(&ready.core, self.shield.clone(), page.private, move || note(&news, |_| {})).ok();
        if let Some(guard) = &ready.guard {
            watch(guard, &ready.core).ok();
        }
        // SAFETY: live objects on their own thread; the URL outlives the call.
        unsafe {
            ready.controller.SetZoomFactor(page.zoom).ok();
            ready.controller.SetIsVisible(page.visible).ok();
        }
        let lost = page.pending.take().is_some_and(|url| !go(&ready, &url, from, &self.shared));
        let (private, core) = (page.private, ready.core.clone());
        page.view = View::Ready(ready);
        if !private {
            self.meet_profile(&core);
        }
        if lost {
            self.say(tab, EngineEvent::Failed(NOWHERE.to_owned()));
        }
    }

    /// Carries out what was waiting for the shared profile.
    fn meet_profile(&self, core: &ICoreWebView2) {
        let Ok(profile) = profile(core) else { return };
        let waiting = {
            let mut shared = self.shared.borrow_mut();
            shared.profile = Some(profile.clone());
            shared.urgent = false;
            std::mem::take(&mut shared.waiting)
        };
        waiting.into_iter().for_each(|order| order(&profile));
    }
}

impl View {
    fn core(&self) -> Option<&ICoreWebView2> {
        match self {
            Self::Ready(ready) => Some(&ready.core),
            _ => None,
        }
    }
}

impl Ready {
    /// Draws the page into the slot's surface. False if the slot has none yet.
    fn bind(&self, slot: &NativeView) -> bool {
        let generation = slot.dcomp_generation();
        if generation == 0 {
            return false;
        }
        if generation == self.bound.get() {
            return true;
        }
        let (Some(visual), Some(device)) = (slot.dcomp_visual(), slot.dcomp_device()) else { return false };
        // SAFETY: Rune keeps both objects alive while the generation it just reported lasts, and
        // these borrows end before anything can change it. Both are COM objects of these types.
        let bound = unsafe {
            let (Some(visual), Some(device)) =
                (IUnknown::from_raw_borrowed(&visual), IDCompositionDevice::from_raw_borrowed(&device))
            else {
                return false;
            };
            self.composition.SetRootVisualTarget(visual).and_then(|()| device.Commit())
        };
        if bound.is_ok() {
            self.bound.set(generation);
        }
        bound.is_ok()
    }

    fn fit(&self, rect: [i32; 4]) {
        if self.bounds.replace(rect) != rect {
            let [x, y, w, h] = rect;
            // SAFETY: a live controller on its own thread.
            unsafe { self.controller.SetBounds(RECT { left: x, top: y, right: x + w, bottom: y + h }).ok() };
        }
    }

    fn close(&self) {
        // SAFETY: a live controller on its own thread. Closing is what ends the page's process.
        unsafe {
            self.composition.SetRootVisualTarget(None).ok();
            self.controller.Close().ok();
        }
    }
}

impl Engine for WebView2 {
    fn description(&self) -> String {
        format!("Microsoft Edge WebView2 {}, installed with Windows (experimental)", self.version)
    }

    fn attach(&mut self, waker: Waker) {
        self.power = Some(power::Watch::new(waker.clone()));
        self.shared.borrow_mut().waker = Some(waker);
    }

    fn power(&self) -> PowerNow {
        self.power.as_ref().map(power::Watch::now).unwrap_or_default()
    }

    fn navigate(&mut self, tab: TabId, slot: &NativeView, url: &str, private: bool) {
        let lives = &mut self.lives;
        let page = self.tabs.entry(tab).or_insert_with(|| Page {
            life: {
                *lives += 1;
                *lives
            },
            slot: slot.clone(),
            view: View::None,
            pending: None,
            zoom: 1.0,
            visible: true,
            private,
        });
        if let View::Ready(ready) = &page.view {
            if !go(ready, url, Origin { tab, life: page.life }, &self.shared) {
                self.say(tab, EngineEvent::Failed(NOWHERE.to_owned()));
            }
        } else {
            page.pending = Some(url.to_owned());
        }
    }

    fn close(&mut self, tab: TabId) {
        let from = self.origin(tab);
        self.shared.borrow_mut().forget(from);
        if let Some(Page { view: View::Ready(ready), .. }) = self.tabs.remove(&tab) {
            ready.close();
            self.forget_profile();
        }
    }

    fn back(&mut self, tab: TabId) {
        if let Some((_, core)) = self.page(tab) {
            // SAFETY: a live view on its own thread.
            unsafe { core.GoBack().ok() };
        }
    }

    fn forward(&mut self, tab: TabId) {
        if let Some((_, core)) = self.page(tab) {
            // SAFETY: a live view on its own thread.
            unsafe { core.GoForward().ok() };
        }
    }

    fn reload(&mut self, tab: TabId) {
        if let Some((_, core)) = self.page(tab) {
            // SAFETY: a live view on its own thread.
            unsafe { core.Reload().ok() };
        }
    }

    fn stop(&mut self, tab: TabId) {
        if let Some((_, core)) = self.page(tab) {
            self.shared.borrow_mut().stopped.insert(self.origin(tab));
            // SAFETY: a live view on its own thread.
            unsafe { core.Stop().ok() };
        } else if self.tabs.get_mut(&tab).is_some_and(|page| page.pending.take().is_some()) {
            // The engine was still starting. The page has nothing to fall back on.
            self.say(tab, EngineEvent::Failed(HALTED.to_owned()));
        }
    }

    fn set_muted(&mut self, tab: TabId, muted: bool) {
        if let Some((_, core)) = self.page(tab)
            && let Ok(core) = core.cast::<ICoreWebView2_8>()
        {
            // SAFETY: a live page on its own thread, as in every call below.
            unsafe { core.SetIsMuted(muted).ok() };
        }
    }

    fn print(&mut self, tab: TabId) {
        if let Some((_, core)) = self.page(tab)
            && let Ok(core) = core.cast::<ICoreWebView2_16>()
        {
            // SAFETY: as above.
            unsafe { core.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER).ok() };
        }
    }

    fn find(&mut self, tab: TabId, text: &str) {
        let Some((_, core)) = self.page(tab) else { return };
        // A runtime too old for this finds nothing.
        start_find(core, text).ok();
    }

    fn find_next(&mut self, tab: TabId, forward: bool) {
        if let Some((_, core)) = self.page(tab)
            && let Ok(core) = core.cast::<ICoreWebView2_28>()
        {
            // SAFETY: as above.
            unsafe {
                if let Ok(find) = core.Find() {
                    if forward { find.FindNext() } else { find.FindPrevious() }.ok();
                }
            }
        }
    }

    fn pause(&mut self, tab: TabId) {
        let from = self.origin(tab);
        let Some(Page { view: View::Ready(ready), .. }) = self.tabs.get(&tab) else { return };
        let core = &ready.core;
        let lent = Rc::downgrade(&ready.lent);
        let shared = self.shared.clone();
        let look = {
            ExecuteScriptCompletedHandler::create(Box::new(move |status, answer| {
                let Some(core) = lent.upgrade() else { return Ok(()) };
                let core = core.cast::<ICoreWebView2_3>()?;
                // Not knowing counts as edited, so nothing typed is ever thrown away on a guess.
                let answer = status.ok().and_then(|()| serde_json::from_str::<(bool, i32, i32)>(&answer).ok());
                let (edited, x, y) = answer.unwrap_or((true, 0, 0));
                let shared = shared.clone();
                let done = TrySuspendCompletedHandler::create(Box::new(move |status, paused| {
                    let event = EngineEvent::Paused { paused: status.is_ok() && paused, edited, scroll: [x, y] };
                    note(&shared, |s| s.tell(from, event));
                    Ok(())
                }));
                // SAFETY: as above. The runtime resumes the page when it is next made visible.
                unsafe { core.TrySuspend(&done) }
            }))
        };
        // SAFETY: as above. The script only reads, and its answer is only compared.
        let script = format!("[{EDITED}, Math.round(scrollX), Math.round(scrollY)]");
        // SAFETY: as above.
        unsafe { core.ExecuteScript(&HSTRING::from(script), &look).ok() };
    }

    fn bring_up(&self) {
        crate::bring_up(std::process::id());
    }

    fn ask_edited(&mut self, tab: TabId) {
        let (shared, from) = (self.shared.clone(), self.origin(tab));
        let Some((_, core)) = self.page(tab) else {
            // There is no page yet to type into.
            return note(&shared, |s| s.tell(from, EngineEvent::Edited(false)));
        };
        let told = ExecuteScriptCompletedHandler::create(Box::new(move |_, answer| {
            // Not knowing counts as edited here too.
            note(&shared, |s| s.tell(from, EngineEvent::Edited(answer != "false")));
            Ok(())
        }));
        // SAFETY: as above. The script only reads, and answers yes or no.
        unsafe { core.ExecuteScript(&HSTRING::from(EDITED), &told).ok() };
    }

    fn ask_scroll(&mut self, tab: TabId) {
        let (shared, from) = (self.shared.clone(), self.origin(tab));
        let Some((_, core)) = self.page(tab) else { return };
        let told = ExecuteScriptCompletedHandler::create(Box::new(move |_, answer| {
            if let Ok(scroll) = serde_json::from_str(&answer) {
                note(&shared, |s| s.tell(from, EngineEvent::Scrolled(scroll)));
            }
            Ok(())
        }));
        // SAFETY: as above. The script only reads, and its answer is two whole numbers or nothing.
        unsafe { core.ExecuteScript(windows::core::w!("[Math.round(scrollX), Math.round(scrollY)]"), &told).ok() };
    }

    fn forget_visits(&mut self, from: u64, to: u64) {
        let kinds =
            COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY | COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY;
        self.clear(kinds, Some((from, to)));
    }

    fn forget_trails(&mut self) {
        for tab in self.tabs.keys().copied().collect::<Vec<_>>() {
            let Some((_, core)) = self.page(tab) else { continue };
            let ignore = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
            let (method, none) = (windows::core::w!("Page.resetNavigationHistory"), windows::core::w!("{}"));
            // SAFETY: as above.
            unsafe { core.CallDevToolsProtocolMethod(method, none, &ignore).ok() };
        }
    }

    fn scroll_to(&mut self, tab: TabId, [x, y]: [i32; 2]) {
        let Some((_, core)) = self.page(tab) else { return };
        let ignore = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
        // SAFETY: as above. The script is Auren's own, with two whole numbers filled in.
        unsafe { core.ExecuteScript(&HSTRING::from(format!("({SCROLL})({x}, {y})")), &ignore).ok() };
    }

    fn processes(&self) -> Vec<Process> {
        let mut list = vec![(std::process::id(), "Auren")];
        if let Runtime::Ready(environment) = &self.runtime {
            list.extend(usage::processes(environment).unwrap_or_default());
        }
        list.into_iter().filter_map(|(id, role)| usage::measure(id, role)).collect()
    }

    fn memory(&self) -> Option<(u64, u64)> {
        usage::memory()
    }

    fn set_dark(&mut self, dark: Option<bool>) {
        self.dark = dark;
        // The preference belongs to the profile, of which private pages have another.
        self.tabs.values().filter_map(|page| page.view.core()).for_each(|core| drop(prefer(core, dark)));
    }

    fn set_tracking(&mut self, tracking: Tracking) {
        self.tracking = tracking;
        self.tabs.values().filter_map(|page| page.view.core()).for_each(|core| drop(block_trackers(core, tracking)));
    }

    fn cancel_download(&mut self, id: u64) {
        let download = self.shared.borrow().downloads.get(&id).map(|going| going.operation.clone());
        if let Some(download) = download {
            // SAFETY: a live download on its own thread.
            unsafe { download.Cancel().ok() };
        }
    }

    fn pause_download(&mut self, id: u64) {
        let download = self.shared.borrow().downloads.get(&id).map(|going| going.operation.clone());
        if let Some(download) = download {
            // SAFETY: a live download on its own thread.
            unsafe { download.Pause().ok() };
        }
    }

    fn resume_download(&mut self, id: u64) {
        let download = self.shared.borrow().downloads.get(&id).map(|going| going.operation.clone());
        if let Some(download) = download {
            // SAFETY: a live download on its own thread.
            unsafe { download.Resume().ok() };
        }
    }

    fn reveal(&mut self, path: &Path) {
        use std::os::windows::process::CommandExt;
        // A path cannot contain a quote, so this names exactly one file.
        let select = format!("/select,\"{}\"", path.display());
        std::process::Command::new("explorer.exe").raw_arg(select).spawn().ok();
    }

    fn clear_site(&mut self, tab: TabId) {
        let Some((_, core)) = self.page(tab) else { return };
        let mut source = PWSTR::null();
        // SAFETY: a live page on its own thread, writing to a local.
        if unsafe { core.Source(&mut source) }.is_err() {
            return;
        }
        let url = take_pwstr(source);
        let Some((scheme, rest)) = url.split_once("://").filter(|(scheme, _)| scheme.starts_with("http")) else {
            return;
        };
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let order = serde_json::json!({ "origin": format!("{scheme}://{host}"), "storageTypes": "all" });
        let ignore = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let method = windows::core::w!("Storage.clearDataForOrigin");
        // SAFETY: as above.
        unsafe { core.CallDevToolsProtocolMethod(method, &HSTRING::from(order.to_string()), &ignore).ok() };
    }

    fn clear_cache(&mut self) {
        self.clear(COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, None);
    }

    fn clear_site_data(&mut self) {
        self.clear(COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE, None);
    }

    fn read_picture(&mut self, path: &Path) {
        let (sender, receiver) = channel();
        self.picture = Some(receiver);
        let (path, waker) = (path.to_owned(), self.shared.borrow().waker.clone());
        // A photograph takes long enough to decode to hold up the window.
        let reading = std::thread::Builder::new().name("auren-picture".into()).spawn(move || {
            sender.send(icon::read(&path).ok()).ok();
            if let Some(waker) = waker {
                waker();
            }
        });
        if reading.is_err() {
            self.picture = None;
        }
    }

    fn set_download_folder(&mut self, folder: Option<&Path>) {
        // Nothing puts the runtime's own folder back.
        let folder = HSTRING::from(folder.map(Path::as_os_str).unwrap_or_default());
        for profile in self.tabs.values().filter_map(|page| page.view.core()).filter_map(|core| profile(core).ok()) {
            // SAFETY: a live profile on its own thread.
            unsafe { profile.SetDefaultDownloadFolderPath(&folder).ok() };
        }
        self.folder = Some(folder);
    }

    fn list_grants(&mut self) {
        let shared = self.shared.clone();
        self.with_profile(move |profile| {
            list_grants(profile, &shared).ok();
        });
    }

    fn set_grant(&mut self, origin: &str, permission: Permission, allowed: Option<bool>) {
        let state = match allowed {
            Some(true) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            Some(false) => COREWEBVIEW2_PERMISSION_STATE_DENY,
            None => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
        };
        let Some(&(kind, _)) = PERMISSIONS.iter().find(|(_, known)| *known == permission) else { return };
        let (origin, shared) = (HSTRING::from(origin), self.shared.clone());
        self.with_profile(move |profile| {
            let again = profile.clone();
            let done = SetPermissionStateCompletedHandler::create(Box::new(move |_| list_grants(&again, &shared)));
            if let Ok(profile) = profile.cast::<ICoreWebView2Profile4>() {
                // SAFETY: a live profile on its own thread. COM keeps the handler.
                unsafe { profile.SetPermissionState(kind, &origin, state, &done).ok() };
            }
        });
    }

    fn set_zoom(&mut self, tab: TabId, factor: f64) {
        let Some(page) = self.tabs.get_mut(&tab) else { return };
        page.zoom = factor;
        if let View::Ready(Ready { controller, .. }) = &page.view {
            // SAFETY: a live controller on its own thread.
            unsafe { controller.SetZoomFactor(factor).ok() };
        }
    }

    fn focus(&mut self, tab: TabId) {
        self.shared.borrow_mut().typing = false;
        if let Some((controller, _)) = self.page(tab) {
            // SAFETY: a live controller on its own thread.
            unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC).ok() };
        }
    }

    fn refocus(&mut self, tab: TabId) {
        let window = self.shared.borrow().window;
        if window.is_some_and(input::has_focus) {
            self.focus(tab);
        }
    }

    fn set_gestures(&mut self, on: bool) {
        input::set_gestures(on);
    }

    fn pick(&mut self, tab: TabId) {
        let (shared, from) = (self.shared.clone(), self.origin(tab));
        if let Some(guard) = self.guard(tab) {
            guard.pick(move |pick| note(&shared, |s| s.tell(from, EngineEvent::Picked(pick))));
        }
    }

    fn cancel_pick(&mut self, tab: TabId) {
        if let Some(guard) = self.guard(tab) {
            guard.cancel_pick();
        }
    }

    fn count_hidden(&mut self, tab: TabId) {
        let (shared, from) = (self.shared.clone(), self.origin(tab));
        if let Some(guard) = self.guard(tab) {
            guard.count_hidden(move |count| note(&shared, |s| s.tell(from, EngineEvent::Hidden(count))));
        }
    }

    fn try_hiding(&mut self, tab: TabId, selector: Option<&str>) {
        if let Some(guard) = self.guard(tab) {
            guard.try_out(selector);
        }
    }

    fn claim_escape(&mut self, claim: bool) {
        self.shared.borrow_mut().escape = claim;
    }

    fn set_visible(&mut self, tabs: &[TabId]) {
        for (tab, page) in &mut self.tabs {
            let visible = tabs.contains(tab);
            if page.visible == visible {
                continue;
            }
            page.visible = visible;
            let View::Ready(Ready { controller, core, .. }) = &page.view else { continue };
            // SAFETY: live objects on their own thread.
            unsafe {
                controller.SetIsVisible(visible).ok();
                // Asks a hidden page to give back caches. It keeps running, so nothing is lost and
                // audio plays on.
                if let Ok(core) = core.cast::<ICoreWebView2_19>() {
                    core.SetMemoryUsageTargetLevel(if visible {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    })
                    .ok();
                }
            }
        }
    }

    fn unfocus(&mut self) {
        self.shared.borrow_mut().typing = true;
        let window = self.shared.borrow().window;
        if let Some(window) = window {
            input::focus_window(window);
        }
    }

    fn has_glass(&self) -> bool {
        self.scene.is_some()
    }

    fn place(&self, pages: &[Placed], glass: Option<Glass>) {
        let mut targets = Vec::with_capacity(pages.len());
        for placed in pages {
            let Some(page) = self.tabs.get(&placed.tab) else { continue };
            let View::Ready(ready) = &page.view else {
                // Its window exists now, which is what making the page was waiting for.
                if matches!(page.view, View::None) && page.pending.is_some() && self.shared.borrow().window.is_none() {
                    note(&self.shared, |s| s.window = main_window());
                }
                continue;
            };
            let rect = placed.rect.map(|v| v.round() as i32);
            ready.fit(rect);
            match (&self.scene, &ready.sheet) {
                (Some(scene), Some(sheet)) => {
                    if placed.above {
                        scene.raise(sheet);
                    }
                    let whole = [placed.rect[0], placed.rect[1], placed.rect[2], placed.rect[3]].map(f32::round);
                    scene.place(sheet, Some(Shape { rect: whole, clip: placed.clip, opacity: placed.opacity }));
                }
                _ if ready.bind(&page.slot) => {}
                // The surface arrives with the next frame or so.
                _ => note(&self.shared, |_| {}),
            }
            let (shared, tab) = (self.shared.clone(), placed.tab);
            let from = self.origin(tab);
            let drags = shared.clone();
            targets.push(Target {
                tell: Rc::new(move |event| note(&drags, |s| s.tell(from, event))),
                tab,
                rect,
                live: placed.live,
                covered: placed.covered.iter().map(|r| r.map(|v| v.round() as i32)).collect(),
                watched: placed.watched.iter().map(|r| r.map(|v| v.round() as i32)).collect(),
                grip: placed.grip,
                page: ready.composition.clone(),
                pressed: Rc::new(move || {
                    note(&shared, |s| {
                        s.typing = false;
                        s.tell(from, EngineEvent::Pressed);
                        s.tell(from, EngineEvent::Focused);
                    })
                }),
            });
        }
        input::set_targets(targets);
        if let Some(scene) = &self.scene {
            for (tab, page) in &self.tabs {
                if let View::Ready(Ready { sheet: Some(sheet), .. }) = &page.view
                    && !pages.iter().any(|placed| placed.tab == *tab)
                {
                    scene.place(sheet, None);
                }
            }
            scene.glass(glass);
            scene.commit();
        }
    }

    fn carried(&self) -> Option<CarriedLink> {
        self.shared.borrow().link.clone()
    }

    fn poll(&mut self) -> Vec<(TabId, EngineEvent)> {
        let mut shared = self.shared.borrow_mut();
        let Shared { downloads, events, .. } = &mut *shared;
        for (&id, going) in downloads {
            if going.stalled.take_if(|since| since.elapsed() >= GIVES_UP).is_some()
                && let Ok((download, true)) = describe(&going.operation, id)
            {
                events.push_back((
                    going.tab,
                    EngineEvent::Download(Download { state: DownloadState::Failed, ..download }),
                ));
            }
        }
        let window = shared.window;
        let dragged = shared.drag.take_if(|drag| drag.is_over());
        drop(shared);
        if let Some(drag) = dragged {
            drag.finish();
        }
        let told = self.shared.clone();
        let tell = move || Rc::new(move |link| note(&told, |s| s.link = link)) as drops::Tell;
        if window != self.drops && window.is_some_and(|window| drops::attach(window, tell())) {
            self.drops = window;
        }
        self.advance();
        let edition = self.shield.edition();
        let changed = std::mem::replace(&mut self.edition, edition) != edition;
        for (&tab, page) in &self.tabs {
            let View::Ready(Ready { guard: Some(guard), .. }) = &page.view else { continue };
            if changed {
                guard.renew();
            }
            if let Some(tally) = guard.news() {
                let from = Origin { tab, life: page.life };
                self.shared.borrow_mut().tell(from, EngineEvent::Blocked(tally));
            }
        }
        let mut events = std::mem::take(&mut self.shared.borrow_mut().events);
        match self.picture.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(answer) => {
                self.picture = None;
                events.push_back((Origin::NONE, EngineEvent::Picture(answer.ok().flatten())));
            }
        }
        events
            .into_iter()
            .filter(|(from, event)| {
                // A download outlives the page it began in, and the pointer is wherever it is.
                self.tabs.get(&from.tab).is_some_and(|page| page.life == from.life)
                    || matches!(
                        event,
                        EngineEvent::Download(_)
                            | EngineEvent::Grants(_)
                            | EngineEvent::Picture(_)
                            | EngineEvent::Rim(_)
                    )
            })
            .map(|(from, event)| (from.tab, event))
            .collect()
    }
}

impl Drop for WebView2 {
    fn drop(&mut self) {
        // Closing every view is what lets the runtime's processes exit.
        let tabs: Vec<TabId> = self.tabs.keys().copied().collect();
        for tab in tabs {
            self.close(tab);
        }
    }
}

/// Auren's window, once it is on screen.
///
/// A slot cannot say: Rune keeps the window behind a composed one in a hidden parking lot.
fn main_window() -> Option<HWND> {
    extern "system" fn look(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the local below, and `window` is live while it is being enumerated.
        unsafe {
            let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
            if owned || !IsWindowVisible(window).as_bool() {
                return true.into();
            }
            *(found.0 as *mut Option<HWND>) = Some(window);
        }
        false.into()
    }
    let mut found: Option<HWND> = None;
    // SAFETY: `found` outlives the call, which runs `look` before returning.
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(look), LPARAM(&raw mut found as isize));
    }
    found
}

/// Whether someone has typed or chosen something in the page. Frameworks keep a field's default in
/// step with its value, so once the page has been used, any filled text field counts. What was searched for does not:
/// the address has it, and every page of results would ask.
const EDITED: &str = "(() => {
  const used = navigator.userActivation?.hasBeenActive ?? true;
  const plain = new Set(['hidden', 'submit', 'button', 'reset', 'image']);
  const sought = (e) => e.type === 'search' || e.closest('search, [role=search]') !== null
    || (e.type !== 'textarea' && /^(q|query|search|search_query)$/i.test(e.name));
  const changed = (e) => {
    if (e.tagName === 'SELECT') {
      const all = [...e.options];
      return all.some((o) => o.defaultSelected)
        ? all.some((o) => o.selected !== o.defaultSelected)
        : e.selectedIndex > 0;
    }
    if (plain.has(e.type) || sought(e)) return false;
    if (e.type === 'checkbox' || e.type === 'radio') return e.checked !== e.defaultChecked;
    return e.value !== e.defaultValue || (used && e.value !== '');
  };
  const rich = (e) => used && e.isContentEditable && e.textContent.trim() !== '';
  return [...document.querySelectorAll('input, textarea, select')].some(changed)
    || [...document.querySelectorAll('[contenteditable]')].some(rich);
})()";

/// Returns to a place, trying again for three seconds while the page grows, unless the person has
/// begun to scroll or type.
const SCROLL: &str = "(x, y) => {
  let tries = 0, taken = false;
  for (const kind of ['wheel', 'keydown', 'pointerdown', 'touchstart'])
    addEventListener(kind, () => { taken = true; }, { once: true, passive: true });
  const go = () => {
    if (taken) return;
    scrollTo({ left: x, top: y, behavior: 'instant' });
    if (Math.abs(scrollY - y) > 2 && ++tries < 30) setTimeout(go, 100);
  };
  go();
}";

/// The addresses either side of the current one, from the runtime's own list.
fn trail(answer: &str) -> Option<EngineEvent> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct History {
        current_index: usize,
        entries: Vec<Entry>,
    }
    #[derive(serde::Deserialize)]
    struct Entry {
        url: String,
    }
    let history: History = serde_json::from_str(answer).ok()?;
    let mut before: Vec<String> = history.entries.into_iter().map(|entry| entry.url).collect();
    let after = before.split_off((history.current_index + 1).min(before.len()));
    before.pop();
    Some(EngineEvent::Trail { before, after })
}

const PERMISSIONS: [(COREWEBVIEW2_PERMISSION_KIND, Permission); 12] = [
    (COREWEBVIEW2_PERMISSION_KIND_CAMERA, Permission::Camera),
    (COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, Permission::Microphone),
    (COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, Permission::Location),
    (COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, Permission::Notifications),
    (COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ, Permission::Clipboard),
    (COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS, Permission::Sensors),
    (COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE, Permission::Files),
    (COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS, Permission::Fonts),
    (COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY, Permission::Autoplay),
    (COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS, Permission::ManyDownloads),
    (COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES, Permission::Midi),
    (COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT, Permission::Windows),
];

/// Reads every answer the runtime remembers, and reports them.
fn list_grants(profile: &ICoreWebView2Profile, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let shared = shared.clone();
    let done = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |status, list| {
        status?;
        let Some(list) = list else { return Ok(()) };
        let mut grants = Vec::new();
        // SAFETY: a live list on its own thread, writing to locals.
        unsafe {
            let mut count = 0;
            list.Count(&mut count)?;
            for index in 0..count {
                let setting = list.GetValueAtIndex(index)?;
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
                let mut origin = PWSTR::null();
                setting.PermissionKind(&mut kind)?;
                setting.PermissionState(&mut state)?;
                setting.PermissionOrigin(&mut origin)?;
                let origin = take_pwstr(origin);
                if let Some(&(_, permission)) = PERMISSIONS.iter().find(|(known, _)| *known == kind) {
                    grants.push(Grant { origin, permission, allowed: state == COREWEBVIEW2_PERMISSION_STATE_ALLOW });
                }
            }
        }
        // They belong to no tab.
        note(&shared, |s| s.tell(Origin::NONE, EngineEvent::Grants(grants)));
        Ok(())
    }));
    // SAFETY: a live profile on its own thread. COM keeps the handler.
    unsafe { profile.cast::<ICoreWebView2Profile4>()?.GetNonDefaultPermissionSettings(&done) }
}

/// The address of the page being shown.
fn source(core: &ICoreWebView2) -> Result<String> {
    let mut url = PWSTR::null();
    // SAFETY: a live page on its own thread, writing to a local this then owns.
    unsafe { core.Source(&mut url)? };
    Ok(take_pwstr(url))
}

fn title(core: &ICoreWebView2) -> Result<String> {
    let mut title = PWSTR::null();
    // SAFETY: as above.
    unsafe { core.DocumentTitle(&mut title)? };
    Ok(take_pwstr(title))
}

fn profile(core: &ICoreWebView2) -> Result<ICoreWebView2Profile> {
    // SAFETY: a live page on its own thread.
    unsafe { core.cast::<ICoreWebView2_13>()?.Profile() }
}

fn prefer(core: &ICoreWebView2, dark: Option<bool>) -> Result<()> {
    let scheme = match dark {
        None => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        Some(false) => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
        Some(true) => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    };
    // SAFETY: a live profile on its own thread.
    unsafe { profile(core)?.SetPreferredColorScheme(scheme) }
}

fn block_trackers(core: &ICoreWebView2, tracking: Tracking) -> Result<()> {
    let level = match tracking {
        Tracking::Basic => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
        Tracking::Balanced => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
        Tracking::Strict => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
    };
    // SAFETY: a live profile on its own thread.
    unsafe { profile(core)?.cast::<ICoreWebView2Profile3>()?.SetPreferredTrackingPreventionLevel(level) }
}

fn start_find(core: &ICoreWebView2, text: &str) -> Result<()> {
    // SAFETY: live objects on their own thread; the text outlives the calls that read it.
    unsafe {
        let find = core.cast::<ICoreWebView2_28>()?.Find()?;
        if text.is_empty() {
            return find.Stop();
        }
        let environment = core.cast::<ICoreWebView2_2>()?.Environment()?;
        let options = environment.cast::<ICoreWebView2Environment15>()?.CreateFindOptions()?;
        options.SetFindTerm(&HSTRING::from(text))?;
        options.SetShouldHighlightAllMatches(true)?;
        // Auren draws its own bar.
        options.SetSuppressDefaultFindDialog(true)?;
        find.Start(&options, &FindStartCompletedHandler::create(Box::new(|_| Ok(()))))
    }
}

/// Tells the guard of each page that arrives. Called after `prepare`, whose handlers so come first.
fn watch(guard: &Rc<Guard>, core: &ICoreWebView2) -> Result<()> {
    let weak = Rc::downgrade(guard);
    let arrived = ContentLoadingEventHandler::create(Box::new(move |core, args| {
        let (Some(guard), Some(core), Some(args)) = (weak.upgrade(), core, args) else { return Ok(()) };
        let mut error = BOOL::default();
        // SAFETY: live arguments on their own thread, writing to a local.
        unsafe { args.IsErrorPage(&mut error)? };
        guard.arrive(if error.as_bool() { String::new() } else { source(&core)? });
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: a live page on its own thread. COM keeps the handler.
    unsafe { core.add_ContentLoading(&arrived, &mut token) }
}

/// Connects what a page tells about itself beyond navigation. Each part is missing from runtimes
/// older than it, and the rest work without.
fn connect_extras(core: &ICoreWebView2, tab: Origin, arrived: Rc<Cell<bool>>, shared: &Rc<RefCell<Shared>>) {
    connect_menu(core, tab, shared).ok();
    connect_icon(core, tab, shared).ok();
    connect_sound(core, tab, shared).ok();
    connect_capture(core, tab, shared).ok();
    connect_full_screen(core, tab, shared).ok();
    connect_downloads(core, tab, arrived, shared).ok();
    connect_find(core, tab, shared).ok();
    refuse_other_programs(core).ok();
}

/// Frames can link to schemes that belong to other programs. None is started.
fn refuse_other_programs(core: &ICoreWebView2) -> Result<()> {
    let mut token = 0;
    let launching = LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, args| {
        // SAFETY: live arguments on their own thread.
        args.map_or(Ok(()), |args| unsafe { args.SetCancel(true) })
    }));
    // SAFETY: a live page on its own thread, and `token` is a local.
    unsafe { core.cast::<ICoreWebView2_18>()?.add_LaunchingExternalUriScheme(&launching, &mut token) }
}

/// Adds what Auren can do with a link to the menu the runtime shows for it.
fn connect_menu(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let shared = shared.clone();
    let mut token = 0;
    let asked = ContextMenuRequestedEventHandler::create(Box::new(move |core, args| {
        let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
        let mut link = BOOL::default();
        let mut url = PWSTR::null();
        // SAFETY: live arguments on their own thread, writing to locals.
        let (environment, items) = unsafe {
            let target = args.ContextMenuTarget()?;
            target.HasLinkUri(&mut link)?;
            if !link.as_bool() {
                return Ok(());
            }
            target.LinkUri(&mut url)?;
            let environment = core.cast::<ICoreWebView2_2>()?.Environment()?.cast::<ICoreWebView2Environment9>()?;
            (environment, args.MenuItems()?)
        };
        let url = take_pwstr(url);
        if !Location::from_url(&url).is_some_and(|location| location.is_web()) {
            return Ok(());
        }
        let mut offers = vec![("Peek link".to_owned(), EngineEvent::Peek(url.clone()))];
        if let Some((_, names)) = clean_link(&url) {
            // Says what will be missing.
            offers.push((format!("Copy clean link (without {})", names.join(", ")), EngineEvent::CopyClean(url)));
        }
        for (index, (label, event)) in offers.into_iter().enumerate() {
            let shared = shared.clone();
            let chosen = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                note(&shared, |s| s.tell(tab, event.clone()));
                Ok(())
            }));
            let mut token = 0;
            // SAFETY: as above; the label outlives the call, and COM keeps the handler.
            unsafe {
                let kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
                let item = environment.CreateContextMenuItem(&HSTRING::from(label), None, kind)?;
                item.add_CustomItemSelected(&chosen, &mut token)?;
                items.InsertValueAtIndex(index as u32, &item)?;
            }
        }
        Ok(())
    }));
    // SAFETY: a live page on its own thread, and `token` is a local.
    unsafe { core.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(&asked, &mut token) }
}

fn connect_icon(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let core = core.cast::<ICoreWebView2_15>()?;
    let shared = shared.clone();
    let mut token = 0;
    let changed = FaviconChangedEventHandler::create(Box::new(move |core, _| {
        let Some(core) = core else { return Ok(()) };
        let shared = shared.clone();
        let done = GetFaviconCompletedHandler::create(Box::new(move |status, stream| {
            let icon = status.ok().and(stream).and_then(|stream| icon::decode(&stream).ok());
            note(&shared, |s| s.tell(tab, EngineEvent::Icon(icon)));
            Ok(())
        }));
        // SAFETY: a live page on its own thread.
        unsafe { core.cast::<ICoreWebView2_15>()?.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &done) }
    }));
    // SAFETY: as above, and `token` is a local.
    unsafe { core.add_FaviconChanged(&changed, &mut token) }
}

fn connect_sound(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let core = core.cast::<ICoreWebView2_8>()?;
    let tell = |shared: Rc<RefCell<Shared>>| {
        move |core: Option<ICoreWebView2>, _| {
            let Some(core) = core else { return Ok(()) };
            let core = core.cast::<ICoreWebView2_8>()?;
            let (mut playing, mut muted) = (BOOL::default(), BOOL::default());
            // SAFETY: a live page on its own thread, writing to locals.
            unsafe {
                core.IsDocumentPlayingAudio(&mut playing)?;
                core.IsMuted(&mut muted)?;
            }
            let event = EngineEvent::Sound { playing: playing.as_bool(), muted: muted.as_bool() };
            note(&shared, |s| s.tell(tab, event));
            Ok(())
        }
    };
    let mut token = 0;
    let playing = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(tell(shared.clone())));
    let muted = IsMutedChangedEventHandler::create(Box::new(tell(shared.clone())));
    // SAFETY: as above.
    unsafe {
        core.add_IsDocumentPlayingAudioChanged(&playing, &mut token)?;
        core.add_IsMutedChanged(&muted, &mut token)
    }
}

/// Notes a page that may be in a call. The runtime does not say when one ends, so this holds until
/// the page goes elsewhere.
fn connect_capture(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let mut token = 0;
    let events = shared.clone();
    let asked = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
        // SAFETY: live arguments, written to a local. The runtime's own prompt decides.
        unsafe { args.PermissionKind(&mut kind)? };
        note(&events, |s| s.tell(tab, EngineEvent::Asking));
        if matches!(kind, COREWEBVIEW2_PERMISSION_KIND_CAMERA | COREWEBVIEW2_PERMISSION_KIND_MICROPHONE) {
            note(&events, |s| s.tell(tab, EngineEvent::Capturing));
        }
        Ok(())
    }));
    // SAFETY: a live page on its own thread. COM keeps the handlers.
    unsafe { core.add_PermissionRequested(&asked, &mut token)? };
    if let Ok(core) = core.cast::<ICoreWebView2_27>() {
        let events = shared.clone();
        let screen = ScreenCaptureStartingEventHandler::create(Box::new(move |_, _| {
            note(&events, |s| s.tell(tab, EngineEvent::Capturing));
            Ok(())
        }));
        // SAFETY: as above.
        unsafe { core.add_ScreenCaptureStarting(&screen, &mut token)? };
    }
    Ok(())
}

/// Runs links dragged out of the page beside the window's thread, if the runtime is new enough to leave that to Auren.
fn connect_drags(composition: &ICoreWebView2CompositionController, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let shared = shared.clone();
    let mut token = 0;
    let starting = DragStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let waker = shared.borrow().waker.clone();
        if let Ok(Some(drag)) = Drag::begin(&args, waker) {
            shared.borrow_mut().drag = Some(drag);
        }
        Ok(())
    }));
    // SAFETY: a live view on its own thread, writing to a local.
    unsafe { composition.cast::<ICoreWebView2CompositionController5>()?.add_DragStarting(&starting, &mut token) }
}

fn connect_full_screen(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let shared = shared.clone();
    let mut token = 0;
    let changed = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |core, _| {
        let Some(core) = core else { return Ok(()) };
        let mut on = BOOL::default();
        // SAFETY: a live page on its own thread, writing to a local.
        unsafe { core.ContainsFullScreenElement(&mut on)? };
        note(&shared, |s| s.tell(tab, EngineEvent::FullScreen(on.as_bool())));
        Ok(())
    }));
    // SAFETY: as above.
    unsafe { core.add_ContainsFullScreenElementChanged(&changed, &mut token) }
}

fn connect_find(core: &ICoreWebView2, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let tell = |shared: Rc<RefCell<Shared>>| {
        move |find: Option<ICoreWebView2Find>, _| {
            let Some(find) = find else { return Ok(()) };
            let (mut current, mut count) = (0, 0);
            // SAFETY: a live object on its own thread, writing to locals.
            unsafe {
                find.ActiveMatchIndex(&mut current)?;
                find.MatchCount(&mut count)?;
            }
            let whole = |n: i32| usize::try_from(n).unwrap_or(0);
            let event = EngineEvent::Matches { current: whole(current), count: whole(count) };
            note(&shared, |s| s.tell(tab, event));
            Ok(())
        }
    };
    let mut token = 0;
    let moved = FindActiveMatchIndexChangedEventHandler::create(Box::new(tell(shared.clone())));
    let counted = FindMatchCountChangedEventHandler::create(Box::new(tell(shared.clone())));
    // SAFETY: a live page on its own thread; COM keeps the handlers.
    unsafe {
        let find = core.cast::<ICoreWebView2_28>()?.Find()?;
        find.add_ActiveMatchIndexChanged(&moved, &mut token)?;
        find.add_MatchCountChanged(&counted, &mut token)
    }
}

/// A visit was to a file, which is being saved. The page from before is still there, if there was one.
fn no_visit(core: &ICoreWebView2, tab: Origin, arrived: bool, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let from = if arrived { Some((source(core)?, title(core)?)) } else { None };
    note(shared, |s| match from {
        Some((url, title)) => {
            s.tell(tab, EngineEvent::Committed(url));
            s.tell(tab, EngineEvent::Title(title));
            s.tell(tab, EngineEvent::Stopped);
        }
        None => s.tell(
            tab,
            EngineEvent::Failed("It is a file, and is saved instead. Downloads shows how far it is.".to_owned()),
        ),
    });
    Ok(())
}

/// A download that can still go on.
struct Going {
    operation: ICoreWebView2DownloadOperation,
    tab: Origin,
    url: String,
    /// Some of it has come.
    begun: bool,
    /// Since when it has been broken off with nothing to show for it.
    stalled: Option<Instant>,
}

/// How long the runtime has to go on with a download that broke off. It never says that it gave up.
const GIVES_UP: Duration = Duration::from_secs(10);

fn connect_downloads(
    core: &ICoreWebView2,
    tab: Origin,
    arrived: Rc<Cell<bool>>,
    shared: &Rc<RefCell<Shared>>,
) -> Result<()> {
    let core = core.cast::<ICoreWebView2_4>()?;
    let shared = shared.clone();
    let mut token = 0;
    let starting = DownloadStartingEventHandler::create(Box::new(move |core, args| {
        let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
        shared.borrow_mut().files.insert(tab);
        if shared.borrow().failed.contains(&tab) {
            no_visit(&core, tab, arrived.get(), &shared)?;
        }
        let mut token = 0;
        // SAFETY: a live download on its own thread. COM keeps the handlers.
        unsafe {
            let download = args.DownloadOperation()?;
            // Auren lists downloads itself. The runtime still picks a free name and screens files.
            args.SetHandled(true)?;
            let id = {
                let mut url = PWSTR::null();
                download.Uri(&mut url)?;
                let url = take_pwstr(url);
                let mut shared = shared.borrow_mut();
                // A server that cannot go on from where it broke off is asked again from the start, as a
                // new download. The old one is never said to have ended: it only has nothing any more. This
                // can happen twice over for one break, with a download that never begins in between.
                let old = shared.downloads.iter().find(|(_, old)| {
                    let mut received = 0;
                    old.tab == tab
                        && old.url == url
                        && old.begun
                        && old.operation.BytesReceived(&mut received).is_ok()
                        && received == 0
                });
                let begun = old.is_some();
                let id = old.map(|(id, _)| *id).unwrap_or(shared.next_download + 1);
                shared.next_download = shared.next_download.max(id);
                shared.downloads.insert(id, Going { operation: download.clone(), tab, url, begun, stalled: None });
                id
            };
            report(&download, id, tab, &shared)?;
            let on_bytes = shared.clone();
            download.add_BytesReceivedChanged(
                &BytesReceivedChangedEventHandler::create(Box::new(move |download, _| {
                    download.map_or(Ok(()), |d| report(&d, id, tab, &on_bytes))
                })),
                &mut token,
            )?;
            let on_state = shared.clone();
            download.add_StateChanged(
                &StateChangedEventHandler::create(Box::new(move |download, _| {
                    download.map_or(Ok(()), |d| report(&d, id, tab, &on_state))
                })),
                &mut token,
            )
        }
    }));
    // SAFETY: as above.
    unsafe { core.add_DownloadStarting(&starting, &mut token) }
}

/// How a download stands, and whether it has been broken off and has nothing.
fn describe(d: &ICoreWebView2DownloadOperation, id: u64) -> Result<(Download, bool)> {
    let (mut path, mut url) = (PWSTR::null(), PWSTR::null());
    let (mut received, mut total) = (0, 0);
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
    let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
    let mut resumable = BOOL::default();
    // SAFETY: a live download on its own thread, writing to locals.
    unsafe {
        d.ResultFilePath(&mut path)?;
        d.Uri(&mut url)?;
        d.BytesReceived(&mut received)?;
        d.TotalBytesToReceive(&mut total)?;
        d.State(&mut state)?;
        d.InterruptReason(&mut reason)?;
        d.CanResume(&mut resumable)?;
    }
    let state = match state {
        COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS => DownloadState::Running,
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => DownloadState::Done,
        // The runtime calls a paused download interrupted.
        _ if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED => DownloadState::Paused,
        _ if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED => DownloadState::Cancelled,
        _ => DownloadState::Failed,
    };
    let broken = state == DownloadState::Running && received == 0 && reason != Default::default();
    let download = Download {
        id,
        path: PathBuf::from(take_pwstr(path)),
        url: take_pwstr(url),
        received: u64::try_from(received).unwrap_or(0),
        total: u64::try_from(total).ok().filter(|&n| n > 0),
        state,
        resumable: resumable.as_bool() && matches!(state, DownloadState::Paused | DownloadState::Failed),
    };
    Ok((download, broken))
}

/// Tells Auren how a download stands, and lets go of it once it has ended.
fn report(d: &ICoreWebView2DownloadOperation, id: u64, tab: Origin, shared: &Rc<RefCell<Shared>>) -> Result<()> {
    let (event, broken) = describe(d, id)?;
    // One that has begun again is spoken for by the new one.
    if shared.borrow().downloads.get(&id).is_none_or(|going| going.operation != *d) {
        return Ok(());
    }
    let begun = event.received > 0;
    let over = !event.resumable && !matches!(event.state, DownloadState::Running | DownloadState::Paused);
    let waker = shared.borrow().waker.clone().filter(|_| broken);
    if let Some(waker) = waker {
        // Looked at again then, in `poll`.
        std::thread::spawn(move || {
            std::thread::sleep(GIVES_UP + Duration::from_millis(100));
            waker();
        });
    }
    note(shared, |s| {
        if over {
            s.downloads.remove(&id);
        } else if let Some(going) = s.downloads.get_mut(&id) {
            going.begun |= begun;
            going.stalled = broken.then(Instant::now);
        }
        s.tell(tab, EngineEvent::Download(event));
    });
    Ok(())
}

fn create(
    environment: &ICoreWebView2Environment,
    parent: HWND,
    tab: Origin,
    private: bool,
    shared: &Rc<RefCell<Shared>>,
) -> Result<()> {
    let shared = shared.clone();
    let done = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |status, controller| {
        let result = status.and_then(|()| controller.ok_or_else(windows::core::Error::empty));
        note(&shared, |s| s.controllers.push((tab, result)));
        Ok(())
    }));
    // SAFETY: `parent` is a live window of this thread, and COM keeps the handler alive.
    unsafe {
        if private {
            // On a runtime too old for this the page fails, and never opens as an ordinary one.
            let environment = environment.cast::<ICoreWebView2Environment10>()?;
            let options = environment.CreateCoreWebView2ControllerOptions()?;
            options.SetIsInPrivateModeEnabled(true)?;
            return environment.CreateCoreWebView2CompositionControllerWithOptions(parent, &options, &done);
        }
        environment.cast::<ICoreWebView2Environment3>()?.CreateCoreWebView2CompositionController(parent, &done)
    }
}

/// How long the first page waits for Shield's rules, should they take unusually long.
const RULES: Duration = Duration::from_secs(2);
const HALTED: &str = "It was stopped before anything had come.";

const NOWHERE: &str = "This address can’t be opened. Check it for typing errors.";

/// Whether two addresses differ only after the `#`.
fn same_page(one: &str, other: &str) -> bool {
    let page = |url: &str| {
        let url = url.split('#').next().unwrap_or_default();
        let site = url.find("://").map_or(0, |at| at + 3);
        let end = url[site..].find(['/', '?']).map_or(url.len(), |at| site + at);
        let path = if end == url.len() { "/" } else { &url[end..] };
        format!("{}{path}", url[..end].to_lowercase())
    };
    page(one) == page(other)
}

/// Sends a page to an address. Returns whether the runtime took it.
fn go(ready: &Ready, url: &str, page: Origin, shared: &Rc<RefCell<Shared>>) -> bool {
    let core = &ready.core;
    // A jump within the page is no visit: the runtime says at most that the address changed.
    let within = url.contains('#') && ready.arrived.get() && source(core).is_ok_and(|here| same_page(&here, url));
    if within {
        let title = title(core).unwrap_or_default();
        // SAFETY: as below.
        let went = unsafe { core.Navigate(&HSTRING::from(url)) }.is_ok();
        note(shared, |s| {
            s.tell(page, EngineEvent::Committed(url.to_owned()));
            s.tell(page, EngineEvent::Title(title));
            s.tell(page, EngineEvent::Stopped);
        });
        return went;
    }
    shared.borrow_mut().leave(page);
    // SAFETY: a live view on its own thread; the URL outlives the call.
    let went = unsafe { core.Navigate(&HSTRING::from(url)) }.is_ok();
    if !went {
        shared.borrow_mut().awaited.remove(&page);
    }
    went
}

/// Locks a new page down to what a browser needs and connects its events.
fn prepare(
    composition: ICoreWebView2CompositionController,
    tab: Origin,
    shared: &Rc<RefCell<Shared>>,
) -> Result<Ready> {
    let controller: ICoreWebView2Controller = composition.cast()?;
    // SAFETY: everything here runs on the thread that owns these objects. Out-pointers are locals
    // that outlive each call, and COM holds the handlers for as long as it may call them.
    unsafe {
        let core = controller.CoreWebView2()?;
        let settings = core.Settings()?;
        // Pages get no bridge into Auren: no messages and no host objects.
        settings.SetIsWebMessageEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        // Auren keeps no passwords or form data yet, so the runtime must not either.
        if let Ok(settings) = settings.cast::<ICoreWebView2Settings4>() {
            settings.SetIsPasswordAutosaveEnabled(false)?;
            settings.SetIsGeneralAutofillEnabled(false)?;
        }

        let mut token = 0;
        let send = |event: fn() -> EngineEvent| {
            let shared = shared.clone();
            move || note(&shared, |s| s.tell(tab, event()))
        };

        // The visit under way, so that news of one it replaced is not taken for its own.
        let visit = Rc::new(Cell::new(0));
        // Whether the runtime shows a page, rather than the blank left by one that failed.
        let arrived = Rc::new(Cell::new(false));
        let here_now = arrived.clone();

        let started = send(|| EngineEvent::Started);
        let (begun, asked) = (visit.clone(), shared.clone());
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut url = PWSTR::null();
                args.Uri(&mut url)?;
                let url = take_pwstr(url);
                // Pages go only where Auren itself would. Other schemes could start programs.
                if url == "about:blank" || Location::from_url(&url).is_some_and(|l| l.is_web()) {
                    let mut id = 0;
                    args.NavigationId(&mut id)?;
                    begun.set(id);
                    let mut asked = asked.borrow_mut();
                    asked.stopped.remove(&tab);
                    asked.awaited.remove(&tab);
                    asked.files.remove(&tab);
                    asked.failed.remove(&tab);
                    drop(asked);
                    started();
                } else {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;

        let (events, here) = (shared.clone(), arrived.clone());
        // The last visit that got as far as showing something.
        let opened = Rc::new(Cell::new(0));
        let open = opened.clone();
        core.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |core, args| {
                let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
                let mut error = BOOL::default();
                args.IsErrorPage(&mut error)?;
                here.set(!error.as_bool());
                let mut id = 0;
                args.NavigationId(&mut id)?;
                open.set(id);
                if here.get() {
                    let event = EngineEvent::Committed(source(&core)?);
                    note(&events, |s| s.tell(tab, event));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |core, args| {
                let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
                let mut id = 0;
                args.NavigationId(&mut id)?;
                if id != visit.get() {
                    return Ok(());
                }
                let mut success = BOOL::default();
                args.IsSuccess(&mut success)?;
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                args.WebErrorStatus(&mut status)?;
                let mut http = 0;
                if let Ok(args) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                    args.HttpStatusCode(&mut http)?;
                }
                // A server's own error page is a page.
                let stopped = events.borrow_mut().stopped.remove(&tab);
                let well = success.as_bool() || http >= 400;
                if !well && events.borrow().files.contains(&tab) {
                    return no_visit(&core, tab, arrived.get(), &events);
                }
                let kept = arrived.get();
                let event = if well {
                    EngineEvent::Finished
                } else if stopped
                    || status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED
                    // It broke off midway, and what had come is on show.
                    || (arrived.get() && opened.get() == id)
                {
                    if kept { EngineEvent::Stopped } else { EngineEvent::Failed(HALTED.to_owned()) }
                } else {
                    events.borrow_mut().failed.insert(tab);
                    EngineEvent::Failed(explain(status).to_owned())
                };
                // After a visit that came to nothing the page from before is still there, and its
                // address with it.
                let shown = matches!(event, EngineEvent::Finished | EngineEvent::Stopped) && arrived.get();
                let shown = if shown { Some((source(&core)?, title(&core)?)) } else { None };
                note(&events, |s| {
                    if let Some((url, title)) = shown {
                        s.tell(tab, EngineEvent::Committed(url));
                        s.tell(tab, EngineEvent::Title(title));
                    }
                    s.tell(tab, event);
                });
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |core, args| {
                let (Some(core), Some(args)) = (core, args) else { return Ok(()) };
                let url = source(&core)?;
                let mut new = BOOL::default();
                args.IsNewDocument(&mut new)?;
                note(&events, |s| {
                    // Within the page after all, so no visit will begin.
                    if !new.as_bool() && s.awaited.remove(&tab) {
                        s.tell(tab, EngineEvent::Stopped);
                    }
                    s.tell(tab, EngineEvent::Url(url));
                });
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |core, _| {
                let Some(core) = core else { return Ok(()) };
                let title = title(&core)?;
                note(&events, |s| s.tell(tab, EngineEvent::Title(title)));
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |core, _| {
                let Some(core) = core else { return Ok(()) };
                let (mut back, mut forward) = (BOOL::default(), BOOL::default());
                core.CanGoBack(&mut back)?;
                core.CanGoForward(&mut forward)?;
                let event = EngineEvent::History { back: back.as_bool(), forward: forward.as_bool() };
                note(&events, |s| s.tell(tab, event));
                let events = events.clone();
                let list = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, answer| {
                    if let Some(event) = status.ok().and_then(|()| trail(&answer)) {
                        note(&events, |s| s.tell(tab, event));
                    }
                    Ok(())
                }));
                // Read in process. No debugging port is opened.
                core.CallDevToolsProtocolMethod(
                    windows::core::w!("Page.getNavigationHistory"),
                    windows::core::w!("{}"),
                    &list,
                )
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetHandled(true)?;
                let mut asked = BOOL::default();
                args.IsUserInitiated(&mut asked)?;
                // Windows nobody clicked for are pop-ups.
                if asked.as_bool() {
                    let mut url = PWSTR::null();
                    args.Uri(&mut url)?;
                    let url = take_pwstr(url);
                    let event = if input::shifted() { EngineEvent::Peek(url) } else { EngineEvent::OpenTab(url) };
                    note(&events, |s| s.tell(tab, event));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        let generation = shared.borrow().generation;
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
                args.ProcessFailedKind(&mut kind)?;
                // The runtime replaces its helper processes by itself, but not its main one.
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                    note(&events, |s| s.lost = Some(generation));
                } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    let event = EngineEvent::Failed("The page stopped working.".to_owned());
                    note(&events, |s| s.tell(tab, event));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP;
                args.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    return Ok(());
                }
                let mut key = 0;
                args.VirtualKey(&mut key)?;
                let command = if key == u32::from(VK_ESCAPE.0) && events.borrow().escape {
                    Some(Command::HideSidebar)
                } else {
                    keys::command(key)
                };
                if let Some(command) = command {
                    args.SetHandled(true)?;
                    note(&events, |s| s.tell(tab, EngineEvent::Shortcut(command)));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let focused = send(|| EngineEvent::Focused);
        let keyboard = shared.clone();
        controller.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                // Finding text, or a script in the page, must not take the keyboard mid-word.
                let (typing, window) = Some(keyboard.borrow()).map(|s| (s.typing, s.window)).unwrap_or_default();
                match window {
                    Some(window) if typing => input::focus_window(window),
                    _ => {
                        focused();
                        if let Some(window) = window {
                            input::remind(window);
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        composition.add_CursorChanged(
            &CursorChangedEventHandler::create(Box::new(move |_, _| {
                input::cursor_changed(tab.tab);
                Ok(())
            })),
            &mut token,
        )?;
        connect_extras(&core, tab, here_now.clone(), shared);
        connect_drags(&composition, shared).ok();
        Ok(Ready {
            controller,
            composition,
            lent: Rc::new(core.clone()),
            core,
            bound: Cell::new(0),
            bounds: Cell::new([0; 4]),
            sheet: None,
            guard: None,
            arrived: here_now,
        })
    }
}

fn explain(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => {
            "No site was found at this address. Check it for typing errors, and check your connection."
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "This PC isn’t connected to the internet.",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "The site took too long to answer.",
        // The runtime reports an unknown name as an aborted connection too.
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => {
            "The site couldn’t be reached. Check the address for typing errors, or try again later."
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
        | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => {
            "The site couldn’t prove who it is, so Auren didn’t open it."
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED => "The site redirected in a way that couldn’t be followed.",
        _ => "The page couldn’t be loaded.",
    }
}

#[cfg(test)]
mod tests {
    use super::same_page;

    #[test]
    fn only_what_follows_the_hash_may_differ() {
        assert!(same_page("https://a.example/", "https://A.example#here"));
        assert!(same_page("https://a.example/x?y=1#one", "https://a.example/x?y=1#two"));
        assert!(!same_page("https://a.example/x?y=1", "https://a.example/x?y=2#two"));
        assert!(!same_page("https://a.example/X", "https://a.example/x#a"));
        assert!(!same_page("https://a.example/", "http://a.example/#a"));
    }
}
