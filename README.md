# pobrs

Unified Rust and GPUI desktop rewrite of Path of Building for Path of Exile 1 and Path of Exile 2.

## Capabilities

`pobrs` is one native GPUI desktop app for both games. It switches between PoE 1 and PoE 2 in place.
It runs on macOS and Windows.

- Import and export of builds (share codes, links to build sites, and XML), with undo and redo,
  and saved builds in folders. Share uploads a build code to pobb.in and copies the link.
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
- [Updates](docs/updates.md)
- [Update Signing](docs/update-signing.md)

## Prerequisites

- `mise` (installs the tool versions in `mise.toml`, including the pinned repoctl release)

## Quick start

```bash
mise install
task install
```

## Desktop app

```bash
task dev:desktop   # launch the desktop app
task i             # alias of task install
```

`task dev:desktop` loads the committed game data from the workspace `data/` directory. The
packaged app loads the same data from the platform resource directory.

## Agent access (MCP)

While pobrs is open, it serves an MCP endpoint at `http://127.0.0.1:7627/mcp`. Open the **Agent**
tab in the sidebar to see the endpoint URL and status (listening or any bind error), copy the
Claude Code or Cursor setup command, view the window's session ID, and inspect the in-memory log
of agent changes with their stat diffs.

Agents can list the open builds, open builds without a window, and read stats, breakdowns, the
passive tree, items, skills, and the configuration. Agents can also calculate the stat changes of
edits, apply edits as one undo step, undo, redo, import, and save. A window shows each change of
an agent at once with a short `Agent: <label> · View` toast that opens the Agent tab. An edit
fails and changes nothing when the build changed after the agent read it. The tools are not
available while pobrs is closed. When another program uses port 7627, pobrs runs without the
endpoint and reports the bind error in the Agent tab and a startup toast.

Each window title and tab label names the build and ends in the session ID of the window, for
example `Cyclone Slayer · w1`. The resource `pobrs://session/w1/build.xml` is the build XML of a
session. An agent that subscribes to it gets a notification at each change of the build, also a
change of the user. An agent gets a notification of the resource list when a session opens or
closes. Clients with a connection use `resources/subscribe`, and clients of protocol 2026-07-28
use `subscriptions/listen`.

Claude Code:

```bash
claude mcp add --transport http pobrs --scope user http://127.0.0.1:7627/mcp
```

Cursor (`~/.cursor/mcp.json`):

```json
{ "mcpServers": { "pobrs": { "url": "http://127.0.0.1:7627/mcp" } } }
```

## Game data export

The compiled bundles and visual assets in `data/` are committed, so `task dev:desktop`,
`task build`, and `task package` need no export step. To regenerate `data/` from local PoE 1 and
PoE 2 game installs, `data-src/`, and public GGG endpoints (no upstream Path of Building checkout,
Docker, or Lua required):

```bash
task export:data        # export game data, constants, display, trees, trade, and visual assets
task export:game-files  # export base and unique item art from both local game installs
task check:timeless     # compare generated PoE 1 timeless tables with committed ones (read-only)
```

Pass `POE1_INSTALL` or `POE2_INSTALL` to point to a Steam folder holding `Bundles2` when not using
the default macOS `Content.ggpk` paths. Parity verification (`task parity`, `task data:parity`) and
`task update:schema` remain available for checking against pinned upstream checkouts.

## Common commands

From repo root:

```bash
task install        # fetch Cargo dependencies and install the staged pre-commit hook
task build          # build the release binary
task package        # build the desktop release package for the current platform
task export:data    # regenerate data/ from local game installs, data-src/, and GGG endpoints
task test           # run Rust workspace tests (nextest), doc tests, and the parity check
task parity         # compare the engines with upstream on the parity corpus
task data:parity    # compare extracted tables and data-src/ sources against pinned upstream
task lint           # repoctl checks
task format         # repoctl fixes
task update         # update Cargo.lock
task clean          # remove build artifacts
```

## CI overview

- CI: `.github/workflows/ci.yml`
  - `Changes` runs `tools/ci/changes.sh`, which prints `docs-only` or `full`. It prints
    `docs-only` only for a pull request in which every changed file matches the skip list:
    `*.md` in any folder, `docs/**`, `.agents/**`, and `LICENSE*`. Any other file, including a
    file in a new folder, gives `full`. Other events, an empty list, and a diff that fails also
    give `full`, so an error can only make CI run more checks.
  - `Lint` runs `repoctl check` on macOS. It always runs.
  - `Test (1/2)` and `Test (2/2)` run on macOS in parallel. Each runs half of the workspace tests
    with nextest (`--partition count:N/2`) and the nextest `ci` profile of `.config/nextest.toml`.
    `Test (1/2)` runs `task test`, so it also runs the doc tests and the parity check.
  - Only runs on `main` save the Cargo caches. Each job and each test shard has its own cache.
  - `Clippy on Windows` runs `cargo clippy` on the whole workspace on Windows, so Windows-only
    code is checked before release. It runs no tests.
  - The tests and `Clippy on Windows` run unless the scope is `docs-only`.
  - `CI passed` runs after all other jobs, also when they fail. It fails when a job failed or was
    cancelled. Skipped jobs pass. The ruleset of `main` must require only `CI passed` and
    `Conventional PR title`, so the jobs can change without a change to the ruleset.
  - Superseded runs cancel on PR branches and run to completion on `main`.
- PR title: `.github/workflows/pr-title.yml`
  - `Conventional PR title` fails when a PR title is not a conventional commit. Squash merges
    use the title as the commit title, and `release-please` reads it.
- Release automation: `.github/workflows/release-please.yml`
  - Runs `release-please` on pushes to `main`. When a release PR merges, it tags the release,
    creates the GitHub Release, and calls `.github/workflows/release.yml`.
- Release build: `.github/workflows/release.yml`
  - Reusable workflow (and manual `workflow_dispatch`) that packages `pobrs` with `cargo-packager`
    (`task package`) on macOS arm64 (`.dmg` and `.app.tar.gz`) and Windows x64 (NSIS installer),
    bundling the committed `data/` with its content ID (`data/.content-id`) and registering the
    `pob://` and `pob2://` URL schemes. It also makes the update parts: a program part per
    platform (`.program.tar.gz`) and one shared data part (`_data.tar.gz`), see
    [docs/updates.md](docs/updates.md#update-parts). On macOS,
    `dmgbuild` makes the `.dmg`: a drag-to-Applications window with a background and large icons
    (see [docs/updates.md](docs/updates.md#macos-disk-image)).
  - The macOS job signs `pobrs.app` with the self-signed `pobrs Release` certificate from the
    `APPLE_CERTIFICATE` and `APPLE_CERTIFICATE_PASSWORD` secrets, verifies the bundle signature, the
    unsigned `.dmg`, and the DMG layout files, and archives the signed `.app` into `.app.tar.gz`.
    It then checks that its program part and the data part, put back together, pass `codesign`.
  - Each platform caches the release build of the dependencies (separate from the CI caches) and
    the `cargo-packager` binary (keyed by its version). Only runs on `main` save these caches.
  - When a `tag` input is set, it generates `latest.json`, signs it with minisign using
    `UPDATE_SIGNING_KEY`, uploads the installers, `.app.tar.gz`, and the update parts, and then
    uploads `latest.json` and `latest.json.minisig` to that GitHub Release. Manual runs without a
    tag upload workflow artifacts only.

## Releases

Releases are automated with `release-please` (`release-please-config.json` and
`.release-please-manifest.json`).

- On each push to `main`, `release-please` opens or updates a release PR that bumps the workspace
  version in `Cargo.toml` and `Cargo.lock` and updates `CHANGELOG.md`.
- Merge the release PR to cut a release: `release-please` tags the commit, publishes the GitHub
  Release with changelog notes, and builds and attaches the macOS arm64 `.dmg` and `.app.tar.gz`,
  the Windows x64 NSIS installer, the update parts (two program parts and one data part), and the
  signed `latest.json` update manifest.
- The macOS release job signs `pobrs.app` with the self-signed `pobrs Release` certificate from
  the `APPLE_CERTIFICATE` (base64 `.p12`) and `APPLE_CERTIFICATE_PASSWORD` repository secrets. The
  `.dmg` stays unsigned, because Gatekeeper blocks a signed disk image that is not notarized.
  Local `task package` runs sign the app ad hoc (`-`). Signing gives releases a valid, sealed
  bundle signature (preventing "pobrs is damaged" on downloaded `.dmg` files) and a stable
  designated requirement (so macOS keeps permissions such as the Documents folder across updates).
  It does not remove Gatekeeper's first-open step ("unidentified developer", opened via System
  Settings → Privacy & Security → Open Anyway), which requires an Apple Developer ID. See
  [Updates](docs/updates.md).
- The release upload job signs `latest.json` with minisign using the `UPDATE_SIGNING_KEY`
  repository secret. See [Update Signing](docs/update-signing.md) for key setup and recovery.
- Pull request titles must use Conventional Commits (`feat:`, `fix:`, `perf:`, `revert:`,
  `chore:`, `docs:`, `ci:`, and so on), because squash merges use the PR title as the commit
  message on `main`.
- Versions stay on `0.x` until a manual `1.0.0` bump: breaking changes and `feat:` commits bump
  the minor version, and `fix:` commits bump the patch version.
- To force a specific version (for example `1.0.0`), include `Release-As: 1.0.0` in a commit body
  on `main`.

## Repository checks

`repoctl fix` writes shared configuration and runs fixers, then checks. Commit generated
configuration with the source changes. `repoctl check` reports drift and runs shared checks without
changing files. Keep reason-bearing exceptions in `repoctl.toml`, not generated configuration.

`mise.toml` pins the repoctl release, so all machines and CI generate the same configurations. To
use a new release, change the pin, run `task format`, and commit the generated configurations.
