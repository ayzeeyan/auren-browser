//! Finding text in the page.

use auren_core::TabId;
use rune::{El, TextEdit, el, row, text};

use crate::Shell;
use crate::command::Command;
use crate::glyph::Glyph;
use crate::theme::{BODY, SMALL, Theme};
use crate::widgets::{field, overlay, row_button};

pub struct Find {
    pub tab: TabId,
    pub edit: TextEdit,
    /// What the page was last asked for.
    pub sent: String,
    pub current: usize,
    pub count: usize,
}

impl Find {
    pub fn new(tab: TabId) -> Self {
        let mut edit = TextEdit::default();
        edit.focused = true;
        Self { tab, edit, sent: String::new(), current: 0, count: 0 }
    }
}

/// The bar in the page's top right corner. The page beside it stays usable.
pub fn view(s: &Shell, t: &Theme) -> Option<El> {
    let find = s.find.as_ref().filter(|f| f.tab == s.browser.active())?;
    let found = match (find.sent.is_empty(), find.count) {
        (true, _) => String::new(),
        (false, 0) => "No matches".to_owned(),
        (false, count) => format!("{} of {count}", find.current),
    };
    let bar = overlay(t).key("find").role("search").label("Find in page").w(340.0).child(
        row()
            .key("find-row")
            .w_full()
            .h(44.0)
            .pl(14.0)
            .pr(8.0)
            .gap(4.0)
            .center_y()
            .child(
                field(&find.edit, "find-input", "Find in page", BODY, t)
                    .grow(1.0)
                    .min_w(0.0)
                    .placeholder("Find in page", t.muted)
                    .on_edit_opt(|s: &mut Shell| s.find.as_mut().map(|f| &mut f.edit)),
            )
            .child(text(found).key("found").font(SMALL).color(t.muted).mr(4.0))
            .child(row_button("previous", "Previous match".into(), Glyph::Up, t.muted, Command::FindNext(false), t))
            .child(row_button("next", "Next match".into(), Glyph::Chevron, t.muted, Command::FindNext(true), t))
            .child(row_button("close", "Close find".into(), Glyph::Close, t.muted, Command::CloseFind, t)),
    );
    let place = el().absolute(0.0, 0.0).w_full().h_full();
    Some(place.key("find-place").pr(20.0).pt(12.0).child(row().w_full().items_start().justify_end().child(bar)))
}
