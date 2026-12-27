//! The profiles on this PC: what the interface asks of them, and the page they are managed on.

use auren_core::Workspace;
use rune::{El, Tx, col, el, row, spacer, text};

use crate::command::Command;
use crate::glyph::Glyph;
use crate::pages::{heading, page as frame, retitle_row, section};
use crate::theme::{BODY, LABEL, RADIUS, SMALL, STRONG, Theme};
use crate::widgets::{button, field, row_button, runs};
use crate::{Retitled, Shell};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub accent: u8,
    /// This window's.
    pub here: bool,
    /// The one there has always been, which cannot be removed.
    pub first: bool,
}

/// Where profiles are kept. What goes wrong is said in words for the person.
pub trait Profiles {
    fn list(&self) -> Vec<Profile>;
    /// Makes a profile and gives its id.
    fn create(&mut self, name: &str) -> Result<String, String>;
    fn rename(&mut self, id: &str, name: &str) -> Result<(), String>;
    fn set_accent(&mut self, id: &str, accent: u8) -> Result<(), String>;
    /// Removes a profile with everything in it, unless it is open.
    fn remove(&mut self, id: &str) -> Result<(), String>;
    /// Opens a profile's window, or brings it up.
    fn open(&mut self, id: &str) -> Result<(), String>;
}

/// The first letter of a profile on its colour.
pub fn avatar(profile: &Profile, size: f32, t: &Theme) -> El {
    let letter = profile.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let style = if size > 30.0 { STRONG } else { SMALL };
    el().size(size, size)
        .shrink_by(0.0)
        .center()
        .radius(size / 2.0)
        .fill(t.workspace(profile.accent).alpha(0.24))
        .border(1.0, t.workspace(profile.accent).alpha(0.6))
        .child(text(letter).font(style).color(t.workspace(profile.accent)))
}

/// Which profile this window belongs to, once there is more than one.
pub fn sign(s: &Shell, t: &Theme) -> Option<El> {
    let here = s.people.iter().find(|profile| profile.here).filter(|_| s.people.len() > 1)?;
    Some(
        el().key("profile")
            .role("button")
            .label(format!("Profile: {}", here.name))
            .help(here.name.clone())
            .focusable(true)
            .press_on_return()
            .size(32.0, 32.0)
            .center()
            .radius(RADIUS)
            .hover(t.hover)
            .press(t.press)
            .on_press(runs(Command::ShowPage(auren_core::InternalPage::Profiles)))
            .child(avatar(here, 22.0, t)),
    )
}

pub fn page(s: &Shell, t: &Theme) -> El {
    frame("Profiles", |mut column| {
        column = column.child(heading("Profiles", t)).child(
            text(
                "Each profile has its own tabs, history, bookmarks, settings, Shield, and sign-ins on websites, in a \
                 window of its own. It is not a lock: whoever uses this Windows account can open all of them.",
            )
            .font(LABEL)
            .color(t.muted)
            .wrap()
            .mt(8.0)
            .mb(12.0),
        );
        column = column.children(s.people.iter().map(|profile| one(s, profile, t)));
        if s.profiles.is_some() {
            column = column.child(section("New profile", t)).child(
                row()
                    .w_full()
                    .mt(8.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        row()
                            .h(36.0)
                            .px(12.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .center_y()
                            .radius(10.0)
                            .fill(t.field)
                            .border(1.0, t.hairline)
                            .child(
                                field(&s.new_profile, "new-profile", "Name of the new profile", LABEL, t)
                                    .grow(1.0)
                                    .min_h(24.0)
                                    .placeholder("Work, for example", t.muted)
                                    .on_submit(|s: &mut Shell, tx: &mut Tx| s.run(Command::CreateProfile, tx))
                                    .on_edit(|s: &mut Shell| &mut s.new_profile),
                            ),
                    )
                    .child(button("create-profile", "Create and open", t.text, Command::CreateProfile, t)),
            );
        }
        if !s.profile_says.is_empty() {
            let says = text(s.profile_says.clone()).key("profile-says").role("status");
            column = column.child(says.font(LABEL).color(t.muted).wrap().mt(12.0));
        }
        column
    })
}

fn one(s: &Shell, profile: &Profile, t: &Theme) -> El {
    if let Some((Retitled::Profile(id), edit)) = &s.retitle
        && *id == profile.id
    {
        return retitle_row(edit, Glyph::Person, "Profile name", t).mt(4.0);
    }
    let does =
        |key, verb: &str, icon, command| row_button(key, format!("{verb} {}", profile.name), icon, t.muted, command, t);
    let next = (profile.accent + 1) % Workspace::ACCENTS;
    let mut line = row()
        .key(format!("profile-{}", profile.id))
        .w_full()
        .py(10.0)
        .px(12.0)
        .gap(12.0)
        .mt(4.0)
        .center_y()
        .radius(RADIUS)
        .fill(t.field)
        .child(avatar(profile, 36.0, t))
        .child(col().min_w(0.0).child(text(profile.name.clone()).font(BODY).color(t.text).truncate()).child(
            text(if profile.here { "This window" } else { "Has a window of its own" }).font(SMALL).color(t.muted),
        ))
        .child(spacer());
    if !profile.here {
        line = line.child(button("open-profile", "Open", t.text, Command::OpenProfile(profile.id.clone()), t).h(28.0));
    }
    line = line
        .child(does(
            "profile-colour",
            "Change the colour of",
            Glyph::Theme,
            Command::SetProfileAccent(profile.id.clone(), next),
        ))
        .child(does("rename-profile", "Rename", Glyph::Edit, Command::RenameProfile(profile.id.clone())));
    if !profile.first && !profile.here {
        let remove = Command::RemoveProfile(profile.id.clone(), profile.name.clone());
        line = line.child(does("remove-profile", "Remove", Glyph::Close, remove));
    }
    line
}
