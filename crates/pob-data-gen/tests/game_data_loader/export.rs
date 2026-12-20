//! Publication of a bundle by the export script.

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use pob_core::Game;
use pob_fixtures::{DesktopFixture, item_base};
use serde_json::json;

fn write_executable(path: &Path, script: &str) -> std::io::Result<()> {
    fs::write(path, script)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

fn write_fake_tools(tools: &Path, release: &Path) -> std::io::Result<()> {
    // Replace Docker and the upstream checkout. Run the real extraction and bundle validation.
    write_executable(
        &tools.join("git"),
        "#!/bin/bash\ncase \"$3\" in rev-parse) echo test;; status) :;; *) exit 1;; esac\n",
    )?;
    write_executable(
        &tools.join("docker"),
        r#"#!/bin/bash
set -euo pipefail
[[ "$1" == image ]] && exit 0
for arg; do
  case "$arg" in
    *:/out:rw) stage="${arg%:/out:rw}";;
    GAME_DATA_OUT=/out/*) bundle="${arg##*/}";;
  esac
done
if [[ -n "${bundle:-}" ]]; then
  cp "$EXPORT_TEST_UPSTREAM" "$stage/$bundle"
fi
"#,
    )?;
    write_executable(
        &release.join("pob-data-gen"),
        r#"#!/bin/bash
case "$1" in
  merge-runes|merge-uniques) exit 0;;
  prepare-extracted-*|merge-minions|merge-boss-skills|merge-extracted-tables) exec "$EXPORT_TEST_BIN" "$@";;
  *) exit 1;;
esac
"#,
    )
}

#[test]
fn publishes_only_after_extraction_and_validation_succeed() -> Result<(), Box<dyn std::error::Error>>
{
    let fixture = DesktopFixture::new("export_bundle")?;
    let root = fixture.root();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/data-gen");
    let tools = root.join("tools/data-gen");
    let release = root.join("target/release");
    let out = root.join("data");
    let pins = root.join("docs/upstream-pins.toml");
    let poe2_src = root.join("data-src/poe2");
    for dir in [&tools, &release, &out, &root.join("docs"), &poe2_src] {
        fs::create_dir_all(dir)?;
    }
    fs::write(poe2_src.join("boss_skills.json"), "{}")?;
    for name in ["export_game_data.sh", "pins.sh"] {
        fs::copy(source.join(name), tools.join(name))?;
    }
    write_fake_tools(&tools, &release)?;

    let bundle = |base| {
        pob_fixtures::complete_game_data(json!({
            "game": Game::Poe2, "upstream_commit": "test", "gems": [], "skills": [],
            "bases": [item_base(base, "Boots", &["boots"])],
        }))
    };
    let bundle_path = out.join("game-data-poe2.json");
    let previous = bundle("Previous Boots").to_string();
    let mut expected = bundle("Upstream Boots");
    let upstream = expected.to_string();
    expected["boss_skills"] = json!({});
    let upstream_path = root.join("upstream.json");
    fs::write(&bundle_path, &previous)?;
    fs::write(&upstream_path, &upstream)?;
    // The prerequisite of the script: export_constants.sh writes it first.
    fs::write(out.join("constants-poe2.json"), "{}")?;

    let path = env::join_paths(
        std::iter::once(tools.clone())
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )?;
    let export = || {
        Command::new("bash")
            .arg(tools.join("export_game_data.sh"))
            .arg("poe2")
            .arg(root)
            .arg(&out)
            .arg(root.join("missing-install"))
            .env("PATH", &path)
            .env("EXPORT_TEST_UPSTREAM", &upstream_path)
            .env("EXPORT_TEST_BIN", env!("CARGO_BIN_EXE_pob-data-gen"))
            .output()
    };

    let pin = "[poe2]\ncommit = \"test\"\nclient_build = 334416\n";
    // `misc` goes to the Lua export, and `merge-extracted-tables` writes `runes`.
    for table in [
        "bases",
        "mods",
        "costs",
        "flavour_text",
        "essence",
        "liquid_emotions",
        "misc",
        "runes",
        "stat_descriptions",
        "minions",
    ] {
        fs::write(&pins, format!("{pin}extracted_tables = ['{table}']\n"))?;
        let failed = export()?;
        assert!(!failed.status.success());
        let stderr = String::from_utf8_lossy(&failed.stderr);
        assert!(stderr.contains("client build"), "{table}: {stderr}");
        assert_eq!(fs::read_to_string(&bundle_path)?, previous);
        assert_eq!(fs::read_dir(&out)?.count(), 2);
    }

    fs::write(&pins, pin)?;
    fs::write(&upstream_path, "{")?;
    let invalid = export()?;
    assert!(!invalid.status.success());
    assert_eq!(fs::read_to_string(&bundle_path)?, previous);
    assert_eq!(fs::read_dir(&out)?.count(), 2);

    fs::write(&upstream_path, &upstream)?;
    fs::remove_file(out.join("constants-poe2.json"))?;
    let missing = export()?;
    assert!(!missing.status.success());
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("constants-poe2.json not found"), "{stderr}");
    assert_eq!(fs::read_to_string(&bundle_path)?, previous);
    fs::write(out.join("constants-poe2.json"), "{}")?;
    let success = export()?;
    assert!(
        success.status.success(),
        "{}",
        String::from_utf8_lossy(&success.stderr)
    );
    let published: serde_json::Value = serde_json::from_str(&fs::read_to_string(&bundle_path)?)?;
    assert_eq!(published, expected);
    Ok(())
}
