//! The durations of a skill (`CalcOffence.lua:1499-1585`).

use serde_json::json;

use super::{breakdown_lines, bundle_with, skill_data};
use crate::TestResult;

#[test]
fn the_tertiary_duration_shows_its_own_modifiers() -> TestResult {
    let bundle = bundle_with("BrandSpell", |skill| {
        skill["base_mods"] = json!(skill_data(&[
            ("duration", json!(2)),
            ("durationSecondary", json!(6)),
            ("durationTertiary", json!(2)),
        ]));
    })?;
    let lines = &["30% increased Skill Effect Duration"];
    let breakdown = |name| breakdown_lines(&bundle, "BrandSpell", lines, name);
    // `CalcOffence.lua:1565-1584`, as upstream shows them for Wintertide Brand with this line.
    assert_eq!(
        breakdown("TertiaryDurationMod")?,
        Some(
            [
                "Tertiary duration:",
                "1.30 ^8(increased/reduced)",
                "x 1.00 ^8(more/less)",
                "= 1.30",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
    assert_eq!(
        breakdown("DurationTertiary")?,
        Some(
            [
                "2.00s ^8(base)",
                "x 1.3000 ^8(duration modifier)",
                "rounded up to nearest server tick",
                "= 2.607s",
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
    Ok(())
}
