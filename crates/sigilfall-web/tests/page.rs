//! The web version as the player meets it, without a browser: the
//! application started on [`PageFiles`] over a pretended local storage, the
//! keys of the page, and the screens read back as text. The page can vanish
//! at any moment, so "closing the tab" is dropping the application without a
//! word.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use sigilfall::{App, Cli, Clock, ColorSupport, Defaults, FileNotice, SaveFile, State, utc_date};
use sigilfall_core::content::Content;
use sigilfall_core::rng::DailyDate;
use sigilfall_web::keys::{PageKey, translate};
use sigilfall_web::storage::{PageFiles, Refused, TextStore};

/// A local storage that keeps what it is given until it is told to refuse.
#[derive(Debug, Default)]
struct Storage {
    /// The texts kept, by name.
    texts: RefCell<BTreeMap<String, String>>,
    /// Whether writing and deleting are refused, as when it is full.
    full: Cell<bool>,
    /// Whether everything is refused, reading too, as when it is blocked.
    blocked: Cell<bool>,
}

/// The storage of the tests, shared by the tabs opened on it.
#[derive(Debug, Clone, Default)]
struct Shared(Rc<Storage>);

impl Shared {
    /// The text named `key`, whatever the storage refuses.
    fn kept(&self, key: &str) -> Option<String> {
        self.0.texts.borrow().get(key).cloned()
    }
}

impl TextStore for Shared {
    fn get(&self, key: &str) -> Result<Option<String>, Refused> {
        if self.0.blocked.get() {
            return Err(Refused);
        }
        Ok(self.kept(key))
    }

    fn set(&self, key: &str, text: &str) -> Result<(), Refused> {
        if self.0.blocked.get() || self.0.full.get() {
            return Err(Refused);
        }
        let mut texts = self.0.texts.borrow_mut();
        texts.insert(key.to_owned(), text.to_owned());
        Ok(())
    }

    fn remove(&self, key: &str) -> Result<(), Refused> {
        if self.0.blocked.get() || self.0.full.get() {
            return Err(Refused);
        }
        self.0.texts.borrow_mut().remove(key);
        Ok(())
    }
}

/// A clock stopped on 2026-12-23.
#[derive(Debug)]
struct Stopped;

impl Clock for Stopped {
    fn now(&self) -> Duration {
        Duration::ZERO
    }

    fn today(&self) -> DailyDate {
        utc_date(1_798_000_000)
    }
}

/// Name of the save in the storage.
const SAVE: &str = "sigilfall/save.ron";
/// Name of the options in the storage.
const OPTIONS: &str = "sigilfall/options.ron";

/// The page opened on `storage` in a browser speaking `locale`, with the
/// files it keeps.
fn open(storage: &Shared, locale: &str) -> (App, Rc<PageFiles<Shared>>) {
    let files = Rc::new(PageFiles::new(storage.clone()));
    let mut app = App::launch_with_clock(
        ColorSupport::TrueColor,
        Defaults::from_locale(locale),
        &Cli::default(),
        &Content::load().expect("the shipped content is valid"),
        SaveFile::kept_in(files.clone(), "sigilfall"),
        Box::new(Stopped),
    )
    .expect("the game starts whatever the storage holds");
    if files.is_refused() {
        app.report(FileNotice::StorageRefused);
    }
    (app, files)
}

/// The 80 × 24 screen of `app`, as text.
fn screen(app: &App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    terminal.backend().to_string()
}

/// Presses the keys named `names` on the page, saving after each as the
/// page does.
fn press(app: &mut App, names: &[&str]) {
    for &key in names {
        let key = PageKey {
            key,
            ..PageKey::default()
        };
        app.handle_key(translate(&key).expect("a key of the game"));
        app.autosave().unwrap();
    }
}

/// Starts a game on the seed 42 from the title of `app`, which offers no
/// saved game.
fn start_seed_42(app: &mut App) {
    press(app, &["ArrowDown", "Enter", "4", "2", "Enter"]);
    assert_eq!(app.state(), State::Playing);
}

#[test]
fn a_game_survives_a_tab_closed_without_warning() {
    let storage = Shared::default();
    let (mut app, files) = open(&storage, "en-US");
    start_seed_42(&mut app);
    assert!(storage.kept(SAVE).is_some(), "saved from the first turn");
    press(&mut app, &[".", ".", "."]);
    let left = screen(&app);
    assert!(left.contains("Turn 4"), "{left}");
    drop(app);

    let (mut app, _) = open(&storage, "en-US");
    let title = screen(&app);
    assert!(title.contains("Continue"), "{title}");
    assert!(title.contains("turn 4"), "{title}");
    press(&mut app, &["Enter"]);
    assert!(screen(&app).contains("Turn 4"));
    assert!(!files.is_refused());
}

#[test]
fn quitting_a_game_goes_back_to_the_title_which_offers_to_continue() {
    let storage = Shared::default();
    let (mut app, _) = open(&storage, "en-US");
    start_seed_42(&mut app);
    press(&mut app, &[".", "q"]);
    assert_eq!(app.state(), State::Quit);
    assert!(app.has_game());

    app.reopen().unwrap();

    assert!(!app.has_game());
    let title = screen(&app);
    assert!(title.contains("Continue"), "{title}");
    press(&mut app, &["Enter"]);
    assert_eq!(app.state(), State::Playing);
    assert!(screen(&app).contains("Turn 2"));
}

#[test]
fn quitting_the_title_opens_it_again() {
    let storage = Shared::default();
    let (mut app, _) = open(&storage, "en-US");
    press(&mut app, &["q"]);
    assert_eq!(app.state(), State::Quit);
    assert!(!app.has_game());

    app.reopen().unwrap();

    assert!(matches!(app.state(), State::Title(_)));
    assert_eq!(storage.kept(SAVE), None);
}

#[test]
fn a_blocked_storage_is_told_and_the_game_is_kept_while_the_page_lives() {
    let storage = Shared::default();
    storage.0.blocked.set(true);
    for (locale, notice) in [
        ("en-US", "This browser keeps nothing"),
        ("fr-CA", "Ce navigateur ne garde rien"),
    ] {
        let (mut app, files) = open(&storage, locale);
        assert!(files.is_refused());
        let title = screen(&app);
        assert!(title.contains(notice), "{title}");

        start_seed_42(&mut app);
        press(&mut app, &[".", "q"]);
        app.reopen().unwrap();
        press(&mut app, &["Enter"]);
        assert_eq!(app.state(), State::Playing, "{locale}: continued");
    }
}

#[test]
fn a_storage_that_fills_up_during_a_game_loses_nothing_until_the_page_closes() {
    let storage = Shared::default();
    let (mut app, files) = open(&storage, "en-US");
    start_seed_42(&mut app);
    let before = storage.kept(SAVE);
    storage.0.full.set(true);
    press(&mut app, &["."]);

    assert!(files.is_refused());
    assert_eq!(storage.kept(SAVE), before, "the last save kept is whole");
    app.report(FileNotice::StorageRefused);
    let log = screen(&app);
    assert!(log.contains("This browser keeps nothing"), "{log}");

    // Room again: the next turn is kept for good.
    storage.0.full.set(false);
    press(&mut app, &["."]);
    assert_ne!(storage.kept(SAVE), before);
    drop(app);
    assert!(screen(&open(&storage, "en-US").0).contains("turn 3"));
}

#[test]
fn a_damaged_save_is_set_aside_and_told() {
    for damaged in ["", "(format_version: 4, seed:", "not a save", "\u{0}é"] {
        let storage = Shared::default();
        storage.set(SAVE, damaged).unwrap();

        let (mut app, _) = open(&storage, "en-US");

        let title = screen(&app);
        assert!(title.contains("could not be read"), "{damaged:?}\n{title}");
        assert!(!title.contains("Continue"), "{damaged:?}\n{title}");
        assert_eq!(storage.kept(SAVE), None);
        let aside = storage.kept("sigilfall/save.ron.bad");
        assert_eq!(aside.as_deref(), Some(damaged));
        start_seed_42(&mut app);
    }
}

#[test]
fn a_damaged_save_in_a_full_storage_does_not_stop_the_game() {
    let storage = Shared::default();
    storage.set(SAVE, "not a save").unwrap();
    storage.0.full.set(true);

    let (mut app, files) = open(&storage, "en-US");

    assert!(files.is_refused());
    start_seed_42(&mut app);
}

#[test]
fn an_oversized_save_is_refused_without_being_parsed() {
    let storage = Shared::default();
    let limit = usize::try_from(sigilfall::MAX_FILE_BYTES).unwrap();
    storage.set(SAVE, &" ".repeat(limit + 1)).unwrap();

    let title = screen(&open(&storage, "en-US").0);

    assert!(title.contains("larger than 4 MiB"), "{title}");
}

#[test]
fn damaged_options_give_the_defaults_and_say_so() {
    let storage = Shared::default();
    storage
        .set(OPTIONS, "(format_version: 1, glyphs: 3)")
        .unwrap();

    let title = screen(&open(&storage, "en-US").0);

    assert!(title.contains("options file could not be read"), "{title}");
}

#[test]
fn an_option_changed_is_kept_and_wins_over_the_browser() {
    let storage = Shared::default();
    let (mut app, _) = open(&storage, "en-US");
    // Options is the entry before Quit; Language its fourth line.
    press(&mut app, &["End", "ArrowUp", "Enter"]);
    press(
        &mut app,
        &["ArrowDown", "ArrowDown", "ArrowDown", "ArrowRight"],
    );
    drop(app);

    let kept = storage.kept(OPTIONS).expect("written at once");
    assert!(kept.contains("language: French"), "{kept}");
    let title = screen(&open(&storage, "en-US").0);
    assert!(title.contains("Nouvelle partie"), "{title}");
}

#[test]
fn a_french_browser_starts_in_french_on_azerty() {
    let (mut app, _) = open(&Shared::default(), "fr-FR");
    assert!(screen(&app).contains("Nouvelle partie"));
    start_seed_42(&mut app);

    // `(` is the key of 5 without Shift: wait.
    press(&mut app, &["("]);

    let game = screen(&app);
    assert!(game.contains("zqsd"), "{game}");
    assert!(game.contains("Tour 2"), "{game}");
}
