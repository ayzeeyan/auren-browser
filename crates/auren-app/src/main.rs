#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bench;
mod store;

use std::time::Instant;

use auren_core::Browser;
use auren_ui::Shell;

fn main() {
    // Opened first, because the profile says where the window goes.
    let (browser, store) = profile();
    let frame = browser.window;
    let app = auren_ui::app(move || Shell::new(browser, store, None), frame);
    let app = match std::env::var_os("AUREN_BENCH") {
        Some(output) => {
            let now = Instant::now();
            let started = rune::process_age().and_then(|age| now.checked_sub(age)).unwrap_or(now);
            bench::attach(app, output.into(), started)
        }
        None => app,
    };
    app.run();
}

/// The saved profile, or a fresh browser that saves nothing if the profile cannot be opened.
fn profile() -> (Browser, Option<Box<dyn auren_ui::Store>>) {
    let Some(dir) = store::data_dir() else { return (Browser::default(), None) };
    match store::Store::open(&dir) {
        Ok((store, browser)) => (browser, Some(Box::new(store))),
        Err(error) => {
            eprintln!("auren: cannot open {}: {error}", dir.display());
            (Browser::default(), None)
        }
    }
}
