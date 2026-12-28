//! Drags that begin in a page.
//!
//! The runtime would run them on the window's thread, and Windows does not give that back before they end: Auren could
//! neither draw nor hear where the pointer is. So one with a link, which Auren's own controls take, runs on a thread of
//! its own, and reaches the window as one from another program does. The runtime then has no way to hear what became of
//! it, and the page is told at the end that nobody took it. That is why everything else is left to the runtime.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use rune::Waker;
use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Deferral, ICoreWebView2DragStartingEventArgs};
use windows::Win32::Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, S_OK};
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_NONE, DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows::core::{AgileReference, BOOL, HRESULT, Result, implement};

use crate::drops;

/// One that is under way. The page waits for it until it is [`finish`](Self::finish)ed.
pub struct Drag {
    going: Receiver<()>,
    page: ICoreWebView2Deferral,
}

impl Drag {
    /// Takes over a link that the runtime is about to drag itself, which it still does if this fails.
    pub fn begin(args: &ICoreWebView2DragStartingEventArgs, waker: Option<Waker>) -> Result<Option<Self>> {
        let mut allowed = 0;
        // SAFETY: a live event on its own thread.
        let carried = unsafe { args.Data()? };
        if drops::address(&carried).is_none() {
            return Ok(None);
        }
        let carried = AgileReference::new(&carried)?;
        // SAFETY: as above, writing to a local.
        let page = unsafe {
            args.AllowedDropEffects(&mut allowed)?;
            let page = args.GetDeferral()?;
            args.SetHandled(true)?;
            page
        };
        // SAFETY: takes nothing and only reads.
        let window = unsafe { GetCurrentThreadId() };
        let (over, going) = channel();
        std::thread::spawn(move || {
            // SAFETY: OLE is set up on this thread and taken down again after everything of it is gone. The button is
            // down in the window's thread, so this one shares its input for as long as the drag takes.
            unsafe {
                if OleInitialize(None).is_ok() {
                    let own = GetCurrentThreadId();
                    let shares = AttachThreadInput(own, window, true).as_bool();
                    if let Ok(carried) = carried.resolve() {
                        let mut effect = DROPEFFECT_NONE;
                        let source: IDropSource = Source.into();
                        let _ = DoDragDrop(&carried, &source, DROPEFFECT(allowed), &mut effect);
                    }
                    if shares {
                        let _ = AttachThreadInput(own, window, false);
                    }
                    OleUninitialize();
                }
            }
            drop(over);
            if let Some(wake) = waker {
                wake();
            }
        });
        Ok(Some(Self { going, page }))
    }

    pub fn is_over(&self) -> bool {
        matches!(self.going.try_recv(), Err(TryRecvError::Disconnected))
    }

    /// Tells the page that it is over.
    pub fn finish(self) {
        // SAFETY: a live object on the thread it belongs to.
        unsafe { self.page.Complete() }.ok();
    }
}

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        // SAFETY: takes a value and only reads. The keyboard belongs to the page, whose thread is another.
        let escape = escape.as_bool() || unsafe { GetAsyncKeyState(VK_ESCAPE.0.into()) } < 0;
        if escape {
            DRAGDROP_S_CANCEL
        } else if (keys & (MK_LBUTTON | MK_RBUTTON)).0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}
