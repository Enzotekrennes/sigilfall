# Changelog

What changes for players in each version. The section of a version opens the notes of its GitHub release.

## 0.2.0

### Added

- **Play in your browser**, with nothing to install: <https://enzotekrennes.github.io/sigilfall/web/>. It is the same game, in English or French, and the browser keeps your saved run and options.
- **Windows installer package** (`.msi`): it installs the game in Program Files and adds it to the PATH.
- **Documentation site** in English and French: <https://enzotekrennes.github.io/sigilfall/>.

### Changed

- The Linux binary is now built on Ubuntu 24.04, so it may need a more recent glibc than 0.1.0 did. On an older distribution, install from source with `cargo install`.

The dungeons, the rules and the save format are the same as in 0.1.0: a seed gives the same dungeon, and a run saved with 0.1.0 can be continued.

## 0.1.0

First release: a ten-floor dungeon crawler for the terminal, with sigils to learn and draw, runs shared by seed, a daily dungeon, saved games, English and French, QWERTY and AZERTY keyboards.
