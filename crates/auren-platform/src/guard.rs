//! Puts Shield's answers into effect on a page: what it may load, and what of it is hidden.
//!
//! Nothing here opens a way from the page into Auren. Auren asks, by running scripts of its own, and what comes
//! back is only ever looked up or compared.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use auren_shield::{Kind, Reason, Shield, check_rule};
use auren_ui::{Pick, Stopped, Tally};
use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, Result, w};

/// Kinds of request that are asked about. Documents are those of frames: Shield never keeps anybody from
/// going somewhere, so the page's own is let through before it is looked at.
/// The engine never asks about web sockets, so they are not here.
const KINDS: [(COREWEBVIEW2_WEB_RESOURCE_CONTEXT, Kind); 11] = [
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, Kind::Frame),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT, Kind::Script),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, Kind::Image),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET, Kind::Style),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, Kind::Font),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, Kind::Media),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST, Kind::Fetch),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH, Kind::Fetch),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE, Kind::Fetch),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_TEXT_TRACK, Kind::Other),
    (COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER, Kind::Other),
];

/// The most hosts named for one page, and names of classes and ids kept for it.
const MOST_HOSTS: usize = 40;
const MOST_NAMES: usize = 20_000;
/// The most frames, and the most workers, whose addresses are kept for a page.
const MOST_ASKING: usize = 500;
/// How often one page may say it has something new before it is no longer listened to.
const MOST_GAPS: usize = 200;
const MOST_ROUNDS: u32 = 400;

type Asking = RefCell<HashMap<String, String>>;

/// Watches over one page.
pub struct Guard {
    core: ICoreWebView2,
    environment: ICoreWebView2Environment,
    shield: Shield,
    private: bool,
    /// Whether requests are being asked about. With Shield off the engine is not even told to ask.
    armed: Cell<bool>,
    /// The page being shown.
    place: RefCell<String>,
    /// Where the page itself is on its way to.
    going: RefCell<String>,
    /// Frames that were blocked as they set out and whose request is still to come.
    framed: RefCell<Vec<String>>,
    /// The addresses of what else asks for things: frames, by the engine's name for each, and workers, by session.
    frames: Asking,
    workers: Asking,
    /// Goes up with each page, so that answers about an earlier one are dropped.
    visit: Cell<u64>,
    tally: RefCell<Tally>,
    fresh: Cell<bool>,
    wake: Box<dyn Fn()>,
    /// The classes and ids the page has used so far.
    names: RefCell<(Vec<String>, Vec<String>)>,
    /// The style sheet now in the page.
    sheet: RefCell<String>,
    /// Frames and pictures that were blocked, as the page's own style sheet would name them. They leave no gap.
    gaps: RefCell<Vec<String>>,
    /// How many of them the style sheet names.
    closed: Cell<usize>,
    /// A selector being tried out.
    trial: RefCell<Option<String>>,
}

impl Guard {
    pub fn new(core: &ICoreWebView2, shield: Shield, private: bool, wake: impl Fn() + 'static) -> Result<Rc<Self>> {
        // SAFETY: a live page on its own thread, as in every call below.
        let environment = unsafe { core.cast::<ICoreWebView2_2>()?.Environment()? };
        let guard = Rc::new(Self {
            core: core.clone(),
            environment,
            shield,
            private,
            armed: Cell::new(false),
            place: RefCell::default(),
            going: RefCell::default(),
            framed: RefCell::default(),
            frames: Asking::default(),
            workers: Asking::default(),
            visit: Cell::new(0),
            tally: RefCell::default(),
            fresh: Cell::new(false),
            wake: Box::new(wake),
            names: RefCell::default(),
            sheet: RefCell::default(),
            gaps: RefCell::default(),
            closed: Cell::new(0),
            trial: RefCell::default(),
        });
        guard.connect()?;
        guard.arm();
        Ok(guard)
    }

    fn connect(self: &Rc<Self>) -> Result<()> {
        let mut token = 0;
        // The page keeps its handlers and the handlers must not keep the page.
        let weak = Rc::downgrade(self);
        let asked = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let (Some(guard), Some(args)) = (weak.upgrade(), args) else { return Ok(()) };
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            let mut url = PWSTR::null();
            // SAFETY: live arguments on their own thread, writing to locals.
            unsafe {
                args.ResourceContext(&mut context)?;
                args.Request()?.Uri(&mut url)?;
            }
            let url = take_pwstr(url);
            let Some(&(_, kind)) = KINDS.iter().find(|(known, _)| *known == context) else { return Ok(()) };
            let blocked = match kind {
                Kind::Frame => guard.blocks_frame(&url),
                _ => guard.blocks(&url, kind),
            };
            if blocked {
                // SAFETY: as above.
                unsafe {
                    let none = guard.environment.CreateWebResourceResponse(
                        None,
                        403,
                        w!("Blocked by Auren Shield"),
                        w!(""),
                    )?;
                    args.SetResponse(&none)?;
                }
            }
            Ok(())
        }));
        let weak = Rc::downgrade(self);
        let framed = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let (Some(guard), Some(args)) = (weak.upgrade(), args) else { return Ok(()) };
            let mut url = PWSTR::null();
            // SAFETY: as above.
            unsafe { args.Uri(&mut url)? };
            let url = take_pwstr(url);
            if guard.armed.get() && guard.blocks(&url, Kind::Frame) {
                // Its request may be on the way already, and is not to be counted again.
                let mut framed = guard.framed.borrow_mut();
                if framed.len() < MOST_HOSTS {
                    framed.push(bare(&url).to_owned());
                }
                // SAFETY: as above.
                unsafe { args.SetCancel(true)? };
            }
            Ok(())
        }));
        let weak = Rc::downgrade(self);
        let going = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let (Some(guard), Some(args)) = (weak.upgrade(), args) else { return Ok(()) };
            let mut url = PWSTR::null();
            // SAFETY: as above.
            unsafe { args.Uri(&mut url)? };
            *guard.going.borrow_mut() = take_pwstr(url);
            Ok(())
        }));
        self.hear(w!("Target.attachedToTarget"), |guard, _, event| guard.enter(event))?;
        // A frame can keep to itself where it is, so it does not have to say so with each request.
        self.hear(w!("Page.frameNavigated"), |guard, _, event| {
            let text = |path: &str| event.pointer(path).and_then(Value::as_str).unwrap_or_default();
            meet(&guard.frames, text("/frame/id"), text("/frame/url"));
        })?;
        self.hear(w!("Target.detachedFromTarget"), |guard, _, event| {
            if let Some(session) = event.get("sessionId").and_then(Value::as_str) {
                guard.workers.borrow_mut().remove(session);
            }
        })?;
        self.hear(w!("Fetch.requestPaused"), Self::paused)?;
        // SAFETY: as above. COM keeps the handlers.
        unsafe {
            self.core.add_NavigationStarting(&going, &mut token)?;
            self.core.add_WebResourceRequested(&asked, &mut token)?;
            self.core.add_FrameNavigationStarting(&framed, &mut token)
        }
    }

    // Frames of other sites run in processes of their own, and WebView2 says nothing of what those ask for. Nor does it
    // of service workers, which ask in place of the page. The engine's protocol does, one of them at a time, and
    // waits for an answer. What shared workers ask for is not to be had this way either.

    fn hear(self: &Rc<Self>, event: PCWSTR, then: impl Fn(&Self, &str, Value) + 'static) -> Result<()> {
        let weak = Rc::downgrade(self);
        let heard = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
            let (Some(guard), Some(args)) = (weak.upgrade(), args) else { return Ok(()) };
            let (mut told, mut session) = (PWSTR::null(), PWSTR::null());
            // SAFETY: live arguments on their own thread, writing to locals.
            unsafe {
                args.ParameterObjectAsJson(&mut told)?;
                args.cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>()?.SessionId(&mut session)?;
            }
            if let Ok(event) = serde_json::from_str(&take_pwstr(told)) {
                then(&guard, &take_pwstr(session), event);
            }
            Ok(())
        }));
        let mut token = 0;
        // SAFETY: a live page on its own thread. COM keeps the handler.
        unsafe {
            self.core.GetDevToolsProtocolEventReceiver(event)?.add_DevToolsProtocolEventReceived(&heard, &mut token)
        }
    }

    /// Has the engine say when a frame of another site or a worker appears in the page or in one of its frames.
    fn attend(&self, session: &str, on: bool) {
        let mut kinds = vec![json!({ "type": "iframe" }), json!({ "type": "service_worker" })];
        if !session.is_empty() {
            // Those of the page itself are asked about as it is. In a frame they would wait forever if left out.
            kinds.push(json!({ "type": "worker" }));
        }
        let order = json!({
            "autoAttach": on,
            // It waits until its requests are asked about, or the first ones would slip through.
            "waitForDebuggerOnStart": on,
            "flatten": true,
            "filter": kinds,
        });
        self.tell_frame(session, w!("Target.setAutoAttach"), order);
    }

    fn enter(&self, event: Value) {
        let text = |path: &str| event.pointer(path).and_then(Value::as_str);
        let Some(session) = text("/sessionId") else { return };
        if self.armed.get() {
            if text("/targetInfo/type") == Some("iframe") {
                // It has no address yet, and says when it gets one.
                self.tell_frame(session, w!("Page.enable"), json!({}));
            } else {
                meet(&self.workers, session, text("/targetInfo/url").unwrap_or_default());
            }
            self.tell_frame(session, w!("Fetch.enable"), json!({}));
            self.attend(session, true);
        }
        self.tell_frame(session, w!("Runtime.runIfWaitingForDebugger"), json!({}));
    }

    /// A frame of another site or a worker asks for something and waits for the answer.
    fn paused(&self, session: &str, event: Value) {
        let text = |path: &str| event.pointer(path).and_then(Value::as_str).unwrap_or_default();
        let kind = match text("/resourceType") {
            "Document" => Kind::Frame,
            "Script" => Kind::Script,
            "Image" => Kind::Image,
            "Stylesheet" => Kind::Style,
            "Font" => Kind::Font,
            "Media" => Kind::Media,
            "XHR" | "Fetch" | "EventSource" => Kind::Fetch,
            "Ping" => Kind::Ping,
            _ => Kind::Other,
        };
        let (url, frame) = (text("/request/url"), text("/frameId"));
        // A document is asked for by whoever holds the frame, and everything else by what is in it.
        let (frames, workers) = (self.frames.borrow(), self.workers.borrow());
        let known = workers.get(session).or_else(|| frames.get(frame).filter(|_| kind != Kind::Frame));
        let from = known.map_or_else(|| text("/request/headers/Referer"), String::as_str).to_owned();
        drop((frames, workers));
        let blocked = match kind {
            Kind::Frame if self.expected(url) => true,
            _ => self.blocks_from(url, Some(&from), kind),
        };
        let id = text("/requestId");
        if blocked && text("/request/headers/Accept") == "text/event-stream" {
            // It would try again every few seconds after a failure, but takes a refusal as the last word.
            let anyone = json!([{ "name": "Access-Control-Allow-Origin", "value": "*" }]);
            let order = json!({ "requestId": id, "responseCode": 403, "responseHeaders": anyone });
            self.tell_frame(session, w!("Fetch.fulfillRequest"), order);
        } else if blocked {
            let order = json!({ "requestId": id, "errorReason": "BlockedByClient" });
            self.tell_frame(session, w!("Fetch.failRequest"), order);
        } else {
            self.tell_frame(session, w!("Fetch.continueRequest"), json!({ "requestId": id }));
        }
    }

    /// Asks something of a frame, or of the page if the session is empty.
    fn tell_frame(&self, session: &str, method: PCWSTR, order: Value) {
        let Ok(core) = self.core.cast::<ICoreWebView2_11>() else { return };
        let ignore = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        let (session, order) = (HSTRING::from(session), HSTRING::from(order.to_string()));
        // SAFETY: a live page on its own thread; the strings outlive the call, and COM keeps the handler.
        unsafe { core.CallDevToolsProtocolMethodForSession(&session, method, &order, &ignore).ok() };
    }

    /// Has the engine ask about requests, or stop asking.
    fn arm(&self) {
        let wanted = !self.shield.filter().idle();
        if self.armed.replace(wanted) == wanted {
            return;
        }
        self.attend("", wanted);
        // An answer to WebResourceRequested does not hold a ping back, so pings are asked about this way.
        if wanted {
            let pings = json!({ "patterns": [{ "urlPattern": "*", "resourceType": "Ping" }] });
            self.tell_frame("", w!("Fetch.enable"), pings);
        } else {
            self.tell_frame("", w!("Fetch.disable"), json!({}));
        }
        let newer = self.core.cast::<ICoreWebView2_22>();
        for (context, _) in KINDS {
            // SAFETY: as above. The newer call also covers workers.
            unsafe {
                match (&newer, wanted) {
                    (Ok(core), true) => core.AddWebResourceRequestedFilterWithRequestSourceKinds(
                        w!("*"),
                        context,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    ),
                    (Ok(core), false) => core.RemoveWebResourceRequestedFilterWithRequestSourceKinds(
                        w!("*"),
                        context,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    ),
                    (Err(_), true) => self.core.AddWebResourceRequestedFilter(w!("*"), context),
                    (Err(_), false) => self.core.RemoveWebResourceRequestedFilter(w!("*"), context),
                }
                .ok();
            }
        }
    }

    /// Whether a document may not be loaded, which only one inside the page can be.
    fn blocks_frame(&self, url: &str) -> bool {
        let own = bare(url);
        if own == bare(&self.going.borrow()) || own == bare(&self.place.borrow()) {
            return false;
        }
        self.expected(url) || self.blocks(url, Kind::Frame)
    }

    /// Whether this is the request of a frame that was blocked, and counted, as it set out.
    fn expected(&self, url: &str) -> bool {
        let mut framed = self.framed.borrow_mut();
        let known = framed.iter().position(|known| known == bare(url));
        known.map(|place| framed.swap_remove(place)).is_some()
    }

    fn blocks(&self, url: &str, kind: Kind) -> bool {
        self.blocks_from(url, None, kind)
    }

    /// Whether to block what the page asks for, or a frame or worker in it, whose address may be unknown.
    fn blocks_from(&self, url: &str, from: Option<&str>, kind: Kind) -> bool {
        let filter = self.shield.filter();
        let place = self.place.borrow();
        let asker = from.filter(|from| !from.is_empty()).unwrap_or(&place);
        let Some(reason) = filter.check_within(url, asker, &place, kind) else { return false };
        drop(place);
        if from.is_none() && filter.parts().hiding {
            let tag = match kind {
                Kind::Frame => "iframe",
                Kind::Image => "img",
                _ => "",
            };
            // Addresses are often written without the scheme, so they are matched by how they end.
            let end = url.split_once("//").filter(|(_, end)| end.len() < 500 && !end.contains(['"', '\\', '\n']));
            let mut gaps = self.gaps.borrow_mut();
            if let Some((_, end)) = end.filter(|_| !tag.is_empty() && gaps.len() < MOST_GAPS) {
                gaps.push(format!("{tag}[src$=\"//{end}\"]"));
            }
        }
        if !self.private {
            self.shield.count(reason);
        }
        let mut tally = self.tally.borrow_mut();
        tally.blocked += 1;
        tally.trackers += u32::from(reason == Reason::Tracker);
        let host =
            url.split_once("://").map_or(url, |(_, rest)| rest).split(['/', '?', '#', ':']).next().unwrap_or_default();
        let known = tally.hosts.iter().position(|known| known.host == host && known.why == reason);
        match known {
            Some(place) => tally.hosts[place].times += 1,
            None if tally.hosts.len() < MOST_HOSTS => {
                tally.hosts.push(Stopped { host: host.to_owned(), why: reason, times: 1 })
            }
            None => {}
        }
        drop(tally);
        self.tell();
        true
    }

    fn tell(&self) {
        if !self.fresh.replace(true) {
            (self.wake)();
        }
    }

    /// What was blocked on this page, if that has changed since last asked.
    pub fn news(&self) -> Option<Tally> {
        self.fresh.take().then(|| {
            if self.gaps.borrow().len() > self.closed.replace(self.gaps.borrow().len()) {
                self.dress();
            }
            self.tally.borrow().clone()
        })
    }

    /// A page has arrived.
    pub fn arrive(self: &Rc<Self>, url: String) {
        self.visit.set(self.visit.get() + 1);
        *self.place.borrow_mut() = url;
        *self.tally.borrow_mut() = Tally::default();
        self.framed.borrow_mut().clear();
        self.frames.borrow_mut().clear();
        *self.names.borrow_mut() = Default::default();
        self.sheet.borrow_mut().clear();
        self.trial.take();
        self.gaps.borrow_mut().clear();
        self.closed.set(0);
        self.tell();
        if !self.hides() {
            return;
        }
        self.dress();
        self.attune();
    }

    fn hides(&self) -> bool {
        let filter = self.shield.filter();
        !filter.idle() && !filter.excepts(&self.place.borrow())
    }

    /// The rules have changed.
    pub fn renew(self: &Rc<Self>) {
        self.arm();
        if self.place.borrow().is_empty() {
            return;
        }
        self.dress();
        if self.hides() && self.names.borrow().0.is_empty() {
            self.attune();
        }
    }

    fn attune(self: &Rc<Self>) {
        let (weak, visit) = (Rc::downgrade(self), self.visit.get());
        self.world(move |world| {
            if let Some(guard) = weak.upgrade() {
                guard.listen(world, visit, 0);
            }
        });
    }

    /// Brings the page's style sheet up to date.
    fn dress(&self) {
        let filter = self.shield.filter();
        let place = self.place.borrow();
        let mut sheet = filter.sheet(&place);
        {
            let names = self.names.borrow();
            sheet += &filter.sheet_for(&place, &names.0, &names.1);
        }
        let gaps = self.gaps.borrow();
        if self.hides() && !gaps.is_empty() {
            sheet += &format!("{}{{display:none!important}}\n", gaps.join(","));
        }
        if let Some(trial) = &*self.trial.borrow() {
            sheet += &format!("{trial}{{display:none!important}}\n");
        }
        if *self.sheet.borrow() == sheet {
            return;
        }
        let script = format!("({DRESS})({})", Value::from(sheet.as_str()));
        *self.sheet.borrow_mut() = sheet;
        let ignore = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
        // SAFETY: as above. The script is Auren's own; the sheet reaches it as one string.
        unsafe { self.core.ExecuteScript(&HSTRING::from(script), &ignore).ok() };
    }

    /// Waits for the page to use classes and ids it has not used before.
    fn listen(self: &Rc<Self>, world: i64, visit: u64, round: u32) {
        if visit != self.visit.get() || round >= MOST_ROUNDS {
            return;
        }
        // A page that closes never answers, and the runtime does not let go of the question either.
        let weak = Rc::downgrade(self);
        self.evaluate(world, NAMES, move |answer| {
            // No answer means that the page is gone.
            let names = answer.and_then(|a| serde_json::from_value::<(Vec<String>, Vec<String>)>(a).ok());
            let (Some(guard), Some((classes, ids))) = (weak.upgrade(), names) else { return };
            if visit != guard.visit.get() {
                return;
            }
            {
                let mut names = guard.names.borrow_mut();
                let room = MOST_NAMES.saturating_sub(names.0.len() + names.1.len());
                names.0.extend(classes.into_iter().take(room));
                names.1.extend(ids.into_iter().take(room));
            }
            guard.dress();
            guard.listen(world, visit, round + 1);
        });
    }

    // Choosing something to hide.

    /// Has the person point at a part of the page. The answer names the part and says nothing of what is in it.
    pub fn pick(&self, told: impl Fn(Option<Pick>) + 'static) {
        let core = self.core.clone();
        self.world(move |world| {
            evaluate(&core, Some(world), PICK, move |answer| {
                let pick = answer.and_then(|answer| {
                    let selector = answer.get("selector")?.as_str()?.to_owned();
                    let count = answer.get("count")?.as_u64()? as usize;
                    // It goes into a rule and a style sheet, so it has to be a selector and only that.
                    check_rule(&format!("page.test##{selector}")).ok()?;
                    Some(Pick { selector, count })
                });
                told(pick);
            });
        });
    }

    pub fn cancel_pick(&self) {
        let core = self.core.clone();
        self.world(move |world| evaluate(&core, Some(world), "globalThis.aurenStop?.()", |_| {}));
    }

    /// Counts the parts of the page that are hidden. Nothing of them is read.
    pub fn count_hidden(&self, told: impl Fn(u32) + 'static) {
        let core = self.core.clone();
        self.world(move |world| {
            evaluate(&core, Some(world), HIDDEN, move |answer| {
                told(answer.and_then(|answer| answer.as_u64()).unwrap_or_default() as u32);
            });
        });
    }

    /// Hides something for as long as it is being considered.
    pub fn try_out(&self, selector: Option<&str>) {
        let sound = selector.filter(|s| check_rule(&format!("page.test##{s}")).is_ok());
        *self.trial.borrow_mut() = sound.map(str::to_owned);
        self.dress();
    }

    // Asking the page.

    /// Finds the world Auren's own scripts run in on this page. The page's scripts cannot see into it.
    fn world(&self, then: impl FnOnce(i64) + 'static) {
        let core = self.core.clone();
        call(&self.core, w!("Page.getFrameTree"), json!({}), move |answer| {
            let frame = answer.as_ref().and_then(|a| a.pointer("/frameTree/frame/id")).and_then(Value::as_str);
            let Some(frame) = frame else { return };
            let order = json!({ "frameId": frame, "worldName": "auren" });
            call(&core, w!("Page.createIsolatedWorld"), order, move |answer| {
                if let Some(id) = answer.and_then(|a| a.get("executionContextId")?.as_i64()) {
                    then(id);
                }
            });
        });
    }

    fn evaluate(&self, world: i64, script: &str, then: impl FnOnce(Option<Value>) + 'static) {
        evaluate(&self.core, Some(world), script, then);
    }
}

/// Notes the address of a frame or worker, for judging what it asks for. One without an address is left out.
fn meet(asking: &Asking, name: &str, url: &str) {
    let url = url.strip_prefix("blob:").unwrap_or(url);
    let mut asking = asking.borrow_mut();
    asking.remove(name);
    if url.starts_with("http") && asking.len() < MOST_ASKING {
        asking.insert(name.to_owned(), url.to_owned());
    }
}

/// An address without what stays in the browser.
fn bare(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

/// Runs a script and waits for what it promises.
fn evaluate(core: &ICoreWebView2, world: Option<i64>, script: &str, then: impl FnOnce(Option<Value>) + 'static) {
    let order = json!({
        "expression": script,
        "contextId": world,
        "awaitPromise": true,
        "returnByValue": true,
        "silent": true,
    });
    call(core, w!("Runtime.evaluate"), order, move |answer| {
        let answer = answer.filter(|a| a.get("exceptionDetails").is_none());
        then(answer.and_then(|a| a.pointer("/result/value").cloned()));
    });
}

/// Asks the engine itself. This stays in process: no debugging port is open.
fn call(core: &ICoreWebView2, method: PCWSTR, order: Value, then: impl FnOnce(Option<Value>) + 'static) {
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, answer| {
        then(status.ok().and_then(|()| serde_json::from_str(&answer).ok()));
        Ok(())
    }));
    // SAFETY: a live page on its own thread; the strings outlive the call, and COM keeps the handler.
    unsafe { core.CallDevToolsProtocolMethod(method, &HSTRING::from(order.to_string()), &done).ok() };
}

/// Puts a style sheet into the page in place of the one before. A sheet made this way is not held back by the
/// page's rules for styles, and is known by its first rule, so nothing has to be left lying about in the page.
const DRESS: &str = "(text) => {
  const mark = 'auren-shield';
  const ours = (sheet) => { try { return sheet.cssRules[0]?.selectorText === mark; } catch { return false; } };
  const all = [...document.adoptedStyleSheets];
  const old = all.find(ours);
  if (!text) {
    if (old) document.adoptedStyleSheets = all.filter((sheet) => sheet !== old);
    return;
  }
  const sheet = old ?? new CSSStyleSheet();
  sheet.replaceSync(mark + '{}\\n' + text);
  if (!old) document.adoptedStyleSheets = [...all, sheet];
}";

/// How many elements the sheet above fits. It gives up after a while on a page with very many.
const HIDDEN: &str = "(() => {
  const ours = (sheet) => { try { return sheet.cssRules[0]?.selectorText === 'auren-shield'; } catch { return false; } };
  const found = new Set(), end = performance.now() + 40;
  for (const rule of document.adoptedStyleSheets.find(ours)?.cssRules ?? []) {
    if (performance.now() > end) break;
    document.querySelectorAll(rule.selectorText).forEach((e) => found.add(e));
  }
  return found.size;
})()";

/// Answers with the classes and ids that are new, once there are any. Only their names are read.
const NAMES: &str = "(() => {
  if (!globalThis.aurenNames) {
    const seen = new Set();
    let fresh = [[], []], answer = null, timer = 0;
    const add = (name, kind) => {
      if (!name || name.length > 200 || seen.size > 20000 || seen.has(kind + name)) return;
      seen.add(kind + name);
      fresh[kind].push(name);
    };
    const look = (e) => {
      const id = e.getAttribute('id');
      if (id) add(id, 1);
      for (const name of e.classList) add(name, 0);
    };
    const all = (e) => {
      if (e.nodeType !== 1) return;
      look(e);
      e.querySelectorAll('[class], [id]').forEach(look);
    };
    const some = () => fresh[0].length || fresh[1].length;
    const send = () => {
      timer = 0;
      if (!answer || !some()) return;
      const [give, names] = [answer, fresh];
      [answer, fresh] = [null, [[], []]];
      give(names);
    };
    const soon = () => {
      if (!timer && some()) timer = setTimeout(send, document.readyState === 'complete' ? 400 : 60);
    };
    if (document.documentElement) all(document.documentElement);
    new MutationObserver((changes) => {
      for (const change of changes) {
        if (change.type === 'attributes') look(change.target);
        else change.addedNodes.forEach(all);
      }
      soon();
    }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'id'] });
    globalThis.aurenNames = () => new Promise((give) => { answer = give; soon(); });
  }
  return globalThis.aurenNames();
})()";

/// Lets the person point at an element, and answers with a selector for it and how many it fits. A sheet of glass
/// lies over the page meanwhile, so that no click reaches it. No text and no field's contents are read.
const PICK: &str = "(() => {
  globalThis.aurenStop?.();
  return new Promise((give) => {
    const host = document.createElement('div');
    host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;cursor:crosshair';
    const root = host.attachShadow({ mode: 'closed' });
    const box = document.createElement('div');
    box.style.cssText = 'position:fixed;pointer-events:none;border:2px solid #f0a35e;background:#f0a35e33;'
      + 'border-radius:4px;box-sizing:border-box;display:none';
    root.append(box);
    document.documentElement.append(host);
    let chosen = null;
    const under = (x, y) => document.elementsFromPoint(x, y)
      .find((e) => e !== host && e !== document.documentElement && e !== document.body) ?? null;
    const show = (e) => {
      chosen = e;
      if (!e) { box.style.display = 'none'; return; }
      const r = e.getBoundingClientRect();
      Object.assign(box.style, { display: 'block', left: r.x + 'px', top: r.y + 'px',
        width: r.width + 'px', height: r.height + 'px' });
    };
    const fits = (selector) => { try { return document.querySelectorAll(selector).length; } catch { return 0; } };
    const plain = (name) => name.length < 60 && !/[0-9]{5,}/.test(name);
    const step = (e) => {
      const tag = CSS.escape(e.localName);
      const names = [...e.classList].filter(plain).slice(0, 3).map((n) => '.' + CSS.escape(n)).join('');
      if (names) return tag + names;
      const alike = e.parentElement ? [...e.parentElement.children].filter((o) => o.localName === e.localName) : [e];
      return alike.length > 1 ? tag + ':nth-of-type(' + (alike.indexOf(e) + 1) + ')' : tag;
    };
    const name = (e) => {
      const id = e.getAttribute('id');
      if (id && plain(id) && fits('#' + CSS.escape(id)) === 1) return '#' + CSS.escape(id);
      let selector = step(e);
      for (let up = e.parentElement, n = 0; up && up !== document.body && n < 5 && fits(selector) > 1; n++) {
        const above = up.getAttribute('id');
        if (above && plain(above)) { selector = '#' + CSS.escape(above) + ' ' + selector; break; }
        selector = step(up) + ' > ' + selector;
        up = up.parentElement;
      }
      return selector;
    };
    const stop = (answer) => {
      removeEventListener('keydown', key, true);
      host.remove();
      delete globalThis.aurenStop;
      give(answer);
    };
    const key = (e) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopImmediatePropagation();
      stop(null);
    };
    host.addEventListener('pointermove', (e) => show(under(e.clientX, e.clientY)));
    host.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      show(under(e.clientX, e.clientY));
      if (!chosen) return;
      const selector = name(chosen);
      stop({ selector, count: fits(selector) });
    });
    host.addEventListener('contextmenu', (e) => { e.preventDefault(); stop(null); });
    addEventListener('keydown', key, true);
    globalThis.aurenStop = () => stop(null);
  });
})()";
