//! The few controls every surface shares.

use std::f32::consts::PI;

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

/// A line of a panel that does something when pressed.
pub fn choice(key: &'static str, icon: Glyph, label: &str, ink: Color, command: Command, t: &Theme) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .w_full()
        .h(32.0)
        .shrink_by(0.0)
        .px(8.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .hover(t.hover)
        .press(t.press)
        .on_press(runs(command))
        .child(glyph(icon, if ink == t.text { t.muted } else { ink }))
        .child(text(label.to_owned()).font(LABEL).color(ink).truncate())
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

/// A raised piece of glass: lit from above, with light on its edge and a soft shadow where it touches.
pub fn glass(el: El, t: &Theme) -> El {
    lit(el, t).shadow(1.0, 2.0, t.shadow.alpha(0.16)).shadow(3.0, 10.0, t.shadow.alpha(0.14))
}

/// The same within something that cuts off what reaches out of it, where a wide shadow would end in a straight line.
pub fn slab(el: El, t: &Theme) -> El {
    lit(el, t).shadow(1.0, 2.5, t.shadow.alpha(0.22))
}

fn lit(el: El, t: &Theme) -> El {
    let el = if t.glows { el.linear_gradient(PI, [(0.0, t.lit.0), (1.0, t.lit.1)]) } else { el.fill(t.raised) };
    rim(el, 1.0, t)
}

/// The edge of glass, brightest where light from the upper left meets it and caught again at the far
/// corner.
pub fn rim(el: El, strength: f32, t: &Theme) -> El {
    let (high, low) = t.edge;
    if !t.glows {
        return el.border(1.0, high);
    }
    let of = |ink: Color, share: f32| ink.alpha(ink.a * share * strength);
    let stops = [(0.0, of(high, 1.0)), (0.32, of(high, 0.42)), (0.72, of(low, 1.0)), (1.0, of(high, 0.36))];
    el.border_linear_gradient(1.0, PI * 0.86, stops)
}

/// What a tall pane shows of the light on it. Lies under the pane's own contents.
pub fn sheen(t: &Theme) -> El {
    let (light, shade) = t.sheen;
    let stops = [(0.0, light), (0.16, light.alpha(light.a * 0.35)), (0.42, light.alpha(0.0)), (1.0, shade)];
    el().key("sheen").absolute(0.0, 0.0).w_full().h_full().linear_gradient(PI, stops).inert()
}

/// A field pressed into the glass.
pub fn sunken(el: El, t: &Theme) -> El {
    el.fill(t.well).border_gradient(1.0, t.hairline.alpha(0.03), t.hairline)
}

/// A floating surface.
pub fn overlay(t: &Theme) -> El {
    let card = rune::col()
        .fill(t.overlay)
        .radius(14.0)
        .shadow(16.0, 44.0, t.shadow)
        .shadow(2.0, 6.0, t.shadow.alpha(0.2))
        .transition(Transition::opacity());
    rim(card, 0.8, t)
}

/// The sidebar's surface when it floats over a page.
pub fn panel(el: El, t: &Theme) -> El {
    rim(el.fill(t.panel).radius(PANEL_RADIUS), 1.0, t).shadow(14.0, 48.0, t.shadow.alpha(t.shadow.a * 0.8)).shadow(
        2.0,
        8.0,
        t.shadow.alpha(t.shadow.a * 0.45),
    )
}

pub fn hairline(t: &Theme) -> El {
    el().w_full().h(1.0).fill(t.hairline)
}

/// A key combination, set quietly at the end of a row.
pub fn keys(combo: &str, t: &Theme) -> El {
    text(combo).font(SMALL).color(t.muted)
}
