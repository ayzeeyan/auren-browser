//! The hidden sidebar, on a clock of the test's own.

use auren_core::{Phase, Reveal, Signals};

const DWELL: f64 = 0.1;
const AWAY: Signals = Signals { edge: false, panel: false, held: false, blocked: false };
const EDGE: Signals = Signals { edge: true, ..AWAY };
const PANEL: Signals = Signals { panel: true, ..AWAY };
const HELD: Signals = Signals { held: true, ..AWAY };
const BLOCKED: Signals = Signals { edge: true, blocked: true, ..AWAY };

/// Runs the clock on in sixtieths of a second.
fn run(r: &mut Reveal, now: &mut f64, signals: Signals, seconds: f64) {
    let end = *now + seconds;
    while *now < end - 1e-9 {
        *now = (*now + 1.0 / 60.0).min(end);
        r.step(*now, signals, DWELL);
    }
}

fn open() -> (Reveal, f64) {
    let (mut r, mut now) = (Reveal::default(), 1.0);
    run(&mut r, &mut now, EDGE, 0.2);
    run(&mut r, &mut now, PANEL, 0.4);
    assert_eq!(r.phase(), Phase::Open);
    (r, now)
}

#[test]
fn a_quick_pass_over_the_edge_does_nothing() {
    let (mut r, mut now) = (Reveal::default(), 0.0);
    run(&mut r, &mut now, EDGE, 0.08);
    assert!(matches!(r.phase(), Phase::Pending(_)) && !r.shown());
    run(&mut r, &mut now, AWAY, 0.02);
    assert_eq!((r.phase(), r.due()), (Phase::Hidden, None), "and leaves no timer");
    run(&mut r, &mut now, AWAY, 1.0);
    assert_eq!(r.phase(), Phase::Hidden);
}

#[test]
fn resting_at_the_edge_brings_it_out_and_leaving_sends_it_away() {
    let (mut r, mut now) = open();
    assert_eq!(r.due(), None, "nothing ticks while it is open");
    run(&mut r, &mut now, AWAY, 0.2);
    assert!(matches!(r.phase(), Phase::Leaving(_)) && r.shown());
    run(&mut r, &mut now, PANEL, 0.02);
    assert_eq!(r.phase(), Phase::Open, "coming back in time keeps it");
    run(&mut r, &mut now, AWAY, 0.32);
    assert!(matches!(r.phase(), Phase::Closing(_)));
    run(&mut r, &mut now, AWAY, 0.2);
    assert_eq!((r.phase(), r.due()), (Phase::Hidden, None));
}

#[test]
fn it_turns_round_when_the_pointer_comes_back_while_it_goes() {
    let (mut r, mut now) = open();
    run(&mut r, &mut now, AWAY, 0.32);
    assert!(matches!(r.phase(), Phase::Closing(_)));
    run(&mut r, &mut now, PANEL, 0.02);
    assert!(matches!(r.phase(), Phase::Opening(_)), "without waiting at the edge again");
}

#[test]
fn dismissed_under_the_pointer_it_stays_away_until_the_pointer_has_left() {
    for at in [EDGE, PANEL] {
        let (mut r, mut now) = open();
        r.dismiss(now);
        run(&mut r, &mut now, at, 3.0);
        assert_eq!(r.phase(), Phase::Hidden);
        run(&mut r, &mut now, AWAY, 0.02);
        run(&mut r, &mut now, EDGE, 0.2);
        assert!(r.shown(), "and then comes out as before");
    }
}

#[test]
fn it_stays_while_something_of_its_own_is_in_use() {
    let (mut r, mut now) = open();
    run(&mut r, &mut now, HELD, 10.0);
    assert_eq!(r.phase(), Phase::Open);
    run(&mut r, &mut now, AWAY, 1.0);
    assert_eq!(r.phase(), Phase::Hidden);
}

#[test]
fn called_by_a_key_it_waits_for_the_pointer_or_a_dismissal() {
    let (mut r, mut now) = (Reveal::default(), 5.0);
    r.call(now);
    assert!(r.mounted() && !r.shown(), "in place first");
    run(&mut r, &mut now, AWAY, 0.02);
    assert!(r.shown());
    run(&mut r, &mut now, AWAY, 10.0);
    assert_eq!(r.phase(), Phase::Open);
    run(&mut r, &mut now, PANEL, 0.1);
    run(&mut r, &mut now, AWAY, 1.0);
    assert_eq!(r.phase(), Phase::Hidden, "after a visit it goes as usual");
    r.call(now);
    run(&mut r, &mut now, AWAY, 1.0);
    r.dismiss(now);
    run(&mut r, &mut now, AWAY, 1.0);
    assert_eq!(r.phase(), Phase::Hidden);
}

#[test]
fn the_edge_is_dead_under_a_dialog_or_a_full_screen_page() {
    let (mut r, mut now) = (Reveal::default(), 0.0);
    run(&mut r, &mut now, BLOCKED, 5.0);
    assert_eq!(r.phase(), Phase::Hidden);
    // Blocked while it waits, it gives up.
    run(&mut r, &mut now, EDGE, 0.05);
    run(&mut r, &mut now, BLOCKED, 5.0);
    assert_eq!(r.phase(), Phase::Hidden);
}

#[test]
fn whatever_happens_it_ends_hidden_with_no_timer() {
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let (mut r, mut now) = (Reveal::default(), 0.0);
    for _ in 0..20_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let signals =
            Signals { edge: seed & 3 == 0, panel: seed & 12 == 0, held: seed & 0x70 == 0, blocked: seed & 0x380 == 0 };
        match seed >> 58 {
            0 => r.call(now),
            1 | 2 => r.dismiss(now),
            _ => {}
        }
        now += (seed >> 20 & 0xFF) as f64 / 1000.0;
        r.step(now, signals, DWELL);
        assert!(r.due().is_none_or(|due| due >= now), "a timer is never already past");
    }
    r.dismiss(now);
    run(&mut r, &mut now, AWAY, 2.0);
    assert_eq!((r.phase(), r.due()), (Phase::Hidden, None));
}
