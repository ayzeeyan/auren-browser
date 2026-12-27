//! Whether the computer runs on its battery, and whether Windows is saving power. Windows says when that changes,
//! so nothing asks over and over.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use auren_ui::PowerNow;
use rune::Waker;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, POWERBROADCAST_SETTING, PowerSettingRegisterNotification,
    PowerSettingUnregisterNotification,
};
use windows::Win32::System::SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_POWER_SAVING_STATUS};
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};
use windows::core::GUID;

struct Known {
    battery: AtomicBool,
    saver: AtomicBool,
    waker: Waker,
}

pub struct Watch {
    /// Made by `Box::into_raw`, because Windows holds on to its address.
    known: *mut Known,
    handles: Vec<HPOWERNOTIFY>,
}

impl Watch {
    /// Windows says how things are at once, and then whenever they change.
    pub fn new(waker: Waker) -> Self {
        let known = Box::into_raw(Box::new(Known { battery: false.into(), saver: false.into(), waker }));
        let order = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(told), Context: known.cast() };
        let mut handles = Vec::new();
        for setting in [GUID_ACDC_POWER_SOURCE, GUID_POWER_SAVING_STATUS] {
            let mut handle: *mut c_void = std::ptr::null_mut();
            // SAFETY: with `DEVICE_NOTIFY_CALLBACK` the recipient is a pointer to these parameters, which Windows
            // copies. The context lives until every registration is gone.
            let answer = unsafe {
                let order = HANDLE((&raw const order).cast_mut().cast());
                PowerSettingRegisterNotification(&setting, DEVICE_NOTIFY_CALLBACK, order, &mut handle)
            };
            if answer.is_ok() && !handle.is_null() {
                handles.push(HPOWERNOTIFY(handle as isize));
            }
        }
        Self { known, handles }
    }

    pub fn now(&self) -> PowerNow {
        // SAFETY: it lives as long as `self`, and is only ever shared.
        let known = unsafe { &*self.known };
        PowerNow { battery: known.battery.load(Ordering::Relaxed), saver: known.saver.load(Ordering::Relaxed) }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut gone = true;
        for handle in self.handles.drain(..) {
            // SAFETY: a registration of this watch's own, given back once. It returns after any call under way.
            gone &= unsafe { PowerSettingUnregisterNotification(handle) }.is_ok();
        }
        if gone {
            // SAFETY: from `Box::into_raw`, and Windows no longer has it.
            drop(unsafe { Box::from_raw(self.known) });
        }
    }
}

/// Runs on a thread of Windows' own.
unsafe extern "system" fn told(context: *const c_void, kind: u32, setting: *const c_void) -> u32 {
    if kind != PBT_POWERSETTINGCHANGE || context.is_null() || setting.is_null() {
        return 0;
    }
    // SAFETY: the context is the watch's, still there, and the setting is one Windows describes, with a number in
    // its data for both that were asked for.
    let (known, which, value) = unsafe {
        let setting = setting.cast::<POWERBROADCAST_SETTING>();
        if (*setting).DataLength < 4 {
            return 0;
        }
        let value = (&raw const (*setting).Data).cast::<u32>().read_unaligned();
        (&*context.cast::<Known>(), (*setting).PowerSetting, value)
    };
    let is = |guid: GUID| which == guid;
    // The source is 0 for mains, 1 for the battery and 2 for a supply for short outages.
    let changed = if is(GUID_ACDC_POWER_SOURCE) {
        known.battery.swap(value != 0, Ordering::Relaxed) != (value != 0)
    } else if is(GUID_POWER_SAVING_STATUS) {
        known.saver.swap(value != 0, Ordering::Relaxed) != (value != 0)
    } else {
        false
    };
    if changed {
        (known.waker)();
    }
    0
}
