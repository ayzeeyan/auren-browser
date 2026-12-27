#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bench;
mod links;
mod profiles;
mod store;

use std::path::Path;
use std::time::{Duration, Instant};

use auren_core::Browser;
use auren_shield::Shield;
use auren_ui::{Command, Opening, Shell};

fn main() {
    // The one build.rs puts in the executable.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    let place = store::root().map(profiles::Profiles::open);
    let dir = place.as_ref().map(profiles::Profiles::dir);
    let asked = links::asked(std::env::args_os().skip(1));
    if let Some(error) = dir.as_deref().and_then(|dir| links::leave(dir, &asked).err()) {
        eprintln!("auren: the links could not be handed over: {error}");
    }
    // Held until the process ends.
    let (_claim, blocked) = match dir.as_deref().map(claimed) {
        Some(Entry::Ours(claim)) => (Some(claim), None),
        Some(Entry::Shown) => return,
        Some(Entry::Blocked(why)) => (None, Some(why)),
        None => (None, Some("Windows names no folder for Auren’s data.".to_owned())),
    };
    let dir = dir.filter(|_| blocked.is_none());
    // Opened first, because the profile says where the window goes.
    let (mut browser, store, failed) = profile(dir.as_deref());
    let inbox = dir.clone();
    match &inbox {
        Some(dir) => links::take(dir),
        None => asked,
    }
    .into_iter()
    .for_each(|link| {
        browser.open_tab(link);
    });
    if std::env::var_os("AUREN_BENCH_SOLID").is_some() {
        browser.prefs.solid = true;
    }
    let glass = !browser.prefs.solid && browser.prefs.quality != auren_core::Quality::Performance;
    let opening = browser.window.map_or_else(|| Opening::Centered(auren_platform::work_area()), Opening::At);
    let shield = Shield::open(dir.as_ref().map(|dir| dir.join("Shield")), auren_platform::fetcher());
    let init = move || {
        let engine = dir.as_ref().and_then(|dir| auren_platform::engine(&dir.join("WebView2"), shield.clone()));
        let mut shell = Shell::new(browser, store, engine);
        shell.set_shield(shield);
        shell.set_icons(dir.map(|dir| store::icons(&dir)).unwrap_or_default());
        if let Some(place) = place {
            shell.set_profiles(Box::new(place));
        }
        if let Some(why) = blocked.or(failed) {
            shell.set_alarm(format!("Nothing you do in this window is saved. {why}"));
        }
        shell
    };
    let app = auren_ui::app(init, opening, glass);
    if let Some(dir) = inbox {
        let handle = app.handle();
        auren_platform::on_signal(move || {
            let links = links::take(&dir);
            if !links.is_empty() {
                handle
                    .update(move |shell, tx| links.into_iter().for_each(|link| shell.run(Command::OpenLink(link), tx)));
            }
        });
    }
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

enum Entry {
    Ours(profiles::Claim),
    /// Another process has the profile, and its window is up now.
    Shown,
    Blocked(String),
}

/// Makes this process the one that has the profile. Two that write the same files would undo each other's work.
fn claimed(dir: &Path) -> Entry {
    let started = Instant::now();
    loop {
        match profiles::claim(dir) {
            Ok(claim) => return Entry::Ours(claim),
            Err(Some(process)) if auren_platform::bring_up(process) => {
                auren_platform::signal(process);
                return Entry::Shown;
            }
            Err(_) if profiles::unwritable(dir) => {
                return Entry::Blocked(format!("Auren cannot write to {}.", dir.display()));
            }
            // One that is closing still has it for a moment.
            Err(_) if started.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return Entry::Blocked("Another Auren has this profile open.".to_owned()),
        }
    }
}

const PATIENCE: Duration = Duration::from_secs(8);

type Opened = (Browser, Option<Box<dyn auren_ui::Store>>, Option<String>);

/// The saved profile, or a fresh browser that saves nothing, and why.
fn profile(dir: Option<&Path>) -> Opened {
    let Some(dir) = dir else { return (Browser::default(), None, None) };
    match store::Store::open(dir) {
        Ok((store, browser)) => (browser, Some(Box::new(store)), None),
        Err(error) => (Browser::default(), None, Some(format!("Auren cannot open {}. {error}", dir.display()))),
    }
}
