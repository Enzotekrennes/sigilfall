//! Entry point of the Sigilfall terminal game: the program itself is
//! [`sigilfall::terminal`], in the library beside this file, which shares
//! its screens with the web version.

/// Runs the game until the player quits (see [`sigilfall::terminal::run`]).
///
/// # Errors
///
/// Returns the errors of [`sigilfall::terminal::run`], printed on standard
/// error with exit code 1.
fn main() -> anyhow::Result<()> {
    sigilfall::terminal::run()
}
