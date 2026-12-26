//! The screen, before there is a window to ask about it.

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

/// Room for windows on the primary display, taskbar excluded, in points.
pub fn work_area() -> Option<(f32, f32)> {
    let mut area = RECT::default();
    // SAFETY: `SPI_GETWORKAREA` writes one `RECT`, which `area` is.
    let dpi = unsafe {
        let out = Some((&raw mut area).cast());
        SystemParametersInfoW(SPI_GETWORKAREA, 0, out, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        // Both answers follow the process's DPI awareness, so together they are right either way.
        GetDpiForSystem()
    };
    let points = |pixels: i32| pixels as f32 * 96.0 / dpi.max(96) as f32;
    Some((points(area.right - area.left), points(area.bottom - area.top)))
}
