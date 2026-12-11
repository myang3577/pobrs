---
name: profile-perf
description: >-
  Profile pobrs performance across build, test, lint, data export, Rust backend calculations and
  IPC, and desktop UI rendering (WebKit/Chromium). Use when investigating slow builds, slow exports,
  edit/hover lag, or canvas frame drops, and when verifying before/after speedups.
argument-hint: "<all | build | export | backend | frontend | ci>"
---

# Profile pobrs Performance

Argument: target area (`all`, `build`, `export`, `backend`, `frontend`, or `ci`; required).

Follow `AGENTS.md`: run profiling in an isolated worktree or temporary scratch directory, never
commit temporary benchmarks or compiled game data (`src-tauri/resources/data/`), and always verify
correctness and parity before claiming a speedup.

## Prerequisites

- Exported local game data in `src-tauri/resources/data/` (run `task export:data` if absent).
- For `export`: sibling `../PathOfBuilding` and `../PathOfBuilding-PoE2` checkouts and Docker
  Desktop running.
- For `backend`: representative PoE 1 and PoE 2 build XMLs in `../pobrs-parity/{poe1,poe2}/builds/`.
- For `frontend`: Playwright browsers installed (`pnpm --dir ui exec playwright install webkit
  chromium`).

## Core Loop

1. **Measure baseline**: Record exact wall-clock, `p50`/`p95`/`max` frame ms, payload KB, and
   `export_hash` values on clean `origin/main` before changing code.
2. **Isolate the bottleneck**: Inspect timings per crate, per stage, per IPC call, or per render
   pass before optimizing. Do not guess.
3. **Apply the smallest clean fix**: Preserve calculation parity, deterministic `export_hash`, and
   visual invariants (for example, always keep passive tree node sprites visible at all zoom
   levels).
4. **Re-measure and verify**: Capture before/after numbers on the same workload, then run
   `task lint`, `task test`, and `task test:e2e`.

## Pillars

### 1. Build, Test, and Lint (`build`)

Measure each development loop separately:

1. **Frontend build split**:
   - `pnpm --dir ui exec tsc --noEmit`
   - `pnpm --dir ui exec vite build` (inspect chunk sizes).
2. **Rust compile graph**:
   - Cold or clean release timings: `cargo build --workspace --release --locked --timings`
   - Inspect `target/cargo-timings/cargo-timing-*.html` (`UNIT_DATA`) for the slowest crates on the
     critical path.
3. **Test and lint loops**:
   - `pnpm --dir ui test` — check the Vitest summary line for `environment` (`jsdom` creation cost),
     `transform`, `import`, and `tests` shares.
   - `task test:e2e` — check Playwright wall time and worker utilization.
   - `cargo test --workspace --locked` (cold debug vs. warm incremental).
   - `task lint` (builds `ui/dist` then runs `repoctl check`) — note slowest static checks (`clippy`,
     `jscpd`, `oxlint`, `tsc`, `knip`).

### 2. Data Export (`export`)

1. Benchmark `task export:data`. It writes to `src-tauri/resources/data`. To keep an existing
   export, move that directory aside first and restore it afterward.
2. Measure both:
   - First run after a workspace build (catches Cargo feature-unification recompiles between
     `--workspace` and `-p pob-data-gen`).
   - Second consecutive warm run (measures steady-state parallel export time).
3. Time each of the 8 `tools/data-gen/export_*.sh` scripts individually (build
   `pob-data-gen --release` first) to find the critical-path straggler.
4. Record `export_hash` from `src-tauri/resources/data/assets/{poe1,poe2}/manifest.json`. Any
   export optimization must keep both hashes byte-for-byte identical.

### 3. Rust Backend and Desktop IPC (`backend`)

Profile in `--release --locked` mode against real exported bundles in `src-tauri/resources/data/`
and real endgame builds from `../pobrs-parity/{poe1,poe2}/builds/` (one large, one medium per
game). Measure:

1. **Startup / load**: `GameBundle::load_from_dir(game, data_dir)` and
   `tree_view::tree_graph_view(&bundle.tree)` + `serde_json::to_vec` size and time.
2. **Import and calculation**:
   - `import_build_input(&xml)` (XML parse only).
   - `evaluate_build(&doc, &bundle)` — 1st uncached (lazy mod-parser index, regex, and timeless LUT
     init) vs. 10-iter warm uncached average; isolate cold vs. warm `parse_mod` if the first calc
     dominates.
   - `AppState::evaluate_active_build()` (cache hit check).
   - For quick corpus-wide timings, run:

     ```sh
     cargo run --release --locked -p pob-parity -- bench \
       --corpus ../pobrs-parity \
       --data src-tauri/resources/data \
       --game <poe1|poe2>
     ```

3. **Interactive edit, hover, and batch-ranking IPC**:
   - `build_view::build_view(...)` + `serde_json::to_vec` size and time (this runs on every single
     user edit; watch for uncached per-item or per-skill work).
   - `passive_tree_annotations(doc, bundle)`.
   - `preview_node_toggle` (allocated and unallocated), `preview_equip_item`.
   - Batch evaluation loops: `compute_node_power`, `rank_anoints`, and `rank_uniques_for_slot`
     (cold and cached, with candidate count) — these amplify per-evaluation setup overhead.
4. **CPU sampling (macOS)**: When a Rust function dominates, run `sample <pid> 5` or `xcrun xctrace`
   on a release binary built with `CARGO_PROFILE_RELEASE_DEBUG=true` to inspect hot frames.

### 4. Frontend and Desktop UI Rendering (`frontend`)

Always profile in **Playwright WebKit** in addition to Chromium, because macOS `task dev:desktop`
runs inside WKWebView (CoreGraphics Canvas 2D), where `canvas.width` resizes, `ctx.clip()`,
`ctx.createPattern()`, and synchronous image decode behave very differently from Chromium.

Using a temporary local Vite harness serving real exported `TreeGraphView` JSON and sprite sheets
from `src-tauri/resources/data/assets/`:

1. **Tree payload validation**: Time `parseOptionalTreeGraphView(rawGraph)` on full PoE 1 and PoE 2
   graphs.
2. **Pan / zoom base redraws** (`deviceScaleFactor: 2`, `1400x900` viewport): Measure `mean`, `p50`,
   `p95`, and `max` ms of `drawTreeFrame` across multiple scales:
   - Full fit (`scale ≈ 0.03`),
   - Mid zoom below connector threshold (`scale = 0.15`),
   - Just above connector threshold (`scale = 0.20`),
   - Zoomed in with circular icon clipping (`scale = 0.40`).
     Watch for frame-1 image decode spikes (`max` >> `p50`).
3. **Hover-only redraws**: Prime the offscreen base layer, then measure 30 hover/path transitions
   (`hoverId` + `path` changing with identical `base` reference) to verify the base cache stays hit.
4. **Hit-testing**: Time 1,000 `findNodeAt` queries across the viewport on the full tree.
5. **Cleanup**: Delete all temporary scripts and dumped JSON files under `/tmp/` when done.

### 5. Optional CI Workflow Audit (`ci`)

Do **not** add runtime performance benchmark gates to GitHub Actions (shared CI runners have high
variance and burn Actions minutes). Instead, audit `.github/workflows/ci.yml` statically for:

- Duplicate build steps (for example `task build:ui` running multiple times in one job).
- Serial steps that can run in parallel jobs (`lint`, `test`, `e2e`).
- Missing dependency or browser caches (`pnpm` store, Playwright browser binaries, Cargo artifacts).

## Output Format

Report findings in a concise table grouped by pillar with:

1. Exact measured baseline numbers (`ms`, `s`, `KB`, `p50`/`p95`/`max`).
2. Ranked top bottlenecks with verified `file:line` root causes.
3. Concrete, prioritized follow-up optimizations (and before/after deltas when fixes are applied).
