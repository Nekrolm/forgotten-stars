# Changelog

All notable changes. Versions follow [Semantic Versioning](https://semver.org); the version
lives in `[workspace.package]` of `Cargo.toml` and in `game/project.godot`.

## 0.1.0 — unreleased

The first complete version: the whole game is playable from the main menu to the result
screen, alone against bots or over the network.

### Rules
- Full rules core in Rust: planning, the four orders, purchases, movement, capacity, combat
  with dice, combat cards, damage, morale and retreat, orbital strikes, refresh with
  objectives, materiel, events and moving storms, victory and elimination.
- Four factions with units, structures, faction abilities, 14 combat cards, 5 order upgrades
  and 8 events each; a test for every rule and every card.
- Games for two, three and four players on ready-made layouts or with the full board-building
  setup; official errata applied.
- Deterministic: a game is a seed and a list of commands; saves are checked by replay.
- A diagonal storm move is a turn: the storm goes to one of the four adjacent sides and
  changes orientation.

### Bots
- Heuristic bots on three difficulty levels that see only what a player sees; a tournament
  mode in the console.

### Client
- 3D sector map with rotating worlds, units standing on their surface, Rift storms and order
  stacks; every decision is made on the map with highlighted legal options.
- Combat shown where it happens: faction emblems and a simultaneous dice throw, then an arena
  on the world's surface or in the void; animations for every event, skippable at any time.
- Built-in rules reference, faction sheets, decks, opponent panels and an event log.
- Readable map: a plate over every area with its name, capacity, income, resource and
  objectives as large icons; a permanent map key in the top-left corner; resource icons in
  the resource panel and on faction sheets; unit icons show the unit level everywhere; the
  area tooltip lists troops (ships) and structures apart; storms move and flicker.
- Orchestral music: a grand theme for the sector map and menu, fast tense loops for void
  battles and heavy war-drum loops for ground battles.
- Faction battle cries when a combat card is revealed or played for its icons.
- Cards are shown as cards where the choice depends on them: the combat deck in the upgrade
  shop (scaled-down faces; the pairs an upgrade can replace are framed), the scheme in play
  (a small card in the own panel, on faction sheets and bars; full card on hover), the scheme
  prompt, and the drawn event card stays on screen while the storm move is decided.
- Map key shows the storm when storms are on the board; strength, health and morale columns
  of unit tables and the owner line of the area tooltip carry icons.
- Fewer hitches when cards are played: order stacks are no longer rebuilt after every event,
  effects that first appear mid-combat (routed units, dice, combat tokens, flashes, smoke,
  floating text) are drawn once while the game loads and their shaders stay alive, and card
  pictures are loaded in the background and kept in memory.
- Plan, then apply: placements during board setup, moves and purchases are taken back one
  step at a time with Undo (Ctrl+Z); the step that ends the turn asks for confirmation and
  shows on the map what it will do.
- Board setup uses the same icons as the map: tile cards show every world's capacity, income,
  resource and objective slot, the tile preview shows textured worlds with resource plates,
  and the storm border under the cursor is highlighted.
- More room on the board: smaller worlds, the overview fits the whole board between the
  panels, void capacity and ships sit in the middle of their area; order tokens are large,
  thick hexagons.
- Objectives carry the mark of their faction inside a target frame instead of a generic
  wedge; every unit has its own hand-drawn icon, so the six units of a faction are told apart
  at a glance; unit tables mark the cost column with the materiel icon and a forge icon.
- The log is collapsed with a button on the log window itself.
- Unit models reworked: the two infantry units of every faction no longer share a silhouette,
  gear or main material; limbs, tanks and domes are rounded, boxes are bevelled, cloth is
  folded sheets; ambient shading is baked into the vertices, so shapes read without scene
  shadows.
- The 3D objective token is stuck to the side of its world, always on the camera side, instead
  of floating over the pole where it could cut through structures.
- Procedural models, emblems, icons, synthesised sound and music.
- Settings: animation speed, graphics, window, UI scale, language (English, Russian; first run
  follows the system language), volume, key bindings, first-game hints; reset to defaults.
- Tutorial: a guided first game with short hints anchored to the interface and a suggested
  move from the rules core that the player may ignore; skippable, progress remembered.
- About screen with credits; the version in the main menu.
- Readable error message instead of a crash when the rules core fails; saves that cannot be
  opened are explained in the menu.

### Network
- Host a table from the game or run the dedicated server `stars serve`; join by address.
- Lobby with seats, factions and bots; reconnection; a bot takes over for an absent player;
  turn clocks; version and content checks at the handshake.

### Release
- `tools/release.sh` builds archives for Linux x86_64 and Windows x86_64 with the dedicated
  server, notices and credits, and runs a self-test game from the exported Linux build.
- `tools/run.sh` (Windows: `tools/run.ps1`) builds the extension, imports the project and
  starts the game in one command; a fresh clone started with a bare `godot --path game`
  shows what to run instead of script errors.
- Licences: code under MIT (`LICENSE`), assets and texts under CC BY-NC-SA 4.0
  (`LICENSE-ASSETS.md`); both ship in the release archives.
