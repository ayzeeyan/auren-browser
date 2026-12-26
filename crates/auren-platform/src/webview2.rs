use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use auren_core::{Location, TabId};
use auren_ui::Placed;
use auren_ui::{Engine, EngineEvent};
use rune::{NativeView, Waker};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::DirectComposition::IDCompositionDevice;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, GW_OWNER, GetWindow, IsWindowVisible};
use windows::core::{BOOL, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result};

use crate::input::{self, Target};
use crate::keys;

pub struct WebView2 {
    data: PathBuf,
    version: String,
    runtime: Runtime,
    tabs: HashMap<TabId, Page>,
    shared: Rc<RefCell<Shared>>,
}

enum Runtime {
    /// Not started: the browser processes cost nothing until a page needs them.
    Idle,
    Starting,
    Ready(ICoreWebView2Environment),
    Failed(String),
}

struct Page {
    slot: NativeView,
    view: View,
    /// Where to go once there is a view.
    pending: Option<String>,
    zoom: f64,
    visible: bool,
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
    /// Which of the slot's surfaces the page draws into. Rune makes a new one if the GPU is reset.
    bound: Cell<u64>,
    bounds: Cell<[i32; 4]>,
}

/// What callbacks may touch. They run on the interface thread, from its message loop, so they only
/// leave notes here and wake Auren to read them.
#[derive(Default)]
struct Shared {
    events: VecDeque<(TabId, EngineEvent)>,
    environment: Option<Result<ICoreWebView2Environment>>,
    controllers: Vec<(TabId, Result<ICoreWebView2CompositionController>)>,
    waker: Option<Waker>,
    window: Option<HWND>,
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
    pub fn new(data: &Path) -> Option<Self> {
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
            shared: Rc::default(),
        })
    }

    fn page(&self, tab: TabId) -> Option<(&ICoreWebView2Controller, &ICoreWebView2)> {
        match &self.tabs.get(&tab)?.view {
            View::Ready(ready) => Some((&ready.controller, &ready.core)),
            _ => None,
        }
    }

    /// Moves everything that is waiting one step on.
    fn advance(&mut self) {
        let (environment, controllers) = {
            let mut shared = self.shared.borrow_mut();
            (shared.environment.take(), std::mem::take(&mut shared.controllers))
        };
        match environment {
            Some(Ok(environment)) => self.runtime = Runtime::Ready(environment),
            Some(Err(error)) => self.runtime = Runtime::Failed(error.message()),
            None => {}
        }
        for (tab, controller) in controllers {
            self.adopt(tab, controller);
        }
        if matches!(self.runtime, Runtime::Idle) && !self.tabs.is_empty() {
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
                    page.view = View::Creating;
                    if let Err(error) = create(environment, parent, tab, &self.shared) {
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

    fn fail(&mut self, tab: TabId, reason: &str) {
        if let Some(page) = self.tabs.get_mut(&tab) {
            page.view = View::None;
            page.pending = None;
        }
        let text = format!("The web engine couldn’t start. {reason}");
        self.shared.borrow_mut().events.push_back((tab, EngineEvent::Failed(text)));
    }

    fn start(&self) -> Result<()> {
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
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &data,
                None::<&ICoreWebView2EnvironmentOptions>,
                &done,
            )
        }
    }

    /// Takes in a controller the runtime has finished making.
    fn adopt(&mut self, tab: TabId, made: Result<ICoreWebView2CompositionController>) {
        let ready = made.and_then(|composition| prepare(composition, tab, &self.shared));
        let ready = match ready {
            Ok(ready) => ready,
            Err(error) => return self.fail(tab, &error.message()),
        };
        let Some(page) = self.tabs.get_mut(&tab) else {
            // Its tab closed while it was being made.
            return ready.close();
        };
        // SAFETY: live objects on their own thread; the URL outlives the call.
        unsafe {
            ready.controller.SetZoomFactor(page.zoom).ok();
            ready.controller.SetIsVisible(page.visible).ok();
            if let Some(url) = page.pending.take() {
                ready.core.Navigate(&HSTRING::from(url)).ok();
            }
        }
        page.view = View::Ready(ready);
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
        self.shared.borrow_mut().waker = Some(waker);
    }

    fn navigate(&mut self, tab: TabId, slot: &NativeView, url: &str) {
        let page = self.tabs.entry(tab).or_insert_with(|| Page {
            slot: slot.clone(),
            view: View::None,
            pending: None,
            zoom: 1.0,
            visible: true,
        });
        if let View::Ready(Ready { core, .. }) = &page.view {
            // SAFETY: a live view on its own thread; the URL outlives the call.
            unsafe { core.Navigate(&HSTRING::from(url)).ok() };
        } else {
            page.pending = Some(url.to_owned());
        }
    }

    fn close(&mut self, tab: TabId) {
        if let Some(Page { view: View::Ready(ready), .. }) = self.tabs.remove(&tab) {
            ready.close();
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
            // SAFETY: a live view on its own thread.
            unsafe { core.Stop().ok() };
        }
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
        if let Some((controller, _)) = self.page(tab) {
            // SAFETY: a live controller on its own thread.
            unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC).ok() };
        }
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
        let window = self.shared.borrow().window;
        if let Some(window) = window {
            input::focus_window(window);
        }
    }

    fn place(&self, pages: &[Placed]) {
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
            if !ready.bind(&page.slot) {
                // The surface arrives with the next frame or so.
                note(&self.shared, |_| {});
            }
            let (shared, tab) = (self.shared.clone(), placed.tab);
            targets.push(Target {
                tab,
                rect,
                live: placed.live,
                page: ready.composition.clone(),
                pressed: Rc::new(move || note(&shared, |s| s.events.push_back((tab, EngineEvent::Focused)))),
            });
        }
        input::set_targets(targets);
    }

    fn poll(&mut self) -> Vec<(TabId, EngineEvent)> {
        self.advance();
        let events = std::mem::take(&mut self.shared.borrow_mut().events);
        events.into_iter().filter(|(tab, _)| self.tabs.contains_key(tab)).collect()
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

fn create(
    environment: &ICoreWebView2Environment,
    parent: HWND,
    tab: TabId,
    shared: &Rc<RefCell<Shared>>,
) -> Result<()> {
    let shared = shared.clone();
    let done = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(move |status, controller| {
        let result = status.and_then(|()| controller.ok_or_else(windows::core::Error::empty));
        note(&shared, |s| s.controllers.push((tab, result)));
        Ok(())
    }));
    // SAFETY: `parent` is a live window of this thread, and COM keeps the handler alive.
    unsafe { environment.cast::<ICoreWebView2Environment3>()?.CreateCoreWebView2CompositionController(parent, &done) }
}

/// Locks a new page down to what a browser needs and connects its events.
fn prepare(composition: ICoreWebView2CompositionController, tab: TabId, shared: &Rc<RefCell<Shared>>) -> Result<Ready> {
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
            move || note(&shared, |s| s.events.push_back((tab, event())))
        };

        let started = send(|| EngineEvent::Started);
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut url = PWSTR::null();
                args.Uri(&mut url)?;
                let url = take_pwstr(url);
                // Pages go only where Auren itself would. Other schemes could start programs.
                if url == "about:blank" || Location::from_url(&url).is_some_and(|l| l.is_web()) {
                    started();
                } else {
                    args.SetCancel(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut success = BOOL::default();
                args.IsSuccess(&mut success)?;
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                args.WebErrorStatus(&mut status)?;
                let mut http = 0;
                if let Ok(args) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                    args.HttpStatusCode(&mut http)?;
                }
                // A server's own error page is a page.
                let event = if success.as_bool() || http >= 400 {
                    EngineEvent::Finished
                } else if status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    EngineEvent::Stopped
                } else {
                    EngineEvent::Failed(explain(status).to_owned())
                };
                note(&events, |s| s.events.push_back((tab, event)));
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |core, _| {
                let Some(core) = core else { return Ok(()) };
                let mut url = PWSTR::null();
                core.Source(&mut url)?;
                let url = take_pwstr(url);
                note(&events, |s| s.events.push_back((tab, EngineEvent::Url(url))));
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |core, _| {
                let Some(core) = core else { return Ok(()) };
                let mut title = PWSTR::null();
                core.DocumentTitle(&mut title)?;
                let title = take_pwstr(title);
                note(&events, |s| s.events.push_back((tab, EngineEvent::Title(title))));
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
                note(&events, |s| s.events.push_back((tab, event)));
                Ok(())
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
                    note(&events, |s| s.events.push_back((tab, EngineEvent::OpenTab(url))));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let events = shared.clone();
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
                args.ProcessFailedKind(&mut kind)?;
                // The runtime replaces its helper processes by itself.
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                    || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                {
                    let event = EngineEvent::Failed("The page stopped working.".to_owned());
                    note(&events, |s| s.events.push_back((tab, event)));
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
                if let Some(command) = keys::command(key) {
                    args.SetHandled(true)?;
                    note(&events, |s| s.events.push_back((tab, EngineEvent::Shortcut(command))));
                }
                Ok(())
            })),
            &mut token,
        )?;

        let focused = send(|| EngineEvent::Focused);
        controller.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                focused();
                Ok(())
            })),
            &mut token,
        )?;
        composition.add_CursorChanged(
            &CursorChangedEventHandler::create(Box::new(move |_, _| {
                input::cursor_changed(tab);
                Ok(())
            })),
            &mut token,
        )?;
        Ok(Ready { controller, composition, core, bound: Cell::new(0), bounds: Cell::new([0; 4]) })
    }
}

fn explain(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
    match status {
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => {
            "No site was found at this address. Check it for typing errors, and check your connection."
        }
        COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "This PC isn’t connected to the internet.",
        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "The site took too long to answer.",
        COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
        | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
        | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "The site refused or dropped the connection.",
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
