//! Conditions that a configuration checkbox sets in addition to its own (`ConfigOptions.lua`).

/// Checkbox names without the `condition` prefix and the conditions that they imply.
const IMPLIED: &[(&str, &[&str])] = &[
    ("LowRunicWard", &["MissingRunicWard"]),
    ("NoRunicWard", &["LowRunicWard", "MissingRunicWard"]),
    ("LeechingLife", &["Leeching"]),
    ("LeechingEnergyShield", &["Leeching"]),
    ("LeechingMana", &["Leeching"]),
    ("OnBurningGround", &["Burning"]),
    ("OnIgnitedGround", &["Ignited"]),
    ("OnChilledGround", &["Chilled"]),
    ("OnShockedGround", &["Shocked"]),
    ("HitSpellRecently", &["HitRecently"]),
    ("HitMeleeRecently", &["HitRecently"]),
    ("HitProjectileRecently", &["HitRecently"]),
    ("CritRecently", &["SkillCritRecently", "CritInPast8Sec"]),
    ("SkillCritRecently", &["CritInPast8Sec"]),
    (
        "CritWithHeraldSkillRecently",
        &["SkillCritRecently", "CritInPast8Sec"],
    ),
    ("TotemsHitSpellRecently", &["TotemsHitRecently"]),
    ("StunnedRecently", &["BeenHitRecently"]),
    ("BeenSavageHitRecently", &["BeenHitRecently"]),
    ("HitByFireDamageRecently", &["BeenHitRecently"]),
    ("HitByColdDamageRecently", &["BeenHitRecently"]),
    ("HitByLightningDamageRecently", &["BeenHitRecently"]),
    ("HitBySpellDamageRecently", &["BeenHitRecently"]),
    ("TakenFireDamageFromEnemyHitRecently", &["BeenHitRecently"]),
    ("BlockedAttackRecently", &["BlockedRecently"]),
    ("BlockedSpellRecently", &["BlockedRecently"]),
    ("ParriedRecently", &["BlockedRecently"]),
    ("AttackedRecently", &["UsedSkillRecently"]),
    ("CastSpellRecently", &["UsedSkillRecently"]),
    ("UsedFireSkillRecently", &["UsedSkillRecently"]),
    ("UsedColdSkillRecently", &["UsedSkillRecently"]),
    ("UsedMinionSkillRecently", &["UsedSkillRecently"]),
    (
        "UsedTravelSkillRecently",
        &["UsedMovementSkillRecently", "UsedSkillRecently"],
    ),
    (
        "UsedDashRecently",
        &[
            "CastDashRecently",
            "UsedTravelSkillRecently",
            "UsedMovementSkillRecently",
            "UsedSkillRecently",
        ],
    ),
    ("UsedMovementSkillRecently", &["UsedSkillRecently"]),
    ("UsedVaalSkillRecently", &["UsedSkillRecently"]),
    (
        "UsedWarcryRecently",
        &["UsedWarcryInPast8Seconds", "UsedSkillRecently"],
    ),
];

/// Conditions that the checkbox `name` (without the `condition` prefix) sets besides its own.
pub(super) fn implied_conditions(name: &str) -> &'static [&'static str] {
    IMPLIED
        .iter()
        .find(|(option, _)| *option == name)
        .map_or(&[], |(_, implied)| implied)
}

/// Enemy conditions that the checkbox `conditionEnemy<name>` sets besides its own.
pub(super) fn enemy_implied_conditions(name: &str) -> &'static [&'static str] {
    match name {
        "Shocked" => &["ShockedConfig"],
        "Electrocuted" | "Frozen" => &["Immobilised"],
        "Pinned" => &["Immobilised", "StunnedRecently"],
        "HeavyStunned" => &["Stunned", "Immobilised"],
        "OnShockedGround" => &["Shocked"],
        "Ignited" => &["Burning"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::{enemy_implied_conditions, implied_conditions};

    #[test]
    fn crit_recently_implies_the_skill_and_eight_second_conditions() {
        assert_eq!(
            implied_conditions("CritRecently"),
            ["SkillCritRecently", "CritInPast8Sec"]
        );
        assert_eq!(implied_conditions("Unrelated").first(), None);
    }

    #[test]
    fn dash_checkbox_implies_the_cast_dash_condition() {
        assert!(implied_conditions("UsedDashRecently").contains(&"CastDashRecently"));
    }

    #[test]
    fn enemy_immobilising_conditions_imply_immobilised() {
        assert_eq!(
            enemy_implied_conditions("HeavyStunned"),
            ["Stunned", "Immobilised"]
        );
        assert_eq!(
            enemy_implied_conditions("Pinned"),
            ["Immobilised", "StunnedRecently"]
        );
        assert_eq!(enemy_implied_conditions("Frozen"), ["Immobilised"]);
    }
}
