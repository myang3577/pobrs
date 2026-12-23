# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Primary: experienced Path of Building (PoB) users. They play Path of Exile 1, Path of Exile 2, or
both, and they already know the PoB tabs, terms, and workflows. They theorycraft, compare options,
and tune builds. When user needs conflict, decide for this user.

Secondary: AI agents that read, test, and edit open builds through MCP while the user watches.

## Product Purpose

`pobrs` is a drop-in replacement for upstream Path of Building. It plans and calculates builds for
both games in one desktop app. It also grows past PoB into one tool for both games. The Atlas tree
planner is the first tool beyond PoB.

Success means that an experienced PoB user can move their builds to `pobrs`, trust the numbers, and
have no reason to go back.

## Positioning

Design work protects these four reasons to choose `pobrs`:

- **Speed**: a native Rust app with fast calculations and power reports.
- **One app for both games**: Path of Exile 1 and Path of Exile 2 with in-place game switching.
- **Agent access**: agents work on the same open builds as the user, and the edits show live.
- **Polish and in-game fidelity**: native platform behavior, managed defaults, game art, and in-game
  tooltips and keywords.

## Operating Context

- `pobrs` is a native desktop app for macOS (arm64) and Windows (x64). It is built with Rust and
  GPUI. It is not a website and has no HTML, CSS, or browser runtime. The Impeccable platform value
  `web` is only the nearest value that the schema permits.
- Input is mouse or trackpad, plus keyboard. There is no touch or phone use.
- Users keep many builds open in windows and tabs, and compare them side by side.
- Builds come from share codes, build-site links, Mobalytics guides, `pob://` and `pob2://` links,
  upstream PoB folders, and Path of Exile 2 `.build` files. There is no character import from a
  Path of Exile account.
- Companion tools are the game client, the official trade site, pobb.in, poe.ninja, and MCP clients
  such as Claude Code and Cursor.

## Capabilities and Constraints

Capabilities (see [README.md](README.md) and [docs/architecture.md](docs/architecture.md)):

- A tool rail with Builds and Atlas. A tool joins the rail when it ships.
- Build tabs for the passive tree, skills, items, calcs, config, notes, party, import, and compare,
  plus an Agent tab.
- Trade search, the similar builds link, sharing to pobb.in, and the Mod+K quick switcher.

Constraints:

- **Layout**: the upstream PoB layout is not a constraint. Organize the app and each page from the
  user's task, as for a new product. Do not lose a function when a page changes.
- **Results and files**: calculation results are checked against upstream PoB. Upstream build codes
  and files must import with no change. Interface changes must not change either.
- **Options**: prefer one good default, or follow the operating system. There is no Options dialog.
- **Commands**: each user command is a GPUI action, so that the quick switcher lists it.
- **Agent edits**: an agent never moves the user's view. One set of agent edits is one undo step.
- **Undo**: a build has one undo stack for all its tabs.
- **Controls**: generic controls belong in the `rubigo` crate, which has no PoB names. Controls that
  are specific to PoB belong in `pob-desktop`.

Terminology: use American spelling in `pobrs` labels. Keep the spelling of the game for game terms,
for example Armour and Defences.

## Brand Commitments

- The name is `pobrs`, in lowercase.
- `pobrs` is unofficial. Do not imply that Grinding Gear Games makes or endorses it.
- Anything that has an in-game equivalent keeps the in-game look and the game assets: the passive
  tree, item and passive tooltips, ascendancy portraits, and rarity colors. Do not redraw or
  restyle them. Only the app interface around them is open to design work.

## Evidence on Hand

- App icons: `crates/pob-desktop/icons/`.
- Game art and data: `data/`. Grinding Gear Games owns them; see [data/NOTICE.md](data/NOTICE.md).
- Performance numbers and method: [docs/benchmark.md](docs/benchmark.md). Do not claim that all
  operations are faster: the Path of Exile 1 passive hover is slower than upstream (0.775x).
- Parity method and known gaps: [docs/parity.md](docs/parity.md).
- Control gallery: `cargo run -p rubigo --example gallery`.
- There are no testimonials, user counts, or press quotes. Do not invent them.

## Product Principles

1. **Task first**: organize by what the user does to a build, not by how upstream PoB arranged it.
   Keep the game's terms, so that an experienced user finds each function by its name.
2. **Correct numbers before appearance**: never hide, round, or simplify a value in a way that
   misleads.
3. **Speed is a feature**: interface work must not make editing, hovering, or searching feel slower.
4. **Managed, not configurable**: choose the good default and remove the option.
5. **Game content leads**: the tree, items, and stats get the space, and the app interface stays
   quiet.

## Accessibility & Inclusion

No formal standard is set. This is an open decision.

Keep what exists: accessible names and roles on controls, keyboard navigation, visible focus, and
the macOS reduce motion setting. The app does not read the reduce motion setting on Windows.
