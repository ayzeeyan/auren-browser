//! A list of very many tabs: what is built of it, and what must not be missing.

mod common;

use auren_core::{Browser, TabId};
use auren_ui::{Command, Shell};
use common::*;
use rune::{Key, Runtime};

const MANY: usize = 500;

fn tab(id: TabId) -> String {
    format!("tab-{}", id.get())
}

/// The rows that are built, by the numbers of their tabs, with their upper and lower edges.
fn rows(rt: &Runtime<Shell>, tabs: &[TabId]) -> Vec<(usize, [f32; 2])> {
    let edge = |id: &TabId| rt.presented(&tab(*id)).map(|(rect, _)| [rect[1], rect[1] + rect[3]]);
    tabs.iter().enumerate().filter_map(|(i, id)| Some((i, edge(id)?))).collect()
}

/// The part of the window the list shows in, and its middle.
fn view(rt: &Runtime<Shell>) -> ([f32; 2], (f32, f32)) {
    let list = format!("tabs-{}", rt.state.browser().workspace().id().get());
    let (rect, _) = rt.presented(&list).unwrap();
    ([rect[1], rect[1] + rect[3]], (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0))
}

/// How much of the list shows no row where one belongs, in points.
fn blank(rt: &Runtime<Shell>, tabs: &[TabId]) -> f32 {
    let ([top, end], _) = view(rt);
    let rows = rows(rt, tabs);
    // Below the last row there is nothing to show.
    let end = rows.last().filter(|(i, _)| i + 1 == tabs.len()).map_or(end, |(_, [_, last])| end.min(*last));
    let gap = rows.windows(2).filter(|w| w[1].0 == w[0].0 + 1).map(|w| w[1].1[0] - w[0].1[1]).fold(0.0, f32::max);
    let covered: f32 = rows.iter().map(|(_, [a, b])| (b.min(end) - a.max(top) + gap).max(0.0)).sum();
    (end - top - covered - 2.0 * gap).max(0.0)
}

#[test]
fn only_what_is_in_view_and_near_it_is_built() {
    let (mut rt, t) = with_tabs(MANY);
    rest(&mut rt);
    assert_eq!(rt.state.browser().active(), t[MANY - 1]);
    let built = rows(&rt, &t);
    assert!(built.len() < 70, "{} rows", built.len());
    assert_eq!(built.last().unwrap().0, MANY - 1, "the list is at the tab in use");
    assert!(blank(&rt, &t) < 1.0);

    drive(&mut rt, Command::SelectTab(t[250]));
    rest(&mut rt);
    let ([top, end], _) = view(&rt);
    let (_, y) = rt.find(&tab(t[250])).unwrap();
    assert!(top < y && y < end, "a tab that was far away is brought into view");
    assert!(blank(&rt, &t) < 1.0);
    assert!(rows(&rt, &t).len() < 70);
}

#[test]
fn it_opens_at_the_tab_in_use() {
    let mut b = Browser::default();
    let ids: Vec<TabId> = (0..MANY).map(|i| b.open_tab(web(&format!("https://site-{i}.example/")))).collect();
    b.select_tab(ids[250]).unwrap();
    let (mut rt, _) = with_engine(b);
    rest(&mut rt);
    let ([top, end], _) = view(&rt);
    let (_, y) = rt.find(&tab(ids[250])).unwrap();
    assert!(top < y && y < end);
}

#[test]
fn scrolling_never_shows_a_gap() {
    let (mut rt, t) = with_tabs(MANY);
    drive(&mut rt, Command::SelectTab(t[0]));
    rest(&mut rt);
    let (_, (x, y)) = view(&rt);
    let mut seen = 0;
    for step in 0..240 {
        // Nearly a whole view in one frame, down and then up again.
        if step % 4 == 0 {
            rt.wheel(x, y, if step < 160 { -550.0 } else { 550.0 });
        }
        rt.frame(FRAME);
        assert!(blank(&rt, &t) < 1.0, "frame {step}: {} points", blank(&rt, &t));
        let built = rows(&rt, &t);
        assert!(built.len() < 70, "frame {step}: {} rows", built.len());
        // What comes into view is simply there. It neither fades in nor slides.
        let left = |i: usize| rt.presented(&tab(t[i])).map(|(rect, opacity)| (rect[0], opacity)).unwrap();
        assert!(built.iter().all(|(i, _)| left(*i) == left(0)), "frame {step}");
        seen = seen.max(built.iter().rev().find(|(i, _)| *i > 0).unwrap().0);
    }
    assert!(seen > 200, "it went as far as {seen}");
}

#[test]
fn a_row_with_the_keyboard_keeps_it_out_of_sight() {
    let (mut rt, t) = with_tabs(MANY);
    drive(&mut rt, Command::SelectTab(t[0]));
    rest(&mut rt);
    focus(&mut rt, &tab(t[3]));
    let (_, (x, y)) = view(&rt);
    for _ in 0..40 {
        rt.wheel(x, y, -400.0);
        rt.frame(FRAME);
    }
    rest(&mut rt);
    let ([top, _], _) = view(&rt);
    assert!(rt.find(&tab(t[3])).unwrap().1 < top, "scrolled away");
    assert!(rt.find(&tab(t[5])).is_none());
    plain(&mut rt, Key::Enter);
    assert_eq!(rt.state.browser().active(), t[3], "Enter still belongs to it");
}

#[test]
fn a_tab_is_carried_past_everything_that_is_built() {
    let (mut rt, t) = with_tabs(MANY);
    drive(&mut rt, Command::SelectTab(t[0]));
    rest(&mut rt);
    let (_, (_, middle)) = view(&rt);
    let (x, y) = rt.find(&tab(t[2])).unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x, y + 6.0);
    rt.frame(FRAME);
    rt.pointer_move(x, middle);
    rt.frame(FRAME);
    for _ in 0..40 {
        rt.wheel(x, middle, -400.0);
        rt.frame(FRAME);
    }
    moment(&mut rt, 1.0);
    assert!(rt.find("carry-line").is_some(), "still on its way");
    rt.pointer_up(x, middle);
    rt.frame(FRAME);
    rest(&mut rt);
    let at = rt.state.browser().workspace().tabs().iter().position(|tab| tab.id() == t[2]).unwrap();
    assert!(at > 60, "it went to {at}");
}
