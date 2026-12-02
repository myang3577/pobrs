# pobrs

Unified Rust and Tauri desktop rewrite of Path of Building for Path of Exile 1 and Path of Exile 2.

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
