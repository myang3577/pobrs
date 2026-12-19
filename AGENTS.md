# AGENTS.md

## Project Snapshot

`pobrs` is a unified Rust and GPUI desktop rewrite of Path of Building for Path of Exile 1 and
Path of Exile 2. See `docs/architecture.md` and `docs/parity.md` for design and verification
details, and `docs/upstream-pins.toml` for pinned upstream PoB 1 and PoE 2 commits.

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
- Run `task parity` before a PR that changes an engine, a parser, or the data. CI does not run it.
  See `docs/parity.md`. A PR can only remove entries of `crates/pob-parity/ledger`, unless it
  changes the pins.

## Architecture and Parity Boundaries

- Keep PoE 1 (`pob-poe1`) and PoE 2 (`pob-poe2`) game rules separate; share only game-neutral
  primitives in `pob-core` and unify game switching in `pob-build`.
- New builds use the `target_tree` of `docs/upstream-pins.toml`. Its `trees` lists the passive trees
  that exports and releases contain. A build of another tree version is an error.
- `task dev:desktop` loads game data from the workspace `data/`. Packaged builds load their
  bundled game data from the platform resource directory.
- Never commit full compiled upstream game data or bulk parity corpora to `pobrs`. Keep small smoke
  fixtures in-repo and store full parity builds and golden snapshots in `pobrs-parity`.
- External integrations (GGG OAuth import, live trade search, auto-updater) are deferred until core
  import/export, calculation parity, and desktop UI parity are complete.

## Repo-Wide Invariants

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
