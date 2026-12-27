//! The few controls every surface shares.

use rune::tok::TextStyle;
use rune::{Color, El, TextEdit, Transition, Tx, el, row, text, text_input};

use crate::Shell;
use crate::command::Command;
use crate::glyph::{Glyph, glyph};
use crate::theme::{LABEL, PANEL_RADIUS, RADIUS, SMALL, Theme};

/// A press handler that runs one command.
pub fn runs(command: Command) -> impl Fn(&mut Shell, &mut Tx) + 'static {
    move |shell, tx| shell.run(command.clone(), tx)
}

/// A square icon button. Without a command it is shown unavailable, and cannot take the focus.
pub fn icon_button(key: &'static str, label: &str, icon: Glyph, command: Option<Command>, t: &Theme) -> El {
    let button = el().key(key).role("button").label(label).size(32.0, 32.0).center().radius(RADIUS);
    match command {
        Some(command) => button
            .help(label)
            .focusable(true)
            .hover(t.hover)
            .press(t.press)
            .on_press(runs(command))
            .child(glyph(icon, t.muted)),
        None => button.disabled(true).child(glyph(icon, t.disabled)),
    }
}

/// A small icon button inside a row.
pub fn row_button(key: &'static str, label: String, icon: Glyph, ink: Color, command: Command, t: &Theme) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(24.0, 24.0)
        .center()
        .radius(6.0)
        .hover(t.hover)
        .press(t.press)
        .press_scale(0.96)
        .on_press(runs(command))
        .child(glyph(icon, ink))
}

/// A labelled button that stands on its own.
pub fn button(key: &'static str, label: &str, color: Color, command: Command, t: &Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .h(32.0)
        .px(14.0)
        .center()
        .radius(RADIUS)
        .border(1.0, t.hairline)
        .hover(t.hover)
        .press(t.press)
        .press_scale(0.96)
        .on_press(runs(command))
        .child(text(label).font(LABEL).color(color))
}

/// One choice out of a few, all visible.
pub fn segmented<T: Copy + PartialEq + 'static>(
    label: &'static str,
    options: &[T],
    current: T,
    name: fn(T) -> &'static str,
    command: fn(T) -> Command,
    t: &Theme,
) -> El {
    options.iter().fold(
        row()
            .key(label)
            .role("radiogroup")
            .label(label)
            .h(32.0)
            .px(3.0)
            .gap(2.0)
            .center_y()
            .radius(RADIUS)
            .fill(t.field),
        |group, &option| {
            let chosen = option == current;
            let mut item = row()
                .key(name(option))
                .role("radio")
                .label(name(option))
                .checked(chosen)
                .focusable(true)
                .press_on_return()
                .h(26.0)
                .px(11.0)
                .center()
                .radius(6.0)
                .on_press(runs(command(option)))
                .child(text(name(option)).font(LABEL).color(if chosen { t.text } else { t.muted }));
            item = if chosen {
                item.fill(t.overlay).shadow(1.0, 3.0, t.shadow).border(1.0, t.hairline)
            } else {
                item.hover(t.hover).press(t.press)
            };
            group.child(item)
        },
    )
}

pub fn toggle(label: &'static str, on: bool, command: Command, t: &Theme) -> El {
    row()
        .key(label)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .press_on_return()
        .size(40.0, 24.0)
        .px(3.0)
        .center_y()
        .radius(12.0)
        .fill(if on { t.accent } else { t.press })
        .on_press(runs(command))
        // The knob is pushed by a spacer whose width springs.
        .child(el().key("travel").w(if on { 16.0 } else { 0.0 }).h(1.0))
        .child(el().key("knob").size(18.0, 18.0).radius(9.0).fill(if on { t.stage } else { t.muted }))
}

/// A single-line field in Auren's colours. The caller binds it with `on_edit`.
pub fn field(edit: &TextEdit, key: &'static str, label: &str, style: TextStyle, t: &Theme) -> El {
    text_input(edit, style)
        .single_line()
        .key(key)
        .label(label)
        .color(t.text)
        .caret_color(t.accent)
        .selection_color(t.selection)
        .no_focus_ring()
}

/// A raised piece of glass: light on its upper edge, and a short shadow under it.
pub fn glass(el: El, t: &Theme) -> El {
    el.fill(t.raised).border_gradient(1.0, t.edge.0, t.edge.1).shadow(1.0, 4.0, t.shadow.alpha(0.18))
}

/// A field pressed into the glass.
pub fn sunken(el: El, t: &Theme) -> El {
    el.fill(t.well).border_gradient(1.0, t.hairline.alpha(0.03), t.hairline)
}

/// A floating surface.
pub fn overlay(t: &Theme) -> El {
    rune::col()
        .fill(t.overlay)
        .radius(14.0)
        .border_gradient(1.0, t.edge.0, t.edge.1)
        .shadow(16.0, 44.0, t.shadow)
        .transition(Transition::opacity())
}

/// The sidebar's surface when it floats over a page.
pub fn panel(el: El, t: &Theme) -> El {
    el.fill(t.panel).radius(PANEL_RADIUS).border_gradient(1.0, t.edge.0, t.edge.1).shadow(12.0, 40.0, t.shadow).shadow(
        1.0,
        4.0,
        t.shadow.alpha(0.24),
    )
}

pub fn hairline(t: &Theme) -> El {
    el().w_full().h(1.0).fill(t.hairline)
}

/// A key combination, set quietly at the end of a row.
pub fn keys(combo: &str, t: &Theme) -> El {
    text(combo).font(SMALL).color(t.muted)
}
