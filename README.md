# pobrs

Unified Rust and Tauri desktop rewrite of Path of Building for Path of Exile 1 and Path of Exile 2.

## Capabilities

`pobrs` is one Tauri desktop app for both games. It switches between PoE 1 and PoE 2 in place.

- Import and export of builds (share codes, links to build sites, and XML), with undo and redo,
  and saved builds in folders.
- A Compare tab, as upstream has, for more builds at a time: the stats, a power report of each
  difference, the trees with the jewel and mastery differences, the skills, items, Calcs, and
  config of both builds side by side, and copies of a tree, an item, or the config.
- Passive tree view with orbital arcs, PoE 2 weapon-set paths, PoE 1 cluster jewel subgraphs,
  jewel radius rings, and masteries. A node power heatmap shows the DPS, Life, ES, or EHP change
  of each reachable notable and keystone. Anoint and timeless jewel annotations show on the tree.
  The keyboard pans, zooms, and searches the tree.
- Items tab with an equipment grid colored by rarity, PoB style item cards, and a base item
  creator. Browsers list base items, unique items, and gems.
- Skills, Calcs (with stat breakdowns), Config, and Notes tabs, with item, skill, and config sets.
- PoE 2 runes, Spirit reservation, and weapon sets.
- Timeless jewel lookup table (LUT) loaders for the PoE 1 Legion and Abyss jewels, and PoE 2
  `Heroic Tragedy` and `Undying Hate` conquests.
- Calculation engines for PoE 1 and PoE 2, checked against upstream PoB output. See
  [Parity Verification](docs/parity.md) for the current numbers and known gaps.

## Performance vs. Upstream PoB (LuaJIT)

Release `pobrs` against upstream Path of Building under headless LuaJIT, on the same real builds
(Apple M5 Pro). A speedup above 1x means `pobrs` is better. Batch throughput compares LuaJIT
loading each build from XML with `pobrs` evaluating already parsed builds. The Node Power and
Anoint / Instill speedups compare parallel `pobrs` workers against single-threaded LuaJIT. See
[Benchmark](docs/benchmark.md) for the method, all numbers, and caveats.

| Metric                                       | PoE 1 speedup | PoE 2 speedup |
| -------------------------------------------- | ------------: | ------------: |
| Cold startup / data load                     |         51.4x |         41.9x |
| Batch throughput (XML load vs parsed builds) |          112x |          170x |
| Full calculation p50 (vs warm `buildOutput`) |         2.57x |         6.18x |
| Desktop hover (ms/node)                      |        0.775x |         7.24x |
| Node power heatmap (ms/node)                 |          4.6x |         40.9x |
| Anoint / instill finder (ms/notable)         |         6.66x |         51.9x |
| Full-suite peak memory                       |         4.85x |         15.7x |

## Documentation

- [Architecture](docs/architecture.md)
- [Parity Verification](docs/parity.md)
- [Upstream Pins](docs/upstream-pins.toml)

## Prerequisites

- `mise` (installs the tool versions in `mise.toml`, including the pinned repoctl release)

## Quick start

```bash
mise install
task install
```

## Desktop app and UI

```bash
task dev:desktop   # launch the GPUI desktop app
task dev:tauri     # build the UI bundle and launch the native Tauri app
task dev:ui        # start the Vite dev server with the mock backend in a browser
task i             # alias of task install
```

## Common commands

From repo root:

```bash
task install    # fetch Cargo dependencies and install the staged pre-commit hook
task build      # build the release binary
task package    # build the GPUI desktop release package for the current platform
task test       # run Rust and Vitest tests
task parity     # compare the engines with upstream on the parity corpus
task test:e2e   # run Playwright end-to-end tests against the mock backend
task lint       # repoctl checks
task format     # repoctl fixes
task update     # update Cargo.lock
task clean      # remove build artifacts
```

## CI overview

- CI: `.github/workflows/ci.yml`
  - `Check and test` runs `repoctl check`, the unit tests, and `task test:e2e`. It runs
    `task build` on pushes to `main` and on manual runs.
- Release: `.github/workflows/release.yml`
  - `Export bundled game data` exports the pinned PoE 1 and PoE 2 game data into `data/`.
  - `Build desktop bundle` packages the GPUI `pobrs` app with `cargo-packager` (`task package`) on
    macOS (`.app` and `.dmg`), Windows (NSIS installer), and Linux (`.deb` and `.AppImage`),
    bundling `data/` and registering the `pob://` and `pob2://` URL schemes.

## Repository checks

`repoctl fix` writes shared configuration and runs fixers, then checks. Commit generated
configuration with the source changes. `repoctl check` reports drift and runs shared checks without
changing files. Keep reason-bearing exceptions in `repoctl.toml`, not generated configuration.

`mise.toml` pins the repoctl release, so all machines and CI generate the same configurations. To
use a new release, change the pin, run `task format`, and commit the generated configurations.
