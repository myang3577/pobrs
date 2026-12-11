//! Markdown report of the benchmark.

use std::fmt::Write as _;

use pob_app::node_power_workers;

use super::node_power::{NodePowerBench, next_stat};
use super::summary::{Summary, format_ms, ms_per_item, per_second, summary_row};
use super::sweep::{SweepResult, SweepTiming};
use super::{GameBench, ITERATIONS, InteractiveBench, POWER_STAT, SWEEP_NODES};

fn game_label(game: pob_core::Game) -> &'static str {
    match game {
        pob_core::Game::Poe1 => "PoE 1",
        pob_core::Game::Poe2 => "PoE 2",
    }
}

/// Renders the report of the measured game.
pub(super) fn render_markdown(g: &GameBench) -> String {
    let label = game_label(g.game);
    let mut out = format!(
        "# pobrs benchmark\n\nIterations: {ITERATIONS} (after 1 warmup pass). Sweep nodes: up to \
         {SWEEP_NODES}.\n"
    );
    out.push_str(&load_table(g, label));
    out.push_str(&recalc_table(g, label));
    out.push_str(&batch_table(g, label));
    out.push_str(&sweep_table(
        g,
        label,
        "Passive node preview sweep",
        |sweep| &sweep.full,
    ));
    out.push_str(&sweep_table(g, label, "Desktop hover sweep", |sweep| {
        &sweep.hover
    }));
    out.push_str(&interactive_tables(g, label));
    out.push_str(&node_power_tables(g, label));
    out.push_str(&skipped_list(g, label));
    out
}

fn load_table(g: &GameBench, label: &str) -> String {
    format!(
        "\n## Cold data load (ms)\n\n\
         | Game | Game data | Passive tree | Constants | Whole bundle |\n|---|---:|---:|---:|---:|\n\
         | {label} | {} | {} | {} | {} |\n",
        format_ms(g.load.game_data),
        format_ms(g.load.tree),
        format_ms(g.load.constants),
        format_ms(g.load.bundle),
    )
}

fn recalc_table(g: &GameBench, label: &str) -> String {
    format!(
        "\n## Single-build full recalculation (ms)\n\n\
         | Game | Samples | Min | p50 | Mean | p95 | Max |\n|---|---:|---:|---:|---:|---:|---:|\n\
         {}\n",
        summary_row(label, &g.recalc, 2),
    )
}

fn batch_table(g: &GameBench, label: &str) -> String {
    format!(
        "\n## Batch throughput\n\n\
         | Game | Builds | Total ms | Builds/sec |\n|---|---:|---:|---:|\n\
         | {label} | {} | {} | {:.1} |\n",
        g.builds,
        format_ms(g.pass_ms),
        per_second(g.builds, g.pass_ms),
    )
}

fn sweep_table(
    g: &GameBench,
    label: &str,
    heading: &str,
    timing: fn(&SweepResult) -> &SweepTiming,
) -> String {
    let timing = timing(&g.sweep);
    format!(
        "\n## {heading}\n\n\
         | Game | Build | Nodes | Total ms | ms/node |\n|---|---|---:|---:|---:|\n\
         | {label} | {} | {} | {} | {} |\n",
        g.sweep.build_id,
        timing.nodes,
        format_ms(timing.total_ms),
        format_ms(ms_per_item(timing.nodes, timing.total_ms)),
    )
}

fn interactive_tables(g: &GameBench, label: &str) -> String {
    let bench = &g.interactive;
    let mut out = String::from(
        "\n## Interactive workloads\n\n\
         CombinedDps, weapon set 0. Mean wall time includes snapshot, batch and cache update.\n\n\
         | Game | Workload | Build | Candidates | Mean ms | ms/candidate |\n\
         |---|---|---|---:|---:|---:|\n",
    );
    for (name, timing) in [
        ("Node power heatmap", bench.heatmap),
        ("Anoint finder", bench.anoint),
    ] {
        let _ = writeln!(
            out,
            "| {label} | {name} | {} | {} | {} | {:.4} |",
            bench.build_id,
            timing.count,
            format_ms(timing.mean_ms),
            ms_per_item(timing.count, timing.mean_ms),
        );
    }
    out.push_str(&timeless_table(bench));
    out
}

fn timeless_table(bench: &InteractiveBench) -> String {
    let Some(timeless) = &bench.timeless else {
        return String::new();
    };
    let mut out = format!(
        "\n## Timeless seed finder\n\n\
         Build `{}`, socket {}, Large radius. Cold includes LUT load. Warm uses a preloaded LUT.\n\n\
         | Game | Search | Socket | Mod ID | Seeds | Matches | Wall ms | Seeds/sec |\n\
         |---|---|---:|---|---:|---:|---:|---:|\n",
        bench.build_id, timeless.socket,
    );
    for search in &timeless.searches {
        for (pass, timing) in [("cold", search.cold), ("warm", search.warm)] {
            let _ = writeln!(
                out,
                "| PoE 1 | {} {pass} | {} | `{}` | {} | {} | {} | {:.0} |",
                search.jewel,
                timeless.socket,
                search.mod_id,
                timing.count,
                search.matches,
                format_ms(timing.mean_ms),
                per_second(timing.count, timing.mean_ms),
            );
        }
    }
    out
}

fn node_power_tables(g: &GameBench, label: &str) -> String {
    let bench = &g.node_power;
    let parallelism = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = node_power_workers();
    let candidates = bench
        .candidates
        .map_or_else(|| "-".to_owned(), |(min, max)| format!("{min}-{max}"));
    let (slowest, slowest_ms) = bench.slowest.as_ref().map_or_else(
        || ("-".to_owned(), "-".to_owned()),
        |(id, ms)| (format!("`{id}`"), format_ms(*ms)),
    );
    format!(
        "\n## Node power heatmap (ms)\n\nStat: {POWER_STAT:?}. Stat switch: {:?}. Hardware \
         parallelism: {parallelism}. Node power workers: {workers}. Weapon set 0 of each build.\n\n\
         | Game | Builds | Candidates | Slowest build | Slowest uncached |\n\
         |---|---:|---:|---|---:|\n\
         | {label} | {} | {candidates} | {slowest} | {slowest_ms} |\n\
         \n| Game and pass | Samples | Min | p50 | Mean | p95 | Max |\n\
         |---|---:|---:|---:|---:|---:|---:|\n{}",
        next_stat(POWER_STAT),
        bench.builds,
        node_power_rows(label, bench),
    )
}

fn node_power_rows(label: &str, bench: &NodePowerBench) -> String {
    let passes: [(&str, Option<&Summary>); 4] = [
        ("uncached cold", bench.cold.as_ref()),
        ("uncached warm", bench.warm.as_ref()),
        ("cached same stat", bench.cached.as_ref()),
        ("cached stat switch", bench.switched.as_ref()),
    ];
    let mut out = String::new();
    for (pass, summary) in passes {
        let name = format!("{label} {pass}");
        let _ = match summary {
            Some(summary) => writeln!(out, "{}", summary_row(&name, summary, 3)),
            None => writeln!(out, "| {name} | 0 | - | - | - | - | - |"),
        };
    }
    out
}

fn skipped_list(g: &GameBench, label: &str) -> String {
    let mut out = String::new();
    for (heading, skipped) in [
        ("builds", &g.skipped),
        ("node power builds", &g.node_power.skipped),
    ] {
        if skipped.is_empty() {
            continue;
        }
        let _ = write!(out, "\n## Skipped {label} {heading}\n\n");
        for (id, message) in skipped {
            let _ = writeln!(out, "- `{id}`: {message}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use pob_core::Game;

    use super::super::InteractiveBench;
    use super::super::load::LoadTimes;
    use super::super::summary::Workload;
    use super::super::timeless::{SeedBench, TimelessBench};
    use super::*;

    #[test]
    fn renders_sweep_and_interactive_units() {
        let workload = Workload {
            count: 256,
            mean_ms: 128.0,
        };
        let game = GameBench {
            game: Game::Poe1,
            load: LoadTimes {
                game_data: 0.0,
                tree: 0.0,
                constants: 0.0,
                bundle: 0.0,
            },
            recalc: Summary {
                count: 1,
                min: 1.0,
                p50: 1.0,
                mean: 1.0,
                p95: 1.0,
                max: 1.0,
            },
            builds: 1,
            pass_ms: 1.0,
            sweep: SweepResult {
                build_id: "heavy".to_owned(),
                full: SweepTiming {
                    nodes: 50,
                    total_ms: 200.0,
                },
                hover: SweepTiming {
                    nodes: 50,
                    total_ms: 100.0,
                },
            },
            node_power: NodePowerBench {
                builds: 0,
                candidates: None,
                slowest: None,
                cold: None,
                warm: None,
                cached: None,
                switched: None,
                skipped: Vec::new(),
            },
            interactive: InteractiveBench {
                build_id: "heavy".to_owned(),
                heatmap: workload,
                anoint: workload,
                timeless: Some(TimelessBench {
                    socket: 26725,
                    searches: vec![SeedBench {
                        jewel: "Lethal Pride",
                        mod_id: "test_mod",
                        matches: 1,
                        cold: Workload {
                            count: 8001,
                            mean_ms: 1000.0,
                        },
                        warm: Workload {
                            count: 8001,
                            mean_ms: 500.0,
                        },
                    }],
                }),
            },
            skipped: Vec::new(),
        };
        let hover = sweep_table(&game, "PoE 1", "Desktop hover sweep", |sweep| &sweep.hover);
        assert!(hover.contains("| PoE 1 | heavy | 50 | 100.00 | 2.00 |"));
        let report = interactive_tables(&game, "PoE 1");
        for row in [
            "| PoE 1 | Node power heatmap | heavy | 256 | 128.00 | 0.5000 |",
            "| PoE 1 | Anoint finder | heavy | 256 | 128.00 | 0.5000 |",
            "| PoE 1 | Lethal Pride cold | 26725 | `test_mod` | 8001 | 1 | 1000.00 | 8001 |",
            "| PoE 1 | Lethal Pride warm | 26725 | `test_mod` | 8001 | 1 | 500.00 | 16002 |",
        ] {
            assert!(report.contains(row));
        }
    }
}
