//! What holds for the site being shown, in one place: how it came, Shield, zoom, sound, sleep and permissions.

use auren_core::{clean_link, site};
use rune::{Align, El, ScrollSpec, Side, col, el, row, text};

use crate::command::{Command, ZoomStep};
use crate::engine::Grant;
use crate::glyph::{Glyph, glyph};
use crate::overlay::dismiss;
use crate::shield::{self, Here};
use crate::theme::{LABEL, SMALL, STRONG, Theme};
use crate::toolbar;
use crate::widgets::{button, choice, hairline, overlay, row_button, toggle};
use crate::{InternalPage, Shell};

const PANEL_W: f32 = 340.0;

/// The panel that opens from the lock beside the address.
pub fn panel(s: &Shell, at: [f32; 2], height: f32, t: &Theme) -> El {
    let tab = s.browser.active_tab();
    let (id, url) = (tab.id(), tab.location().url());
    let here = site(url);
    let page = s.pages.get(&id);
    let known = if here.is_empty() { "It was not loaded from the internet." } else { toolbar::said(tab.trust()) };
    let mut card = overlay(t)
        .key("site-panel")
        .role("dialog")
        .label("About this site")
        .w(PANEL_W)
        .padding(16.0)
        .max_h(height - at[1] - 14.0)
        .scroll(ScrollSpec::default())
        .modal_tx(true, dismiss)
        .anchored_rect([at[0], at[1], 0.0, 0.0], Side::Bottom, Align::Start, 2.0)
        .child(
            col()
                .key("site-about")
                .w_full()
                .shrink_by(0.0)
                .px(8.0)
                .pb(8.0)
                .child(
                    text(if here.is_empty() { "A file on this PC" } else { here }.to_owned()).font(STRONG).truncate(),
                )
                .child(text(known).font(SMALL).color(t.muted)),
        );

    if let Some(at_work) = Here::of(s) {
        let works = at_work.works();
        let blocked = page.map_or(0, |page| page.tally.blocked);
        let state = at_work.state();
        let about = if works && blocked > 0 { format!("{state}. {blocked} blocked") } else { state };
        let icon = if works { Glyph::Shield } else { Glyph::ShieldOff };
        card = card.child(
            line("site-shield", icon, "Shield", about, t)
                .child(row_button(
                    "site-shield-more",
                    "What Shield did".to_owned(),
                    Glyph::More,
                    t.muted,
                    Command::ShowShield,
                    t,
                ))
                .children(
                    at_work
                        .can_change()
                        .then(|| toggle("Shield on this site", works, Command::SetShieldHere(!works), t)),
                ),
        );
        card = card.children(shield::stale(s, t));
    }
    // With a peek on top the zoom is the peek's.
    if page.is_some() && s.browser.peeked().is_none() {
        let zoom = tab.view.zoom;
        let step =
            |key, label: &str, icon, step| row_button(key, label.to_owned(), icon, t.muted, Command::Zoom(step), t);
        card =
            card.child(
                line("site-zoom", Glyph::Search, "Zoom", format!("{zoom}%"), t)
                    .children((zoom != 100).then(|| {
                        button("zoom-reset", "Reset", t.text, Command::Zoom(ZoomStep::Reset), t).h(26.0).px(10.0)
                    }))
                    .child(step("zoom-out", "Zoom out", Glyph::Minus, ZoomStep::Out))
                    .child(step("zoom-in", "Zoom in", Glyph::Plus, ZoomStep::In)),
            );
    }
    if let Some(page) = page {
        let (icon, state) = match (page.muted, page.playing) {
            (true, _) => (Glyph::Muted, "This tab is muted"),
            (false, true) => (Glyph::Sound, "Playing now"),
            (false, false) => (Glyph::Sound, "This tab may play sound"),
        };
        card = card.child(line("site-sound", icon, "Sound", state.to_owned(), t).child(toggle(
            "Sound in this tab",
            !page.muted,
            Command::SetMuted(id, !page.muted),
            t,
        )));
    }
    // A private tab's site is not written down.
    if !here.is_empty() && !tab.private() {
        let awake = s.browser.library.is_awake(here);
        let state = if awake { "Its tabs are never put to sleep" } else { "Its tabs may sleep in the background" };
        card = card.child(line("site-awake", Glyph::Moon, "Keep awake", state.to_owned(), t).child(toggle(
            "Keep this site awake",
            awake,
            Command::SetAwake(here.to_owned(), !awake),
            t,
        )));
    }

    if !here.is_empty() {
        card = card.child(divider(t)).child(permissions(s, here, tab.private(), t));
    }
    card = card.child(divider(t)).child(choice(
        "copy-address",
        Glyph::Page,
        "Copy address",
        t.text,
        Command::CopyAddress(id),
        t,
    ));
    if let Some((_, names)) = clean_link(url) {
        let shown =
            if names.len() > 2 { format!("{} and {} more", names[0], names.len() - 1) } else { names.join(", ") };
        let label = format!("Copy without {shown}");
        card = card.child(choice("copy-clean", Glyph::Page, &label, t.text, Command::CopyCleanAddress(id), t));
    }
    let clear = url.starts_with("http") && page.is_some();
    card.children(
        clear
            .then(|| choice("clear-site", Glyph::Close, "Clear this site’s data", t.danger, Command::ClearThisSite, t)),
    )
}

fn divider(t: &Theme) -> El {
    el().w_full().shrink_by(0.0).py(8.0).child(hairline(t))
}

/// What something is and how it stands. What changes it goes at the end.
fn line(key: &'static str, icon: Glyph, title: &'static str, state: String, t: &Theme) -> El {
    row().key(key).w_full().h(44.0).shrink_by(0.0).pl(8.0).gap(8.0).center_y().child(glyph(icon, t.muted)).child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .pl(2.0)
            .child(text(title).font(LABEL).color(t.text).truncate())
            .child(text(state).font(SMALL).color(t.muted).truncate()),
    )
}

/// What the site was allowed or refused, each to be changed on the spot.
fn permissions(s: &Shell, here: &str, private: bool, t: &Theme) -> El {
    let told = |words: &'static str| text(words).font(SMALL).color(t.muted).wrap().px(8.0);
    let list = col().key("site-permissions").role("group").label("Permissions").w_full().shrink_by(0.0);
    if private {
        return list.child(told("What you allow in a private tab is not written down, and not listed here."));
    }
    let grants: Vec<&Grant> = s.grants.iter().flatten().filter(|grant| site(&grant.origin) == here).collect();
    let list =
        if grants.is_empty() {
            list.child(told("Nothing is allowed or blocked for good. The site has to ask."))
        } else {
            grants.into_iter().enumerate().fold(list, |list, (i, grant)| {
                let set = |allowed| Command::SetGrant(grant.origin.clone(), grant.permission, allowed);
                let name = grant.permission.name();
                list.child(
                    row()
                        .key(format!("site-grant-{i}"))
                        .w_full()
                        .h(44.0)
                        .pl(8.0)
                        .gap(8.0)
                        .center_y()
                        .child(
                            col().grow(1.0).min_w(0.0).child(text(name).font(LABEL).color(t.text).truncate()).child(
                                text(if grant.allowed { "Allowed" } else { "Blocked" }).font(SMALL).color(t.muted),
                            ),
                        )
                        .child(button("reset", "Ask again", t.text, set(None), t).h(26.0).px(10.0))
                        .child(toggle(name, grant.allowed, set(Some(!grant.allowed)), t)),
                )
            })
        };
    let all = Command::ShowPage(InternalPage::Permissions);
    list.child(choice("all-permissions", Glyph::Settings, "Permissions of all sites", t.text, all, t).mt(4.0))
}
