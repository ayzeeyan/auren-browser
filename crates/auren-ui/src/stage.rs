//! Where pages are: one, or two side by side.

use auren_core::{Load, Location, Split, Tab, display_url};
use rune::{Align, Cursor, Drag, El, NativeView, Phase, Tx, col, el, row, text};

use crate::Shell;
use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::theme::{BODY, HEADING, RADIUS, STAGE_RADIUS, Theme};
use crate::widgets::{button, runs};
use crate::{carry, find, pages};

const DIVIDER_W: f32 = 9.0;

pub fn view(s: &Shell, stage_w: f32, sidebar_w: f32, t: &Theme) -> El {
    let radius = if s.focus || s.sleek() { 0.0 } else { STAGE_RADIUS };
    let stage = row()
        .key("stage")
        .role("main")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .radius(radius)
        .clip_rounded(radius)
        .fill(t.stage)
        .shadow(2.0, 14.0, t.shadow);
    let workspace = s.browser.workspace();
    let Some(split) = workspace.split() else {
        let page = page(s, s.browser.active_tab(), t).grow(1.0);
        return stage.child(page).children(find::view(s, t)).children(carry::over_page(s, stage_w, None, t));
    };
    let (Some(left), Some(right)) = (s.browser.tab(split.left), s.browser.tab(split.right)) else {
        return stage;
    };
    let room = (stage_w - DIVIDER_W).max(0.0);
    let left_w = (room * split.ratio).round();
    stage
        .child(pane(s, left, t).w(left_w))
        .child(divider(sidebar_w, room, t))
        .child(pane(s, right, t).w(room - left_w))
        .children(find::view(s, t))
        .children(carry::over_page(s, stage_w, Some(left_w + DIVIDER_W / 2.0), t))
}

/// One side of a split. A line along the top marks the side with the focus.
fn pane(s: &Shell, tab: &Tab, t: &Theme) -> El {
    let focused = tab.id() == s.browser.active();
    let line = el().w_full().h(2.0).fill(if focused { t.accent } else { t.stage });
    let mut pane = col().key(format!("pane-{}", tab.id().get())).h_full().min_w(0.0).child(line);
    if !focused {
        pane = pane.on_press(runs(Command::SelectTab(tab.id())));
    }
    pane.child(page(s, tab, t).grow(1.0).min_h(0.0))
}

fn divider(sidebar_w: f32, room: f32, t: &Theme) -> El {
    el().key("divider")
        .role("separator")
        .label("Resize panes")
        .w(DIVIDER_W)
        .h_full()
        .center()
        .cursor(Cursor::ResizeColumn)
        .hover(t.hover)
        .on_drag(move |s: &mut Shell, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {}
            Phase::Move => {
                let ratio = (d.window_point()[0] - sidebar_w - DIVIDER_W / 2.0) / room.max(1.0);
                // Lands on the middle when close to it.
                let ratio = if (ratio - 0.5).abs() < 0.012 { 0.5 } else { ratio };
                s.browser.set_split_ratio(ratio.clamp(Split::MIN, Split::MAX));
            }
            Phase::Up => s.changed(tx),
        })
        .child(el().w(1.0).h_full().fill(t.hairline))
}

pub fn page(s: &Shell, tab: &Tab, t: &Theme) -> El {
    let (kind, page) = match tab.location() {
        Location::Internal(page) => (page.title(), pages::view(*page, tab.private(), s, t)),
        Location::Web(url) => match (&tab.load, s.slot(tab.id())) {
            (Load::Failed(reason), _) => ("failed", failed(url, reason, t)),
            (_, Some(slot)) => ("web", el().w_full().h_full().fill(t.stage).native_view_under(slot)),
            _ => ("no-engine", no_engine(url, t)),
        },
    };
    // A different page is a different element, so none inherits another's scroll position or focus.
    page.key(format!("page-{}-{kind}", tab.id().get())).min_w(0.0).h_full()
}

/// A page alone in the window, for full-screen video.
pub fn alone(slot: &NativeView) -> El {
    el().key("alone").w_full().h_full().native_view_under(slot)
}

fn failed(url: &str, reason: &str, t: &Theme) -> El {
    // Without a place to break, a long address would run out of the window.
    const MOST: usize = 48;
    let mut name = display_url(url).to_owned();
    if let Some((end, _)) = name.char_indices().nth(MOST) {
        name.truncate(end);
        name.push('…');
    }
    notice(Glyph::Warning, format!("{name} didn’t open"), reason.to_owned(), t)
        .child(button("retry", "Try again", t.text, Command::Reload, t).mt(18.0))
}

fn no_engine(url: &str, t: &Theme) -> El {
    notice(
        Glyph::Globe,
        "Web pages aren’t available".to_owned(),
        format!(
            "Auren can’t show {} without the Microsoft Edge WebView2 Runtime, which this PC doesn’t have. It is free \
             from Microsoft. Install it and start Auren again.",
            display_url(url)
        ),
        t,
    )
}

fn notice(icon: Glyph, title: String, body: String, t: &Theme) -> El {
    col()
        .w_full()
        .center()
        .px(24.0)
        .child(el().size(44.0, 44.0).center().radius(RADIUS + 4.0).fill(t.field).child(glyph(icon, t.accent)))
        .child(text(title).font(HEADING).color(t.text).wrap().align(Align::Center).max_w(420.0).mt(16.0))
        .child(text(body).font(BODY).color(t.muted).wrap().align(Align::Center).max_w(420.0).mt(4.0))
}
