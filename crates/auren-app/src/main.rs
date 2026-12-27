#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bench;
mod store;

use std::time::Instant;

use auren_core::Browser;
use auren_shield::Shield;
use auren_ui::{Opening, Shell};

fn main() {
    // The one build.rs puts in the executable.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    // Opened first, because the profile says where the window goes.
    let (mut browser, store) = profile();
    if std::env::var_os("AUREN_BENCH_SOLID").is_some() {
        browser.prefs.solid = true;
    }
    let glass = !browser.prefs.solid && browser.prefs.quality != auren_core::Quality::Performance;
    let opening = browser.window.map_or_else(|| Opening::Centered(auren_platform::work_area()), Opening::At);
    let shield = Shield::open(store::data_dir().map(|dir| dir.join("Shield")), auren_platform::fetcher());
    let init = move || {
        let engine = store::data_dir().and_then(|dir| auren_platform::engine(&dir.join("WebView2"), shield.clone()));
        let mut shell = Shell::new(browser, store, engine);
        shell.set_shield(shield);
        shell.set_icons(store::data_dir().map(|dir| store::icons(&dir)).unwrap_or_default());
        shell
    };
    let app = auren_ui::app(init, opening, glass);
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
