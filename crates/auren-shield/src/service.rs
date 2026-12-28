//! Keeps the settings and the lists, and puts new rules in place of old ones.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::cache;
use crate::filter::{Engines, Filter, Reason};
use crate::lists::{self, CATALOGUE, List};
use crate::rules::{self, Refused, check_rule};
use crate::settings::{Counts, Level, Parts, Settings};

/// The largest list that is fetched.
pub const MOST_BYTES: usize = 24 * 1024 * 1024;
/// How old a list may get before a new version is looked for, and how soon a failed try is made again.
const STALE: u64 = 4 * 24 * 3600;
const AGAIN: u64 = 6 * 3600;
/// Nothing is fetched by itself while Auren is still busy starting.
const SETTLED: Duration = Duration::from_secs(20);

const BASIC_ADS: &str = include_str!("basic-ads.txt");
const BASIC_TRACKERS: &str = include_str!("basic-trackers.txt");
/// Rules for single sites. They count as advertising.
const SITES: &str = include_str!("sites.txt");

/// What a server answered.
pub enum Fetched {
    /// The version already here is the newest.
    Same,
    New {
        text: Vec<u8>,
        etag: Option<String>,
    },
}

/// Fetches an address over a checked connection: the address, the version that is here, and the most bytes to
/// take. It is told nothing else, so nothing about browsing can leave with it.
pub type Fetch = fn(&str, Option<&str>, usize) -> Result<Fetched, String>;

type Wake = Box<dyn Fn() + Send + Sync>;

/// A handle on Shield. Copies share one state.
#[derive(Clone)]
pub struct Shield(Arc<Inner>);

struct Inner {
    /// Where settings and lists are kept. Without it nothing is written.
    dir: Option<PathBuf>,
    fetch: Option<Fetch>,
    filter: RwLock<Arc<Filter>>,
    state: Mutex<State>,
    /// Told once the first rules are in place.
    settled: Condvar,
    /// Held while rules are compiled or lists changed, so that only one at a time does it.
    work: Mutex<Texts>,
    /// Held while the settings are written.
    disk: Mutex<()>,
    wake: Mutex<Option<Wake>>,
    /// Counts since the settings were last written.
    blocked: AtomicU64,
    trackers: AtomicU64,
    /// Goes up with every new filter, so that others notice.
    edition: AtomicU64,
    /// The settings on the disk could not be read or put aside, so they are not written over.
    held: AtomicBool,
    born: Instant,
}

/// What the compiled engines were made of.
#[derive(Default)]
struct Texts {
    engines: Engines,
}

#[derive(Default)]
struct State {
    settings: Arc<Settings>,
    paused: BTreeSet<String>,
    /// Lists being fetched.
    fetching: BTreeSet<&'static str>,
    ready: bool,
    /// The settings could not be read, and were put aside.
    lost: bool,
}

/// How Shield stands, for showing.
#[derive(Clone, Debug)]
pub struct Look {
    pub settings: Arc<Settings>,
    pub fetching: BTreeSet<&'static str>,
    /// Rules are in place.
    pub ready: bool,
    /// The settings made no sense and were put aside.
    pub lost: bool,
    /// The settings could not be read or put aside, so nothing is kept.
    pub held: bool,
    pub counts: Counts,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing is left half done by a panic here: each change is made in one step.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Knows no rules and keeps nothing.
impl Default for Shield {
    fn default() -> Self {
        Self::with(Settings::default(), false, None, None)
    }
}

impl Shield {
    /// Opens the Shield of a profile. Its rules are compiled away from the caller, and are in place a moment
    /// later.
    pub fn open(dir: Option<PathBuf>, fetch: Option<Fetch>) -> Self {
        let (settings, lost, held) = dir.as_deref().map(read_settings).unwrap_or_default();
        let shield = Self::with(settings, lost, dir, fetch);
        shield.0.held.store(held, Ordering::Relaxed);
        let worker = shield.clone();
        let started = std::thread::Builder::new().name("auren-shield".into()).spawn(move || worker.compile_all());
        if started.is_err() {
            shield.compile_all();
        }
        shield
    }

    /// A Shield that keeps nothing, ready at once.
    pub fn in_memory(settings: Settings) -> Self {
        let shield = Self::with(settings, false, None, None);
        shield.compile_all();
        shield
    }

    fn with(settings: Settings, lost: bool, dir: Option<PathBuf>, fetch: Option<Fetch>) -> Self {
        Self(Arc::new(Inner {
            dir,
            fetch,
            filter: RwLock::default(),
            state: Mutex::new(State { settings: Arc::new(settings), lost, ..State::default() }),
            settled: Condvar::new(),
            work: Mutex::default(),
            disk: Mutex::default(),
            wake: Mutex::default(),
            blocked: AtomicU64::new(0),
            trackers: AtomicU64::new(0),
            edition: AtomicU64::new(0),
            held: AtomicBool::new(false),
            born: Instant::now(),
        }))
    }

    /// Called whenever there is something new to show, from any thread.
    pub fn on_change(&self, wake: impl Fn() + Send + Sync + 'static) {
        *lock(&self.0.wake) = Some(Box::new(wake));
    }

    fn changed(&self) {
        if let Some(wake) = &*lock(&self.0.wake) {
            wake();
        }
    }

    /// The rules as they stand. Those who hold on to it keep what they have.
    pub fn filter(&self) -> Arc<Filter> {
        self.0.filter.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Goes up whenever `filter` gives something new.
    pub fn edition(&self) -> u64 {
        self.0.edition.load(Ordering::Acquire)
    }

    pub fn look(&self) -> Look {
        let state = lock(&self.0.state);
        let mut counts = state.settings.counts;
        counts.blocked += self.0.blocked.load(Ordering::Relaxed);
        counts.trackers += self.0.trackers.load(Ordering::Relaxed);
        Look {
            settings: state.settings.clone(),
            fetching: state.fetching.clone(),
            ready: state.ready,
            lost: state.lost,
            held: self.0.held.load(Ordering::Relaxed),
            counts,
        }
    }

    /// Adds a blocked request to the totals. Private pages are never told of here.
    pub fn count(&self, reason: Reason) {
        self.0.blocked.fetch_add(1, Ordering::Relaxed);
        if reason == Reason::Tracker {
            self.0.trackers.fetch_add(1, Ordering::Relaxed);
        }
    }

    // Settings.

    fn change(&self, change: impl FnOnce(&mut Settings)) {
        {
            let mut state = lock(&self.0.state);
            change(Arc::make_mut(&mut state.settings));
        }
        self.publish();
        self.save();
    }

    pub fn set_level(&self, level: Level) {
        self.change(|s| s.level = level);
    }

    pub fn set_custom(&self, parts: Parts) {
        self.change(|s| s.custom = parts);
    }

    pub fn set_aggressive(&self, on: bool) {
        self.change(|s| s.aggressive = on);
    }

    pub fn set_refresh(&self, on: bool) {
        self.change(|s| s.refresh = on);
    }

    /// Whether Shield leaves a site alone from now on.
    pub fn set_site(&self, site: &str, excepted: bool) {
        lock(&self.0.state).paused.remove(site);
        self.change(|s| {
            if !excepted {
                s.sites.remove(site);
            } else if s.sites.len() < Settings::MOST_SITES {
                s.sites.insert(site.to_owned());
            }
        });
    }

    /// Leaves a site alone until Auren closes. Written nowhere.
    pub fn pause(&self, site: &str, paused: bool) {
        {
            let mut state = lock(&self.0.state);
            if paused {
                state.paused.insert(site.to_owned());
            } else {
                state.paused.remove(site);
            }
        }
        self.publish();
    }

    pub fn is_paused(&self, site: &str) -> bool {
        lock(&self.0.state).paused.contains(site)
    }

    pub fn reset_counts(&self) {
        self.0.blocked.store(0, Ordering::Relaxed);
        self.0.trackers.store(0, Ordering::Relaxed);
        self.change(|s| s.counts = Counts::default());
    }

    // Own rules.

    pub fn add_rule(&self, rule: &str) -> Result<(), Refused> {
        check_rule(rule)?;
        let rule = rule.trim().to_owned();
        self.set_rules(|rules| {
            if rules.len() < Settings::MOST_RULES && !rules.contains(&rule) {
                rules.push(rule);
            }
        });
        Ok(())
    }

    pub fn remove_rule(&self, rule: &str) {
        self.set_rules(|rules| rules.retain(|r| r != rule));
    }

    /// Takes in rules from a text, one to a line. Returns how many were new and how many could not be used.
    pub fn add_rules(&self, text: &str) -> (usize, usize) {
        let (mut fresh, mut refused) = (Vec::new(), 0);
        for line in text.lines().map(str::trim).take(Settings::MOST_RULES) {
            match check_rule(line) {
                Ok(()) => fresh.push(line.to_owned()),
                Err(Refused::Empty) => {}
                Err(_) => refused += 1,
            }
        }
        let mut added = 0;
        self.set_rules(|rules| {
            for rule in fresh {
                if rules.len() < Settings::MOST_RULES && !rules.contains(&rule) {
                    rules.push(rule);
                    added += 1;
                }
            }
        });
        (added, refused)
    }

    fn set_rules(&self, change: impl FnOnce(&mut Vec<String>)) {
        let mut texts = lock(&self.0.work);
        let rules = {
            let mut state = lock(&self.0.state);
            let settings = Arc::make_mut(&mut state.settings);
            change(&mut settings.rules);
            settings.rules.join("\n")
        };
        texts.engines.own = own_engine(rules);
        self.publish_with(&texts.engines);
        drop(texts);
        self.save();
    }

    // Lists.

    /// Uses a list, fetching it first if it is not here, or stops using it. Its file stays, so that using it
    /// again costs no download.
    pub fn set_list(&self, id: &str, enabled: bool) {
        let Some(list) = lists::by_id(id) else { return };
        self.change(|s| {
            let state = s.lists.entry(id.to_owned()).or_default();
            state.enabled = enabled;
            state.error = None;
        });
        let here = self.path_of(list).is_some_and(|path| path.exists());
        if enabled && !here {
            self.fetch(vec![list]);
        } else {
            let shield = self.clone();
            spawn(move || shield.compile(list.trackers));
        }
    }

    /// Looks for new versions of every list in use.
    pub fn update(&self) {
        let settings = lock(&self.0.state).settings.clone();
        let used = |list: &&List| settings.list(list.id).is_some_and(|state| state.enabled);
        self.fetch(CATALOGUE.iter().filter(used).collect());
    }

    /// Looks for new versions of lists grown old. Costs next to nothing when there is nothing to do, so it can be
    /// called whenever a page opens.
    pub fn tend(&self) {
        if self.0.born.elapsed() < SETTLED {
            return;
        }
        let settings = lock(&self.0.state).settings.clone();
        if !settings.refresh || settings.level == Level::Off {
            return;
        }
        let old = |list: &&List| {
            settings.list(list.id).is_some_and(|state| {
                let wait = if state.error.is_some() { AGAIN } else { STALE };
                state.enabled && now().saturating_sub(state.checked) > wait
            })
        };
        let old: Vec<_> = CATALOGUE.iter().filter(old).collect();
        if !old.is_empty() {
            self.fetch(old);
        }
    }

    fn fetch(&self, wanted: Vec<&'static List>) {
        let Some(fetch) = self.0.fetch else { return };
        let wanted: Vec<_> = {
            let mut state = lock(&self.0.state);
            wanted.into_iter().filter(|list| state.fetching.insert(list.id)).collect()
        };
        if wanted.is_empty() {
            return;
        }
        self.changed();
        let shield = self.clone();
        spawn(move || {
            for list in wanted {
                let result = shield.renew(list, fetch);
                let mut state = lock(&shield.0.state);
                state.fetching.remove(list.id);
                if let Some(known) = Arc::make_mut(&mut state.settings).lists.get_mut(list.id) {
                    known.checked = now();
                    known.error = result.err();
                }
                drop(state);
                shield.save();
                shield.changed();
            }
        });
    }

    /// Fetches one list. Whatever goes wrong, what is in use stays in use.
    fn renew(&self, list: &'static List, fetch: Fetch) -> Result<(), String> {
        let here = self.path_of(list).filter(|path| path.exists());
        let known = lock(&self.0.state).settings.list(list.id).cloned().unwrap_or_default();
        let etag = known.etag.as_deref().filter(|_| here.is_some());
        let (text, etag) = match fetch(list.url, etag, MOST_BYTES)? {
            Fetched::Same => return Ok(()),
            Fetched::New { text, etag } => (text, etag),
        };
        let text = String::from_utf8(text).map_err(|_| "What came is not text.".to_owned())?;
        lists::plausible(&text)?;
        let (_, told) = rules::compile([text.clone()], true);
        let told = told.first().copied().unwrap_or_default();
        lists::sound(told.rules, told.refused, if here.is_some() { known.rules } else { 0 })?;
        if let Some(path) = self.path_of(list) {
            write_whole(&path, text.as_bytes()).map_err(|error| format!("The list could not be kept: {error}"))?;
        }
        {
            let mut state = lock(&self.0.state);
            let Some(known) = Arc::make_mut(&mut state.settings).lists.get_mut(list.id).filter(|s| s.enabled) else {
                // Given up while it was on its way.
                return Ok(());
            };
            known.etag = etag;
            known.updated = now();
            known.rules = told.rules;
            known.skipped = told.refused + rules::count_beyond(&text);
        }
        self.compile(list.trackers);
        Ok(())
    }

    fn path_of(&self, list: &List) -> Option<PathBuf> {
        Some(self.0.dir.as_ref()?.join(format!("{}.txt", list.id)))
    }

    // Compiling.

    /// Waits for the first rules, but not for longer than `most`, so that the first page is not loaded without them.
    /// Lists compiled earlier take a few milliseconds, new ones around a hundred.
    pub fn settle(&self, most: Duration) {
        let state = lock(&self.0.state);
        drop(self.0.settled.wait_timeout_while(state, most, |state| !state.ready));
    }

    fn compile_all(&self) {
        // Said however this ends, or every page would wait in vain.
        let _done = Settles(self);
        let rules = lock(&self.0.state).settings.rules.join("\n");
        lock(&self.0.work).engines.own = own_engine(rules);
        self.compile(false);
        self.compile(true);
    }

    /// Compiles the lists of one kind anew.
    fn compile(&self, trackers: bool) {
        let mut texts = lock(&self.0.work);
        let kept = self.0.dir.as_ref().map(|dir| dir.join(if trackers { "trackers.compiled" } else { "ads.compiled" }));
        let settings = lock(&self.0.state).settings.clone();
        let used = CATALOGUE
            .iter()
            .filter(|list| list.trackers == trackers && settings.list(list.id).is_some_and(|state| state.enabled));
        let own: &[&str] = if trackers { &[BASIC_TRACKERS] } else { &[BASIC_ADS, SITES] };
        let read = used.filter_map(|list| std::fs::read_to_string(self.path_of(list)?).ok());
        let sources: Vec<_> = own.iter().map(|text| (*text).to_owned()).chain(read).collect();
        // The few rules Auren brings are compiled as fast as a file is read.
        let kept = kept.filter(|_| sources.len() > own.len());
        let known = kept.as_deref().and_then(|path| cache::load(path, &sources));
        let new = kept.filter(|_| known.is_none());
        let engine = Arc::new(known.unwrap_or_else(|| rules::compile(sources.iter().cloned(), false).0));
        let engines = &mut texts.engines;
        *(if trackers { &mut engines.trackers } else { &mut engines.ads }) = Some(engine.clone());
        self.publish_with(&texts.engines);
        drop(texts);
        if let Some(path) = new {
            let _one = lock(&self.0.disk);
            // Without it the next start only takes longer.
            cache::keep(&path, &sources, &engine).ok();
        }
    }

    /// Puts the settings as they are now into effect, with the rules there are.
    fn publish(&self) {
        self.replace(None);
    }

    fn publish_with(&self, engines: &Engines) {
        self.replace(Some(engines));
    }

    fn replace(&self, engines: Option<&Engines>) {
        let mut place = self.0.filter.write().unwrap_or_else(PoisonError::into_inner);
        // Read under the same lock, or rules compiled meanwhile would be lost.
        let engines = engines.unwrap_or(&place.engines).clone();
        let state = lock(&self.0.state);
        *place = Arc::new(Filter {
            engines,
            parts: Some(state.settings.parts()),
            aggressive: state.settings.aggressive && state.settings.level != Level::Off,
            sites: Arc::new(state.settings.sites.clone()),
            paused: Arc::new(state.paused.clone()),
        });
        drop(state);
        drop(place);
        self.0.edition.fetch_add(1, Ordering::Release);
        self.changed();
    }

    // Keeping.

    fn save(&self) {
        if self.0.dir.is_some() {
            let shield = self.clone();
            spawn(move || drop(shield.save_now()));
        }
    }

    /// Writes the settings, with the counts so far. For when Auren closes.
    pub fn save_now(&self) -> io::Result<()> {
        let Some(dir) = self.0.dir.as_ref().filter(|_| !self.0.held.load(Ordering::Relaxed)) else { return Ok(()) };
        let _one = lock(&self.0.disk);
        let settings = {
            let mut state = lock(&self.0.state);
            let settings = Arc::make_mut(&mut state.settings);
            settings.counts.blocked += self.0.blocked.swap(0, Ordering::Relaxed);
            settings.counts.trackers += self.0.trackers.swap(0, Ordering::Relaxed);
            state.settings.clone()
        };
        std::fs::create_dir_all(dir)?;
        write_whole(&dir.join(FILE), &serde_json::to_vec_pretty(&*settings)?)
    }
}

struct Settles<'a>(&'a Shield);

impl Drop for Settles<'_> {
    fn drop(&mut self) {
        lock(&self.0.0.state).ready = true;
        self.0.0.settled.notify_all();
        self.0.changed();
    }
}

const FILE: &str = "shield.json";

fn own_engine(rules: String) -> Option<Arc<adblock::Engine>> {
    (!rules.is_empty()).then(|| Arc::new(rules::compile([rules], true).0))
}

fn spawn(work: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().name("auren-shield".into()).spawn(work).ok();
}

/// Reads the settings, and says whether they were lost and whether the file has to be left alone. Ones that make no
/// sense are put aside, and ones that another program holds for more than a second are not written over.
fn read_settings(dir: &Path) -> (Settings, bool, bool) {
    let path = dir.join(FILE);
    let missing = |error: &io::Error| error.kind() == io::ErrorKind::NotFound;
    let mut text = std::fs::read(&path);
    for _ in 0..20 {
        if text.as_ref().err().is_none_or(missing) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        text = std::fs::read(&path);
    }
    match text.map(|text| Settings::read(&text)) {
        Ok(Ok(settings)) => (settings, false, false),
        Ok(Err(_)) => {
            let aside = std::fs::rename(&path, dir.join("shield.damaged.json")).is_ok();
            (Settings::default(), aside, !aside)
        }
        Err(error) if missing(&error) => Default::default(),
        Err(_) => (Settings::default(), false, true),
    }
}

/// Replaces a file in one step, so that a crash leaves either the old one or the new one.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let new = path.with_extension("new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&new, path)
}
