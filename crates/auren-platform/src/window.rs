//! The window of another Auren.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindow,
};
use windows::core::BOOL;

/// Brings up the window of a process. False if it has none to show.
pub fn bring_up(process: u32) -> bool {
    struct Search {
        process: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: Windows hands back what `EnumWindows` was given, during that call.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        let mut process = 0;
        // SAFETY: a window Windows has just named; each call copes with one that has gone.
        let fits = unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            process == search.process && IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).is_err()
        };
        if fits {
            search.found = Some(window);
        }
        (!fits).into()
    }
    let mut search = Search { process, found: None };
    // SAFETY: `look` is only called before this returns. Stopping early counts as an error, and is none.
    unsafe { EnumWindows(Some(look), LPARAM((&raw mut search) as isize)).ok() };
    let Some(window) = search.found else { return false };
    // SAFETY: as above.
    unsafe {
        if IsIconic(window).as_bool() {
            ShowWindow(window, SW_RESTORE).ok().ok();
        }
        SetForegroundWindow(window).ok().ok();
    }
    true
}
