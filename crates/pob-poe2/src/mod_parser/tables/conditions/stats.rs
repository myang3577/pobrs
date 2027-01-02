//! Phrases that scale a modifier with a stat, or need a stat.

use pob_core::mod_db::KeywordFlags;

use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, at_least, condition, global_limit, per_stat, per_stats, percent_stat, stat_at_least,
    stats_at_least,
};

phrases! {
    pub(in crate::mod_parser) static STATS |c| {
        "per (%d+)%% of maximum mana they reserve" =>
            Scope::default().tag(per_stat("ManaReservedPercent").div(c.num(1))),
        "per strength" => Scope::default().tag(per_stat("Str")),
        "per dexterity" => Scope::default().tag(per_stat("Dex")),
        "per intelligence" => Scope::default().tag(per_stat("Int")),
        "per (%d+) strength" => Scope::default().tag(per_stat("Str").div(c.num(1))),
        "per (%d+) dexterity" => Scope::default().tag(per_stat("Dex").div(c.num(1))),
        "per (%d+) dexterity, up to a maximum of (%d+)%%" =>
            Scope::default().tag(per_stat("Dex").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) intelligence" => Scope::default().tag(per_stat("Int").div(c.num(1))),
        "for every (%d+) intelligence" => Scope::default().tag(per_stat("Int").div(c.num(1))),
        "per (%d+) total attributes" =>
            Scope::default().tag(per_stats(&["Str", "Dex", "Int"]).div(c.num(1))),
        "per (%d+) of your lowest attribute" =>
            Scope::default().tag(per_stat("LowestAttribute").div(c.num(1))),
        "per (%d+) reserved life" => Scope::default().tag(per_stat("LifeReserved").div(c.num(1))),
        "per (%d+) unreserved maximum mana" =>
            Scope::default().tag(per_stat("ManaUnreserved").div(c.num(1))),
        "per (%d+) unreserved maximum mana, up to (%d+)%%" => Scope::default()
            .tag(per_stat("ManaUnreserved").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) armour" => Scope::default().tag(per_stat("Armour").div(c.num(1))),
        "per (%d+) evasion rating" => Scope::default().tag(per_stat("Evasion").div(c.num(1))),
        "per (%d+) evasion rating, up to (%d+)%%" =>
            Scope::default().tag(per_stat("Evasion").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) maximum energy shield" =>
            Scope::default().tag(per_stat("EnergyShield").div(c.num(1))),
        "per (%d+) maximum life" => Scope::default().tag(per_stat("Life").div(c.num(1))),
        "per (%d+) life" => Scope::default().tag(per_stat("Life").div(c.num(1))),
        "per (%d+) current life" => Scope::default().tag(per_stat("LifeUnreserved").div(c.num(1))),
        "per (%d+) of maximum life or maximum mana, whichever is lower" =>
            Scope::default().tag(per_stat("LowestOfMaximumLifeAndMaximumMana").div(c.num(1))),
        "per (%d+) player maximum life" =>
            Scope::default().tag(per_stat("Life").actor("parent").div(c.num(1))),
        "per (%d+) life cost" => Scope::default().tag(per_stat("LifeCost").div(c.num(1))),
        "per (%d+) runic ward cost" => Scope::default().tag(per_stat("WardCost").div(c.num(1))),
        "per (%d+) maximum runic ward" => Scope::default().tag(per_stat("Ward").div(c.num(1))),
        "per (%d+) maximum mana" => Scope::default().tag(per_stat("Mana").div(c.num(1))),
        "per (%d+) maximum mana, up to (%d+)%%" =>
            Scope::default().tag(per_stat("Mana").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) maximum mana, up to a maximum of (%d+)%%" =>
            Scope::default().tag(per_stat("Mana").div(c.num(1)).limit(c.num(2)).limit_total()),
        "equal to (%d+)%% of maximum life" => Scope::default().tag(percent_stat("Life", c.num(1))),
        "equal to (%d+)%% of (y?o?u?r? ?) maximum mana" =>
            Scope::default().tag(percent_stat("Mana", c.num(1))),
        "equal to (%d+)%% of (i?t?e?m? ?)armour on equipped body armour" =>
            Scope::default().tag(percent_stat("ArmourOnBody Armour", c.num(1))),
        "per (%d+) spirit" => Scope::default().tag(per_stat("Spirit").div(c.num(1))),
        "per (%d+) spirit, up to a maximum of (%d+)%%" =>
            Scope::default().tag(per_stat("Spirit").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) unreserved nightguard" =>
            Scope::default().tag(per_stat("UnreservedNightguard").div(c.num(1))),
        "per (%d+) accuracy rating" => Scope::default().tag(per_stat("Accuracy").div(c.num(1))),
        "per (%d+) accuracy rating, up to (%d+)%%" =>
            Scope::default().tag(per_stat("Accuracy").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+)%% block chance" => Scope::default().tag(per_stat("BlockChance").div(c.num(1))),
        "per (%d+)%% chance to block" =>
            Scope::default().tag(per_stat("BlockChance").div(c.num(1))),
        "per (%d+)%% chance to block on equipped shield" =>
            Scope::default().tag(per_stat("ShieldBlockChance").div(c.num(1))),
        "per (%d+)%% chance to block attack damage" =>
            Scope::default().tag(per_stat("BlockChance").div(c.num(1))),
        "per (%d+)%% chance to block spell damage" =>
            Scope::default().tag(per_stat("SpellBlockChance").div(c.num(1))),
        "per (%d+)%% chance to deflect that hit" =>
            Scope::default().tag(per_stat("DeflectChance").div(c.num(1))),
        "per (%d+) of the lowest of armour and evasion rating" =>
            Scope::default().tag(per_stat("LowestOfArmourAndEvasion").div(c.num(1))),
        "per (%d+) maximum energy shield on equipped helmet" =>
            Scope::default().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)energy shield on equipped helmet" =>
            Scope::default().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1))),
        "per (%d+) maximum energy shield on helmet" =>
            Scope::default().tag(per_stat("EnergyShieldOnHelmet").div(c.num(1))),
        "per (%d+) item evasion rating on equipped helmet" =>
            Scope::default().tag(per_stat("EvasionOnHelmet").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)evasion rating on body armour" =>
            Scope::default().tag(per_stat("EvasionOnBody Armour").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)evasion r?a?t?i?n?g? ?on equipped body armour" =>
            Scope::default().tag(per_stat("EvasionOnBody Armour").div(c.num(1))),
        "for every (%d+) (i?t?e?m? ?)evasion rating on equipped body armour" =>
            Scope::default().tag(per_stat("EvasionOnBody Armour").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)evasion rating on equipped armour items" =>
            Scope::default().tag(per_stat("EvasionOnAllArmourItems").div(c.num(1))),
        "per (%d+) t?o?t?a?l? ?(i?t?e?m? ?)armour on equipped armour items" =>
            Scope::default().tag(per_stat("ArmourOnAllArmourItems").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)energy shield on equipped armour items" =>
            Scope::default().tag(per_stat("EnergyShieldOnAllArmourItems").div(c.num(1))),
        "for every (%d+) (i?t?e?m? ?)energy shield on equipped body armour" =>
            Scope::default().tag(per_stat("EnergyShieldOnBody Armour").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)armour on equipped shield" => Scope::default()
            .tag(per_stat("ArmourOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingShield")),
        "per (%d+) (i?t?e?m? ?)armour [ao][nr]d? evasion r?a?t?i?n?g? ?on shield" =>
            Scope::default()
                .tag(per_stats(&["ArmourOnWeapon 2", "EvasionOnWeapon 2"]).div(c.num(1)))
                .tag(condition("UsingShield")),
        "per (%d+) (i?t?e?m? ?)armour [ao][nr]d? evasion r?a?t?i?n?g? ?on equipped shield" =>
            Scope::default()
                .tag(per_stats(&["ArmourOnWeapon 2", "EvasionOnWeapon 2"]).div(c.num(1)))
                .tag(condition("UsingShield")),
        "per (%d+) (i?t?e?m? ?)evasion r?a?t?i?n?g? ?on equipped shield" => Scope::default()
            .tag(per_stat("EvasionOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingShield")),
        "per (%d+) maximum energy shield on equipped shield" => Scope::default()
            .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingShield")),
        "per (%d+) maximum energy shield on shield" => Scope::default()
            .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingShield")),
        "per (%d+) (i?t?e?m? ?)energy shield on equipped focus" => Scope::default()
            .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingFocus")),
        "per (%d+) (i?t?e?m? ?)energy shield on equipped shield" => Scope::default()
            .tag(per_stat("EnergyShieldOnWeapon 2").div(c.num(1)))
            .tag(condition("UsingShield")),
        "per (%d+) (i?t?e?m? ?)energy shield on equipped boots" =>
            Scope::default().tag(per_stat("EnergyShieldOnBoots").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)evasion on equipped boots" =>
            Scope::default().tag(per_stat("EvasionOnBoots").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)evasion on boots" =>
            Scope::default().tag(per_stat("EvasionOnBoots").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)armour on equipped gloves" =>
            Scope::default().tag(per_stat("ArmourOnGloves").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)armour on equipped helmet" =>
            Scope::default().tag(per_stat("ArmourOnHelmet").div(c.num(1))),
        "per (%d+) (i?t?e?m? ?)armour on gloves" =>
            Scope::default().tag(per_stat("ArmourOnHelmet").div(c.num(1))),
        "for each of your empty charm slots" => Scope::default().tag(per_stat("EmptyCharms")),
        "per (%d+)%% (%a+) resistance" => Scope::default()
            .tag(per_stat(&format!("{}Resist", capitalize(c.text(2)))).div(c.num(1))),
        "per (%d+)%% capped (%a+) resistance" => Scope::default()
            .tag(per_stat(&format!("{}Resist", capitalize(c.text(2)))).div(c.num(1))),
        "per (%d+)%% (%a+) resistance above 75%%" => Scope::default()
            .tag(per_stat(&format!("{}ResistOver75", capitalize(c.text(2)))).div(c.num(1))),
        "per (%d+) devotion" =>
            Scope::default().tag(per_stat("Devotion").actor("parent").div(c.num(1))),
        "per (%d+) tribute" =>
            Scope::default().tag(per_stat("Tribute").actor("parent").div(c.num(1))),
        "per (%d+)%% missing fire resistance, up to a maximum of (%d+)%%" => Scope::default()
            .tag(per_stat("MissingFireResist").div(c.num(1)))
            .tag(global_limit(c.num(2), "ReplicaNebulisFire")),
        "per (%d+)%% missing cold resistance, up to a maximum of (%d+)%%" => Scope::default()
            .tag(per_stat("MissingColdResist").div(c.num(1)))
            .tag(global_limit(c.num(2), "ReplicaNebulisCold")),
        "per endurance, frenzy or power charge" => Scope::default().tag(per_stat("TotalCharges")),
        "per fortification" => Scope::default().tag(per_stat("FortificationStacks")),
        "per totem" => Scope::default().tag(per_stat("TotemsSummoned")),
        "per summoned totem" => Scope::default().tag(per_stat("TotemsSummoned")),
        "per summoned totem in your presence" => Scope::default().tag(per_stat("TotemsSummoned")),
        "for each summoned totem" => Scope::default().tag(per_stat("TotemsSummoned")),
        "for each time they have chained" => Scope::default().tag(per_stat("Chain")),
        "for each time it has chained" => Scope::default().tag(per_stat("Chain")),
        "for each summoned golem" => Scope::default().tag(per_stat("ActiveGolemLimit")),
        "for each golem you have summoned" => Scope::default().tag(per_stat("ActiveGolemLimit")),
        "per summoned golem" => Scope::default().tag(per_stat("ActiveGolemLimit")),
        "per summoned sentinel of purity" =>
            Scope::default().tag(per_stat("ActiveSentinelOfPurityLimit")),
        "per summoned skeleton" => Scope::default().tag(per_stat("ActiveSkeletonLimit")),
        "per skeleton you own" =>
            Scope::default().tag(per_stat("ActiveSkeletonLimit").actor("parent")),
        "per summoned raging spirit" => Scope::default().tag(per_stat("ActiveRagingSpiritLimit")),
        "for each raised zombie" => Scope::default().tag(per_stat("ActiveZombieLimit")),
        "per zombie you own" => Scope::default().tag(per_stat("ActiveZombieLimit").actor("parent")),
        "per raised zombie" => Scope::default().tag(per_stat("ActiveZombieLimit")),
        "per raised spectre" => Scope::default().tag(per_stat("ActiveSpectreLimit")),
        "per spectre you own" =>
            Scope::default().tag(per_stat("ActiveSpectreLimit").actor("parent")),
        "for each remaining chain" => Scope::default().tag(per_stat("ChainRemaining")),
        "for each enemy pierced" => Scope::default().tag(per_stat("PiercedCount")),
        "for each time they've pierced" => Scope::default().tag(per_stat("PiercedCount")),
        "for each time they have pierced" => Scope::default().tag(per_stat("PiercedCount")),
        "with (%d+) or more strength" => Scope::default().tag(stat_at_least("Str", c.num(1))),
        "with at least (%d+) strength" => Scope::default().tag(stat_at_least("Str", c.num(1))),
        "w?h?i[lf]e? you have at least (%d+) strength" =>
            Scope::default().tag(stat_at_least("Str", c.num(1))),
        "w?h?i[lf]e? you have at least (%d+) dexterity" =>
            Scope::default().tag(stat_at_least("Dex", c.num(1))),
        "w?h?i[lf]e? you have at least (%d+) intelligence" =>
            Scope::default().tag(stat_at_least("Int", c.num(1))),
        "w?h?i[lf]e? strength is below (%d+)" =>
            Scope::default().tag(stat_at_least("Str", c.num(1) - 1.0).upper()),
        "w?h?i[lf]e? dexterity is below (%d+)" =>
            Scope::default().tag(stat_at_least("Dex", c.num(1) - 1.0).upper()),
        "w?h?i[lf]e? intelligence is below (%d+)" =>
            Scope::default().tag(stat_at_least("Int", c.num(1) - 1.0).upper()),
        "at least (%d+) intelligence" => Scope::default().tag(stat_at_least("Int", c.num(1))),
        "if dexterity is higher than intelligence" =>
            Scope::default().tag(condition("DexHigherThanInt")),
        "if strength is higher than intelligence" =>
            Scope::default().tag(condition("StrHigherThanInt")),
        "w?h?i[lf]e? you have at least (%d+) maximum energy shield" =>
            Scope::default().tag(stat_at_least("EnergyShield", c.num(1))),
        "against targets they pierce" => Scope::default().tag(stat_at_least("PierceCount", 1.0)),
        "against pierced targets" => Scope::default().tag(stat_at_least("PierceCount", 1.0)),
        "to targets they pierce" => Scope::default().tag(stat_at_least("PierceCount", 1.0)),
        "w?h?i[lf]e? you have at least (%d+) devotion" =>
            Scope::default().tag(stat_at_least("Devotion", c.num(1))),
        "w?h?i[lf]e? you have at least (%d+) tribute" =>
            Scope::default().tag(stat_at_least("Tribute", c.num(1))),
        "while you have at least (%d+) rage" => Scope::default().tag(at_least("Rage", c.num(1))),
        "while affected by a unique abyss jewel" =>
            Scope::default().tag(at_least("UniqueAbyssJewels", 1.0)),
        "while affected by a rare abyss jewel" =>
            Scope::default().tag(at_least("RareAbyssJewels", 1.0)),
        "while affected by a magic abyss jewel" =>
            Scope::default().tag(at_least("MagicAbyssJewels", 1.0)),
        "while affected by a normal abyss jewel" =>
            Scope::default().tag(at_least("NormalAbyssJewels", 1.0)),
        "while an enemy with an open weakness is in your presence" =>
            Scope::default().tag(condition("OpenWeaknessEnemyPresence")),
        "against enemies with an open weakness" =>
            Scope::default().tag(condition("EnemyHasOpenWeakness")),
        "with skills that cost life" =>
            Scope::default().tag(stats_at_least(&["LifeCost", "LifePerSecondCost"], 1.0)),
        "with spells that cost life" => Scope::default()
            .keywords(KeywordFlags::SPELL)
            .tag(stats_at_least(&["LifeCost", "LifePerSecondCost"], 1.0)),
        "if you have at least (%d+) (%a+) support gems socketed" => Scope::default()
            .tag(at_least(&format!("{}SupportGems", capitalize(c.text(2))), c.num(1))),
        "if you have at least (%d+) red, green and blue support gems socketed" => Scope::default()
            .tag(at_least("RedSupportGems", c.num(1)))
            .tag(at_least("GreenSupportGems", c.num(1)))
            .tag(at_least("BlueSupportGems", c.num(1))),
    }
}
