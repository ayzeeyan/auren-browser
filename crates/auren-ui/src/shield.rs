//! What Shield does, shown and set.
use rune::El;

use crate::Shell;
use crate::pages::{heading, page as frame};
use crate::theme::Theme;

pub fn page(_: &Shell, t: &Theme) -> El {
    frame("Auren Shield", |column| column.child(heading("Auren Shield", t)))
}
