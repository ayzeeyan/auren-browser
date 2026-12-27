//! Lets one Auren tap another on the shoulder. A signal carries nothing; what it is about lies in the profile.

use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
};
use windows::core::HSTRING;

/// Of this Windows session only.
fn name(process: u32) -> HSTRING {
    HSTRING::from(format!("Local\\Auren-links-{process}"))
}

/// Calls `then` once now and again after every signal, on a thread that sleeps in between.
pub fn on_signal(then: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        // SAFETY: makes an event of this process's own, which lives as long as the process.
        let event = unsafe { CreateEventW(None, false, false, &name(std::process::id())) };
        then();
        let Ok(event) = event else { return };
        // SAFETY: the event is never closed.
        while unsafe { WaitForSingleObject(event, INFINITE) } == WAIT_OBJECT_0 {
            then();
        }
    });
}

/// Signals the Auren that is this process. False if it does not listen.
pub fn signal(process: u32) -> bool {
    // SAFETY: opens an event by name and closes it again.
    unsafe {
        let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &name(process)) else { return false };
        let told = SetEvent(event).is_ok();
        CloseHandle(event).ok();
        told
    }
}
