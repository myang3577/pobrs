//! Condition phrase tables and multiplier phrases (`modTagList` upstream).

use pob_core::mod_db::{ModTag, MultiplierTag};

/// Phrases that make a mod conditional: `(phrase, condition, negated)` (`modTagList` upstream).
pub(super) static CONDITIONS: &[(&str, &str, bool)] = &[
    ("while on low life", "LowLife", false),
    ("when on low life", "LowLife", false),
    ("while on full life", "FullLife", false),
    ("when on full life", "FullLife", false),
    ("while not on low life", "LowLife", true),
    ("if you've been hit recently", "BeenHitRecently", false),
    ("if you've hit recently", "HitRecently", false),
    ("if you've killed recently", "KilledRecently", false),
    ("if you've hit an enemy recently", "HitRecently", false),
    ("if you have hit an enemy recently", "HitRecently", false),
    (
        "if you've hit an enemy with a melee attack recently",
        "HitMeleeRecently",
        false,
    ),
    (
        "if you have consumed an elemental infusion recently",
        "InfusionConsumedRecently",
        false,
    ),
    ("while surrounded", "Surrounded", false),
    ("while stationary", "Stationary", false),
    ("while you have energy shield", "HaveEnergyShield", false),
    ("while you have no energy shield", "HaveEnergyShield", true),
    ("while dual wielding", "DualWielding", false),
    ("while using a flask", "UsingFlask", false),
    ("during flask effect", "UsingFlask", false),
    ("during any flask effect", "UsingFlask", false),
    ("during any mana flask effect", "UsingManaFlask", false),
    ("during any life flask effect", "UsingLifeFlask", false),
    ("while affected by a herald", "AffectedByHerald", false),
    ("during effect", "UsingFlask", false),
    ("while affected by a charm", "UsingCharm", false),
    ("if you haven't been hit recently", "BeenHitRecently", true),
    ("if you haven't been hit", "BeenHitRecently", true),
    ("while moving", "Moving", false),
    ("while shapeshifted", "Shapeshifted", false),
    ("while channelling", "Channelling", false),
    (
        "if you haven't dodge rolled recently",
        "DodgeRolledRecently",
        true,
    ),
    (
        "if you've dodge rolled recently",
        "DodgeRolledRecently",
        false,
    ),
    (
        "if you have shapeshifted to human form recently",
        "ShapeshiftToHuman",
        false,
    ),
    ("at close range", "AtCloseRange", false),
    ("while holding a shield", "UsingShield", false),
    ("while holding a focus", "UsingFocus", false),
    (
        "if you've dealt a critical hit recently",
        "CritRecently",
        false,
    ),
    ("if you've dealt a critical hit", "CritRecently", false),
    ("with critical hits", "CriticalStrike", false),
    (
        "if you've dealt a critical hit in the past 8 seconds",
        "CritInPast8Sec",
        false,
    ),
    (
        "if you've dealt a non-critical hit recently",
        "NonCritRecently",
        false,
    ),
    (
        "if you've chilled an enemy recently",
        "ChilledEnemyRecently",
        false,
    ),
    (
        "if you've ignited an enemy recently",
        "IgnitedEnemyRecently",
        false,
    ),
    (
        "if you've shocked an enemy recently",
        "ShockedEnemyRecently",
        false,
    ),
    (
        "if you've frozen an enemy recently",
        "FrozenEnemyRecently",
        false,
    ),
    ("if you've blocked recently", "BlockedRecently", false),
    (
        "if you've summoned a totem recently",
        "SummonedTotemRecently",
        false,
    ),
    (
        "if you've stunned an enemy recently",
        "StunnedEnemyRecently",
        false,
    ),
    (
        "if you have stunned an enemy recently",
        "StunnedEnemyRecently",
        false,
    ),
    ("while you have a totem", "HaveTotem", false),
    ("while on low mana", "LowMana", false),
    ("while not on low mana", "LowMana", true),
    ("while not on full life", "FullLife", true),
    ("when not on full life", "FullLife", true),
    ("while at maximum rage", "HaveMaximumRage", false),
    ("while you have a minion", "HaveMinion", false),
    (
        "while you have arcane surge",
        "AffectedByArcaneSurge",
        false,
    ),
    ("if you've attacked recently", "AttackedRecently", false),
    (
        "if you've triggered a skill recently",
        "TriggeredSkillRecently",
        false,
    ),
    (
        "if you have triggered a skill recently",
        "TriggeredSkillRecently",
        false,
    ),
    ("if you haven't attacked recently", "AttackedRecently", true),
    (
        "if you've cast a spell recently",
        "CastSpellRecently",
        false,
    ),
];

/// Phrases that need a condition on the enemy: `(phrase, condition, unused)`.
pub(super) static ENEMY_CONDITIONS: &[(&str, &str, bool)] = &[
    ("against chilled enemies", "Chilled", false),
    ("against frozen enemies", "Frozen", false),
    ("against hindered enemies", "Hindered", false),
    ("against dazed enemies", "Dazed", false),
    ("against shocked enemies", "Shocked", false),
    ("against electrocuted enemies", "Electrocuted", false),
    ("against heavy stunned enemies", "HeavyStunned", false),
    ("against ignited enemies", "Ignited", false),
    ("against blinded enemies", "Blinded", false),
    ("against immobilised enemies", "Immobilised", false),
    (
        "against enemies with fully broken armour",
        "ArmourFullyBroken",
        false,
    ),
    ("against rare or unique enemies", "RareOrUnique", false),
    ("against rare and unique enemies", "RareOrUnique", false),
];

/// Reads `if you've consumed a(n) <charge> charge recently` and returns its tag and the rest of
/// the line (`ModParser.lua:1462`).
pub(super) fn take_consumed_charge(line: &str) -> Option<(ModTag, String)> {
    ["Power", "Frenzy", "Endurance"]
        .into_iter()
        .find_map(|kind| {
            ["a", "an"].into_iter().find_map(|article| {
                let phrase = format!(
                    "if you've consumed {article} {} charge recently",
                    kind.to_lowercase()
                );
                let start = line.find(&phrase)?;
                let tag = ModTag::Multiplier(MultiplierTag {
                    var: format!("Removable{kind}Charge"),
                    limit: Some(1.0),
                    ..MultiplierTag::default()
                });
                let rest = format!(
                    "{} {}",
                    line.get(..start)?,
                    line.get(start + phrase.len()..)?
                );
                Some((tag, rest))
            })
        })
}

/// Reads `for every different grenade fired in the past N seconds` and `for each type of
/// ammunition fired in the past N seconds` and returns the multiplier tag and the rest of the
/// line (`ModParser.lua:1557`). The number of types that the build fires limits the multiplier.
pub(super) fn take_fired_types(line: &str) -> Option<(ModTag, String)> {
    [
        (
            "for every different grenade fired in the past ",
            "DifferentGrenadeFired",
            "GrenadeTypes",
        ),
        (
            "for each type of ammunition fired in the past ",
            "DifferentAmmoFired",
            "AmmoTypes",
        ),
    ]
    .into_iter()
    .find_map(|(prefix, var, limit_var)| {
        let start = line.find(prefix)?;
        let after = line.get(start + prefix.len()..)?;
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        let tail = after.get(digits..)?.strip_prefix(" seconds")?;
        let tag = ModTag::Multiplier(MultiplierTag {
            var: var.to_owned(),
            limit_var: Some(limit_var.to_owned()),
            ..MultiplierTag::default()
        });
        Some((tag, format!("{} {tail}", line.get(..start)?)))
    })
}
