//! Argument handling of the `pob-parity` binary.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use pob_app::PowerStat;
use pob_core::Game;

use crate::bench::{BenchOptions, run_bench};
use crate::synthetic;
use crate::verify::{DiffOptions, VerifyOptions, diff_build, render_markdown, verify_corpus};
use crate::{GoldenSnapshot, ParityTolerance, build_scorecard, compare_snapshot, supports_game};

const USAGE: &str = "usage: pob-parity [self-check <golden.json> | generate-synthetic --out <dir> \
    | verify --corpus <dir> \
    --data <dir> [--game poe1|poe2|all] [--include-synthetic] [--json <file>] \
    [--markdown <file>] [--fail-under <percent>] \
    | diff --corpus <dir> --data <dir> --build <build_id> [--game poe1|poe2] [--filter <substring>] [--synthetic] \
    | bench --corpus <dir> --data <dir> [--game poe1|poe2|all] [--iterations <N>] [--sweep-nodes <M>] \
    [--include-synthetic] [--interactive] [--node-power] \
    [--power-stat dps|combined_dps|full_dps|life|es|ehp]]";

/// Text to print and whether the command succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOutcome {
    /// Text for standard output.
    pub text: String,
    /// `false` when the process must exit with a failure code.
    pub success: bool,
}

impl CliOutcome {
    fn ok(text: String) -> Self {
        Self {
            text,
            success: true,
        }
    }
}

/// Runs the command line.
///
/// # Errors
///
/// Returns a message for invalid arguments and unreadable inputs or outputs.
pub fn run(args: &[OsString]) -> Result<CliOutcome, String> {
    match args {
        [] => {
            let poe1 = supports_game(Game::Poe1);
            let poe2 = supports_game(Game::Poe2);
            Ok(CliOutcome::ok(format!(
                "pob-parity ready (poe1={poe1}, poe2={poe2})"
            )))
        }
        [cmd, path] if cmd == "self-check" => run_self_check(Path::new(path)).map(CliOutcome::ok),
        [cmd, rest @ ..] if cmd == "verify" => run_verify(rest),
        [cmd, rest @ ..] if cmd == "diff" => run_diff(rest),
        [cmd, rest @ ..] if cmd == "bench" => run_bench_command(rest),
        [cmd, flag, dir] if cmd == "generate-synthetic" && flag == "--out" => {
            run_generate_synthetic(Path::new(dir)).map(CliOutcome::ok)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn run_generate_synthetic(out: &Path) -> Result<String, String> {
    let written = synthetic::write_all(out)?;
    Ok(format!(
        "wrote {} synthetic builds to {}",
        written.len(),
        out.display()
    ))
}

fn run_self_check(path: &Path) -> Result<String, String> {
    let golden = GoldenSnapshot::from_path(path)?;
    let report = compare_snapshot(&golden, &golden.output, ParityTolerance::default());
    let scorecard = build_scorecard(vec![report]);
    serde_json::to_string_pretty(&scorecard)
        .map_err(|err| format!("failed to serialize scorecard: {err}"))
}

/// Parsed arguments of `verify`.
struct VerifyArgs {
    options: VerifyOptions,
    json: Option<PathBuf>,
    markdown: Option<PathBuf>,
    fail_under: Option<f64>,
}

/// Returns the value that follows `flag`.
fn next_value<'a>(
    iter: &mut std::slice::Iter<'a, OsString>,
    flag: &OsString,
) -> Result<&'a OsString, String> {
    iter.next()
        .ok_or_else(|| format!("missing value for {}\n{USAGE}", flag.to_string_lossy()))
}

/// The error of a flag that the command does not know.
fn unknown_argument(flag: &str) -> String {
    format!("unknown argument {flag}\n{USAGE}")
}

/// Walks the flags of a command. `--corpus` and `--data` go in their variables. A flag in
/// `switches` takes no value and sets its boolean. `on_flag` gets every other flag and its value.
fn parse_flags(
    args: &[OsString],
    switches: &mut [(&str, &mut bool)],
    paths: (&mut Option<PathBuf>, &mut Option<PathBuf>),
    mut on_flag: impl FnMut(&str, &OsString) -> Result<(), String>,
) -> Result<(), String> {
    let (corpus, data) = paths;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let name = flag.to_string_lossy();
        if let Some((_, state)) = switches.iter_mut().find(|(known, _)| *known == name) {
            **state = true;
            continue;
        }
        let value = next_value(&mut iter, flag)?;
        match &*name {
            "--corpus" => *corpus = Some(PathBuf::from(value)),
            "--data" => *data = Some(PathBuf::from(value)),
            _ => on_flag(&name, value)?,
        }
    }
    Ok(())
}

fn parse_games(value: &str) -> Result<Vec<Game>, String> {
    if value == "all" {
        return Ok(vec![Game::Poe1, Game::Poe2]);
    }
    value
        .parse::<Game>()
        .map(|game| vec![game])
        .map_err(|err| err.to_string())
}

fn parse_fail_under(text: &str) -> Result<f64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("invalid --fail-under value '{text}'"))?;
    if !value.is_finite() || !(0.0..=100.0).contains(&value) {
        return Err(format!(
            "invalid --fail-under value '{text}': expected a finite number in 0..=100"
        ));
    }
    Ok(value)
}

fn parse_verify_args(args: &[OsString]) -> Result<VerifyArgs, String> {
    let (mut corpus, mut data) = (None, None);
    let mut games = vec![Game::Poe1, Game::Poe2];
    let mut include_synthetic = false;
    let (mut json, mut markdown, mut fail_under) = (None, None, None);
    parse_flags(
        args,
        &mut [("--include-synthetic", &mut include_synthetic)],
        (&mut corpus, &mut data),
        |flag, value| {
            match flag {
                "--json" => json = Some(PathBuf::from(value)),
                "--markdown" => markdown = Some(PathBuf::from(value)),
                "--game" => games = parse_games(&value.to_string_lossy())?,
                "--fail-under" => fail_under = Some(parse_fail_under(&value.to_string_lossy())?),
                _ => return Err(unknown_argument(flag)),
            }
            Ok(())
        },
    )?;
    let options = VerifyOptions {
        corpus: corpus.ok_or_else(|| format!("missing --corpus\n{USAGE}"))?,
        data: data.ok_or_else(|| format!("missing --data\n{USAGE}"))?,
        games,
        include_synthetic,
        tolerance: ParityTolerance::default(),
    };
    Ok(VerifyArgs {
        options,
        json,
        markdown,
        fail_under,
    })
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn run_verify(args: &[OsString]) -> Result<CliOutcome, String> {
    let args = parse_verify_args(args)?;
    let report = verify_corpus(&args.options)?;
    let markdown = render_markdown(&report);
    if let Some(path) = &args.json {
        let json = serde_json::to_string_pretty(&report)
            .map_err(|err| format!("failed to serialize report: {err}"))?;
        write_file(path, &format!("{json}\n"))?;
    }
    if let Some(path) = &args.markdown {
        write_file(path, &markdown)?;
    }
    let coverage = report.mean_coverage_percent();
    let meets_threshold = args.fail_under.is_none_or(|min| coverage >= min);
    Ok(CliOutcome {
        text: markdown,
        success: report.is_clean() && meets_threshold,
    })
}

fn parse_diff_args(args: &[OsString]) -> Result<DiffOptions, String> {
    let (mut corpus, mut data, mut build_id, mut filter, mut game) = (None, None, None, None, None);
    let mut synthetic = false;
    parse_flags(
        args,
        &mut [("--synthetic", &mut synthetic)],
        (&mut corpus, &mut data),
        |flag, value| {
            let text = value.to_string_lossy().into_owned();
            match flag {
                "--build" => build_id = Some(text),
                "--filter" => filter = Some(text),
                "--game" => game = Some(text.parse::<Game>().map_err(|err| err.to_string())?),
                _ => return Err(unknown_argument(flag)),
            }
            Ok(())
        },
    )?;
    Ok(DiffOptions {
        corpus: corpus.ok_or_else(|| format!("missing --corpus\n{USAGE}"))?,
        data: data.ok_or_else(|| format!("missing --data\n{USAGE}"))?,
        build_id: build_id.ok_or_else(|| format!("missing --build\n{USAGE}"))?,
        filter,
        game,
        synthetic,
    })
}

fn run_diff(args: &[OsString]) -> Result<CliOutcome, String> {
    diff_build(&parse_diff_args(args)?).map(CliOutcome::ok)
}

/// Default number of measured passes of `bench`.
const DEFAULT_ITERATIONS: usize = 5;
/// Default number of nodes of the `bench` preview sweep.
const DEFAULT_SWEEP_NODES: usize = 100;

fn parse_count(flag: &str, text: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("invalid {flag} value '{text}': expected a whole number"))
}

fn parse_power_stat(text: &str) -> Result<PowerStat, String> {
    match text {
        "dps" => Ok(PowerStat::Dps),
        "combined_dps" => Ok(PowerStat::CombinedDps),
        "full_dps" => Ok(PowerStat::FullDps),
        "life" => Ok(PowerStat::Life),
        "es" => Ok(PowerStat::Es),
        "ehp" => Ok(PowerStat::Ehp),
        "physical_max_hit" => Ok(PowerStat::PhysicalMaxHit),
        "lightning_max_hit" => Ok(PowerStat::LightningMaxHit),
        "cold_max_hit" => Ok(PowerStat::ColdMaxHit),
        "fire_max_hit" => Ok(PowerStat::FireMaxHit),
        "chaos_max_hit" => Ok(PowerStat::ChaosMaxHit),
        _ => Err(format!(
            "invalid --power-stat value '{text}': expected dps, combined_dps, full_dps, life, \
             es, ehp, or a <type>_max_hit"
        )),
    }
}

fn parse_bench_args(args: &[OsString]) -> Result<BenchOptions, String> {
    let (mut corpus, mut data) = (None, None);
    let mut games = vec![Game::Poe1, Game::Poe2];
    let mut iterations = DEFAULT_ITERATIONS;
    let mut sweep_nodes = DEFAULT_SWEEP_NODES;
    let (mut include_synthetic, mut node_power) = (false, false);
    let mut interactive = false;
    let mut power_stat = PowerStat::Dps;
    parse_flags(
        args,
        &mut [
            ("--include-synthetic", &mut include_synthetic),
            ("--node-power", &mut node_power),
            ("--interactive", &mut interactive),
        ],
        (&mut corpus, &mut data),
        |flag, value| {
            let text = value.to_string_lossy();
            match flag {
                "--game" => games = parse_games(&text)?,
                "--iterations" => iterations = parse_count(flag, &text)?,
                "--sweep-nodes" => sweep_nodes = parse_count(flag, &text)?,
                "--power-stat" => power_stat = parse_power_stat(&text)?,
                _ => return Err(unknown_argument(flag)),
            }
            Ok(())
        },
    )?;
    if iterations == 0 {
        return Err("invalid --iterations value '0': expected at least 1".to_owned());
    }
    Ok(BenchOptions {
        corpus: corpus.ok_or_else(|| format!("missing --corpus\n{USAGE}"))?,
        data: data.ok_or_else(|| format!("missing --data\n{USAGE}"))?,
        games,
        iterations,
        sweep_nodes,
        include_synthetic,
        node_power,
        interactive,
        power_stat,
    })
}

fn run_bench_command(args: &[OsString]) -> Result<CliOutcome, String> {
    run_bench(&parse_bench_args(args)?).map(CliOutcome::ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn bench_args_default_to_five_iterations_and_a_hundred_nodes() -> Result<(), String> {
        let options = parse_bench_args(&args(&["--corpus", "c", "--data", "d"]))?;
        assert_eq!(options.iterations, 5);
        assert_eq!(options.sweep_nodes, 100);
        assert_eq!(options.games, [Game::Poe1, Game::Poe2]);
        assert!(!options.include_synthetic);
        assert!(!options.node_power);
        assert!(!options.interactive);
        assert_eq!(options.power_stat, PowerStat::Dps);
        Ok(())
    }

    #[test]
    fn bench_args_read_every_flag() -> Result<(), String> {
        let options = parse_bench_args(&args(&[
            "--corpus",
            "c",
            "--data",
            "d",
            "--game",
            "poe2",
            "--iterations",
            "3",
            "--sweep-nodes",
            "0",
            "--include-synthetic",
            "--node-power",
            "--interactive",
            "--power-stat",
            "ehp",
        ]))?;
        assert_eq!(options.games, [Game::Poe2]);
        assert_eq!(options.iterations, 3);
        assert_eq!(options.sweep_nodes, 0);
        assert!(options.include_synthetic);
        assert!(options.node_power);
        assert!(options.interactive);
        assert_eq!(options.power_stat, PowerStat::Ehp);
        Ok(())
    }

    #[test]
    fn bench_args_read_every_power_stat() -> Result<(), String> {
        for (text, stat) in [
            ("dps", PowerStat::Dps),
            ("combined_dps", PowerStat::CombinedDps),
            ("full_dps", PowerStat::FullDps),
            ("life", PowerStat::Life),
            ("es", PowerStat::Es),
            ("ehp", PowerStat::Ehp),
            ("fire_max_hit", PowerStat::FireMaxHit),
        ] {
            let options = parse_bench_args(&args(&[
                "--corpus",
                "c",
                "--data",
                "d",
                "--power-stat",
                text,
            ]))?;
            assert_eq!(options.power_stat, stat);
        }
        Ok(())
    }

    #[test]
    fn bench_args_reject_bad_input() {
        let base = ["--corpus", "c", "--data", "d"];
        let with = |extra: &[&str]| parse_bench_args(&args(&[&base[..], extra].concat()));
        assert!(with(&["--iterations", "0"]).is_err());
        assert!(with(&["--iterations", "many"]).is_err());
        assert!(with(&["--sweep-nodes", "-1"]).is_err());
        assert!(with(&["--bogus", "1"]).is_err());
        assert!(with(&["--power-stat", "mana"]).is_err());
        assert!(with(&["--power-stat", "DPS"]).is_err());
        assert!(with(&["--power-stat"]).is_err());
        assert!(parse_bench_args(&args(&["--corpus", "c"])).is_err());
    }
}
