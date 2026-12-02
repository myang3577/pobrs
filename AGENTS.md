# AGENTS.md

## Project Snapshot

`pobrs` is a Rust project. The repository is a skeleton: one binary crate at the root.

Tooling snapshot:

- Rust crate: `Cargo.toml` (edition 2024), source in `src/`
- Canonical task runner: root `Taskfile.yml`
- Pinned local toolchain: `mise.toml` (`rust` 1.100.1 with `clippy` and `rustfmt`, `task` 3.54.0)
- Repository checks: `mise.toml` pins the published `github:myang3577/repoctl` release. After a
  repoctl release, change the pin, then run `repoctl fix` and commit the generated configurations.
  Installation needs private repoctl Contents and Attestations read access. CI sets `GITHUB_TOKEN` and
  `MISE_GITHUB_TOKEN` only for installation, from `REPOCTL_GITHUB_TOKEN`.
- Git hooks: `task install` installs repoctl's `pre-commit` hook (`repoctl check --staged`). It does
  not format or stage files.
- Lint/format: `repoctl check` / `repoctl fix` select and run shared tools (rustfmt, clippy,
  cargo-machete, cargo-deny, and others). Commit generated configurations; fix writes them and check
  detects drift. Keep reason-bearing project exceptions in `repoctl.toml`.

## Canonical Commands

Run from repo root:

- `mise install`
- `task install`
- `task install:deps` (dependencies only, without changing hooks)
- `task run -- <args>`
- `task build`
- `task test`
- `task lint`
- `task format`
- `task update`
- `task clean`

Rules:

- Use `Taskfile.yml` as the canonical command interface instead of ad hoc Cargo commands.
- Commit `Cargo.lock`. CI builds and tests with `--locked`.

## Repo-Wide Invariants

- Do not edit files that repoctl generates. Change `repoctl.toml` or the repoctl pin, then run
  `task format`.
- Keep tool versions pinned in `mise.toml`.
- `repoctl check` requires the `[lints.rust]` and `[lints.clippy]` tables in `Cargo.toml`. Do not
  weaken them. Lints deny `print_stdout`, `unwrap_used`, `expect_used`, `panic`, and `missing_docs`.
