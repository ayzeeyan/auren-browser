//! What can be carried to another profile or PC in one file, and taken in again.

use serde::{Deserialize, Serialize};

use crate::{Browser, Preferences, SessionFile, Workset};

/// Settings, worksets, or the open tabs. A file may hold any of them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Portable {
    /// Says that this is a file of Auren's.
    auren: String,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    preferences: Option<Preferences>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "crate::workset::forgiving")]
    worksets: Vec<Workset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<SessionFile>,
}

/// What came of taking a file in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    pub settings: bool,
    pub worksets: usize,
    pub tabs: usize,
}

const NAME: &str = "portable";

impl Portable {
    pub const VERSION: u32 = 1;

    /// Whether this Auren can take the file in.
    pub fn check(&self) -> Result<(), &'static str> {
        if self.auren != NAME {
            Err("This is not a file Auren saved for taking along.")
        } else if self.version > Self::VERSION {
            Err("A newer Auren saved this file.")
        } else {
            Ok(())
        }
    }
}

impl Browser {
    /// Settings and worksets. Folders and pictures of this PC are left out: they mean nothing elsewhere.
    pub fn portable_settings(&self) -> Portable {
        let mut preferences = self.prefs.clone();
        preferences.wallpaper = None;
        preferences.download_folder = None;
        Portable {
            auren: NAME.to_owned(),
            version: Portable::VERSION,
            preferences: Some(preferences),
            worksets: self.library.worksets.clone(),
            session: None,
        }
    }

    /// The open tabs, private ones aside.
    pub fn portable_tabs(&self) -> Portable {
        let session = self.session().only_tabs();
        Portable { auren: NAME.to_owned(), version: Portable::VERSION, session: Some(session), ..Portable::default() }
    }

    /// Takes a file in. Settings are replaced; worksets and tabs come beside those there are. A note that is here stays:
    /// somebody wrote it, and nothing would bring it back.
    pub fn take_in(&mut self, file: Portable) -> Result<Taken, &'static str> {
        file.check()?;
        let mut taken = Taken::default();
        if let Some(mut preferences) = file.preferences {
            preferences.wallpaper = self.prefs.wallpaper.take();
            preferences.download_folder = self.prefs.download_folder.take();
            if !self.prefs.notes.trim().is_empty() {
                preferences.notes = std::mem::take(&mut self.prefs.notes);
            }
            self.prefs = preferences.repaired();
            taken.settings = true;
        }
        for set in file.worksets.into_iter().filter_map(Workset::repaired) {
            if !self.library.worksets.contains(&set) && self.library.add_workset(set).is_some() {
                taken.worksets += 1;
            }
        }
        if let Some(session) = file.session {
            taken.tabs = self.open_session(session);
        }
        Ok(taken)
    }
}
