#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bench;

use std::time::Instant;

fn main() {
    let app = auren_ui::app();
    let app = match std::env::var_os("AUREN_BENCH") {
        Some(output) => {
            let now = Instant::now();
            let started = rune::process_age()
                .and_then(|age| now.checked_sub(age))
                .unwrap_or(now);
            bench::attach(app, output.into(), started)
        }
        None => app,
    };
    app.run();
}
