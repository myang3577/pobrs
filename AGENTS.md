# AGENTS.md

## Project Snapshot

`pobrs` is a unified Rust and GPUI desktop rewrite of Path of Building for Path of Exile 1 and
Path of Exile 2. See `docs/architecture.md` and `docs/parity.md` for design and verification
details, `docs/upstream-pins.toml` for pinned upstream PoB 1 and PoE 2 commits, and `DESIGN.md` for
the look of the app.

Tooling snapshot:

- Rust workspace: edition 2024 (`crates/*`), strict `[workspace.lints]` tables.
- Canonical task runner: root `Taskfile.yml`.
- Pinned local toolchain: see `mise.toml` (including the pinned `github:myang3577/repoctl`
  release). After a `repoctl` release, update the pin, run `task format`, and commit the generated
  configurations.
- Git hooks: `task install` installs repoctl's `pre-commit` hook (`repoctl check --staged`). It
  does not format or stage files.
- Lint/format: `repoctl check` / `repoctl fix` select and run shared checks. Commit generated
  configurations; fix writes them and check detects drift. Keep reason-bearing project exceptions in
  `repoctl.toml`.

## Canonical Commands

Use the root `Taskfile.yml` (`task --list`) as the canonical command interface instead of ad hoc
Cargo commands. Key entrypoints: `mise install`, `task install`, `task dev:desktop`,
`task export:data`, `task build`, `task test`, `task parity`, `task lint`, and `task format`.

Rules:

- Commit `Cargo.lock`. CI builds and tests with `--locked`.
- CI runs `repoctl check`. It must pass before merge.
- PR titles are conventional commits (`type(scope)!: description`): squash merges use them as
  the commit title, and release-please reads them for the version and changelog. Stacked PRs put
  the stack label first in the description: `feat(desktop): [Atlas 1/8] builds home page`.
- Run `task parity` before a PR that changes an engine, a parser, or the data. CI does not run it.
  See `docs/parity.md`. A PR can add entries to `crates/pob-parity/ledger` when a pinned commit
  changes. An extraction pin change permits additions only for matrix cases of the affected game
  and table. `pobrs` follows the game client where its data differs from upstream: a PR can add an
  entry to this ledger or to `crates/pob-data-gen/ledger` without a pin change when its reason
  starts with `Client data:` and names the client table and column and the upstream `file:line`
  that it overrides. In `crates/pob-parity/ledger`, the reason ends with `Keys: <key>, <key>`, the
  output keys that the client value changes. The case still fails for a difference in another key.
  For a key that differs in many comparisons or in a matrix base build, use one entry with the ID
  `<game>/output/<Key>` and no `Keys:` list. It excuses only this key, in all comparisons of the
  game.

## Architecture and Parity Boundaries

- Keep PoE 1 (`pob-poe1`) and PoE 2 (`pob-poe2`) game rules separate; share only game-neutral
  primitives in `pob-core` and unify game switching in `pob-build`.
- New builds use the `target_tree` of `docs/upstream-pins.toml`. Its `trees` lists every upstream
  passive tree version (`treeVersionList`), and exports and releases contain each with its art. A
  build of an older tree opens on that tree, shows the old-version notice, and offers conversion
  to the target tree. Calculations use the current game data on every tree, except that trees up
  to 3.15 use the old jewel radii, as upstream does.
- Commit the exported game data and art in `data/`. Update it when the upstream pins or export
  format change. `task dev:desktop` loads the workspace copy. Packaged builds load the same data
  from the platform resource directory.
- Keep small smoke fixtures in `pobrs`. Store full parity builds and golden snapshots in
  `pobrs-parity`.

## Repo-Wide Invariants

- A user command of the desktop app is a GPUI action with a doc comment; the quick switcher lists
  it with no other change. Put a new action namespace in `SHOWN_NAMESPACES` or
  `HIDDEN_NAMESPACES` of `crates/pob-desktop/src/dialogs/quick_switcher/commands.rs`, and an action
  that needs the pointer, a held key, or an update in `HIDDEN_ACTIONS`.
- Do not edit files that repoctl generates. Change `repoctl.toml` or the repoctl pin, then run
  `task format`.
- Keep tool versions pinned in `mise.toml`.
- `repoctl check` enforces `[workspace.lints]` and `structlint` limits (see `Cargo.toml` and
  `repoctl.toml`). Do not weaken them.
- Make code, modules, file names, tests, and comments describe the end-state architecture and
  game domains. Never use orchestration history: batches, wave numbers, phases, task IDs, or PR
  numbers (`wave*`, `phase*`, `pNN_*`, `PR #N`).
- No backward compatibility unless the owner asks for it. When a change replaces an API, an
  approach, or a code path, update every caller to the new design and delete the old one. Do not
  add compatibility shims, deprecated aliases, fallback paths, feature flags, or a second variant of
  a function (for example `run` and `run_cancelable`) to avoid call-site changes. This rule is
  about the code: reading upstream PoB build files is a product feature, not compatibility code. If
  you think compatibility is needed (for example, a format change would lose saved user data), stop
  and ask the owner before you add it.
- Put regression tests in domain-named modules (`offense/`, `defense/`, `skills/`, `jewels/`,
  `mod_parser/`) or in colocated UI component tests. Reuse the shared test helpers. Update or
  prune superseded tests instead of adding redundant copies.
- Develop in isolated worktrees and keep commits clean and passing `task lint` and `task test`.
  Never force-push an already-pushed PR branch; update open PR branches with merge commits or
  follow-up commits.
