---
name: profile-perf
description: >-
  Profile pobrs performance across build, test, lint, data export, Rust backend calculations, and
  GPUI desktop rendering. Use when investigating slow builds, slow exports, edit/hover lag, or
  passive tree frame drops, and when verifying before/after speedups.
argument-hint: "<all | build | export | backend | desktop | ci>"
---

# Profile pobrs Performance

Argument: target area (`all`, `build`, `export`, `backend`, `desktop`, or `ci`; required).

Follow `AGENTS.md`: run profiling in an isolated worktree or temporary scratch directory, keep
temporary benchmark files and benchmark exports out of commits, and verify correctness and parity
before claiming a speedup.

## Prerequisites

- `task dev:desktop` loads committed game data from the workspace `data/`. If the directory is
  missing, run `git restore -- data/` from the repository root. Packaged builds load data from
  their platform resources.
- For `backend`: representative PoE 1 and PoE 2 build XMLs in `../pobrs-parity/{poe1,poe2}/builds/`.

## Core Loop

1. **Measure baseline**: Record exact wall-clock, `p50`/`p95`/`max` frame ms, memory, and
   `export_hash` values on clean `origin/main` before changing code.
2. **Isolate the bottleneck**: Inspect timings per crate, per stage, or per render pass before
   optimizing. Do not guess.
3. **Apply the smallest clean fix**: Preserve calculation parity, deterministic `export_hash`, and
   visual invariants (for example, always keep passive tree node sprites visible at all zoom
   levels).
4. **Re-measure and verify**: Capture before/after numbers on the same workload, then run
   `task lint` and `task test`.

## Pillars

### 1. Build, Test, and Lint (`build`)

Measure each development loop separately:

1. **Rust compile graph**:
   - Cold or clean release timings: `cargo build --workspace --release --locked --timings`
   - Inspect `target/cargo-timings/cargo-timing-*.html` (`UNIT_DATA`) for the slowest crates on the
     critical path.
2. **Test and lint loops**:
   - `task test:workspace` (nextest; cold debug vs. warm incremental).
   - `task lint` (`repoctl check`) — note slowest static checks (`clippy`, `jscpd`, `cargo-deny`,
     `structlint`).

### 2. Data Export (`export`)

1. Benchmark `task export:data` (no upstream checkouts, Docker, or Lua required).
   Keep `data/assets/` in place when testing in-place preservation of frozen art, or copy `data/`
   aside and restore it afterward.
2. Measure both:
   - First run after a workspace build (catches Cargo feature-unification recompiles between
     `--workspace` and `-p pob-data-gen`).
   - Second consecutive warm run (measures steady-state parallel export time).
3. Time each of the 8 `tools/data-gen/export_*.sh` scripts individually (build
   `pob-data-gen --release` first) to find the critical-path straggler.
4. Record `export_hash` from `data/assets/{poe1,poe2}/manifest.json`. Any
   export optimization must keep both hashes byte-for-byte identical.

### 3. Rust Engine and Workbench (`backend`)

Profile in `--release --locked` mode against exported game data in `data/`
and real endgame builds from `../pobrs-parity/{poe1,poe2}/builds/` (one large, one medium per
game). Measure:

1. **Startup / load**: `GameData::load_from_dir(game, data_dir)` and
   `TreeGraph::from_tree(&game_data.tree)` build time.
2. **Import and calculation**:
   - `import_build_input(&xml)` (XML parse only).
   - `evaluate_build(&doc, &game_data)` — 1st uncached (lazy mod-parser index, regex, and timeless LUT
     init) vs. 10-iter warm uncached average; isolate cold vs. warm `parse_mod` if the first calc
     dominates.
   - `BuildState::evaluate_active_build()` (cache hit check).
   - For quick corpus-wide timings, run:

     ```sh
     cargo run --release --locked -p pob-parity -- bench \
       --corpus ../pobrs-parity \
       --data data \
       --game <poe1|poe2>
     ```

3. **Interactive edit, hover, and batch ranking**:
   - `Workbench::build_view()` (this runs on every single user edit; watch for uncached per-item or
     per-skill work).
   - `passive_tree_annotations(doc, game_data)`.
   - `preview_node_toggle` (allocated and unallocated), `preview_equip_item`.
   - Batch evaluation loops: `compute_node_power`, `rank_anoints`, and `rank_uniques_for_slot`
     (cold and cached, with candidate count) — these amplify per-evaluation setup overhead.
4. **CPU sampling (macOS)**: When a Rust function dominates, run `sample <pid> 5` or `xcrun xctrace`
   on a release binary built with `CARGO_PROFILE_RELEASE_DEBUG=true` to inspect hot frames.

### 4. GPUI Desktop Rendering (`desktop`)

Profile the passive tree model (`pob-tree-model`) and GPUI desktop app (`pob-desktop`) in
`--release --locked` mode against exported game data and art in `data/`:

1. **Draw list generation**: Time `DrawList::base(&scene)` and `DrawList::overlay(&scene)` across
   multiple scales:
   - Full fit (`scale ≈ 0.03`),
   - Mid zoom below connector threshold (`scale = 0.15`),
   - Just above connector threshold (`scale = 0.20`),
   - Zoomed in with circular icon clipping (`scale = 0.40`).
2. **Tile rasterization and pan/zoom**: Measure visible-tile repaint time and first-frame sprite
   decode latency in `pob-desktop/src/tabs/tree/{raster,tiles}` across pan and zoom changes.
   `task probe:tree-zoom` runs the committed zoom probes (`tabs/tree/tiles/zoom_probe`): the
   uncovered strip, time to coverage, and peak tile memory for zoom and pinch steps in both games,
   and on macOS an offscreen Metal check of the view edges after one zoom-out event.
3. **Hover-only redraws**: Prime the base tile cache, then measure hover/path transitions to verify
   that base tiles stay cached and only the overlay layer repaints.
4. **Hit-testing**: Time 1,000 `TreeGraph::node_at` queries across the viewport on the full tree.
5. **Cleanup**: Delete all temporary scripts and scratch outputs when done.

### 5. Optional CI Workflow Audit (`ci`)

Do **not** add runtime performance benchmark gates to GitHub Actions (shared CI runners have high
variance and burn Actions minutes). Instead, audit `.github/workflows/ci.yml` statically for:

- Duplicate build steps running multiple times in one job.
- Serial steps that can run in parallel jobs (`lint`, `test`, `build`).
- Missing dependency caches (Cargo artifacts).

## Output Format

Report findings in a concise table grouped by pillar with:

1. Exact measured baseline numbers (`ms`, `s`, `KB`, `p50`/`p95`/`max`).
2. Ranked top bottlenecks with verified `file:line` root causes.
3. Concrete, prioritized follow-up optimizations (and before/after deltas when fixes are applied).
