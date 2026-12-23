//! The key events the application reacts to, whatever reports them.
//!
//! Exposes [`KeyEvent`], a key pressed, held or released, made of a
//! [`KeyCode`], [`KeyModifiers`] and a [`KeyEventKind`]. Their names and
//! meaning are those of crossterm, which the terminal reads keys with, but
//! they depend on no terminal library, so the same keymaps (`input`) serve
//! the terminal and the browser: `terminal` turns a crossterm event into a
//! [`KeyEvent`], and the web version does the same with the events of the
//! page.
//!
//! What each key does is decided by `input`, not here.

use std::ops::BitOr;

/// A key of the keyboard, by what it types or does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// A key that types this character, Shift applied: `A` for Shift+a.
    Char(char),
    /// Enter, of the main keyboard or the keypad.
    Enter,
    /// Escape.
    Esc,
    /// Backspace.
    Backspace,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// The centre key of the keypad (`5`) without Num Lock.
    KeypadBegin,
    /// Tab.
    Tab,
    /// Shift+Tab, on the terminals that report it as a key of its own.
    BackTab,
    /// Insert.
    Insert,
    /// Delete.
    Delete,
    /// A function key: 1 for F1.
    F(u8),
    /// Any other key, such as Caps Lock. No keymap binds it, nor the five
    /// above, but every key counts where any key does.
    Other,
}

/// The modifier keys held down with a key: a set, joined with `|`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyModifiers(u8);

impl KeyModifiers {
    /// No modifier.
    pub const NONE: Self = Self(0);
    /// Shift.
    pub const SHIFT: Self = Self(1);
    /// Ctrl.
    pub const CONTROL: Self = Self(1 << 1);
    /// Alt.
    pub const ALT: Self = Self(1 << 2);

    /// Returns whether every modifier of `other` is in this set.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for KeyModifiers {
    type Output = Self;

    /// The modifiers of both sets.
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// What happened to a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyEventKind {
    /// It was pressed, or it is held down and the system presses it again.
    Press,
    /// It is held down, on the terminals that tell this from a press.
    Repeat,
    /// It was released.
    Release,
}

/// One event of the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    /// The key.
    pub code: KeyCode,
    /// The modifiers held down with it.
    pub modifiers: KeyModifiers,
    /// What happened to it.
    pub kind: KeyEventKind,
}

impl KeyEvent {
    /// A press of `code` with `modifiers`.
    pub const fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        Self::new_with_kind(code, modifiers, KeyEventKind::Press)
    }

    /// The event `kind` of the key `code` with `modifiers`.
    pub const fn new_with_kind(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Self {
        Self {
            code,
            modifiers,
            kind,
        }
    }
}
