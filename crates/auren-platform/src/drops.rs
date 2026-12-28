//! Drag and drop over pages drawn by composition.
//!
//! Such a page is no window, so whatever is dragged over it arrives at Auren's window instead, even what the page
//! itself lets go of. This hands it to the page under the pointer, as with the mouse, and the rest to the target Rune
//! has put on the window. What it carries is not looked at.

use std::cell::RefCell;
use std::ffi::c_void;

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CompositionController3;
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::WindowsAndMessaging::GetPropW;
use windows::core::{Interface, Ref, Result, implement, w};

use crate::input::{self, Target};

/// Puts this in front of the window's own drop target. Returns whether that was there yet: Rune sets it up once the
/// window has shown.
pub fn attach(window: HWND) -> bool {
    // SAFETY: `window` belongs to this thread. OLE keeps the target it was given under this name for as long as it is
    // registered, and in this process that is the pointer itself, borrowed here and counted by `cloned`.
    let rest = unsafe {
        let kept: *mut c_void = GetPropW(window, w!("OleDropTargetInterface")).0;
        IDropTarget::from_raw_borrowed(&kept).cloned()
    };
    let Some(rest) = rest else { return false };
    let ours: IDropTarget = Drops { window, rest: rest.clone(), going: RefCell::default() }.into();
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
    going: RefCell<Going>,
}

#[derive(Default)]
struct Going {
    carried: Option<IDataObject>,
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
    /// The pointer in the window, and what lies there.
    fn at(&self, screen: &POINTL) -> (POINT, Over) {
        let mut point = POINT { x: screen.x, y: screen.y };
        // SAFETY: `window` is live while its drop target is called, and `point` is a local.
        let _ = unsafe { ScreenToClient(self.window, &mut point) };
        let page = input::target_at(point).and_then(|target| {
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
        let (carried, before) = {
            let mut going = self.going.borrow_mut();
            (going.carried.clone(), std::mem::replace(&mut going.over, next.clone()))
        };
        let enters = !before.same(&next);
        if enters {
            self.leave(&before);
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

impl IDropTarget_Impl for Drops_Impl {
    fn DragEnter(
        &self,
        carried: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        *self.going.borrow_mut() = Going { carried: carried.cloned(), over: Over::Nothing };
        self.follow(keys, at, effect)
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.follow(keys, at, effect)
    }

    fn DragLeave(&self) -> Result<()> {
        let going = self.going.take();
        self.leave(&going.over);
        Ok(())
    }

    fn Drop(
        &self,
        carried: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let over = self.going.take().over;
        let (point, now) = self.at(at);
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
