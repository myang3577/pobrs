//! Upstream source drift check for `data-src/` files.
//!
//! Compares every upstream source blob SHA recorded in `data-src/sources.toml` against
//! `git rev-parse <pin>:<path>` (via `git cat-file --batch-check`) in the pinned upstream
//! checkout, and checks that every file in `data-src/<game>/` is covered by the manifest.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use pob_core::Game;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::extract::cli::read_pins;
use crate::extract::pins::game_pin;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcesManifest {
    poe1: Vec<SourceEntry>,
    poe2: Vec<SourceEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceEntry {
    file: String,
    sources: Vec<UpstreamBlob>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpstreamBlob {
    path: String,
    sha: String,
}

#[derive(Debug, PartialEq, Eq)]
struct DriftItem {
    target: String,
    upstream_path: String,
    recorded_sha: String,
    current_sha: String,
}

/// Checks `data-src/sources.toml` for `game` against the pinned upstream checkout at
/// `upstream_repo`, returning `(summary_json, Option<failure_message>)`.
///
/// # Errors
///
/// Returns an error if reading pins, reading `sources.toml`, scanning `data-src/<game>/`, or
/// running `git` fails.
pub(in crate::extract) fn check_sources(
    game: Game,
    pins_path: &str,
    data_src_dir: &Path,
    upstream_repo: &Path,
) -> Result<(Value, Option<String>), String> {
    let pins = read_pins(pins_path)?;
    let pin = game_pin(&pins, game)?;
    let manifest_path = data_src_dir.join("sources.toml");
    let text = fs::read_to_string(&manifest_path)
        .map_err(|err| format!("failed to read {}: {err}", manifest_path.display()))?;
    let manifest: SourcesManifest = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", manifest_path.display()))?;
    let entries = match game {
        Game::Poe1 => &manifest.poe1,
        Game::Poe2 => &manifest.poe2,
    };

    let game_dir = data_src_dir.join(game.as_str());
    let mut issues = validate_entries(game, &game_dir, entries)?;
    let resolved = resolve_upstream_blobs(upstream_repo, &pin.commit, entries)?;
    let mut drifts = Vec::new();
    let mut source_count = 0usize;
    for entry in entries {
        for source in &entry.sources {
            source_count += 1;
            let current = resolved.get(&source.path).map_or("missing", String::as_str);
            if current != source.sha {
                drifts.push(DriftItem {
                    target: format!("data-src/{}/{}", game.as_str(), entry.file),
                    upstream_path: source.path.clone(),
                    recorded_sha: source.sha.clone(),
                    current_sha: current.to_owned(),
                });
            }
        }
    }

    let summary = json!({
        "game": game,
        "table": "data_src_sources",
        "entry_count": entries.len(),
        "source_count": source_count,
        "drift_count": drifts.len(),
        "coverage_issue_count": issues.len(),
    });
    if drifts.is_empty() && issues.is_empty() {
        return Ok((summary, None));
    }

    let mut msg = format!(
        "data-src source drift check failed for {game} (drifts={}, coverage_issues={}):\n",
        drifts.len(),
        issues.len()
    );
    for issue in issues.drain(..) {
        let _ = writeln!(msg, "  - {issue}");
    }
    for drift in &drifts {
        let _ = writeln!(
            msg,
            "  - port {} <- {} (recorded {}, pin {} has {})",
            drift.target, drift.upstream_path, drift.recorded_sha, pin.commit, drift.current_sha
        );
    }
    Ok((summary, Some(msg)))
}

fn validate_entries(
    game: Game,
    game_dir: &Path,
    entries: &[SourceEntry],
) -> Result<Vec<String>, String> {
    let mut issues = Vec::new();
    let mut seen_files = BTreeSet::new();
    let mut exact_targets = BTreeSet::new();
    let mut dir_prefixes = Vec::new();

    for entry in entries {
        validate_entry(
            game,
            game_dir,
            entry,
            &mut seen_files,
            &mut exact_targets,
            &mut dir_prefixes,
            &mut issues,
        );
    }

    let mut disk_files = Vec::new();
    collect_files(game_dir, game_dir, &mut disk_files)?;
    for rel in disk_files {
        let covered = exact_targets.contains(rel.as_str())
            || dir_prefixes.iter().any(|prefix| rel.starts_with(prefix));
        if !covered {
            issues.push(format!(
                "uncovered file data-src/{}/{rel} (missing from data-src/sources.toml)",
                game.as_str()
            ));
        }
    }
    Ok(issues)
}

fn validate_entry<'a>(
    game: Game,
    game_dir: &Path,
    entry: &'a SourceEntry,
    seen_files: &mut BTreeSet<&'a str>,
    exact_targets: &mut BTreeSet<&'a str>,
    dir_prefixes: &mut Vec<&'a str>,
    issues: &mut Vec<String>,
) {
    let label = format!("data-src/{}/{}", game.as_str(), entry.file);
    if !seen_files.insert(entry.file.as_str()) {
        issues.push(format!("duplicate sources.toml entry for {label}"));
    }
    if entry.sources.is_empty() {
        issues.push(format!("{label} has no upstream sources"));
    }
    for source in &entry.sources {
        if !is_sha1_hex(&source.sha) {
            issues.push(format!(
                "invalid blob SHA '{}' for {label} ({})",
                source.sha, source.path
            ));
        }
    }
    let target_path = game_dir.join(entry.file.trim_end_matches('/'));
    if entry.file.ends_with('/') {
        if !target_path.is_dir() {
            issues.push(format!("directory entry {label} does not exist"));
        }
        dir_prefixes.push(entry.file.as_str());
    } else {
        if !target_path.is_file() {
            issues.push(format!("file entry {label} does not exist"));
        }
        exact_targets.insert(entry.file.as_str());
    }
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .map_err(|err| format!("failed to read {}: {err}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| format!("failed to list {}: {err}", dir.display()))?
        .into_iter()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_files(root, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|err| format!("strip_prefix failed for {}: {err}", path.display()))?;
            let rel_str = rel
                .to_str()
                .ok_or_else(|| format!("non-UTF-8 path {}", path.display()))?
                .replace('\\', "/");
            out.push(rel_str);
        }
    }
    Ok(())
}

fn is_sha1_hex(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn resolve_upstream_blobs(
    upstream_repo: &Path,
    commit: &str,
    entries: &[SourceEntry],
) -> Result<BTreeMap<String, String>, String> {
    let unique_paths: Vec<String> = entries
        .iter()
        .flat_map(|entry| entry.sources.iter().map(|src| src.path.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if unique_paths.is_empty() {
        return Ok(BTreeMap::new());
    }

    let mut child = Command::new("git")
        .arg("-C")
        .arg(upstream_repo)
        .args(["cat-file", "--batch-check=%(objectname) %(objecttype)"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("failed to spawn git in {}: {err}", upstream_repo.display()))?;

    if let Some(mut stdin) = child.stdin.take() {
        for path in &unique_paths {
            writeln!(stdin, "{commit}:{path}")
                .map_err(|err| format!("failed to write git cat-file input: {err}"))?;
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("failed to wait for git cat-file: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "git cat-file failed in {}: {}",
            upstream_repo.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8(output.stdout)
        .map_err(|err| format!("non-UTF-8 output from git cat-file: {err}"))?;
    let lines: Vec<&str> = stdout.lines().collect();
    if lines.len() != unique_paths.len() {
        return Err(format!(
            "git cat-file returned {} lines for {} paths",
            lines.len(),
            unique_paths.len()
        ));
    }

    let mut resolved = BTreeMap::new();
    for (path, line) in unique_paths.into_iter().zip(lines) {
        if let Some((sha, kind)) = line.split_once(' ')
            && kind == "blob"
        {
            resolved.insert(path, sha.to_owned());
        } else {
            resolved.insert(path, format!("missing ({line})"));
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use pob_fixtures::DesktopFixture;

    use super::*;

    fn git(repo: &Path, args: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()?;
        if !out.status.success() {
            return Err(format!(
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            )
            .into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn init_repo(repo: &Path) -> Result<(String, String), Box<dyn std::error::Error>> {
        fs::create_dir_all(repo.join("src/Data"))?;
        git(repo, &["init", "--quiet"])?;
        git(repo, &["config", "user.email", "test@example.com"])?;
        git(repo, &["config", "user.name", "Test"])?;
        fs::write(repo.join("src/Data/Global.lua"), "return { a = 1 }\n")?;
        git(repo, &["add", "."])?;
        git(repo, &["commit", "--quiet", "-m", "init"])?;
        let commit = git(repo, &["rev-parse", "HEAD"])?;
        let blob = git(
            repo,
            &["rev-parse", &format!("{commit}:src/Data/Global.lua")],
        )?;
        Ok((commit, blob))
    }

    #[test]
    fn clean_manifest_passes_and_detects_drift_and_coverage_issues()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = DesktopFixture::new("source_drift")?;
        let root = fixture.root();
        let repo = root.join("upstream");
        let (commit, blob) = init_repo(&repo)?;

        let data_src = root.join("data-src");
        fs::create_dir_all(data_src.join("poe1/config_options"))?;
        fs::write(data_src.join("poe1/global.toml"), "flag = 1\n")?;
        fs::write(data_src.join("poe1/config_options/01.json"), "{}\n")?;
        fs::create_dir_all(data_src.join("poe2"))?;

        let pins = root.join("pins.toml");
        fs::write(&pins, format!("[poe1]\ncommit = \"{commit}\"\n"))?;
        let pins_str = pins.to_str().ok_or("non-utf8 path")?;

        let write_manifest = |sha: &str, include_dir: bool| -> std::io::Result<()> {
            let mut body = format!(
                "poe2 = []\n\n[[poe1]]\nfile = \"global.toml\"\nsources = [{{ path = \"src/Data/Global.lua\", sha = \"{sha}\" }}]\n"
            );
            if include_dir {
                let _ = write!(
                    body,
                    "\n[[poe1]]\nfile = \"config_options/\"\nsources = [{{ path = \"src/Data/Global.lua\", sha = \"{sha}\" }}]\n"
                );
            }
            fs::write(data_src.join("sources.toml"), body)
        };

        // Clean match passes.
        write_manifest(&blob, true)?;
        let (summary, failure) = check_sources(Game::Poe1, pins_str, &data_src, &repo)?;
        assert!(failure.is_none(), "{failure:?}");
        assert_eq!(summary["drift_count"], 0);
        assert_eq!(summary["coverage_issue_count"], 0);

        // Uncovered file fails coverage check.
        write_manifest(&blob, false)?;
        let (_, failure) = check_sources(Game::Poe1, pins_str, &data_src, &repo)?;
        let msg = failure.ok_or("expected coverage failure")?;
        assert!(
            msg.contains("data-src/poe1/config_options/01.json"),
            "{msg}"
        );

        // Upstream commit changes the blob -> drift failure names the data-src file to port.
        fs::write(repo.join("src/Data/Global.lua"), "return { a = 2 }\n")?;
        git(&repo, &["add", "."])?;
        git(&repo, &["commit", "--quiet", "-m", "update"])?;
        let commit2 = git(&repo, &["rev-parse", "HEAD"])?;
        fs::write(&pins, format!("[poe1]\ncommit = \"{commit2}\"\n"))?;
        write_manifest(&blob, true)?;

        let (summary, failure) = check_sources(Game::Poe1, pins_str, &data_src, &repo)?;
        assert_eq!(summary["drift_count"], 2);
        let msg = failure.ok_or("expected drift failure")?;
        assert!(msg.contains("port data-src/poe1/global.toml"), "{msg}");
        assert!(msg.contains("src/Data/Global.lua"), "{msg}");
        Ok(())
    }
}
