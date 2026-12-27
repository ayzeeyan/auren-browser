//! The profiles on this PC.
use rune::El;

use crate::Shell;
use crate::pages::{heading, page as frame};
use crate::theme::Theme;

pub fn page(_: &Shell, t: &Theme) -> El {
    frame("Profiles", |column| column.child(heading("Profiles", t)))
}
