//! The keys of the page, turned into the keys of the game.
//!
//! Exposes [`PageKey`], what a `keydown` event of the browser says, and
//! [`translate`], which gives the [`KeyEvent`] the game reacts to, or `None`
//! for a key that belongs to the browser: the page then lets it do what it
//! does everywhere. A key the game takes is kept from the browser, so the
//! arrows and Space never scroll the page, and `'` and `/` never open the
//! quick search of Firefox.
//!
//! Which key does what is decided by the keymaps of the game, on the
//! character typed: a key is read as the browser names it, layout and Shift
//! applied, so the top row of an AZERTY keyboard gives `&`, `é`, `"`…

use sigilfall::key::{KeyCode, KeyEvent, KeyModifiers};

/// A key pressed on the page, as its `keydown` event describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageKey<'event> {
    /// The character typed, or the name of the key such as `ArrowUp`
    /// (`KeyboardEvent.key`).
    pub key: &'event str,
    /// The key by its place on the keyboard, such as `Numpad5`
    /// (`KeyboardEvent.code`).
    pub code: &'event str,
    /// Whether Shift is held.
    pub shift: bool,
    /// Whether Ctrl is held. Windows also says so for AltGr.
    pub ctrl: bool,
    /// Whether Alt (Option) is held. Windows also says so for AltGr.
    pub alt: bool,
    /// Whether Cmd or the Windows key is held.
    pub meta: bool,
    /// Whether AltGr is held (`getModifierState("AltGraph")`).
    pub alt_graph: bool,
    /// Whether an input method is composing a character with this key.
    pub composing: bool,
}

/// Returns the key of the game `key` stands for, or `None` when it is the
/// browser's.
///
/// - A character gives [`KeyCode::Char`], even when AltGr types it: AltGr is
///   then a way to type it, not a shortcut, although Windows reports it as
///   Ctrl and Alt.
/// - Enter, Escape, Backspace, the arrows, Home, End and the page keys give
///   the key of that name, from the keypad too; the centre key of the keypad
///   without Num Lock gives [`KeyCode::KeypadBegin`].
/// - Anything held with Ctrl, Cmd or Alt is a shortcut of the browser or the
///   system, Ctrl+C included, which quits the terminal game: `None`. So are
///   Tab, which reaches the links of the page, the function keys, the
///   modifiers alone, dead keys and keys that compose a character.
///
/// A key held down repeats as presses, as in a terminal.
pub fn translate(key: &PageKey<'_>) -> Option<KeyEvent> {
    if key.composing || key.meta {
        return None;
    }
    let mut characters = key.key.chars();
    let typed = match (characters.next(), characters.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    };
    let types_with_alt_graph = key.alt_graph && typed.is_some();
    if (key.ctrl || key.alt) && !types_with_alt_graph {
        return None;
    }
    let code = match (typed, key.key) {
        (Some(character), _) => KeyCode::Char(character),
        (None, "Enter") => KeyCode::Enter,
        (None, "Escape") => KeyCode::Esc,
        (None, "Backspace") => KeyCode::Backspace,
        (None, "ArrowLeft") => KeyCode::Left,
        (None, "ArrowRight") => KeyCode::Right,
        (None, "ArrowUp") => KeyCode::Up,
        (None, "ArrowDown") => KeyCode::Down,
        (None, "Home") => KeyCode::Home,
        (None, "End") => KeyCode::End,
        (None, "PageUp") => KeyCode::PageUp,
        (None, "PageDown") => KeyCode::PageDown,
        // Browsers do not agree on the name of this key (`Clear`, `Begin`,
        // `Unidentified`), only on its place.
        (None, _) if key.code == "Numpad5" => KeyCode::KeypadBegin,
        _ => return None,
    };
    let modifiers = if key.shift {
        KeyModifiers::SHIFT
    } else {
        KeyModifiers::NONE
    };
    Some(KeyEvent::new(code, modifiers))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key named `key` pressed alone.
    fn alone(key: &str) -> PageKey<'_> {
        PageKey {
            key,
            ..PageKey::default()
        }
    }

    /// The game's key for `key` pressed alone.
    fn code(key: &str) -> Option<KeyCode> {
        translate(&alone(key)).map(|event| event.code)
    }

    #[test]
    fn letters_digits_and_signs_are_the_characters_they_type() {
        for typed in "wasdzq190.,<>t ".chars() {
            assert_eq!(code(&typed.to_string()), Some(KeyCode::Char(typed)));
        }
    }

    #[test]
    fn the_azerty_top_row_without_shift_reaches_the_game() {
        for typed in ['&', 'é', '"', '\'', '(', '-', 'è', '_', 'ç', 'à'] {
            assert_eq!(code(&typed.to_string()), Some(KeyCode::Char(typed)));
        }
    }

    #[test]
    fn the_keys_of_the_firefox_quick_search_are_taken_from_the_browser() {
        assert_eq!(code("'"), Some(KeyCode::Char('\'')));
        assert_eq!(code("/"), Some(KeyCode::Char('/')));
    }

    #[test]
    fn named_keys_keep_their_name() {
        for (name, expected) in [
            ("Enter", KeyCode::Enter),
            ("Escape", KeyCode::Esc),
            ("Backspace", KeyCode::Backspace),
            ("ArrowLeft", KeyCode::Left),
            ("ArrowRight", KeyCode::Right),
            ("ArrowUp", KeyCode::Up),
            ("ArrowDown", KeyCode::Down),
            ("Home", KeyCode::Home),
            ("End", KeyCode::End),
            ("PageUp", KeyCode::PageUp),
            ("PageDown", KeyCode::PageDown),
        ] {
            assert_eq!(code(name), Some(expected), "{name}");
        }
    }

    #[test]
    fn the_keypad_centre_waits_with_and_without_num_lock() {
        let pressed = |key| PageKey {
            code: "Numpad5",
            ..alone(key)
        };
        let code = |key| translate(&pressed(key)).map(|event| event.code);

        assert_eq!(code("5"), Some(KeyCode::Char('5')));
        for name in ["Clear", "Begin", "Unidentified"] {
            assert_eq!(code(name), Some(KeyCode::KeypadBegin), "{name}");
        }
    }

    #[test]
    fn shift_is_told_with_the_character_it_types() {
        let capital = PageKey {
            shift: true,
            ..alone("Z")
        };

        assert_eq!(
            translate(&capital),
            Some(KeyEvent::new(KeyCode::Char('Z'), KeyModifiers::SHIFT))
        );
    }

    #[test]
    fn shortcuts_with_ctrl_cmd_or_alt_stay_with_the_browser() {
        for key in ["r", "c", "l", "ArrowLeft", "Enter", "1"] {
            let key = alone(key);
            assert_eq!(translate(&PageKey { ctrl: true, ..key }), None, "{key:?}");
            assert_eq!(translate(&PageKey { meta: true, ..key }), None, "{key:?}");
            assert_eq!(translate(&PageKey { alt: true, ..key }), None, "{key:?}");
        }
    }

    #[test]
    fn a_character_typed_with_alt_gr_is_a_character() {
        // Windows adds Ctrl and Alt to AltGr, Linux does not.
        for (ctrl, alt) in [(true, true), (false, false)] {
            let key = PageKey {
                ctrl,
                alt,
                alt_graph: true,
                ..alone("<")
            };
            assert_eq!(
                translate(&key),
                Some(KeyEvent::new(KeyCode::Char('<'), KeyModifiers::NONE))
            );
        }
        // A key that types nothing with AltGr is still a shortcut.
        let arrow = PageKey {
            ctrl: true,
            alt: true,
            alt_graph: true,
            ..alone("ArrowLeft")
        };
        assert_eq!(translate(&arrow), None);
    }

    #[test]
    fn the_keys_of_the_browser_are_left_to_it() {
        for name in [
            "Tab",
            "F1",
            "F5",
            "F11",
            "F12",
            "Shift",
            "Control",
            "Alt",
            "AltGraph",
            "Meta",
            "CapsLock",
            "NumLock",
            "Dead",
            "Process",
            "Unidentified",
            "Insert",
            "Delete",
            "",
        ] {
            assert_eq!(code(name), None, "{name}");
        }
    }

    #[test]
    fn a_character_being_composed_is_not_a_key_yet() {
        let composing = PageKey {
            composing: true,
            ..alone("e")
        };

        assert_eq!(translate(&composing), None);
    }
}
