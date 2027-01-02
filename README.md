# pobrs

Unified Rust and GPUI desktop rewrite of Path of Building for Path of Exile 1 and Path of Exile 2.

`pobrs` is unofficial and not affiliated with or endorsed by Grinding Gear Games. Game data and art
belong to Grinding Gear Games; see [data/NOTICE.md](data/NOTICE.md) for third-party notices.

## Capabilities

`pobrs` is a single native GPUI desktop app for both Path of Exile 1 and Path of Exile 2 on macOS
and Windows, with instant in-place game switching.

- Import and export builds (share codes, build-site and Mobalytics links, XML, and PoE 2 `.build`
  planner files), with undo/redo and folder-organized saved builds. An import can also add the tree,
  skills, gear, or config of another build to the open build. **Share** copies the build code,
  uploads it to pobb.in for a link, and sends PoE 2 builds to the in-game build planner.
- A list of the things to fix in the build, each with a button to the place that fixes it.
- One open build and one open Atlas tree for each game in each window.
- Side-by-side **Compare** page for multiple builds, and for your build before your changes:
  stat diffs, power reports, passive trees with jewel and mastery diffs, skills, items, Calcs,
  and configuration, plus one-click copying of a tree, item, or config into your active build.
- Passive tree canvas with orbital arcs, PoE 2 weapon-set paths, PoE 1 cluster jewel subgraphs,
  jewel radius rings, and masteries. Includes a node power heatmap (DPS, Life, ES, or EHP delta
  for each reachable notable and keystone), anoint and timeless jewel annotations, and keyboard
  pan, zoom, and search.
- Gear page with the inventory grid of the game, PoB-style item cards, an item editor, and a list of
  upgrades for each slot with the change of damage and hit pool that each item makes.
- Skills, Calcs (with full stat breakdowns), Config, and Notes pages, plus item, skill, and config
  sets.
- PoE 2 runes, Spirit reservation, and weapon sets.
- Timeless jewels with their seeds: PoE 1 Legion and Abyss jewels from lookup tables (LUT), and
  PoE 2 `Heroic Tragedy` and `Undying Hate`. Includes a seed finder for both games.
- An in-game overlay on macOS and Windows: price check, chat keys, wiki key, and stash tab scrolling.
  See [In-game overlay](#in-game-overlay).
- Calculation engines for PoE 1 and PoE 2, verified against upstream PoB output. See
  [Parity Verification](docs/parity.md) for current numbers and known gaps.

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

## In-game overlay

The overlay works on macOS and Windows while Path of Exile 1 or 2 has the keyboard. It is off by
default: turn it on on the **Overlay** page. The game then shows a short notice that the overlay is
on. You can change its keys on the same page, in the app or in the game, except `Ctrl` with the mouse
wheel.

| Key                         | What it does                                     |
| --------------------------- | ------------------------------------------------ |
| `Shift+Space`               | Opens pobrs over the game                        |
| `Ctrl+D`                    | Checks the price of the item under the cursor    |
| `Ctrl+Alt+D`                | Opens the item under the cursor in the Database  |
| `Ctrl+Alt+W`                | Opens the wiki page of the item under the cursor |
| `Ctrl` and the mouse wheel  | Goes to the next or the previous stash tab       |
| `F5`                        | `/hideout`                                       |
| `F7`, `F8`                  | `/global 1`, `/global 820`                       |
| `F9`                        | `/exit`                                          |
| `F4`, `F10`, `F11` in PoE 1 | `/monastery`, `/sanctum`, `/kingsmarch`          |

- **pobrs over the game:** `Shift+Space` shows the whole app over the game, with the build that is
  open in pobrs. An edit there is an edit in the app. `Shift+Space` again, or a click on the game,
  takes you back. The first time, it opens on the Overlay page, and after that as you left it.
- **Database over the game:** `Ctrl+Alt+D` opens the page of the item under the cursor. A unique item,
  a gem, and a rune have their own page, and other items open the page of their base. In a price
  check, you can also click the name of the item or of a related item. When you close pobrs, the
  price check shows again. Most currency, keys, and fragments have no page.
- **Prices** come from the trade site (instant buyouts), the in-game currency exchange, and
  [poe.ninja](https://poe.ninja). The price check also shows what a rare or a unique item changes in
  your open build.
- **Price check window:** it closes when you move the cursor off the item. To use the window, hold
  `Ctrl` while you move the cursor into it. It then closes when the cursor leaves it, or, after a
  click in it, on `Esc` or a click outside. If your price check key has `Alt` and no `Ctrl`, hold
  `Alt`.
- **Related items** show beside the price of a boss key, a set piece, or a currency item: what it
  leads to and the other items of its group, with their prices.
- **What it sends:** one key press does one game action, and only in the window of the game. It does
  not read the memory, the files, or the screen of the game.
- **Item language:** it reads items of the English client only.
- **macOS:** pobrs asks for the Accessibility permission on the first key press in the game.
- **Tray:** while the overlay is on, pobrs has an icon in the menu bar or the tray, and it keeps
  running after you close its last window.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Agent access (MCP)

While pobrs is running, it serves an MCP endpoint at `http://127.0.0.1:7627/mcp`. Click
**Agent** in the header to check the endpoint URL and status (listening or bind error), copy the
Claude Code or Cursor setup snippet, view the window's session ID, and inspect the in-memory
log of agent edits and their stat diffs.

Agents can list open builds, open headless sessions, and inspect stats, breakdowns, passive trees,
items, skills, and configuration. They can also preview stat changes, apply edits as a single undo
step, undo/redo, import, and save. Windowed builds update immediately with a brief
`Agent: <label> · View` toast that opens the agent popover. Edits fail safely without modifying the
build if it changed after the agent's last read. The MCP endpoint is only active while pobrs is
open; if port 7627 is already in use, pobrs starts normally without MCP and reports the error in
the agent popover and a startup toast.

Each window title and tab label ends with its session ID (for example, `Cyclone Slayer · w1`).
The `pobrs://session/w1/build.xml` resource exposes a session's build XML. Subscribed clients are
notified on every build change (including user edits), and receive resource-list notifications when
sessions open or close. Connected clients use `resources/subscribe`; protocol 2026-07-28 clients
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
the default macOS `Content.ggpk` paths. `task parity`, `task data:parity`, and `task update:schema`
are for maintainers: `task parity` needs the private `pobrs-parity` sibling repository, and
`task data:parity` needs Docker, local game installs, and pinned upstream Path of Building
checkouts.

## Common commands

From repo root:

```bash
task install        # fetch Cargo dependencies and install the staged pre-commit hook
task build          # build the release binary
task package        # build the desktop release package for the current platform
task export:data    # regenerate data/ from local game installs, data-src/, and GGG endpoints
task test           # run Rust workspace tests, script tests, and optional parity
task parity         # (maintainers) compare engines against the private pobrs-parity corpus
task data:parity    # (maintainers) compare extracted tables against pinned upstream checkouts
task lint           # repoctl checks
task format         # repoctl fixes
task update         # update Cargo.lock
task clean          # remove build artifacts
```

`task test` runs the parity check in optional mode and skips it when the private `pobrs-parity`
sibling repository is not present.

## CI overview

- CI: `.github/workflows/ci.yml`
  - `Changes` runs `tools/ci/changes.sh`, outputting `docs-only` or `full`. It outputs `docs-only`
    only when every changed file in a PR matches the skip list (`*.md`, `docs/**`, `.agents/**`,
    `LICENSE*`). Any other file, empty diff, non-PR event, or diff error defaults to `full` so CI
    fails safe by running more checks.
  - `Lint` runs `repoctl check` on Linux on every run.
  - `Test desktop` and `Test engines` run `task test:desktop` and `task test:engines` on Linux.
    Together they run all tests of `task test` except the parity check. The app does not ship for
    Linux, but its code and tests must compile and pass there.
  - `Clippy for Windows` runs `cargo clippy` across the workspace for `x86_64-pc-windows-gnu` on
    Linux. `Clippy for macOS` runs it for `aarch64-apple-darwin` on an Intel Mac runner, for the
    crates that have macOS code. They catch platform-only issues before release (no tests run).
  - No job uses an arm64 macOS runner. GitHub often has none free for more than an hour and then
    cancels the job.
  - Only runs on `main` save caches (one Cargo cache per job, and the tools of `repoctl`).
  - Both test jobs and both clippy jobs are skipped when the scope is `docs-only`.
  - `CI passed` always runs after the other jobs and fails if any job failed or was canceled
    (skipped jobs count as passing). The `main` ruleset only requires `CI passed` and
    `Conventional PR title`, allowing individual CI jobs to evolve without updating rulesets.
  - Superseded runs cancel on PR branches and run to completion on `main`.
- PR title: `.github/workflows/pr-title.yml`
  - `Conventional PR title` fails when a PR title is not a conventional commit. Squash merges
    use the title as the commit title, and `release-please` reads it.
- Release automation: `.github/workflows/release-please.yml`
  - Runs `release-please` on pushes to `main`. When a release PR merges, it tags the release,
    creates the GitHub Release, and calls `.github/workflows/release.yml`.
- Release build: `.github/workflows/release.yml`
  - Reusable workflow (and manual `workflow_dispatch`) that packages `pobrs` with `cargo-packager`
    (`task package`) for macOS arm64 (`.dmg` and `.app.tar.gz`) and Windows x64 (NSIS installer),
    bundling the committed `data/` with its content ID (`data/.content-id`) and registering the
    `pob://` and `pob2://` URL schemes. It also makes the update parts: a program part per
    platform (`.program.tar.gz`), one shared data part (`_data.tar.gz`), and data patches, see
    [docs/updates.md](docs/updates.md#update-parts). On macOS,
    `dmgbuild` makes the `.dmg`: a drag-to-Applications window with a background and large icons
    (see [docs/updates.md](docs/updates.md#macos-disk-image)).
  - The macOS job builds the arm64 app on an arm64 Mac runner. It signs `pobrs.app` with the
    self-signed `pobrs Release` certificate from the `APPLE_CERTIFICATE` and
    `APPLE_CERTIFICATE_PASSWORD` secrets, verifies the bundle signature, the unsigned `.dmg`, and
    the DMG layout files, and archives the signed `.app` into `.app.tar.gz`. It then checks that its
    program part and the data part, put back together, pass `codesign`.
  - Each platform caches the release build of the dependencies (separate from the CI caches) and
    the `cargo-packager` binary (keyed by its version). Only runs on `main` save these caches.
  - When a `tag` input is set, it generates `latest.json`, signs it with minisign using
    `UPDATE_SIGNING_KEY`, uploads the installers, `.app.tar.gz`, the update parts, and the data
    patches, and then uploads `latest.json` and `latest.json.minisig` to that GitHub Release. Manual
    runs without a tag upload workflow artifacts only.

## Releases

Releases are automated with `release-please` (`release-please-config.json` and
`.release-please-manifest.json`).

- On each push to `main`, `release-please` opens or updates a release PR that bumps the workspace
  version in `Cargo.toml` and `Cargo.lock` and updates `CHANGELOG.md`.
- Merge the release PR to cut a release: `release-please` tags the commit, publishes the GitHub
  Release with changelog notes, and builds and attaches the macOS arm64 `.dmg` and `.app.tar.gz`,
  the Windows x64 NSIS installer, the update parts (two program parts, one data part, and the data
  patches), and the signed `latest.json` update manifest.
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
