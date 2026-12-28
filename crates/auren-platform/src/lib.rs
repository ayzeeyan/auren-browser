//! What Auren asks of Windows directly. The only crate that may contain unsafe code.
//!
//! Its main part is an experimental web engine: Microsoft Edge WebView2, the runtime Windows 11
//! already has. It is a stand-in that makes Auren usable while the engine question stays open.
//! Everything known about WebView2 is in here, behind [`auren_ui::Engine`].

#[cfg(windows)]
mod drags;
#[cfg(windows)]
mod drops;
#[cfg(windows)]
mod fetch;
#[cfg(windows)]
mod glass;
#[cfg(windows)]
mod guard;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod keys;
#[cfg(windows)]
mod power;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod signal;
#[cfg(windows)]
mod usage;
#[cfg(windows)]
mod webview2;
#[cfg(windows)]
mod window;

use std::path::Path;

#[cfg(windows)]
pub use screen::work_area;
#[cfg(windows)]
pub use signal::{on_signal, signal};
#[cfg(windows)]
pub use window::bring_up;

#[cfg(not(windows))]
pub fn on_signal(_: impl Fn() + Send + 'static) {}

#[cfg(not(windows))]
pub fn signal(_: u32) -> bool {
    false
}

/// How filter lists are fetched, where that is possible.
pub fn fetcher() -> Option<auren_shield::Fetch> {
    #[cfg(windows)]
    return Some(fetch::fetch);
    #[cfg(not(windows))]
    None
}

#[cfg(not(windows))]
pub fn bring_up(_: u32) -> bool {
    false
}

#[cfg(not(windows))]
pub fn work_area() -> Option<(f32, f32)> {
    None
}

/// The engine, or `None` when this machine has none. `data` is a folder of Auren's own; no other
/// browser's profile is read. What pages load goes by `shield`.
pub fn engine(data: &Path, shield: auren_shield::Shield) -> Option<Box<dyn auren_ui::Engine>> {
    #[cfg(windows)]
    return webview2::WebView2::new(data, shield).map(|engine| Box::new(engine) as Box<dyn auren_ui::Engine>);
    #[cfg(not(windows))]
    {
        let _ = (data, shield);
        None
    }
}
