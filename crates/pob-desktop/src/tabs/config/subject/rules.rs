//! Which subject each option belongs to, and which count belongs to the tile of a check box.

use super::Subject;
use super::pattern::first_match;

/// The subject of the options of each upstream section that no rule names.
const SECTIONS: &[(&str, Subject)] = &[
    ("General", Subject::Calculation),
    (SKILL_OPTIONS, Subject::Skill),
    (MAP_MODIFIERS, Subject::Map),
    ("When In Combat", Subject::Buffs),
    ("For Effective DPS", Subject::Enemy),
    ("Enemy Stats", Subject::Calculation),
];

const SKILL_OPTIONS: &str = "Skill Options";
const MAP_MODIFIERS: &str = "Map Modifiers and Player Debuffs";

/// The sections that keep all of their options, because their headings name what an option is of.
const WHOLE_SECTIONS: &[&str] = &[SKILL_OPTIONS, MAP_MODIFIERS];

/// The subject of the options with these names. The first match counts.
const RULES: &[(Subject, &[&str])] = &[
    (
        Subject::Character,
        &[
            "resistancePenalty",
            "bandit",
            "pantheon*",
            "overrideEmpty*",
            "ignoreItemDisablers",
            "ignoreJewelLimits",
            "EVBypass",
        ],
    ),
    (
        Subject::Calculation,
        &[
            "enemyDistance",
            "meleeDistance",
            "projectileDistance",
            "skillForkCount",
            "skillChainCount",
            "skillPierceCount",
            "multiplierBoltsReloaded*",
            "multiplierDifferent*",
            "EEIgnoreHitDamage",
            "repeatMode",
            "ruthlessSupportMode",
            "ChanceToIgnore*",
            "highestDamageType",
            "waitForMaxSeals",
            "conditionHitsAlways*",
            "minesPerThrow",
            "trapsPerThrow",
            "multiplierPvp*",
        ],
    ),
    (
        Subject::Enemy,
        &[
            "conditionEnemy*",
            "*OnEnemy",
            "multiplierHallowingFlame*",
            "enemyMultiplierPvp*",
        ],
    ),
    (Subject::Recently, &["conditionUsedMinionSkillRecently"]),
    (
        Subject::Minions,
        &[
            "minion*",
            "*Minion*",
            "*Totem*",
            "conditionSummonedGolem*",
            "companionInPresence",
        ],
    ),
    (
        Subject::Recently,
        &[
            "*Recently*",
            "*Past*",
            "conditionKilled*",
            "conditionCastLast*",
            "multiplierCastLast*",
            "conditionChangedStanceLastSecond",
            "conditionRavenousCorpseConsumed",
        ],
    ),
    (
        Subject::Charges,
        &["*Charges", "*GhostShrouds", "overrideSpiritInfusion"],
    ),
    (
        Subject::State,
        &[
            "conditionStationary",
            "conditionMoving",
            "conditionSprinting",
            "conditionInDodgeRoll",
            "conditionInStealth",
            "conditionShapeshifted",
            "conditionReadied",
            "conditionSurrounded",
            "conditionFocused",
            "conditionOpeningBlow",
            "conditionSoulGainPrevention",
            "missingUnreservedLifePercent",
            "multiplierCurrent*",
            "conditionFull*",
            "conditionLow*",
            "conditionHigh*",
            "conditionHaveEnergyShield",
            "conditionUnbrokenWard",
            "conditionMissingRunicWard",
            "conditionNoRunicWard",
            "conditionNoLifeFlaskUsesLeft",
            "conditionLeeching*",
            "conditionOn*",
            "conditionBlinded",
            "conditionBurning",
            "conditionIgnited",
            "conditionScorched",
            "conditionChilled*",
            "conditionSelfChill",
            "conditionFrozen",
            "conditionBrittle",
            "conditionShocked",
            "conditionPlayerShockEffect",
            "conditionSapped",
            "conditionBleeding",
            "conditionPoisoned",
            "conditionCanBeCurseImmune",
            "*Self",
            "conditionChannelling",
            "multiplierChannelling",
            "multiplierNearby*",
        ],
    ),
];

/// The count that belongs to the tile of each check box. The name of the check box comes first.
const COUNTS: &[(&str, &str)] = &[
    ("usePowerCharges", "overridePowerCharges"),
    ("useFrenzyCharges", "overrideFrenzyCharges"),
    ("useEnduranceCharges", "overrideEnduranceCharges"),
    ("useBrineCharges", "overrideBrineCharges"),
    ("useSiphoningCharges", "overrideSiphoningCharges"),
    ("useChallengerCharges", "overrideChallengerCharges"),
    ("useBlitzCharges", "overrideBlitzCharges"),
    ("useGhostShrouds", "overrideGhostShrouds"),
    ("minionsUsePowerCharges", "minionsOverridePowerCharges"),
    ("minionsUseFrenzyCharges", "minionsOverrideFrenzyCharges"),
    (
        "minionsUseEnduranceCharges",
        "minionsOverrideEnduranceCharges",
    ),
    ("buffFortification", "overrideFortification"),
    ("buffElusive", "overrideBuffElusive"),
    ("conditionHaveTotem", "TotemsSummoned"),
    ("conditionChilled", "conditionChilledEffect"),
    ("conditionShocked", "conditionPlayerShockEffect"),
    ("conditionPoisoned", "multiplierPoisonOnSelf"),
    ("conditionChannelling", "multiplierChannelling"),
    ("conditionKilledRecently", "multiplierKilledRecently"),
    (
        "conditionTotemsKilledRecently",
        "multiplierTotemsKilledRecently",
    ),
    (
        "conditionMinionsKilledRecently",
        "multiplierMinionsKilledRecently",
    ),
    ("conditionCritRecently", "multiplierCritRecently"),
    ("conditionBeenHitRecently", "multiplierBeenHitRecently"),
    ("conditionStunnedRecently", "multiplierStunnedRecently"),
    ("conditionUsedSkillRecently", "multiplierSkillUsedRecently"),
    (
        "conditionSuppressedRecently",
        "multiplierHitsSuppressedRecently",
    ),
    (
        "conditionUsedWarcryRecently",
        "multiplierWarcryUsedRecently",
    ),
    ("DetonatedMinesRecently", "multiplierMineDetonatedRecently"),
    ("TriggeredTrapsRecently", "multiplierTrapTriggeredRecently"),
    (
        "conditionConsumedCorpseRecently",
        "multiplierCorpseConsumedRecently",
    ),
    (
        "conditionIgnitedEnemyRecently",
        "multiplierIgniteAppliedRecently",
    ),
    (
        "conditionPoisonedEnemyRecently",
        "multiplierPoisonAppliedRecently",
    ),
    (
        "conditionLostEnduranceChargeInPast8Sec",
        "multiplierEnduranceChargesLostRecently",
    ),
    ("conditionEnemyArmourBroken", "multiplierArmourBreak"),
    ("conditionEnemyBleeding", "multiplierBleedsOnEnemy"),
    ("conditionEnemyPoisoned", "multiplierPoisonOnEnemy"),
    ("conditionEnemyIgnited", "multiplierIgniteOnEnemy"),
    ("conditionEnemyBlinded", "overrideBuffBlinded"),
    ("conditionEnemyScorched", "conditionScorchedEffect"),
    ("conditionEnemyChilled", "conditionEnemyChilledEffect"),
    ("conditionEnemyFrozen", "multiplierFrozenByYouSeconds"),
    ("conditionEnemyBrittle", "conditionBrittleEffect"),
    ("conditionEnemyShocked", "conditionShockEffect"),
    ("conditionEnemySapped", "conditionSapEffect"),
    (
        "conditionEnemyHallowingFlame",
        "multiplierEnemyHallowingFlame",
    ),
    (
        "conditionEnemyCriticalWeakness",
        "enemyCriticalWeaknessStacks",
    ),
];

/// The subject of the option `name` of the upstream section `section`. An unknown section is
/// about the calculation.
pub(in crate::tabs::config) fn subject_of(section: &str, name: &str) -> Subject {
    let rule = if WHOLE_SECTIONS.contains(&section) {
        None
    } else {
        first_match(RULES, name)
    };
    rule.or_else(|| section_subject(section))
        .unwrap_or(Subject::Calculation)
}

/// The subject of the options of `section` that no rule names.
pub(super) fn section_subject(section: &str) -> Option<Subject> {
    SECTIONS
        .iter()
        .find(|(name, _)| *name == section)
        .map(|(_, subject)| *subject)
}

/// The check box whose tile shows the count `name`.
pub(in crate::tabs::config) fn tile_of_count(name: &str) -> Option<&'static str> {
    COUNTS
        .iter()
        .find(|(_, count)| *count == name)
        .map(|(tile, _)| *tile)
}

#[cfg(test)]
pub(super) const fn counts() -> &'static [(&'static str, &'static str)] {
    COUNTS
}
