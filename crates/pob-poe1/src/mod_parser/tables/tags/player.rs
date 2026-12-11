//! Phrases that depend on the state of the player.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{
    TagFields, actor_cond, any_cond, any_enemy_cond, cond, mult, mult_at_least, no_cond, not_cond,
    stat_at_least, stat_at_least_stat, stat_at_most, stat_at_most_stat,
};
use crate::mod_parser::text::title;

use crate::mod_parser::parse::PartEntry;

pub(in crate::mod_parser) static PLAYER: &[PartEntry] = &[
    // Player status conditions
    ("if used while on low life", |_| part().tag(cond("LowLife"))),
    ("wh[ie][ln]e? on low life", |_| part().tag(cond("LowLife"))),
    ("on reaching low life", |_| part().tag(cond("LowLife"))),
    ("wh[ie][ln]e? not on low life", |_| {
        part().tag(not_cond("LowLife"))
    }),
    ("wh[ie][ln]e? on low mana", |_| part().tag(cond("LowMana"))),
    ("wh[ie][ln]e? not on low mana", |_| {
        part().tag(not_cond("LowMana"))
    }),
    ("wh[ie][ln]e? on full life", |_| {
        part().tag(cond("FullLife"))
    }),
    ("wh[ie][ln]e? not on full life", |_| {
        part().tag(not_cond("FullLife"))
    }),
    ("wh[ie][ln]e? no life is reserved", |_| {
        part().tag(stat_at_most("LifeReserved", 0.0))
    }),
    ("wh[ie][ln]e? no mana is reserved", |_| {
        part().tag(stat_at_most("ManaReserved", 0.0))
    }),
    ("wh[ie][ln]e? on full energy shield", |_| {
        part().tag(cond("FullEnergyShield"))
    }),
    ("wh[ie][ln]e? not on full energy shield", |_| {
        part().tag(not_cond("FullEnergyShield"))
    }),
    ("wh[ie][ln]e? you have energy shield", |_| {
        part().tag(cond("HaveEnergyShield"))
    }),
    ("wh[ie][ln]e? you have no energy shield", |_| {
        part().tag(not_cond("HaveEnergyShield"))
    }),
    ("if you have energy shield", |_| {
        part().tag(cond("HaveEnergyShield"))
    }),
    ("while stationary", |_| part().tag(cond("Stationary"))),
    ("while you are stationary", |_| {
        part().tag(actor_cond("player", "Stationary"))
    }),
    ("while moving", |_| part().tag(cond("Moving"))),
    ("while channelling", |_| part().tag(cond("Channelling"))),
    ("while channelling snipe", |_| {
        part().tag(cond("Channelling"))
    }),
    ("after channelling for (%d+) seconds?", |c| {
        part().tag(mult_at_least("ChannellingTime", c.num(1)))
    }),
    (
        "if you've been channelling for at least (%d+) seconds?",
        |c| part().tag(mult_at_least("ChannellingTime", c.num(1))),
    ),
    ("if you've inflicted exposure recently", |_| {
        part().tag(cond("AppliedExposureRecently"))
    }),
    ("while you have no power charges", |_| {
        part().tag(stat_at_most("PowerCharges", 0.0))
    }),
    ("while you have no frenzy charges", |_| {
        part().tag(stat_at_most("FrenzyCharges", 0.0))
    }),
    ("while you have no endurance charges", |_| {
        part().tag(stat_at_most("EnduranceCharges", 0.0))
    }),
    ("while you have a power charge", |_| {
        part().tag(stat_at_least("PowerCharges", 1.0))
    }),
    ("while you have a frenzy charge", |_| {
        part().tag(stat_at_least("FrenzyCharges", 1.0))
    }),
    ("while you have an endurance charge", |_| {
        part().tag(stat_at_least("EnduranceCharges", 1.0))
    }),
    ("while at maximum power charges", |_| {
        part().tag(stat_at_least_stat("PowerCharges", "PowerChargesMax"))
    }),
    ("while at maximum frenzy charges", |_| {
        part().tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax"))
    }),
    ("while on full frenzy charges", |_| {
        part().tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax"))
    }),
    ("while at maximum endurance charges", |_| {
        part().tag(stat_at_least_stat(
            "EnduranceCharges",
            "EnduranceChargesMax",
        ))
    }),
    ("while at minimum endurance charges", |_| {
        part().tag(stat_at_most_stat("EnduranceCharges", "EnduranceChargesMin"))
    }),
    ("while at minimum power charges", |_| {
        part().tag(stat_at_most_stat("PowerCharges", "PowerChargesMin"))
    }),
    ("while at minimum frenzy charges", |_| {
        part().tag(stat_at_most_stat("FrenzyCharges", "FrenzyChargesMin"))
    }),
    ("while at maximum rage", |_| {
        part().tag(cond("HaveMaximumRage"))
    }),
    ("while at maximum fortification", |_| {
        part().tag(cond("HaveMaximumFortification"))
    }),
    ("while you have at least (%d+) crab barriers", |c| {
        part().tag(stat_at_least("CrabBarriers", c.num(1)))
    }),
    ("while you have at least (%d+) fortification", |c| {
        part().tag(stat_at_least("FortificationStacks", c.num(1)))
    }),
    (
        "while you have at least (%d+) total endurance, frenzy and power charges",
        |c| part().tag(mult_at_least("TotalCharges", c.num(1))),
    ),
    ("while you have a totem", |_| part().tag(cond("HaveTotem"))),
    ("while you have at least one nearby ally", |_| {
        part().tag(mult_at_least("NearbyAlly", 1.0))
    }),
    ("while you have a linked target", |_| {
        part().tag(mult_at_least("LinkedTargets", 1.0))
    }),
    ("while you have fortify", |_| part().tag(cond("Fortified"))),
    ("while you have phasing", |_| part().tag(cond("Phasing"))),
    ("while you have unbroken ward", |_| {
        part().tag(cond("UnbrokenWard"))
    }),
    ("while your ward is broken", |_| {
        part().tag(not_cond("UnbrokenWard"))
    }),
    ("if you[' ]h?a?ve suppressed spell damage recently", |_| {
        part().tag(cond("SuppressedRecently"))
    }),
    ("while you have elusive", |_| part().tag(cond("Elusive"))),
    ("while physical aegis is depleted", |_| {
        part().tag(cond("PhysicalAegisDepleted"))
    }),
    ("during onslaught", |_| part().tag(cond("Onslaught"))),
    ("while you have onslaught", |_| {
        part().tag(cond("Onslaught"))
    }),
    ("while phasing", |_| part().tag(cond("Phasing"))),
    ("while you have tailwind", |_| part().tag(cond("Tailwind"))),
    ("while elusive", |_| part().tag(cond("Elusive"))),
    ("gain elusive", |_| {
        part().tag(any_cond(&["CanBeElusive", "Elusive"]))
    }),
    ("while you have arcane surge", |_| {
        part().tag(cond("AffectedByArcaneSurge"))
    }),
    ("while you have cat's stealth", |_| {
        part().tag(cond("AffectedByCat'sStealth"))
    }),
    ("while you have cat's agility", |_| {
        part().tag(cond("AffectedByCat'sAgility"))
    }),
    ("while you have avian's might", |_| {
        part().tag(cond("AffectedByAvian'sMight"))
    }),
    ("while you have avian's flight", |_| {
        part().tag(cond("AffectedByAvian'sFlight"))
    }),
    ("while affected by aspect of the cat", |_| {
        part().tag(any_cond(&[
            "AffectedByCat'sStealth",
            "AffectedByCat'sAgility",
        ]))
    }),
    ("while affected by a non%-vaal guard skill", |_| {
        part().tag(cond("AffectedByNonVaalGuardSkill"))
    }),
    ("if a non%-vaal guard buff was lost recently", |_| {
        part().tag(cond("LostNonVaalBuffRecently"))
    }),
    ("while affected by a guard skill buff", |_| {
        part().tag(cond("AffectedByGuardSkill"))
    }),
    ("while affected by a herald", |_| {
        part().tag(cond("AffectedByHerald"))
    }),
    ("while fortified", |_| part().tag(cond("Fortified"))),
    ("while in blood stance", |_| part().tag(cond("BloodStance"))),
    ("while in sand stance", |_| part().tag(cond("SandStance"))),
    ("while you have a bestial minion", |_| {
        part().tag(cond("HaveBestialMinion"))
    }),
    ("while you have infusion", |_| {
        part().tag(cond("InfusionActive"))
    }),
    ("while focus?sed", |_| part().tag(cond("Focused"))),
    ("while leeching", |_| part().tag(cond("Leeching"))),
    ("while leeching life", |_| part().tag(cond("LeechingLife"))),
    ("while leeching energy shield", |_| {
        part().tag(cond("LeechingEnergyShield"))
    }),
    ("while leeching mana", |_| part().tag(cond("LeechingMana"))),
    ("while using a flask", |_| part().tag(cond("UsingFlask"))),
    ("during effect", |_| part().tag(cond("UsingFlask"))),
    ("during flask effect", |_| part().tag(cond("UsingFlask"))),
    ("during any flask effect", |_| {
        part().tag(cond("UsingFlask"))
    }),
    ("while under no flask effects", |_| {
        part().tag(not_cond("UsingFlask"))
    }),
    ("while affected by no flasks", |_| {
        part().tag(not_cond("UsingFlask"))
    }),
    ("during effect of any mana flask", |_| {
        part().tag(cond("UsingManaFlask"))
    }),
    ("during effect of any life flask", |_| {
        part().tag(cond("UsingLifeFlask"))
    }),
    ("if you've used a life flask in the past 10 seconds", |_| {
        part().tag(cond("UsingLifeFlask"))
    }),
    ("if you've used a mana flask in the past 10 seconds", |_| {
        part().tag(cond("UsingManaFlask"))
    }),
    ("during effect of any life or mana flask", |_| {
        part().tag(any_cond(&["UsingManaFlask", "UsingLifeFlask"]))
    }),
    ("while you have an active tincture", |_| {
        part().tag(cond("UsingTincture"))
    }),
    ("while you have a tincture active", |_| {
        part().tag(cond("UsingTincture"))
    }),
    ("with at least one (%w+) grafted to you", |c| {
        part().tag(cond(&format!("Using{}", title(c.text(1)))))
    }),
    ("while on consecrated ground", |_| {
        part().tag(cond("OnConsecratedGround"))
    }),
    ("while on caustic ground", |_| {
        part().tag(cond("OnCausticGround"))
    }),
    ("when you create consecrated ground", |_| part()),
    ("on burning ground", |_| part().tag(cond("OnBurningGround"))),
    ("while on burning ground", |_| {
        part().tag(cond("OnBurningGround"))
    }),
    ("on chilled ground", |_| part().tag(cond("OnChilledGround"))),
    ("on shocked ground", |_| part().tag(cond("OnShockedGround"))),
    ("while in a caustic cloud", |_| {
        part().tag(cond("OnCausticCloud"))
    }),
    ("while blinde?d?", |_| {
        part().tag(cond("Blinded")).tag(not_cond("CannotBeBlinded"))
    }),
    ("while burning", |_| part().tag(cond("Burning"))),
    ("while ignited", |_| part().tag(cond("Ignited"))),
    ("while you are ignited", |_| part().tag(cond("Ignited"))),
    ("while chilled", |_| part().tag(cond("Chilled"))),
    ("while you are chilled", |_| part().tag(cond("Chilled"))),
    ("while frozen", |_| part().tag(cond("Frozen"))),
    ("while shocked", |_| part().tag(cond("Shocked"))),
    ("while you are shocked", |_| part().tag(cond("Shocked"))),
    ("while you are bleeding", |_| part().tag(cond("Bleeding"))),
    ("while not ignited, frozen or shocked", |_| {
        part().tag(no_cond(&["Ignited", "Frozen", "Shocked"]))
    }),
    ("while bleeding", |_| part().tag(cond("Bleeding"))),
    ("while poisoned", |_| part().tag(cond("Poisoned"))),
    ("wh[ei][nl][ e] ?you are poisoned", |_| {
        part().tag(cond("Poisoned"))
    }),
    ("while cursed", |_| part().tag(cond("Cursed"))),
    ("while not cursed", |_| part().tag(not_cond("Cursed"))),
    ("while there is only one nearby enemy", |_| {
        part()
            .tag(mult("NearbyEnemies").limit(1.0))
            .tag(cond("OnlyOneNearbyEnemy"))
    }),
    ("while at least (%d+) enemies are nearby", |c| {
        part().tag(mult_at_least("NearbyEnemies", c.num(1)))
    }),
    (
        "while t?h?e?r?e? ?i?s? ?a rare or unique enemy i?s? ?nearby",
        |_| part().tag(any_enemy_cond(&["NearbyRareOrUniqueEnemy", "RareOrUnique"])),
    ),
];
