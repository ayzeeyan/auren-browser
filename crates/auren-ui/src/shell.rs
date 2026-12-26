//! The browser window: sidebar, toolbar and stage.

use auren_core::{Browser, Sidebar, Tab};
use rune::{Align, ChromeInsets, Cx, El, ScrollSpec, col, el, row, spacer, text};

use crate::Shell;
use crate::command::Command;
use crate::glyph::{Glyph, glyph, mark};
use crate::theme::{
    BODY, GUTTER, HERO, LABEL, RADIUS, RAIL_W, ROW_H, SIDEBAR_W, STAGE_RADIUS, TOOLBAR_H, Theme,
    WORDMARK,
};

pub fn view(s: &Shell, cx: &mut Cx<Shell>) -> El {
    let b = &s.browser;
    let t = Theme::new(b.theme().resolve(cx.system_dark()));
    cx.focus_ring(1.5, 1.0, t.accent);

    let stage = el()
        .key("stage")
        .role("main")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .corners([STAGE_RADIUS, 0.0, 0.0, 0.0])
        .fill(t.stage)
        .shadow(0.0, 12.0, t.shadow)
        .child(start_surface(&t));

    row()
        .w_full()
        .h_full()
        .fill(t.frame)
        .child(sidebar(b, &t))
        .child(
            col()
                .key("main")
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .child(toolbar(&t, cx.chrome_insets()))
                .child(stage),
        )
}

fn sidebar(b: &Browser, t: &Theme) -> El {
    let open = b.sidebar() == Sidebar::Expanded;
    let brand = row()
        .key("brand")
        .h(TOOLBAR_H)
        .px(8.0)
        .gap(10.0)
        .center_y()
        .window_drag()
        .child(mark(20.0, t.text, t.accent))
        .child(
            text("Auren")
                .key("wordmark")
                .font(WORDMARK)
                .color(t.text)
                .opacity(shown(open)),
        );

    let tabs = b.tabs().iter().fold(
        col()
            .key("tabs")
            .role("tablist")
            .label("Tabs")
            .w_full()
            .gap(2.0)
            .shrink()
            .min_h(0.0)
            .scroll(ScrollSpec::default()),
        |list, tab| list.child(tab_row(tab, tab.id() == b.active(), open, t)),
    );

    col()
        .key("sidebar")
        .role("navigation")
        .label("Sidebar")
        .w(if open { SIDEBAR_W } else { RAIL_W })
        .h_full()
        .px(GUTTER)
        .pb(GUTTER)
        .clip_soft(0.0)
        .child(brand)
        .child(tabs)
        .child(command_row(Command::NewTab, "New tab", Glyph::Plus, open, t).mt(2.0))
        .child(spacer())
        .child(command_row(
            Command::CycleTheme,
            match b.theme().name() {
                "Light" => "Light theme",
                "Dark" => "Dark theme",
                _ => "System theme",
            },
            Glyph::Theme,
            open,
            t,
        ))
}

fn tab_row(tab: &Tab, active: bool, open: bool, t: &Theme) -> El {
    let id = tab.id();
    let title = text(tab.title())
        .key("title")
        .font(LABEL)
        .color(if active { t.text } else { t.muted })
        .grow(1.0)
        .truncate()
        .opacity(shown(open));
    let mut item = row()
        .key(format!("tab-{}", id.get()))
        .role("tab")
        .label(tab.title())
        .a11y_selected(active)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(ROW_H)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_press(move |s: &mut Shell, tx: &mut rune::Tx| s.run(Command::SelectTab(id), tx))
        .on_middle_press(move |s: &mut Shell, tx: &mut rune::Tx| s.run(Command::CloseTab(id), tx))
        .child(glyph(Glyph::Page, if active { t.accent } else { t.muted }))
        .child(title);
    if active {
        item = item.fill(t.raised);
    }
    if open {
        item = item.child(
            el().key("close")
                .role("button")
                .label(format!("Close {}", tab.title()))
                .focusable(true)
                .size(22.0, 22.0)
                .mr(-4.0)
                .center()
                .radius(6.0)
                .hover(t.hover)
                .press(t.press)
                .on_press(move |s: &mut Shell, tx: &mut rune::Tx| s.run(Command::CloseTab(id), tx))
                .child(glyph(Glyph::Close, t.muted)),
        );
    }
    item
}

fn command_row(command: Command, label: &'static str, icon: Glyph, open: bool, t: &Theme) -> El {
    row()
        .key(label)
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .h(ROW_H)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS)
        .hover(t.hover)
        .press(t.press)
        .on_press(move |s: &mut Shell, tx: &mut rune::Tx| s.run(command, tx))
        .child(glyph(icon, t.muted))
        .child(
            text(label)
                .key("label")
                .font(LABEL)
                .color(t.muted)
                .opacity(shown(open)),
        )
}

/// Labels fade while the sidebar folds, so the width spring never squeezes text.
fn shown(open: bool) -> f32 {
    if open { 1.0 } else { 0.0 }
}

fn toolbar(t: &Theme, insets: ChromeInsets) -> El {
    let toggle = tool_button("toggle-sidebar", "Toggle sidebar", Glyph::Sidebar, t.muted)
        .focusable(true)
        .hover(t.hover)
        .press(t.press)
        .on_press(|s: &mut Shell, tx: &mut rune::Tx| s.run(Command::ToggleSidebar, tx));
    // Placeholders until a content engine exists: visibly unavailable, and never focusable.
    let pending = |key, label, icon| tool_button(key, label, icon, t.disabled).disabled(true);
    let address = row()
        .key("address")
        .label("Address bar, not available yet")
        .disabled(true)
        .grow(1.0)
        .min_w(0.0)
        .max_w(560.0)
        .h(32.0)
        .px(14.0)
        .center()
        .radius(16.0)
        .fill(t.well)
        .child(
            text("Web pages aren’t supported yet")
                .font(LABEL)
                .color(t.muted)
                .truncate(),
        );

    row()
        .key("toolbar")
        .role("toolbar")
        .label("Navigation")
        .h(TOOLBAR_H)
        .w_full()
        .pl(6.0)
        .pr(insets.trailing + 12.0)
        .gap(2.0)
        .center_y()
        .window_drag()
        .child(toggle)
        .child(pending("back", "Back", Glyph::Back))
        .child(pending("forward", "Forward", Glyph::Forward))
        .child(pending("reload", "Reload", Glyph::Reload))
        .child(
            row()
                .key("address-slot")
                .grow(1.0)
                .min_w(0.0)
                .justify_center()
                .px(12.0)
                .child(address),
        )
}

fn tool_button(key: &'static str, label: &'static str, icon: Glyph, color: rune::Color) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .size(32.0, 32.0)
        .center()
        .radius(RADIUS)
        .child(glyph(icon, color))
}

/// What a tab shows before it has a page.
fn start_surface(t: &Theme) -> El {
    let shortcuts =
        Command::SHORTCUTS
            .iter()
            .fold(col().key("shortcuts").w(300.0), |list, (keys, label)| {
                list.child(
                    row()
                        .h(30.0)
                        .center_y()
                        .justify_between()
                        .child(text(*label).font(LABEL).color(t.muted))
                        .child(text(*keys).font(LABEL).color(t.text)),
                )
            });
    col()
        .key("start")
        .w_full()
        .h_full()
        .center()
        .child(mark(72.0, t.text, t.accent))
        .child(text("Auren").key("hero").font(HERO).color(t.text).mt(18.0))
        .child(
            text("An early build of the browser’s shell. It can’t open web pages yet.")
                .key("about")
                .font(BODY)
                .color(t.muted)
                .wrap()
                .align(Align::Center)
                .max_w_full()
                .px(24.0)
                .mt(6.0),
        )
        .child(shortcuts.mt(36.0))
}
