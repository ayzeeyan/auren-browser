//! Compiled lists, kept so that the next start need not compile them again.
//!
//! A kept one is used only if it was made of the very same text by the very same version of Auren. Anything else,
//! damage included, means compiling as if it were not there.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;

use adblock::Engine;

/// Goes up when compiling changes in a way the version of Auren does not show.
const FORMAT: u32 = 1;
const STAMP: usize = size_of::<u64>();

/// Stands for what was compiled and by whom.
fn stamp(sources: &[String]) -> [u8; STAMP] {
    let mut hasher = DefaultHasher::new();
    (FORMAT, env!("CARGO_PKG_VERSION"), sources).hash(&mut hasher);
    hasher.finish().to_le_bytes()
}

/// What these sources were compiled into before, if that was kept.
pub(crate) fn load(path: &Path, sources: &[String]) -> Option<Engine> {
    let kept = std::fs::read(path).ok()?;
    let compiled = kept.strip_prefix(&stamp(sources))?;
    let mut engine = Engine::default();
    // It checks its own version and a checksum over everything.
    engine.deserialize(compiled).ok()?;
    Some(engine)
}

pub(crate) fn keep(path: &Path, sources: &[String], engine: &Engine) -> io::Result<()> {
    let mut whole = stamp(sources).to_vec();
    whole.extend(engine.serialize());
    crate::service::write_whole(path, &whole)
}
