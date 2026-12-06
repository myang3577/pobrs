# AGENTS.md

## Project Snapshot

`pobrs` is a unified Rust and Tauri desktop rewrite of Path of Building for Path of Exile 1 and
Path of Exile 2. See `docs/architecture.md` and `docs/parity.md` for design and verification
details, and `docs/upstream-pins.toml` for pinned upstream PoB 1 and PoE 2 commits.

Tooling snapshot:

- Rust workspace: edition 2024 (`crates/*` and `src-tauri`), strict `[workspace.lints]` tables.
- Frontend: React + TypeScript + Vite in `ui/` managed with `pnpm`.
- Canonical task runner: root `Taskfile.yml`.
- Pinned local toolchain: `mise.toml` (`rust` 1.100.1 with `clippy` and `rustfmt`, `node` 26.14.0,
  `pnpm` 12.23.0, `task` 3.54.0, `repoctl` 0.0.47).
- Repository checks: `mise.toml` pins the published `github:myang3577/repoctl` release. After a
  repoctl release, change the pin, then run `repoctl fix` and commit the generated configurations.
- Git hooks: `task install` installs repoctl's `pre-commit` hook (`repoctl check --staged`). It
  does not format or stage files.
- Lint/format: `repoctl check` / `repoctl fix` select and run shared tools (rustfmt, clippy,
  cargo-machete, cargo-deny, and others). Commit generated configurations; fix writes them and
  check detects drift. Keep reason-bearing project exceptions in `repoctl.toml`.

## Canonical Commands

Run from repo root:

- `mise install`
- `task install`
- `task install:deps` (dependencies only, without changing hooks)
- `task run -- <args>`
- `task build`
- `task test`
- `task test:e2e`
- `task lint`
- `task format`
- `task update`
- `task clean`

Rules:

- Use `Taskfile.yml` as the canonical command interface instead of ad hoc Cargo commands.
- Commit `Cargo.lock`. CI builds and tests with `--locked`.
- CI runs `repoctl check`. It must pass before merge.

## Architecture and Parity Boundaries

- Keep PoE 1 (`pob-poe1`) and PoE 2 (`pob-poe2`) game rules separate; share only game-neutral
  primitives in `pob-core` and unify game switching in `pob-app`.
- Target the latest passive tree per game first (`3_30` for PoE 1, `0_5` for PoE 2).
- Never commit full compiled upstream game data or bulk parity corpora to `pobrs`. Keep small smoke
  fixtures in-repo and store full parity builds and golden snapshots in `pobrs-parity`.
- External integrations (GGG OAuth import, live trade search, auto-updater) are deferred until core
  import/export, calculation parity, and desktop UI parity are complete.

## Repo-Wide Invariants

- Do not edit files that repoctl generates. Change `repoctl.toml` or the repoctl pin, then run
  `task format`.
- Keep tool versions pinned in `mise.toml`.
- `repoctl check` requires the `[lints.rust]` and `[lints.clippy]` tables (or workspace lints). Do
  not weaken them. Lints deny `print_stdout`, `unwrap_used`, `expect_used`, `panic`, and
  `missing_docs`, and forbid `unsafe_code`.
- `repoctl check` enforces `structlint` limits (500 code lines/file, 100 code lines/function,
  cognitive complexity 15, 15 entries/directory, comment width 100).
- Make code, modules, file names, tests, and comments describe the end-state architecture and
  game domains. Never use orchestration history: batches, wave numbers, phases, task IDs, or PR
  numbers (`wave*`, `phase*`, `pNN_*`, `PR #N`).
- Put regression tests in domain-named modules (`offence/`, `defence/`, `skills/`, `jewels/`,
  `mod_parser/`) or in colocated UI component tests. Reuse the shared test helpers. Update or
  prune superseded tests instead of adding redundant copies.
- Follow the worktree and linear `gh stack` workflow: develop in isolated worktrees, keep commits
  clean and passing `task lint` and `task test`, and maintain one linear PR stack.
