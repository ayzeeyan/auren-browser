use std::collections::HashSet;

use auren_core::{Appearance, Browser, Sidebar, TabError, ThemePreference, WindowId};

#[track_caller]
fn assert_valid(b: &Browser) {
    assert!(!b.tabs().is_empty(), "a window always has a tab");
    assert!(b.tab(b.active()).is_some(), "the active tab is open");
    assert_eq!(b.tabs()[b.active_index()].id(), b.active());
    let ids: HashSet<_> = b.tabs().iter().map(|t| t.id()).collect();
    assert_eq!(ids.len(), b.tabs().len(), "tab ids are unique");
}

#[test]
fn starts_with_one_active_tab() {
    let b = Browser::default();
    assert_valid(&b);
    assert_eq!(b.window(), WindowId::MAIN);
    assert_eq!(b.tabs().len(), 1);
    assert_eq!(b.tabs()[0].title(), "Start");
    assert_eq!(b.sidebar(), Sidebar::Expanded);
    assert_eq!(b.theme(), ThemePreference::System);
}

#[test]
fn opening_appends_and_activates() {
    let mut b = Browser::default();
    let first = b.active();
    let second = b.open_tab();
    assert_valid(&b);
    assert_eq!(b.active(), second);
    assert_eq!(
        b.tabs().iter().map(|t| t.id()).collect::<Vec<_>>(),
        [first, second]
    );
}

#[test]
fn selecting_changes_only_the_active_tab() {
    let mut b = Browser::default();
    let first = b.active();
    b.open_tab();
    let tabs = b.tabs().to_vec();
    b.select_tab(first).unwrap();
    assert_eq!(b.active(), first);
    assert_eq!(b.tabs(), tabs);
}

#[test]
fn relative_selection_wraps() {
    let mut b = Browser::default();
    let first = b.active();
    let second = b.open_tab();
    let third = b.open_tab();
    b.select_relative(1);
    assert_eq!(b.active(), first);
    b.select_relative(-1);
    assert_eq!(b.active(), third);
    b.select_relative(-7);
    assert_eq!(b.active(), second);
}

#[test]
fn closing_the_active_tab_prefers_the_right_neighbour() {
    let mut b = Browser::default();
    let first = b.active();
    let second = b.open_tab();
    let third = b.open_tab();
    b.select_tab(second).unwrap();
    b.close_tab(second).unwrap();
    assert_eq!(b.active(), third);
    b.close_tab(third).unwrap();
    assert_eq!(b.active(), first, "at the end, the left neighbour");
    assert_valid(&b);
}

#[test]
fn closing_a_background_tab_keeps_the_active_one() {
    let mut b = Browser::default();
    let first = b.active();
    let second = b.open_tab();
    b.close_tab(first).unwrap();
    assert_eq!(b.active(), second);
    assert_valid(&b);
}

#[test]
fn closing_the_last_tab_leaves_a_fresh_one() {
    let mut b = Browser::default();
    let old = b.active();
    b.set_title(old, "Something").unwrap();
    b.close_tab(old).unwrap();
    assert_valid(&b);
    assert_eq!(b.tabs().len(), 1);
    assert_ne!(b.active(), old, "ids are never reused");
    assert_eq!(b.tabs()[0].title(), "Start");
}

#[test]
fn stale_ids_are_rejected_without_changing_state() {
    let mut b = Browser::default();
    let stale = b.open_tab();
    b.close_tab(stale).unwrap();
    let before = b.clone();
    assert_eq!(b.select_tab(stale), Err(TabError::NotFound(stale)));
    assert_eq!(b.close_tab(stale), Err(TabError::NotFound(stale)));
    assert_eq!(b.set_title(stale, "x"), Err(TabError::NotFound(stale)));
    assert_eq!(b, before);
}

#[test]
fn blank_titles_fall_back() {
    let mut b = Browser::default();
    let id = b.active();
    b.set_title(id, "  Rust  ").unwrap();
    assert_eq!(b.tabs()[0].title(), "Rust");
    b.set_title(id, "   ").unwrap();
    assert_eq!(b.tabs()[0].title(), "Start");
}

#[test]
fn sidebar_toggles_repeatedly() {
    let mut b = Browser::default();
    for i in 1..=101 {
        b.toggle_sidebar();
        let expected = if i % 2 == 1 {
            Sidebar::Collapsed
        } else {
            Sidebar::Expanded
        };
        assert_eq!(b.sidebar(), expected);
    }
    assert_valid(&b);
}

#[test]
fn theme_cycles_and_resolves() {
    let mut b = Browser::default();
    for expected in [
        ThemePreference::Light,
        ThemePreference::Dark,
        ThemePreference::System,
    ] {
        b.set_theme(b.theme().next());
        assert_eq!(b.theme(), expected);
    }
    for system_dark in [true, false] {
        assert_eq!(
            ThemePreference::Light.resolve(system_dark),
            Appearance::Light
        );
        assert_eq!(ThemePreference::Dark.resolve(system_dark), Appearance::Dark);
    }
    assert_eq!(ThemePreference::System.resolve(true), Appearance::Dark);
    assert_eq!(ThemePreference::System.resolve(false), Appearance::Light);
}

/// A long deterministic walk over every operation, stale ids included.
#[test]
fn invariants_hold_under_arbitrary_operations() {
    let mut b = Browser::default();
    let mut issued = vec![b.active()];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    for _ in 0..20_000 {
        // xorshift64
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let id = issued[(seed >> 8) as usize % issued.len()];
        match seed % 7 {
            0 | 1 if b.tabs().len() < 40 => {
                let new = b.open_tab();
                assert!(!issued.contains(&new));
                issued.push(new);
            }
            2 => drop(b.select_tab(id)),
            3 => drop(b.close_tab(id)),
            4 => drop(b.close_tab(b.active())),
            5 => b.select_relative((seed >> 20) as isize % 9 - 4),
            _ => b.toggle_sidebar(),
        }
        assert_valid(&b);
        if !issued.contains(&b.active()) {
            issued.push(b.active());
        }
    }
}
