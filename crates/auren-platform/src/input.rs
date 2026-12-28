//! Mouse input for pages drawn by composition.
//!
//! Such a page is a picture under Auren's canvas, not a window, so Windows sends its mouse input
//! to Auren's window. This takes the part meant for a page and hands it over; everything else, and
//! everything while a menu is open, goes on to Rune untouched.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use auren_core::TabId;
use auren_ui::{Direction, EngineEvent};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOUSE_EVENT_KIND, COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    ICoreWebView2CompositionController, ICoreWebView2Controller,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_LBUTTON,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DM_POINTERHITTEST, GetCursorPos, GetForegroundWindow, HCURSOR, HTCLIENT, HTTOP, PostMessageW, SetCursor,
    WM_CAPTURECHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_MOVE, WM_NCDESTROY, WM_NCMOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_XBUTTONDBLCLK,
    WM_XBUTTONDOWN, WM_XBUTTONUP, WindowFromPoint,
};
use windows::core::Interface;

/// A page on screen, in client pixels.
#[derive(Clone)]
pub struct Target {
    pub tab: TabId,
    pub rect: [i32; 4],
    /// False while something of Auren's covers the page.
    pub live: bool,
    /// Parts under something of Auren's, such as the find bar.
    pub covered: Vec<[i32; 4]>,
    /// Parts where a pointer passing by is Auren's, though presses are the page's.
    pub watched: Vec<[i32; 4]>,
    /// Whether a sliver at the left is left to a handle beside the page.
    pub grip: bool,
    pub page: ICoreWebView2CompositionController,
    /// Told when the page is pressed.
    pub pressed: std::rc::Rc<dyn Fn()>,
    /// Told how a drag with the right button goes.
    pub tell: std::rc::Rc<dyn Fn(EngineEvent)>,
}

/// The right button is down over a page, which is not told until it is known to be a plain click.
struct Drag {
    target: Target,
    from: POINT,
    keys: usize,
    moved: bool,
}

/// How far, in pixels at 100%, the pointer may stray in a click, and has to go to mean something.
const STRAY: f32 = 10.0;
const MEANT: f32 = 48.0;

#[derive(Default)]
struct Mouse {
    targets: Vec<Target>,
    /// The page the pointer is over.
    over: Option<Target>,
    /// The page holding the mouse from a press until every button is up.
    held: Option<Target>,
    /// A press landed on a watched part, which then stays the page's until the pointer has left it.
    pressed_watched: bool,
    /// The page told that the pointer lies on the window's upper rim.
    rim: Option<Target>,
    gestures: bool,
    drag: Option<Drag>,
    /// The page a button went down on that is not up again. A page that starts to drag something keeps the end of it to
    /// itself, so until the pointer comes back without a button this is where it comes from.
    pressed: Option<TabId>,
    /// When a page was last pressed with Shift down and Ctrl up.
    shifted: Option<Instant>,
}

thread_local! {
    static MOUSE: RefCell<Mouse> = RefCell::default();
}

/// Missing from the bindings next to its siblings.
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_NCMOUSELEAVE: u32 = 0x02A2;
/// Room at a page's left edge left to a resize handle beside it, in pixels.
const EDGE: i32 = 6;
const BUTTONS: usize = 0x01 | 0x02 | 0x10 | 0x20 | 0x40;

/// Starts routing a window's input. Harmless to repeat.
pub fn attach(window: HWND) {
    // SAFETY: `window` belongs to this thread, and `route` removes itself when it is destroyed.
    unsafe {
        let _ = SetWindowSubclass(window, Some(route), 1, 0);
    }
}

pub fn set_targets(targets: Vec<Target>) {
    let left = MOUSE.with_borrow_mut(|mouse| {
        let gone =
            |held: &Option<Target>| held.as_ref().is_some_and(|h| !targets.iter().any(|t| t.tab == h.tab && t.live));
        if gone(&mouse.held) {
            mouse.held = None;
        }
        let left = if gone(&mouse.over) { mouse.over.take() } else { None };
        mouse.targets = targets;
        left
    });
    if let Some(target) = left {
        leave(&target);
    }
}

pub fn set_gestures(on: bool) {
    MOUSE.with_borrow_mut(|mouse| mouse.gestures = on);
}

/// Follows a drag with the right button. Returns whether the message was part of one.
fn drag(window: HWND, message: u32, w: WPARAM, point: POINT) -> bool {
    // SAFETY: `window` is a live window of this thread.
    let scale = unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    let far = |from: POINT| ((point.x - from.x) as f32, (point.y - from.y) as f32);
    let place = |p: POINT| [p.x as f32, p.y as f32];
    if message == WM_RBUTTONDOWN {
        let free = MOUSE.with_borrow(|mouse| mouse.gestures && mouse.held.is_none() && mouse.drag.is_none());
        let Some(target) = target_at(point).filter(|_| free && w.0 & BUTTONS == 0x02) else { return false };
        // SAFETY: as above.
        unsafe { SetCapture(window) };
        let drag = Drag { target, from: point, keys: w.0, moved: false };
        MOUSE.with_borrow_mut(|mouse| mouse.drag = Some(drag));
        return true;
    }
    if MOUSE.with_borrow(|mouse| mouse.drag.is_none()) {
        return false;
    }
    match message {
        WM_MOUSEMOVE => {
            let told = MOUSE.with_borrow_mut(|mouse| {
                let drag = mouse.drag.as_mut()?;
                let (dx, dy) = far(drag.from);
                drag.moved |= dx.hypot(dy) > STRAY * scale;
                drag.moved.then(|| (drag.target.tell.clone(), drag.from))
            });
            if let Some((tell, from)) = told {
                tell(EngineEvent::Dragging(Some((place(from), place(point)))));
            }
        }
        WM_RBUTTONUP => {
            let Some(drag) = MOUSE.with_borrow_mut(|mouse| mouse.drag.take()) else { return true };
            // SAFETY: releases the capture taken on the press.
            unsafe {
                let _ = ReleaseCapture();
            }
            if drag.moved {
                (drag.target.tell)(EngineEvent::Dragging(None));
                let (dx, dy) = far(drag.from);
                if let Some(direction) = Direction::of(dx, dy, MEANT * scale) {
                    (drag.target.tell)(EngineEvent::Gesture(direction));
                }
            } else {
                // A plain click after all, so the page gets it whole.
                (drag.target.pressed)();
                focus_page(&drag.target);
                send(&drag.target, WM_RBUTTONDOWN, drag.keys, 0, drag.from);
                send(&drag.target, WM_RBUTTONUP, w.0, 0, drag.from);
            }
        }
        // Any other button calls it off.
        _ => cancel_drag(),
    }
    true
}

fn cancel_drag() {
    if let Some(drag) = MOUSE.with_borrow_mut(|mouse| mouse.drag.take()) {
        (drag.target.tell)(EngineEvent::Dragging(None));
    }
}

fn focus_page(target: &Target) {
    if let Ok(controller) = target.page.cast::<ICoreWebView2Controller>() {
        // SAFETY: a live controller on its own thread.
        unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC).ok() };
    }
}

/// The page changed its cursor; shows it if the pointer is there.
pub fn cursor_changed(tab: TabId) {
    let over = MOUSE.with_borrow(|mouse| mouse.over.clone().filter(|t| t.tab == tab));
    if let Some(target) = over {
        show_cursor(&target);
    }
}

fn show_cursor(target: &Target) -> bool {
    let mut cursor = HCURSOR::default();
    // SAFETY: a live controller on its own thread, writing to a local.
    unsafe {
        let known = target.page.Cursor(&mut cursor).is_ok();
        if known {
            SetCursor(Some(cursor));
        }
        known
    }
}

fn leave(target: &Target) {
    send(target, COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE.0 as u32, 0, 0, POINT::default());
}

fn send(target: &Target, message: u32, keys: usize, data: u32, at: POINT) {
    let at = POINT { x: at.x - target.rect[0], y: at.y - target.rect[1] };
    // SAFETY: a live controller on its own thread. The event kinds are the window messages' own
    // numbers, and the key flags are the messages' too.
    unsafe {
        target
            .page
            .SendMouseInput(
                COREWEBVIEW2_MOUSE_EVENT_KIND(message as i32),
                COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS((keys & 0xFFFF) as i32),
                data,
                at,
            )
            .ok();
    }
}

fn at(l: LPARAM) -> POINT {
    POINT { x: i32::from(l.0 as i16), y: i32::from((l.0 >> 16) as i16) }
}

fn within(r: &[i32; 4], point: POINT) -> bool {
    (r[0]..r[0] + r[2]).contains(&point.x) && (r[1]..r[1] + r[3]).contains(&point.y)
}

pub fn target_at(point: POINT) -> Option<Target> {
    MOUSE.with_borrow(|mouse| {
        let hit = |t: &&Target| {
            let [x, y, w, h] = t.rect;
            let grip = if t.grip { EDGE } else { 0 };
            t.live && within(&[x + grip, y, w - grip, h], point) && !t.covered.iter().any(|r| within(r, point))
        };
        mouse.targets.iter().find(hit).cloned()
    })
}

/// Whether something of Auren's waits at a point over a page.
pub fn waits_at(target: &Target, point: POINT) -> bool {
    target.watched.iter().any(|r| within(r, point))
}

/// Whether a pointer passing here is Auren's to notice. Only in the window being used, so the edge
/// does nothing while another program's pointer crosses it.
fn watched(window: HWND, target: &Target, point: POINT) -> bool {
    let inside = waits_at(target, point);
    let spent = MOUSE.with_borrow_mut(|mouse| {
        mouse.pressed_watched &= inside;
        mouse.pressed_watched
    });
    // SAFETY: takes nothing and reads only which window is in front.
    inside && !spent && unsafe { GetForegroundWindow() } == window
}

fn screen_point(window: HWND, l: LPARAM) -> POINT {
    let mut point = at(l);
    // SAFETY: `window` is live, and `point` is a local.
    unsafe {
        let _ = ScreenToClient(window, &mut point);
    }
    point
}

/// Notes that the pointer has come to a watched part of the window's rim, or is no longer there.
fn brush(window: HWND, point: Option<POINT>) {
    let there = point.and_then(|point| {
        let inside = |t: &&Target| t.live && t.watched.iter().any(|r| within(r, point));
        MOUSE.with_borrow(|mouse| mouse.targets.iter().find(inside).cloned())
    });
    // SAFETY: takes nothing and reads only which window is in front.
    let there = there.filter(|_| unsafe { GetForegroundWindow() } == window);
    let on = there.is_some();
    let before = MOUSE.with_borrow_mut(|mouse| std::mem::replace(&mut mouse.rim, there.clone()));
    if before.is_some() == on {
        return;
    }
    if let Some(target) = there.or(before) {
        (target.tell)(EngineEvent::Rim(on));
    }
    if on {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE | TME_NONCLIENT,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        // SAFETY: a live window of this thread and a local that outlives the call.
        unsafe { TrackMouseEvent(&mut track).ok() };
    }
}

extern "system" fn route(window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if handle(window, message, w, l) {
        return LRESULT(if message == WM_SETCURSOR { 1 } else { 0 });
    }
    // SAFETY: passes on the arguments this procedure was called with.
    unsafe { DefSubclassProc(window, message, w, l) }
}

/// Whether the message was a page's.
fn handle(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
    match message {
        WM_MOUSEMOVE | WM_LBUTTONDOWN..=WM_MBUTTONDOWN_LAST | WM_XBUTTONDOWN..=WM_XBUTTONDBLCLK => {
            brush(window, None);
            drag(window, message, w, at(l)) || button_or_move(window, message, w, at(l))
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let mut point = at(l);
            // SAFETY: `window` is live, and `point` is a local.
            unsafe {
                let _ = ScreenToClient(window, &mut point);
            }
            let Some(target) = target_at(point) else { return false };
            let delta = i32::from((w.0 >> 16) as i16);
            send(&target, message, w.0, delta as u32, point);
            true
        }
        // The window's upper rim is Windows', for changing its size. What is called out from there has to
        // hear of the pointer all the same.
        WM_NCMOUSEMOVE => {
            brush(window, (w.0 as u32 == HTTOP).then(|| screen_point(window, l)));
            false
        }
        WM_NCMOUSELEAVE => {
            brush(window, None);
            false
        }
        // Rune would claim a touchpad scroll for itself. Declined, it arrives as wheel messages.
        DM_POINTERHITTEST => pointer_target(window).is_some(),
        WM_MOUSELEAVE => {
            if let Some(target) = MOUSE.with_borrow_mut(|mouse| mouse.over.take()) {
                leave(&target);
            }
            false
        }
        WM_CAPTURECHANGED => {
            cancel_drag();
            MOUSE.with_borrow_mut(|mouse| mouse.held = None);
            false
        }
        WM_SETCURSOR if (l.0 as u32 & 0xFFFF) == HTCLIENT => {
            let over = MOUSE.with_borrow(|mouse| mouse.over.clone());
            over.is_some_and(|target| show_cursor(&target))
        }
        WM_MOVE => {
            let pages = MOUSE.with_borrow(|mouse| mouse.targets.clone());
            for target in pages {
                if let Ok(controller) = target.page.cast::<ICoreWebView2Controller>() {
                    // SAFETY: a live controller on its own thread.
                    unsafe { controller.NotifyParentWindowPositionChanged().ok() };
                }
            }
            false
        }
        WM_NCDESTROY => {
            MOUSE.with_borrow_mut(|mouse| *mouse = Mouse::default());
            // SAFETY: removes exactly what `attach` installed on this window.
            unsafe {
                let _ = RemoveWindowSubclass(window, Some(route), 1);
            }
            false
        }
        _ => false,
    }
}

/// The last of the left, right and middle button messages, which are contiguous.
const WM_MBUTTONDOWN_LAST: u32 = WM_MBUTTONUP + 1;

fn pointer_target(window: HWND) -> Option<Target> {
    let mut point = POINT::default();
    // SAFETY: `window` is live, and `point` is a local.
    unsafe {
        GetCursorPos(&mut point).ok()?;
        ScreenToClient(window, &mut point).ok().ok()?;
    }
    target_at(point)
}

fn button_or_move(window: HWND, message: u32, w: WPARAM, point: POINT) -> bool {
    let held = MOUSE.with_borrow(|mouse| mouse.held.clone());
    let is_up = matches!(message, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP);
    if w.0 & BUTTONS == 0 {
        MOUSE.with_borrow_mut(|mouse| mouse.pressed = None);
    }
    // A drag that began on Auren's own controls stays theirs wherever it goes.
    let elsewhere = held.is_none() && (is_up || (message == WM_MOUSEMOVE && w.0 & BUTTONS != 0));
    let target = held.clone().or_else(|| if elsewhere { None } else { target_at(point) });
    let passing = message == WM_MOUSEMOVE && held.is_none();
    let target = target.filter(|target| !(passing && watched(window, target, point)));

    let left = MOUSE.with_borrow_mut(|mouse| {
        let same = mouse.over.as_ref().map(|t| t.tab) == target.as_ref().map(|t| t.tab);
        if same { None } else { Some(std::mem::replace(&mut mouse.over, target.clone())) }
    });
    if let Some(previous) = left {
        match previous {
            Some(previous) => leave(&previous),
            // Lets Rune drop its hover, since it will not see the pointer go.
            // SAFETY: a message this window gets anyway, to the procedures below this one.
            None => unsafe {
                DefSubclassProc(window, WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
            },
        }
    }
    let Some(target) = target else {
        if !is_up && message != WM_MOUSEMOVE {
            // A press on Auren's own controls takes the keyboard back from the page.
            focus_window(window);
        }
        return false;
    };
    let is_down = !is_up && message != WM_MOUSEMOVE;
    if is_down {
        if held.is_none() {
            // SAFETY: `window` is a live window of this thread.
            unsafe { SetCapture(window) };
            MOUSE.with_borrow_mut(|mouse| {
                mouse.held = Some(target.clone());
                mouse.pressed_watched = target.watched.iter().any(|r| within(r, point));
            });
        }
        const SHIFT: usize = 0x04;
        const CONTROL: usize = 0x08;
        let shifted = message == WM_LBUTTONDOWN && w.0 & (SHIFT | CONTROL) == SHIFT;
        MOUSE.with_borrow_mut(|mouse| {
            mouse.shifted = shifted.then(Instant::now);
            mouse.pressed = Some(target.tab);
        });
        (target.pressed)();
        focus_page(&target);
    }
    let data = if (WM_XBUTTONDOWN..=WM_XBUTTONDBLCLK).contains(&message) { (w.0 >> 16) as u32 & 0xFFFF } else { 0 };
    send(&target, message, w.0, data, point);
    if is_up && w.0 & BUTTONS == 0 {
        MOUSE.with_borrow_mut(|mouse| mouse.held = None);
        // SAFETY: releases the capture taken on the press.
        unsafe {
            let _ = ReleaseCapture();
        }
    }
    true
}

/// The page that something being dragged comes from, if it is one of Auren's.
pub fn pressed() -> Option<TabId> {
    MOUSE.with_borrow(|mouse| mouse.pressed)
}

/// Whether a link that asks for a window now was pressed with Shift.
pub fn shifted() -> bool {
    MOUSE.with_borrow(|mouse| mouse.shifted.is_some_and(|at| at.elapsed() < Duration::from_millis(1500)))
}

/// Tells Rune once more where the pointer is. It lets go of what lies under the pointer when the window loses the
/// keyboard to a page, and then waits for a move, which a hand at rest never makes.
pub fn remind(window: HWND) {
    let mut point = POINT::default();
    // SAFETY: `window` is a live window of this thread, and `point` is a local.
    let here = unsafe {
        GetCursorPos(&mut point).is_ok()
            && WindowFromPoint(point) == window
            && ScreenToClient(window, &mut point).as_bool()
    };
    // SAFETY: takes a constant and reads this thread's own state.
    let pressed = unsafe { GetKeyState(i32::from(VK_LBUTTON.0)) } < 0;
    if here && !pressed && target_at(point).is_none() {
        // A move to where it was last is taken for none, so it goes one pixel aside first.
        for x in [point.x ^ 1, point.x] {
            let at = LPARAM(((point.y << 16) | (x & 0xFFFF)) as isize);
            // SAFETY: posts a message this window gets anyway.
            unsafe { PostMessageW(Some(window), WM_MOUSEMOVE, WPARAM(0), at).ok() };
        }
    }
}

/// Gives the keyboard to Auren's window if a page inside it has it.
pub fn focus_window(window: HWND) {
    if !has_focus(window) {
        // SAFETY: `window` is a live window of this thread.
        unsafe {
            let _ = SetFocus(Some(window));
        }
    }
}

/// Whether Auren's window itself has the keyboard, and not a page inside it.
pub fn has_focus(window: HWND) -> bool {
    // SAFETY: takes nothing and reads this thread's own state.
    unsafe { GetFocus() == window }
}

const _: () = {
    // `send` relies on these being equal.
    assert!(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE.0 as u32 == WM_MOUSEMOVE);
    assert!(COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE.0 as u32 == WM_MOUSELEAVE);
    assert!(COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE.0 == 0);
    assert!(WM_LBUTTONDOWN < WM_RBUTTONDOWN && WM_RBUTTONDOWN < WM_MBUTTONDOWN);
};
