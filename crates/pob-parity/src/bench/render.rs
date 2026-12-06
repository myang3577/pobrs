//! Markdown report of the benchmark.

use std::fmt::Write as _;

use pob_app::node_power_workers;

use super::node_power::{NodePowerBench, next_stat};
use super::summary::{Summary, format_ms, ms_per_item, per_second, summary_row};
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
    out.push_str(&sweep_table(games));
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

fn sweep_table(games: &[GameBench]) -> String {
    let mut out = String::from(
        "\n## Passive node preview sweep\n\n\
         | Game | Build | Nodes | Total ms | ms/node |\n|---|---|---:|---:|---:|\n",
    );
    for g in games {
        match &g.sweep {
            Some(sweep) => {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} |",
                    game_label(g.game),
                    sweep.build_id,
                    sweep.nodes,
                    format_ms(sweep.total_ms),
                    format_ms(ms_per_item(sweep.nodes, sweep.total_ms)),
                );
            }
            None => {
                let _ = writeln!(out, "| {} | - | 0 | - | - |", game_label(g.game));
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
