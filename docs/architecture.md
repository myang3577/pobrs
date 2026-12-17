# Architecture

`pobrs` is a unified Rust and Tauri desktop rewrite of Path of Building for Path of Exile 1
(`PathOfBuilding`) and Path of Exile 2 (`PathOfBuilding-PoE2`). Users can switch between PoE 1
and PoE 2 builds inside one application.

## Design Goals

1. **Calculation parity first**: Match upstream PoB1 and PoB2 outputs before expanding desktop UI
   tabs or external integrations.
2. **Clean game separation**: Share domain-neutral primitives while keeping PoE 1 and PoE 2 rules
   in separate crates so diverging mechanics do not leak across games.
3. **Decoupled game data**: Compile upstream Lua data into a versioned internal schema so the data
   producer (Lua export sync today, direct GGPK extraction if needed later) is replaceable without
   touching the engine or UI.
4. **Native desktop shell**: Render the desktop application in GPUI (`crates/pob-desktop` and
   `crates/rubigo`) directly over `pob-workbench` and `pob-tree-model`.

## Crate Workspace Layout

```mermaid
flowchart TD
    DESKTOP["crates/pob-desktop (GPUI app shell)"] --> WORKBENCH["crates/pob-workbench (desktop state and views)"]
    DESKTOP --> RUBIGO["crates/rubigo (GPUI theme and controls)"]
    DESKTOP --> TREEMODEL["crates/pob-tree-model (passive tree geometry + draw list)"]
    TAURI["src-tauri (Tauri v2 IPC)"] --> WORKBENCH
    TAURI --> TREEMODEL
    WORKBENCH --> APP["crates/pob-app (unified session + game switcher)"]
    TREEMODEL --> APP
    PARITY["crates/pob-parity (diff verifier + scorecards)"] --> APP
    APP --> POE1["crates/pob-poe1 (PoE 1 rules + calc engine)"]
    APP --> POE2["crates/pob-poe2 (PoE 2 rules + calc engine)"]
    POE1 --> CORE["crates/pob-core (ModDB, XML/share code, graph primitives)"]
    POE2 --> CORE
    DATAGEN["crates/pob-data-gen (upstream Lua -> internal data schema)"] --> CORE
```

### Crate Responsibilities

- **`crates/pob-core`**: Shared primitives with zero game-specific formulas:
  - `Game` (`Poe1`, `Poe2`) and version identifiers.
  - Build share-code codec (`base64url` + `zlib`) and normalized XML structures.
  - Modifier database (`ModDB`, `ModList`, `ModStore`, value/tag primitives).
  - Modifier parser parts that are the same in both games (`mod_parser`).
  - Passive skill graph primitives, radius queries, and stat formatting utilities.
- **`crates/pob-poe1`**: PoE 1 data loaders, mod parser, item parser, passive spec (including
  cluster and timeless jewels), skill resolution, config options, and calc engine.
- **`crates/pob-poe2`**: PoE 2 data loaders, mod parser, item parser, weapon-set passive trees,
  spirit reservation, uncut/meta gem rules, charms, config options, and calc engine.
- **`crates/pob-app`**: Unified application state managing active game context (`Poe1` or `Poe2`),
  open builds, seamless game switching, build import/export, undo history, passive tree editing,
  node power, and summary view models.
- **`crates/pob-workbench`**: Synchronous desktop API for build views, edits, saved builds, shared
  items and sets, settings, import, and visual assets. It runs on `pob-app` and lets the desktop
  shell choose how to schedule work.
- **`crates/pob-tree-model`**: The passive tree as data, without a UI toolkit: the positioned
  graph with orbit arcs and background art, the camera (pan, zoom, fit), the hit test, paths and
  Shift traces, the search, the art of each node and connector state, and the draw list. The draw
  list is an ordered list of sprites, connectors, strokes, fills, and labels in view pixels,
  culled to the view, that a renderer paints. `pob-tree-model` and `pob-workbench` do not depend
  on each other: the desktop shell gives the tree model the marks of the build.
- **`crates/pob-data-gen`**: Deterministic offline compiler that reads pinned upstream
  `PathOfBuilding` and `PathOfBuilding-PoE2` Lua `src/Data/` and `src/TreeData/` tables and emits
  versioned internal data bundles.
- **`crates/pob-fixtures`**: Test data that the tests of several crates share.
- **`crates/pob-parity`**: Headless parity verification CLI that loads builds and golden Lua PoB
  stat snapshots, runs `pob-app`, compares outputs under tolerance rules, and produces scorecards.
- **`crates/rubigo`**: Shared theme, fonts, and generic GPUI controls.
- **`crates/pob-desktop`**: Native GPUI desktop application (`pobrs` binary) built on `rubigo` and
  `pob-workbench`: window shell, header, sidebar, modals, keyboard actions, and visual assets.
- **`src-tauri/`**: Tauri v2 shell.

## Data Strategy

Upstream `PathOfBuilding` and `PathOfBuilding-PoE2` contain over 1 GB of Lua tables and historical
passive trees (`TimelessJewelData` and 40+ historical tree versions).

- **Pinned passive trees**: `docs/upstream-pins.toml` lists the tree versions that exports and
  releases contain, and the target version of new builds. These are the versions that the parity
  corpus verifies. A build of another tree version is an error that names the available versions.
  The Tree tab converts a spec to another of these versions, as upstream `TreeTab:ConvertToVersion`
  does.
- **Complete game data**: A bundle that lacks a file, a field, or a constant does not load, and the
  error names what is missing. The typed constants of `pob-data-gen` list every constant that an
  engine reads. The desktop app shows the error on the Import tab. The large timeless jewel tables
  load on first use: the load checks that their files exist, and a calculation or a seed search
  that needs a damaged table fails and names the file.
- **No bulk game data in Git**: Full compiled game bundles stay out of `pobrs` Git history. Commit
  only small synthetic fixtures for unit and smoke tests.
- **Pinned upstream commits**: Record exact upstream commit SHAs in `docs/upstream-pins.toml`.

## Build Files

`pobrs` reads and writes the build XML of upstream PoB. A build that `pobrs` loads and saves keeps
all of its data, also the data that `pobrs` does not use.

- **Model and the rest**: `pob_core::build_xml` has a type for each element that `pobrs` uses. Each
  type has an `unmodelled` field with the attributes and child elements that the reader did not
  read. `pob-app` writes them back on the same element. Comments and the blank space between
  elements are not data.
- **Edits**: Unmodelled data is part of its element. A delete removes it, a copy copies it, and an
  undo restores it. A pasted skill group is a new group, so it has none. An edit of the custom
  modifier blocks sends only the title, state, and text of each block. A block keeps the data of the
  old block with the same title, or else of the old block at the same position.
- **Not kept**: `CALCULATED_RESULTS` lists the results of an upstream calculation that are stale
  after an edit: `<PlayerStat>`, `<MinionStat>`, `<FullDPSSkill>`, `<Buffs>`, and the
  `<ExportedBuffs>` of `<Party>`. Upstream does not read them when it loads a build. `pobrs` writes
  its own `<PlayerStat>` elements. The reader also drops a config value with a `number` that is not
  a number, as upstream does.
- **Granted skill groups**: Upstream adds a socket group for each skill that an item or a passive
  grants, and removes the groups whose skill nothing grants, when it calculates a build. The engine
  of each game has `with_granted_groups`, which does the same. `pob-app` applies it when it imports
  a build, when the game data loads, and after each edit, so the Skills tab, the main skill
  selectors, the saved file, undo, and the calculation use one list of groups.
- **Passive tree URL**: A save writes the `<URL>` of each spec from its nodes. When the URL format
  cannot hold the spec, the save keeps the loaded URL if it has the same nodes.
- **Saved builds**: `SavedBuildsStore` keeps one XML file for each build, in folders below the builds
  directory. A save replaces only the saved build of the active build. A save, rename, or copy to a
  path that exists is an error, as in upstream. No operation leaves the directory or follows a
  symlink in it. The app opens the last saved build again at launch.
- **Shared items**: `SharedItemsStore` keeps one file for each game. It is a build that has only
  items, so a shared item keeps all of its data. The Items tab also has a shared item-set list
  in Manage Item Sets. It keeps copies of slotted equipment in an app-data file for each game.
  Dragging a shared set into a build adds fresh item IDs in one undoable edit.
- **Items layout**: The Items tab has the 3 columns of upstream. The left column has the item set
  drop-down, one item drop-down for each slot of the active weapon set (with flask and charm check
  boxes), and the passive tree drop-down with one row for each jewel socket of the tree. The middle
  column has the item pool and the item databases. The right column has the display item, or else
  the "Craft item..." and "Create custom..." buttons and the shared items. The columns keep the
  upstream widths (a 360 px middle column, at least 462 px for the right column). A narrower window
  scrolls the tab horizontally; as upstream `snapHScroll` does, each item that opens as the display
  item scrolls the tab to its right end, and a closed display item scrolls it back.
- **Display item**: As in upstream `ItemsTab`, the Items tab edits a copy of an item. `AppState`
  keeps it outside the build with the ID `DISPLAY_ITEM_ID`, so the item edits of that ID change
  only the copy and record no undo step. "Save" writes the copy over its build item, and "Add to
  build" adds a new item and puts it in the first free slot of the active weapon set that accepts
  it. "Cancel" drops the copy. A double-click in a list, the E key over a slot, a paste, and the
  Craft Item and item text dialogs open it.
- **Crafted items**: As in upstream, "Craft item..." makes a magic or rare item with
  `Crafted: true`. Its `Prefix:` and `Suffix:` drop-downs come from `ItemCraftState.affix_slots`,
  and `set_item_affix_slot` puts an affix tier and its roll in a slot. "Add modifier..." adds a
  `{custom}` or bench-crafted line that takes no affix slot.
- **Set controls**: The tree, item, skill, and config set selectors open managers for naming,
  copying, deleting, and reordering sets. Manage Passive Trees also opens the tree-link dialogs.
- **Build site links**: `pob_app::find_build_link` has the sites of upstream `BuildSiteTools.lua`.
  While the user types, `pob_app::check_build_input` tells the import box if the text is a link, a
  code, or neither, as upstream. As upstream, Import downloads the build of a link at once. A `pob:`
  link that opens the app asks before the download. Each request, also after a redirect, must go to
  an HTTPS address of these sites.
- **Loadouts**: `named_loadouts` finds the sets with the same title or the same `{tag}`, as upstream
  does. The top-bar Loadouts drop-down switches loadouts and opens `Manage Loadouts` (`New`,
  `Rename`, `Copy`, `Delete`, `New/Copy Custom`, and reorder).

`pob-parity verify` checks this for each corpus build. See [Parity Verification](parity.md).

## Packaging and Releases

`crates/pob-desktop` configures `cargo-packager` metadata under `[package.metadata.packager]` to
build native desktop bundles for product `pobrs` (`com.myang3577.pobrs`) using the workspace
version, application icons in `crates/pob-desktop/icons/`, the exported `data/` resource tree, and
the `pob` and `pob2` URL schemes.

- **Package formats**: macOS `.app` and `.dmg`, Windows NSIS installer, and Linux `.deb` and
  `.AppImage`. Run `task package` to build the packages for the current platform into
  `target/release/bundle`.
- **Bundled data resolution**: Development runs load game data from the repository `data/`
  directory via `pob_workbench::bundled_data::development_data_dir`. Packaged release builds
  resolve the platform resource directory (`Contents/Resources/data` on macOS,
  `<install_dir>/data` on Windows, and `usr/lib/pobrs/data` on Linux `.deb` and `.AppImage`) via
  `pob_workbench::bundled_data::resource_data_dir`.
- **Release workflow**: `.github/workflows/release.yml` exports pinned PoE 1 and PoE 2 game data
  and packages the GPUI desktop app on Linux, macOS, and Windows on `v*` tags and manual dispatch.

## Implementation Status

Implemented:

- **Core data and codecs**: Share-code and XML codec, `pob-data-gen` bundles for PoE 1 and
  PoE 2, the `ModDB` core, and the `pob-parity` diff engine.
- **Calculation engines**: PoE 1 and PoE 2 passive specs, item and mod parsers, skill setup, and
  offence and defence calculations, checked against upstream PoB output. See
  [Parity Verification](parity.md) for the current numbers.
- **Desktop workbench**: Native GPUI application (`pob-desktop`, `rubigo`, `pob-workbench`). It has
  the Import/Export Build, Notes, Configuration, Tree, Skills, Items, Calcs, Party, and Compare
  tabs, the sidebar stat list of upstream with its breakdowns, saved builds, and undo and redo.
- **Passive tree**: `pob-tree-model` geometry and tiled CPU rasterizer in `pob-desktop` with search
  and keyboard navigation, PoE 1 cluster jewel subgraphs, PoE 2 weapon-set allocation, a node power
  heatmap, and anoint and timeless jewel annotations.
- **UI tests**: GPUI interaction and rendering tests in `rubigo` and `pob-desktop`.

Deferred:

- GGG OAuth character import, live trade search with rate limiting, historical passive tree
  versions, and an auto-updater.
