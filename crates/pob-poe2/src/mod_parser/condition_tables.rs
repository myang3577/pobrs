//! Condition phrase tables (`modTagList` upstream).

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
    ("while surrounded", "Surrounded", false),
    ("while stationary", "Stationary", false),
    ("while you have energy shield", "HaveEnergyShield", false),
    ("while you have no energy shield", "HaveEnergyShield", true),
    ("while dual wielding", "DualWielding", false),
    ("while using a flask", "UsingFlask", false),
    ("during flask effect", "UsingFlask", false),
    ("during effect", "UsingFlask", false),
    ("while affected by a charm", "UsingCharm", false),
    ("if you haven't been hit recently", "BeenHitRecently", true),
    ("if you haven't been hit", "BeenHitRecently", true),
    ("while moving", "Moving", false),
    ("while shapeshifted", "Shapeshifted", false),
    ("while holding a shield", "UsingShield", false),
    ("while holding a focus", "UsingFocus", false),
    (
        "if you've dealt a critical hit recently",
        "CritRecently",
        false,
    ),
    ("if you've dealt a critical hit", "CritRecently", false),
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
    ("while at maximum rage", "HaveMaximumRage", false),
    ("while you have a minion", "HaveMinion", false),
];

/// Phrases that need a condition on the enemy: `(phrase, condition, unused)`.
pub(super) static ENEMY_CONDITIONS: &[(&str, &str, bool)] = &[
    ("against chilled enemies", "Chilled", false),
    ("against frozen enemies", "Frozen", false),
    ("against hindered enemies", "Hindered", false),
    ("against dazed enemies", "Dazed", false),
    ("against shocked enemies", "Shocked", false),
    ("against ignited enemies", "Ignited", false),
];
