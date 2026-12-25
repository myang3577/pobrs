//! Bleeding, poison, spell suppression, and deflection.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    aura, base, capitalize, enemy, flag, inc, list, more, set, skill_data,
};
use crate::mod_parser::tags::{
    TagFields, condition, enemy_condition, multiplier, skill_type, stat_at_least,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static BLEEDING_AND_POISON |c| {
        "melee attacks cause bleeding" => [base("BleedChance", 100.0).with_flags(ModFlags::MELEE)],
        "attacks cause bleeding when hitting cursed enemies" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(enemy_condition("Cursed")),
        ],
        "melee critical hits cause bleeding" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::MELEE)
                .with_tag(condition("CriticalStrike")),
        ],
        "causes bleeding on melee critical hit" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::MELEE)
                .with_tag(condition("CriticalStrike")),
        ],
        "melee critical hits have (%d+)%% chance to cause bleeding" => [
            base("BleedChance", c.num(1))
                .with_flags(ModFlags::MELEE)
                .with_tag(condition("CriticalStrike")),
        ],
        "attacks always inflict bleeding while you have cat's stealth" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("AffectedByCat'sStealth")),
        ],
        "you have crimson dance while you have cat's stealth" => [
            list("Keystone", "Crimson Dance".into()).with_tag(condition("AffectedByCat'sStealth")),
        ],
        "you have crimson dance if you have dealt a critical hit recently" => [
            list("Keystone", "Crimson Dance".into()).with_tag(condition("CritRecently")),
        ],
        "bleeding you inflict deals fire damage instead of physical damage" => [
            flag("BleedToFire"),
            skill_data("BleedToFire", true.into()),
        ],
        "bleeding you inflict deals damage (%d+)%% faster" => [inc("BleedFaster", c.num(1))],
        "bleeding you inflict on non%-bleeding enemies deals (%d+)%% more damage" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::BLEED)
                .with_tag(condition("SingleBleed")),
        ],
        "(%d+)%% chance for bleeding inflicted with this weapon to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::BLEED)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "(%d+)%% chance for bleeding inflicted with cobra lash or venom gyre to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::BLEED)
                .with_tag(ModTag::skill_name(&["Cobra Lash", "Venom Gyre"])),
        ],
        "bleeding you inflict deals damage (%d+)%% faster per frenzy charge" => [
            inc("BleedFaster", c.num(1)).with_tag(multiplier("FrenzyCharge")),
        ],
        "rain of arrows and toxic rain deal (%d+)%% more damage with bleeding" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::BLEED)
                .with_tag(ModTag::skill_name(&["Rain of Arrows", "Toxic Rain"])),
        ],
        "elemental damage also contributes to bleeding magnitude" => [
            flag("FireCanBleed"),
            flag("ColdCanBleed"),
            flag("LightningCanBleed"),
        ],
        "(%a+) damage also contributes to bleeding magnitude" => [
            flag(&format!("{}CanBleed", capitalize(c.text(1)))),
        ],
        "(%d+)%% increased effect of impales inflicted by hits that also inflict bleeding" => [
            inc("ImpaleEffectOnBleed", c.num(1)).with_keyword_flags(KeywordFlags::HIT),
        ],
        "(%d+)%% chance for blade vortex and blade blast to impale enemies on hit" => [
            base("ImpaleChance", c.num(1))
                .with_tag(ModTag::skill_name(&["Blade Vortex", "Blade Blast"])),
        ],
        "critical hits with spells inflict impale" => [
            base("ImpaleChance", 100.0)
                .with_flags(ModFlags::SPELL)
                .with_tag(condition("CriticalStrike")),
        ],
        "(%d+)%% chance on hitting an enemy for all impales on that enemy to last for an additional hit" => [
            base("ImpaleAdditionalDurationChance", c.num(1)),
        ],
        "(%d+)%% increased damage with bleeding inflicted on poisoned enemies" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::BLEED)
                .with_tag(enemy_condition("Poisoned")),
        ],
        "y?o?u?r? ?fire damage can poison" => [flag("FireCanPoison")],
        "y?o?u?r? ?cold damage can poison" => [flag("ColdCanPoison")],
        "y?o?u?r? ?lightning damage can poison" => [flag("LightningCanPoison")],
        "all damage from hits with this weapon can poison" => [
            flag("FireCanPoison")
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            flag("ColdCanPoison")
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
            flag("LightningCanPoison")
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "all damage inflicts poison while affected by glorious madness" => [
            base("PoisonChance", 100.0).with_tag(condition("AffectedByGloriousMadness")),
            flag("FireCanPoison").with_tag(condition("AffectedByGloriousMadness")),
            flag("ColdCanPoison").with_tag(condition("AffectedByGloriousMadness")),
            flag("LightningCanPoison").with_tag(condition("AffectedByGloriousMadness")),
        ],
        "all damage from blast rain and artillery ballista hits can poison" => [
            flag("FireCanPoison")
                .with_tag(ModTag::skill_name(&["Blast Rain", "Artillery Ballista"])),
            flag("ColdCanPoison")
                .with_tag(ModTag::skill_name(&["Blast Rain", "Artillery Ballista"])),
            flag("LightningCanPoison")
                .with_tag(ModTag::skill_name(&["Blast Rain", "Artillery Ballista"])),
        ],
        "all damage from hits with freezing pulse and eye of winter can poison" => [
            flag("FireCanPoison")
                .with_tag(ModTag::skill_name(&["Freezing Pulse", "Eye of Winter"])),
            flag("ColdCanPoison")
                .with_tag(ModTag::skill_name(&["Freezing Pulse", "Eye of Winter"])),
            flag("LightningCanPoison")
                .with_tag(ModTag::skill_name(&["Freezing Pulse", "Eye of Winter"])),
        ],
        "all damage from you and allies in your presence contributes to ignite chance and magnitude" => [
            aura(&flag("ColdCanIgnite")),
            aura(&flag("LightningCanIgnite")),
            aura(&flag("ChaosCanIgnite")),
            aura(&flag("PhysicalCanIgnite")),
        ],
        "all damage from you and allies in your presence contributes to flammability and ignite magnitudes" => [
            aura(&flag("ColdCanIgnite")),
            aura(&flag("LightningCanIgnite")),
            aura(&flag("ChaosCanIgnite")),
            aura(&flag("PhysicalCanIgnite")),
        ],
        "your chaos damage poisons enemies" => [base("ChaosPoisonChance", 100.0)],
        "your chaos damage has (%d+)%% chance to poison enemies" => [
            base("ChaosPoisonChance", c.num(1)),
        ],
        "melee attacks poison on hit" => [base("PoisonChance", 100.0).with_flags(ModFlags::MELEE)],
        "melee critical hits have (%d+)%% chance to poison the enemy" => [
            base("PoisonChance", c.num(1))
                .with_flags(ModFlags::MELEE)
                .with_tag(condition("CriticalStrike")),
        ],
        "critical hits with daggers have a (%d+)%% chance to poison the enemy" => [
            base("PoisonChance", c.num(1))
                .with_flags(ModFlags::DAGGER)
                .with_tag(condition("CriticalStrike")),
        ],
        "critical hits with daggers poison the enemy" => [
            base("PoisonChance", 100.0)
                .with_flags(ModFlags::DAGGER)
                .with_tag(condition("CriticalStrike")),
        ],
        "poison cursed enemies on hit" => [
            base("PoisonChance", 100.0).with_tag(enemy_condition("Cursed")),
        ],
        "always poison on hit with attacks" => [
            base("PoisonChance", 100.0).with_keyword_flags(KeywordFlags::ATTACK),
        ],
        "physical spell hits inflict bleeding" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::SPELL | ModFlags::HIT)
                .with_tag(skill_type("Physical")),
        ],
        "always poison on hit against cursed enemies" => [
            base("PoisonChance", 100.0).with_tag(enemy_condition("Cursed")),
        ],
        "wh[ie][ln]e? at maximum frenzy charges, attacks poison enemies" => [
            base("PoisonChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        ],
        "traps and mines have a (%d+)%% chance to poison on hit" => [
            base("PoisonChance", c.num(1))
                .with_keyword_flags(KeywordFlags::TRAP | KeywordFlags::MINE),
        ],
        "poisons you inflict deal damage (%d+)%% faster" => [inc("PoisonFaster", c.num(1))],
        "(%d+)%% chance for poisons inflicted with this weapon to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "(%d+)%% chance for poisons inflicted with blast rain or artillery balls?i?s?ta to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(ModTag::skill_name(&["Blast Rain", "Artillery Ballista"])),
        ],
        "(%d+)%% chance for poisons inflicted with freezing pulse and eye of winter to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(ModTag::skill_name(&["Freezing Pulse", "Eye of Winter"])),
        ],
        "poisons you inflict on non%-poisoned enemies deal (%d+)%% increased damage" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(condition("SinglePoison")),
        ],
        "poisons inflicted by sunder or ground slam on non%-poisoned enemies deal (%d+)%% increased damage" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::POISON)
                .with_tag(condition("SinglePoison"))
                .with_tag(ModTag::skill_name(&["Sunder", "Ground Slam"])),
        ],
        "poisons on you expire (%d+)%% slower" => [
            base("SelfPoisonDebuffExpirationRate", -c.num(1)),
        ],
        "any number of poisons from this weapon can affect a target at the same time" => [
            flag("PoisonCanStack"),
            set("PoisonStacks", f64::INFINITY)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("NonWeaponAttack").negated()),
        ],
        "critical hits poison the enemy" => [
            set("PoisonChance", 100.0).with_tag(condition("CriticalStrike")),
        ],
        "always poison on hit with this weapon" => [
            set("PoisonChance", 100.0)
                .with_flags(ModFlags::WEAPON)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("NonWeaponAttack").negated()),
        ],
        "gain deflection rating equal to (%d+)%% of evasion rating" => [
            base("EvasionGainAsDeflection", c.num(1)),
        ],
        "gain deflection rating equal to (%d+)%% of armour" => [
            base("ArmourGainAsDeflection", c.num(1)),
        ],
        "prevent %+(%d+)%% of damage from deflected hits" => [base("DeflectEffect", c.num(1))],
        "chance to deflect is lucky" => [flag("DeflectIsLucky")],
        "chance to deflect is lucky while on low life" => [
            flag("DeflectIsLucky").with_tag(condition("LowLife")),
        ],
        "y?o?u?r? ?chance to suppress spell damage is lucky" => [
            flag("SpellSuppressionChanceIsLucky"),
        ],
        "y?o?u?r? ?chance to suppress spell damage is unlucky" => [
            flag("SpellSuppressionChanceIsUnlucky"),
        ],
        "prevent %+(%d+)%% of suppressed spell damage" => [
            base("SpellSuppressionEffect", c.num(1)),
        ],
        "prevent %+(%d+)%% of suppressed spell damage per hit suppressed recently" => [
            base("SpellSuppressionEffect", c.num(1))
                .with_tag(multiplier("HitsSuppressedRecently")),
        ],
        "inflict fire, cold and lightning exposure on enemies when you suppress their spell damage" => [
            enemy(&base("FireExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("SuppressedRecently")),
            enemy(&base("ColdExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("SuppressedRecently")),
            enemy(&base("LightningExposure", 30.0))
                .with_tag(condition("Effective"))
                .with_tag(condition("SuppressedRecently")),
        ],
        "critical hit chance is increased by chance to suppress spell damage" => [
            flag("CritChanceIncreasedBySpellSuppressChance"),
        ],
        "you take (%d+)%% reduced extra damage from suppressed critical hits" => [
            base("ReduceSuppressedCritExtraDamage", c.num(1)),
        ],
        "+(%d+)%% chance to suppress spell damage if your e?q?u?i?p?p?e?d? ?boots, helmet and gloves have evasion" => [
            base("SpellSuppressionChance", c.num(1))
                .with_tag(stat_at_least("EvasionOnBoots", 1.0))
                .with_tag(stat_at_least("EvasionOnHelmet", 1.0))
                .with_tag(stat_at_least("EvasionOnGloves", 1.0)),
        ],
        "evasion rating is doubled against projectile attacks" => [
            more("ProjectileEvasion", 100.0),
        ],
        "evasion rating is doubled against melee attacks" => [more("MeleeEvasion", 100.0)],
        "+(%d+)%% chance to suppress spell damage for each dagger you're wielding" => [
            base("SpellSuppressionChance", c.num(1)).with_tag(condition("UsingDagger")),
            base("SpellSuppressionChance", c.num(1)).with_tag(condition("DualWieldingDaggers")),
        ],
    }
}
