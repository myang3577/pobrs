//! Markdown report of the benchmark.

use std::fmt::Write as _;

use pob_app::node_power_workers;

use super::node_power::{NodePowerBench, next_stat};
use super::summary::{Summary, format_ms, ms_per_item, per_second, summary_row};
use super::sweep::{SweepResult, SweepTiming};
use super::{BenchOptions, GameBench};

fn game_label(game: pob_core::Game) -> &'static str {
    match game {
        pob_core::Game::Poe1 => "PoE 1",
        pob_core::Game::Poe2 => "PoE 2",
    }
}

/// Renders the report of all measured games.
pub(super) fn render_markdown(options: &BenchOptions, games: &[GameBench]) -> String {
    let mut out = format!(
        "# pobrs benchmark\n\nIterations: {} (after 1 warmup pass). Sweep nodes: up to {}. \
         Synthetic builds: {}.\n",
        options.iterations,
        options.sweep_nodes,
        if options.include_synthetic {
            "included"
        } else {
            "excluded"
        },
    );
    out.push_str(&load_table(games));
    out.push_str(&recalc_table(games));
    out.push_str(&batch_table(games));
    out.push_str(&sweep_table(games, "Passive node preview sweep", |sweep| {
        &sweep.full
    }));
    out.push_str(&sweep_table(games, "Desktop hover sweep", |sweep| {
        &sweep.hover
    }));
    if options.interactive {
        out.push_str(&interactive_tables(games));
    }
    if options.node_power {
        out.push_str(&node_power_tables(options, games));
    }
    out.push_str(&skipped_list(games));
    out
}

fn load_table(games: &[GameBench]) -> String {
    let mut out = String::from(
        "\n## Cold data load (ms)\n\n\
         | Game | Game data | Passive tree | Constants | Whole bundle |\n|---|---:|---:|---:|---:|\n",
    );
    for g in games {
        let constants = g.load.constants.map_or_else(|| "-".to_owned(), format_ms);
        let _ = writeln!(
            out,
            "| {} | {} | {} | {constants} | {} |",
            game_label(g.game),
            format_ms(g.load.game_data),
            format_ms(g.load.tree),
            format_ms(g.load.bundle),
        );
    }
    out
}

fn recalc_table(games: &[GameBench]) -> String {
    let mut out = String::from(
        "\n## Single-build full recalculation (ms)\n\n\
         | Game | Samples | Min | p50 | Mean | p95 | Max |\n|---|---:|---:|---:|---:|---:|---:|\n",
    );
    for g in games {
        match &g.recalc {
            Some(summary) => {
                let _ = writeln!(out, "{}", summary_row(game_label(g.game), summary, 2));
            }
            None => {
                let _ = writeln!(out, "| {} | 0 | - | - | - | - | - |", game_label(g.game));
            }
        }
    }
    out
}

fn batch_table(games: &[GameBench]) -> String {
    let mut out = String::from(
        "\n## Batch throughput\n\n\
         | Game | Builds | Total ms | Builds/sec |\n|---|---:|---:|---:|\n",
    );
    for g in games {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:.1} |",
            game_label(g.game),
            g.builds,
            format_ms(g.pass_ms),
            per_second(g.builds, g.pass_ms),
        );
    }
    let builds: usize = games.iter().map(|g| g.builds).sum();
    let total: f64 = games.iter().map(|g| g.pass_ms).sum();
    let _ = writeln!(
        out,
        "| All | {builds} | {} | {:.1} |",
        format_ms(total),
        per_second(builds, total),
    );
    out
}

fn sweep_table(
    games: &[GameBench],
    heading: &str,
    timing: fn(&SweepResult) -> &SweepTiming,
) -> String {
    let mut out = format!(
        "\n## {heading}\n\n\
         | Game | Build | Nodes | Total ms | ms/node |\n|---|---|---:|---:|---:|\n",
    );
    for g in games {
        match &g.sweep {
            Some(sweep) => {
                let timing = timing(sweep);
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    game_label(g.game),
                    sweep.build_id,
                    timing.nodes,
                    format_ms(timing.total_ms),
                    format_ms(ms_per_item(timing.nodes, timing.total_ms)),
                );
            }
            None => {
                let _ = writeln!(out, "| {} | - | 0 | - | - |", game_label(g.game));
            }
        }
    }
    out
}

fn interactive_tables(games: &[GameBench]) -> String {
    let mut out = String::from(
        "\n## Interactive workloads\n\n\
         CombinedDps, weapon set 0. Mean wall time includes snapshot, batch and cache update.\n\n\
         | Game | Workload | Build | Candidates | Mean ms | ms/candidate |\n\
         |---|---|---|---:|---:|---:|\n",
    );
    for (label, bench) in games.iter().filter_map(|g| {
        g.interactive
            .as_ref()
            .map(|bench| (game_label(g.game), bench))
    }) {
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
    }
    out.push_str(&timeless_table(games));
    out
}

fn timeless_table(games: &[GameBench]) -> String {
    let mut out = String::new();
    for bench in games.iter().filter_map(|g| g.interactive.as_ref()) {
        let Some(timeless) = &bench.timeless else {
            continue;
        };
        let _ = write!(
            out,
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
    }
    out
}

fn node_power_tables(options: &BenchOptions, games: &[GameBench]) -> String {
    let parallelism = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = node_power_workers();
    let mut out = format!(
        "\n## Node power heatmap (ms)\n\nStat: {:?}. Stat switch: {:?}. Hardware parallelism: \
         {parallelism}. Node power workers: {workers}. Weapon set 0 of each real build.\n\n\
         | Game | Builds | Candidates | Slowest build | Slowest uncached |\n\
         |---|---:|---:|---|---:|\n",
        options.power_stat,
        next_stat(options.power_stat),
    );
    let benches = || {
        games
            .iter()
            .filter_map(|g| Some((game_label(g.game), g.node_power.as_ref()?)))
    };
    for (label, bench) in benches() {
        let candidates = bench
            .candidates
            .map_or_else(|| "-".to_owned(), |(min, max)| format!("{min}-{max}"));
        let (slowest, slowest_ms) = bench.slowest.as_ref().map_or_else(
            || ("-".to_owned(), "-".to_owned()),
            |(id, ms)| (format!("`{id}`"), format_ms(*ms)),
        );
        let _ = writeln!(
            out,
            "| {label} | {} | {candidates} | {slowest} | {slowest_ms} |",
            bench.builds
        );
    }
    out.push_str(
        "\n| Game and pass | Samples | Min | p50 | Mean | p95 | Max |\n\
         |---|---:|---:|---:|---:|---:|---:|\n",
    );
    for (label, bench) in benches() {
        out.push_str(&node_power_rows(label, bench));
    }
    out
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

fn skipped_list(games: &[GameBench]) -> String {
    let mut out = String::new();
    for g in games {
        let power_skipped = g
            .node_power
            .as_ref()
            .map_or(&[][..], |bench| &bench.skipped);
        if !g.skipped.is_empty() {
            let _ = write!(out, "\n## Skipped {} builds\n\n", game_label(g.game));
            for (id, message) in &g.skipped {
                let _ = writeln!(out, "- `{id}`: {message}");
            }
        }
        if !power_skipped.is_empty() {
            let _ = write!(
                out,
                "\n## Skipped {} node power builds\n\n",
                game_label(g.game)
            );
            for (id, message) in power_skipped {
                let _ = writeln!(out, "- `{id}`: {message}");
            }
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
        let games = [GameBench {
            game: Game::Poe1,
            load: LoadTimes {
                game_data: 0.0,
                tree: 0.0,
                constants: None,
                bundle: 0.0,
            },
            recalc: None,
            builds: 1,
            pass_ms: 1.0,
            sweep: Some(SweepResult {
                build_id: "heavy".to_owned(),
                full: SweepTiming {
                    nodes: 50,
                    total_ms: 200.0,
                },
                hover: SweepTiming {
                    nodes: 50,
                    total_ms: 100.0,
                },
            }),
            node_power: None,
            interactive: Some(InteractiveBench {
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
            }),
            skipped: Vec::new(),
        }];
        let hover = sweep_table(&games, "Desktop hover sweep", |sweep| &sweep.hover);
        assert!(hover.contains("| PoE 1 | heavy | 50 | 100.00 | 2.00 |"));
        let report = interactive_tables(&games);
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
