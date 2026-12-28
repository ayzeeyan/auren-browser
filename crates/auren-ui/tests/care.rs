//! Nothing typed into a page goes with it unasked, and nobody is asked for nothing.

mod common;

use auren_core::{Load, TabId};
use auren_ui::{Command, EngineEvent, Shell};
use common::*;
use rune::Runtime;

fn there(rt: &Runtime<Shell>, id: TabId) -> bool {
    rt.state.browser().tab(id).is_some()
}

#[test]
fn closing_one_tab_asks_only_when_something_typed_would_be_lost() {
    // Nothing is typed, something is, or the page does not answer.
    for case in 0..3 {
        let (mut rt, log, id) = one_page();
        ctrl(&mut rt, 'w');
        assert_eq!((count(&log, "ask-edited"), there(&rt, id)), (1, true), "it looks first");
        if case < 2 {
            tell(&mut rt, &log, id, EngineEvent::Edited(case == 1))
        } else {
            rt.frame(0.4);
        }
        assert_eq!((rt.find("confirm").is_some(), there(&rt, id)), (case > 0, case > 0));
        if case > 0 {
            click(&mut rt, "confirm/cancel");
            assert!(there(&rt, id) && rt.state.has_page(id), "the page goes on as it was");
            assert_eq!(count(&log, "close"), 0);
            ctrl(&mut rt, 'w');
            tell(&mut rt, &log, id, EngineEvent::Edited(true));
            click(&mut rt, "confirm/proceed");
            assert!(!there(&rt, id));
        }
    }
}

#[test]
fn a_tab_whose_page_answers_late_is_the_one_that_closes() {
    let (mut rt, log, id) = one_page();
    let other = rt.state.browser().workspace().tabs()[1].id();
    ctrl(&mut rt, 'w');
    rt.update(move |s, tx| s.run(Command::SelectTab(other), tx));
    rt.frame(FRAME);
    tell(&mut rt, &log, id, EngineEvent::Edited(false));
    assert!(!there(&rt, id) && there(&rt, other));
}

#[test]
fn tabs_without_a_page_close_at_once() {
    let (mut rt, log, id) = one_page();
    tell(&mut rt, &log, id, EngineEvent::Failed("It crashed.".into()));
    assert!(matches!(rt.state.browser().tab(id).unwrap().load, Load::Failed(_)));
    ctrl(&mut rt, 'w');
    ctrl(&mut rt, 'w');
    assert!(!there(&rt, id) && rt.find("confirm").is_none());
    assert_eq!(count(&log, "ask-edited"), 0);
}

#[test]
fn unloading_by_hand_asks_about_what_was_typed() {
    let (mut rt, log, id) = one_page();
    drive(&mut rt, Command::Unload(id));
    assert_eq!(count(&log, "ask-edited"), 0, "the page in view stays anyway");
    drive(&mut rt, Command::SetPinned(id, true));
    ctrl(&mut rt, 'w');
    tell(&mut rt, &log, id, EngineEvent::Edited(true));
    assert!(rt.find("confirm").is_some() && rt.state.has_page(id));
    click(&mut rt, "confirm/proceed");
    assert!(there(&rt, id) && !rt.state.has_page(id));
}

#[test]
fn quitting_asks_about_what_was_typed() {
    let (mut rt, log, id) = one_page();
    drive(&mut rt, Command::Quit);
    tell(&mut rt, &log, id, EngineEvent::Edited(true));
    assert!(rt.find("confirm").is_some());
    assert!(rt.find("see-downloads").is_none(), "there are none to see");
    click(&mut rt, "confirm/cancel");
    assert!(rt.state.has_page(id) && rt.find("confirm").is_none());
}
