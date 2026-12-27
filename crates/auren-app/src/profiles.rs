//! The profiles on this PC: folders that share nothing.
//!
//! The first profile is the folder Auren has always used, so nobody's data had to move. Every other one has a
//! folder of its own under `Profiles`, with its own session, library, Shield and engine data. A window belongs to
//! one profile, and each open profile is a process of its own.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use auren_ui::Profile;
use serde::{Deserialize, Serialize};

const LIST: &str = "profiles.json";
const FOLDER: &str = "Profiles";
const LOCK: &str = "in-use";
/// Says to a new process which profile it is for.
const ASKED: &str = "AUREN_PROFILE";
/// The id of the first profile.
const FIRST: &str = "first";
const MOST: usize = 24;
const LONGEST_NAME: usize = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    id: String,
    name: String,
    accent: u8,
}

impl Default for Entry {
    fn default() -> Self {
        Self { id: FIRST.to_owned(), name: "Personal".to_owned(), accent: 0 }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct List {
    version: u32,
    profiles: Vec<Entry>,
}

/// Shows that a profile is open, for as long as it is held.
pub struct Claim {
    _file: File,
}

/// Claims a profile's folder, or says which process has it.
pub fn claim(dir: &Path) -> Result<Claim, Option<u32>> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    fs::create_dir_all(dir).map_err(|_| None)?;
    let path = dir.join(LOCK);
    let file = File::options().write(true).create(true).truncate(false).share_mode(SHARE_READ).open(&path);
    match file {
        Ok(mut file) => {
            // The process is written so that a second one can bring this one's window up.
            let id = std::process::id().to_string();
            file.set_len(0).and_then(|()| file.write_all(id.as_bytes())).ok();
            Ok(Claim { _file: file })
        }
        Err(_) => {
            const SHARE_ALL: u32 = 7;
            let mut id = String::new();
            let read = File::options().read(true).share_mode(SHARE_ALL).open(&path);
            read.and_then(|mut file| file.read_to_string(&mut id)).ok();
            Err(id.trim().parse().ok())
        }
    }
}

/// Whether what is there only looks like a claim because nothing can be written there at all.
pub fn unwritable(dir: &Path) -> bool {
    let probe = dir.join("probe.tmp");
    let failed = File::create(&probe).is_err();
    fs::remove_file(probe).ok();
    failed
}

pub struct Profiles {
    root: PathBuf,
    here: String,
}

impl Profiles {
    /// The profile this process was asked for, or the first one.
    pub fn open(root: PathBuf) -> Self {
        let asked = std::env::var(ASKED).unwrap_or_default();
        let known = read(&root).iter().any(|entry| entry.id == asked);
        Self { root, here: if known { asked } else { FIRST.to_owned() } }
    }

    pub fn dir(&self) -> PathBuf {
        self.dir_of(&self.here)
    }

    fn dir_of(&self, id: &str) -> PathBuf {
        if id == FIRST { self.root.clone() } else { self.root.join(FOLDER).join(id) }
    }

    /// Changes the list. Another process may have changed it since, so it is read again, and only one process at a
    /// time gets to do this.
    fn change<T>(&self, change: impl FnOnce(&mut Vec<Entry>) -> Result<T, String>) -> Result<T, String> {
        let guard = self.root.join("profiles.lock");
        let started = Instant::now();
        let _held = loop {
            use std::os::windows::fs::OpenOptionsExt;
            match File::options().write(true).create(true).truncate(false).share_mode(0).open(&guard) {
                Ok(file) => break file,
                Err(_) if started.elapsed() < Duration::from_secs(2) => std::thread::sleep(Duration::from_millis(20)),
                Err(error) => return Err(format!("The list of profiles cannot be changed. {error}")),
            }
        };
        let mut profiles = read(&self.root);
        let done = change(&mut profiles)?;
        let bytes = serde_json::to_vec_pretty(&List { version: 1, profiles }).map_err(|error| error.to_string())?;
        crate::store::replace(&self.root.join(LIST), &bytes)
            .map_err(|error| format!("The list of profiles cannot be saved. {error}"))?;
        Ok(done)
    }
}

/// Ids become folders, so nothing but letters and digits is let through.
fn sound(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn read(root: &Path) -> Vec<Entry> {
    let path = root.join(LIST);
    let list = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<List>(&bytes).unwrap_or_else(|error| {
            eprintln!("auren: the list of profiles is damaged: {error}");
            fs::copy(&path, path.with_extension("unreadable")).ok();
            // The folders are still there, so the profiles are too.
            let found = fs::read_dir(root.join(FOLDER)).into_iter().flatten().flatten();
            let ids = found.filter_map(|folder| folder.file_name().into_string().ok());
            let entry = |id: String| Entry { name: "Recovered profile".to_owned(), id, accent: 3 };
            List { version: 1, profiles: ids.map(entry).collect() }
        }),
        Err(_) => List::default(),
    };
    let mut profiles: Vec<Entry> = Vec::new();
    for mut entry in list.profiles.into_iter().take(MOST) {
        if sound(&entry.id) && !profiles.iter().any(|known| known.id == entry.id) {
            entry.name = clean(&entry.name).unwrap_or_else(|| "Profile".to_owned());
            profiles.push(entry);
        }
    }
    if !profiles.iter().any(|entry| entry.id == FIRST) {
        profiles.insert(0, Entry::default());
    }
    profiles
}

fn clean(name: &str) -> Option<String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(LONGEST_NAME).collect();
    (!name.is_empty()).then_some(name)
}

impl auren_ui::Profiles for Profiles {
    fn list(&self) -> Vec<Profile> {
        read(&self.root)
            .into_iter()
            .map(|entry| Profile {
                here: entry.id == self.here,
                first: entry.id == FIRST,
                id: entry.id,
                name: entry.name,
                accent: entry.accent,
            })
            .collect()
    }

    fn create(&mut self, name: &str) -> Result<String, String> {
        let name = clean(name).ok_or("A profile needs a name.")?;
        self.change(|profiles| {
            if profiles.len() >= MOST {
                return Err(format!("There can be {MOST} profiles."));
            }
            let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            let id = format!("p{:x}", since.as_nanos());
            fs::create_dir_all(self.dir_of(&id)).map_err(|error| format!("The profile cannot be made. {error}"))?;
            profiles.push(Entry { id: id.clone(), name, accent: profiles.len() as u8 });
            Ok(id)
        })
    }

    fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        let Some(name) = clean(name) else { return Ok(()) };
        self.change(|profiles| {
            profiles.iter_mut().filter(|entry| entry.id == id).for_each(|entry| entry.name.clone_from(&name));
            Ok(())
        })
    }

    fn set_accent(&mut self, id: &str, accent: u8) -> Result<(), String> {
        self.change(|profiles| {
            profiles.iter_mut().filter(|entry| entry.id == id).for_each(|entry| entry.accent = accent);
            Ok(())
        })
    }

    fn remove(&mut self, id: &str) -> Result<(), String> {
        if id == FIRST || id == self.here || !sound(id) {
            return Err("This profile cannot be removed from here.".to_owned());
        }
        self.change(|profiles| {
            if !profiles.iter().any(|entry| entry.id == id) {
                return Ok(());
            }
            let dir = self.dir_of(id);
            match claim(&dir) {
                Ok(claim) => drop(claim),
                Err(_) => return Err("Close this profile's window first.".to_owned()),
            }
            match fs::remove_dir_all(&dir) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("Some of it could not be removed. {error}"));
                }
                _ => {}
            }
            profiles.retain(|entry| entry.id != id);
            Ok(())
        })
    }

    fn open(&mut self, id: &str) -> Result<(), String> {
        if !sound(id) {
            return Err("There is no such profile.".to_owned());
        }
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        Command::new(exe).env(ASKED, id).spawn().map(drop).map_err(|error| format!("It could not be opened. {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auren_ui::Profiles as _;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("auren-profiles-{name}-{}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn at(root: &Path) -> Profiles {
        Profiles { root: root.to_owned(), here: FIRST.to_owned() }
    }

    #[test]
    fn the_first_profile_is_the_folder_there_always_was() {
        let root = scratch("first");
        fs::write(root.join("session.json"), "{}").unwrap();
        let profiles = at(&root);
        assert_eq!(profiles.dir(), root);
        assert_eq!(profiles.list().len(), 1);
        assert!(!root.join(LIST).exists(), "looking writes nothing");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn profiles_are_made_changed_and_removed() {
        let root = scratch("change");
        let mut profiles = at(&root);
        let work = profiles.create("  Work ").unwrap();
        assert!(profiles.create(" \n").is_err());
        profiles.rename(&work, "Office").unwrap();
        profiles.set_accent(&work, 5).unwrap();
        let list = at(&root).list();
        assert_eq!((list[1].name.as_str(), list[1].accent, list[1].here), ("Office", 5, false));
        let dir = profiles.dir_of(&work);
        fs::write(dir.join("session.json"), "{}").unwrap();
        // Open somewhere, it stays.
        let claim = claim(&dir).ok().unwrap();
        assert!(profiles.remove(&work).is_err() && dir.exists());
        drop(claim);
        profiles.remove(&work).unwrap();
        assert!(!dir.exists() && profiles.list().len() == 1);
        for id in [FIRST, "..", "../..", "", "a/b", "C:"] {
            assert!(profiles.remove(id).is_err(), "{id}");
            assert!(root.exists());
        }
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_profile_is_open_once() {
        let root = scratch("claim");
        let first = claim(&root).ok().unwrap();
        assert_eq!(claim(&root).err(), Some(Some(std::process::id())), "and says by whom");
        drop(first);
        assert!(claim(&root).is_ok());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_damaged_list_loses_no_profile() {
        let root = scratch("damaged");
        let work = at(&root).create("Work").unwrap();
        for text in ["{ no", r#"{"profiles":[{"id":"../../x","name":"Bad"}]}"#] {
            fs::write(root.join(LIST), text).unwrap();
            let ids: Vec<String> = at(&root).list().into_iter().map(|p| p.id).collect();
            assert!(!ids.iter().any(|id| id.contains('.')));
            assert_eq!(ids[0], FIRST);
            assert_eq!(ids.contains(&work), text == "{ no");
        }
        fs::remove_dir_all(root).ok();
    }
}
