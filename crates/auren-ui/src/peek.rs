//! A page looked at over the one it was linked from, without a tab of its own.

use auren_core::{Load, Trust, display_url, site};
use rune::{El, Transition, Tx, col, el, row, text};

use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::theme::{LABEL, PANEL_RADIUS, SMALL, STRONG, Theme};
use crate::widgets::{hairline, icon_button, runs};
use crate::{Shell, stage, toolbar};

const BAR_H: f32 = 44.0;
const MOST_W: f32 = 1080.0;

pub fn view(s: &Shell, (width, height): (f32, f32), t: &Theme) -> Option<El> {
    let tab = s.browser.peeked()?;
    let url = tab.location().url();
    let here = site(url);
    let icon = match tab.trust() {
        Trust::Unknown => Glyph::Globe,
        Trust::Encrypted => Glyph::Lock,
        Trust::Open => Glyph::Info,
    };
    let known = tab.trust() != Trust::Unknown;
    let name = if here.is_empty() { display_url(url) } else { here };
    let keep = row()
        .key("keep-peek")
        .role("button")
        .label("Open as tab")
        .help("Open as tab (Ctrl Shift O)")
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .shrink_by(0.0)
        .radius(8.0)
        .fill(t.field)
        .border(1.0, t.hairline)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(Command::KeepPeek))
        .child(text("Open as tab").font(LABEL).color(t.text));
    let bar = row()
        .key("peek-bar")
        .w_full()
        .h(BAR_H)
        .shrink_by(0.0)
        .pl(16.0)
        .pr(6.0)
        .gap(9.0)
        .center_y()
        .child(el().help(toolbar::said(tab.trust())).child(glyph(icon, t.muted)))
        .child(
            text(name.to_owned())
                .key("peek-origin")
                .font(STRONG)
                .color(if known { t.text } else { t.muted })
                .max_w(320.0)
                .truncate(),
        )
        .child(
            text(tab.page_title().unwrap_or_default().to_owned())
                .key("peek-title")
                .font(SMALL)
                .color(t.muted)
                .grow(1.0)
                .truncate(),
        )
        .children(tab.private().then(|| text("Private").font(SMALL).color(t.accent).shrink_by(0.0)))
        .child(keep)
        .child(icon_button("close-peek", "Close (Esc)", Glyph::Close, Some(Command::ClosePeek), t));
    let line = if tab.load == Load::Loading { el().w_full().h(1.0).fill(t.accent) } else { hairline(t) };
    let (w, h) = ((width - 96.0).clamp(320.0, MOST_W), (height - 88.0).max(240.0));
    let card = col()
        .key("peek")
        .role("dialog")
        .label(format!("Peek at {name}"))
        .hit()
        .w(w)
        .h(h)
        .fill(t.overlay)
        .radius(PANEL_RADIUS - 4.0)
        .clip_rounded(PANEL_RADIUS - 4.0)
        .border_gradient(1.0, t.edge.0, t.edge.1)
        .shadow(20.0, 60.0, t.shadow)
        .child(bar)
        .child(line)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .child(stage::page(s, tab, t).grow(1.0).min_h(0.0).w_full())
                // Until the page has come, the page below would be seen through its place.
                .children(
                    (!known && tab.load == Load::Loading)
                        .then(|| el().absolute(0.0, 0.0).w_full().h_full().fill(t.stage)),
                ),
        );
    let away = |s: &mut Shell, tx: &mut Tx| s.run(Command::ClosePeek, tx);
    Some(
        col()
            .key("peek-layer")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .pt(16.0)
            .transition(Transition::opacity())
            // Beside the card and not around it, or the whole peek would be read out as one button.
            .child(
                el().key("peek-away")
                    .label("Close the peek")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .fill(t.scrim)
                    .on_press(away),
            )
            .child(card),
    )
}
