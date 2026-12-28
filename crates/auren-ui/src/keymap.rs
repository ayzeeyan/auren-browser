//! Which keys run which action. Every action has an id that never changes, so that keys chosen for it
//! outlive its name and its place in any list.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use auren_core::{InternalPage, Preferences};
use rune::{Key, KeyEvent};

use crate::command::{Command, ZoomStep};

pub struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub section: &'static str,
    /// Its usual keys, the first of which is the one shown.
    pub keys: &'static [&'static str],
    pub command: Command,
}

const fn action(
    section: &'static str,
    id: &'static str,
    name: &'static str,
    keys: &'static [&'static str],
    command: Command,
) -> Action {
    Action { id, name, section, keys, command }
}

const T: &str = "Tabs";
const N: &str = "Navigation";
const P: &str = "Page";
const W: &str = "Workspaces and split view";
const V: &str = "Window";

pub const ACTIONS: &[Action] = &[
    action(T, "tab.new", "New tab", &["Ctrl+T"], Command::NewTab),
    action(T, "tab.private", "New private tab", &["Ctrl+Shift+N"], Command::NewPrivateTab),
    action(T, "tab.close", "Close tab", &["Ctrl+W", "Ctrl+F4"], Command::CloseActiveTab),
    action(T, "tab.reopen", "Reopen closed tab", &["Ctrl+Shift+T"], Command::ReopenTab),
    action(T, "tab.recent", "Last used tab", &["Ctrl+Tab"], Command::CycleRecent(1)),
    action(T, "tab.recent-back", "Last used tab, backwards", &["Ctrl+Shift+Tab"], Command::CycleRecent(-1)),
    action(T, "tab.next", "Next tab in the list", &["Ctrl+PageDown"], Command::SelectRelative(1)),
    action(T, "tab.previous", "Previous tab in the list", &["Ctrl+PageUp"], Command::SelectRelative(-1)),
    action(T, "tab.switch", "Quick switch between tabs", &["Ctrl+Shift+A"], Command::QuickSwitch),
    action(T, "tab.duplicate", "Duplicate tab", &[], Command::DuplicateActive),
    action(T, "tab.pin", "Pin or unpin tab", &[], Command::PinActive),
    action(T, "tab.mute", "Mute or unmute tab", &["Ctrl+M"], Command::MuteActive),
    action(T, "tab.group", "Group this tab", &["Ctrl+Shift+G"], Command::GroupActive),
    action(T, "tab.1", "Go to tab 1", &["Ctrl+1"], Command::SelectIndex(0)),
    action(T, "tab.2", "Go to tab 2", &["Ctrl+2"], Command::SelectIndex(1)),
    action(T, "tab.3", "Go to tab 3", &["Ctrl+3"], Command::SelectIndex(2)),
    action(T, "tab.4", "Go to tab 4", &["Ctrl+4"], Command::SelectIndex(3)),
    action(T, "tab.5", "Go to tab 5", &["Ctrl+5"], Command::SelectIndex(4)),
    action(T, "tab.6", "Go to tab 6", &["Ctrl+6"], Command::SelectIndex(5)),
    action(T, "tab.7", "Go to tab 7", &["Ctrl+7"], Command::SelectIndex(6)),
    action(T, "tab.8", "Go to tab 8", &["Ctrl+8"], Command::SelectIndex(7)),
    action(T, "tab.last", "Go to the last tab", &["Ctrl+9"], Command::SelectLast),
    action(N, "address", "Edit address", &["Ctrl+L", "F4"], Command::EditAddress),
    action(N, "palette", "Command palette", &["Ctrl+K"], Command::OpenPalette),
    action(N, "back", "Back", &["Alt+Left", "BrowserBack"], Command::Back),
    action(N, "forward", "Forward", &["Alt+Right", "BrowserForward"], Command::Forward),
    action(N, "reload", "Reload", &["Ctrl+R", "F5", "Ctrl+Shift+R"], Command::Reload),
    action(N, "peek.keep", "Open the peek as a tab", &["Ctrl+Shift+O"], Command::KeepPeek),
    action(N, "history", "History", &["Ctrl+H"], Command::ShowPage(InternalPage::History)),
    action(N, "bookmarks", "Bookmarks", &["Ctrl+Shift+B"], Command::ShowPage(InternalPage::Bookmarks)),
    action(N, "downloads", "Downloads", &["Ctrl+J"], Command::ShowPage(InternalPage::Downloads)),
    action(N, "settings", "Settings", &["Ctrl+,"], Command::ShowPage(InternalPage::Settings)),
    action(N, "site", "About this site", &[], Command::ShowSite),
    action(N, "shield", "Shield for this site", &["Ctrl+Shift+U"], Command::ShowShield),
    action(N, "shield.fix", "Fix this site: pause Shield and reload", &[], Command::FixSite(true)),
    action(P, "zoom.in", "Zoom in", &["Ctrl+=", "Ctrl+Shift+="], Command::Zoom(ZoomStep::In)),
    action(P, "zoom.out", "Zoom out", &["Ctrl+-", "Ctrl+Shift+-"], Command::Zoom(ZoomStep::Out)),
    action(P, "zoom.reset", "Usual size", &["Ctrl+0"], Command::Zoom(ZoomStep::Reset)),
    action(P, "bookmark", "Bookmark page", &["Ctrl+D"], Command::ToggleBookmark),
    action(P, "find", "Find in page", &["Ctrl+F"], Command::Find),
    action(P, "print", "Print", &["Ctrl+P"], Command::Print),
    action(P, "copy", "Copy address", &[], Command::CopyActive),
    action(W, "split", "Split view", &["Ctrl+Shift+S"], Command::SplitNew),
    action(W, "split.other", "Other pane", &["F6"], Command::OtherPane),
    action(W, "workset", "Save tabs as a workset", &["Ctrl+Shift+W"], Command::NewWorkset),
    action(W, "tidy", "Tidy tabs", &[], Command::PreviewTidy),
    action(W, "workspace.previous", "Previous workspace", &["Ctrl+Alt+Up"], Command::SelectWorkspaceRelative(-1)),
    action(W, "workspace.next", "Next workspace", &["Ctrl+Alt+Down"], Command::SelectWorkspaceRelative(1)),
    action(W, "workspace.1", "Go to workspace 1", &["Alt+1"], Command::SelectWorkspaceIndex(0)),
    action(W, "workspace.2", "Go to workspace 2", &["Alt+2"], Command::SelectWorkspaceIndex(1)),
    action(W, "workspace.3", "Go to workspace 3", &["Alt+3"], Command::SelectWorkspaceIndex(2)),
    action(W, "workspace.4", "Go to workspace 4", &["Alt+4"], Command::SelectWorkspaceIndex(3)),
    action(W, "workspace.5", "Go to workspace 5", &["Alt+5"], Command::SelectWorkspaceIndex(4)),
    action(W, "workspace.6", "Go to workspace 6", &["Alt+6"], Command::SelectWorkspaceIndex(5)),
    action(W, "workspace.7", "Go to workspace 7", &["Alt+7"], Command::SelectWorkspaceIndex(6)),
    action(W, "workspace.8", "Go to workspace 8", &["Alt+8"], Command::SelectWorkspaceIndex(7)),
    action(W, "workspace.9", "Go to workspace 9", &["Alt+9"], Command::SelectWorkspaceIndex(8)),
    action(V, "sidebar", "Toggle sidebar", &["Ctrl+B"], Command::ToggleSidebar),
    action(V, "sleek", "Sleek mode", &["Ctrl+Shift+E"], Command::ToggleSleek),
    action(V, "immersive", "Immersive mode", &["Ctrl+Shift+X"], Command::ToggleImmersive),
    action(V, "focus", "Focus mode", &["Ctrl+Shift+F"], Command::ToggleFocusMode),
    action(V, "full-screen", "Full screen", &["F11"], Command::ToggleFullScreen),
    action(V, "theme", "Change theme", &["Ctrl+Shift+L"], Command::CycleTheme),
];

pub fn find(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.id == id)
}

/// Keys that belong to Windows or to editing text, and so to no action.
const RESERVED: &[&str] =
    &["Alt+F4", "Alt+Space", "Alt+Tab", "Ctrl+A", "Ctrl+C", "Ctrl+V", "Ctrl+X", "Ctrl+Y", "Ctrl+Z", "Ctrl+Shift+Z"];

/// A key press by name, such as `Ctrl+Shift+T`. `None` if it could not be a shortcut: letters without
/// Ctrl or Alt are typing, and Ctrl with Alt is how many keyboards type symbols.
pub fn chord(event: &KeyEvent) -> Option<String> {
    let mods = event.mods;
    if mods.logo {
        return None;
    }
    let symbol = |c: char| if c == '+' { '=' } else { c.to_ascii_uppercase() };
    let (key, special) = match &event.key {
        Key::Command(c) => (symbol(*c).to_string(), false),
        Key::Text(text) => {
            let mut letters = text.chars();
            let c = letters.next().filter(|c| c.is_ascii_graphic() && letters.next().is_none())?;
            (symbol(c).to_string(), false)
        }
        Key::Function(n) => (format!("F{n}"), true),
        Key::Left => ("Left".into(), true),
        Key::Right => ("Right".into(), true),
        Key::Up => ("Up".into(), true),
        Key::Down => ("Down".into(), true),
        Key::Home => ("Home".into(), true),
        Key::End => ("End".into(), true),
        Key::PageUp => ("PageUp".into(), true),
        Key::PageDown => ("PageDown".into(), true),
        Key::Tab => ("Tab".into(), true),
        Key::BrowserBack => return Some("BrowserBack".into()),
        Key::BrowserForward => return Some("BrowserForward".into()),
        _ => return None,
    };
    let function = matches!(event.key, Key::Function(_));
    let fits = match (mods.cmd, mods.alt) {
        (true, true) => special,
        (true, false) | (false, true) => true,
        (false, false) => function,
    };
    let part = |on: bool, name: &'static str| if on { name } else { "" };
    fits.then(|| format!("{}{}{}{key}", part(mods.cmd, "Ctrl+"), part(mods.alt, "Alt+"), part(mods.shift, "Shift+")))
}

/// Why keys cannot be given to an action.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refused {
    Reserved,
    /// Another action has them.
    Taken(&'static Action),
}

impl PartialEq for Action {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

/// The keys an action has now.
pub fn keys_of(prefs: &Preferences, action: &Action) -> Vec<String> {
    match prefs.keys.get(action.id) {
        Some(chosen) => chosen.clone(),
        None => action.keys.iter().map(|&key| key.to_owned()).collect(),
    }
}

pub fn check(prefs: &Preferences, id: &str, chord: &str) -> Result<(), Refused> {
    if RESERVED.contains(&chord) {
        return Err(Refused::Reserved);
    }
    let holds = |action: &&Action| action.id != id && keys_of(prefs, action).iter().any(|key| key == chord);
    ACTIONS.iter().find(holds).map_or(Ok(()), |action| Err(Refused::Taken(action)))
}

/// As people write it: `Ctrl Shift T`.
pub fn spelled(chord: &str) -> String {
    let words = chord.split('+').map(|part| match part {
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "=" => "+",
        "-" => "−",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        "BrowserBack" => "Back key",
        "BrowserForward" => "Forward key",
        part => part,
    });
    words.collect::<Vec<_>>().join(" ")
}

/// What to show beside an action, or nothing if it has no keys.
pub fn shown(prefs: &Preferences, id: &str) -> String {
    let first = find(id).and_then(|action| keys_of(prefs, action).into_iter().next());
    first.map_or_else(String::new, |chord| spelled(&chord))
}

/// The same for a command that some action runs.
pub fn shown_for(prefs: &Preferences, command: &Command) -> String {
    ACTIONS.iter().find(|action| action.command == *command).map_or_else(String::new, |action| shown(prefs, action.id))
}

/// Every key press that means something, ready to be looked up.
#[derive(Clone, Default)]
pub struct Keymap(Rc<HashMap<String, Command>>);

impl Keymap {
    pub fn new(prefs: &Preferences) -> Self {
        let mut map = HashMap::new();
        for action in ACTIONS {
            for chord in keys_of(prefs, action) {
                // Keys someone chose win over the usual ones of another action.
                if prefs.keys.contains_key(action.id) {
                    map.insert(chord, action.command.clone());
                } else {
                    map.entry(chord).or_insert_with(|| action.command.clone());
                }
            }
        }
        for reserved in RESERVED {
            map.remove(*reserved);
        }
        if !prefs.recent_tabs {
            for command in map.values_mut() {
                if let Command::CycleRecent(by) = *command {
                    *command = Command::SelectRelative(by);
                }
            }
        }
        Self(Rc::new(map))
    }

    pub fn command(&self, event: &KeyEvent) -> Option<Command> {
        self.0.get(&chord(event)?).cloned()
    }
}

thread_local! {
    static CURRENT: RefCell<Keymap> = RefCell::default();
}

/// Makes `keymap` the one that [`command`] goes by, here and in web pages.
pub(crate) fn install(keymap: Keymap) {
    CURRENT.set(keymap);
}

/// What a key press means now. For the engine too, which sees the keys pressed in a page. Both live on
/// the window's own thread.
pub fn command(event: &KeyEvent) -> Option<Command> {
    CURRENT.with_borrow(|keymap| keymap.command(event))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_and_usual_keys_are_each_used_once() {
        let mut ids = HashSet::new();
        let mut keys = HashSet::new();
        for action in ACTIONS {
            assert!(ids.insert(action.id), "{} twice", action.id);
            for key in action.keys {
                assert!(keys.insert(*key), "{key} twice");
                assert!(!RESERVED.contains(key), "{key} is not ours");
            }
        }
    }

    #[test]
    fn chosen_keys_replace_the_usual_ones_and_clashes_are_named() {
        let mut prefs = Preferences::default();
        assert_eq!(check(&prefs, "back", "Ctrl+C"), Err(Refused::Reserved));
        assert_eq!(check(&prefs, "back", "Ctrl+T"), Err(Refused::Taken(find("tab.new").unwrap())));
        prefs.keys.insert("tab.new".into(), vec!["Ctrl+Q".into()]);
        assert_eq!(check(&prefs, "back", "Ctrl+T"), Ok(()));
        let map = Keymap::new(&prefs);
        assert_eq!(map.0.get("Ctrl+Q"), Some(&Command::NewTab));
        assert_eq!(map.0.get("Ctrl+T"), None);
        // A damaged or hostile profile cannot take copying away.
        prefs.keys.insert("tab.new".into(), vec!["Ctrl+C".into()]);
        assert_eq!(Keymap::new(&prefs).0.get("Ctrl+C"), None);
    }
}
