//! Auren's native interface: draws [`auren_core::Browser`] with Rune and turns input into commands.

mod command;
mod glyph;
mod shell;
mod theme;

use auren_core::{Browser, ThemePreference};
use rune::tok::motion;
use rune::{App, AppSpec, ColorScheme, KeyEvent, Titlebar, Tx};

pub use command::Command;

const SIZE: (f32, f32) = (1280.0, 800.0);
const MIN_SIZE: (f32, f32) = (720.0, 480.0);

/// The window's state. Rune owns it on the UI thread; nothing is shared or locked.
#[derive(Default)]
pub struct Shell {
    browser: Browser,
}

impl Shell {
    pub fn browser(&self) -> &Browser {
        &self.browser
    }

    /// The single entry point for pointer, keyboard and automation.
    pub fn run(&mut self, command: Command, tx: &mut Tx) {
        let b = &mut self.browser;
        // Tab ids come from the frame the user acted on. If that tab has closed since, the
        // command has nothing left to do.
        match command {
            Command::NewTab => drop(b.open_tab()),
            Command::SelectTab(id) => drop(b.select_tab(id)),
            Command::SelectRelative(offset) => b.select_relative(offset),
            Command::CloseTab(id) => drop(b.close_tab(id)),
            Command::CloseActiveTab => drop(b.close_tab(b.active())),
            Command::ToggleSidebar => {
                b.toggle_sidebar();
                // One spring for the whole window, so every edge moves together.
                tx.motion(motion::GLIDE);
            }
            Command::CycleTheme => {
                b.set_theme(b.theme().next());
                tx.set_color_scheme(match b.theme() {
                    ThemePreference::System => ColorScheme::System,
                    ThemePreference::Light => ColorScheme::Light,
                    ThemePreference::Dark => ColorScheme::Dark,
                });
                tx.color_motion(motion::REFLOW);
            }
        }
    }
}

fn on_key(shell: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    let command = Command::from_key(event);
    if let Some(command) = command {
        shell.run(command, tx);
    }
    command.is_some()
}

/// The Auren window, ready to run or to drive headlessly in a test.
pub fn app() -> App<Shell> {
    App::new(AppSpec::<Shell> {
        min_size: Some(MIN_SIZE),
        families: theme::FAMILIES,
        scenes: &[
            ("dark", |s| s.browser.set_theme(ThemePreference::Dark)),
            ("light", |s| s.browser.set_theme(ThemePreference::Light)),
            ("collapsed", |s| {
                s.browser.set_theme(ThemePreference::Dark);
                s.browser.toggle_sidebar();
            }),
            ("tabs", |s| {
                s.browser.set_theme(ThemePreference::Dark);
                s.browser.open_tab();
                s.browser.open_tab();
                s.browser.select_relative(-1);
            }),
        ],
        ..AppSpec::new("Auren", SIZE, Shell::default, shell::view)
    })
    .titlebar(Titlebar::new(theme::TOOLBAR_H))
    .centered()
    .on_key_capture(on_key)
}
