//! Sigilfall in a web page: the browser's side of the game.
//!
//! The rules (`sigilfall-core`) and the screens, keymaps and texts
//! (`sigilfall`) are those of the terminal game. This crate only stands where
//! the terminal stood: [`keys`] turns the keys of the page into the game's,
//! [`storage`] keeps the save and the options in the browser's local
//! storage, and `page`, compiled for the browser only, draws the screens with
//! Ratzilla and runs the game frame by frame.
//!
//! [`keys`] and [`storage`] touch no browser interface, so their tests run
//! on any system.

pub mod keys;
#[cfg(target_arch = "wasm32")]
pub mod page;
pub mod storage;
