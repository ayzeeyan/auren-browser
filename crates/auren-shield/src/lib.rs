//! Auren Shield: decides which requests a page may make and which of its parts are hidden.
//!
//! It knows nothing of windows, of the web engine or of how lists are fetched. `Filter` is a finished set
//! of rules that never changes; `Shield` keeps the settings and puts a new `Filter` in place of the old one
//! when they change. Matching itself is done by the `adblock` crate.

mod cache;
mod filter;
mod lists;
mod rules;
mod service;
mod settings;

pub use filter::{Filter, Kind, Reason, site_of};
pub use lists::{CATALOGUE, List};
pub use rules::{Refused, check_rule};
pub use service::{Fetch, Fetched, Look, MOST_BYTES, Shield};
pub use settings::{Counts, Level, ListState, Parts, Settings};
