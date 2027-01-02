//! Conditions of the player.

use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, actor_condition, any_actor_condition, any_condition, at_least, condition,
    enemy_condition, multiplier, stat_at_least, stat_at_least_stat,
};

phrases! {
    pub(in crate::mod_parser) static PLAYER |c| {
        "if you have shapeshifted to an animal form recently" =>
            Scope::default().tag(condition("ShapeshiftToAnimal")),
        "if you have shapeshifted to human form recently" =>
            Scope::default().tag(condition("ShapeshiftToHuman")),
        "if you have consumed an elemental infusion recently" =>
            Scope::default().tag(condition("InfusionConsumedRecently")),
        "if used while y?o?u?%s?a?r?e?%s?on low life" => Scope::default().tag(condition("LowLife")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on low life" => Scope::default().tag(condition("LowLife")),
        "on reaching low life" => Scope::default().tag(condition("LowLife")),
        "while you are missing runic ward" => Scope::default().tag(condition("MissingRunicWard")),
        "while missing runic ward" => Scope::default().tag(condition("MissingRunicWard")),
        "while you have no runic ward" => Scope::default().tag(condition("NoRunicWard")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on low runic ward" =>
            Scope::default().tag(condition("LowRunicWard")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?not on low life" =>
            Scope::default().tag(condition("LowLife").negated()),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on low mana" => Scope::default().tag(condition("LowMana")),
        "if y?o?u?%s?a?r?e?%s?on low mana" => Scope::default().tag(condition("LowMana")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?not on low mana" =>
            Scope::default().tag(condition("LowMana").negated()),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on full life" =>
            Scope::default().tag(condition("FullLife")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on full mana" =>
            Scope::default().tag(condition("FullMana")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?not on full life" =>
            Scope::default().tag(condition("FullLife").negated()),
        "wh[ie][ln]e? no life is reserved" =>
            Scope::default().tag(stat_at_least("LifeReserved", 0.0).upper()),
        "wh[ie][ln]e? no mana is reserved" =>
            Scope::default().tag(stat_at_least("ManaReserved", 0.0).upper()),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on low energy shield" =>
            Scope::default().tag(condition("LowEnergyShield")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?on full energy shield" =>
            Scope::default().tag(condition("FullEnergyShield")),
        "wh[ie][ln]e? y?o?u?%s?a?r?e?%s?not on full energy shield" =>
            Scope::default().tag(condition("FullEnergyShield").negated()),
        "wh[ie][ln]e? you have energy shield" =>
            Scope::default().tag(condition("HaveEnergyShield")),
        "wh[ie][ln]e? you have no energy shield" =>
            Scope::default().tag(condition("HaveEnergyShield").negated()),
        "if you have energy shield" => Scope::default().tag(condition("HaveEnergyShield")),
        "if you have no energy shield" =>
            Scope::default().tag(condition("HaveEnergyShield").negated()),
        "while stationary" => Scope::default().tag(condition("Stationary")),
        "while you are stationary" => Scope::default().tag(actor_condition("player", "Stationary")),
        "while moving" => Scope::default().tag(condition("Moving")),
        "while sprinting" => Scope::default().tag(condition("Sprinting")),
        "while channelling" => Scope::default().tag(condition("Channelling")),
        "while channelling snipe" => Scope::default().tag(condition("Channelling")),
        "after channelling for (%d+) seconds?" =>
            Scope::default().tag(at_least("ChannellingTime", c.num(1))),
        "if you've been channelling for at least (%d+) seconds?" =>
            Scope::default().tag(at_least("ChannellingTime", c.num(1))),
        "if you've inflicted exposure recently" =>
            Scope::default().tag(condition("AppliedExposureRecently")),
        "while you have no power charges" =>
            Scope::default().tag(stat_at_least("PowerCharges", 0.0).upper()),
        "while you have no frenzy charges" =>
            Scope::default().tag(stat_at_least("FrenzyCharges", 0.0).upper()),
        "while you have no endurance charges" =>
            Scope::default().tag(stat_at_least("EnduranceCharges", 0.0).upper()),
        "while you have a power charge" => Scope::default().tag(stat_at_least("PowerCharges", 1.0)),
        "while you have a frenzy charge" =>
            Scope::default().tag(stat_at_least("FrenzyCharges", 1.0)),
        "while you have an endurance charge" =>
            Scope::default().tag(stat_at_least("EnduranceCharges", 1.0)),
        "while at maximum power charges" =>
            Scope::default().tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
        "while at maximum frenzy charges" =>
            Scope::default().tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        "while on full frenzy charges" =>
            Scope::default().tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        "while at maximum endurance charges" =>
            Scope::default().tag(stat_at_least_stat("EnduranceCharges", "EnduranceChargesMax")),
        "while at maximum satiated" =>
            Scope::default().tag(condition("HaveMaximumSatiated")),
        "while at maximum rage" => Scope::default().tag(condition("HaveMaximumRage")),
        "while at maximum fortification" =>
            Scope::default().tag(condition("HaveMaximumFortification")),
        "while you have at least (%d+) crab barriers" =>
            Scope::default().tag(stat_at_least("CrabBarriers", c.num(1))),
        "while you have at least (%d+) fortification" =>
            Scope::default().tag(stat_at_least("FortificationStacks", c.num(1))),
        "while you have at least (%d+) total endurance, frenzy and power charges" =>
            Scope::default().tag(at_least("TotalCharges", c.num(1))),
        "while you have a totem" => Scope::default().tag(condition("HaveTotem")),
        "while you have at least one nearby ally" =>
            Scope::default().tag(at_least("NearbyAlly", 1.0)),
        "while you have an ally in your presence" =>
            Scope::default().tag(at_least("NearbyAlly", 1.0)),
        "while your companion is in your presence" =>
            Scope::default().tag(condition("CompanionInPresence")),
        "while a buried blade is in your presence" =>
            Scope::default().tag(at_least("BuriedBladesInPresence", 1.0)),
        "while at least (%d+) buried blades are in your presence" =>
            Scope::default().tag(at_least("BuriedBladesInPresence", c.num(1))),
        "per buried blade in your presence" =>
            Scope::default().tag(multiplier("BuriedBladesInPresence")),
        "while you have a linked target" => Scope::default().tag(at_least("LinkedTargets", 1.0)),
        "while you have fortify" => Scope::default().tag(condition("Fortified")),
        "while you have phasing" => Scope::default().tag(condition("Phasing")),
        "if you[' ]h?a?ve suppressed spell damage recently" =>
            Scope::default().tag(condition("SuppressedRecently")),
        "while you have elusive" => Scope::default().tag(condition("Elusive")),
        "while physical aegis is depleted" =>
            Scope::default().tag(condition("PhysicalAegisDepleted")),
        "during onslaught" => Scope::default().tag(condition("Onslaught")),
        "while you have onslaught" => Scope::default().tag(condition("Onslaught")),
        "while phasing" => Scope::default().tag(condition("Phasing")),
        "while dodge rolling" => Scope::default().tag(condition("InDodgeRoll")),
        "while you have tailwind" => Scope::default().tag(at_least("Tailwind", 1.0)),
        "while elusive" => Scope::default().tag(condition("Elusive")),
        "gain elusive" => Scope::default().tag(any_condition(&["CanBeElusive", "Elusive"])),
        "while you have arcane surge" => Scope::default().tag(condition("AffectedByArcaneSurge")),
        "while you have a soul" => Scope::default().tag(at_least("SoulEater", 1.0)),
        "per soul" => Scope::default().tag(multiplier("SoulEater")),
        "while you have cat's stealth" => Scope::default().tag(condition("AffectedByCat'sStealth")),
        "while in stealth" => Scope::default().tag(condition("InStealth")),
        "if stealth has broken recently" =>
            Scope::default().tag(condition("StealthBrokenRecently")),
        "while you have cat's agility" => Scope::default().tag(condition("AffectedByCat'sAgility")),
        "while you have avian's might" => Scope::default().tag(condition("AffectedByAvian'sMight")),
        "while you have avian's flight" =>
            Scope::default().tag(condition("AffectedByAvian'sFlight")),
        "while affected by aspect of the cat" => Scope::default()
            .tag(any_condition(&["AffectedByCat'sStealth", "AffectedByCat'sAgility"])),
        "while affected by a non%-vaal guard skill" =>
            Scope::default().tag(condition("AffectedByNonVaalGuardSkill")),
        "if a non%-vaal guard buff was lost recently" =>
            Scope::default().tag(condition("LostNonVaalBuffRecently")),
        "while affected by a guard skill buff" =>
            Scope::default().tag(condition("AffectedByGuardSkill")),
        "while affected by a herald" => Scope::default().tag(condition("AffectedByHerald")),
        "while fortified" => Scope::default().tag(condition("Fortified")),
        "while in blood stance" => Scope::default().tag(condition("BloodStance")),
        "while in sand stance" => Scope::default().tag(condition("SandStance")),
        "while you have a bestial minion" => Scope::default().tag(condition("HaveBestialMinion")),
        "while you have infusion" => Scope::default().tag(condition("InfusionActive")),
        "while focus?sed" => Scope::default().tag(condition("Focused")),
        "while leeching" => Scope::default().tag(condition("Leeching")),
        "while leeching life" => Scope::default().tag(condition("LeechingLife")),
        "while leeching energy shield" => Scope::default().tag(condition("LeechingEnergyShield")),
        "while leeching mana" => Scope::default().tag(condition("LeechingMana")),
        "while you have an active charm" => Scope::default().tag(condition("UsingCharm")),
        "while using a flask" => Scope::default().tag(condition("UsingFlask")),
        "during effect" => Scope::default().tag(condition("UsingFlask")),
        "during flask effect" => Scope::default().tag(condition("UsingFlask")),
        "during any flask effect" => Scope::default().tag(condition("UsingFlask")),
        "while under no flask effects" => Scope::default().tag(condition("UsingFlask").negated()),
        "during effect of any mana flask" => Scope::default().tag(condition("UsingManaFlask")),
        "during any mana flask effect" => Scope::default().tag(condition("UsingManaFlask")),
        "during effect of any life flask" => Scope::default().tag(condition("UsingLifeFlask")),
        "during any life flask effect" => Scope::default().tag(condition("UsingLifeFlask")),
        "if you[' ]h?a?ve used a flask in the past %d+ seconds?" =>
            Scope::default().tag(any_condition(&["UsingFlask", "UsedManaFlaskInPast8Sec"])),
        "if you[' ]h?a?ve used a life flask in the past %d+ seconds?" =>
            Scope::default().tag(condition("UsingLifeFlask")),
        "if you[' ]h?a?ve used a mana flask in the past %d+ seconds?" =>
            Scope::default().tag(any_condition(&["UsingManaFlask", "UsedManaFlaskInPast8Sec"])),
        "if you[' ]h?a?ve used a mana flask recently" =>
            Scope::default().tag(condition("UsingManaFlask")),
        "while you have no life flask uses left" =>
            Scope::default().tag(condition("NoLifeFlaskUsesLeft")),
        "during effect of any life or mana flask" =>
            Scope::default().tag(any_condition(&["UsingManaFlask", "UsingLifeFlask"])),
        "while on consecrated ground" => Scope::default().tag(condition("OnConsecratedGround")),
        "while on caustic ground" => Scope::default().tag(condition("OnCausticGround")),
        "when you create consecrated ground" => Scope::default(),
        "on burning ground" => Scope::default().tag(condition("OnBurningGround")),
        "while on burning ground" => Scope::default().tag(condition("OnBurningGround")),
        "on chilled ground" => Scope::default().tag(condition("OnChilledGround")),
        "on shocked ground" => Scope::default().tag(condition("OnShockedGround")),
        "while in a caustic cloud" => Scope::default().tag(condition("OnCausticCloud")),
        "while blinded" =>
            Scope::default().tag(condition("Blinded")).tag(condition("CannotBeBlinded").negated()),
        "while burning" => Scope::default().tag(condition("Burning")),
        "while ignited" => Scope::default().tag(condition("Ignited")),
        "while you are ignited" => Scope::default().tag(condition("Ignited")),
        "while on ignited ground" => Scope::default().tag(condition("OnIgnitedGround")),
        "while chilled" => Scope::default().tag(condition("Chilled")),
        "while you are chilled" => Scope::default().tag(condition("Chilled")),
        "while on chilled ground" => Scope::default().tag(condition("OnChilledGround")),
        "while frozen" => Scope::default().tag(condition("Frozen")),
        "while shocked" => Scope::default().tag(condition("Shocked")),
        "while you are shocked" => Scope::default().tag(condition("Shocked")),
        "while on shocked ground" => Scope::default().tag(condition("OnShockedGround")),
        "while you are bleeding" => Scope::default().tag(condition("Bleeding")),
        "while not ignited, frozen or shocked" =>
            Scope::default().tag(any_condition(&["Ignited", "Frozen", "Shocked"]).negated()),
        "while bleeding" => Scope::default().tag(condition("Bleeding")),
        "while poisoned" => Scope::default().tag(condition("Poisoned")),
        "while you are poisoned" => Scope::default().tag(condition("Poisoned")),
        "while cursed" => Scope::default().tag(condition("Cursed")),
        "while not cursed" => Scope::default().tag(condition("Cursed").negated()),
        "while affected by any damaging ailment" =>
            Scope::default().tag(any_condition(&["Poisoned", "Ignited", "Bleeding"])),
        "while affected by an ailment" => Scope::default()
            .tag(any_condition(&["Bleeding", "Poisoned", "Ignited", "Chilled", "Frozen", "Shocked", "Electrocuted"])),
        "while there is only one nearby enemy" => Scope::default()
            .tag(multiplier("NearbyEnemies").limit(1.0))
            .tag(condition("OnlyOneNearbyEnemy")),
        "while t?h?e?r?e? ?i?s? ?a rare or unique enemy i?s? ?nearby" => Scope::default()
            .tag(any_actor_condition("enemy", &["NearbyRareOrUniqueEnemy", "RareOrUnique"])),
        "while a rare or unique enemy is in your presence" => Scope::default()
            .tag(any_actor_condition("enemy", &["NearbyRareOrUniqueEnemy", "RareOrUnique"])),
        "while a single rare or unique enemy is in your presence" => Scope::default()
            .tag(at_least("NearbyRareOrUniqueEnemies", 1.0))
            .tag(condition("AtMostOneNearbyRareOrUniqueEnemy")),
        "against enemies that have exited your presence recently" =>
            Scope::default().tag(enemy_condition("ExitedPresenceRecently")),
        "against enemies that have entered your presence recently" =>
            Scope::default().tag(enemy_condition("EnteredPresenceRecently")),
        "if you[' ]h?a?ve been stunned recently" =>
            Scope::default().tag(condition("StunnedRecently")),
        "if you[' ]h?a?ve been heavy stunned recently" =>
            Scope::default().tag(condition("StunnedRecently")),
        "if you haven't been stunned recently" =>
            Scope::default().tag(condition("StunnedRecently").negated()),
        "if you[' ]h?a?ve hit recently" => Scope::default().tag(condition("HitRecently")),
        "if you[' ]h?a?ve hit an enemy recently" => Scope::default().tag(condition("HitRecently")),
        "if you[' ]h?a?ve hit with your main hand weapon recently" =>
            Scope::default().tag(condition("HitRecentlyWithWeapon")),
        "if you[' ]h?a?ve hit with your off hand weapon recently" => Scope::default()
            .tag(condition("HitRecentlyWithWeapon"))
            .tag(condition("DualWielding")),
        "if you[' ]h?a?ve hit a cursed enemy recently" =>
            Scope::default().tag(condition("HitRecently")).tag(enemy_condition("Cursed")),
        "if you[' ]h?a?ve dealt a projectile attack hit in the past eight seconds" =>
            Scope::default().tag(condition("HitProjectileRecently")),
        "if you[' ]h?a?ve dealt a melee hit in the past eight seconds" =>
            Scope::default().tag(condition("HitMeleeRecently")),
        "if you[' ]h?a?ve hit an enemy with a melee attack recently" =>
            Scope::default().tag(condition("HitMeleeRecently")),
        "if you[' ]h?a?ve triggered a skill recently" =>
            Scope::default().tag(condition("TriggeredSkillRecently")),
        "when you or your totems hit an enemy with a spell" =>
            Scope::default().tag(any_condition(&["HitSpellRecently", "TotemsHitSpellRecently"])),
        "on hit with spells" => Scope::default().tag(condition("HitSpellRecently")),
        "if you[' ]h?a?ve crit recently" => Scope::default().tag(condition("CritRecently")),
        "if you[' ]h?a?ve dealt a critical hit recently" =>
            Scope::default().tag(condition("CritRecently")),
        "when you deal a critical hit" => Scope::default().tag(condition("CritRecently")),
    }
}
