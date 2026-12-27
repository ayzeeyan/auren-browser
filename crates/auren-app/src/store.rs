//! The profile on disk: two JSON files and the icons of sites, each replaced whole.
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
use auren_ui::Icon;
use serde::Serialize;
use serde::de::DeserializeOwned;

const SESSION: &str = "session.json";
const LIBRARY: &str = "library.json";
const ICONS: &str = "icons.bin";

pub struct Store {
    session: Written,
    library: Written,
    icons: PathBuf,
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
            icons: dir.join(ICONS),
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

    fn save_icons(&mut self, icons: &[(&str, &Icon)]) {
        if let Some((sender, _)) = &self.writer {
            sender.send((self.icons.clone(), encode_icons(icons))).ok();
        }
    }
}

/// Icons are only a convenience, so a file that makes no sense counts as empty.
pub fn icons(dir: &Path) -> Vec<(String, Icon)> {
    decode_icons(&fs::read(dir.join(ICONS)).unwrap_or_default())
}

/// The first bytes of the file, with its version.
const MARK: &[u8] = b"auren icons 1\n";
/// The most icons kept, and the longest side of one.
const MOST_ICONS: usize = 256;
const LARGEST_ICON: u32 = 64;

/// For each: the length of the site's name, its name, width, height and pixels.
fn encode_icons(icons: &[(&str, &Icon)]) -> Vec<u8> {
    let mut out = MARK.to_vec();
    let fits = |icon: &Icon| icon.width <= LARGEST_ICON && icon.height <= LARGEST_ICON;
    for (site, icon) in icons.iter().filter(|(site, icon)| site.len() < 256 && fits(icon)).take(MOST_ICONS) {
        out.push(site.len() as u8);
        out.extend(site.as_bytes());
        out.extend([icon.width as u8, icon.height as u8]);
        out.extend(&icon.rgba);
    }
    out
}

fn decode_icons(bytes: &[u8]) -> Vec<(String, Icon)> {
    let mut out = Vec::new();
    let Some(mut rest) = bytes.strip_prefix(MARK) else { return out };
    let mut take = |len: usize| {
        let (taken, left) = rest.split_at_checked(len)?;
        rest = left;
        Some(taken)
    };
    let mut next = || {
        let len = take(1)?[0];
        let site = String::from_utf8(take(len.into())?.to_vec()).ok()?;
        let size = take(2)?;
        let (width, height) = (u32::from(size[0]), u32::from(size[1]));
        if !(1..=LARGEST_ICON).contains(&width) || !(1..=LARGEST_ICON).contains(&height) {
            return None;
        }
        Some((site, Icon { width, height, rgba: take((width * height * 4) as usize)?.to_vec() }))
    };
    while out.len() < MOST_ICONS
        && let Some(icon) = next()
    {
        out.push(icon);
    }
    out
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
    fn icons_come_back_and_a_damaged_file_is_harmless() {
        let icon = Icon { width: 2, height: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        let bytes = encode_icons(&[("a.example", &icon), ("b.example", &icon)]);
        let all = vec![("a.example".to_owned(), icon.clone()), ("b.example".to_owned(), icon)];
        assert_eq!(decode_icons(&bytes), all);
        for len in 0..bytes.len() {
            assert!(all.starts_with(&decode_icons(&bytes[..len])));
        }
        assert!(decode_icons(b"auren icons 1\n\x01a\xff\xff").is_empty());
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
