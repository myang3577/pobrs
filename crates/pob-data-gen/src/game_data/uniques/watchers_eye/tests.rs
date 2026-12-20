use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{ModEntry, build_watchers_eye_group, parse_legacy_config};

#[test]
fn rejects_unknown_fields_and_invalid_rule_combinations() -> Result<(), String> {
    let path = Path::new("watchers_eye_legacy.toml");
    for (fields, expected) in [
        (
            "exclude = false",
            "expected exclude, version, legacy_range, or rename",
        ),
        (
            "exclude = true\nversion = '3.12.0'",
            "exclude cannot be combined",
        ),
        (
            "version = '3.12.0'\nrename = 'New name'",
            "rename cannot be combined",
        ),
        (
            "legacy_range = '(1-2)'\nrename = 'New name'",
            "rename cannot be combined",
        ),
        (
            "rename = \"One\\nTwo\"",
            "must each contain one nonempty line",
        ),
    ] {
        let text = format!("[mods.ClarityTest]\n{fields}");
        let err = parse_legacy_config(&text, path)
            .err()
            .ok_or_else(|| format!("accepted invalid rule: {fields}"))?;
        for part in ["watchers_eye_legacy.toml", "ClarityTest", expected] {
            assert!(err.contains(part), "{err}");
        }
    }
    let err = parse_legacy_config("[mods.ClarityTest]\nexcluded = true", path)
        .err()
        .ok_or("accepted unknown rule field")?;
    assert!(err.contains("unknown field `excluded`"), "{err}");
    assert!(parse_legacy_config("unexpected = true\n[mods]", path).is_err());
    Ok(())
}

#[test]
fn keeps_variant_headers_and_lines_aligned_after_exclusions()
-> Result<(), Box<dyn std::error::Error>> {
    let fixture = pob_fixtures::DesktopFixture::new("watchers_eye_variants")?;
    let path = fixture.root().join("watchers_eye_legacy.toml");
    fs::write(
        &path,
        r#"
[mods.ClarityLegacy]
version = "3.12.0"
legacy_range = "(1-2)"

[mods.GraceExcluded]
exclude = true

[mods.HasteRename]
exclude = false
rename = "Renamed Haste"
"#,
    )?;
    let entry = |line: &str| ModEntry {
        kind: None,
        affix: String::new(),
        lines: vec![line.to_owned()],
        stat_order: Vec::new(),
        level: 1,
        mod_tags: Vec::new(),
        unscalable: false,
        node_type: None,
    };
    let pool = BTreeMap::from([
        ("ClarityLegacy".to_owned(), entry("(3-4) Clarity test")),
        ("GraceExcluded".to_owned(), entry("Grace test")),
        ("HasteRename".to_owned(), entry("Haste test")),
        ("WrathCurrent".to_owned(), entry("Wrath test")),
    ]);
    let (watchers, _, _) = build_watchers_eye_group(&path, &pool)?;
    let headers: Vec<_> = watchers
        .lines()
        .filter(|line| line.starts_with("Variant:"))
        .collect();
    assert_eq!(
        headers,
        [
            "Variant: None",
            "Variant: Clarity: Legacy (Pre 3.12.0)",
            "Variant: Clarity: Legacy",
            "Variant: Renamed Haste",
            "Variant: Wrath: Current"
        ]
    );
    let mods: Vec<_> = watchers
        .lines()
        .filter(|line| line.starts_with("{variant:"))
        .collect();
    assert_eq!(
        mods,
        [
            "{variant:2}(1-2) Clarity test",
            "{variant:3}(3-4) Clarity test",
            "{variant:4}Haste test",
            "{variant:5}Wrath test"
        ]
    );
    Ok(())
}
