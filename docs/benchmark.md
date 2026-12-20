# Benchmark

`tools/bench/compare_luajit.sh` compares upstream Path of Building under headless LuaJIT with the
release `pobrs` engine (`pob-parity bench`). Both engines run the same real builds of the corpus.
The script keeps the upstream checkouts read-only.

```sh
tools/bench/compare_luajit.sh --corpus <pobrs-parity> --data <data_dir> \
  --pob1 <PathOfBuilding> --pob2 <PathOfBuilding-PoE2>
```

The data directory must include recipe-bearing tree exports for the build versions and the PoE 1
timeless LUT files. Copy missing frozen trees from the committed `data/` at the `pobrs` revision
used for the benchmark. For example, restore the frozen PoE 2 `0_5` tree with
`git show "$benchmark_rev:data/tree-poe2-0_5.json" > "$benchmark_data/tree-poe2-0_5.json"`,
where `benchmark_rev` is that revision and `benchmark_data` is the benchmark data directory.
Use `tools/data-gen/export_tree.sh` to regenerate trees covered by the pinned GGG tags.

- LuaJIT runs in the `pobrs-lua-parity` Docker image on a Linux VM. `pobrs` runs natively on macOS.
  The full-suite peak RSS comes from `VmHWM` inside the container and `/usr/bin/time -l` on the host.
- Each engine warms up on the same real builds before sampling the core calculations. Startup
  measures the headless wrapper load in LuaJIT and the complete `GameData` load in `pobrs`.
  Batch throughput compares LuaJIT opening each XML file with `pobrs` evaluating parsed builds.
  The warm LuaJIT MAIN and MAIN + CALCS rows reuse the loaded build.
- Each sweep runs once on the build with the most allocated nodes. LuaJIT uses the misc
  calculator with one added node. `pobrs` times the original full `evaluate_build` sweep and the
  desktop single-node preview command with the active-build baseline in `EvalCache`. The hover
  timing covers the backend calculation and stat diff. The two engines shared 49 of 50 sweep
  targets in PoE 1 and 47 of 50 in PoE 2.
- Node power measures reachable unallocated notables and keystones within 10 points, up to 256
  candidates. Each engine uses its own allocation paths. The anoint and instill finder evaluates
  eligible recipe-bearing notables by replacing or adding an anoint on the equipped amulet.
  Both rankings use Combined DPS. The `pobrs` wall times include snapshot creation, all worker
  evaluations, and publishing the results to `EvalCache`. The comparison uses time per candidate.
- The timeless finder scans the same socket, Large radius, seed range, and single passive filter
  in both engines. The first pass starts with an empty LUT cache and includes reading the table
  and inflating it when compressed. Warm passes reuse the loaded LUT. The two rankings and
  the warm seed scans report mean wall time across the measured passes. LuaJIT runs a direct
  `data.readLUT` integer-match loop (`tools/bench/bench_timeless.lua`), whereas `pobrs` times the
  full desktop finder (`timeless_search_snapshot` and `run`, including build snapshot, radius
  geometry, and top-50 stat-line formatting), which explains why warm Lethal Pride is `0.622x`.

The results below use an Apple M5 Pro with 15 logical CPUs, five measured passes, and 50 sweep
nodes per game. A speedup above 1x favors `pobrs`. The full-suite memory figures include the
interactive workloads. The earlier suite ended after the sweep.

**Before (`3cfe6d9`) and after.** The earlier PoE 1 sweep took 9.36 ms/node for full `pobrs`
recalculation and 2.52 ms/node for the LuaJIT preview. Earlier engine work brought the same full
recalculation metric down to 3.6430 ms/node, while `EvalCache` removes the duplicate baseline
evaluation inside `preview_node_toggle` (which previously ran two calculations per hover), giving
3.5990 ms/node for the `EvalCache`-backed desktop hover. The current LuaJIT preview took
2.7907 ms/node. The suite now measures the parallel node power, anoint and instill rankings, and
timeless seed searches.

## PoE 1

Upstream commit `c93b63b494cb`. The suite measured 18 builds. The interactive build
was `pobbin_86IjfvmTtUUY` on tree `3_29`.

### PoE 1 core engine

| Metric                        | Upstream LuaJIT | pobrs release | pobrs speedup |
| ----------------------------- | --------------: | ------------: | ------------: |
| Cold startup / data load (ms) |         1726.91 |         33.59 |         51.4x |
| Batch throughput (builds/s)   |             2.9 |         319.2 |          112x |
| Full-suite peak RSS (MiB)     |          1984.9 |         409.1 |         4.85x |

| Single-build recalculation (ms)                      | Samples |    Min |    p50 |   Mean |    p95 |     Max |
| ---------------------------------------------------- | ------: | -----: | -----: | -----: | -----: | ------: |
| LuaJIT `loadBuildFromXML` (full, from XML)           |      90 | 146.59 | 271.79 | 350.62 | 913.59 | 2519.96 |
| LuaJIT `calcs.buildOutput` MAIN (warm, build loaded) |      90 |   2.60 |   8.29 |  10.71 |  27.12 |   55.38 |
| LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm)  |      90 |   6.83 |  21.13 |  26.80 |  56.67 |   96.42 |
| pobrs `evaluate_build` (full, from parsed build)     |      90 |   1.10 |   3.22 |   3.13 |   3.91 |    4.25 |

### PoE 1 interactive workloads

| Workload                          | LuaJIT nodes | LuaJIT ms | LuaJIT ms/node | pobrs nodes | pobrs ms | pobrs ms/node | Per-node speedup |
| --------------------------------- | -----------: | --------: | -------------: | ----------: | -------: | ------------: | ---------------: |
| Hover vs full-recalculation sweep |           50 |    139.53 |         2.7907 |          50 |   182.15 |        3.6430 |           0.766x |
| Hover sweep                       |           50 |    139.53 |         2.7907 |          50 |   179.95 |        3.5990 |           0.775x |
| Node power heatmap                |          256 |    509.26 |         1.9893 |         256 |   110.70 |        0.4324 |             4.6x |
| Anoint finder                     |          458 |   1220.03 |         2.6638 |         458 |   183.23 |        0.4001 |            6.66x |

#### Timeless Jewel Seed Finder

Both engines used allocated socket `6230`. Cold includes LUT load. Warm uses preloaded data.

| Search               | Seeds per engine | LuaJIT ms | LuaJIT seeds/s | pobrs ms | pobrs seeds/s | Speedup |
| -------------------- | ---------------: | --------: | -------------: | -------: | ------------: | ------: |
| Lethal Pride cold    |             8001 |     21.32 |         375216 |    18.20 |        439609 |   1.17x |
| Lethal Pride warm    |             8001 |      3.61 |        2216343 |     5.80 |       1378847 |  0.622x |
| Glorious Vanity cold |             7901 |    264.25 |          29899 |   159.84 |         49431 |   1.65x |
| Glorious Vanity warm |             7901 |    173.20 |          45618 |    31.75 |        248845 |   5.46x |

Both engines matched 3,557 seeds for `karui_notable_add_double_damage` and 2,613 seeds for
`vaal_notable_fire_damage_1`.

## PoE 2

Upstream commit `7d3ed1c5d3b7`. The suite measured 20 builds. The interactive build
was `pobbin_vqrRJJWMme4D` on tree `0_5`.

### PoE 2 core engine

| Metric                        | Upstream LuaJIT | pobrs release | pobrs speedup |
| ----------------------------- | --------------: | ------------: | ------------: |
| Cold startup / data load (ms) |         1287.67 |         30.76 |         41.9x |
| Batch throughput (builds/s)   |             3.6 |         604.3 |          170x |
| Full-suite peak RSS (MiB)     |          1879.7 |         119.6 |         15.7x |

| Single-build recalculation (ms)                      | Samples |   Min |    p50 |   Mean |    p95 |     Max |
| ---------------------------------------------------- | ------: | ----: | -----: | -----: | -----: | ------: |
| LuaJIT `loadBuildFromXML` (full, from XML)           |     100 | 68.34 | 206.27 | 280.70 | 829.26 | 1132.45 |
| LuaJIT `calcs.buildOutput` MAIN (warm, build loaded) |     100 |  3.17 |  10.57 |  14.50 |  27.08 |  112.91 |
| LuaJIT `calcsTab:BuildOutput()` MAIN + CALCS (warm)  |     100 |  6.99 |  24.22 |  39.60 | 112.02 |  302.34 |
| pobrs `evaluate_build` (full, from parsed build)     |     100 |  0.48 |   1.71 |   1.65 |   2.37 |    3.08 |

### PoE 2 interactive workloads

| Workload                          | LuaJIT nodes | LuaJIT ms | LuaJIT ms/node | pobrs nodes | pobrs ms | pobrs ms/node | Per-node speedup |
| --------------------------------- | -----------: | --------: | -------------: | ----------: | -------: | ------------: | ---------------: |
| Hover vs full-recalculation sweep |           50 |    599.39 |        11.9877 |          50 |    84.90 |        1.6980 |            7.06x |
| Hover sweep                       |           50 |    599.39 |        11.9877 |          50 |    82.80 |        1.6560 |            7.24x |
| Node power heatmap                |          256 |   2307.72 |         9.0145 |         256 |    56.38 |        0.2202 |            40.9x |
| Instill finder                    |          846 |   8456.86 |         9.9963 |         850 |   163.67 |        0.1926 |            51.9x |

## Release binary size

| Binary          | Size (MiB) |
| --------------- | ---------: |
| `pob-parity`    |        8.2 |
| `pobrs-desktop` |       22.3 |
