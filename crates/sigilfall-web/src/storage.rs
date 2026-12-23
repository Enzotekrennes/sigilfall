//! The files of the game, kept in the browser.
//!
//! Exposes [`PageFiles`], the [`Files`] of the web version, over a
//! [`TextStore`]: the browser's local storage, or a stand-in in the tests.
//! The save and the options are the same texts as on a disk, named by their
//! path (`sigilfall/save.ron`), and checked by the same code.
//!
//! A browser may refuse to keep anything (storage blocked by its settings,
//! some private windows) or run out of room. The game must start and go on
//! all the same: what the store refuses is kept in memory, for as long as
//! the page lives, and [`PageFiles::is_refused`] tells the page to warn the
//! player. No operation fails for a refusal.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::io;
use std::path::Path;

use sigilfall::{Files, MAX_FILE_BYTES};

/// The store refused an operation: the browser blocks it or it is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused;

/// Texts kept by name beyond the life of the page, as the browser's
/// `Storage` keeps them.
pub trait TextStore: Debug {
    /// Returns the text named `key`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] when the store cannot be read.
    fn get(&self, key: &str) -> Result<Option<String>, Refused>;

    /// Keeps `text` under the name `key`, replacing the previous one.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] when it was not kept; the previous text is then
    /// left as it was.
    fn set(&self, key: &str, text: &str) -> Result<(), Refused>;

    /// Forgets the text named `key`, if there is one.
    ///
    /// # Errors
    ///
    /// Returns [`Refused`] when the store cannot be changed.
    fn remove(&self, key: &str) -> Result<(), Refused>;
}

/// The files of the game in a [`TextStore`], and in memory for what the
/// store refuses.
#[derive(Debug)]
pub struct PageFiles<S> {
    /// Where the files outlive the page.
    store: S,
    /// What the store refused, by name, which hides what it holds: a text,
    /// or `None` for a file deleted.
    memory: RefCell<BTreeMap<String, Option<String>>>,
    /// Whether the store refused anything so far.
    refused: Cell<bool>,
}

impl<S: TextStore> PageFiles<S> {
    /// Name written and forgotten at once to learn whether `store` keeps
    /// anything, before the player has anything to lose.
    const PROBE: &'static str = "sigilfall/probe";

    /// The files kept in `store`, tried once so that
    /// [`PageFiles::is_refused`] is known from the start.
    pub fn new(store: S) -> Self {
        let works = store.set(Self::PROBE, "").is_ok() && store.remove(Self::PROBE).is_ok();
        Self {
            store,
            memory: RefCell::default(),
            refused: Cell::new(!works),
        }
    }

    /// Returns whether the store refused anything so far: files may then be
    /// lost with the page.
    pub fn is_refused(&self) -> bool {
        self.refused.get()
    }

    /// Returns the text named `key`, from memory if the store refused it. A
    /// store that cannot be read holds nothing.
    fn text(&self, key: &str) -> Option<String> {
        if let Some(kept) = self.memory.borrow().get(key) {
            return kept.clone();
        }
        self.store.get(key).unwrap_or_else(|Refused| {
            self.refused.set(true);
            None
        })
    }

    /// Makes `key` name `text`, or nothing, in the store or else in memory.
    fn change(&self, key: &str, text: Option<&str>) {
        let kept = match text {
            Some(text) => self.store.set(key, text),
            None => self.store.remove(key),
        };
        let mut memory = self.memory.borrow_mut();
        if kept.is_ok() {
            memory.remove(key);
        } else {
            memory.insert(key.to_owned(), text.map(str::to_owned));
            self.refused.set(true);
        }
    }
}

/// The name of the file at `path` in a store.
fn key(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The error of a file that does not exist.
fn missing() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

impl<S: TextStore> Files for PageFiles<S> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let text = self.text(&key(path)).ok_or_else(missing)?;
        if text.len() as u64 > MAX_FILE_BYTES {
            return Err(io::Error::from(io::ErrorKind::FileTooLarge));
        }
        Ok(text.into_bytes())
    }

    /// Never fails: a text the store refuses is kept in memory.
    fn write(&self, path: &Path, text: &str) -> anyhow::Result<()> {
        self.change(&key(path), Some(text));
        Ok(())
    }

    /// Frees the old name before taking the new one, so a full store has
    /// room for it.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let from = key(from);
        let text = self.text(&from).ok_or_else(missing)?;
        self.change(&from, None);
        self.change(&key(to), Some(&text));
        Ok(())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        let key = key(path);
        self.text(&key).ok_or_else(missing)?;
        self.change(&key, None);
        Ok(())
    }
}
