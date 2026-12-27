//! One rule at a time: whether Auren can carry it out, and why not.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::{Engine, engine::EngineDebugInfo};

/// Why a rule cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Empty,
    /// Longer than any sensible rule.
    Long,
    /// Not a rule.
    Unreadable,
    /// It would run a script in the page.
    Script,
    /// It changes the page or the request in a way Auren does not.
    Unsupported,
}

impl Refused {
    pub fn says(self) -> &'static str {
        match self {
            Self::Empty => "There is no rule here.",
            Self::Long => "The rule is too long.",
            Self::Unreadable => "This is not a rule Auren can read.",
            Self::Script => "Rules that run scripts in pages are not carried out.",
            Self::Unsupported => "Auren does not carry out this kind of rule.",
        }
    }
}

const LONGEST: usize = 2048;

/// Whether Auren carries a rule out as written.
pub fn check_rule(line: &str) -> Result<(), Refused> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('!') || line.contains(['\n', '\r']) {
        return Err(Refused::Empty);
    }
    if line.len() > LONGEST {
        return Err(Refused::Long);
    }
    if let Some(refused) = beyond(line) {
        return Err(refused);
    }
    let (_, told) = compile([line.to_owned()], true);
    if told.first().is_some_and(|t| t.rules == 1) { Ok(()) } else { Err(Refused::Unreadable) }
}

/// Rules the matcher reads but Auren does nothing with.
pub(crate) fn beyond(line: &str) -> Option<Refused> {
    if let Some(at) = line.find('#') {
        let rule = &line[at..];
        let body = ["##", "#@#", "#?#", "#@?#"].iter().find_map(|mark| rule.strip_prefix(mark));
        if let Some(body) = body {
            if body.starts_with("+js(") || body.starts_with("script:inject(") {
                return Some(Refused::Script);
            }
            let acts = [":style(", ":remove(", ":remove-attr(", ":remove-class("];
            let looks = [
                ":has-text(",
                ":matches-css",
                ":matches-path(",
                ":matches-attr(",
                ":min-text-length(",
                ":upward(",
                ":xpath(",
                ":-abp-contains(",
                ":-abp-properties(",
                ":contains(",
                ":watch-attr(",
                ":others(",
            ];
            return acts.iter().chain(&looks).any(|part| body.contains(part)).then_some(Refused::Unsupported);
        }
        if rule.starts_with("#$#") || rule.starts_with("#%#") {
            return Some(Refused::Unsupported);
        }
    }
    let (_, options) = line.rsplit_once('$')?;
    let beyond =
        ["csp", "removeparam", "queryprune", "permissions", "replace", "header", "urltransform", "uritransform"];
    let named = |option: &str| beyond.contains(&option.split('=').next().unwrap_or_default());
    options.split(',').any(named).then_some(Refused::Unsupported)
}

/// What became of one source of rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Told {
    pub rules: usize,
    pub refused: usize,
}

/// Makes a matcher of these sources. `near` keeps nothing more; it only skips work not worth it for a few.
pub(crate) fn compile(sources: impl IntoIterator<Item = String>, near: bool) -> (Engine, Vec<Told>) {
    let mut set = FilterSet::new(false);
    for text in sources {
        set.add_filter_list(text, ParseOptions::default());
    }
    let engine = if near { Engine::new_with_filter_set_no_optimize(set) } else { Engine::new_with_filter_set(set) };
    let EngineDebugInfo { source_info, .. } = engine.get_debug_info();
    let told = source_info
        .iter()
        .map(|s| Told {
            rules: (s.network_filter_count + s.cosmetic_filter_count) as usize,
            refused: s.parse_error as usize,
        })
        .collect();
    (engine, told)
}

/// How many rules of a list are read but not carried out.
pub(crate) fn count_beyond(text: &str) -> usize {
    text.lines().filter(|line| !line.starts_with('!') && beyond(line).is_some()).count()
}
