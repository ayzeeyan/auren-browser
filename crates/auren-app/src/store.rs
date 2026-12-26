//! The profile on disk: two JSON files, each replaced whole.
//!
//! Writing goes to a temporary file that is flushed and then renamed over the old one, on a thread
//! of its own, so a crash leaves the old file or the new one and the interface never waits. A file
//! that cannot be read is set aside, not overwritten.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;

use auren_core::{Browser, LibraryFile, SessionFile};
use serde::Serialize;
use serde::de::DeserializeOwned;

const SESSION: &str = "session.json";
const LIBRARY: &str = "library.json";

pub struct Store {
    session: Written,
    library: Written,
    writer: Option<(Sender<Job>, JoinHandle<()>)>,
}

/// A file and what it should hold.
type Job = (PathBuf, Vec<u8>);

struct Written {
    path: PathBuf,
    last: Vec<u8>,
}

/// This build's data directory: `AUREN_DATA`, or `Auren Dev` under the user's local app data.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("AUREN_DATA") {
        return Some(dir.into());
    }
    std::env::var_os("LOCALAPPDATA").map(|dir| Path::new(&dir).join("Auren Dev"))
}

impl Store {
    pub fn open(dir: &Path) -> io::Result<(Self, Browser)> {
        fs::create_dir_all(dir)?;
        let session_path = dir.join(SESSION);
        let library_path = dir.join(LIBRARY);
        let session = read(&session_path, SessionFile::VERSION, |f: &SessionFile| f.version);
        let library = read(&library_path, LibraryFile::VERSION, |f: &LibraryFile| f.version);
        let (sender, jobs) = channel::<Job>();
        let writer = std::thread::Builder::new().name("auren-store".into()).spawn(move || {
            for (path, bytes) in jobs {
                if let Err(error) = replace(&path, &bytes) {
                    eprintln!("auren: cannot save {}: {error}", path.display());
                }
            }
        })?;
        let store = Self {
            session: Written { path: session_path, last: Vec::new() },
            library: Written { path: library_path, last: Vec::new() },
            writer: Some((sender, writer)),
        };
        Ok((store, Browser::restore(session, library)))
    }

    fn write(&mut self, browser: &Browser) {
        let Some((sender, _)) = &self.writer else { return };
        send(sender, &mut self.session, &browser.session());
        send(sender, &mut self.library, &browser.library_file());
    }
}

impl auren_ui::Store for Store {
    fn save(&mut self, browser: &Browser) {
        self.write(browser);
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        // Closing the channel lets the writer finish what it has and stop.
        if let Some((sender, writer)) = self.writer.take() {
            drop(sender);
            writer.join().ok();
        }
    }
}

/// Queues `value` unless it is what was written last.
fn send(sender: &Sender<Job>, file: &mut Written, value: &impl Serialize) {
    match serde_json::to_vec(value) {
        Ok(bytes) if bytes != file.last => {
            file.last.clone_from(&bytes);
            sender.send((file.path.clone(), bytes)).ok();
        }
        Ok(_) => {}
        Err(error) => eprintln!("auren: cannot encode {}: {error}", file.path.display()),
    }
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path)
}

/// Reads a file, or starts afresh. Files that are damaged, or written by a newer Auren, are kept
/// beside the new one as `.unreadable`.
fn read<T: DeserializeOwned + Default>(path: &Path, version: u32, version_of: fn(&T) -> u32) -> T {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("auren: cannot read {}: {error}", path.display());
            }
            return T::default();
        }
    };
    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) if version_of(&value) <= version => return value,
        Ok(value) => eprintln!("auren: {} has newer version {}", path.display(), version_of(&value)),
        Err(error) => eprintln!("auren: {} is damaged: {error}", path.display()),
    }
    if let Err(error) = fs::rename(path, path.with_extension("unreadable")) {
        eprintln!("auren: cannot set {} aside: {error}", path.display());
    }
    T::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use auren_core::Location;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("auren-store-{name}-{}", std::process::id()));
            fs::remove_dir_all(&dir).ok();
            Self(dir)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn saves_and_restores() {
        let dir = Dir::new("roundtrip");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        browser.open_tab(Location::from_url("https://example.com").unwrap());
        browser.library.toggle_bookmark("https://example.com", "Example");
        store.write(&browser);
        drop(store);
        let (_store, restored) = Store::open(&dir.0).unwrap();
        assert_eq!(restored.session(), browser.session());
        assert_eq!(restored.library, browser.library);
        assert!(!dir.0.join("session.tmp").exists());
    }

    #[test]
    fn damaged_and_newer_files_are_set_aside() {
        for content in ["{ not json", r#"{"version": 999}"#, ""] {
            let dir = Dir::new("damaged");
            fs::create_dir_all(&dir.0).unwrap();
            fs::write(dir.0.join(SESSION), content).unwrap();
            let (_store, browser) = Store::open(&dir.0).unwrap();
            assert_eq!(browser.check(), Ok(()));
            assert_eq!(fs::read_to_string(dir.0.join("session.unreadable")).unwrap(), content);
        }
    }

    #[test]
    fn unchanged_state_is_not_written_again() {
        let dir = Dir::new("unchanged");
        let (mut store, browser) = Store::open(&dir.0).unwrap();
        store.write(&browser);
        store.write(&browser);
        drop(store);
        let (mut store, browser) = Store::open(&dir.0).unwrap();
        store.write(&browser);
        let first = store.session.last.clone();
        store.write(&browser);
        assert_eq!(store.session.last, first);
    }
}
