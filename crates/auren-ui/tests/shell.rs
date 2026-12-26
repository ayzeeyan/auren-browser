//! Drives the real view through Rune's headless runtime: real layout, hit testing and springs, on a
//! virtual clock with no window.

use auren_core::{Sidebar, ThemePreference};
use auren_ui::{Shell, app};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const FRAME: f64 = 1.0 / 60.0;

fn open(size: (f32, f32)) -> Runtime<Shell> {
    let mut rt = app().headless_runtime(
        size,
        Env {
            system_dark: true,
            scale: 1.5,
        },
    );
    rt.frame(0.0);
    rt
}

fn click(rt: &mut Runtime<Shell>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

fn press(rt: &mut Runtime<Shell>, key: Key, shift: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            cmd: true,
            ctrl: true,
            shift,
            ..Mods::NONE
        },
    });
    rt.frame(FRAME);
}

/// Runs until nothing moves, and returns how long that took. Fails if it never happens.
fn rest(rt: &mut Runtime<Shell>) -> f64 {
    for n in 0..300 {
        if !rt.animating() {
            return f64::from(n) * FRAME;
        }
        rt.frame(FRAME);
    }
    panic!("still animating after 5 s");
}

fn width(rt: &Runtime<Shell>, key: &str) -> f32 {
    rt.presented(key)
        .unwrap_or_else(|| panic!("{key} is on screen"))
        .0[2]
}

#[test]
fn the_first_frame_is_already_at_rest() {
    let rt = open((1280.0, 800.0));
    assert!(!rt.animating());
}

#[test]
fn the_sidebar_springs_shut_and_stops() {
    let mut rt = open((1280.0, 800.0));
    let open_w = width(&rt, "sidebar");
    click(&mut rt, "toggle-sidebar");
    assert_eq!(rt.state.browser().sidebar(), Sidebar::Collapsed);
    for _ in 0..5 {
        rt.frame(FRAME);
    }
    let mid = width(&rt, "sidebar");
    let took = rest(&mut rt);
    let shut = width(&rt, "sidebar");
    assert!(
        shut < mid && mid < open_w,
        "travels through {open_w} > {mid} > {shut}"
    );
    assert_eq!(shut, 56.0);
    assert!(took < 1.0, "settles within a second, took {took:.2}");

    // The stage takes exactly the space the sidebar gave up.
    assert!((width(&rt, "stage") - (1280.0 - shut)).abs() < 0.5);
}

#[test]
fn reversing_mid_flight_returns_to_the_start() {
    let mut rt = open((1280.0, 800.0));
    let open_w = width(&rt, "sidebar");
    press(&mut rt, Key::Command('b'), false);
    for _ in 0..4 {
        rt.frame(FRAME);
    }
    press(&mut rt, Key::Command('b'), false);
    rest(&mut rt);
    assert_eq!(width(&rt, "sidebar"), open_w);
}

#[test]
fn tabs_open_select_and_close_with_the_pointer() {
    let mut rt = open((1280.0, 800.0));
    let first = rt.state.browser().active();
    click(&mut rt, "New tab");
    rest(&mut rt);
    let second = rt.state.browser().active();
    assert_ne!(first, second);

    click(&mut rt, &format!("tab-{}", first.get()));
    assert_eq!(rt.state.browser().active(), first);

    rest(&mut rt);
    click(&mut rt, &format!("tab-{}/close", first.get()));
    assert_eq!(rt.state.browser().active(), second);
    assert_eq!(rt.state.browser().tabs().len(), 1);
    rest(&mut rt);
}

#[test]
fn shortcuts_drive_the_same_commands() {
    let mut rt = open((1280.0, 800.0));
    let first = rt.state.browser().active();
    press(&mut rt, Key::Command('t'), false);
    let second = rt.state.browser().active();
    press(&mut rt, Key::Tab, false);
    assert_eq!(rt.state.browser().active(), first);
    press(&mut rt, Key::Tab, true);
    assert_eq!(rt.state.browser().active(), second);
    press(&mut rt, Key::Command('w'), false);
    assert_eq!(rt.state.browser().tabs().len(), 1);
    press(&mut rt, Key::Command('l'), true);
    assert_eq!(rt.state.browser().theme(), ThemePreference::Light);
}

#[test]
fn unavailable_controls_do_nothing() {
    let mut rt = open((1280.0, 800.0));
    let before = rt.state.browser().clone();
    for key in ["back", "forward", "reload", "address"] {
        click(&mut rt, key);
    }
    assert_eq!(rt.state.browser(), &before);
}

#[test]
fn many_tabs_scroll_instead_of_pushing_controls_away() {
    let mut rt = open((720.0, 480.0));
    for _ in 0..40 {
        press(&mut rt, Key::Command('t'), false);
    }
    rest(&mut rt);
    let (_, y) = rt
        .find("Dark theme")
        .or_else(|| rt.find("System theme"))
        .unwrap();
    assert!(
        y < 480.0,
        "the theme button stays inside the window, at {y}"
    );
}

#[test]
fn the_frame_fills_every_window_size() {
    for size in [
        (720.0, 480.0),
        (1280.0, 800.0),
        (1920.0, 1200.0),
        (3840.0, 2160.0),
    ] {
        let rt = open(size);
        let stage = rt.presented("stage").unwrap().0;
        assert!(
            (stage[0] + stage[2] - size.0).abs() < 0.5,
            "{size:?}: {stage:?}"
        );
        assert!(
            (stage[1] + stage[3] - size.1).abs() < 0.5,
            "{size:?}: {stage:?}"
        );
    }
}
