# Architecture

Sigilfall is a Cargo workspace with three crates: the game's rules in a
library, the interface and the terminal application on top of it, and the
page that runs the same interface in a browser.

| Crate | Kind | Responsibility |
|---|---|---|
| `crates/sigilfall-core` | library | Game logic: world state, turn order, dungeon generation, combat, sigils, items, content loading, saves. |
| `crates/sigilfall` | library and binary | The interface: keymaps, screens, rendering, the files kept between runs. With its default feature `terminal`, the terminal application too: command line, disk, crossterm. |
| `crates/sigilfall-web` | binary for WebAssembly | The interface in a page: the browser's keys, clock, storage and drawing. Published with the site, never in a release. |

## The boundary

- **`sigilfall-core` depends on no terminal crate.** No rendering, terminal
  or input library appears in its dependency tree (`cargo tree -p
  sigilfall-core`): it depends on `rand`, `rand_chacha`, `serde`, `ron`,
  `slotmap` and `thiserror` only. The compiler therefore checks that the
  rules never draw or read a key, and every rule is tested without a
  terminal.
- **The core produces no text.** `Game::submit` returns `Event`s, plain
  data; the binary turns them into English or French sentences
  (`messages`). The only words the core holds are the names of the content,
  in both languages, with the gender and article French needs.
- Dependencies point from the interface to the core, never the other way.
- The interface decides nothing about the game: it maps keys to `Action`s,
  submits them, and draws the state it reads back.
- **The interface does not know where it runs.** What belongs to the
  terminal, crossterm, clap, the disk and the system's locale, is behind the
  feature `terminal` of `crates/sigilfall`, on by default. The rest goes
  through its own `KeyEvent`, the `Clock` and `Files` traits and a ratatui
  `Frame`. `sigilfall-web` builds the library without the feature for
  `wasm32-unknown-unknown`, so the compiler checks this boundary too.

## Modules

### `sigilfall-core`

| Module | Responsibility |
|---|---|
| `action` | `Action`, what an actor can attempt on its turn (move, wait, cast, pick up, use, drop, descend, explore), and `resolve`, which checks a move against the map. |
| `actor` | `Actor` and `ActorId`: the player and the monsters, their position, speed, energy, hit points, essence and held turns. |
| `ai` | `choose_action`: a monster chases the player it sees by A*, goes to where it last saw it, then waits. |
| `combat` | The player's starting values and the damage formula of a blow. |
| `content` | `Content`: the monster, sigil and item definitions, the spawn tables and the floor kinds, parsed from the RON files embedded in the crate and validated, with errors naming the file, entry, field and line. Every entry is named in English and in French (`name`, `name_fr`; a creature also in the plural, `plural`, `plural_fr`): a name missing in either language is a loading error. |
| `content::french` | `FrenchNoun` and `Gender`: the French name of a creature or an item, written with its definite article (`Masculine("le hiérophante")`, `Feminine("l'ombre")`), so the elision is the content's choice, never guessed from spelling. |
| `content::check` | Field checks shared by every kind of entry. |
| `content::entry_file` | Reads a content file's RON text into raw entries, keeping their line numbers. |
| `content::error` | `ContentError`, every way a content file can be wrong. |
| `content::monster`, `content::monster_file` | Monster definitions, their rules, and the shape of a monster entry. |
| `content::sigil`, `content::sigil_file` | Sigil definitions (pattern, effect, power, targeting, depth, known from the start or not), their rules, and the shape of a sigil entry. |
| `content::item`, `content::item_file` | Item definitions, their rules, and the shape of an item entry. |
| `content::spawn`, `content::spawn_file` | Spawn tables: how often each monster and item is drawn, floor by floor. |
| `content::floor`, `content::floor_file` | `FloorKind` (rooms or caves) and the floor rules: the weight of each kind, floor by floor, with the checks a rule must pass. |
| `event` | `Event`: what happened during a turn (moved, attacked, died, sigil cast, glyph learned, picked up, descended, seal broken…). |
| `explore` | `explore_step`: the step of automatic exploration towards the nearest unseen cell next to known ground, by a Dijkstra map planned on what the player remembers. |
| `fov` | Symmetric shadowcasting in integer fractions, within an elliptical `SightRange`: 16 cells along a row, 8 along a column (`SIGHT_RANGE`). |
| `game` | `Game`, the game in progress, and its single entry point `Game::submit`; `Status`, playing, lost or won. |
| `game::world` | What the current floor holds: map, actors, items, engraved glyphs, the player's inventory. |
| `game::cast` | What `Action::Cast` does: cost, essence, target, effect, backlash. |
| `game::inventory` | What picking up, using and dropping an item do. |
| `game::descent` | What `Action::Descend` does: the next floor of the seed, with the player's belongings; on the seal of the bottom floor, the victory that ends the run. |
| `game::explore` | What `Action::Explore` does: a move chosen by `explore`, never a blow, refused when nothing is left to explore. |
| `game::saved` | Turns a game into the records of a save and back, checking every value read. |
| `generation` | A floor built from the seed and the depth: its kind, layout, start, stairs (the seal on the bottom floor, `is_bottom_floor`), monsters, glyphs and items. |
| `generation::bsp` | Rooms and corridors laid out by binary space partitioning. |
| `generation::caves` | One natural cave grown by a cellular automaton, cut down to its largest connected area, and grown again (8 times at most) while that area is under 900 cells. |
| `geometry` | `Position` and the eight `Direction`s. |
| `item` | `Item` and `ItemId`: things on the floor or in the player's pack, and the pack's capacity. |
| `map` | `Map` and `Tile` (wall, floor, stairs down, seal): the grid of a floor, the cells in view and those remembered. |
| `path` | Reachability and distances on a map. |
| `path::flood` | Flood fill: the cells reachable from a cell. |
| `path::dijkstra` | Dijkstra maps: the step distance from every cell to a set of goals. |
| `path::astar` | A*: a shortest walk between two cells. |
| `rng` | `Seed`, and the random streams derived from (seed, depth, purpose); `DailyDate` and `Seed::daily`, the seed of the daily dungeon of a UTC date. |
| `save` | A game written as versioned RON text, and read back. |
| `save::record` | The records a save is made of. |
| `save::slots` | Slot maps as a save records them: the keys in use and the order in which freed slots are reused. |
| `save::error` | `SaveError`, every way writing or reading a save can fail. |
| `schedule` | The energy-based turn order and the cost of each action. |
| `sigil` | Sigils: traces on the 3 × 3 grid, their recognition, the grimoire and the rules of casting. |
| `sigil::trace` | `Node` and `Trace`: the grid and the rules a trace follows. |
| `sigil::recognition` | `recognize`: a finished trace matched against the known sigils by edit distance; `is_unknown_pattern`: a fizzle that is no near miss of a known sigil. |
| `sigil::grimoire` | `Grimoire`: the sigils the player knows, those every run starts with (`known_at_start`) and those learnt from glyphs. |
| `sigil::casting` | Essence, the reach of spells (`SPELL_RANGE`, 8 cells, for spells aimed in a direction; `NEAREST_FOE_REACH`, the disc of radius 8, for spells on the nearest foe in sight), cast quality and backlash. |
| `stats` | `Stats`: what the player did during the run, for the death summary. |

### `sigilfall`

| Module | Responsibility |
|---|---|
| `main` | Calls `terminal::run`. |
| `terminal` | Reads the command line, prepares and restores the terminal (also on a panic), runs the event loop, translates the keys of crossterm and saves the game on leaving. With the feature `terminal` only. |
| `key` | `KeyEvent`, a key press as the interface reads it, whichever program reports it. |
| `cli` | `Cli`: the `--seed`, `--daily`, `--ascii`, `--lang` and `--keyboard` options, parsed by clap; the help is in English, as for most command-line tools. |
| `language` | `Language` (English or French), its default read from the system's locale (`sys-locale`, `Language::from_locale`), and the order the options screen goes through. |
| `keyboard` | `Keyboard` (QWERTY or AZERTY), its default guessed from the system's locale (`Keyboard::from_locale`: AZERTY for the French of France or Belgium), and the order the options screen goes through. |
| `app` | `App`: the screen state machine (title, seed entry, confirmation, options, game, sigil overlay, inventory, end screen), and the handling of each key; what an event loop asks of it, in a terminal or in a page (`explore_further`, `autosave`, `reopen`). |
| `app::exploring` | The walk of automatic exploration (`x`): when it stops, its step limit and the pause between steps. |
| `input` | The keymaps of each keyboard layout: one table of bindings per kind of screen (`game_bindings`, `trace_bindings`…) and one function that looks a key press up in it; the keys the key help names (`key_names`). Only presses count, not releases. |
| `clock` | Where the application reads the wall-clock time, for the end screen's short grace period only; tests replace it with a manual clock, the web version with the browser's. Game time never depends on it. |
| `casting` | The sigil overlay's own state: the trace being drawn, the direction prompt, the verdict of a cast. |
| `messages` | The catalogue: every sentence and label the player reads, in English and in French, including the description of each `Event` and the notices about files (`FileNotice`, worded when shown). |
| `messages::labels` | `Labels`, the fixed texts of every screen, with an `ENGLISH` and a `FRENCH` value the compiler requires to be complete. |
| `messages::grammar` | Articles, elision and agreement: how a sentence names a creature or an item in each language. |
| `message_log` | The message log: lines with a tone, oldest first, with a bounded history. |
| `persist` | `Files`, what holds the files (the disk, or the browser's storage); the data folder (`SIGILFALL_DATA_DIR` or the system's), `save.ron` and `options.ron`, written atomically; why a file could not be read, as facts (`SaveRefusal`, `OptionsProblem`) that `messages` words. |
| `theme` | The colour tokens (see [Visual identity](#visual-identity)), the four colour modes and the light theme, colour detection, the player's options with the system's `Defaults`, and the language and the keyboard layout the theme's screens write and name keys for. |
| `theme::glyphs` | Every character the screens draw with, in Unicode and in ASCII. |
| `ui` | Drawing with ratatui from read-only state: picks the screen for the terminal's size (a resize message under 80 × 24). |
| `ui::camera` | Which part of the 80 × 40 floor the map area shows, centred on the player. |
| `ui::game` | The game screen: status line, map, side panel, log, key help. |
| `ui::hud` | The side panel: health, essence, sigils known, what is in view. |
| `ui::log` | The message log under the map. |
| `ui::sigil` | The sigil overlay: the grid with the trace stroke by stroke, the time and essence it costs, the direction prompt and the verdict. |
| `ui::grimoire` | The grimoire beside the grid. |
| `ui::inventory` | The inventory over the map. |
| `ui::death` | The death summary: cause, depth, kills, sigils cast, the seed to replay; and the summary it shares with the victory screen. |
| `ui::victory` | The victory screen, once the seal is broken: the same summary as a death, under its own title and line. |
| `ui::title` | The title screen, its menu, the seed entry and the confirmation before a saved game is abandoned. |
| `ui::options` | The options screen: glyphs, colours, theme, language and keyboard layout, each language named in itself. |

### `sigilfall-web`

| Module | Responsibility |
|---|---|
| `main` | Starts the page; on a desktop, says how to build it. |
| `page` | The browser's clock, the settings in the address (`?lang=`, `?keyboard=`), the choice of the renderer and of the font size, and the callbacks: a key plays, a frame draws and takes the next step of automatic exploration, hiding or leaving the page saves. |
| `keys` | A `keydown` event turned into a `KeyEvent`, or left to the browser: anything with Ctrl, Cmd or Alt, but not a character typed with AltGr. |
| `storage` | `PageFiles`: the `Files` of the interface in `localStorage`, and in memory when the browser refuses it. |
| `page/` | The host page: its messages in both languages, its style, the check that WebAssembly exists. |

`cd site && npm run build:web` builds it into `site/public/web/`, which git
ignores and the site serves at `/sigilfall/web/`; the `docs` workflow runs
the same command. It needs `rustup target add wasm32-unknown-unknown` and
`wasm-bindgen` in the version of `Cargo.lock`. To play the local build:
`npm ci`, then `npm run dev`, and open
`http://localhost:4321/sigilfall/web/index.html`.

## Flows

### A key press becomes a turn

1. `terminal::play` draws the screen, then waits for a key (crossterm). In a
   page, `page` draws when something changed and is called with each key.
2. `input` turns the key into a command for the active screen, through
   the table of the keyboard layout in use (which the theme carries);
   releases, repeats and unbound keys do nothing.
3. On the game screen, a command that acts becomes an `Action` and goes to
   `Game::submit`. A sigil is drawn in the overlay first and submitted
   whole, as one `Action::Cast`, once validated.
4. `Game::submit` applies the player's action. An action the rules refuse
   (a wall, no stairs here, not enough essence) costs nothing. Otherwise
   its cost is taken from the player's energy and the scheduler runs: on
   every tick each actor gains its speed in energy, and an actor with 100
   or more acts, ties going to the oldest actor. The field of view is
   recomputed from the player's new cell first, so the monsters act on
   what the player now sees (they see through it, D16); they choose with
   `ai` until it is the player's turn again.
5. Everything that happened comes back as `Vec<Event>`, which also feeds
   `Stats`.
6. The application turns the events into sentences (`messages`), appends
   them to the `message_log`, moves to the end screen if the game is over
   (the death summary or, once the seal is broken, the victory screen,
   chosen on `Game::status`), and the next frame draws the new state.

### Generation from a seed

A run has one `Seed` (a `u64`). `Seed::stream(depth, purpose)` derives an
independent ChaCha8 stream for each floor and each purpose. `FloorKind`
draws the kind of the floor first, rooms or caves, weighted by the rules of
`floors.ron` for that depth; it has a stream of its own so that choosing a
kind never shifts the draws of a layout, and a floor of rooms stays the one
it was before caves existed. `Generation` then builds the floor: the layout
(rooms and corridors by BSP, or one cave grown by a cellular automaton),
the start (a random room, or one end of the cave), stairs on the cell
farthest from the start by a Dijkstra map (on the bottom floor, 10, the
seal takes their cell and there are no stairs), monsters out of sight of the
start, two glyphs (of sigils not known from the start; one only where a
single such sigil can be found) and items, placed by the same steps for both
kinds.
`Gameplay` draws the damage rolls and backlashes on that floor. A floor is
a pure function of the seed, its depth and the content, whatever was played
above.
The daily dungeon is a run of `Seed::daily(date)`: the UTC date, packed
as year, month and day, mixed with a fixed tag through SplitMix64, so two
dates never share a seed. The binary reads the date from its clock; the
core never does.

### Content

`monsters.ron`, `sigils.ron`, `items.ron`, `spawns.ron` and `floors.ron`
live in `crates/sigilfall-core/content` and are embedded in the binary with
`include_str!`. `Content::load` parses them at start-up and validates every
entry (bounds, cross references, sigil patterns at least 3 edits apart, a
sigil to find on the first floor, a floor kind for every floor…); a test
checks that the shipped files are valid, so an installed binary never meets
an invalid one.

### Saves

Quitting a game (`q` or Ctrl+C) writes it: `save::to_string` turns the game
into RON records headed by a format version, `persist` writes them to
`save.ron.tmp` and renames it over `save.ron`. At launch, a readable save
offers "Continue" on the title screen; `save::from_str` rebuilds the game,
including the gameplay stream and the order in which freed slot-map keys
are reused, so the resumed game plays exactly as it would have. An
unreadable save is renamed `save.ron.bad`, and the player reads why, cause
first, with whatever it quotes from the file bounded and stripped of
control characters. A save or options file larger than 4 MiB is never read
whole, and a leftover `save.ron.tmp` is deleted, never written through, so
a link in its place cannot redirect a write. The save is deleted the moment
the player dies. A game whose seal was broken is over too (`Status::Won`):
`Game::submit` takes no action any more, as after a death.

In a page, the same files hold the same text in `localStorage`, under the
keys `sigilfall/save.ron` and `sigilfall/options.ron`, read with the same
checks. Nothing announces for sure that a tab closes, so the game is saved
after every key, at the end of a walk of automatic exploration, and when the
page is hidden or left. Quitting a game goes back to the title, where
"Continue" resumes it. When the browser refuses the storage, the files stay
in memory for the visit and the player is told so.

## Decisions

Each line gives the choice, then the alternative set aside.

| # | Choice | Set aside |
|---|---|---|
| D1 | Two crates, core library and terminal binary, so the compiler enforces the boundary. | One crate with modules, where rules could import ratatui by mistake. |
| D2 | Plain structures: a `World` with the map and `SlotMap`s of actors and items, with generational keys and a deterministic order. | An ECS (bevy_ecs, hecs): indirection for fewer than ten kinds of entities, and a query order that threatens seed reproducibility. |
| D3 | Energy scheduler from the start: speed per tick, act at 100, a cost per action, ties by creation order. | Player-then-monsters alternation, or a timestamp priority queue. |
| D4 | `Game::submit(Action) -> Vec<Event>`: the core returns data, the binary writes the text. | Game logic that writes messages itself. |
| D5 | A `u64` seed and one random stream per (depth, purpose). | A single shared generator, where a floor would depend on what was played before. |
| D6 | BSP, flood fill, Dijkstra maps, A* and symmetric shadowcasting written in the project, in integer arithmetic. | The `pathfinding` or `bracket-pathfinding` crates. |
| D7 | Sigils traced on a 3 × 3 keypad grid, validated by Enter, cancelled by Escape, with a time cost per stroke and patterns learnt from carved glyphs. | Spells chosen from a menu, or single-use scrolls. |
| D8 | Content embedded in the binary and validated at start-up. | A data folder read at run time, which `cargo install` would not copy. |
| D9 | `unsafe` forbidden, documentation required on every item, clippy and rustdoc warnings as errors. | The default lints. |
| D10 | Game text in English, centralised in `messages` (French joined it later, see D27). | French, or two languages from the start. |
| D11 | An 80 × 40 floor, larger than the screen, seen through a camera. | A floor the size of the screen, with about 18 rows of map at 80 × 24. |
| D12 | `▒` walls, verdigris magic with a gold player, the grimoire visible while tracing. | `█` or `═ ║` walls, amethyst magic, tracing from memory. |
| D13 | GitHub repository created at the end of the build, private then public. | A private repository from the first week. |
| D14 | Camera centred on the player and clamped to the edges; the floor centred along an axis where the screen is larger. | A floor anchored at the top left. |
| D15 | Sight reaching an ellipse 16 cells across and 8 up and down (a terminal cell is about twice as tall as wide, so it looks round), light passing a diagonal gap like a step does, walls lit when part of their face is. | Diagonal gaps opaque to sight; a disc of radius 8; a 12 × 8 ellipse. |
| D16 | Six monsters out of sight of the start, with random starting energy; monsters see through the player's field of view. | Zero starting energy, one field of view per monster. |
| D17 | Bump attacks; damage = max(1, attack − defense + roll in −1..+1); no miss. | A separate attack action, a to-hit roll, player stats in data. |
| D18 | Recognition by Levenshtein distance on nodes; patterns at least 3 edits apart, so a near miss matches one sigil only. | A 2-edit gap with "first in the file wins". |
| D19 | One `Action::Cast` per trace: 50 energy plus 25 per node, 2 essence per cast (6 at most, 1 back every 12 ticks), glyphs read by stepping on them; every spell that seeks a creature reaches 8 cells, as when sight was a disc of radius 8: an aimed spell along its line, a spell on the nearest foe within the disc of radius 8 among the foes in sight. | Node-by-node tracing in the core, essence cost per sigil, a dedicated "read" action; spells on the nearest foe reaching as far as sight (16 cells along a row). |
| D20 | `Action::Descend` on the stairs only; a gameplay stream per floor; weighted spawn tables in `spawns.ron`; more monsters deeper (6 + depth − 1, at most 12). | Spawn weights inside each definition, difficulty by stats only. |
| D21 | Readable RON saves with a format version (version 4: the seal tile and the won status; version 3 added the date of a daily run), state only (definitions by id), the exact gameplay stream and slot-map reuse order. | `slotmap`'s own serde form, or a binary format. |
| D22 | Floor kinds in data (`floors.ron`, weights by band of floors), drawn on a stream of their own (`FloorKind`); caves grown by a cellular automaton (45 % rock, 5 passes, rule 4-5), the largest area kept, regrown below 900 cells; floors 1-2 always rooms, 10 and deeper always caves. | Floor weights added to `spawns.ron`, and the kind drawn on the generation stream, which would have changed every existing floor and the demo. |
| D23 | The bottom floor (10) has a seal instead of stairs, on the cell farthest from the start; `Action::Descend` on it breaks it and wins the run (`Event::SealBroken`, `Status::Won`), refused elsewhere at no cost like a descent off the stairs. | A descent without end, scored by depth. |
| D24 | Healing at depth: the healing draughts weigh 6 instead of 3 from floor 5, in `spawns.ron` only (1.8 draughts per floor instead of 1.3). Draughts alone left the careful bot's median at floor 5, so the elites of floors 5 to 7 were weakened in data too (lead homunculus 28/6/4 → 16/5/2 in hit points, attack and defense, hierophant 20/5/2 → 14/4/1), deep elite weights capped at 2, and the beetle and the rat left out of the deepest floors: median floor 7 and 3 victories in 80 runs, a target of floor 6-7 and 2-10 % victories that `balance.rs` holds. A tuning of data, not a new rule. | More items on every floor; passive healing. |
| D25 | The "IN VIEW" block gives each monster's current and maximum hit points (for a kind seen several times, the most wounded one), so the player chooses a target and the moment to flee on information they can read. | Hit points in the message log only. |
| D26 | Unlimited rest: waiting regenerates essence at no cost, so Recall heals without limit out of a fight. Monsters never come back and the challenge lies in the fights, where time is short; a common choice of the genre, with no new rule to balance. | Hunger, wandering monsters, or essence regained only by exploring. |
| D27 | Two languages, English and French, for every text the player reads: a catalogue in `messages`, one function per sentence with both wordings side by side in a `match`, and the fixed texts in a `Labels` struct whose two values the compiler requires to be complete; content names in the RON files, both languages required at loading, in lower case but for proper nouns so sentences take them as they are (a capital only starts a line of the inventory), French written with its article and gender (and a plural for creatures). The language follows the system's locale until the player picks one in the options, which keeps it; `--lang en|fr` sets it for a session; the theme carries it to every screen. French follows French typography (no-break space before `: ; ! ?`, which the wrapping never breaks). The line to share and the seed stay the same in both languages, so players compare runs as text; `--help` and the errors written on the error output by the system stay in English. A test renders every screen in French and fails on any word of an English witness list. | A translation framework (Fluent, gettext) and files read at run time; names of the content in a table of the binary, away from the entries they name; a translated line to share. |
| D28 | Two keyboard layouts, QWERTY and AZERTY, so that moving and tracing never need Shift: one table of bindings per screen and layout in `input`, the lookup reading the same table, and a test that goes through every table and fails on a key bound twice. Both layouts keep the arrows, the keypad with or without Num Lock, the digits (Shift accepted) and the vi keys; QWERTY adds WASD, AZERTY adds ZQSD and the top row typed without Shift (`& é " ' ( - è _ ç à`), which stands for `1` to `0` wherever a digit counts (moves, wait, the trace grid, the inventory slots). On AZERTY `q` and `d` move, so quitting takes `p` (under the right hand, away from ZQSD), and the stairs also take `<` there. On both layouts the letter that goes down the stairs, besides `>`, is `E` ("escalier"), which replaced `D` on QWERTY: `d` moves east on both, and `e` does nothing on the map, so Caps Lock never turns a step east into a descent. The layout is an option kept in `options.ron` (a file without it still reads, version 1), `--keyboard qwerty` or `--keyboard azerty` sets it for a session, and until the player chooses, it is guessed from the locale: AZERTY for the French of France or Belgium (or French without a region), QWERTY otherwise. The key help names the layout's keys (`wasd` or `zqsd`, `1-9` or `&…ç`, `q` or `p`, and for the stairs the key typed without Shift, `>` or `<`) in each language; the game's help leaves the arrows, digits and vi keys to the README so it can say that quitting saves ("save & quit", "sauver et quitter"), names the explore key last only when the row has room for it (80 columns in English, 92 in French), and narrows the gap between pairs from three columns to two when three would not fit. The trace grid writes each node's digit beside it, as the grimoire writes patterns, and on AZERTY the key without Shift under it. A movement letter typed in upper case does nothing, and the log asks once whether Caps Lock is on. | Reading the layout from the system (`GetKeyboardLayout` on Windows, Text Input Sources on macOS: calls that need `unsafe`, forbidden by D9, and nothing reliable in a Linux terminal or over SSH); keys by position (scan codes), which crossterm does not report on every terminal; Shift+q to quit on AZERTY, which Caps Lock would trigger on every step west; `D` to descend, which Caps Lock would trigger on every step east; a French help shortened to "quitter", which hid that quitting saves. |
| D29 | A version played in the browser, with the same rules and the same screens: `sigilfall-web` draws the interface with Ratzilla, a ratatui backend for web pages. The interface became the library of `crates/sigilfall`, with what belongs to the terminal behind a default feature: still one crate to install, the tests stay beside the code, and the web build fails if a terminal call slips in. Of Ratzilla's three renderers, `WebGl2Backend`: compared on the same screens in Chromium and Firefox, it alone joins the walls and the frames, keeps bold, fills the page and stays sharp, because it cuts its cells to the font; `DomBackend` is the fallback without WebGL 2. The frozen floors are generated in WebAssembly against the same hashes as on the desktop, so a seed gives the same dungeon in both. | A home-made renderer, which would write the drawing and the keyboard a second time; a third crate for the interface alone, more moves for the same boundary, and one more crate to publish; `CanvasBackend`, whose fixed cells break the lines of the frames, without bold or resizing; `DomBackend` first, which measures the window and not its characters, and so does not fill the page. |

## Visual identity

The look of the game lives in the `theme` module: `theme::Theme` holds one
style per colour token, built for each rendering mode, and `theme::glyphs`
every character the screens draw. No screen writes a colour or a glyph of
its own. The rules below are the ones those values follow.

- **Mood: an alchemist's notebook read by candlelight.** Ink background,
  bone-coloured text, gold for the player and what matters, verdigris for
  everything about sigils, vermilion for danger. The map stays calm: the
  floor fades, walls have a stone texture (`▒`), and the brightest thing on
  the screen is the trace of a sigil.
- **Everything reads without colour.** Each piece of information also has a
  glyph, a word or a prefix: the log prefixes `!` danger, `+` gain, `~`
  sigil (a space for neutral news), `!` before a value in danger, a `›`
  before the chosen line of a menu, upper case for an elite creature.
- **Four rendering modes** (`theme::ColorMode`): 24-bit dark (the default
  when `COLORTERM` says `truecolor` or `24bit`, or in Windows Terminal),
  24-bit light, a "parchment" theme chosen in the options, the 16 ANSI
  colours on black, and monochrome (the light theme on a 16-colour terminal,
  whose light schemes fail the contrast minimum, or `NO_COLOR`), where
  hierarchy is carried by bold, reversed and dim, and dim never touches
  text.
- **Contrast.** Every token reaches a WCAG 2.x ratio of 4.5 on the surfaces
  it is drawn on when it carries meaning (text, creatures, items, stairs,
  unread glyphs, health), and 3 for ambient graphics (floor, borders,
  remembered walls, read glyphs, free nodes of the grid); tokens drawn on
  overlays are held to it on `bg_panel` too. The 16-colour mode is measured
  on Campbell, the default scheme of Windows Terminal. `theme::tests`
  recomputes every ratio from the values.
- **Glyphs.** Every Unicode glyph is present in Cascadia Mono, the default
  font of Windows Terminal, and has an ASCII fallback (`--ascii` or the
  Glyphs option). Creatures are letters, lower case for the common form and
  upper case for the elite one: vermin `v`, acolytes `a`, homunculi `h`
  (flesh, `monster_hostile`), eyes `e` and spectres `s` (spirit,
  `monster_arcane`). An item is drawn with the glyph of its family: vial
  `¡`, page `¶`, catalyst `♦`.
- **Memory.** A cell in view is drawn in full; an explored cell out of view
  shows only its landmarks (walls, stairs, the seal, carved glyphs), dimmer;
  a cell never seen stays empty. Creatures and items are drawn only in view,
  the player over everything.
- **Two languages, two keyboards.** Every screen fits 80 × 24 in English
  and in French, on QWERTY and on AZERTY; French labels were chosen to fit
  the same places, the game's key help included, and the key help names the
  keys of the layout in use.
- **Layout at 80 × 24.** The status line on the first row; the map, 58 × 16,
  with the side panel (21 columns and a border) on its right; the log, five
  lines under a separator into which the panel's border comes down; the key
  help on the last row, each key in `text` and its label in `text_muted`,
  three spaces apart, two when three would not fit the row (D28). On a larger terminal only the map grows; on a smaller
  one a message asks for 80 × 24. Log lines are wrapped at 76 columns and
  the log keeps the last 100 messages.
- **Health.** A bar of 18 cells with "HP n/max": `hp_high` above half,
  `hp_mid` from a quarter to half, `hp_low` under a quarter, with `!` before
  the value. The figures of a monster in "IN VIEW" follow the same colours,
  without the `!`, which warns of a danger to the player only.
