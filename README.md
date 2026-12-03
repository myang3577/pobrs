# pobrs

Unified Rust and Tauri desktop rewrite of Path of Building for Path of Exile 1 and Path of Exile 2.

## Capabilities

`pobrs` is one Tauri desktop app for both games. It switches between PoE 1 and PoE 2 in place.

- Import and export of builds (share codes and XML), with undo and redo, saved builds, and
  baseline comparison against a second build.
- Passive tree view with orbital arcs, PoE 2 weapon-set paths, jewel radius rings, and masteries.
- Items tab with an equipment grid colored by rarity, PoB style item cards, and a base item
  creator. Browsers list base items, unique items, and gems.
- Legion timeless jewel lookup table (LUT) loader for PoE 1.
- Calculation engines for PoE 1 and PoE 2, checked against upstream PoB output. See
  [Parity Verification](docs/parity.md) for the current numbers and known gaps.

## Performance vs. Upstream PoB (LuaJIT)

Release `pobrs` against upstream Path of Building under headless LuaJIT, on the same real builds
(Apple M5 Pro). A speedup above 1x means `pobrs` is better. Batch throughput compares LuaJIT
loading each build from XML with `pobrs` evaluating already parsed builds. See
[Parity Verification](docs/parity.md#benchmark) for the method, all numbers, and caveats.

| Metric                                       | PoE 1 speedup | PoE 2 speedup |
| -------------------------------------------- | ------------: | ------------: |
| Cold startup / data load                     |         44.2x |         46.6x |
| Batch throughput (XML load vs parsed builds) |         68.8x |          185x |
| Full calculation p50 (vs warm `buildOutput`) |         2.54x |         6.56x |
| Passive node sweep (ms/node)                 |        0.269x |         4.84x |
| Peak memory                                  |         8.88x |         27.4x |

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
task run
```

## Desktop app and UI

```bash
task dev:desktop   # build the UI bundle and launch the native Tauri app
task dev:ui        # start the Vite dev server with the mock backend in a browser
task i             # alias of task install
```

## Common commands

From repo root:

```bash
task install    # fetch Cargo dependencies and install the staged pre-commit hook
task run        # run the binary (pass args after --)
task build      # build the release binary
task test       # run Rust tests
task lint       # repoctl checks
task format     # repoctl fixes
task update     # update Cargo.lock
task clean      # remove build artifacts
```

## CI overview

- CI: `.github/workflows/ci.yml`
  - `Repoctl` runs `repoctl check`.
  - `Rust` runs `task test` and `task build`.

## Repository checks

`repoctl fix` writes shared configuration and runs fixers, then checks. Commit generated
configuration with the source changes. `repoctl check` reports drift and runs shared checks without
changing files. Keep reason-bearing exceptions in `repoctl.toml`, not generated configuration.

`mise.toml` pins the repoctl release, so all machines and CI generate the same configurations. To
use a new release, change the pin, run `task format`, and commit the generated configurations.
