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

#[cfg(test)]
mod tests {
    use super::implied_conditions;

    #[test]
    fn crit_recently_implies_the_skill_and_eight_second_conditions() {
        assert_eq!(
            implied_conditions("CritRecently"),
            ["SkillCritRecently", "CritInPast8Sec"]
        );
        assert_eq!(implied_conditions("Unrelated").first(), None);
    }
}
