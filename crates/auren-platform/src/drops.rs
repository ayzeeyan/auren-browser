//! Drag and drop over pages drawn by composition.
//!
//! Such a page is no window, so whatever is dragged over it arrives at Auren's window instead, even what the page
//! itself lets go of. This hands it to the page under the pointer, as with the mouse, and the rest to the target Rune
//! has put on the window. Of what it carries only a web address is looked at, and only over Auren's own controls.

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use auren_core::Location;
use auren_ui::CarriedLink;

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CompositionController3;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::WindowsAndMessaging::GetPropW;
use windows::core::{Interface, Ref, Result, implement, w};

use crate::input::{self, Target};

/// Told of the link that is over Auren's own controls, and when it is not any more.
pub type Tell = Rc<dyn Fn(Option<CarriedLink>)>;

/// Puts this in front of the window's own drop target. Returns whether that was there yet: Rune sets it up once the
/// window has shown.
pub fn attach(window: HWND, tell: Tell) -> bool {
    // SAFETY: `window` belongs to this thread. OLE keeps the target it was given under this name for as long as it is
    // registered, and in this process that is the pointer itself, borrowed here and counted by `cloned`.
    let rest = unsafe {
        let kept: *mut c_void = GetPropW(window, w!("OleDropTargetInterface")).0;
        IDropTarget::from_raw_borrowed(&kept).cloned()
    };
    let Some(rest) = rest else { return false };
    let ours: IDropTarget = Drops { window, rest: rest.clone(), tell, going: RefCell::default() }.into();
    // SAFETY: as above. Rune revokes whatever is registered before it destroys the window.
    unsafe {
        if RevokeDragDrop(window).is_ok() && RegisterDragDrop(window, &ours).is_err() {
            RegisterDragDrop(window, &rest).ok();
        }
    }
    true
}

#[implement(IDropTarget)]
struct Drops {
    window: HWND,
    rest: IDropTarget,
    tell: Tell,
    going: RefCell<Going>,
}

#[derive(Default)]
struct Going {
    carried: Option<IDataObject>,
    link: Option<CarriedLink>,
    over: Over,
}

#[derive(Clone, Default)]
enum Over {
    #[default]
    Nothing,
    Page(Target, ICoreWebView2CompositionController3),
    Rest,
}

impl Over {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Page(a, _), Self::Page(b, _)) => a.tab == b.tab,
            (Self::Rest, Self::Rest) | (Self::Nothing, Self::Nothing) => true,
            _ => false,
        }
    }
}

impl Drops {
    /// The pointer in the window, and what lies there. For a link that is also the edge that calls a hidden sidebar out.
    fn at(&self, screen: &POINTL) -> (POINT, Over) {
        let mut point = POINT { x: screen.x, y: screen.y };
        // SAFETY: `window` is live while its drop target is called, and `point` is a local.
        let _ = unsafe { ScreenToClient(self.window, &mut point) };
        let link = self.going.borrow().link.is_some();
        let target = input::target_at(point).filter(|target| !(link && input::waits_at(target, point)));
        let page = target.and_then(|target| {
            let page = target.page.cast().ok()?;
            Some(Over::Page(target, page))
        });
        (point, page.unwrap_or(Over::Rest))
    }

    fn leave(&self, over: &Over) {
        // SAFETY: live objects on their own thread. Nothing of `going` is borrowed, as they may call back.
        unsafe {
            match over {
                Over::Nothing => {}
                Over::Page(_, page) => drop(page.DragLeave()),
                Over::Rest => drop(self.rest.DragLeave()),
            }
        }
    }

    /// Tells whatever lies under the pointer, which may have changed. `effect` holds what the source allows.
    fn follow(&self, keys: MODIFIERKEYS_FLAGS, screen: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let (point, next) = self.at(screen);
        let (carried, link, before) = {
            let mut going = self.going.borrow_mut();
            (going.carried.clone(), going.link.clone(), std::mem::replace(&mut going.over, next.clone()))
        };
        let enters = !before.same(&next);
        if enters {
            self.leave(&before);
            (self.tell)(link.filter(|_| matches!(next, Over::Rest)));
        }
        // SAFETY: as in `leave`; `effect` is the caller's and valid during the call.
        unsafe {
            match &next {
                Over::Nothing => Ok(()),
                Over::Page(target, page) => {
                    let (at, effect) = (within(target, point), effect.cast());
                    if enters {
                        page.DragEnter(carried.as_ref(), keys.0, at, effect)
                    } else {
                        page.DragOver(keys.0, at, effect)
                    }
                }
                Over::Rest if enters => self.rest.DragEnter(carried.as_ref(), keys, *screen, effect),
                Over::Rest => self.rest.DragOver(keys, *screen, effect),
            }
        }
    }
}

fn within(target: &Target, point: POINT) -> POINT {
    POINT { x: point.x - target.rect[0], y: point.y - target.rect[1] }
}

/// The web address that is carried, if that is what it is. Nothing else is worth taking: a file or another scheme could
/// start a program.
pub fn address(carried: &IDataObject) -> Option<String> {
    const LONGEST: usize = 8192;
    let format = FORMATETC {
        cfFormat: CF_UNICODETEXT.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    // SAFETY: the medium is checked to be global memory, read within its size while it is locked, and released once.
    let text = unsafe {
        let mut medium = carried.GetData(&format).ok()?;
        let mut text = None;
        if medium.tymed == TYMED_HGLOBAL.0 as u32 {
            let memory = medium.u.hGlobal;
            let start: *const u16 = GlobalLock(memory).cast();
            if !start.is_null() {
                let wide = std::slice::from_raw_parts(start, (GlobalSize(memory) / 2).min(LONGEST + 1));
                let end = wide.iter().position(|c| *c == 0);
                text = end.and_then(|end| String::from_utf16(&wide[..end]).ok());
                GlobalUnlock(memory).ok();
            }
        }
        ReleaseStgMedium(&mut medium);
        text?
    };
    Some(Location::from_outside(&text)?.url().to_owned())
}

impl IDropTarget_Impl for Drops_Impl {
    fn DragEnter(
        &self,
        carried: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let link = carried.as_ref().and_then(address).map(|url| CarriedLink { url, from: input::pressed() });
        *self.going.borrow_mut() = Going { carried: carried.cloned(), link, over: Over::Nothing };
        self.follow(keys, at, effect)
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.follow(keys, at, effect)
    }

    fn DragLeave(&self) -> Result<()> {
        let going = self.going.take();
        self.leave(&going.over);
        (self.tell)(None);
        Ok(())
    }

    fn Drop(
        &self,
        carried: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let (point, now) = self.at(at);
        let over = self.going.take().over;
        (self.tell)(None);
        if !over.same(&now) {
            // Something else has come there since the pointer last moved, so nobody has agreed to take it.
            self.leave(&over);
            // SAFETY: the caller's, and valid during the call.
            unsafe { *effect = DROPEFFECT_NONE };
            return Ok(());
        }
        // SAFETY: as in `follow`.
        unsafe {
            match over {
                Over::Nothing => Ok(()),
                Over::Page(target, page) => page.Drop(carried.as_ref(), keys.0, within(&target, point), effect.cast()),
                Over::Rest => self.rest.Drop(carried.as_ref(), keys, *at, effect),
            }
        }
    }
}
