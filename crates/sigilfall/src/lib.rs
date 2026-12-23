//! The interface of Sigilfall: screens, keymaps, texts and the files kept
//! between runs, shared by the terminal game and the web version.
//!
//! The rules live in `sigilfall-core`; this crate turns keys into its
//! actions and draws its state with ratatui, into any ratatui backend.
//! Whoever hosts the game gives an [`App`] what depends on the place it runs
//! in: the keys pressed ([`key`]), the time ([`Clock`]), somewhere to keep
//! files ([`Files`]) and the language and keyboard to start with
//! ([`Defaults`]).
//!
//! Two hosts exist. The terminal one is [`terminal`], behind the default
//! feature `terminal`, with the command line, the disk and the system's
//! locale; the binary `sigilfall` only calls it. The browser one is the crate
//! `sigilfall-web`, which depends on this one without that feature: what is
//! left compiles for `wasm32-unknown-unknown`.
//!
//! Not a library for other programs: its interface follows the needs of
//! these two hosts and changes with them.

// The documentation is read with the source, private items included: links
// to them are wanted, and shown as plain text on the public pages.
#![allow(rustdoc::private_intra_doc_links)]

mod app;
mod casting;
mod cli;
mod clock;
mod input;
pub mod key;
mod keyboard;
mod language;
mod message_log;
mod messages;
mod persist;
#[cfg(feature = "terminal")]
pub mod terminal;
mod theme;
mod ui;

pub use crate::app::exploring::EXPLORE_STEP_DELAY;
pub use crate::app::{App, State};
pub use crate::cli::Cli;
pub use crate::clock::{Clock, utc_date};
pub use crate::keyboard::Keyboard;
pub use crate::language::Language;
pub use crate::messages::FileNotice;
pub use crate::persist::{Files, MAX_FILE_BYTES, SaveFile};
pub use crate::theme::{ColorSupport, Defaults};
pub use crate::ui::{MIN_HEIGHT, MIN_WIDTH};
