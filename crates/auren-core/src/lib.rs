//! Auren's browser state: windows, tabs, sidebar and theme.
//!
//! Plain data and synchronous transitions. This crate depends on neither the UI framework nor any
//! content engine, so every rule here is testable without a window.

#![forbid(unsafe_code)]

mod browser;
mod tab;
mod theme;

pub use browser::{Browser, Sidebar, TabError, WindowId};
pub use tab::{Tab, TabId};
pub use theme::{Appearance, ThemePreference};
