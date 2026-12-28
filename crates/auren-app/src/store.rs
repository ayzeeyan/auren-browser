//! The profile on disk: two JSON files and the icons of sites, each replaced whole.
//!
//! Writing goes to a temporary file that is flushed and then renamed over the old one, on a thread
//! of its own, so a crash leaves the old file or the new one and the interface never waits. A file
//! that cannot be read is set aside, not overwritten, and the person is told.
//!
//! The first start of a day also keeps a copy of the session as the day before left it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use auren_core::{Browser, Library, LibraryFile, Portable, SessionFile, Taken};
use auren_ui::Icon;
use serde::de::DeserializeOwned;

const SESSION: &str = "session.json";
const LIBRARY: &str = "library.json";
const ICONS: &str = "icons.bin";

pub struct Store {
    /// Bookmarks and history as they were last sent to be written. They are large and seldom change.
    library: Option<Library>,
    snapshots: PathBuf,
    writer: Option<(Sender<Job>, JoinHandle<()>)>,
    /// What went wrong and has not been told yet.
    trouble: Arc<Mutex<Option<String>>>,
    /// The library could not be written, and has to be sent again although it is the same.
    unwritten: Arc<AtomicBool>,
}

enum Job {
    Session(Box<SessionFile>),
    Library(Box<LibraryFile>),
    Icons(Vec<u8>),
    /// Answers once everything before it is written.
    Done(Sender<()>),
}

struct Written {
    path: PathBuf,
    last: Vec<u8>,
}

const SNAPSHOTS: &str = "snapshots";
/// How many days are kept.
const MOST_SNAPSHOTS: usize = 7;
const DAY: u64 = 24 * 3600;
/// The longest Auren waits at the end for a slow disk.
const PATIENCE: Duration = Duration::from_secs(5);
/// The largest file that is taken in.
const MOST_TAKEN: u64 = 16 * 1024 * 1024;

/// Where this build keeps everything: `AUREN_DATA`, or `Auren Dev` under the user's local app data.
pub fn root() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("AUREN_DATA") {
        return Some(dir.into());
    }
    std::env::var_os("LOCALAPPDATA").map(|dir| Path::new(&dir).join("Auren Dev"))
}

impl Store {
    pub fn open(dir: &Path) -> io::Result<(Self, Browser)> {
        fs::create_dir_all(dir)?;
        let trouble = Arc::new(Mutex::new(None));
        let snapshots = dir.join(SNAPSHOTS);
        if let Err(error) = snapshot(&dir.join(SESSION), &snapshots) {
            eprintln!("auren: cannot keep a copy of the session: {error}");
        }
        let session_path = dir.join(SESSION);
        let library_path = dir.join(LIBRARY);
        let session = read(&session_path, SessionFile::VERSION, |f: &SessionFile| f.version, &trouble)?;
        let library = read(&library_path, LibraryFile::VERSION, |f: &LibraryFile| f.version, &trouble)?;
        let (sender, jobs) = channel::<Job>();
        let unwritten = Arc::new(AtomicBool::new(false));
        let (told, again) = (trouble.clone(), unwritten.clone());
        let files = [session_path, library_path, dir.join(ICONS)];
        let writer = std::thread::Builder::new()
            .name("auren-store".into())
            .spawn(move || write_all(&jobs, files, &told, &again))?;
        let store = Self { library: None, snapshots, writer: Some((sender, writer)), trouble, unwritten };
        Ok((store, Browser::restore(session, library)))
    }

    fn write(&mut self, browser: &Browser) {
        let Some((sender, _)) = &self.writer else { return };
        sender.send(Job::Session(Box::new(browser.session()))).ok();
        if self.unwritten.swap(false, Ordering::Relaxed) || self.library.as_ref() != Some(&browser.library) {
            sender.send(Job::Library(Box::new(browser.library_file()))).ok();
            self.library = Some(browser.library.clone());
        }
    }
}

impl auren_ui::Store for Store {
    fn save(&mut self, browser: &Browser) {
        self.write(browser);
    }

    fn save_icons(&mut self, icons: &[(&str, &Icon)]) {
        if let Some((sender, _)) = &self.writer {
            sender.send(Job::Icons(encode_icons(icons))).ok();
        }
    }

    fn finish(&mut self) {
        let Some((sender, _)) = &self.writer else { return };
        let (done, wait) = channel();
        if sender.send(Job::Done(done)).is_ok() {
            wait.recv_timeout(PATIENCE).ok();
        }
    }

    fn trouble(&mut self) -> Option<String> {
        self.trouble.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    fn snapshots(&self) -> Vec<(u64, SessionFile)> {
        let mut found: Vec<_> = kept(&self.snapshots)
            .into_iter()
            .filter_map(|(day, path)| {
                let session: SessionFile = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
                (session.version <= SessionFile::VERSION && session.size().0 > 0).then_some((day * DAY, session))
            })
            .collect();
        found.reverse();
        found
    }

    fn forget_snapshots(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.snapshots)
            && error.kind() != io::ErrorKind::NotFound
        {
            tell(&self.trouble, format!("Earlier sessions could not be removed. {error}"));
        }
    }

    fn write_portable(&mut self, file: &Portable, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(file).map_err(|error| error.to_string())?;
        fs::write(path, bytes).map_err(|error| error.to_string())
    }

    fn take_in(&mut self, browser: &mut Browser, path: &Path) -> Result<Taken, String> {
        if fs::metadata(path).map_err(|error| error.to_string())?.len() > MOST_TAKEN {
            return Err("The file is too large.".to_owned());
        }
        let bytes = fs::read(path).map_err(|error| error.to_string())?;
        let file: Portable =
            serde_json::from_slice(&bytes).map_err(|_| "This is not a file Auren can read.".to_owned())?;
        browser.take_in(file).map_err(str::to_owned)
    }
}

fn tell(trouble: &Mutex<Option<String>>, what: String) {
    eprintln!("auren: {what}");
    trouble.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(what);
}

/// The copies there are, oldest first, by the day since 1970 that is their name.
fn kept(snapshots: &Path) -> Vec<(u64, PathBuf)> {
    let Ok(files) = fs::read_dir(snapshots) else { return Vec::new() };
    let mut found: Vec<_> = files
        .filter_map(|file| {
            let path = file.ok()?.path();
            (path.extension()? == "json").then_some(())?;
            Some((path.file_stem()?.to_str()?.parse().ok()?, path))
        })
        .collect();
    found.sort();
    found
}

/// Copies the session as it was last written, unless that day has a copy or it is still that day.
fn snapshot(session: &Path, snapshots: &Path) -> io::Result<()> {
    let Ok(about) = fs::metadata(session) else { return Ok(()) };
    let days = |at: SystemTime| at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() / DAY);
    let day = days(about.modified()?);
    let copy = snapshots.join(format!("{day}.json"));
    if day == days(SystemTime::now()) || copy.exists() {
        return Ok(());
    }
    fs::create_dir_all(snapshots)?;
    replace(&copy, &fs::read(session)?)?;
    let kept = kept(snapshots);
    for (_, old) in &kept[..kept.len().saturating_sub(MOST_SNAPSHOTS)] {
        fs::remove_file(old)?;
    }
    Ok(())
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

/// Writes what is sent, on a thread of its own. If the disk is slow and several versions of a file wait, only the
/// newest is written.
fn write_all(
    jobs: &Receiver<Job>,
    [session, library, icons]: [PathBuf; 3],
    trouble: &Mutex<Option<String>>,
    unwritten: &AtomicBool,
) {
    let mut session = Written { path: session, last: Vec::new() };
    let mut library = Written { path: library, last: Vec::new() };
    let mut icons = Written { path: icons, last: Vec::new() };
    while let Ok(first) = jobs.recv() {
        let (mut newest_session, mut newest_library, mut newest_icons) = (None, None, None);
        let mut waiting = Vec::new();
        for job in std::iter::once(first).chain(jobs.try_iter()) {
            match job {
                Job::Session(value) => newest_session = Some(value),
                Job::Library(value) => newest_library = Some(value),
                Job::Icons(bytes) => newest_icons = Some(bytes),
                Job::Done(answer) => waiting.push(answer),
            }
        }
        if let Some(value) = newest_library {
            unwritten.store(!library.put(serde_json::to_vec(&value), trouble), Ordering::Relaxed);
        }
        if let Some(value) = newest_session {
            session.put(serde_json::to_vec(&value), trouble);
        }
        if let Some(bytes) = newest_icons {
            icons.put(Ok(bytes), trouble);
            // Only sent when some have changed, so there is nothing to compare the next with.
            icons.last = Vec::new();
        }
        for answer in waiting {
            answer.send(()).ok();
        }
    }
}

impl Written {
    /// Writes unless it is what was written last. What failed is tried again with the next change.
    fn put(&mut self, bytes: serde_json::Result<Vec<u8>>, trouble: &Mutex<Option<String>>) -> bool {
        let written = bytes.map_err(io::Error::from).and_then(|bytes| {
            if bytes != self.last {
                replace(&self.path, &bytes)?;
                self.last = bytes;
            }
            Ok(())
        });
        if let Err(error) = &written {
            tell(trouble, format!("Auren cannot save to {}. {error}", self.path.display()));
        }
        written.is_ok()
    }
}

pub fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    patiently(|| fs::rename(&temporary, path))
}

/// Tries for up to a second, because a virus scanner or a backup can hold a file for a moment.
fn patiently<T>(work: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..20 {
        match work() {
            Err(error) if error.kind() != io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(50)),
            done => return done,
        }
    }
    work()
}

/// Reads a file, or starts afresh. Files that are damaged, or written by a newer Auren, are kept beside the new one
/// as `.unreadable`. One that cannot be read or set aside is an error, or saving would write over it.
fn read<T: DeserializeOwned + Default>(
    path: &Path,
    version: u32,
    version_of: fn(&T) -> u32,
    trouble: &Mutex<Option<String>>,
) -> io::Result<T> {
    let bytes = match patiently(|| fs::read(path)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        read => read?,
    };
    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) if version_of(&value) <= version => return Ok(value),
        Ok(value) => eprintln!("auren: {} has newer version {}", path.display(), version_of(&value)),
        Err(error) => eprintln!("auren: {} is damaged: {error}", path.display()),
    }
    // One set aside earlier stays, up to a point.
    let names = std::iter::once("unreadable".to_owned()).chain((2..10).map(|n| format!("unreadable-{n}")));
    let mut free = names.map(|name| path.with_extension(name)).filter(|aside| !aside.exists());
    let aside = free.next().unwrap_or_else(|| path.with_extension("unreadable"));
    patiently(|| fs::rename(path, &aside))?;
    tell(trouble, format!("A file of your profile could not be read, and is kept as {}.", aside.display()));
    Ok(T::default())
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

    /// Run by hand: `cargo test --release -p auren-app what_a_save_costs -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn what_a_save_costs() {
        use auren_ui::Store as _;
        let dir = Dir::new("cost");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        let address = |i: usize| format!("https://site-{}.example/a/fairly/long/path/{i}?page={i}", i % 300);
        let marks = (0..5000).map(|i| auren_core::Bookmark {
            url: address(i),
            title: format!("A bookmarked page with a title {i}"),
            folder: String::new(),
        });
        browser.library.add_bookmarks(marks.collect());
        for i in 0..2000 {
            browser.library.record_visit(&address(i), "A page somebody has been to", 1_700_000_000 + i as u64 * 4000);
        }
        for i in 0..100 {
            browser.open_tab(Location::from_url(&address(i)).unwrap());
        }
        store.save(&browser);
        store.finish();
        let mut times: Vec<f64> = (0..100)
            .map(|i| {
                let tab = browser.workspace().tabs()[i % 100].id();
                browser.select_tab(tab).unwrap();
                let start = std::time::Instant::now();
                store.save(&browser);
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("on the interface's thread: median {:.2} ms, 95% {:.2} ms", times[50], times[95]);
    }

    #[test]
    fn damaged_and_newer_files_are_set_aside() {
        for content in ["{ not json", r#"{"version": 999}"#, ""] {
            let dir = Dir::new("damaged");
            fs::create_dir_all(&dir.0).unwrap();
            fs::write(dir.0.join(SESSION), content).unwrap();
            let (mut store, browser) = Store::open(&dir.0).unwrap();
            assert!(auren_ui::Store::trouble(&mut store).is_some(), "the person is told");
            assert_eq!(browser.check(), Ok(()));
            assert_eq!(fs::read_to_string(dir.0.join("session.unreadable")).unwrap(), content);
        }
    }

    #[test]
    fn what_was_set_aside_before_stays() {
        let dir = Dir::new("aside");
        fs::create_dir_all(&dir.0).unwrap();
        for content in ["{ one", "{ two"] {
            fs::write(dir.0.join(SESSION), content).unwrap();
            drop(Store::open(&dir.0).unwrap());
        }
        let kept = |name| fs::read_to_string(dir.0.join(name)).unwrap();
        assert_eq!((kept("session.unreadable"), kept("session.unreadable-2")), ("{ one".into(), "{ two".into()));
    }

    #[test]
    fn a_file_somebody_holds_is_waited_for_and_never_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = Dir::new("held");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        browser.open_tab(Location::from_url("https://example.com").unwrap());
        store.write(&browser);
        drop(store);
        let path = dir.0.join(SESSION);
        let hold = || File::options().read(true).share_mode(0).open(&path).unwrap();
        let held = hold();
        assert!(Store::open(&dir.0).is_err(), "it does not start with nothing and save that");
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(held);
        });
        let (mut store, restored) = Store::open(&dir.0).unwrap();
        release.join().unwrap();
        assert_eq!(restored.session(), browser.session());
        let held = hold();
        browser.open_tab(Location::from_url("https://later.example").unwrap());
        store.write(&browser);
        std::thread::sleep(Duration::from_millis(200));
        drop(held);
        auren_ui::Store::finish(&mut store);
        assert_eq!(store.trouble.lock().unwrap().take(), None);
        assert!(fs::read_to_string(&path).unwrap().contains("https://later.example"));
    }

    #[test]
    fn a_library_that_could_not_be_written_is_written_later() {
        let dir = Dir::new("later");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        // A folder in its place cannot be replaced by a file.
        let path = dir.0.join(LIBRARY);
        fs::create_dir_all(path.join("in the way")).unwrap();
        browser.library.toggle_bookmark("https://a.example", "A");
        store.write(&browser);
        auren_ui::Store::finish(&mut store);
        assert!(auren_ui::Store::trouble(&mut store).is_some(), "the person is told");
        fs::remove_dir_all(&path).unwrap();
        store.write(&browser);
        auren_ui::Store::finish(&mut store);
        assert!(fs::read_to_string(&path).unwrap().contains("https://a.example"));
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
    fn what_is_saved_is_on_the_disk_once_finished() {
        use auren_ui::Store as _;
        let dir = Dir::new("finish");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        for i in 0..20 {
            browser.open_tab(Location::from_url(&format!("https://{i}.example")).unwrap());
            store.save(&browser);
        }
        store.finish();
        // The store is still there, as it is when the process ends.
        assert!(fs::read_to_string(dir.0.join(SESSION)).unwrap().contains("https://19.example"));
        assert_eq!(store.trouble(), None);
    }

    #[test]
    fn a_day_leaves_a_copy_and_a_week_is_kept() {
        use auren_ui::Store as _;
        let dir = Dir::new("snapshots");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        browser.open_tab(Location::from_url("https://old.example").unwrap());
        store.save(&browser);
        store.finish();
        let session = dir.0.join(SESSION);
        let now = SystemTime::now();
        for ago in (1..=9).rev() {
            let then = now - Duration::from_secs(ago * DAY);
            File::options().write(true).open(&session).unwrap().set_modified(then).unwrap();
            snapshot(&session, &store.snapshots).unwrap();
            snapshot(&session, &store.snapshots).unwrap();
        }
        let found = store.snapshots();
        assert_eq!(found.len(), MOST_SNAPSHOTS);
        assert!(found[0].0 > found[1].0, "the newest first");
        assert_eq!(found[0].1.size(), (1, 1));
        store.forget_snapshots();
        assert!(store.snapshots().is_empty());
        store.forget_snapshots();
        assert_eq!(store.trouble(), None);
    }

    #[test]
    fn a_file_taken_along_is_checked() {
        use auren_ui::Store as _;
        let dir = Dir::new("portable");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        let path = dir.0.join("take.json");
        browser.prefs.clock = false;
        store.write_portable(&browser.portable_settings(), &path).unwrap();
        let mut other = Browser::default();
        assert!(store.take_in(&mut other, &path).unwrap().settings && !other.prefs.clock);
        fs::write(&path, "[1, 2").unwrap();
        let before = other.clone();
        assert!(store.take_in(&mut other, &path).is_err());
        assert!(store.take_in(&mut other, &dir.0.join("missing")).is_err());
        assert_eq!(other.session(), before.session());
    }

    #[test]
    fn unchanged_state_is_not_written_again() {
        let dir = Dir::new("unchanged");
        let (mut store, mut browser) = Store::open(&dir.0).unwrap();
        let files = [SESSION, LIBRARY].map(|name| dir.0.join(name));
        store.write(&browser);
        auren_ui::Store::finish(&mut store);
        // Written again, these would come back.
        files.iter().for_each(|file| fs::remove_file(file).unwrap());
        store.write(&browser);
        auren_ui::Store::finish(&mut store);
        assert!(files.iter().all(|file| !file.exists()));
        browser.library.toggle_bookmark("https://a.example", "A");
        store.write(&browser);
        auren_ui::Store::finish(&mut store);
        assert_eq!(files.map(|file| file.exists()), [false, true], "only the one that changed");
    }
}
