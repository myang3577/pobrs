# Architecture

`pobrs` is a unified Rust and GPUI desktop rewrite of Path of Building for Path of Exile 1
(`PathOfBuilding`) and Path of Exile 2 (`PathOfBuilding-PoE2`). Users can switch between PoE 1
and PoE 2 builds inside one application.

## Design Goals

1. **Calculation parity**: Match upstream PoB1 and PoB2 outputs.
2. **Clean game separation**: Share domain-neutral primitives while keeping PoE 1 and PoE 2 rules
   in separate crates so diverging mechanics do not leak across games.
3. **Decoupled game data**: Compile game data, passive trees, trade tables, and visual assets in
   Rust directly from local game installs, `data-src/`, and public GGG endpoints into a versioned
   internal schema (with no upstream checkout, Docker, or Lua at export time), keeping the engine
   and UI independent of raw client formats.
4. **Native desktop shell**: Render the desktop application in GPUI (`crates/pob-desktop` and
   `crates/rubigo`) directly over `pob-session` and `pob-tree-model`.

## Crate Workspace Layout

```mermaid
flowchart TD
    DESKTOP["crates/pob-desktop (GPUI app shell)"] --> SESSION["crates/pob-session (desktop state and views)"]
    DESKTOP --> MCP["crates/pob-mcp (MCP endpoint for agents)"]
    MCP --> SESSION
    DESKTOP --> RUBIGO["crates/rubigo (GPUI theme and controls)"]
    DESKTOP --> TREEMODEL["crates/pob-tree-model (passive tree geometry + draw list)"]
    SESSION --> APP["crates/pob-build (build facade for both games)"]
    TRADE["crates/pob-trade (trade site client)"] --> APP
    TREEMODEL --> APP
    PARITY["crates/pob-parity (diff verifier + scorecards)"] --> APP
    APP --> POE1["crates/pob-poe1 (PoE 1 rules + calc engine)"]
    APP --> POE2["crates/pob-poe2 (PoE 2 rules + calc engine)"]
    APP --> CORE["crates/pob-core (ModDB, XML/share code, graph primitives)"]
    POE1 --> CORE
    POE2 --> CORE
    DATAGEN["crates/pob-data-gen (game files + data-src -> internal data schema)"] --> CORE
    DATAGEN -. export only .-> GAMEFILES["crates/pob-game-files (read local game installs)"]
```

### Crate Responsibilities

- **`crates/pob-core`**: Shared primitives with zero game-specific formulas:
  - `Game` (`Poe1`, `Poe2`) and version identifiers.
  - Build share-code codec (`base64url` + `zlib`) and normalized XML structures.
  - Modifier database (`ModDB`, `ModList`, `ModStore`, value/tag primitives).
  - Modifier parser parts that are the same in both games (`mod_parser`).
  - Passive skill graph primitives, radius queries, and stat formatting utilities.
- **`crates/pob-format`**: The text formats of the UI, without a UI toolkit and without game rules:
  number separators for display and numeric input, and the one search syntax of every search
  field and long drop-down (`pob_format::search`). Every word must match; `|` or `,` separates
  alternatives, and `(a|b)` groups them. A word can be a `"quoted phrase"`, a `/regex/`, or a
  `-word` or `!word` that excludes. Each search names its own `field:` prefixes and `is:` flags
  (`SearchSyntax`), such as `name:`, `stat:`, and `is:notable` of the passive tree.
  `SYNTAX_HELP` is the tooltip of every search field.
- **`crates/pob-poe1`**: PoE 1 data loaders, mod parser, item parser, passive spec (including
  cluster and timeless jewels), skill resolution, config options, and calc engine.
- **`crates/pob-poe2`**: PoE 2 data loaders, mod parser, item parser, weapon-set passive trees,
  spirit reservation, uncut/meta gem rules, charms, config options, and calc engine.
- **`crates/pob-build`**: `BuildState` manages the open build of each game and the loaded `GameData`
  for both games. Many states can share one loaded `GameData`. One open build is active; a game
  switch keeps the other one with its saved name, undo history, dirty state, display item, and
  compared builds (`build_state/open_build`). A switch counts as a replacement of the active
  build, so work for the hidden build is stale. An import replaces the open build of its own
  game and makes that game active. `BuildState` handles build import/export, undo history,
  passive tree editing, node power, and summary view models. Its `atlas` module
  (`pob_build::atlas`) models the atlas passive tree document of both games and its planner rules
  (see [Atlas Trees](#atlas-trees)).
- **`crates/pob-build` trade search** (`pob_build::trade`): the weighted trade searches of
  upstream `TradeQueryGenerator.lua`. A search tests each mod of `data/trade-<game>.json` that rolls
  on the item of the slot, weighs its trade stat by the change of the weighted stats, and rates the
  listings in the slot. The unique items of upstream "Other trades" (Megalomaniac, Watcher's Eye,
  Pearl of Tsoatha, Heart of the Well, Against the Darkness) weigh their own mods or notables.
  Before the rating, the listings get the anoint, enchantments, eldritch implicits, or augments of
  the equipped item, keep them, or lose them, as the user chooses.
- **`crates/pob-trade`**: Client of the trade API of pathofexile.com (`TradeQueryRequests.lua`,
  `TradeQueryRateLimiter.lua`): searches and fetches under the `X-Rate-Limit-*` policies, the
  weight-adjusted search, listings as item text, the trade leagues, and the currency rates. A
  transport trait sends the requests, so that tests answer without the network;
  `pob_session::import::TradeHttps` sends them with the HTTPS transport of build downloads. It
  sends no login and no user data. The site allows a weighted search only after a login, so a
  search without one finds the items with 2 of the 15 best weighted mods, and the app rates them.
  The crate also writes the trade site addresses of Buy Similar, of one listing, and of the seeds
  of the Timeless Jewel finder.
- **Exchange prices** (`TradeClient::exchange_hour`, `Sessions::exchange_price`): the average price
  of an item on the currency exchange in the game, for one item and for a stack, from the public
  data of GGG: `https://web.poecdn.com/api/currency-exchange[/poe2]/<hour>`. It is the volume of all
  trades of the last full hour for Chaos, Exalted, or Divine Orbs, divided by the number of items.
  One file has all leagues, and the client keeps it in memory for the hour. A price is in Divine
  Orbs from one Divine Orb up, else in Chaos Orbs (`PoE` 1) or Exalted Orbs (`PoE` 2). The exchange
  names items by base type ID. The names come from `currency_names` of the trade data, which has
  each item of the exchange.
- **Trade dialogs** (`pob-desktop/src/dialogs/trade`, on `pob_session::import::trade`): "Trade for
  these items" and "Find on trade" of the Gear page, Buy Similar (the display item, the item
  menus, and the Compare tab), and the trade controls of the Timeless Jewel finder. One app state
  holds a client of each game, so the rate limits hold for every search, and the leagues, the
  currency rates, and the last realm, league, and status. The app passes the transport to
  `windows::init` in `Sites`; the tests pass one without the network.
- **Similar builds on poe.ninja** (`pob-desktop/src/dialogs/similar_builds`, on
  `pob_session::poe_ninja`): a link to the poe.ninja builds search for builds like the active
  build. The dialog shows the support gems below their skill gem, and the link has one
  `linkedgems-<skill>` parameter for each skill with checked support gems. The league drop-down
  lists the public `buildLeagues` of `https://poe.ninja/<poe1|poe2>/api/data/index-state` in the
  order of poe.ninja, and each dialog starts with the first, the current league.
  `pob_session::poe_ninja::PoeNinjaHttps` gets the list with the HTTPS transport of build downloads,
  the User-Agent of the app, and nothing about the user or the build. One app state fetches the list
  of each game once and shares it; after a
  failure, the next dialog fetches again, and the drop-down has only Standard. The app
  passes the source to `windows::init` in `Sites`; the tests pass one without the network.
- **Item prices of poe.ninja** (`pob_session::poe_ninja::prices`): the price of an item, its change
  on each of the last 7 days, and the address of its page. `PoeNinjaPrices` uses only the documented
  endpoints of `https://poe.ninja/<poe1|poe2>/api/economy`: `leagues`, and
  `stash/current/item/overview?league=<league>&type=<type>` for unique items in both games, for
  gems, bases, and maps in `PoE` 1, and for precursor tablets in `PoE` 2. A price is only for an
  item that matches exactly one line: the name, the base type, 5 or 6 links, the gem level and
  quality, the item level, the influences, and the corruption where poe.ninja states it. A unique
  item with a variant, such as the number of flasks of a Mageblood, has no price, because the item
  text does not tell the variant. An item of a list, of which only the name is known (`ListedItem`),
  has the lowest price of its variants. A request holds the User-Agent of the app and nothing about
  the user. One request runs at a time. The answers are in `poe-ninja/<game>/` of the app data
  directory: `leagues.json`, and `<league>/<type>.json` with the parsed prices, the `ETag`, and the
  time of the check. A file is used without a request for 30 minutes (`PoE` 1) or 60 minutes (`PoE`
  2), and then requested with its `ETag`. After a failed request, there is no request for 30
  minutes. The folder can be deleted at any time.
- **Related items** (`pob_session::import::trade::related_items`): the groups of items for the panel
  beside a price check, such as the keys of a boss and its drops. They are in `poe1.json` and
  `poe2.json` of the module, and a new group needs only an entry there. Each item of `items` opens
  the group, and an item of `leads_to` does not. The file has names only: the price source, the
  rarity, and the art come from the game data and the trade data. `others` names the poe.ninja type
  of an item that these do not have. A test checks each name.
- **`crates/pob-session`**: Synchronous desktop API for build views, edits, saved builds, shared
  items and sets, settings, import, poe.ninja builds search links and prices, and visual assets. It
  runs on `pob-build` and lets the desktop shell choose how to schedule work. One process can hold
  many open builds:
  - `BuildSession` is the open build of each game (a `BuildState`) with the views, edits, import,
    save, and load of the active one. `save_kept_build` saves the other one.
  - `AtlasSession` is the open atlas passive tree of each game (an `AtlasTree` on the game data of
    its game), of which one is active, with planner and Master edits, loadouts (1 to 3), the PoE 1
    variant switch, undo and redo (50 steps each), the dirty flag and revision, share
    links and codes, and new, load, save, and save-as through `Library`.
  - `Library` has the saved builds, saved atlas trees, shared items, and shared item sets of the
    user folder. All sessions share it, and it uses separate locks for saved builds, saved atlas
    trees, and shared item files. It holds the open builds of each `BuildSession` and the
    open atlas trees of each `AtlasSession`, so a rename or delete updates every session, also a
    document of the game that a window does not show.
  - `Sessions` opens, lists, and closes sessions. A session with a window has the ID `w1`, `w2`,
    ...; a session without a window has the ID `s1`, `s2`, .... A process never reuses an ID.
    `Sessions` loads the game data of each game once and gives the same `GameData` to every
    session. Concurrent callers wait until that load reaches the open sessions. It also has the
    settings file and the asset store that all sessions share.
  - User folder: the user picks one folder for all user data at the first launch. There is no
    default. The welcome window asks for it (and can import upstream builds) until `location.json`
    in the app data directory names a usable folder. The folder has `builds/` (both games, in
    folders), `atlas/` (atlas passive trees, in folders), `shared-items/{poe1,poe2}.json`,
    `shared-item-sets/{poe1,poe2}.json`, `settings.json` (the last build, the zoom, the place
    of the window, the build list sort, the build planner folder that the user chose, and the
    overlay), and `logs/` (the crash logs of the app). A folder that has this layout is used as is.
    "Change folder..." in the build list writes `location.json` first, then switches every session
    to another folder and moves no file; the open builds and atlas trees then lose their saved
    files, because the new folder can have other files at those paths. Each window then reads the
    build list, shared items, and shared item sets again. A pick of the current folder changes
    nothing. A settings file that cannot be read is reported, and the app then uses the default
    settings and does not write the file.
  - Overlay settings (`settings/overlay`): whether the in-game overlay is on, the league of each
    game, and the keys. `OverlayKey` refuses a key that the game needs or that types text in its
    chat, and `ChatText` is one line, so a key press sends one message. `settings.json` has a key
    or the chat key list only after the user changes it. A key of the file that the overlay cannot
    use is skipped, and the other settings stay.
  - A copied item in the open build (`Sessions::compare_game_item`, `edit/items/game_item`): the
    stat changes of an item that the game copied, for the overlay. It uses the build of its game in
    the last used window, or else in another window, also when the window shows the other game. It
    takes the first place of
    `compare_item`, the comparison of the item cards: a free slot, then the slot of a similar item,
    then the best stats. It calculates on a copy of the build, outside the session lock. It gives
    nothing for a new build that nothing changed, an item without known mods, an
    item whose base is not in the game data (such as a map), and an item that changes no stat. The
    result is of the build at the time of the call, so the caller compares again after a
    `SessionChange` of a window.
  - Upstream import: "Copy from Path of Building..." copies the builds (with their folders) of
    `Documents/Path of Building` and `Documents/Path of Building (PoE2)` below the home folder,
    or of the folder that the user picks, into `builds/`. It never replaces a build and reports
    the name clashes. A source folder that contains the user folder or is inside it is not
    copied. It copies the `<SharedItems>` of the upstream `Settings.xml` into the shared
    items and item sets that the user folder does not have yet. The upstream folders do not
    change.
- **`crates/pob-mcp`**: The MCP endpoint for agents, without GPUI. Its tools list, open, and close
  sessions, read the views of a `BuildSession` (summary, stats, breakdowns, passive tree, items,
  skills, configuration, export), and search the game data. Each read returns the `generation`
  and `revision` of the build that it read.
  - `evaluate_edits` and `apply_edits` take a list of `BuildEdit`s of `pob-session`. Each
    `BuildEdit` calls an existing edit of `BuildState`. `evaluate_edits` edits a copy of the build
    in a new `BuildState` that shares the `GameData`, and returns the stat changes.
    `apply_edits` needs the version of the last read, else it fails with a conflict. It applies
    the edits with `BuildState::edit_batch`, so they are one undo step, and a failed edit changes
    nothing.
  - `undo`, `redo`, `import_build`, and `save_build` use the same `BuildSession` operations as the
    window. A session shows only its active game to agents. `import_build` of the other game
    switches the session to that game. It refuses to replace a build of a window with unsaved
    work; `replace_unsaved` allows it for the shown build.
  - `node_power`, `gem_ranking`, and `anoint_ranking` use the cached `BuildSession` calculations
    of the Tree, Skills, and Gear tabs. Their `CancelToken` cancels when the build changes or the
    session closes; then the read starts again on the new build. `compare` lists the stat rows of
    the Stats view of the Compare page that differ. It does not add a build to the Compare tab of
    the session.
  - `Sessions` sends a `SessionChange` to its receivers when a session opens or closes. Each
    write of an agent calls `BuildSession::notify_change` with `ChangeSource::Agent` (carrying the
    label and sidebar stat changes), and each queued window operation that changes the build calls
    it with `ChangeSource::User`. After an agent change, the desktop app refreshes that window's
    build through its `SessionController` queue, records the entry in the window's in-memory
    activity log, and shows a short per-window `Agent: <label> · View` toast whose `View`
    action opens the agent popover.
  - The resource `pobrs://session/<id>/build.xml` of each open session is its build XML. A change
    of a build sends a resource update, and a session that opens or closes sends a resource list
    change. A client with a connection (protocol before 2026-07-28) subscribes with
    `resources/subscribe` and gets the notifications on its connection. A client of 2026-07-28
    opens a `subscriptions/listen` stream. Each server takes its receiver of the changes when it
    starts, so a subscription misses no change after the client subscribed.
  - Each queued window operation runs through `BuildSession::for_generation` with the generation
    of the build it was made for. When an agent or another operation replaced that build first,
    the session drops the operation under its lock, so an edit never changes the next build.
  - The `revision` counts every change of the build, also a notes edit. The calculation caches
    use a separate count that a notes edit does not change.
  - `rmcp` serves the tools over Streamable HTTP at `http://127.0.0.1:7627/mcp`, on its own thread
    with a single-thread Tokio runtime. Tools run on blocking threads, because they wait for
    session locks and calculate.
  - The endpoint accepts only loopback `Host` headers and refuses each request with an `Origin`
    header with 403, so that a web page cannot call it. It has no token.
- **`crates/pob-tree-model`**: The passive tree as data, without a UI toolkit: the positioned
  graph with orbit arcs and background art, the camera (pan, zoom, fit), the hit test, paths and
  Shift traces, the search, the art of each node and connector state, and the draw list. The draw
  list is an ordered list of sprites, connectors, strokes, fills, and labels in view pixels,
  culled to the view, that a renderer paints. `pob-tree-model` and `pob-session` do not depend
  on each other: the desktop shell gives the tree model the marks of the build.
- **`crates/pob-data-gen`**: Deterministic offline compiler that emits versioned internal data
  bundles, passive trees, trade search data, and visual asset manifests in Rust from `data-src/`,
  GGG public endpoints, and (with the `game-files` feature) local game installs, with no upstream
  checkout, Docker, or Lua. It also provides data parity and `data-src/sources.toml` drift checks
  against pinned upstream checkouts.
- **`crates/pob-game-files`**: Read-only access to a local game install: the `Content.ggpk` pack or
  the Steam `Bundles2` folder, the bundle index, Oodle-compressed bundles, and `.datc64` tables
  using vendored JSON table layouts (`crates/pob-data-gen/schemas/`). Schemas refresh from upstream
  `src/Export/spec.lua` at sync time via `task update:schema`, or can be updated in place without
  upstream using `poe-tool-dev/dat-schema` and `.datc64` row widths as a layout reference (its
  column names differ from `pobrs`'s, so keep `pobrs`'s column names). Only the export of
  `pob-data-gen` uses `pob-game-files`, so the app does not link its Oodle decompressor
  (`oozextract`, a port of GPL code with an unclear license).
- **`crates/pob-fixtures`**: Test data that the tests of several crates share.
- **`crates/pob-parity`**: Headless parity verification CLI that loads builds and golden Lua PoB
  stat snapshots, runs `pob-build`, compares outputs under tolerance rules, and produces scorecards.
- **`crates/rubigo`**: Shared theme, fonts, and generic GPUI controls.
- **`crates/pob-desktop`**: Native GPUI desktop application (`pobrs` binary) built on `rubigo`,
  `pob-session`, and `pob-tree-model`: window shell, rail, header, stats list, pages, modals, keyboard
  actions, and visual assets. One process shows many windows:
  - Each window has its own `SessionController` and `BuildSession`. Closing the window closes its
    session. Closing the last window quits the app, except while its icon is in the tray (see
    below).
  - Each window keeps one open build and one atlas tree per game. A game switch asks nothing: it
    keeps the documents of the game that it leaves and shows the documents of the other game as
    they were. The first switch to a game starts a new build and a new atlas tree. Each game also
    keeps its page (`app/tools/game_page.rs`): its tab, its tool, and whether the Builds or Atlas
    home page is open. A game without a page opens on the startup tab. The atlas tree and the page
    follow the active game of the session, so a switch by an agent does the same.
  - A build that opens, loads, or imports replaces the open build of its own game, and the window
    switches to that game. The unsaved-changes prompt then covers only the build that it replaces.
    An atlas tree does the same. When the open fails, nothing changes.
  - New Window (Cmd+N on macOS, Ctrl+N on Windows) opens a new build of the game of the active
    window. Only a window that opens while no other is open, such as the first window of a
    launch, opens the last saved build again.
  - On macOS, all pobrs windows use the `pobrs` native tabbing identifier. New Window and later
    launches follow the macOS preference "Prefer tabs when opening documents". GPUI hides the
    native tab bar, so each window draws a tab bar above its header from GPUI's
    `SystemWindowTabController`. The bar shows when the tab group has more than one window, or
    when the tab bar is visible for one tab. Tab labels use window titles. A click on a tab
    activates its window. The close button of a tab closes its window and session as the window
    close button does, so a window with unsaved changes asks first. The Window menu can merge
    windows, move a tab to its own window, switch tabs, or show the tab overview. Use `Ctrl+Tab`
    or `Cmd+Shift+]` for the next tab, `Ctrl+Shift+Tab` or `Cmd+Shift+[` for the previous tab,
    and `Cmd+Shift+\` for the overview. `Cmd+1` to `Cmd+9` do not select tabs; they open the pages
    of the rail (see below).
  - Each window has a navigation rail on its far left (`app/rail`, 172 px). At its top is the switch
    between PoE 1 and PoE 2, whose emblems are the Divine Orbs of the games. Under it are the two
    tools, Build and Atlas, then the Database page, and the Overlay page, which Linux does not have
    (`Page::OVERLAY`). The open Build tool shows its pages (`Page`): All builds, then Tree, Gear,
    Skills, Config, and Calcs, then Compare, Party, and Notes. At the bottom are the update button,
    Agent, About, and Collapse. Collapse (`ToggleSidebar`, Mod+B) leaves only the icons, 54 px wide,
    with the names in tooltips. The settings of the user folder keep this state, and all windows
    share it (`app/rail/expanded.rs`). `Cmd+1` to `Cmd+9` (`Ctrl` on Windows) open the pages of the
    build in rail order, then Atlas. The Database and Overlay pages have no key.
  - Build and Atlas are the two tools (`ToolId`). Each keeps its own document in the window, with
    its undo history and its home page or document view, so a change of page loses nothing. Each
    game also keeps its own open build, atlas tree, and page (`app/tools/game_page.rs`): a game
    switch shows them as they were and asks nothing. The Database and Overlay pages belong to no
    tool (`DesktopApp::active_tool` is `None`), so the commands of a document do nothing there. The
    Builds page is the library of builds; the other pages show the open build. A click on the open
    Atlas tool goes to the Atlas home page and back. The rail does nothing while a modal is open. A
    dot on Build, Atlas, or the game means unsaved changes (`DesktopApp::has_unsaved_work_in`, as
    the close and quit prompts). A right click on Build or Atlas opens its context menu: new
    document, home page, the three most recently saved documents, and Open in new window.
  - An opened build shows the Tree page. An import without game data shows the Builds page. A build
    that an agent opens and an undo do not change the page.
  - Back and Forward (`Cmd+[` and `Cmd+]`, or `Alt+Left` and `Alt+Right` on Windows and Linux, the
    side buttons of the mouse, and the arrows in the header) go through the places that the window
    showed (`app/tools/history.rs`). A place is a page, the home page of the atlas trees, or a place
    in the database: an entry, a list, or the overview. The history follows what the window shows,
    so no command has to add to it. An entry that the user went past in less than a second, a
    search, an edit, and a dialog are no places. Another build or another game starts a new history.
  - The header (`header/`) has Back and Forward and shows the document of the page: the portrait,
    name, level, and class of the build, or the name and game of the atlas tree, with Undo, Redo,
    the quick switcher, and Save. The build name opens the character popover: class, ascendancy,
    bloodline, level, loadouts, Save as, similar builds, and the recent builds. In the Atlas tool
    (`atlas/`), Undo, Redo, Save, and Save As edit the atlas tree, and Ctrl+W does nothing.
  - The stats list (`sidebar/`) shows the stats of the open build by subject (`groups.rs`): damage,
    survival, resources, and attributes. Each row shows its change since the pin (`baseline.rs`), in
    percent, or in points for a percentage. A build opens pinned. After a change the list has the
    button "Compare from here", which pins it again as the action Pin Stats does. A stat that the
    build lost since the pin stays in the list with a 0. The line under the list counts the things
    to fix and opens them (`problems/`). A problem comes from the build view or from a warning of
    the calculation, and its button goes to the page that fixes it.
  - The Compare page (`tabs/compare/`) shows a compared build beside the open build in one view for
    each subject (`CompareSubView`). `BuildState` keeps the compared builds, and `ComparedBuilds`
    (`model.rs`) runs their commands on the background executor. The first row of the list is the
    pinned build: the stats list keeps the `BuildDocument` of the pin, which each `BuildView` has,
    and the page calculates it on first use. It shows until the user adds a build, and it is not in
    the undo history. The Stats view puts the changes since the pin, or the differences, in the
    groups of the stats list.
  - The Party page (`tabs/party/`) has the import of a party member and one panel for each kind of
    effect. The Notes page (`tabs/notes/`) has an edit view and a read view, which shows the colors
    of the codes without the codes.
  - The in-game overlay (`windows/overlay/`, macOS and Windows only) works while a window of the
    game has the keyboard. `GameInput` has its system calls: the focused game (by bundle ID on
    macOS, and by window title on Windows), the global keys, and the keys that it sends. The keys
    are global only while their game has the keyboard, so other apps keep them. A key press looks
    at the focus again, does one game action, and does nothing while the last one runs. The system
    hides the press of a global key from the game but not the state of the key, so the overlay
    releases the key at once. The game would else move the character on `Ctrl+D`. The system then
    reports each repeat of a key that the user holds as a new press, and the overlay ignores a press
    that comes at the repeat times of the system (`HeldKey`). A chat key
    pastes its text in the chat line and then restores the clipboard, of which GPUI keeps the text
    and the images but not copied files. It cannot see an open chat line: when the user has typed a
    text there, the first `Enter` sends that text. A key for an item sends `Ctrl+C`,
    reads the text that the game copies (`GameItem`), and restores the clipboard. `Ctrl` and the
    mouse wheel change the stash tab: each step sends one arrow key while the cursor is in the game
    window and not on the stash, where the game does this itself (`stash.rs`). The overlay listens
    to the mouse on a thread of its own (`input/mouse/`), and only while a game or a card has the
    keyboard. A card (`card/`) is a window over the game with the size of its content, beside the
    cursor. The game keeps the keyboard until the mouse moves into the card or clicks it. `Esc` or
    a click outside closes the card, and the game gets the keyboard back. The card of a price also
    closes when the cursor leaves the item (`card/cursor.rs`), as in Awakened PoE Trade. While the
    user holds the modifier of the price check key, it stays open, and the cursor can move into it.
    It then closes when the cursor leaves it, but not after a click in it. While the card has the
    keyboard, the overlay sends no key, although macOS still names the game as the active app.
    On macOS, the first key press in the game shows a card that asks for the Accessibility
    permission.
    The overlay is off until the user turns it on. When a game gets the keyboard for the first time
    after it started, a notice near the bottom of its window tells that the overlay is on
    (`live.rs`). It names the keys that the system refused, because another app has them, and then
    stays longer. The process of the game shows if it started again. The mouse goes through a
    notice to the game.
  - The price check (`windows/overlay/price/`) is a card with the item under the cursor. It has the
    full height of the game and stands directly beside the stash or the inventory, so that it does
    not cover the item. Its order is the one of Awakened PoE Trade: the league, the item, the price
    of poe.ninja, the facts of the item (`PriceFilter::is_fact`) as buttons with the icon of their
    orb or symbol (`FactIcon`), its stats with their lowest and highest values, and the listings.
    The minimum of a stat starts at the value of the item, and a slider below the stat changes it:
    over all rolls of a unique item, else down to 50% of the value. A stat that is better when lower
    has a maximum in place of the minimum. On a unique item with game data, any explicit mod that
    varies between copies and any implicit that rolls or does not belong to the base starts on,
    because those mods set the price; unique maps and tablets follow the same rules with their tier
    or uses. On jewels, abyss jewels, grafts, and caster or minion weapons and foci without local
    attack damage, explicit mods start on with totals (and `Total DPS` starts off), because one
    total does not price them. A cluster jewel uses optimal passive bounds, leaves its constant
    jewel socket off, and leaves minor mods off when it has notables. The duplicates of the Legacies
    of a Mageblood (`PoE` 2) are one number, because each duplicate makes all Legacies of the belt
    stronger. Jewellery without quality is compared only with items without quality, because a
    catalyst raises the values that the trade site searches. A viscera is searched by its body part
    and its mods, because its name is the same for each tier. A `PoE` 2 Trarthan Cannon is searched
    by its base and other crossbows leave it out, because it cannot fire bolts. Non-blighted maps
    and waystones include their implicits and enchantments in **Stats**, unrevealed waystones keep
    their tier, non-Void Valdo maps leave out Void maps, and invitations search by type only.
    Each item is compared with items of the same corruption, because it changes the price.
    Non-mirrored items leave out mirrored copies, mirrored bases keep their state, and unsplit
    `PoE` 1 bases and blueprints leave out split copies.
    A tablet is searched by its type, its uses, and its mods, because the type alone costs much less
    than a good tablet. A magic or rare item that can still change has a second search, **Base
    item** (`Sessions::base_price_check`), as in Awakened PoE Trade and Exiled Exchange 2. It looks
    for the same base with the item level, the influences, and the mods to keep: a fractured mod,
    the implicits of a synthesised item, or else a mod of tier 1 or 2. A magic item with such a mod
    is compared with magic items only, because a rare item with the mod has other mods too. The base
    of a flask, a charm, a tincture, or a `PoE` 2 relic has no mods to keep, because its stats
    search already has the base and the mods (`PoE` 2 relics keep their base because grid size
    changes their price). The base of a map, a waystone, or a tablet is its type with the tier or
    the uses. **Stats** shows first. A click on the other search starts it at once, and each one
    keeps the edits of its filters.
    The button for the trade site is directly above the listings, beside the number of matches. The
    search button takes the place of that number after an edit. The parts below the name of the item
    scroll. The card searches the trade site at once, in the league of the settings or else in the
    current league, for instant buyouts only. The league list is at most an hour old, and a league
    that ended is not searched. An edit of a filter sends nothing until the user searches again. The
    search gets one page of ten listings. The listings of one seller with the same price are one row
    with their number (`listings.rs`), so that one player does not look like a market. While the
    mouse is on a listing row, its first item (`ListedItem`) shows in a separate click-through
    preview window (`card/preview.rs`, `card/preview_view.rs`) beside the card on the side away
    from the checked item, covering the related items panel when there is no room there and never
    the listings. The preview highlights mods matched by active search filters, notes extra listings
    from the same seller at that price, reuses one window across rows, and closes when the mouse
    leaves the rows, on a new search or tab switch, or with the card. The same
    search uses its listings again for three minutes. When the trade site asks the app to wait, the
    card shows the time, and the search continues after it. A closed card cancels its search. For
    currency and other items that stack, the card shows the average price of the exchange in the
    game and sends no search. An item without a price there gets a search. The price of poe.ninja
    has a graph of the last 7 days (`dialogs/trade/ninja/`) and opens its page. Its line also shows
    while it loads and after an error, so that the filters do not move. Below the listings, In
    your build shows the stat changes of the item in the open build of the game: the one of the
    last used window, else of another window. It opens after a click on its title, and it
    follows each change
    of a build. The game data and the trade data come with the app, so they do not have an item of a
    later game update. The card tells this (`Sessions::lacks_game_item`) only for a kind of item
    that the data has completely, and it still searches: the trade site gets the name from the text
    of the item.
  - An item with related items makes the card wider: a panel (`price/related.rs`) shows all groups
    that the item opens, with the price of each item from the exchange or poe.ninja. The panel is on
    the side of the price that is away from the stash or the inventory. The most expensive drops are
    first. A drop with `unidentified` also shows the price of the cheapest unidentified copy, for
    the uniques that cost more before someone identifies them. With `from_level`, only the copies
    from that item level count, because the easier version of the boss drops a cheaper one. This
    price needs one search of the trade site, which starts with the panel. The panel uses its
    answer again for 30 minutes.
  - The overlay settings have one view (`windows/overlay/page/`), which each window of the app shows
    as the Overlay page. Each view and the overlay read the settings five times a second. A click on
    a key button records the next key (`record.rs`). The recording takes the key before the bindings
    of the app do, and it registers the key for a moment to see if the system refuses it. The
    overlay keeps the keys that the system refused at the last try (`refused_keys`), and the page
    shows this at the saved keys. A chat text applies when the user leaves its field, presses
    `Enter`, or closes the page or the window over the game. A text that is empty then changes back
    to the last good one. A row that is not complete, or whose key belongs to another row, stays on
    the page and is not saved. The league lists come from `TradeSite`, and only after a page opens.
    The settings have no league while the user keeps the current one, so the choice follows the next
    league.
  - `Shift+Space` in the game shows the whole app over the game (`app_window/`) and gives it the
    keyboard. The window has a second `DesktopApp` (`Frame::OverGame`) for the same `Documents` as
    the last used window, so both show each edit and have one undo history. Each has its own page,
    scroll position, and tree camera. The app shows the game that the user plays.
    - The window is not larger than the app that it shows: a transparent backdrop over the game
      would take its clicks and move the popovers of the app. It leaves a margin of the game free,
      and is never wider than 16:9. In a game with no room for the margin it covers the game.
    - The same key and the close button close it, and `Esc` when the app has nothing open that `Esc`
      closes. Handlers of `Esc` in the shell therefore call `cx.propagate()` when they close
      nothing. In a text field, the first `Esc` leaves the field. When the system asks a window of
      the overlay to close, for example after `Alt+F4`, the overlay closes it in the same way. The
      game then gets the keyboard back. After a click on the game or on another app, the window
      closes and the keyboard stays where the user put it.
    - The first window opens on the Overlay page. A closed window only hides, so that it opens again
      at once and as the user left it, and a new window opens on the page of the last one. The
      overlay drops it when the window of its documents closes, when the key opens the documents of
      another window, and when the overlay goes off.
    - The keys of the overlay are not registered while the app has the keyboard, so the app handles
      its own key. The notices of the documents show only where the user looks
      (`DesktopApp::tells_messages`).
    - `Ctrl+Alt+D` on an item and a click on a name in a price check open the app at the entry of the
      item in the Database. `Sessions::item_entry` (`pob-session/src/database/item_entry.rs`) finds
      the entry, and a `RelatedItem` has its own. Some bases share a name, and then the defences and
      the implicits in the text of the item decide. The app opens the entry, as its first page, only
      after the switch to the game that the user plays (`open_waiting_target`).
    - When the user opens the app from a price check, the overlay keeps the check with its filters
      (`covered_price`) and opens its card again after the app closes. This card stays open when the
      cursor is not on the item. After a click on the game, the check does not show again. While the
      card has the keyboard, it handles the keys that open the app (`press_in_price`).
    - With no window of the app open, the overlay opens its own documents (`documents.rs`) with the
      last saved build. They exist only while no window is open: the next window takes them, and a
      quit opens a window for them when they have unsaved work. So each prompt about unsaved work
      shows in a window of the app.
  - While the overlay is on, pobrs has an icon in the macOS menu bar or the Windows tray
    (`windows/overlay/tray/`), and closing the last window does not quit the app. The overlay and
    the sessions of agents without a window continue. The icon follows the overlay setting, and the
    quit rule follows the icon: without the icon, for example because the system refuses it, the
    last window quits the app. When the overlay goes off and no window is open, a window opens, so
    the user can always reach the app. pobrs tries to show a refused icon again while the overlay
    is on. When Explorer restarts, the `tray-icon` crate adds the icon again. `TrayIcon` has the
    system calls, and the crate is only in the macOS and Windows builds. GPUI would quit on Windows
    with the last window, so `main` sets `QuitMode::Explicit` there.
    - Open pobrs shows the window that the user used last, or opens one. With automatic updates on,
      it also checks for an update. Overlay turns the overlay off, which removes the icon. Quit
      pobrs asks the windows as each quit does.
    - A later launch, a build link, and a click on the Dock icon also open a window when none is
      open. A crash and an automatic update check do not. Their result shows in the next window,
      for an update after a check by Open pobrs. The update actions of the user open a window for
      their result (`windows::with_window`).
  - The quick switcher (`dialogs/quick_switcher/`, Mod+K) searches the commands, the switch to the
    other game (as the switch of the rail), the pages, the other windows, the
    saved builds, and the loadouts, socket groups, equipped items, allocated keystones and
    notables, Calcs stats, and configuration options of the build with the search syntax of
    `pob_format::search` (`is:command`, `is:page`, `is:window`, `is:build`, `is:loadout`,
    `is:skill`, `is:item`, `is:passive`, `is:stat`, `is:config`) and runs the selected row where
    the focus was. It also finds the entries of the database of the active game by name
    (`is:database`): the five best of each category, below equally good rows of the app and the
    build, and only with a search. The entries load in the background when the switcher opens. The
    rows of the page behind the switcher come first within a rank (`SwitcherGroup::is_of`), for
    example the equipped items on the Items page and the database on the Database page. A title that
    is only close to a plain word also matches, below the exact matches: skipped letters (`clsbd`
    finds Close Build) and typing errors (`clacs` finds Calcs). Quoted phrases, patterns, and
    excluded words stay exact (`SearchQuery::distance`). A stat row shows the subject of the stat on
    the Calcs page, expands its sub-section, scrolls to it, and outlines it for a moment. The list
    shows the rows under a header per group (icon, name, and `is:` flag); the groups come in the
    order of their best row. List header rows (`List::header_rows`) are not selectable. An item, a
    gem, a socket group, and a passive have their picture, which loads after the rows
    (`assets/row_icon.rs`, which the Database page also uses).
    Mod+Enter opens a saved build in a new window. The search keeps the focus while the switcher is
    open. It reads its rows from the code that already describes them: the commands are the actions
    that have a handler at the focus (`Window::available_actions`), with the words of the action
    type name as the title, the doc comment as the detail, and the key binding of the focus. The
    pages come from `Page`, the windows from the window list, the builds from the saved build list
    of the Builds home page, and the rest from the build view and the tree and Config tabs. A
    configuration row puts the option label in the search of the Config tab and turns on Show
    All when the build does not use the option. Each action namespace is in `SHOWN_NAMESPACES` or
    `HIDDEN_NAMESPACES`, and `HIDDEN_ACTIONS` names the actions of shown namespaces that need the
    pointer, a held key, or an update; a test fails for a namespace in neither list. The rows that
    the user ran come next in their rank, for the life of the process.
  - On macOS, the menu bar has the standard App (About, Services, Hide, Hide Others, Show All,
    Quit), File (New Window, Open, Save, Save As), Edit, View (the pages, full
    screen), and Window menus. `Cmd+W` closes the window (a window with unsaved changes asks first),
    `Cmd+M` minimizes it, `Cmd+H` hides the app, and `Ctrl+Cmd+F` enters full screen. `Ctrl+W`
    closes the build. Undo and Redo of the Edit menu edit the focused text field, or else the build.
    GPUI shows no menu bar on Windows, so the rail has an About button.
  - pobrs has one small shortcut scheme (`actions.rs`). "Mod" is Cmd on macOS and Ctrl elsewhere.
    Mod+N, Mod+O (home page of the active tool), Mod+S, Mod+Shift+S, Mod+Z, and Mod+Shift+Z do the
    same in every view of the Builds tool. Mod+F searches the active view, Mod+C copies the
    hovered object or else the selected one, and Mod+V pastes where the clipboard fits
    (`app/view_shortcuts.rs`). A build code or link pasted outside a text field opens the Import
    tab with it. Shift+F10 or the Menu key opens the context menu of the focused element
    (`rubigo::ContextMenu`). Text fields keep their own keys.
  - Every search field is a `TextInput::search` with the `pob_format::search` help as its tooltip. A
    `Select` with more than 15 options has a search field at the top of its list; a shorter one
    keeps type-to-find.
  - A right click opens the context menu of the object under the pointer: a saved build, folder, or
    empty space in the build list, a passive node or jewel socket, a socket group, a gem, an item
    (slot, socket, item list, shared item, item card), an item database row, a set manager row, a
    config option, a sidebar or Calcs stat, and the compared items, trees, and options of the
    Compare tab. The views build their menus with the
    shared entries of `widgets::context_menu`. An entry shows the key of its shortcut, a toggle
    shows a check mark, and a destructive entry comes last in the danger style.
    "Open wiki page" opens poewiki.net (PoE 1) or poe2wiki.net (PoE 2), as upstream
    `itemLib.wiki`. Only the PoE 1 Wiki has the word "Support" in the page of a support gem.
  - GPUI on macOS delivers a Ctrl+Left click as a right click without Ctrl. The shell keeps the
    state of the Ctrl key from modifier changes and restores the Ctrl+Left click
    (`widgets::input::pointer`), so Ctrl+click zooms the tree in, as upstream. No context menu opens
    while Ctrl is down. PoE 2 weapon-set allocation uses the `Both sets`, `Set 1`, and `Set 2`
    buttons of the tree toolbar.
  - The Tree tab has one toolbar over the canvas (`tabs/tree/overlay/tools.rs`): the points, the
    weapon sets of new points (PoE 2), the update of a tree of an older version, the search, Node
    power, and a menu with the other tools. The list of trees shows from two trees, and the compared
    tree while a comparison runs. An update converts a copy, so the old tree stays in the build.
  - Node power (`ToggleNodePower`) colors each passive on the tree by its gain and opens the panel
    at the right with the best passives. Its calculation runs only while it is on.
  - The Atlas page shares the toolbar and side panel layout of the Tree tab (`atlas/tools.rs`,
    `atlas/sidebar.rs`): loadouts (shown from two loadouts), points, node search, the Summary
    panel toggle (`ToggleAtlasPanel`), and a `"..."` menu with loadout, view, variant (PoE 1),
    and reset commands. The settings of the user folder keep the panel state.
  - The passive tree and the Atlas tree paint 512 x 512 device-pixel tiles at the exact camera
    scale with tiny-skia on background threads (`tabs/tree/tiles`). Only real tree art shows.
    While new tiles paint, the last complete tiles show, rescaled. Each layer paints the visible
    tiles first and then prepares a margin around the view, sized so that the largest zoom-out
    step of one wheel event about any point shows no background
    (`interaction::zoom::zoom_out_margin`). A new camera scale cancels the batch of the old scale.
    The last prepared layer of the same content stays as the fallback until the new scale has its
    margin. A fallback of an older content revision retires when the new revision covers the view.
    Each layer keeps the shown tiles of recent zoom levels with the same content and device scale
    up to a memory budget (112 MiB base, 16 MiB overlay; least recently used first out). A return
    to a recent zoom level shows its kept tiles at once and paints only the margin again. Scales
    within a relative difference of 1e-9 use the same tiles (`TileGrid::matches`), because a zoom
    out and back by real input often does not return to the same scale bits.
    `task probe:tree-zoom` measures the zoom coverage in release mode without a window.
  - The game data loads once, when the first window opens. Each later window waits for it.
  - Errors, as upstream `Launch.lua`: the panic hook (`windows::crash`) writes a crash log to
    `logs/` of the user folder, never to `builds/`. Each queued operation and each read of a
    session runs in `crash::guard`. A panic there stops only that operation and fails it. An
    edit that panics returns the build to its state from before the edit
    (`BuildState::recorded` and `edit_batch`), and the session lock then holds that build, so the
    unsaved changes stay. The active window shows the error dialog: what happened to the build,
    the error, the crash log path, Copy (also Mod+C), and Dismiss (also Enter and Escape). A
    panic on the UI thread stops the app; the hook records it in `logs/last-crash.json`, and the
    next launch shows it once. A panic of another thread that the app survives shows at once.
  - A saved build that does not load, at launch or after the unsaved-changes prompt, opens
    the Builds home page with the error, as upstream returns to the build list.
  - A passive node tooltip that is taller than the tree view, or an item card that is taller
    than the window, shows its blocks in columns, as upstream `Tooltip:CalculateColumns`
    (`widgets::passive_tooltip::columns`).
  - Quit asks each window with unsaved changes in turn and quits only when every window agrees. The
    prompt of a window close and of a quit lists every open document of both games that has
    unsaved changes, with its game and name; Save saves them in turn (an unnamed build or atlas
    tree goes through Save As first). Don't Save and Cancel stop the save
    queue, and a Cancel stops the quit. Before the app quits, it checks every window again.
    `QuitRevision` covers the documents of both games and all tools, so a window whose document
    changed after the user answered asks again.
  - New Window does not apply on the Builds home page, where Ctrl/Cmd+N starts a new build, or on
    the Atlas home page, where it starts a new atlas tree.
  - Ctrl/Cmd with `+`, `-`, or `0` zooms all windows (`windows/zoom.rs`), and the settings of the
    user folder keep the zoom. GPUI has no zoom, so `rubigo::zoom` wraps the platform of the system:
    it reports a scale factor times the zoom and changes the positions of the input events. Text and
    canvases stay sharp. The default size is 1.1 times the lengths in the code. After an update of
    GPUI, run `cargo clippy -p rubigo --lib -- -W clippy::missing_trait_methods`: it names each new
    platform method that `rubigo/src/zoom` does not forward.
  - A toast shows only in the window that raised it. A `pob:` link opens in the active window.
  - The window title, which is also its tab label, names the document of the active tool and ends
    in the session ID. For Atlas it is `<atlas tree name> · w1` for a saved atlas tree, and
    `Unnamed atlas tree · w1` for an unsaved one. Before the game data of the window game loads,
    the window has no atlas tree, and the label is only the session ID. For Builds:
    - a saved build: `<build name> · w1`, for example `Cyclone Slayer · w1`;
    - an unsaved build: `<main skill> <ascendancy, else class> <level> · w3`, for example
      `Dual Strike Gladiator 100 · w3`, or `New Marauder build · w2` without a main skill;
    - a PoE 2 build starts with `PoE 2 ·`, for example `PoE 2 · Spark Stormweaver 90 · w4`;
    - a build with unsaved changes (also agent edits) starts with `•`, for example
      `• Cyclone Slayer · w1`;
    - the label changes at each change of these parts, and a long label ends in an ellipsis in
      the tab.
  - An agent never switches tabs or moves the view of a window.
  - The app starts the `pob-mcp` endpoint at launch and stops it at quit, in development and
    release builds alike. The agent popover shows the endpoint URL, listening status
    or bind error, Claude Code and Cursor setup lines with copy buttons, the window's session ID,
    and the in-memory activity log of agent changes. When the port is in use, the app runs without
    it, the agent popover shows the bind error, and the first window shows a toast with the port.
    `Sessions` records which window is active, for `list_sessions`.
  - Single instance: the first process locks `instance.lock` in the app data directory, listens on
    a loopback port, and writes the port and a random token to `instance.json`. On Unix, only the
    owner can read that file. A later launch sends its links and the token to that port and exits.
    Without links, the first process opens a window.
  - The first process reads each request on its own thread, at most four at a time, and each
    request must arrive in 2 seconds. It answers `ok` when the app took the links, and an error
    after the quit started.
  - While `instance.json` is missing or nothing listens at its port, a later launch tries again
    for 2 seconds, because the first process may still start. Then it reports the error and exits
    with a failure status.

## Atlas Trees

The Atlas tool plans the Atlas passive tree of both games. An atlas tree is a saved document of
its own, not a part of a build. The two Atlases differ:

- **PoE 1**: one tree with one start node and one point budget (150 in 3.30), in the Standard and
  Ruthless variants. GGG publishes an export of it.
- **PoE 2**: seven trees on one canvas, in one variant (Standard). The main tree (Core, 75 points)
  and six mechanic sub-trees (Breach, Expedition, Delirium, Ritual, Abyss, and Atziri's Temple, 24
  to 36 points each) each have their own start node and point budget. A loadout picks any 4
  of the 12 keystones of each Atlas Master (Doryani, Hilda, and Jado), and one Master is active at a
  time. GGG publishes no export of it, so the data and art come from the game
  client.

```mermaid
flowchart TD
    GGG["GGG atlastree-export<br/>(PoE 1, pinned tag)"] --> GEN["pob-data-gen<br/>(tree, art)"]
    CLIENT["PoE 2 game client<br/>(client_build)"] --> GEN
    GEN --> DATA["data/atlas-*.json<br/>data/assets/*/atlas/"]
    DATA --> GD["GameData::atlas_tree"]
    GD --> PLAN["pob_build::atlas<br/>(document, planner)"]
    CODE["pob_core::tree_url<br/>(link, pobrs code)"] --> PLAN
    PLAN --> SESS["pob_session::AtlasSession"]
    GD --> GRAPH["pob-tree-model<br/>(atlas graph, art)"]
    SESS --> TOOL["pob-desktop src/atlas<br/>(Atlas tool)"]
    GRAPH --> TOOL
```

### Atlas Data

- **PoE 1 data**: `docs/upstream-pins.toml` `[poe1]` pins
  `atlas_tree_repo = "grindinggear/atlastree-export"` and `atlas_trees = ["<version>=<tag>", ...]`.
  `tools/data-gen/export_tree.sh` downloads `data.json` (Standard) and `ruthless.json` (Ruthless)
  and runs `pob-data-gen export-atlas-tree poe1`, writing `data/atlas-poe1-<version>.json` and
  `data/atlas-poe1-<version>_ruthless.json` (wrapping `PassiveTreeData` with the Atlas start node,
  point budget, gateway pairs, choice effects, connector overrides, group background offsets, and
  cleaned stat text). `tools/data-gen/export_assets.sh` clones the pinned Atlas tag and exports its
  sprite sheets under `data/assets/poe1/atlas/<version>/` and `manifest.json` under `atlas_trees`,
  following the same live-export and frozen-asset rules as character trees.
- **PoE 2 data**: `[poe2] atlas_trees` lists bare versions (`["1_0"]`) without tags. The pins
  check fails on a tag, or on `atlas_trees` without `client_build`. `export_tree.sh poe2`
  (`tools/data-gen/`) runs
  `pob-data-gen export-atlas-tree poe2 <version> <pins.toml> <install> <out.json>` for the newest
  listed version only, because the client holds only its own Atlas tree. The command
  fails when the version is not the newest one, or when the installed client is not at
  `client_build`. Older versions stay frozen in `data/`. The exporter
  (`crates/pob-data-gen/src/tree/export/poe2_atlas/`) reads:
  - the passive skill graph that the `Atlas` row of `PassiveSkillTrees` names
    (`metadata/atlasskillgraphs/atlasskillgraph.psg`), with the graph file reader
    `pob_game_files::PassiveGraph` (`psg.rs`): the groups, the node placements, the links, and the
    signed orbit of each curved link. The graph must have the orbit slots of the PoE 2 character
    tree. The bundle keeps the orbits of the graph (an arc, or `i32::MAX` for a straight line);
  - the tables `PassiveSkills` (names, icons, stats, `FreeAllocate`, area levels, and
    requirements), `PassiveSkillVariants` (the options of choice nodes),
    `AtlasPassiveSkillSubTrees`, `AtlasClassPassiveClasses`, `AtlasClassPassives`, `Stats`, and
    `ClientStrings`;
  - the stat text of `atlas_stat_descriptions.csd`. The options of choice nodes also use
    `atlas_variant_stat_descriptions.csd` for the stats that the first file does not describe. As
    in the client, a stat that no file describes has no text.

  It writes `data/atlas-poe2-<version>.json` (Standard only). `export_assets.sh poe2` packs the
  Atlas art of the client (node icons and their gray copies, frames, the start node of each tree,
  the sub-tree and group backgrounds, the connection textures, and the Master keystone icons) into
  WebP sheets under `data/assets/poe2/atlas/<version>/`, and lists them under `atlas_trees` of
  `manifest.json`.

- **Loading and the lag test**: `GameData` loads Atlas trees lazily by version and variant
  (`GameData::atlas_tree`), and `AssetStore` resolves Atlas art from `manifest.atlas_trees`.
  `default_atlas_tree_version` in `pob-data-gen` returns the target tree of each game. The unit
  test `default_atlas_trees_follow_the_target_trees` fails when the default Atlas tree of a game is
  not its `target_tree`, or when `atlas_trees` does not pin it (with a tag for PoE 1, as a bare
  version for PoE 2). So a league bump cannot leave the Atlas tree behind.
- **Data contract** (`crates/pob-data-gen/src/tree/atlas.rs`): `AtlasTreeData` wraps
  `PassiveTreeData` (no classes) with `start_node`, `points`, and the PoE 1 fields `gateways`,
  `connections`, and `group_background_offsets`. PoE 2 adds three fields:
  - `subtrees`: each mechanic sub-tree (`AtlasSubtree`), with its ID, name, start node, point
    budget, background sprite, background offset from the start node and scale, and the text that
    tells how a player earns its points;
  - `node_info`: for each node (`AtlasNodeInfo`), the start node of its tree (`root`), the lowest
    area level that the node applies to, and the requirement that unlocks it;
  - `masters`: each Atlas Master (`AtlasMaster`), with its school text, its point budget, and 12
    keystones in 4 rows, each with stats, flavor text, and an icon for each state.

  `roots()` lists each tree (`AtlasRoot`) with its start node and budget: the main tree first, then
  the sub-trees in data order. `root_of` gives the tree of a node, and `master` finds a Master by
  ID. PoE 1 bundles leave the new fields out, and a test checks that each PoE 1 bundle writes back
  byte for byte. The bundle validation rejects a PoE 2 Ruthless tree, PoE 2 fields in a PoE 1
  tree, a shared start node, and node data that does not cover every node.

### Atlas Document and Planner

- **Document** (`pob_build::atlas`): an `AtlasTree` has the game, the tree version, the variant
  (Standard or Ruthless for PoE 1, Standard for PoE 2), 1 to 3 loadouts, and the active loadout.
  A loadout has a name, its allocated nodes, the option chosen for each allocated choice node, and
  for PoE 2 the picked Master keystones of all Masters (`master_keystones`, keystone IDs) and the
  active Master (`active_master`, absent when no Master is active). A PoE 1 loadout has neither
  field, so PoE 1 files do not change. `DocumentStore` keeps one
  pretty JSON file for each atlas tree of both games in `atlas/` of the user folder.
- **Planner rules** (`pob_build::atlas::planner`):
  - Roots: the start node of each tree (`roots()`) is always allocated and free. A refund never
    removes it.
  - Paths: allocating a node adds the shortest path from the allocated nodes. Gateway pairs (PoE 1)
    are ordinary links, and decorative masteries are never on a path. The PoE 2 trees have no
    links between them, so a path stays in one tree.
  - Refunds: refunding a node also removes every node that is no longer connected to a root, and
    clears their choices.
  - Points (`points.rs`): roots and PoE 2 free nodes (`FreeAllocate`, the 5 unique-map nodes of
    the main tree) cost no point. The budget of a PoE 2 tree is the number of its nodes that cost a
    point (269 for all seven trees). `tree_points` gives `used / budget` for each tree. Going over
    a budget is allowed and reported. Unlock requirements and area levels show in tooltips only;
    the planner does not enforce them.
  - Choices: a choice is set only on an allocated choice node, with an option of that node. In
    PoE 2, each keystone is a choice node, and the option ID is the `PassiveSkillNodeId` of the
    option row. The text of a chosen node follows the rule of its game (`choice_lines.rs`):
    - PoE 1: each header line is followed by the option. The instruction header "Select a type of
      content to have additional chance to spawn" is skipped.
    - PoE 2: parent lines that start with the word `Select` never show. A label option (no
      digit, and each word starts with an uppercase letter, such as `Contaminated`) joins each
      parent line as `{parent}: {label}`. Any other option is a sentence: its lines stand alone,
      so they sum with the same lines of other nodes and Masters. A parent line stays only when it
      has a value that the option lines do not repeat.
  - Masters (`masters.rs`): a loadout picks any keystones of a Master, in any rows, up to the point
    budget of the Master (`points`, 4). A pick over the budget is refused. At most one Master is
    active, and only its keystones have an effect. A change of the active Master keeps all picks. A
    pick activates its Master when no Master is active. Validation refuses an unknown Master or
    keystone and a Master over its budget.
  - Totals: only numbers that end with `%` or start with `+` are summed. Other numbers (tiers,
    levels, ranges) stay part of the line, and identical lines without such numbers show
    `(×N)`. Unchosen choice nodes add no lines. Stat lines and the separate keystone list are
    sorted alphabetically (ASCII case-insensitive). The keystones of the active Master add their
    stats. PoE 2 totals also group the lines by tree (`by_tree`) and keep the lines of the active
    Master apart (`master`).
- **Session** (`pob_session::AtlasSession`): one open atlas tree per game, of which one is active,
  with the planner
  edits, the Master edits, loadouts, and the variant switch (PoE 1) as undoable steps, and save
  and save as. `Library` holds the open atlas trees of each session, so a rename or delete on any
  Atlas home page updates every window. `SavedAtlasEntry::game` is the game of a saved file, and
  `AtlasSession::entry_points` gives its `used / budget` for the home page.

### Atlas Share Links and Codes

- **PoE 1 link** (`pob_core::tree_url::atlas`): the official link
  `https://www.pathofexile.com/atlas-skill-tree/<code>` (and the regional hosts) holds one
  loadout: version 6, class 0, ascendancy 0, the nodes, no cluster section, and the
  `(effect, node)` pairs of the choices.
- **PoE 2 pobrs code** (`pob_core::tree_url::atlas_code`): GGG has no PoE 2 Atlas link, so pobrs
  has its own share code for one loadout: `pobrs-atlas:` and the unpadded URL-safe base64 of a
  raw deflate payload. The payload is big-endian:
  1. the format (`3`, one byte) and the game (`2` for PoE 2, one byte);
  2. the tree version (a one-byte length and UTF-8 text);
  3. the node count (u16) and each node ID (u16);
  4. the choice count (u8) and each `(node, option)` pair (u16 each);
  5. the Master keystone count (u8) and each keystone ID of all Masters, as length-prefixed
     strings;
  6. a flag (u8, `0` or `1`) and, for `1`, the ID of the active Master as a length-prefixed string.

  Nodes, choices, and keystones are unique and sorted. The decoder rejects bad base64 or deflate
  data, a payload over 64 KiB, a string over 128 bytes, an unknown format or game, and trailing
  bytes. A code of a tree version that the data does not have opens on the default PoE 2 version.

- **Import and export** (`pob-desktop/src/atlas/links.rs`, `app/tools/atlas_import.rs`): a PoE 1
  link or bare code, or a `pobrs-atlas:` code, in the import panel or pasted outside a text
  field,
  opens as a new unsaved Standard atlas tree after the unsaved-changes prompt of the open
  tree of its game. A tree of the other game switches the window game. Input that does not
  decode, or that has nodes, options, or keystones that the tree does not have, shows its
  error in the import panel and leaves the open atlas tree as it is. For PoE 1, Copy link, Open on
  pathofexile.com, Mod+C, and the `"..."` menu's Copy link entry export the active loadout. For
  PoE 2, Copy pobrs code, Mod+C, and the `"..."` menu's Copy pobrs code entry export it. PoE 2
  has no Open on the website.

### Atlas View and Tool

- **Tree view**: `pob-tree-model` builds the `TreeGraph` of the Atlas tree
  (`layout/atlas.rs`, `art/nodes/poe1_atlas.rs`, `art/nodes/poe2_atlas.rs`,
  `draw/background/atlas.rs`). The desktop canvas (`pob-desktop/src/atlas/canvas/`) is on the
  shared `TreeCanvas` of the passive tree. A hover previews the path to an unallocated node, and
  start nodes are inert.
  - PoE 1: no line for the gateway pairs, and the decorative masteries are inert. It takes the
    center of each arc from the `connections` of the export; the radius is the distance from that
    center to the node, because the `orbit` of a connection is one below the orbit of its arc.
  - PoE 2: the seven trees are one graph in one world, and each edge stays in its tree. A link
    with an orbit curves as on the PoE 2 character tree; an `i32::MAX` link is straight. The art
    draws one tree unit per pixel: frames, icons (gray when not allocated), and the start node
    of each tree, each in its normal, path, and allocated state. The background of each sub-tree
    draws at its offset from its start node and at its scale. Group backgrounds do not draw,
    because no client source gives a group a background. `fit_tree(root)` fits one tree in the
    view. A node tooltip adds `Applies to Level N+ Areas` and the unlock requirement.
- **Database page** (`pob-session/src/database/`, `pob-desktop/src/home/database/`): the game data
  of the active game as a reference, without a build. The categories are gems, uniques, base items,
  modifiers, currency, fragments, maps, passives, Atlas passives, keywords, areas, quests, monsters,
  shrines, Expedition, temple rooms, hideouts, and achievements. PoE 1 also has tattoos, the
  Pantheon, divination cards, the crafting bench, beast recipes, Heist, Sanctum, and mercenaries, and
  PoE 2 runes and the Trial of the Sekhemas. The session makes the entries of all categories
  (`database_entries`), which the page keeps for each game, and the details of an entry when it
  opens (`database_details`).
  - The categories are in a list at the left of the page, in groups (`render/sidebar.rs`,
    `CategoryGroup`), and stay in view. A narrow page shows only their pictures. The picture of a
    category is an item of the game (`DatabaseCategory::art`), or an icon that the asset export
    writes to `ui/sections/` (`assets/export/section_icons.rs` of `pob-data-gen`).
  - What no calculation needs, such as currency (`DatabaseCategory::Reference`), comes from
    `reference-<game>.json` (`ReferenceData` in `pob-data-gen`, export
    `extract/data_files/reference/`). It loads when the page or the quick switcher first needs it.
    Its entries have a text, values, and tables in one format, so the page shows all of them in the
    same way (`entries/reference.rs`, `details/reference.rs`). The currency exchange of the game
    gives the kinds and their order. The PoE 2 client still has many items of PoE 1, so an item that
    the exchange does not have needs a rule in `kinds.rs`. An entry that is not an item, or that has
    better art than its item, names a picture of the game (`ReferenceArt`), which the export writes
    to `assets/<game>/reference/` (`reference/art.rs`).
  - Areas, quests, monsters, and shrines come from `reference/world/`. The monsters that a build can
    raise as Spectres keep their values of `game-data-<game>.json` and have the filter "Spectre".
    The other monsters, such as bosses, come from the reference data, with one entry for each name.
    A captured beast opens its monster (`item_entry.rs`).
  - The mechanics of leagues come from `reference/leagues/`, and hideouts and achievements from
    `reference/collection/`. Entries of a kind with the same name are one entry
    (`merge_same_names`).
  - The page starts with an overview (`overview/`): each type of entry with its count, such as the
    gems by attribute and tag, the passives by class, and the uniques and base items of each item
    type. A click opens the list with that filter (`EntryFilter`, `filters`). The search of the
    overview shows the best entries of each category (`overview/results.rs`), and Enter opens the
    best one. A click on Database on the rail returns to the overview.
  - The base items have a group for each item type and its defences, in the list too
    (`entries/bases.rs`, `DatabaseEntry::group`, `list.rs`). The best base of a group comes first: the
    sum of the defences compares armour, the damage for each second compares weapons, and the level
    compares the other bases. The overview shows a type with a picture of its highest base.
  - A list has one filter at a time: the type, and for gems the attribute, the tag, and the tier of
    the uncut gem (PoE 2), for uniques the league, and for passives the class and the ascendancy.
  - "Viewed last" has the entries that the user opened, for each game. An entry counts after one
    second, so the arrow keys do not fill the row. The settings keep the entries for the next launch
    (`database_viewed`).
  - The search of a list looks in the names and the text of the entries, and selects the first match.
    An exact name comes first, then the other names that match. Each category shows its number of matches,
    and a search without a match in the open category goes to the first category that has one.
  - The cards are the tooltips of the app. A gem card has a level and a quality, and a "Levels"
    table (`details/gem_levels.rs`, `gem/levels.rs`) of the level fields and stat descriptions that
    change with the level; constant lines stay in the card. `skill_level_stat_series` of
    `pob-build` evaluates each stat set with the instance stats and stat describer of the gem
    tooltip (`StatDescriptions::describe_series`), putting `#` in the column title and the numbers
    in the cells. Skills with several stat sets group their columns under each set label, and gems
    with more than one skill with levels (such as Vaal gems) show one table per skill. Wide tables
    take the full width below the card and scroll horizontally in their own area. A base item shows
    the modifiers that it can have, by origin, with their tiers, the
    prefixes beside the suffixes. Links go to related entries, and show the picture and the color of
    the entry (`sections/links.rs`). A section with more than 200 links has no pictures. Each game
    keeps its place.
  - A gem shows the minions of all its skills, including the normal skill of a Vaal gem. The
    reference includes minion gems that the Skills picker hides. The session reads the tooltip
    and the minions together at the selected level and quality. The engines give the level, the
    life, and the base damage of a minion with the modifiers of its gem (`gem_minion_stats`). A
    minion that enemies cannot damage shows no life.
  - The gem cards of the skills that an item or a passive grants, or that a loyalty tattoo triggers,
    show beside its card, or below it on a narrow page (`skills.rs`). When a passive grants more
    than one skill, its lists come first.
  - A unique has the drop-downs of the Gear page for its version and its variants (`VariantControls`).
    The newest version shows first. A search that only another variant matches opens the entry at
    that variant (`matching_variant`), and the choice of the user stays after the search ends.
  - A unique shows its price on poe.ninja with the graph of the last 7 days in a panel below its
    card (`unique/price.rs`), as the price check does and in the same league: the one of the
    overlay settings, else the current one. The page asks only when the entry is open for a
    moment, and one file has the prices of all uniques of a type. The panel also shows while the
    price loads. It goes away when there is no price: after an error, and for a unique with
    several prices. An older version of an item has no panel.
  - The article of the PoE Wiki or the PoE 2 Wiki about the entry is below its details
    (`sections/wiki.rs`, `pob_session::database::wiki`). The page asks the MediaWiki API of the wiki
    for it by the name of the entry when the entry is open for a moment. `WikiArticle` has the text
    as sections of paragraphs, lists, and tables, without the boxes, the images, and the navigation
    of the wiki. A link opens the entry that its page is about (`page_entry`), else the page in the
    browser. The text is the work of the authors of the wiki (CC BY-NC-SA 3.0), so the panel names
    the wiki and the license, and links to the page. Only the memory keeps an article: no file of
    the app, the repository, or a release has text of a wiki. A request holds the name of the page
    and the User-Agent of the app, and nothing about the user. One request runs at a time. After a
    failed request, there is no request to that wiki for a minute, except by "Try again". A group of
    modifiers has no article.
  - A cluster jewel (PoE 1), in the base items and in the modifiers, has the drop-down "Enchantment"
    (`details/enchantments.rs`). The enchantments are the variants of its item text, so the card,
    the drop-down, and the search are those of the uniques. "Any" shows the modifiers of all
    enchantments. One enchantment shows only its modifiers with their exact weights. A link between
    the two entries of a jewel, and Back, keep the enchantment.
  - A unique, a base item, or a rune that names a passive shows its stats and a link to it
    (`mechanics/passives.rs`). The page reads the modifiers of the shown variant. It matches
    allocation lines and keystone names in the forms that items use. A search finds the item by
    the name in its text, without adding the stats of all its variants to the search.
  - In PoE 1 the cards show reminder texts without Alt. Tattoos and Pantheon souls use the
    reminder matcher of the item card. The item cards on other pages show reminders with Alt.
    A unique that upgrades to another has a link in each direction, and a search finds each by
    the other's name (`mechanics/upgrades.rs`).
  - The PoE 1 configuration gives the effects of Rampage and of shrine buffs
    (`mechanics/buffs.rs`). A random shrine line shows the shrine buffs in the game. The data
    does not say which of them the item or passive can give.
  - A modifier that adds a notable to the tree shows the stats of the notable, and its tiers have a
    link to it (`added_passives.rs`).
  - A PoE 1 unique shows its Foulborn modifiers, each beside the modifier that it replaces, and a
    search finds the unique by them (`unique/foulborn.rs`).
  - A Timeless Jewel shows what it does to the passives that it conquers (`mechanics/timeless.rs`,
    `unique/conquered.rs`): the keystone of each conqueror, the new notables and small passives, and
    the bonuses. A search finds the jewel by them. The conquerors come from the engines
    (`timeless_conqueror`), and the ids of the Legion passives give their jewel type and the
    passives that they change (`has_passive`, `LegionTarget`). Long lists start closed. The page
    does not list seeds, because the finder of the Tree page searches them.
  - The Atlas passives (`atlas.rs`) are those of the default Atlas tree, with the options of the
    choice nodes. Passives of the same tree with the same name and text are one entry, and masteries
    are not there, because they have no text. "Show on the Atlas" opens the Atlas page with the
    passive in the middle of the view, as the current match of the search
    (`AtlasWorkspace::show_passive`). The atlas tree of the user does not change.
  - A base item of the type Viscera (PoE 1) has no modifiers of its own. Its card shows the lesser,
    normal, and greater item of the base with their modifiers (`mechanics/viscera.rs`), and a search
    finds it by them. A base without such an item has no entry.
  - An entry of the modifiers is a group of bases with the same modifiers (`modifiers.rs`), for
    example the body armours of one attribute. A search finds it by the text of its modifiers.
    It also shows the odds (`odds.rs`): the player picks the wanted modifiers or tiers, blocks
    others, and sets the item level, the open slot and up to two influences. In PoE 2 the player can
    also select a Greater or Perfect orb (`modifiers/currency.rs`). Its minimum modifier level
    (`tiered_currency` of the bundle, from the client table `TieredCurrency`) excludes lower tiers,
    but never the best tier that the item level allows. The chance is the wanted weight of the
    total weight of the pool. An elevated modifier has no weight, because
    only a craft gives it. In PoE 2 the page shows odds only when each modifier of the pool has an
    estimated weight. A cluster jewel has odds only for one enchantment, and another enchantment
    starts them again with the same item level and open slot.
    The affinities (PoE 2) are modifiers too, with the type Affinity (`mechanics/affinities.rs`).
    Each shows the bonus of each number of equipped items, and the uniques that can grant it.
  - The PoE 1 modifiers that are not in the affix pools have their own sections
    (`SectionBody::Modifiers`, `special/`), on the entry of the modifiers and on the base item.
    `base_enchantments` and `base_crucible_mods` of `pob-build` select them, with the code of the
    Gear page. "Enchantments" has a list for each source. "Enchantments (legacy)" of a helmet has a
    row for each skill, and "Crucible (legacy)" of a weapon or a shield a list for each node, without
    the modifiers of unique items. The legacy sections are closed at first, and a search finds their
    text (`DatabaseEntry::legacy_lines`) after all other matches (`MatchRank::Legacy`). The game data
    does not mark legacy modifiers: the page names the helmet enchantments and Crucible as legacy.
    The Synthesis implicits are one entry, because the data does not have their item types. A section
    with 50 or more modifiers has its own search (`modifiers/special.rs`).
  - A charm (PoE 2), a base or a unique, shows its Wildwood Empowerment (`mechanics/charms.rs`). A
    unique that grants the empowerments or the affinities lists all of them
    (`SectionBody::Effects`).
  - Aldur's Legacy (PoE 2) lists the legacy runes with their effects, by the items that they fit
    (`mechanics/runes.rs`). A unique and its legacy rune, which the name connects, link to each
    other. A rune that lets an item roll more modifiers, such as "Can roll Marksman modifiers",
    shows them as the pages of the modifiers do. They are the affixes of the source
    `RuneInfluenced` with the tag of that name, and a search finds the rune by them. A search does
    not find Aldur's Legacy by the effects, because each legacy rune is an entry.
  - A PoE 2 gem shows what 20% quality does (`details/quality.rs`). Some effects need the passive that
    grants `GemlingQuality`: the gem links to it, and the passive lists the effect of each gem by
    attribute. The page finds this passive with the modifier parser, as the calculation does.
    `gem_quality_effects` of `pob-build` describes the stats, with the code of the gem tooltip.
  - A PoE 2 passive with options (`variants`) shows them on its card, as the tooltip of the Tree page
    does (`variant_choice`), with the gem card of each skill that an option grants. A search finds
    the passive by its options. `mechanics/unlocks.rs` lists other passives with their stats: the
    options of a passive with a choice between passives (`multiple_choice`), the passives that each
    option unlocks (`variant_requirement`), and those that the passive unlocks (`unlock_nodes`). A
    passive that needs other passives links to them, unless the tree also has the same passive
    without this condition.
  - The passive that turns on the Bonded modifiers lists those of each rune and idol
    (`mechanics/bonded.rs`). `GameData::turns_on` finds this passive, as it finds the one for the
    quality effects.
  - The page does not read the open build: the cards are for a new character, and the icons of the
    passives come from the art of the default tree.
  - PoE 1 modifiers show their spawn weights. A weight that depends on the enchantment of a cluster
    jewel shows as a range for "Any", from 0 when an enchantment excludes the modifier. The PoE 2
    client has only 0 or 1 as weights. `spawn_weights` of the PoE 2 bundle has estimates from
    Craft of Exile by item class (`data-src/spawn_weights_poe2.json`,
    `task update:spawn-weights`). The page names their source and patch, and shows `?` for a
    weight that is not known.
- **Atlas tool** (`pob-desktop/src/atlas/`, `app/tools/atlas.rs`): the tool always has an atlas
  tree, as Builds always has a build. When the game data of the window game loads, a window
  without one starts a new unsaved Standard atlas tree of the default version of that game, so a
  window opens on that tree, not on the home page. Until then, the tool shows the load status
  that Builds shows. Each game keeps its open atlas tree. A game switch shows the tree of the new
  game again, with its undo history and dirty state, or starts a new one. An untouched new tree is
  not dirty: no rail dot and no close or quit prompt. A delete of the saved file of the
  open tree, or a change of the user folder, leaves the tree open without a name.
- **Atlas home** (`home/atlas/`): Mod+O, a click on the open Atlas page in the rail, and the
  `Atlas trees` button of the header open it. It lists the saved atlas trees of both games on the shared
  document list, with a `Game` column (a PoE 1 or PoE 2 badge), a game filter (`All games`,
  `PoE 1 trees`, `PoE 2 trees`), the `Points` column (`used / budget`), search, folders, New atlas
  tree, the import panel, and Back to the open tree.
- **Atlas tree window**: a toolbar along the top (the loadout select from two loadouts, the
  points, the node search, the Summary panel toggle, and the `"..."` menu for loadouts, PoE 1
  Ruthless, zoom, fit, and reset), the canvas, and the Summary panel at the right.
  A click on an unallocated node allocates the path to it. A click on an allocated choice node
  opens the choice popup beside the node (choose, clear, or refund). A click on another allocated
  node refunds it. The two games differ:
  - PoE 1: the `"..."` menu includes the Ruthless tree toggle. The panel shows the totals
    (summed stats and keystones).
  - PoE 2: no Ruthless toggle. Point pills in the panel show `used / budget` for each
    tree in the color of the tree (red when over budget). A click on a pill fits that tree, and
    `0` or `Show the whole tree` shows all trees. The panel has two tabs: `Totals` (stats grouped
    by tree, then the keystones of the active Master, and the keystone list) and
    `Masters <used> / 12`.
  - The Masters tab shows each Master: its name with `<picks> / 4` and a button that makes it the active
    Master (or no Master, for the active one), its school, and 4 rows
    (`Level 1` to `Level 4`) of 3 keystone buttons with the client icons. A keystone tooltip shows
    its name, level, stats, and flavor text. While a Master has 4 picks, its other
    keystones are dimmed and a click on them does nothing. Each pick is an undoable step. Tab
    reaches each keystone (a `focusable_row` with `toggle_button`), and Enter or Space picks or
    removes it.

## Data Strategy

Upstream `PathOfBuilding` and `PathOfBuilding-PoE2` contain over 1 GB of Lua tables and historical
passive trees (`TimelessJewelData` and 40+ historical tree versions).

- **Every passive tree version**: `docs/upstream-pins.toml` lists every upstream tree version
  (`treeVersionList`, also the ruthless and alternate trees), and the target version of new
  builds. Exports and releases contain each version with its art, and old trees look as they did
  upstream. The export converts the older layouts (before 3.10, and the 12 node slots of orbits 2
  and 3 before 3.17) and the older art (sprites in `tree.lua`, frames as standalone images) to the
  current schema. `GameData` loads each tree when a build first needs it, as upstream
  `main:LoadTree` does. Calculations use the current game data on every tree. Trees up to 3.15
  use the jewel radii from before 3.16 (upstream `data.setJewelRadiiGlobally`), in calculations
  and in the drawn rings. A spec without a version opens on upstream `defaultTreeVersion` (3.6, or
  0.1 for `PoE` 2). A build of a tree that the data does not have is an error that names the
  available versions. The Tree tab updates an
  older tree to the current version, as upstream `TreeTab:ConvertToVersion` does.
- **Game version of a build**: a build whose `targetVersion` is not the live version (`3_0`, or
  `0_1` for `PoE` 2; a build without it is `2_6` or `0_0`) opens only after the "Game Version"
  prompt of upstream `buildMode:OpenConversionPopup`. Convert gives it the live `targetVersion`
  and changes nothing else; Cancel keeps the open builds. Every open of the desktop asks: Saved
  builds, an XML file, an import, and build links. Agents and the reopen of the last build
  convert without a prompt.
- **Complete game data**: If a file, field, or constant is missing, `GameData` fails to load and
  the error names what is missing. The typed constants of `pob-data-gen` list every constant that an
  engine reads. The desktop app shows the error on the Builds page. The large timeless jewel tables
  load on first use: the load checks that their files exist, and a calculation or a seed search
  that needs a damaged table fails and names the file.
- **Committed game data**: The repository includes the exported data and art in `data/`. Builds,
  development runs, and packages use this copy. `task export:data` (and `task export:game-files`,
  `task check:timeless`, `task export:timeless`, `task export:legion`) re-exports directly in Rust
  from both local game installs, committed `data-src/` and frozen `data/` files, and GGG's public
  endpoints (passive tree exports and trade stats API), with no upstream checkout, Docker, or Lua.
  The bundle `upstream_commit` comes from `docs/upstream-pins.toml`. Parity checks (`task parity`,
  `task data:parity`, `tools/parity/*`) keep pinned upstream checkouts and Docker as the reference
  oracle, and `task data:parity` also checks `data-src/sources.toml` for upstream source drift.
  The full parity corpus stays in `pobrs-parity`.
- **Hand-written skill rules**: pobrs owns the hand-written skill rules of upstream in
  `data-src/<game>/` (see `data-src/README.md`): the skill templates (`skills/*.txt`), the flag and
  skill type tables of `Data/Global.lua` (`global.toml`), and the global stat map of
  `Data/SkillStatMap.lua` (`skill_stat_map.json`, in the shape of the `skill_stat_map` key). They
  are export-time inputs. The `extract/skills/rules/` module of `pob-data-gen` reads them. The
  skill export runs the templates. `export-constants` writes the stat map into
  `constants-<game>.json`.
  A sync ports the upstream changes into them by hand.
- **Hand-written rule tables**: pobrs owns the hand-written tables of upstream in `data-src/<game>/`
  (see `data-src/README.md`): the configuration options, the display lists of the sidebar and the
  Calcs tab, the constants of `data.misc` and `data.highPrecisionMods`, and small item and jewel
  maps. They are export-time inputs. The `rule_tables` module of `pob-data-gen` reads them and
  writes `display-<game>.json`, the hand-written constants of `constants-<game>.json`, and their
  keys of `game-data-<game>.json`. `merge-item-affixes` reads the `PoE` 1 drop-only modifiers. A
  sync ports the upstream changes into them by hand.
- **Trade search data**: `data/trade-<game>.json` has the query mods (the trade stat and the value
  range per item category of each mod, in the shape of upstream `Data/QueryMods.lua`), the pseudo
  stats, the trade stats of all item mods (`stats` and `wordings`), and the names of the currency
  and of each other item on the currency exchange by base type ID (`currency_names`).
  `pob-data-gen export-trade`
  (`tools/data-gen/export_trade.sh`) writes it in Rust with no upstream checkout, Docker, or Lua.
  Its inputs are the local game install (the modifier pools, bases, essences, `PoE` 1
  `master_mods` and stat descriptions, and `PoE` 2 runes), `data-src/poe1/drop_only.toml`, and
  GGG's public trade stats API (`/api/trade/data/stats` for `PoE` 1, `/api/trade2/data/stats` for
  `PoE` 2). The export fetches the API at export time with the pobrs User-Agent and no login.
  `crates/pob-data-gen/src/extract/data_files/trade/` ports the generators of upstream
  `Classes/TradeQueryGenerator.lua` (`poe1/` and `poe2/`, one per game, because the algorithms
  differ) and `TradeHelpers.swapInverse`. The `PoE` 2 generator matches mods by the trade hashes
  of upstream `Export/Scripts/mods.lua` (`extract/mods/pools.rs`) and `soulcores.lua`
  (`extract/data_files/runes.rs`). The export fails, and keeps the committed file, when a required
  API stat category is missing or empty, or a modifier, pool, or base that the generator needs is
  missing. The `PoE` 1 file also has the group `PearlOfTsoatha`: the support gems of that ring,
  which upstream makes in code and pobrs makes with `StatDescriptions::describe`. The trade search
  loads it on first use. `stats` groups the stats of the site by their types (`explicit`,
  `crafted`, ...) and leaves out the categories that are not mods of an item (`site_stats.rs`).
  `wordings` has the other texts of the game for these stats, such as `an additional Arrow` for
  `# additional Arrows`, from the stat descriptions of the install (`wordings.rs`). The price check
  and Buy Similar find the stat of a mod line in these two lists. Find Upgrades uses the query mods.
  `StatIndex` (`crates/pob-session/src/import/trade/matching/mod.rs`) makes the index of the texts on
  first use, not at the start of the app, and `stat_types` has the types that the site uses for each
  kind of mod in each game. `task data:parity` runs the export offline with upstream's
  `Data/TradeSiteStats.lua` as the API input and compares the query mods with upstream's
  `Data/QueryMods.lua` by mod group and trade stat id, not by the `statOrder` numbers that client
  patches change. `crates/pob-data-gen/ledger/<game>/trade.txt` records each verified client or
  upstream difference.
- **Pinned upstream commits**: Record exact upstream commit SHAs in `docs/upstream-pins.toml`.
- **Hand-written game data sources (`data-src/`)**: `data-src/<game>/` holds pobrs-owned unique item
  texts (`uniques/*.txt`, including frozen legacy `Variant: Pre ...` lines), rare templates
  (`rares.txt`), and small rule tables (`poe1/foulborn.toml`, `poe1/uniques/special/`,
  `poe2/uniques/special/keystones.toml`). `pob-data-gen build-uniques` builds `uniques`, `rares`,
  `viscera`, and `foulborn` in Rust from `data-src/`, the target passive tree JSON, and the
  extracted modifier and Viscera tables, with no Lua or upstream path.
- **Game data tables from the game files**: tables listed in `extracted_tables` of
  `docs/upstream-pins.toml` (`bases`, `mods`, `costs`, `flavour_text`, `essence`, PoE 2
  `liquid_emotions`, `stat_descriptions`, `skills`, `minions`, PoE 1 `boss_skills`, PoE 1
  `enchantments`, `cluster_jewels`, `crucible`, and `tattoos`, and the data file tables) come
  directly from the local game installs at `client_build` using `pob-game-files` and the vendored
  JSON `.datc64` schemas in `crates/pob-data-gen/schemas/` (never linked into the app). The data
  file tables replace the upstream `Data/*.lua` files, in the shape of those files: `misc`
  (`Misc.lua`), `currency_names` (`CurrencyNames.lua`), `master_mods` (`PoE` 1 `ModMaster.lua`),
  `viscera` (`PoE` 1 `Viscera.lua`), `character_melee_skills` and `character_skill_display_mods`
  (`PoE` 2 `CharacterMeleeSkills.lua` and `CharacterSkillDisplayMods.lua`), `charm_empowerments`,
  `affinities`, and `stat_lookups` (`PoE` 2 `CharmEmpowerments.lua`, `Affinities.lua`, and
  `StatLookups.lua`), `runes` (`PoE` 2 `ModRunes.lua`), and `pantheons` (`PoE` 1
  `Pantheons.lua`, from `PantheonPanelLayout`). `pob-data-gen prepare-extracted-data-files` writes
  them as `<table>.json`. The trade export extracts `currency_names` itself,
  `merge-extracted-tables` writes `charm_empowerments`, `affinities`, and `stat_lookups` into the
  bundle, `merge-rule-tables` writes `pantheons` and the god choices of the configuration options
  from it, and the game data export reads the others in Rust.
  `export_game_data.sh` seeds the staged bundle in Rust (`pob-data-gen init-game-data`) from the
  pinned `upstream_commit` and extracted `gems` and `skills`, then runs the Rust merge steps.
  `merge-extracted-bases` writes the bases before `merge-rule-tables`, which reads them.
  `merge-extracted-runes` writes the `PoE` 2 runes. Both fail when the pins do not extract their
  table, because the game install is the only source. `merge-item-affixes` builds `item_affixes`,
  `mod_scalability`, and the `PoE` 2 `planner_mod_order` from the modifier pools, `master_mods`,
  `essence`, `liquid_emotions`, and `data-src/poe1/drop_only.toml`. `merge-melee-skills` resolves
  the `PoE` 2 weapon and equipment skills to the gems of the bundle. `merge-timeless-jewel-types`
  writes `timeless_jewel_types` from the client `AlternateTreeVersions` and the keystone rows of
  `AlternatePassiveSkills` (data parity does not compare it). `pob-data-gen export-constants`
  writes `constants-<game>.json` from the `misc` table (with the client `GameConstants`, the `PoE` 2
  `PlayerMinionIntrinsicStats`, and the `PoE` 2 `SkillTotemVariations` for `totem_life_mult`), the
  client `Characters` table (read from the game install; data parity does not compare it), the
  `PoE` 1 `boss_stats` from the client `MonsterTypes` rows of `data-src/poe1/bosses.toml` (data
  parity does not compare it), the `PoE` 2 `shapeshift_forms` from the client `ShapeShiftForms` and
  `Stats` tables (data parity does not compare it), `skill_stat_map.json`, and `constants.toml`.
  `merge-extracted-tables` extracts the stat description scopes that the skills of the bundle use
  and validates the bundle. `merge-minions` combines the hand-written directives in
  `data-src/<game>/minions/` with the game tables, `.ot` object templates, and
  `data-src/<game>/skill_stat_map.json`, and `merge-boss-skills` extracts `PoE` 1 `boss_skills`
  from the game install with `data-src/poe1/boss_skills.json` and reads `PoE` 2 `boss_skills`
  directly from `data-src/poe2/boss_skills.json`. The `skills` table replaces upstream
  `Data/Gems.lua` and `Data/Skills/*.lua`: `pob-data-gen prepare-extracted-skills` runs the
  directives of the skill templates of `data-src/<game>/skills/` (upstream
  `src/Export/Skills/*.txt`) on the game tables, as upstream `Export/Scripts/skills.lua` does, and
  parses the table constructors of the templates with the constants of
  `data-src/<game>/global.toml`. It writes the `gems` and `skills` bundle keys, the `skill_types` bundle
  key from the client `ActiveSkillType` table (data parity does not compare it), and the `PoE` 2
  skill icon paths that the asset export reads. It fails for a released client gem that has no
  template and is not in `data-src/<game>/skills/without_template.toml`. Data parity encodes the
  pinned upstream Lua files and compares each gem, skill, level, stat set, stat set level, and
  icon path with the Rust export.
  `task data:parity` also runs `pob-data-gen check-sources` against `data-src/sources.toml` to flag
  any upstream source blob that changed since the last port, and compares each extracted table
  field by field against upstream's Lua export.
  It also checks `legion`, which the export reads from the frozen
  `data-src/<game>/timeless/legion.json`, because the committed timeless jewel tables index those
  rows. The ledger in
  `crates/pob-data-gen/ledger/` records the reason, the stable row ID (for stat descriptions, the
  scope and stats), and the expected differences in each field. Each difference lists the
  extracted and upstream values. Mods compare the description order (`statOrder`) by relation,
  because each client patch renumbers it and `pobrs` only compares orders with each other: a row
  must rank its lines the same way, and across the table each upstream value must map to one
  extracted value that never decreases. A row that breaks the map has a `statOrder` difference.
  The master modifiers and the rune lines use the same rule. A registered table with an empty or
  missing ledger has zero waivers. Adding or changing a waived field requires a change to that
  game's upstream commit or client build, or a reason that starts with `Client data:` (see the
  Ledger section of `docs/parity.md`).
- **Item art from the game files**: `task export:game-files` reads the art of base items and uniques
  from the local game installs into `data/assets/<game>/items/`, as lossy `WebP` with a
  `manifest.json` keyed by base metadata path and unique name. The art of a PoE 1 map is only a
  number or a symbol, so the export draws it on the map of the current version of the Atlas
  (`item_art/map_art.rs`). `client_build` in `docs/upstream-pins.toml` records the client build of
  each game (`CFBundleVersion` of the macOS app); the export fails when the installed client
  differs. The client sets this number before it has all files of an update, so each export also
  checks the bundle index and each bundle that it reads against the `SHA-256` hashes in
  `Content.ggpk`. The table layouts come from the vendored JSON schemas in
  `crates/pob-data-gen/schemas/`, updated at sync time with `task update:schema`.
  Images whose bundle the client has not downloaded yet are skipped and listed in the export
  summary (`not_downloaded`); game tables remain required.
- **Timeless jewel tables from the game files**: the app reads precomputed PoE 1 timeless jewel
  tables (`data/timeless/`) and their node index (`timeless_index` of `game-data-poe1.json`).
  The tables (`data/timeless/*.zip`), `timeless_index` (`data-src/poe1/timeless/timeless_index.json`),
  and `legion` (`data-src/<game>/timeless/legion.json`) are generated from the local game installs
  and GGG's passive tree export (`data.json` of the `tree_art` tag of `target_tree`) and committed
  so `task export:data` does not regenerate the 11 tables on every run. `pob-data-gen` ports the
  generator of `Regisle/TimelessJewelData` (MIT): the random number generators and conquest rules
  of the game client, applied to GGG's tree export and the game tables `AlternatePassiveSkills`
  and `AlternatePassiveAdditions` of the local install at the pinned `client_build` (no upstream
  checkout is needed).
  - The game tables must match `data-src/poe1/timeless/legion.json`: the row count of
    `AlternatePassiveAdditions` must be `TIMELESS_ADDITIONS`, and the row ids of both tables must
    be those of its `additions` and `nodes`.
  - `task export:legion` writes `data-src/<game>/timeless/legion.json` from the game tables of
    both installs.
  - `task check:timeless` is a report. It generates the tables into a scratch folder and reports
    each mismatch with `legion.json` (`legion_id_mismatches`), then the differences of each decoded
    table and of the node index. A mismatch does not stop the comparison. It changes no
    committed file.
  - `task export:timeless` replaces the committed tables, the bundle `timeless_index`, and
    `data-src/poe1/timeless/timeless_index.json`. It fails on a mismatch with `legion.json`. It
    swaps the table folder and the bundle together, so the tables and the index always come from
    the same run.
  - PoE 2 has no tables. The app rolls each conquest from the seed and the socket, as the client
    does (`pob-poe2/src/calc/tree/timeless/`). `legion.conquest` has the rows that the rolls read:
    the spawn weights of the notables, the overrides of desecrated jewels, and the order of the
    sockets in `PassiveJewelSlots`. The finder rolls all seeds of a socket for each search.
- **Passive tree bundles**: `pob-data-gen export-tree` reads pinned GGG JSON for `PoE` 1 versions
  in `tree_art` and their listed variants, applying the ascendancy anchors and extra passives from
  `data-src/poe1/tree/`. For `PoE` 2, `export-tree` exports `target_tree` directly from the pinned
  local game install (`Metadata/PassiveSkillGraph.psg`, `.datc64` tables, `Art/UIImages1.txt`, and
  `passive_skill_stat_descriptions.csd`), as upstream `Export/Scripts/passivetree.lua` does, and
  `task data:parity` compares it against upstream `src/TreeData/<version>/tree.json`. Historical
  bundles without a matching tag (including `PoE` 2 `0_1` to `0_5`) stay frozen in `data/`.
- **Atlas tree bundles and art**: PoE 1 from GGG's Atlas tree export, PoE 2 from the game client
  at `client_build`; see [Atlas Trees](#atlas-trees).
- **Tree art**: `tools/data-gen/export_assets.sh` and `pob-data-gen export-assets` run with no
  upstream checkout, no Docker, and no Lua. For `PoE` 1, they download the tree sheets and their
  rectangles from GGG's passive tree export (`grindinggear/skilltree-export`), with `tree_art` in
  `docs/upstream-pins.toml` recording the tag of each live tree version (`3.28` to `3.30` and
  their ruthless/alternate variants). For `PoE` 2, they export the `target_tree` (`1_0`) sprite
  sheets directly from the pinned local game install (`Metadata/PassiveSkillGraph.psg`, `.datc64`
  tables, `Art/UIImages1.txt`, and `DDS` textures) — packing node icons, frames (including
  per-ascendancy, quest, and `GoldenNumber` art), backgrounds, mastery effects, jewel sockets,
  oils, and timeless jewel art into `PNG` and lossy `WebP` sheets — alongside the connector
  prefixes (`connectionArt`) and static orbit images (`*_orbit_*.png`) from `data-src/poe2/tree/`
  (`connectors.toml` and `orbits/`). Older tree versions (`PoE` 1 `2.6` to `3.27`, `PoE` 2 `0.1`
  to `0.5`) stay frozen in `data/assets/<game>/`.
- **UI art, PoE 2 skill icons, and frozen assets**: the asset export reads the game UI images
  (`Art/UIImages1.txt`) from the local install at the pinned `client_build`. For PoE 2 it also
  reads the gem icons, the gem hover backgrounds, and the monster category icons from the install,
  and reads the raw granted-effect icon map (`skill-icons.json`) produced by
  `pob-data-gen prepare-extracted-skills`, resolving each icon against `gem_icons` and failing if
  an icon is missing from both `gem_icons` and unshown `ActiveSkills` rows. All other visual assets
  stay frozen in `data/assets/<game>/` (image files and their `manifest.json` entries, not in
  `data-src/`): historical tree sheets and packed pre-1.0 PoE 2 arrays, non-game UI icons (slot
  icons, shaded jewel rings, resized/custom images), PoE 1 monster category icons, PoE 1 ascendancy
  portraits, PoE 1 oils, PoE 1 legion sheets, and PoE 1 root tree art and timeless conqueror rings.
  On each run, `export-assets` reads the committed `data/assets/<game>/manifest.json`, copies every
  frozen file and manifest entry for the configured `trees` into staging alongside the freshly
  generated game, GGG, and `data-src` art, deduplicates identical tree files across versions,
  computes `export_hash`, and swaps staging into place atomically. A frozen tree never shares a
  file in the `PoE` 2 `target_tree` directory (`tree/<target_tree>/`), which each export writes
  again from the game install, and the export fails if the target tree would overwrite a frozen
  file. A failed export leaves the
  previous output unchanged, and repeated in-place exports keep frozen assets intact (a frozen tree
  is removed only when dropped from `trees`, and a frozen UI file is replaced only when moved to
  the game-file UI list).

## Build Files

`pobrs` reads and writes the build XML of upstream PoB. A build that `pobrs` loads and saves keeps
all of its data, also the data that `pobrs` does not use.

- **Model and the rest**: `pob_core::build_xml` has a type for each element that `pobrs` uses. Each
  type has an `unmodeled` field with the attributes and child elements that the reader did not
  read. `pob-build` writes them back on the same element. Comments and the blank space between
  elements are not data.
- **Edits**: Unmodeled data is part of its element. A delete removes it, a copy copies it, and an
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
  of each game has `with_granted_groups`, which does the same. `pob-build` applies it when it imports
  a build, when the game data loads, and after each edit, so the Skills tab, the main skill
  selectors, the saved file, undo, and the calculation use one list of groups.
- **Passive tree URL**: A save writes the `<URL>` of each spec from its nodes. When the URL format
  cannot hold the spec, the save keeps the loaded URL if it has the same nodes.
- **Saved builds**: `DocumentStore` keeps one XML file for each build in `builds/` (and one JSON
  file for each atlas tree in `atlas/`), in folders below the user folder. The build list shows
  the builds of both games with a PoE 1 or
  PoE 2 badge from the XML root element, and filters them by game. A save replaces only the saved
  build of the active build. A save, rename, or copy to a path that exists is an error, as in
  upstream. No operation leaves the directory or follows a symlink in it. At launch, the first
  window opens the last saved build again. A rename or delete of a saved build or atlas tree
  changes its name in every open session that has it; each window then shows the new name, and
  its Atlas home page lists the atlas trees again. When two sessions save the same build, the last
  save wins, as with two upstream instances. The library holds its saved-build lock from path
  lookup through disk I/O and session updates.
- **Shared items**: `SharedItemsStore` keeps one JSON file of items for each game, so a shared item
  keeps all of its data. The Gear page also has a shared item-set list in Manage Gear Sets. It
  keeps copies of slotted equipment in a file of the user folder for each game.
  The `Library` lock serializes each read-modify-write of these files, so two sessions that change
  them at the same time keep both changes. The library remembers the highest ID used for each
  game and file while the process runs, so a stale selection cannot refer to a replacement.
  Dragging a shared set into a build adds fresh item IDs in one undoable edit.
- **Gear page** (`pob-desktop/src/tabs/items`): The left column has the "Gear" panel and the shared
  items, if there are any. The panel is the inventory of the game: the slots of the active weapon
  set on a grid of 8 by 6 square cells, with the flasks and charms, the other slots, the rune slots,
  and the jewel sockets of the tree below it. Its "..." menu has the commands for the gear sets and
  for all items. A click selects a slot, a socket, or a shared item. A slot or a socket also sets
  the list of items back to those that fit it. The right column shows the selected item and its
  upgrades, or the editor of the open item. It has the height of the page, and its buttons stay
  below the part that scrolls. "Add an item" pastes an item, makes one from a base, or opens the
  text of a new one. The page measures its own width: below 800 px it is one column, and below 900
  px the cells are smaller.
- **Upgrades**: One list has the items of the build, the shared items, the item databases, and the
  results of the last trade search of each slot. A drop-down chooses one source. The list has the
  items that fit the selected slot (`views::items::database::upgrades`). `BuildSession::rank_items`
  calculates the change of the damage, of the hit pool, and of the sort stat for each item in that
  slot, in requests of 32 items on the background executor. A stat sort calculates every listed
  item; the name sort calculates only the rows that show. A build edit, another slot, or a hidden
  list cancels the running request, and the changes from before the edit keep the order until the
  new ones are there. "Best" marks the first row only when each listed item is calculated and the
  row has a gain. An item without a change for the slot does not fit it, and the list hides it.
- **Display item**: As in upstream `ItemsTab`, the Gear page edits a copy of an item. `BuildState`
  keeps it outside the build with the ID `DISPLAY_ITEM_ID`, so the item edits of that ID change
  only the copy and record no undo step. "Save" writes the copy over its build item, and "Add to
  build" adds a new item and puts it in the first free slot of the active weapon set that accepts
  it. "Cancel" drops the copy. A double-click in a list, the E key over a slot, a paste, and the
  Craft Item and item text dialogs open it in the editor.
- **Crafted items**: As in upstream, "Craft item..." makes a magic or rare item with
  `Crafted: true`. Its `Prefix:` and `Suffix:` drop-downs come from `ItemCraftState.affix_slots`,
  and `set_item_affix_slot` puts an affix tier and its roll in a slot. "Add modifier..." adds a
  `{custom}` or bench-crafted line that takes no affix slot.
- **Set controls**: The tree, item, skill, and config set selectors open managers for naming,
  copying, deleting, and reordering sets. Manage Passive Trees also opens the tree-link dialogs.
- **Build planner files as builds**: each import of a build also takes the text of a `PoE` 2
  `.build` file, or a JSON array of the files of one build. `BuildState::read_build_input` makes a
  new build with a loadout (tree, skill set, and item set) for each file, and opens the
  loadout with the most passives. The format has only a
  unique name and free text for an item. Text with a base name and modifier lines becomes an item;
  a slot keeps text that its item does not have as a note. The import notice lists what the build
  does not have. A passive that a file lists for both weapon sets, or for one set and for no set,
  is active in both; upstream keeps the last entry.
- **Parts of a build**: the import panel reads the text of its field, a dropped file, or a chosen
  file with `BuildState::preview_build_input`, and shows the class, the level, and the items before
  the import. "Add to current build" calls `BuildState::import_build_parts`: the active tree with its
  jewels, skill set, item set, and config set of the source become new active sets of the open
  build, in one undo step. Items get new IDs, and the sets of the open build stay. `parts/links.rs`
  keeps its loadouts: a new set has no `{tag}` and no title that the open build uses, and a set
  that was the only one of its kind gets the tags of the loadouts, or the name of the only loadout.
  One set cannot have the names of several loadouts without tags, so the import notice names the
  loadouts that are lost. A build of the other game can only open as a new build.
- **Send to PoE 2**: the share popover writes `.build` files to the `BuildPlanner` folder of the
  game. The app never creates this folder. When it does not exist or cannot be written, the user
  chooses a folder, and `settings.json` keeps it. While a chosen folder replaces the default one,
  the popover names it after a send and has a "Change folder…" link. Files that exist need the
  approval of the user.
- **Build site links**: `pob_build::find_build_link` has the sites of upstream `BuildSiteTools.lua`.
  While the user types, `pob_build::check_build_input` tells the import panel if the text is a link,
  a code, or neither, as upstream. The panel downloads the build of a link after a short
  delay, or at once on Import, to show it. Each request for a build code, also after a redirect,
  must go to an HTTPS address of these sites.
- **Mobalytics links**: a link such as `https://mobalytics.gg/poe-2/builds/<slug>` has no raw build
  code. `pob_session` asks the API of the site for the build code of the author, which can be a
  build site link. A `PoE` 2 page without a code gives the build planner file of each variant, and
  the import makes one build of them. The API has no public documentation, so an answer that the
  app does not know is an error. The app sends one or two requests for a link, when the user
  enters it in the import panel.
- **Protocol links**: a `pob://<site>/<rest>` or `pob2://<site>/<rest>` link opens its build at
  once, with no confirmation dialog or progress toast, when it starts the app and while the app
  runs (macOS `on_open_urls`, or a later launch that `install/instance` forwards to the running
  app). As upstream `DownloadBuild`, the download address is the `downloadURL` of the site with
  `<rest>`, path and query, and the `linkURL` with `<rest>` is the `importLink` of the build. For
  example, poe.ninja sends
  `pob://poeninja/overview/code?account=…&name=…&overview=…&type=exp`. An unknown site, a path
  that leaves the site, or a failed download shows an error toast. The active window takes the
  newest link and opens its build in a new window (or native tab on macOS), leaving the open
  builds and their unsaved work untouched with no prompt. If the active window has only empty,
  unmodified builds and atlas trees, the link reuses that window instead of opening a new one.
- **Loadouts**: `named_loadouts` finds the sets with the same title or the same `{tag}`, as upstream
  does. The top-bar Loadouts drop-down switches loadouts and opens `Manage Loadouts` (`New`,
  `Rename`, `Copy`, `Delete`, `New/Copy Custom`, and reorder).

`pob-parity verify` checks this for each corpus build. See [Parity Verification](parity.md).

## Packaging and Releases

`crates/pob-desktop` configures `cargo-packager` metadata under `[package.metadata.packager]` to
build native desktop bundles for product `pobrs` (`com.myang3577.pobrs`) using the workspace
version, application icons in `crates/pob-desktop/icons/`, the committed `data/` resource tree, and
the `pob` and `pob2` URL schemes.

- **Package formats**: macOS `.app` and `.dmg`, and Windows NSIS installer. pobrs supports only
  macOS and Windows. The code also compiles on Linux, where CI runs the tests. Run `task package` to
  build the packages for the current platform into `target/release/bundle`.
- **Application icons**: `icons/src` has the SVG sources: a macOS layout (an 824 px
  continuous-corner plate with a 100 px margin on a 1024 px canvas), a Windows layout that fills the
  canvas, a menu bar layout without the plate and the colors, and a light macOS variant that the
  packages do not use. On macOS, `task icons` renders `icon.png`, `icon.icns`, `icon.ico`, `app.png`
  (the plate in the notice of the overlay), and `tray-macos.png` from them with `resvg`, `iconutil`,
  and `sips`. At 16 and 24 px the ring gets a thicker
  stroke so that it stays visible. The Windows tray shows `icon.ico` from the executable.
- **Game data at startup**: `task dev:desktop` loads game data from the workspace `data/`
  directory. Packaged builds load their bundled data from the platform resource directory
  (`Contents/Resources/data` on macOS and `<install_dir>/data` on Windows). The Builds page
  shows a load error of each game and the other startup errors.
- **Link schemes**: at its first launch and after each update, a packaged app makes itself the
  handler of `pob://` and `pob2://` links, also when upstream Path of Building is installed. macOS
  sets the default app in Launch Services and asks the user to confirm. Windows writes the
  protocol keys under `HKEY_CURRENT_USER\Software\Classes` with the same values as the NSIS
  installer (`crates/pob-desktop/packaging/installer.nsi`). The installer also writes these keys.
  The uninstaller removes the key of a scheme only if its open command still starts this install's
  `pobrs.exe`. `link-handler-version` in the app
  data directory records the version that claimed them. A failure shows a toast and does not stop
  the start. `task dev:desktop` does not claim them.
- **Updates**: a packaged app checks the signed `latest.json` of the latest GitHub Release, downloads
  a newer release in the background into the app data directory, and installs it when the user
  clicks Restart to Update, after the unsaved-changes prompts of every window. See
  [Updates](updates.md) for the feed, the signing, the states, the controls, and the files.
- **Release workflow**: `.github/workflows/release-please.yml` runs `release-please` on pushes to
  `main`. Merging the release PR bumps the workspace version in `Cargo.toml` and `Cargo.lock`,
  updates `CHANGELOG.md`, tags the release, and calls `.github/workflows/release.yml` to package
  the GPUI desktop app with the committed `data/` on macOS arm64 (`.dmg`) and Windows x64 (NSIS
  installer) and attach both installers to the GitHub Release. Manual dispatch of `release.yml`
  without a tag uploads workflow artifacts only. PR titles must use Conventional Commits (squash
  merges write them to `main`); include `Release-As: <version>` in a commit body to force a
  version.

## Implementation Status

Implemented:

- **Core data and codecs**: Share-code and XML codec, `pob-data-gen` bundles for PoE 1 and
  PoE 2, the `ModDB` core, and the `pob-parity` diff engine.
- **Calculation engines**: PoE 1 and PoE 2 passive specs, item and mod parsers, skill setup, and
  offense and defense calculations, checked against upstream PoB output. See
  [Parity Verification](parity.md) for the current numbers.
- **Desktop app**: Native GPUI application (`pob-desktop`, `rubigo`, `pob-session`). It has
  the Builds page with the import, the share and agent popovers, the Notes, Config, Tree,
  Skills, Gear, Calcs, Party, and Compare pages, the sidebar stat list of upstream with its
  breakdowns, saved builds, and undo and redo.
- **Passive tree**: `pob-tree-model` geometry and tiled CPU rasterizer in `pob-desktop` with search
  and keyboard navigation, PoE 1 cluster jewel subgraphs, PoE 2 weapon-set allocation, a node power
  heatmap, and anoint and timeless jewel annotations.
- **Atlas trees**: the Atlas passive tree planner of both games with saved atlas trees, loadouts,
  stat totals, the PoE 1 Standard and Ruthless variants and official link import and export, and
  the seven PoE 2 trees, Atlas Masters, and pobrs share codes.
- **Updates**: signed automatic and manual updates of packaged builds. See [Updates](updates.md).
- **UI tests**: GPUI interaction and rendering tests in `rubigo` and `pob-desktop`.

Not implemented:

- GGG OAuth character import and the trade site login.
