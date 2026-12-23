//! The game in a terminal: everything only the installed binary needs.
//!
//! Exposes [`run`], the whole program: it reads the command line
//! ([`Cli`]), detects the terminal's colours, prepares the terminal (raw
//! mode, alternate screen, hidden cursor), runs the [`App`] from its title
//! screen, saves the game in progress and puts the terminal back the way it
//! was. The terminal is restored on a normal exit, when the game returns an
//! error and when it panics, so the player's shell is never left unusable.
//!
//! Compiled with the `terminal` feature only, as is every other part that
//! needs a terminal, a disk or the system's locale. The screens and the
//! keymaps know none of it: [`key_event`] turns what crossterm reports into
//! the application's own [`KeyEvent`].

use std::io::{self, IsTerminal as _, Stdout};

use anyhow::Context as _;
use clap::Parser as _;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::{Hide, Show};
use ratatui::crossterm::event::{self, Event};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::{DefaultTerminal, Terminal};
use sigilfall_core::content::Content;

use crate::app::exploring::EXPLORE_STEP_DELAY;
use crate::app::{App, State};
use crate::cli::Cli;
use crate::key::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crate::persist::SaveFile;
use crate::theme::{self, ColorSupport, Defaults};

/// Runs the game in the current terminal until the player quits.
///
/// The command line is read first, while the terminal is untouched: an
/// invalid argument such as `--seed abc` prints what was expected and ends
/// the process with exit code 2, and `--help` or `--version` print and exit
/// with code 0, all on the normal screen.
///
/// The title screen opens, with "Continue" when a game is saved, or a game
/// of `--seed` starts at once (see `App::launch` for the rules, including
/// the refusal of `--seed` while a game is saved), and the game in progress
/// is saved when the player quits (`App::save_on_exit`). The save and the
/// options live in the data folder of `persist`, which the environment
/// variable `SIGILFALL_DATA_DIR` replaces.
///
/// # Errors
///
/// Returns an error, printed on standard error with exit code 1, if
/// standard output is not a terminal (see [`require_terminal_output`]), if
/// the save cannot be found, read or set aside or the launch is refused
/// (before the terminal is touched), if the terminal cannot be prepared, if
/// reading input or drawing fails during the game, if the game cannot be
/// saved on leaving, or if the terminal cannot be restored afterwards. The
/// terminal is restored before any error is reported, and every error met
/// on leaving is printed (see [`conclude`]).
pub fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    require_terminal_output()?;
    install_panic_hook();

    // NO_COLOR is applied by the colour option (Auto), not by crossterm, so
    // an explicit choice of colours wins over it.
    theme::let_the_theme_decide_colours();

    let content = Content::load().context("the game data built into this binary is invalid")?;
    let mut app = App::launch(
        ColorSupport::detect(),
        Defaults::detect(),
        &cli,
        &content,
        SaveFile::locate()?,
    )?;
    let outcome = enter_terminal().and_then(|mut terminal| play(&mut app, &mut terminal));
    // Restore even when the game failed, so the error is printed on the
    // normal screen; the game's own error is the more useful one to report.
    let restored = restore_terminal().context(
        "cannot restore the terminal; run `reset` (Unix) or reopen the window if it misbehaves",
    );
    // Saved even when the game failed, so a broken screen does not lose
    // the run.
    let saved = app.save_on_exit();
    conclude([outcome, saved, restored])
}

/// Runs the event loop of `app` on `terminal` until the player quits, from
/// any screen: draw, wait for the next terminal event, handle it, repeat.
///
/// While the player explores automatically, the loop waits
/// `exploring::EXPLORE_STEP_DELAY` at most: the next step is taken
/// (`App::explore_further`) and drawn if no event came, so every step is
/// seen and any key press stops the walk.
///
/// A resize event needs no handling of its own: the next draw adapts to the
/// new size and records it before any further key is read.
///
/// # Errors
///
/// Returns an error if drawing or reading terminal input fails. The terminal
/// is left as it is; restoring it is the caller's job.
fn play(app: &mut App, terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
    while app.state() != State::Quit {
        terminal
            .draw(|frame| app.render(frame))
            .context("cannot draw the game screen on the terminal")?;
        // While exploring, the next step comes after a short wait unless an
        // event comes first; otherwise the loop waits for one.
        let event_ready = !app.is_exploring()
            || event::poll(EXPLORE_STEP_DELAY).context("cannot read terminal input")?;
        if !event_ready {
            app.explore_further();
            continue;
        }
        if let Event::Key(key) = event::read().context("cannot read terminal input")? {
            app.handle_key(key_event(key));
        }
    }
    Ok(())
}

/// Turns `key`, as crossterm reports it, into the application's own event.
///
/// Keys nothing in the game names become [`KeyCode::Other`]. Of the
/// modifiers, Shift, Ctrl and Alt are kept, the only ones the keymaps look
/// at; whether a digit comes from the keypad is dropped, as it plays the
/// same.
pub(crate) fn key_event(key: event::KeyEvent) -> KeyEvent {
    use event::KeyCode as Code;

    let code = match key.code {
        Code::Char(typed) => KeyCode::Char(typed),
        Code::Enter => KeyCode::Enter,
        Code::Esc => KeyCode::Esc,
        Code::Backspace => KeyCode::Backspace,
        Code::Left => KeyCode::Left,
        Code::Right => KeyCode::Right,
        Code::Up => KeyCode::Up,
        Code::Down => KeyCode::Down,
        Code::Home => KeyCode::Home,
        Code::End => KeyCode::End,
        Code::PageUp => KeyCode::PageUp,
        Code::PageDown => KeyCode::PageDown,
        Code::KeypadBegin => KeyCode::KeypadBegin,
        Code::Tab => KeyCode::Tab,
        Code::BackTab => KeyCode::BackTab,
        Code::Insert => KeyCode::Insert,
        Code::Delete => KeyCode::Delete,
        Code::F(number) => KeyCode::F(number),
        _ => KeyCode::Other,
    };
    let modifiers = [
        (event::KeyModifiers::SHIFT, KeyModifiers::SHIFT),
        (event::KeyModifiers::CONTROL, KeyModifiers::CONTROL),
        (event::KeyModifiers::ALT, KeyModifiers::ALT),
    ]
    .into_iter()
    .filter(|&(held, _)| key.modifiers.contains(held))
    .fold(KeyModifiers::NONE, |all, (_, modifier)| all | modifier);
    let kind = match key.kind {
        event::KeyEventKind::Press => KeyEventKind::Press,
        event::KeyEventKind::Repeat => KeyEventKind::Repeat,
        event::KeyEventKind::Release => KeyEventKind::Release,
    };
    KeyEvent::new_with_kind(code, modifiers, kind)
}

/// Turns the results of leaving the game into the result of the process:
/// `Ok` if all of them succeeded, otherwise the first error, in the order
/// given (the game, the save, the terminal), with every later error printed
/// on standard error first, so a failed save is never hidden by another
/// failure.
///
/// # Errors
///
/// Returns the first error of `results`, which `main` turns into exit
/// code 1 and an `Error:` line on standard error.
pub(crate) fn conclude<const N: usize>(results: [anyhow::Result<()>; N]) -> anyhow::Result<()> {
    let mut errors = results.into_iter().filter_map(Result::err);
    let Some(first) = errors.next() else {
        return Ok(());
    };
    for other in errors {
        eprintln!("Error: {other:?}");
    }
    Err(first)
}

/// Refuses to start the game when standard output is not a terminal, as
/// with `sigilfall > out.txt` or `sigilfall | less`.
///
/// The game draws full screens and reads single key presses, which only
/// make sense in a terminal; on Windows, preparing a redirected output
/// would leave the process waiting forever instead of failing. Checking
/// first ends the process at once, before the terminal is touched.
///
/// # Errors
///
/// Returns an error that says standard output is redirected and how to
/// start the game, when it is not a terminal.
fn require_terminal_output() -> anyhow::Result<()> {
    if io::stdout().is_terminal() {
        return Ok(());
    }
    anyhow::bail!(
        "standard output is not a terminal: Sigilfall draws on the screen, \
         so start it without redirecting its output (no `>` or `|`)"
    )
}

/// Switches the terminal to raw mode, enters the alternate screen, hides the
/// cursor and wraps standard output in a ratatui terminal.
///
/// # Errors
///
/// Returns an error if any of these steps fails, typically because standard
/// output is not an interactive terminal. Steps already applied are undone
/// by the caller through [`restore_terminal`].
fn enter_terminal() -> anyhow::Result<DefaultTerminal> {
    enable_raw_mode().context("cannot switch the terminal to raw mode: is this a terminal?")?;
    execute!(io::stdout(), EnterAlternateScreen, Hide)
        .context("cannot enter the alternate screen of the terminal")?;
    Terminal::new(CrosstermBackend::<Stdout>::new(io::stdout()))
        .context("cannot set up drawing on the terminal")
}

/// Puts the terminal back in its normal state: raw mode off, main screen
/// back, cursor visible.
///
/// Every step is attempted even if an earlier one fails, so as much as
/// possible is restored. Safe to call when the terminal was only partly
/// prepared or already restored.
///
/// # Errors
///
/// Returns the first error met, after all steps have been attempted.
fn restore_terminal() -> io::Result<()> {
    let raw_mode = disable_raw_mode();
    let screen = execute!(io::stdout(), LeaveAlternateScreen, Show);
    raw_mode.and(screen)
}

/// Makes every panic restore the terminal before its message is printed.
///
/// Without this, the panic message would be written to the alternate screen
/// in raw mode and vanish, leaving the shell without a cursor or line
/// editing. The previously installed hook (the standard one by default)
/// still prints the message and backtrace afterwards.
pub(crate) fn install_panic_hook() {
    let print_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // Nothing more can be done about a failed restore while panicking;
        // the panic message below matters more.
        let _ = restore_terminal();
        print_panic(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The application's event for a crossterm press of `code` with
    /// `modifiers`.
    fn pressed(code: event::KeyCode, modifiers: event::KeyModifiers) -> KeyEvent {
        key_event(event::KeyEvent::new(code, modifiers))
    }

    #[test]
    fn every_key_a_keymap_binds_keeps_its_name() {
        use event::KeyCode as Code;

        for (reported, expected) in [
            (Code::Char('é'), KeyCode::Char('é')),
            (Code::Enter, KeyCode::Enter),
            (Code::Esc, KeyCode::Esc),
            (Code::Backspace, KeyCode::Backspace),
            (Code::Left, KeyCode::Left),
            (Code::Right, KeyCode::Right),
            (Code::Up, KeyCode::Up),
            (Code::Down, KeyCode::Down),
            (Code::Home, KeyCode::Home),
            (Code::End, KeyCode::End),
            (Code::PageUp, KeyCode::PageUp),
            (Code::PageDown, KeyCode::PageDown),
            (Code::KeypadBegin, KeyCode::KeypadBegin),
            (Code::F(5), KeyCode::F(5)),
            (Code::CapsLock, KeyCode::Other),
        ] {
            let key = pressed(reported, event::KeyModifiers::NONE);
            assert_eq!(key, KeyEvent::new(expected, KeyModifiers::NONE));
        }
    }

    #[test]
    fn shift_ctrl_and_alt_are_kept_and_other_modifiers_dropped() {
        use event::KeyModifiers as Held;

        let held = Held::SHIFT | Held::CONTROL | Held::ALT | Held::SUPER;
        let key = pressed(event::KeyCode::Char('c'), held);

        assert_eq!(
            key.modifiers,
            KeyModifiers::SHIFT | KeyModifiers::CONTROL | KeyModifiers::ALT
        );
        let plain = pressed(event::KeyCode::Char('c'), Held::SUPER);
        assert_eq!(plain.modifiers, KeyModifiers::NONE);
    }

    #[test]
    fn releases_repeats_and_keypad_digits_are_told_as_reported() {
        use event::{KeyEventKind as Kind, KeyEventState};

        for (reported, expected) in [
            (Kind::Press, KeyEventKind::Press),
            (Kind::Repeat, KeyEventKind::Repeat),
            (Kind::Release, KeyEventKind::Release),
        ] {
            let key = key_event(event::KeyEvent::new_with_kind_and_state(
                event::KeyCode::Char('8'),
                event::KeyModifiers::NONE,
                reported,
                KeyEventState::KEYPAD,
            ));
            assert_eq!(key.code, KeyCode::Char('8'));
            assert_eq!(key.kind, expected);
        }
    }
}
