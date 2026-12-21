//! Reservation, disabled skills, added damage, and attributes.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    base, capitalize, enemy, entry, flag, inc, list, minion, more, nested, pascal_case, set,
    skill_data, skill_mod,
};
use crate::mod_parser::special::captured::{no_banner_reservation, no_reservation};
use crate::mod_parser::tags::{
    TagFields, any_condition, condition, enemy_condition, global_effect, multiplier, per_stat,
    percent_stat, skill_type,
};

special_lines! {
    pub(in crate::mod_parser) static RULES |c| {
        "(%d+)%% of physical damage from hits taken as damage of a random element" => [
            base("PhysicalDamageFromHitsTakenAsFire", cached_value(c.num(1) / 3.0)),
            base("PhysicalDamageFromHitsTakenAsCold", cached_value(c.num(1) / 3.0)),
            base("PhysicalDamageFromHitsTakenAsLightning", cached_value(c.num(1) / 3.0)),
        ],
        "equipment and skill gems have (%d+)%% reduced attribute requirements" => [
            inc("GlobalAttributeRequirements", -c.num(1)),
        ],
        "equipment and skill gems have (%d+)%% increased attribute requirements" => [
            inc("GlobalAttributeRequirements", c.num(1)),
        ],
        "skill gems have (%d+)%% more attribute requirements" => [
            more("GlobalGemAttributeRequirements", c.num(1)),
        ],
        "skill gems have no attribute requirements" => [
            more("GlobalGemAttributeRequirements", -100.0),
        ],
        "equipment has no attribute requirements" => [
            more("GlobalItemAttributeRequirements", -100.0),
        ],
        "triple attribute requirements of martial weapons" => [
            more("GlobalWeaponAttributeRequirements", 200.0),
        ],
        "martial weapons have (%d+)%% reduced attribute requirements" => [
            inc("GlobalWeaponAttributeRequirements", -c.num(1)),
        ],
        "martial weapons have (%d+)%% increased attribute requirements" => [
            inc("GlobalWeaponAttributeRequirements", c.num(1)),
        ],
        "strength can satisfy other attribute requirements of melee weapons and melee skills" => [
            flag("StrengthSatisfiesMeleeWeaponsAndSkills"),
        ],
        "mana reservation of herald skills is always (%d+)%%" => [
            skill_data("ManaReservationPercentForced", c.num(1).into())
                .with_tag(skill_type("Herald")),
        ],
        "([%a%s]+) has no reservation" => { no_reservation(c.text(1)) },
        "banner skills reserve no mana" => { no_banner_reservation() },
        "banner skills have no reservation" => { no_banner_reservation() },
        "skills reserve (%d+)%% less (.+)" => [
            more(&format!("{}Reserved", pascal_case(c.text(2))), -c.num(1)),
        ],
        "minions have (%d+)%% reduced reservation" => [
            inc("Reserved", -c.num(1)).with_tag(skill_type("Minion")),
        ],
        "companions have (%d+)%% reduced reservation" => [
            inc("Reserved", -c.num(1)).with_tag(skill_type("CreatesCompanion")),
        ],
        "undead minions have (%d+)%% reduced reservation" => [
            inc("Reserved", -c.num(1)).with_tag(skill_type("CreatesUndeadMinion")),
        ],
        "(%d+)%% increased reservation efficiency of skills which create undead minions" => [
            inc("ReservationEfficiency", c.num(1)).with_tag(skill_type("CreatesUndeadMinion")),
        ],
        "(%d+)%% reduced reservation efficiency of skills which create undead minions" => [
            inc("ReservationEfficiency", -c.num(1)).with_tag(skill_type("CreatesUndeadMinion")),
        ],
        "placed banners also grant (%d+)%% increased attack damage to you and allies" => [
            list("ExtraAuraEffect", entry(&[("mod", nested(&inc("Damage", c.num(1)).with_flags(ModFlags::ATTACK)))]))
                .with_tag(condition("BannerPlanted"))
                .with_tag(skill_type("Banner")),
        ],
        "banners also cause enemies to take (%d+)%% increased damage" => [
            list("ExtraAuraDebuffEffect", entry(&[("mod", nested(&inc("DamageTaken", c.num(1)).with_tag(global_effect("AuraDebuff", "")).with_tag(ModTag::Unscalable)))]))
                .with_tag(condition("BannerPlanted"))
                .with_tag(skill_type("Banner")),
        ],
        "dread banner grants an additional %+(%d+) to maximum fortification when placing the banner" => [
            skill_mod(&base("MaximumFortification", c.num(1)).with_tag(global_effect("Buff", "")))
                .with_tag(condition("BannerPlanted"))
                .with_tag(ModTag::skill_name(&["Dread Banner"])),
        ],
        "all attacks count as empowered attacks" => [
            flag("Condition:Empowered").with_flags(ModFlags::ATTACK),
            flag("MaxEmpoweredUptimeRatio").with_flags(ModFlags::ATTACK),
        ],
        "cannot use warcries" => [flag("DisableSkill").with_tag(skill_type("Warcry"))],
        "cannot use shield skills" => [flag("DisableSkill").with_tag(skill_type("RequiresShield"))],
        "cannot use projectile attacks" => [
            flag("DisableSkill").with_tag(skill_type("Attack")).with_tag(skill_type("Projectile")),
        ],
        "your aura skills are disabled" => [flag("DisableSkill").with_tag(skill_type("Aura"))],
        "your blessing skills are disabled" => [
            flag("DisableSkill").with_tag(skill_type("Blessing")),
        ],
        "your spells are disabled" => [flag("DisableSkill").with_tag(skill_type("Spell"))],
        "your travel skills are disabled" => [flag("DisableSkill").with_tag(skill_type("Travel"))],
        "aura skills other than ([%a%s]+) are disabled" => [
            flag("DisableSkill")
                .with_tag(skill_type("Aura"))
                .with_tag(skill_type("RemoteMined").negated()),
            flag("EnableSkill").with_tag(ModTag::skill_name(&[c.text(1)])),
        ],
        "while in her embrace, take ([%d%.]+)%% of your total maximum life and energy shield as fire damage per second per level" => [
            base("FireDegen", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(multiplier("Level"))
                .with_tag(condition("HerEmbrace")),
            base("FireDegen", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(multiplier("Level"))
                .with_tag(condition("HerEmbrace")),
        ],
        "gain her embrace for %d+ seconds when you ignite an enemy" => [
            flag("Condition:CanGainHerEmbrace"),
        ],
        "when you cast a spell, sacrifice all mana to gain added maximum lightning damage equal to (%d+)%% of sacrificed mana for 4 seconds" => [
            flag("Condition:HaveManaStorm"),
            base("LightningMax", 1.0)
                .with_tag(percent_stat("ManaUnreserved", c.num(1)))
                .with_tag(condition("SacrificeManaForLightning")),
        ],
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of your energy shield" => [
            base("LightningMax", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of your maximum energy shield" => [
            base("LightningMax", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "adds (%d+)%% of your maximum energy shield as cold damage to attacks with this weapon" => [
            base("ColdMin", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            base("ColdMax", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "attacks with this weapon have added maximum lightning damage equal to (%d+)%% of player'?s? maximum energy shield" => [
            base("LightningMax", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)).actor("parent"))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "adds (%d+)%% of your maximum mana as fire damage to attacks with this weapon" => [
            base("FireMin", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            base("FireMax", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "gain added chaos damage equal to (%d+)%% of ward" => [
            base("ChaosMin", 1.0).with_tag(percent_stat("Ward", c.num(1))),
            base("ChaosMax", 1.0).with_tag(percent_stat("Ward", c.num(1))),
        ],
        "spells deal added chaos damage equal to (%d+)%% of your maximum life" => [
            base("ChaosMin", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(skill_type("Spell")),
            base("ChaosMax", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(skill_type("Spell")),
        ],
        "attacks have added (%a+) damage equal to (%d+)%% of maximum life" => [
            base(&format!("{}Min", capitalize(c.text(1))), 1.0)
                .with_tag(percent_stat("Life", c.num(2)))
                .with_tag(skill_type("Attack")),
            base(&format!("{}Max", capitalize(c.text(1))), 1.0)
                .with_tag(percent_stat("Life", c.num(2)))
                .with_tag(skill_type("Attack")),
        ],
        "every 16 seconds you gain iron reflexes for 8 seconds" => [flag("Condition:HaveArborix")],
        "every 16 seconds you gain elemental overload for 8 seconds" => [
            flag("Condition:HaveAugyre"),
        ],
        "every 8 seconds, gain avatar of fire for 4 seconds" => [flag("Condition:HaveVulconus")],
        "gain 0%% to 40%% increased movement speed at random when hit, until hit again" => [
            flag("Condition:HaveGamblesprint"),
        ],
        "attribute requirements can be satisfied by (%d+)%% of omniscience" => [
            inc("OmniAttributeRequirements", c.num(1)),
            flag("OmniscienceRequirements"),
        ],
        "inherent bonuses from intelligence, strength and dexterity are doubled" => [
            flag("DoubledInherentAttributeBonuses"),
        ],
        "inherent bonuses gained from attributes are doubled" => [
            flag("DoubledInherentAttributeBonuses"),
        ],
        "you have far shot while you do not have iron reflexes" => [
            flag("FarShot").with_tag(condition("HaveIronReflexes").negated()),
        ],
        "you have resolute technique while you do not have elemental overload" => [
            list("Keystone", "Resolute Technique".into())
                .with_tag(condition("HaveElementalOverload").negated()),
        ],
        "hits ignore enemy monster fire resistance while you are ignited" => [
            flag("IgnoreFireResistance").with_tag(condition("Ignited")),
        ],
        "hits ignore enemy fire resistance" => [flag("IgnoreFireResistance")],
        "hits ignore enemy cold resistance" => [flag("IgnoreColdResistance")],
        "hits ignore enemy lightning resistance" => [flag("IgnoreLightningResistance")],
        "your hits can't be evaded by blinded enemies" => [
            flag("CannotBeEvaded").with_tag(enemy_condition("Blinded")),
        ],
        "your hits cannot be evaded by pinned enemies" => [
            flag("CannotBeEvaded").with_tag(enemy_condition("Pinned")),
        ],
        "your hits cannot be evaded by heavy stunned enemies" => [
            flag("CannotBeEvaded").with_tag(enemy_condition("HeavyStunned")),
        ],
        "cannot immobilise enemies" => [
            flag("CannotElectrocute"),
            flag("CannotFreeze"),
            flag("CannotHeavyStun"),
            flag("CannotPin"),
        ],
        "immobilise enemies at (%d+)%% buildup instead of (%d+)%%" => [
            enemy(&more("PoiseThreshold", c.num(1) - 100.0)),
        ],
        "the effect of blind on you is reversed" => [flag("BlindEffectReversed")],
        "blind does not affect your chance to hit" => [flag("IgnoreBlindHitChance")],
        "enemies blinded by you while you are blinded have malediction" => [
            enemy(&flag("HasMalediction").with_tag(condition("Blinded")))
                .with_tag(condition("Blinded"))
                .with_tag(condition("CannotBeBlinded").negated()),
        ],
        "enemies blinded by you have malediction" => [
            enemy(&flag("HasMalediction").with_tag(condition("Blinded"))),
        ],
        "skills which throw traps have blood magic" => [
            flag("CostLifeInsteadOfMana").with_tag(skill_type("Trapped")),
        ],
        "skills which throw traps cost life instead of mana" => [
            flag("CostLifeInsteadOfMana").with_tag(skill_type("Trapped")),
        ],
        "strength provides no bonus to maximum life" => [flag("NoStrBonusToLife")],
        "strength provides no inherent bonus to maximum life" => [flag("NoStrBonusToLife")],
        "gain no inherent bonus from strength" => [flag("NoStrBonusToLife")],
        "intelligence provides no bonus to maximum mana" => [flag("NoIntBonusToMana")],
        "intelligence provides no inherent bonus to maximum mana" => [flag("NoIntBonusToMana")],
        "gain no inherent bonus from intelligence" => [flag("NoIntBonusToMana")],
        "strength's inherent bonus is (%d+)%% increased energy shield per (%d+) strength instead" => [
            inc("EnergyShield", c.num(1)).with_tag(per_stat("Str").div(c.num(2))),
            flag("NoStrBonusToLife"),
        ],
        "dexterity's inherent bonus is (%d+)%% increased armour per (%d+) dexterity instead" => [
            inc("Armour", c.num(1)).with_tag(per_stat("Dex").div(c.num(2))),
            flag("NoDexBonusToAccuracy"),
        ],
        "intelligence's inherent bonus is (%d+)%% increased evasion rating per (%d+) intelligence instead" => [
            inc("Evasion", c.num(1)).with_tag(per_stat("Int").div(c.num(2))),
            flag("NoIntBonusToMana"),
        ],
        "with a ghastly eye jewel socketed, minions have %+(%d+) to accuracy rating" => [
            minion(&base("Accuracy", c.num(1)))
                .with_tag(condition("HaveGhastlyEyeJewelIn{SlotName}")),
        ],
        "with a hypnotic eye jewel socketed, gain arcane surge on hit with spells" => [
            flag("Condition:ArcaneSurge")
                .with_tag(condition("HitSpellRecently"))
                .with_tag(condition("HaveHypnoticEyeJewelIn{SlotName}")),
        ],
        "gain %d+ rage on critical hit with attacks, no more than once every [%d%.]+ seconds" => [
            flag("Condition:CanGainRage"),
        ],
        "warcry skills' cooldown time is (%d+) seconds" => [
            set("CooldownRecovery", c.num(1)).with_keyword_flags(KeywordFlags::WARCRY),
        ],
        "warcry skills have (%+%d+) seconds to cooldown" => [
            base("CooldownRecovery", c.num(1)).with_keyword_flags(KeywordFlags::WARCRY),
        ],
        "(%d+)%% increased total power counted by warcries" => [inc("WarcryPower", c.num(1))],
        "warcries have a minimum of (%d+) power" => [base("MinimumWarcryPower", c.num(1))],
        "stance skills have (%+%d+) seconds to cooldown" => [
            base("CooldownRecovery", c.num(1)).with_tag(skill_type("Stance")),
        ],
        "skills have %-([%d%.]+) seconds to cooldown" => [
            base("CooldownRecoveryFromTemporalis", -c.num(1)),
        ],
        "using warcries is instant" => [flag("InstantWarcry")],
        "attacks with axes or swords grant (%d+) rage on hit, no more than once every second" => [
            flag("Condition:CanGainRage").with_tag(any_condition(&["UsingAxe", "UsingSword"])),
        ],
        "regenerate (%d+) rage per second for every (%d+) life recovery per second from regeneration" => [
            base("RageRegen", c.num(1))
                .with_tag(percent_stat("LifeRegen", c.num(1) / c.num(2) * 100.0)),
            flag("Condition:CanGainRage"),
        ],
        "regenerate (%d+) rage per second" => [
            base("RageRegen", c.num(1)),
            flag("Condition:CanGainRage"),
        ],
        "your maximum energy shield is equal to (%d+)%% of your strength" => [
            set("EnergyShield", 1.0).with_tag(percent_stat("Str", c.num(1))),
        ],
        "maximum energy shield cannot be converted" => [flag("EnergyShieldCannotBeConverted")],
        "when you lose temporal chains you gain maximum rage" => [flag("Condition:CanGainRage")],
        "with a murderous eye jewel socketed, melee attacks grant (%d+) rage on hit, no more than once every second" => [
            flag("Condition:CanGainRage").with_tag(condition("HaveMurderousEyeJewelIn{SlotName}")),
        ],
        "gain %d+ rage after spending a total of %d+ mana" => [flag("Condition:CanGainRage")],
        "rage grants cast speed instead of attack speed" => [flag("Condition:RageCastSpeed")],
        "rage grants spell damage instead of attack damage" => [flag("Condition:RageSpellDamage")],
        "inherent loss of rage is (%d+)%% slower" => [inc("InherentRageLoss", -c.num(1))],
        "inherent loss of rage is (%d+)%% faster" => [inc("InherentRageLoss", c.num(1))],
        "no inherent loss of rage" => [flag("InherentRageLossIsPrevented")],
        "no inherent loss of rage during effect" => [
            flag("InherentRageLossIsPrevented").with_tag(condition("UsingFlask")),
        ],
        "inherent rage loss starts (%d+) seconds? later" => [
            base("InherentRageLossDelay", c.num(1)),
        ],
        "your critical damage bonus is (%d+)%%" => [set("CritMultiplier", c.num(1))],
        "base critical hit chance for attacks with weapons is ([%d%.]+)%%" => [
            set("WeaponBaseCritChance", c.num(1)),
        ],
        "base critical hit chance of spells is the critical hit chance of y?o?u?r? ?main hand weapon" => [
            flag("BaseCritFromMainHand").with_flags(ModFlags::SPELL),
        ],
        "base critical hit chance for spells is (%d+)%%" => [
            set("CritChanceBase", c.num(1)).with_tag(skill_type("Spell")),
        ],
        "base spell critical hit chance of spells is equal to that of main hand weapon" => [
            flag("BaseCritFromMainHand").with_flags(ModFlags::SPELL),
        ],
        "critical hit chance is (%d+)%% for hits with this weapon" => [
            set("CritChance", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
    }
}

/// `value` as upstream's mod cache (`Data/ModCache.lua`) keeps it: Lua writes a number with 14
/// significant digits (`%.14g`). A third of 5% is `1.6666666666667`, so the three shares do not
/// add up to 5% exactly.
fn cached_value(value: f64) -> f64 {
    format!("{value:.13e}").parse().unwrap_or(value)
}
