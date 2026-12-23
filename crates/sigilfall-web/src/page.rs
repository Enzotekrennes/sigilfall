//! The game in the page: what the terminal does for the installed game, done
//! by the browser. Compiled for the browser only.
//!
//! Exposes [`start`], called once the page has loaded the game. It opens the
//! title screen, then lives in the callbacks of the browser: a key plays
//! ([`Page::press`]), a frame draws ([`Page::frame`]) and takes the next
//! step of automatic exploration, and the page being hidden or closed saves
//! the game, which every turn already did.
//!
//! The host page (`page/index.html`) gives the element the screens are drawn
//! in and the messages shown over it, in both languages; this module only
//! chooses which message shows and the language of the page, with the
//! attributes `data-state` and `lang` of its root element.
//!
//! # Renderer
//!
//! Ratzilla has three. `WebGl2Backend` is the one used: it draws every
//! character from an atlas made with the player's own monospace font, in
//! cells cut to the full block `█`, so the walls and the frames join at any
//! size, sharp on dense screens, and it follows the size of the page.
//! `CanvasBackend` was set aside: its cells are 10 × 19 pixels whatever the
//! font, which breaks the lines of the frames, and it has neither bold nor
//! resizing. `DomBackend`, one element per character, counts its characters
//! as 10 × 20 pixels of the window, so it neither fills the page nor fits
//! its font to it; it is the fallback for a browser without WebGL 2, where
//! it shows everything and needs nothing.

use std::cell::RefCell;
use std::panic;
use std::rc::Rc;
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::Backend;
use ratatui::layout::Size;
use ratatui::style::Color;
use ratzilla::backend::webgl2::WebGl2BackendOptions;
use ratzilla::{DomBackend, FontAtlasConfig, WebGl2Backend};
use sigilfall::{
    App, Cli, Clock, ColorSupport, Defaults, EXPLORE_STEP_DELAY, FileNotice, Keyboard, Language,
    MIN_HEIGHT, MIN_WIDTH, SaveFile, State, utc_date,
};
use sigilfall_core::content::Content;
use sigilfall_core::rng::DailyDate;
use wasm_bindgen::prelude::{Closure, JsCast as _, JsValue};
use web_sys::{
    CanvasRenderingContext2d, Document, Element, Event, EventTarget, HtmlCanvasElement,
    HtmlElement, KeyboardEvent, UrlSearchParams, Window, console,
};

use crate::keys::{PageKey, translate};
use crate::storage::{PageFiles, Refused, TextStore};

/// Element the screens are drawn in.
const SCREEN: &str = "screen";

/// Folder of the game's files in the local storage, which every page of the
/// same site shares.
const FOLDER: &str = "sigilfall";

/// Colour around the characters where they do not fill the page: the ink the
/// game and the page are drawn on.
const INK: Color = Color::Rgb(0x0f, 0x0d, 0x15);

/// Fonts the characters are drawn with, the first one installed: the default
/// ones of Windows, macOS and Linux, each with every glyph of the game or
/// completed by the browser. Nothing is downloaded.
const FONTS: [&str; 9] = [
    "Cascadia Mono",
    "JetBrains Mono",
    "SF Mono",
    "Menlo",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Liberation Mono",
    "Consolas",
    "Courier New",
];

/// Largest font size, in CSS pixels. Above it, a larger page shows more of
/// the floor rather than larger characters.
const LARGEST_FONT: u32 = 20;

/// Smallest font size, in CSS pixels, still read without effort. A page
/// where 80 × 24 characters of it do not fit is too small to play.
const SMALLEST_FONT: u32 = 9;

/// How long the size of the page must stay still before the screen is made
/// again for it: making one takes a moment, and dragging the edge of a
/// window changes the size at every frame.
const RESIZE_DELAY: Duration = Duration::from_millis(120);

/// Longest time without drawing: long enough to cost nothing, short enough
/// that today's date on the title turns at midnight, and that a screen lost
/// by the graphics driver comes back.
const IDLE_REDRAW: Duration = Duration::from_secs(1);

/// What the page shows, written in `data-state` on its root element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// The game.
    Game,
    /// A message asking for a larger window.
    TooSmall,
    /// The farewell once the player quit from the title.
    Goodbye,
    /// A message saying the game stopped.
    Failed,
}

impl Shown {
    /// The value of `data-state`.
    const fn name(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::TooSmall => "small",
            Self::Goodbye => "goodbye",
            Self::Failed => "failed",
        }
    }
}

/// The browser's clock: the time since the page was opened, and the wall
/// clock of the system.
#[derive(Debug)]
struct PageClock;

impl Clock for PageClock {
    fn now(&self) -> Duration {
        let elapsed = window()
            .performance()
            .map_or(0.0, |performance| performance.now());
        milliseconds(elapsed)
    }

    fn today(&self) -> DailyDate {
        utc_date(milliseconds(js_sys::Date::now()).as_secs())
    }
}

/// `count` milliseconds, as the browser gives a time; nothing for a time
/// that is not one.
fn milliseconds(count: f64) -> Duration {
    Duration::try_from_secs_f64(count / 1000.0).unwrap_or_default()
}

/// The local storage of the browser, or `None` when it refuses to give it.
#[derive(Debug)]
struct LocalStorage(Option<web_sys::Storage>);

impl LocalStorage {
    /// The storage, or the browser's refusal.
    fn get_storage(&self) -> Result<&web_sys::Storage, Refused> {
        self.0.as_ref().ok_or(Refused)
    }
}

impl TextStore for LocalStorage {
    fn get(&self, key: &str) -> Result<Option<String>, Refused> {
        self.get_storage()?.get_item(key).map_err(|_| Refused)
    }

    fn set(&self, key: &str, text: &str) -> Result<(), Refused> {
        self.get_storage()?.set_item(key, text).map_err(|_| Refused)
    }

    fn remove(&self, key: &str) -> Result<(), Refused> {
        self.get_storage()?.remove_item(key).map_err(|_| Refused)
    }
}

/// Something the application can be drawn on, whatever renders it.
trait Screen {
    /// Draws the current screen of `app`.
    ///
    /// # Errors
    ///
    /// Returns what the renderer reports, as text.
    fn draw(&mut self, app: &App) -> Result<(), String>;

    /// Returns the size of the screen in characters.
    fn size(&self) -> Size;
}

impl<B: Backend> Screen for Terminal<B> {
    fn draw(&mut self, app: &App) -> Result<(), String> {
        Terminal::draw(self, |frame| app.render(frame))
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    fn size(&self) -> Size {
        Terminal::size(self).unwrap_or_default()
    }
}

/// The game in the page: the application and what draws it.
struct Page {
    /// The game.
    app: App,
    /// Its files, asked whether the browser keeps them.
    files: Rc<PageFiles<LocalStorage>>,
    /// Whether the player was told that the browser keeps nothing.
    told_refused: bool,
    /// What draws the screens, or `None` while the page is too small.
    screen: Option<Box<dyn Screen>>,
    /// Font size `screen` was made for.
    font: u32,
    /// What the page shows.
    shown: Shown,
    /// Whether something changed since the last frame drawn.
    dirty: bool,
    /// When the last frame was drawn.
    drawn_at: Duration,
    /// When the size of the page last changed, until the screen has followed.
    resized_at: Option<Duration>,
    /// When the last step of automatic exploration was taken.
    stepped_at: Duration,
}

/// The page, shared by the callbacks of the browser.
type Shared = Rc<RefCell<Page>>;

/// The callback the browser calls for its next frame, empty until it is made.
type FrameCallback = RefCell<Option<Closure<dyn FnMut()>>>;

/// Starts the game in the page.
///
/// A failure to start, or a panic later, shows the message of the page that
/// says the game stopped, with its details in the console of the browser;
/// the game saved is untouched.
pub fn start() {
    panic::set_hook(Box::new(|info| fail(&info.to_string())));
    if let Err(error) = open() {
        fail(&error);
    }
}

/// Shows that the game stopped, for the reason `details`.
fn fail(details: &str) {
    console::error_1(&JsValue::from_str(details));
    show(Shown::Failed);
}

/// Opens the application and gives its callbacks to the browser.
///
/// # Errors
///
/// Returns why the application cannot start, as text for the console.
fn open() -> Result<(), String> {
    let content = Content::load().map_err(|error| error.to_string())?;
    // Reading `localStorage` throws when the browser blocks it.
    let storage = LocalStorage(window().local_storage().ok().flatten());
    let files = Rc::new(PageFiles::new(storage));
    let locale = window().navigator().language().unwrap_or_default();
    let app = App::launch_with_clock(
        ColorSupport::TrueColor,
        Defaults::from_locale(&locale),
        &settings(),
        &content,
        SaveFile::kept_in(files.clone(), FOLDER),
        Box::new(PageClock),
    )
    .map_err(|error| format!("{error:#}"))?;
    let mut page = Page {
        app,
        files,
        told_refused: false,
        screen: None,
        font: 0,
        shown: Shown::Game,
        dirty: true,
        drawn_at: Duration::ZERO,
        resized_at: None,
        stepped_at: Duration::ZERO,
    };
    page.warn_if_refused();
    page.fit()?;
    let page = Rc::new(RefCell::new(page));
    listen(&page);
    animate(page);
    if let Some(screen) = document().get_element_by_id(SCREEN)
        && let Ok(screen) = screen.dyn_into::<HtmlElement>()
    {
        // A page that refuses the focus still gets the keys, heard on the
        // whole window.
        let _ = screen.focus();
    }
    Ok(())
}

/// Reads the settings of this session in the address of the page:
/// `?lang=fr` or `en`, `?keyboard=azerty` or `qwerty`, in any case. Any other
/// value is ignored, as if it were absent.
fn settings() -> Cli {
    let search = window().location().search().unwrap_or_default();
    let given = |name: &str| {
        UrlSearchParams::new_with_str(&search)
            .ok()?
            .get(name)
            .map(|value| value.to_ascii_lowercase())
    };
    Cli {
        lang: given("lang").and_then(|value| match value.as_str() {
            "en" => Some(Language::English),
            "fr" => Some(Language::French),
            _ => None,
        }),
        keyboard: given("keyboard").and_then(|value| match value.as_str() {
            "qwerty" => Some(Keyboard::Qwerty),
            "azerty" => Some(Keyboard::Azerty),
            _ => None,
        }),
        ..Cli::default()
    }
}

impl Page {
    /// Plays `key`; returns whether the game took it, and so whether it must
    /// be kept from the browser.
    fn press(&mut self, key: &PageKey<'_>) -> bool {
        let Some(key) = translate(key) else {
            return false;
        };
        match self.shown {
            Shown::Failed | Shown::TooSmall => return false,
            Shown::Goodbye => {
                if key.code == sigilfall::key::KeyCode::Enter {
                    self.show(Shown::Game);
                }
                return true;
            }
            Shown::Game => {}
        }
        self.app.handle_key(key);
        self.settle();
        true
    }

    /// Does what follows any change of the game: comes back from "Quit",
    /// saves, warns if the browser refused to, and asks for a frame.
    fn settle(&mut self) {
        if self.app.state() == State::Quit {
            // From a game, back to the title, where it can be continued; from
            // the title there is nowhere to go but the farewell.
            let playing = self.app.has_game();
            if let Err(error) = self.app.reopen() {
                console::error_1(&JsValue::from_str(&format!("{error:#}")));
            }
            if !playing {
                self.show(Shown::Goodbye);
            }
        }
        // A walk is saved once it ends, not at each of its steps.
        if !self.app.is_exploring() {
            self.save();
        }
        self.dirty = true;
    }

    /// Writes the game in progress if anything happened in it.
    fn save(&mut self) {
        if let Err(error) = self.app.autosave() {
            console::error_1(&JsValue::from_str(&format!("{error:#}")));
        }
        self.warn_if_refused();
    }

    /// Tells the player, once, that the browser keeps nothing.
    fn warn_if_refused(&mut self) {
        if self.files.is_refused() && !self.told_refused {
            self.told_refused = true;
            self.app.report(FileNotice::StorageRefused);
        }
    }

    /// Shows `shown` in the page.
    fn show(&mut self, shown: Shown) {
        self.shown = shown;
        self.dirty = true;
        show(shown);
    }

    /// Follows the clock, once per frame of the browser: makes the screen
    /// again after a change of size, takes the next step of automatic
    /// exploration when it is due, never waiting for it, and draws if
    /// anything changed.
    ///
    /// # Errors
    ///
    /// Returns what the renderer reports, as text.
    fn frame(&mut self) -> Result<(), String> {
        let now = PageClock.now();
        if self
            .resized_at
            .is_some_and(|resized_at| now.saturating_sub(resized_at) >= RESIZE_DELAY)
        {
            self.resized_at = None;
            self.fit()?;
        }
        if self.app.is_exploring() && now.saturating_sub(self.stepped_at) >= EXPLORE_STEP_DELAY {
            self.stepped_at = now;
            self.app.explore_further();
            self.settle();
        }
        if !self.dirty && now.saturating_sub(self.drawn_at) < IDLE_REDRAW {
            return Ok(());
        }
        self.dirty = false;
        self.drawn_at = now;
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("lang", language_code(self.app.language()));
        }
        match &mut self.screen {
            Some(screen) => screen.draw(&self.app),
            None => Ok(()),
        }
    }

    /// Makes the screen fit the page: the largest font 80 × 24 characters fit
    /// in, up to [`LARGEST_FONT`], or the message of a page too small below
    /// [`SMALLEST_FONT`]. A screen already of that font follows the size of
    /// the page by itself.
    ///
    /// # Errors
    ///
    /// Returns why no renderer works in this browser, as text.
    fn fit(&mut self) -> Result<(), String> {
        let container = document()
            .get_element_by_id(SCREEN)
            .ok_or("the page has no screen element")?;
        self.dirty = true;
        let fitting = (SMALLEST_FONT..=LARGEST_FONT)
            .rev()
            .find(|&font| holds_the_game(&container, font));
        let Some(mut font) = fitting else {
            if self.shown == Shown::Game {
                self.show(Shown::TooSmall);
            }
            return Ok(());
        };
        if self.shown == Shown::TooSmall {
            self.show(Shown::Game);
        }
        if self.screen.is_some() && self.font == font {
            return Ok(());
        }
        // The renderer measures the characters itself, and can find them a
        // pixel larger.
        loop {
            container.set_inner_html("");
            let screen = make_screen(&container, font)?;
            let size = screen.size();
            let fits = size.width >= MIN_WIDTH && size.height >= MIN_HEIGHT;
            if fits || font == SMALLEST_FONT {
                self.font = font;
                self.screen = Some(screen);
                return Ok(());
            }
            font -= 1;
        }
    }
}

/// Makes a screen of the size of `container` with characters of `font` CSS
/// pixels: WebGL 2, or one element per character without it.
///
/// # Errors
///
/// Returns why neither works, as text.
fn make_screen(container: &Element, font: u32) -> Result<Box<dyn Screen>, String> {
    let options = WebGl2BackendOptions::new()
        .grid_id(SCREEN)
        // The style sheet sizes the canvas, so it follows the page.
        .disable_auto_css_resize()
        .canvas_padding_color(INK)
        .font_atlas_config(FontAtlasConfig::dynamic(&FONTS, pixels(font)));
    let made = WebGl2Backend::new_with_options(options)
        .map_err(|error| error.to_string())
        .and_then(|backend| Terminal::new(backend).map_err(|error| error.to_string()));
    let refused = match made {
        Ok(terminal) => return Ok(Box::new(terminal)),
        Err(refused) => refused,
    };
    console::warn_1(&JsValue::from_str(&format!(
        "WebGL 2 is not available, the screen is drawn without it: {refused}"
    )));
    container.set_inner_html("");
    DomBackend::new_by_id(SCREEN)
        .map_err(|error| error.to_string())
        .and_then(|backend| Terminal::new(backend).map_err(|error| error.to_string()))
        .map(|terminal| Box::new(terminal) as Box<dyn Screen>)
}

/// `font` as the size a renderer takes.
fn pixels(font: u32) -> f32 {
    // Font sizes are at most `LARGEST_FONT`, far below the 2^24 whole
    // numbers an `f32` holds exactly.
    font as f32
}

/// Returns whether 80 × 24 characters of `font` CSS pixels fit in
/// `container`, measured on the full block, which fills a cell.
///
/// Measured in physical pixels and rounded up, as the renderer draws them. A
/// browser that measures nothing counts the characters as 0.6 × 1.2 of the
/// font size, usual for a monospace font.
fn holds_the_game(container: &Element, font: u32) -> bool {
    let density = window().device_pixel_ratio();
    let size = f64::from(font) * density;
    let (width, height) =
        measure_block(size).unwrap_or_else(|| ((size * 0.6).ceil(), (size * 1.2).ceil()));
    f64::from(container.client_width()) * density >= width * f64::from(MIN_WIDTH)
        && f64::from(container.client_height()) * density >= height * f64::from(MIN_HEIGHT)
}

/// The width and height of the full block at `size` pixels in the first of
/// [`FONTS`] installed, rounded up, or `None` when the browser cannot tell.
fn measure_block(size: f64) -> Option<(f64, f64)> {
    let canvas = document().create_element("canvas").ok()?;
    let context = canvas
        .dyn_into::<HtmlCanvasElement>()
        .ok()?
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    let fonts = FONTS.map(|font| format!("'{font}'")).join(", ");
    context.set_font(&format!("{size}px {fonts}, monospace"));
    let block = context.measure_text("\u{2588}").ok()?;
    let width = block.actual_bounding_box_left() + block.actual_bounding_box_right();
    let height = block.actual_bounding_box_ascent() + block.actual_bounding_box_descent();
    (width > 0.0 && height > 0.0).then(|| (width.ceil(), height.ceil()))
}

/// Gives the browser the callbacks of `page`: the keys, the changes of size,
/// and the moments the page may be about to vanish.
fn listen(page: &Shared) {
    let window = window();
    let pressed = Rc::clone(page);
    on(&window, "keydown", move |event| {
        let Some(event) = event.dyn_ref::<KeyboardEvent>() else {
            return;
        };
        // Enter follows a link that has the focus, it does not play.
        if event.key() == "Enter" && is_on_a_link(event) {
            return;
        }
        let key = PageKey {
            key: &event.key(),
            code: &event.code(),
            shift: event.shift_key(),
            ctrl: event.ctrl_key(),
            alt: event.alt_key(),
            meta: event.meta_key(),
            alt_graph: event.get_modifier_state("AltGraph"),
            composing: event.is_composing(),
        };
        if pressed.borrow_mut().press(&key) {
            event.prevent_default();
        }
    });
    let resized = Rc::clone(page);
    on(&window, "resize", move |_| {
        resized.borrow_mut().resized_at = Some(PageClock.now());
    });
    // Closing, reloading or leaving the page, then hiding it: a phone or a
    // browser short of memory can end a hidden page without another word.
    let left = Rc::clone(page);
    on(&window, "pagehide", move |_| left.borrow_mut().save());
    let hidden = Rc::clone(page);
    on(&document(), "visibilitychange", move |_| {
        let mut page = hidden.borrow_mut();
        page.save();
        page.dirty = true;
    });
}

/// Returns whether `event` was sent to a link of the page.
fn is_on_a_link(event: &KeyboardEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .is_some_and(|element| element.tag_name().eq_ignore_ascii_case("a"))
}

/// Calls `callback` for every event `name` of `target`, for as long as the
/// page lives.
fn on(target: &EventTarget, name: &str, callback: impl FnMut(Event) + 'static) {
    let callback = Closure::<dyn FnMut(Event)>::new(callback);
    if target
        .add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())
        .is_err()
    {
        console::error_1(&JsValue::from_str(&format!("cannot listen to {name}")));
    }
    // The browser owns it from here on.
    callback.forget();
}

/// Calls [`Page::frame`] for every frame of the browser, until one fails.
fn animate(page: Shared) {
    let callback: Rc<FrameCallback> = Rc::default();
    let next = Rc::clone(&callback);
    *callback.borrow_mut() = Some(Closure::new(move || {
        if let Err(error) = page.borrow_mut().frame() {
            fail(&error);
            return;
        }
        request_frame(&next);
    }));
    request_frame(&callback);
}

/// Asks the browser to call `callback` at its next frame.
fn request_frame(callback: &FrameCallback) {
    if let Some(callback) = &*callback.borrow()
        && window()
            .request_animation_frame(callback.as_ref().unchecked_ref())
            .is_err()
    {
        fail("the browser draws no frame");
    }
}

/// Writes what the page shows on its root element, for the style sheet.
fn show(shown: Shown) {
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("data-state", shown.name());
    }
}

/// The code of `language` in the attribute `lang` of the page.
const fn language_code(language: Language) -> &'static str {
    match language {
        Language::English => "en",
        Language::French => "fr",
    }
}

/// The window of the page.
///
/// # Panics
///
/// Panics outside a page, where the game is never started.
fn window() -> Window {
    web_sys::window().expect("the game runs in a page")
}

/// The document of the page.
///
/// # Panics
///
/// Panics outside a page, where the game is never started.
fn document() -> Document {
    window().document().expect("the game runs in a page")
}
