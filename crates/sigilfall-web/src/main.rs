//! Entry point of the web page, called once the page has loaded the game;
//! everything happens in `sigilfall_web::page`.

/// Starts the game in the page.
#[cfg(target_arch = "wasm32")]
fn main() {
    sigilfall_web::page::start();
}

/// Says how to build the page: this program only runs in one.
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("sigilfall-web runs in a browser: build its page with `npm run build:web` in site/");
}
