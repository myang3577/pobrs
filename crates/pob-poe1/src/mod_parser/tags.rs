//! Condition and multiplier tag tables, following `modTagList` in `ModParser.lua`.

use std::sync::LazyLock;

use pob_core::mod_db::{
    ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag, StatThresholdTag,
};

use super::scan::{Captures, cut, find_template};
use super::scan::{PhraseIndex, TemplateIndex};
use super::spec::{AuraWrap, FlagEntry as F, TagSpec as T, skill_type};
use super::specials::{CONDITION_TAGS, MULTIPLIER_TAGS};

/// A tag phrase found in the line.
pub(super) struct TagMatch {
    /// Tags to add to the modifier.
    pub tags: Vec<ModTag>,
    /// Aura wrapping mode requested by the tag, if any.
    pub aura: AuraWrap,
    /// Line without the matched phrase.
    pub rest: String,
}

const MAIN_HAND_ATTACK: &[T] = &[T::Cond("MainHandAttack"), T::Skill(skill_type::ATTACK)];
const OFF_HAND_ATTACK: &[T] = &[T::Cond("OffHandAttack"), T::Skill(skill_type::ATTACK)];

/// Phrases with fixed tags.
pub(super) static TAGS: &[F] = &[
    F::flag("on enemies"),
    F::flag("global").tags(&[T::Global]),
    F::flag("while active"),
    F::flag("for you and nearby allies").aura(AuraWrap::PlayerAndAllies),
    F::flag("to you and allies").aura(AuraWrap::PlayerAndAllies),
    F::flag("while at minimum endurance charges")
        .tags(&[T::MultAtMost("RemovableEnduranceCharge", 0.0)]),
    F::flag("while at maximum endurance charges").tags(&[T::Cond("HaveMaximumEnduranceCharges")]),
    F::flag("when in main hand").tags(&[T::SlotNumber(1)]),
    F::flag("when in off hand").tags(&[T::SlotNumber(2)]),
    F::flag("while in off hand").tags(&[T::SlotNumber(2)]),
    F::flag("while your off hand is empty").tags(&[T::Cond("OffHandIsEmpty")]),
    F::flag("if you've hit with your main hand weapon recently")
        .tags(&[T::Cond("HitRecentlyWithWeapon")]),
    F::flag("if you have hit with your main hand weapon recently")
        .tags(&[T::Cond("HitRecentlyWithWeapon")]),
    F::flag("with main hand").tags(MAIN_HAND_ATTACK),
    F::flag("main hand").tags(MAIN_HAND_ATTACK),
    F::flag("with off hand").tags(OFF_HAND_ATTACK),
    F::flag("with offhand").tags(OFF_HAND_ATTACK),
    F::flag("off hand").tags(OFF_HAND_ATTACK),
    F::flag("while wielding two different weapon types")
        .tags(&[T::Cond("WieldingDifferentWeaponTypes")]),
    F::flag("during effect").tags(&[T::Cond("UsingFlask")]),
    F::flag("during flask effect").tags(&[T::Cond("UsingFlask")]),
    F::flag("during any flask effect").tags(&[T::Cond("UsingFlask")]),
    F::flag("while unarmed").tags(&[T::Cond("Unarmed")]),
    F::flag("while unencumbered").tags(&[T::Cond("Unencumbered")]),
    F::flag("while you are unencumbered").tags(&[T::Cond("Unencumbered")]),
    F::flag("while you have phasing").tags(&[T::Cond("Phasing")]),
    F::flag("while under no flask effects").tags(&[T::NotCond("UsingFlask")]),
    F::flag("while affected by no flasks").tags(&[T::NotCond("UsingFlask")]),
    F::flag("if you've used a life flask in the past 10 seconds")
        .tags(&[T::Cond("UsingLifeFlask")]),
    F::flag("if you've used a mana flask in the past 10 seconds")
        .tags(&[T::Cond("UsingManaFlask")]),
    F::flag("while elusive").tags(&[T::Cond("Elusive")]),
    F::flag("while you have elusive").tags(&[T::Cond("Elusive")]),
    F::flag("while you have onslaught").tags(&[T::Cond("Onslaught")]),
    F::flag("while you have tailwind").tags(&[T::Cond("Tailwind")]),
    F::flag("while you have arcane surge").tags(&[T::Cond("AffectedByArcaneSurge")]),
    F::flag("while you have fortify").tags(&[T::Cond("Fortified")]),
    F::flag("while focused").tags(&[T::Cond("Focused")]),
    F::flag("while leeching").tags(&[T::Cond("Leeching")]),
    F::flag("while on full energy shield").tags(&[T::Cond("FullEnergyShield")]),
    F::flag("during onslaught").tags(&[T::Cond("Onslaught")]),
    F::flag("if you haven't taken damage recently").tags(&[T::NotCond("BeenHitRecently")]),
    F::flag("if you've blocked recently").tags(&[T::Cond("BlockedRecently")]),
    F::flag("if you have blocked recently").tags(&[T::Cond("BlockedRecently")]),
    F::flag("if you've detonated a mine recently").tags(&[T::Cond("DetonatedMinesRecently")]),
    F::flag("if you have detonated a mine recently").tags(&[T::Cond("DetonatedMinesRecently")]),
    F::flag("while dual wielding or holding a shield")
        .tags(&[T::CondList(&["DualWielding", "UsingShield"])]),
    F::flag("from equipped helmet").tags(&[T::SlotName("Helmet")]),
    F::flag("from equipped body armour").tags(&[T::SlotName("Body Armour")]),
    F::flag("from your equipped body armour").tags(&[T::SlotName("Body Armour")]),
    F::flag("from equipped shield").tags(&[T::SlotName("Weapon 2")]),
    F::flag("if you have reserved life and mana").tags(&[
        T::StatAtLeast("LifeReserved", 1.0),
        T::StatAtLeast("ManaReserved", 1.0),
    ]),
    F::flag("if there are no life modifiers on equipped body armour").tags(&[T::ItemSearch(
        "Body Armour",
        "life",
        true,
    )]),
    F::flag("if equipped helmet, body armour, gloves, and boots all have evasion rating").tags(&[
        T::StatAtLeast("EvasionOnHelmet", 1.0),
        T::StatAtLeast("EvasionOnBody Armour", 1.0),
        T::StatAtLeast("EvasionOnGloves", 1.0),
        T::StatAtLeast("EvasionOnBoots", 1.0),
    ]),
    F::flag("for each herald affecting you").tags(&[T::Mult("Herald")]),
    F::flag("for each herald buff affecting you").tags(&[T::Mult("Herald")]),
    F::flag("for each herald skill affecting you").tags(&[T::Mult("Herald")]),
    F::flag("for each of your aura or herald skills affecting you")
        .tags(&[T::MultList(&["Herald", "AuraAffectingSelf"])]),
    F::flag("for each different type of mastery you have allocated")
        .tags(&[T::Mult("AllocatedMasteryType")]),
    F::flag("per summoned totem").tags(&[T::PerStat("TotemsSummoned")]),
    F::flag("for each summoned totem").tags(&[T::PerStat("TotemsSummoned")]),
    F::flag("against unique enemies").tags(&[T::EnemyCond("RareOrUnique")]),
    F::flag(" on critical strike").tags(&[T::Cond("CriticalStrike")]),
    F::flag("from critical strikes").tags(&[T::Cond("CriticalStrike")]),
    F::flag("with critical strikes").tags(&[T::Cond("CriticalStrike")]),
    F::flag("per power charge").tags(&[T::Mult("PowerCharge")]),
    F::flag("per abyss jewel affecting you").tags(&[T::Mult("AbyssJewel")]),
    F::flag("per abyssal jewel affecting you").tags(&[T::Mult("AbyssJewel")]),
    F::flag("for each type of abyss jewel affecting you").tags(&[T::Mult("AbyssJewelType")]),
    F::flag("for each type of abyssal jewel affecting you").tags(&[T::Mult("AbyssJewelType")]),
    F::flag("per frenzy charge").tags(&[T::Mult("FrenzyCharge")]),
    F::flag("per endurance charge").tags(&[T::Mult("EnduranceCharge")]),
    F::flag("per rage").tags(&[T::Mult("Rage")]),
    F::flag("per brand").tags(&[T::Mult("ActiveBrand")]),
    F::flag("per intensity").tags(&[T::Mult("Intensity")]),
    F::flag("per buff on you").tags(&[T::Mult("BuffOnSelf")]),
    F::flag("per level").tags(&[T::Mult("Level")]),
    F::flag("per dexterity").tags(&[T::PerStat("Dex")]),
    F::flag("per strength").tags(&[T::PerStat("Str")]),
    F::flag("per intelligence").tags(&[T::PerStat("Int")]),
    F::flag("per maximum number of summoned totems").tags(&[T::PerStat("ActiveTotemLimit")]),
    F::flag("while holding a fishing rod").tags(&[T::Cond("UsingFishing")]),
    F::flag("while dual wielding").tags(&[T::Cond("DualWielding")]),
    F::flag("while wielding an axe").tags(&[T::Cond("UsingAxe")]),
    F::flag("while wielding a bow").tags(&[T::Cond("UsingBow")]),
    F::flag("while wielding a claw").tags(&[T::Cond("UsingClaw")]),
    F::flag("while wielding a dagger").tags(&[T::Cond("UsingDagger")]),
    F::flag("while wielding a mace").tags(&[T::Cond("UsingMace")]),
    F::flag("while wielding a staff").tags(&[T::Cond("UsingStaff")]),
    F::flag("if your equipped staff has a red and blue socket").tags(&[
        T::MultAtLeast("RedSocketInWeapon 1", 1.0),
        T::MultAtLeast("BlueSocketInWeapon 1", 1.0),
        T::Cond("UsingStaff"),
    ]),
    F::flag("while wielding a sword").tags(&[T::Cond("UsingSword")]),
    F::flag("while wielding a wand").tags(&[T::Cond("UsingWand")]),
    F::flag("while wielding a melee weapon").tags(&[T::Cond("UsingMeleeWeapon")]),
    F::flag("while wielding a one handed weapon").tags(&[T::Cond("UsingOneHandedWeapon")]),
    F::flag("while wielding a two handed weapon").tags(&[T::Cond("UsingTwoHandedWeapon")]),
    F::flag("while using a flask").tags(&[T::Cond("UsingFlask")]),
    F::flag("with channelling skills").tags(&[T::Skill(skill_type::CHANNEL)]),
    F::flag("while stationary").tags(&[T::Cond("Stationary")]),
    F::flag("while on low life").tags(&[T::Cond("LowLife")]),
    F::flag("when on low life").tags(&[T::Cond("LowLife")]),
    F::flag("while on full life").tags(&[T::Cond("FullLife")]),
    F::flag("when on full life").tags(&[T::Cond("FullLife")]),
    F::flag("while not on low life").tags(&[T::NotCond("LowLife")]),
    F::flag("while not on full life").tags(&[T::NotCond("FullLife")]),
    F::flag("while you have no power charges").tags(&[T::StatAtMost("PowerCharges", 0.0)]),
    F::flag("while you have no frenzy charges").tags(&[T::StatAtMost("FrenzyCharges", 0.0)]),
    F::flag("while you have no endurance charges").tags(&[T::StatAtMost("EnduranceCharges", 0.0)]),
    F::flag("while you have a power charge").tags(&[T::StatAtLeast("PowerCharges", 1.0)]),
    F::flag("while you have a frenzy charge").tags(&[T::StatAtLeast("FrenzyCharges", 1.0)]),
    F::flag("while you have an endurance charge").tags(&[T::StatAtLeast("EnduranceCharges", 1.0)]),
    F::flag("if you've hit recently").tags(&[T::Cond("HitRecently")]),
    F::flag("if you've attacked recently").tags(&[T::Cond("AttackedRecently")]),
    F::flag("if you have attacked recently").tags(&[T::Cond("AttackedRecently")]),
    F::flag("if you've cast a spell recently").tags(&[T::Cond("CastSpellRecently")]),
    F::flag("if you have cast a spell recently").tags(&[T::Cond("CastSpellRecently")]),
    F::flag("if you've used a minion skill recently").tags(&[T::Cond("UsedMinionSkillRecently")]),
    F::flag("if you have used a minion skill recently").tags(&[T::Cond("UsedMinionSkillRecently")]),
    F::flag("if you've used a movement skill recently")
        .tags(&[T::Cond("UsedMovementSkillRecently")]),
    F::flag("if you have used a movement skill recently")
        .tags(&[T::Cond("UsedMovementSkillRecently")]),
    F::flag("if you've used a vaal skill recently").tags(&[T::Cond("UsedVaalSkillRecently")]),
    F::flag("if you have used a vaal skill recently").tags(&[T::Cond("UsedVaalSkillRecently")]),
    F::flag("while in blood stance").tags(&[T::Cond("BloodStance")]),
    F::flag("while in sand stance").tags(&[T::Cond("SandStance")]),
    F::flag("if you have hit recently").tags(&[T::Cond("HitRecently")]),
    F::flag("if you've crit recently").tags(&[T::Cond("CritRecently")]),
    F::flag("if you have crit recently").tags(&[T::Cond("CritRecently")]),
    F::flag("if you've dealt a critical strike recently").tags(&[T::Cond("CritRecently")]),
    F::flag("if you have dealt a critical strike recently").tags(&[T::Cond("CritRecently")]),
    F::flag("if you haven't crit recently").tags(&[T::NotCond("CritRecently")]),
    F::flag("if you haven't dealt a critical strike recently").tags(&[T::NotCond("CritRecently")]),
    F::flag("if you've killed recently").tags(&[T::Cond("KilledRecently")]),
    F::flag("if you have killed recently").tags(&[T::Cond("KilledRecently")]),
    F::flag("if you haven't killed recently").tags(&[T::NotCond("KilledRecently")]),
    F::flag("if you haven't been hit recently").tags(&[T::NotCond("BeenHitRecently")]),
    F::flag("if you've stopped taking damage over time recently")
        .tags(&[T::Cond("StoppedTakingDamageOverTimeRecently")]),
    F::flag("while moving").tags(&[T::Cond("Moving")]),
    F::flag("while on caustic ground").tags(&[T::Cond("OnCausticGround")]),
    F::flag("on burning ground").tags(&[T::Cond("OnBurningGround")]),
    F::flag("while on burning ground").tags(&[T::Cond("OnBurningGround")]),
    F::flag("if you've been hit recently").tags(&[T::Cond("BeenHitRecently")]),
    F::flag("if you have been hit recently").tags(&[T::Cond("BeenHitRecently")]),
    F::flag("against chilled enemies").tags(&[T::EnemyCond("Chilled")]),
    F::flag("against ignited enemies").tags(&[T::EnemyCond("Ignited")]),
    F::flag("against shocked enemies").tags(&[T::EnemyCond("Shocked")]),
    F::flag("against frozen enemies").tags(&[T::EnemyCond("Frozen")]),
    F::flag("against blinded enemies").tags(&[T::EnemyCond("Blinded")]),
    F::flag("from blinded enemies").tags(&[T::EnemyCond("Blinded")]),
    F::flag("against bleeding enemies").tags(&[T::EnemyCond("Bleeding")]),
    F::flag("against poisoned enemies").tags(&[T::EnemyCond("Poisoned")]),
    F::flag("against enemies on full life").tags(&[T::EnemyCond("FullLife")]),
    F::flag("against enemies on low life").tags(&[T::EnemyCond("LowLife")]),
    F::flag("against enemies on consecrated ground").tags(&[T::EnemyCond("OnConsecratedGround")]),
];

/// Builds the tags of a fixed phrase.
fn spec_tags(entry: &F) -> Vec<ModTag> {
    entry.tags.iter().map(|t| t.to_tag()).collect()
}

/// Dynamic phrases: template, and how captures turn into tags.
type Builder = fn(&Captures) -> Vec<ModTag>;

fn per_stat_div(stat: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        div: caps.nums.first().copied(),
        ..PerStatTag::default()
    })]
}

fn per_level_div(caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::Multiplier(MultiplierTag {
        var: "Level".to_owned(),
        div: caps.nums.first().copied(),
        ..MultiplierTag::default()
    })]
}

fn holding(caps: &Captures) -> Vec<ModTag> {
    let vars = caps
        .texts
        .iter()
        .map(|t| format!("Using{}", first_upper(t)))
        .collect();
    vec![ModTag::ConditionList {
        var_list: vars,
        neg: false,
    }]
}

fn first_upper(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map_or_default(|c| c.to_uppercase().chain(chars).collect())
}

fn affected_by(caps: &Captures) -> Vec<ModTag> {
    let raw = caps.texts.first().map_or("", String::as_str).trim();
    if raw == "auras you cast" || raw.is_empty() {
        return vec![ModTag::condition("AffectedByAura")];
    }
    if let Some(rarity) = raw
        .strip_prefix("a ")
        .and_then(|rest| rest.strip_suffix(" abyss jewel"))
        .filter(|rarity| matches!(*rarity, "normal" | "magic" | "rare" | "unique"))
    {
        return vec![ModTag::MultiplierThreshold(MultiplierThresholdTag {
            var: format!("{}AbyssJewels", first_upper(rarity)),
            threshold: Some(1.0),
            ..MultiplierThresholdTag::default()
        })];
    }
    match raw {
        "a herald" => return vec![ModTag::condition("AffectedByHerald")],
        "a guard skill buff" => return vec![ModTag::condition("AffectedByGuardSkill")],
        "a non-vaal guard skill" => {
            return vec![ModTag::condition("AffectedByNonVaalGuardSkill")];
        }
        "aspect of the cat" => {
            return affected_by_any(&["AffectedByCat'sStealth", "AffectedByCat'sAgility"]);
        }
        _ => {}
    }
    // Skill names keep `of` and `the` lowercase, as in `Purity of Fire`.
    let name: String = raw
        .split_whitespace()
        .map(|word| match word {
            "of" | "the" => word.to_owned(),
            _ => first_upper(word),
        })
        .collect();
    vec![ModTag::condition(&format!("AffectedBy{name}"))]
}

fn affected_by_any(vars: &[&str]) -> Vec<ModTag> {
    vec![ModTag::ConditionList {
        var_list: vars.iter().map(|v| (*v).to_owned()).collect(),
        neg: false,
    }]
}

fn per_stat_div_actor(stat: &str, actor: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        actor: Some(actor.to_owned()),
        div: caps.nums.first().copied(),
        ..PerStatTag::default()
    })]
}

fn per_stat_div_limit(stat: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::PerStat(PerStatTag {
        stat: stat.to_owned(),
        div: caps.nums.first().copied(),
        limit: caps.nums.get(1).copied(),
        limit_total: caps.nums.get(1).is_some(),
        ..PerStatTag::default()
    })]
}

fn mult_limit(var: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::Multiplier(MultiplierTag {
        var: var.to_owned(),
        limit: caps.nums.first().copied(),
        limit_total: !caps.nums.is_empty(),
        ..MultiplierTag::default()
    })]
}

/// "for each # total mana (you have) spent recently[, up to #%]"; the first number is the divisor.
fn mana_spent_recently(caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::Multiplier(MultiplierTag {
        var: "ManaSpentRecently".to_owned(),
        div: caps.nums.first().copied(),
        limit: caps.nums.get(1).copied(),
        limit_total: caps.nums.len() > 1,
        ..MultiplierTag::default()
    })]
}

fn stat_at_least(stat: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::StatThreshold(StatThresholdTag {
        stat: stat.to_owned(),
        threshold: caps.nums.first().copied().unwrap_or_default(),
        upper: false,
        threshold_stat: None,
    })]
}

fn mult_at_least(var: &str, caps: &Captures) -> Vec<ModTag> {
    vec![ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: var.to_owned(),
        threshold: Some(caps.nums.first().copied().unwrap_or_default()),
        ..MultiplierThresholdTag::default()
    })]
}

fn influenced_items_at_least(caps: &Captures) -> Vec<ModTag> {
    let influence = caps.texts.first().map_or("", String::as_str);
    vec![ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: format!("{}Item", first_upper(influence)),
        threshold: Some(caps.nums.first().copied().unwrap_or_default()),
        ..MultiplierThresholdTag::default()
    })]
}

static DYNAMIC: &[(&str, Builder)] = &[
    ("per #% @ effect on enemy", enemy_effect),
    ("per # total attributes", |c| {
        vec![ModTag::PerStat(PerStatTag {
            stat_list: ["Str", "Dex", "Int"].map(str::to_owned).to_vec(),
            div: c.nums.first().copied(),
            ..PerStatTag::default()
        })]
    }),
    ("per # strength", |c| per_stat_div("Str", c)),
    ("per # dexterity", |c| per_stat_div("Dex", c)),
    ("per # intelligence", |c| per_stat_div("Int", c)),
    ("per # of your lowest attribute", |c| {
        per_stat_div("LowestAttribute", c)
    }),
    ("per # unreserved maximum mana, up to #%", |c| {
        per_stat_div_limit("ManaUnreserved", c)
    }),
    ("per # unreserved maximum mana", |c| {
        per_stat_div("ManaUnreserved", c)
    }),
    ("per # maximum mana, up to #%", |c| {
        per_stat_div_limit("Mana", c)
    }),
    ("per # maximum mana", |c| per_stat_div("Mana", c)),
    ("per # evasion rating, up to #%", |c| {
        per_stat_div_limit("Evasion", c)
    }),
    ("per # maximum life", |c| per_stat_div("Life", c)),
    ("per # player maximum life", |c| {
        per_stat_div_actor("Life", "player", c)
    }),
    ("per # devotion", |c| per_stat_div("Devotion", c)),
    ("per #% of maximum mana they reserve", |c| {
        per_stat_div("ManaReservedPercent", c)
    }),
    ("per #% chance to block attack damage", |c| {
        per_stat_div("BlockChance", c)
    }),
    ("per #% chance to block spell damage", |c| {
        per_stat_div("SpellBlockChance", c)
    }),
    ("per # maximum energy shield on equipped helmet", |c| {
        per_stat_div("EnergyShieldOnHelmet", c)
    }),
    ("per # energy shield on equipped helmet", |c| {
        per_stat_div("EnergyShieldOnHelmet", c)
    }),
    ("per # evasion rating on equipped body armour", |c| {
        per_stat_div("EvasionOnBody Armour", c)
    }),
    ("per # evasion rating on body armour", |c| {
        per_stat_div("EvasionOnBody Armour", c)
    }),
    ("per # armour on equipped body armour", |c| {
        per_stat_div("ArmourOnBody Armour", c)
    }),
    ("for each nearby enemy, up to #%", |c| {
        mult_limit("NearbyEnemies", c)
    }),
    ("for each nearby enemy, up to a maximum of #%", |c| {
        mult_limit("NearbyEnemies", c)
    }),
    ("for each of your mines detonated recently, up to #%", |c| {
        mult_limit("MineDetonatedRecently", c)
    }),
    (
        "for each mine detonated recently, up to #% per second",
        |c| mult_limit("MineDetonatedRecently", c),
    ),
    ("for each mine detonated recently, up to #%", |c| {
        mult_limit("MineDetonatedRecently", c)
    }),
    ("per mine detonated recently, up to #% per second", |c| {
        mult_limit("MineDetonatedRecently", c)
    }),
    ("per mine detonated recently, up to #%", |c| {
        mult_limit("MineDetonatedRecently", c)
    }),
    (
        "per second you've been stationary, up to a maximum of #%",
        |c| mult_limit("StationarySeconds", c),
    ),
    ("per brand, up to a maximum of #%", |c| {
        vec![
            ModTag::multiplier("ActiveBrand"),
            ModTag::GlobalLimit {
                limit: c.nums.first().copied().unwrap_or_default(),
                key: "ChipAway".to_owned(),
            },
        ]
    }),
    ("per minion, up to a maximum of #%", |c| {
        mult_limit("SummonedMinion", c)
    }),
    ("per minion, up to #%", |c| mult_limit("SummonedMinion", c)),
    ("per # player levels", per_level_div),
    (
        "for each # total mana you have spent recently, up to #%",
        mana_spent_recently,
    ),
    ("per # mana spent recently, up to #%", mana_spent_recently),
    (
        "for each # total mana you have spent recently",
        mana_spent_recently,
    ),
    ("for each # total mana spent recently", mana_spent_recently),
    ("if you have at least # strength", |c| {
        stat_at_least("Str", c)
    }),
    ("while you have at least # strength", |c| {
        stat_at_least("Str", c)
    }),
    ("if you have at least # dexterity", |c| {
        stat_at_least("Dex", c)
    }),
    ("while you have at least # dexterity", |c| {
        stat_at_least("Dex", c)
    }),
    ("if you have at least # intelligence", |c| {
        stat_at_least("Int", c)
    }),
    ("while you have at least # intelligence", |c| {
        stat_at_least("Int", c)
    }),
    ("if you have at least # life masteries allocated", |c| {
        mult_at_least("AllocatedLifeMastery", c)
    }),
    ("if # @ items are equipped", influenced_items_at_least),
    ("while holding a @ or @", holding),
    ("while holding a @", holding),
    ("while affected by *", affected_by),
];

fn enemy_effect(caps: &Captures) -> Vec<ModTag> {
    let effect = caps.texts.first().map_or_default(|t| first_upper(t));
    vec![ModTag::Multiplier(MultiplierTag {
        var: format!("{effect}Effect"),
        actor: Some("enemy".to_owned()),
        div: caps.nums.first().copied(),
        ..MultiplierTag::default()
    })]
}

static FIXED_INDEX: LazyLock<PhraseIndex<F>> =
    LazyLock::new(|| PhraseIndex::new(&[TAGS, CONDITION_TAGS, MULTIPLIER_TAGS]));
static DYNAMIC_INDEX: LazyLock<TemplateIndex<Builder>> =
    LazyLock::new(|| TemplateIndex::new(&[DYNAMIC]));

/// Finds the best tag phrase, using the same ordering as [`PhraseIndex::scan`].
pub(super) fn scan_tag(line: &str) -> Option<TagMatch> {
    let fixed = FIXED_INDEX
        .scan(line)
        .map(|s| (s.start, s.end, spec_tags(s.entry), s.entry.aura));
    let dynamic = DYNAMIC_INDEX.anywhere(line).find_map(|(template, build)| {
        find_template(line, template, false)
            .map(|(caps, start, end)| (start, end, build(&caps), AuraWrap::None))
    });
    let (start, end, tags, aura) = [fixed, dynamic].into_iter().flatten().reduce(|a, b| {
        if b.0 < a.0 || (b.0 == a.0 && b.1 > a.1) {
            b
        } else {
            a
        }
    })?;
    Some(TagMatch {
        tags,
        aura,
        rest: cut(line, start, end),
    })
}
