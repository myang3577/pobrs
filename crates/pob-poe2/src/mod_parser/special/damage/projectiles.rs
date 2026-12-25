//! Projectiles and strikes.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, flag, inc, more};
use crate::mod_parser::tags::{
    TagFields, condition, distance_ramp, enemy_condition, per_stat, skill_type, slot_number,
    stat_at_least, stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static PROJECTILES |c| {
        "skills chain %+(%d) times" => [base("ChainCountMax", c.num(1))],
        "arrows chain %+(%d) times" => [
            base("ChainCountMax", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "skills chain an additional time while at maximum frenzy charges" => [
            base("ChainCountMax", 1.0)
                .with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        ],
        "attacks chain an additional time when in main hand" => [
            base("ChainCountMax", 1.0).with_flags(ModFlags::ATTACK).with_tag(slot_number(1)),
        ],
        "attacks chain an additional time" => [
            base("ChainCountMax", 1.0).with_flags(ModFlags::ATTACK),
        ],
        "attacks chain (%d+) additional times" => [
            base("ChainCountMax", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "projectiles chain %+(%d) times while you have phasing" => [
            base("ChainCountMax", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(condition("Phasing")),
        ],
        "projectiles split towards %+(%d) targets" => [base("SplitCount", c.num(1))],
        "adds an additional arrow" => [base("ProjectileCount", 1.0).with_flags(ModFlags::ATTACK)],
        "(%d+) additional arrows" => [
            base("ProjectileCount", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "bow attacks fire an additional arrow" => [
            base("ProjectileCount", 1.0).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "%+(%d+)%% surpassing chance to fire an additional arrow" => [
            base("SurpassingProjectileChance", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "projectiles have (%d+)%% additional chance to chain" => [base("ChainChance", c.num(1))],
        "%+(%d+)%% surpassing chance to fire an additional projectile" => [
            base("SurpassingProjectileChance", c.num(1)),
        ],
        "bow attacks fire (%d+) additional arrows" => [
            base("ProjectileCount", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "bow attacks fire (%d+) additional arrows if you haven't cast dash recently" => [
            base("ProjectileCount", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(condition("CastDashRecently").negated()),
        ],
        "wand attacks fire an additional projectile" => [
            base("ProjectileCount", 1.0).with_flags(ModFlags::WAND),
        ],
        "loads? an additional bolt" => [
            base("CrossbowBoltCount", 1.0)
                .with_flags(ModFlags::CROSSBOW)
                .with_tag(skill_type("CrossbowSkill")),
        ],
        "loads? (%d+) additional bolts?" => [
            base("CrossbowBoltCount", c.num(1))
                .with_flags(ModFlags::CROSSBOW)
                .with_tag(skill_type("CrossbowSkill")),
        ],
        "grenade skills fire an additional projectile" => [
            base("ProjectileCount", 1.0)
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("Grenade")),
        ],
        "you can use grenade skills with any main hand martial weapon" => [
            flag("GrenadesUseMainHandMartialWeapon"),
        ],
        "grenades have (%d+)%% chance to activate a second time" => [
            base("GrenadeActivateTwice", c.num(1)).with_tag(skill_type("Grenade")),
        ],
        "skills fire an additional projectile" => [base("ProjectileCount", 1.0)],
        "spells [hf][ai][vr]e an additional projectile" => [
            base("ProjectileCount", 1.0).with_flags(ModFlags::SPELL),
        ],
        "attacks fire an additional projectile" => [
            base("ProjectileCount", 1.0).with_flags(ModFlags::ATTACK),
        ],
        "attacks fire (%d+) additional projectiles" => [
            base("ProjectileCount", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "attacks have an additional projectile when in off hand" => [
            base("ProjectileCount", 1.0).with_flags(ModFlags::ATTACK).with_tag(slot_number(2)),
        ],
        "caustic arrow and scourge arrow fire (%d+)%% more projectiles" => [
            more("ProjectileCount", c.num(1))
                .with_tag(ModTag::skill_name(&["Caustic Arrow", "Scourge Arrow"])),
        ],
        "essence drain and soulrend fire (%d+) additional projectiles" => [
            base("ProjectileCount", c.num(1))
                .with_tag(ModTag::skill_name(&["Essence Drain", "Soulrend"])),
        ],
        "(%d+)%% reduced essence drain and soulrend projectile speed" => [
            inc("ProjectileSpeed", -c.num(1))
                .with_tag(ModTag::skill_name(&["Essence Drain", "Soulrend"])),
        ],
        "tornado shot fires an additional secondary projectile" => [
            base("tornadoShotSecondaryProjectiles", 1.0)
                .with_tag(ModTag::skill_name(&["Tornado Shot"])),
        ],
        "projectiles pierce an additional target" => [base("PierceCount", 1.0)],
        "projectiles pierce enemies with fully broken armour" => [
            base("PierceCount", 1.0).with_tag(condition("ArmourFullyBroken")),
        ],
        "projectiles pierce (%d+) targets?" => [base("PierceCount", c.num(1))],
        "projectiles pierce (%d+) additional targets?" => [base("PierceCount", c.num(1))],
        "projectiles pierce (%d+) additional targets while you have phasing" => [
            base("PierceCount", c.num(1)).with_tag(condition("Phasing")),
        ],
        "projectiles pierce all targets while you have phasing" => [
            flag("PierceAllTargets").with_tag(condition("Phasing")),
        ],
        "projectiles pierce all burning enemies" => [
            flag("PierceAllTargets").with_tag(enemy_condition("Burning")),
        ],
        "arrows pierce an additional target" => [
            base("PierceCount", 1.0).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows pierce (%d+) additional targets" => [
            base("PierceCount", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows pierce one target" => [
            base("PierceCount", 1.0).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows pierce (%d+) targets?" => [
            base("PierceCount", c.num(1)).with_keyword_flags(KeywordFlags::ARROW),
        ],
        "always pierce with arrows" => [
            flag("PierceAllTargets").with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows always pierce" => [
            flag("PierceAllTargets").with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows pierce all targets" => [
            flag("PierceAllTargets").with_keyword_flags(KeywordFlags::ARROW),
        ],
        "arrows that pierce cause bleeding" => [
            base("BleedChance", 100.0)
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("PierceCount", 1.0)),
        ],
        "arrows that pierce have (%d+)%% chance to cause bleeding" => [
            base("BleedChance", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("PierceCount", 1.0)),
        ],
        "arrows that pierce deal (%d+)%% increased damage" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("PierceCount", 1.0)),
        ],
        "projectiles gain (%d+)%% of non%-chaos damage as extra chaos damage per chain" => [
            base("NonChaosDamageGainAsChaos", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(per_stat("Chain")),
        ],
        "projectiles that have chained gain (%d+)%% of non%-chaos damage as extra chaos damage" => [
            base("NonChaosDamageGainAsChaos", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(stat_at_least("Chain", 1.0)),
        ],
        "left ring slot: projectiles from spells cannot chain" => [
            flag("CannotChain")
                .with_flags(ModFlags::SPELL | ModFlags::PROJECTILE)
                .with_tag(slot_number(1)),
        ],
        "left ring slot: projectiles from spells fork" => [
            flag("ForkOnce")
                .with_flags(ModFlags::SPELL | ModFlags::PROJECTILE)
                .with_tag(slot_number(1)),
            base("ForkCountMax", 1.0)
                .with_flags(ModFlags::SPELL | ModFlags::PROJECTILE)
                .with_tag(slot_number(1)),
        ],
        "left ring slot: your chilling skitterbot's aura applies socketed h?e?x? ?curse instead" => [
            flag("SkitterbotsCannotChill").with_tag(slot_number(1)),
        ],
        "right ring slot: projectiles from spells chain %+1 times" => [
            base("ChainCountMax", 1.0)
                .with_flags(ModFlags::SPELL | ModFlags::PROJECTILE)
                .with_tag(slot_number(2)),
        ],
        "right ring slot: projectiles from spells cannot fork" => [
            flag("CannotFork")
                .with_flags(ModFlags::SPELL | ModFlags::PROJECTILE)
                .with_tag(slot_number(2)),
        ],
        "right ring slot: your shocking skitterbot's aura applies socketed h?e?x? ?curse instead" => [
            flag("SkitterbotsCannotShock").with_tag(slot_number(2)),
        ],
        "projectiles from spells cannot pierce" => [
            flag("CannotPierce").with_flags(ModFlags::SPELL),
        ],
        "projectiles fork" => [
            flag("ForkOnce").with_flags(ModFlags::PROJECTILE),
            base("ForkCountMax", 1.0).with_flags(ModFlags::PROJECTILE),
        ],
        "arrows fork" => [
            flag("ForkOnce").with_keyword_flags(KeywordFlags::ARROW),
            base("ForkCountMax", 1.0).with_flags(ModFlags::PROJECTILE),
        ],
        "projectiles from attacks fork" => [
            flag("ForkOnce").with_flags(ModFlags::PROJECTILE).with_tag(skill_type("RangedAttack")),
            base("ForkCountMax", 1.0)
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("RangedAttack")),
        ],
        "projectiles from attacks fork an additional time" => [
            flag("ForkTwice")
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("RangedAttack")),
            base("ForkCountMax", 1.0)
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("RangedAttack")),
        ],
        "projectiles from attacks can fork (%d+) additional times?" => [
            flag("ForkTwice")
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("RangedAttack")),
            base("ForkCountMax", c.num(1))
                .with_flags(ModFlags::PROJECTILE)
                .with_tag(skill_type("RangedAttack")),
        ],
        "(%d+)%% increased critical hit chance with arrows that fork" => [
            inc("CritChance", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("ForkRemaining", 1.0))
                .with_tag(stat_at_least("PierceCount", 0.0).upper()),
        ],
        "arrows that pierce have %+(%d+)%% to critical damage bonus" => [
            base("CritMultiplier", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("PierceCount", 1.0)),
        ],
        "arrows pierce all targets after forking" => [
            flag("PierceAllTargets")
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(stat_at_least("ForkedCount", 1.0)),
        ],
        "modifiers to number of projectiles instead apply to the number of targets projectiles split towards" => [
            flag("NoAdditionalProjectiles"),
            flag("AdditionalProjectilesAddSplitsInstead"),
        ],
        "modifiers to number of projectiles do not apply to fireball and rolling magma" => [
            flag("NoAdditionalProjectiles")
                .with_tag(ModTag::skill_name(&["Fireball", "Rolling Magma"])),
        ],
        "attack skills fire an additional projectile while wielding a claw or dagger" => [
            base("ProjectileCount", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(ModTag::ModFlagOr { mod_flags: ModFlags::CLAW | ModFlags::DAGGER }),
        ],
        "skills fire (%d+) additional projectiles for 4 seconds after you consume a total of 12 steel shards" => [
            base("ProjectileCount", c.num(1)).with_tag(condition("Consumed12SteelShardsRecently")),
        ],
        "non%-projectile chaining lightning skills chain %+(%d+) times" => [
            base("ChainCountMax", c.num(1))
                .with_tag(skill_type("Projectile").negated())
                .with_tag(skill_type("Chains"))
                .with_tag(skill_type("Lightning")),
        ],
        "arrows gain damage as they travel farther, dealing up to (%d+)%% increased damage with hits to targets" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
        ],
        "arrows gain critical hit chance as they travel farther, up to (%d+)%% increased critical hit chance after 7 metres" => [
            inc("CritChance", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
        ],
        "arrows gain critical damage bonus as they travel farther, up to (%d+)%% increased critical damage bonus after 7 metres" => [
            inc("CritMultiplier", c.num(1))
                .with_keyword_flags(KeywordFlags::ARROW)
                .with_tag(distance_ramp(&[(35.0, 0.0), (70.0, 1.0)])),
        ],
        "projectiles deal (%d+)%% increased damage with hits to targets at the start of their movement, reducing to (%d+)%% as they travel farther" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::HIT | ModFlags::PROJECTILE)
                .with_tag(distance_ramp(&[(35.0, 1.0), (70.0, 0.0)])),
        ],
        "projectiles deal (%d+)%% increased damage with hits and ailments for each time they have chained" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(per_stat("Chain"))
                .with_tag(skill_type("Projectile")),
        ],
        "projectiles deal (%d+)%% increased damage with hits and ailments for each enemy pierced" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(per_stat("PiercedCount"))
                .with_tag(skill_type("Projectile")),
        ],
        "(%d+)%% increased bonuses gained from equipped quiver" => [
            inc("EffectOfBonusesFromQuiver", c.num(1)),
        ],
        "(%d+)%% reduced bonuses gained from equipped wand" => [
            inc("EffectOfBonusesFromWand", -c.num(1)),
        ],
        "(%d+)%% less bonuses gained from equipped wand" => [
            more("EffectOfBonusesFromWand", -c.num(1)),
        ],
        "(%d+)%% reduced bonuses gained from equipped focus" => [
            inc("EffectOfBonusesFromFocus", -c.num(1)),
        ],
        "(%d+)%% increased bonuses gained from equipped rings" => [
            inc("EffectOfBonusesFromRing 1", c.num(1)),
            inc("EffectOfBonusesFromRing 2", c.num(1)),
            inc("EffectOfBonusesFromRing 3", c.num(1)),
        ],
        "(%d+)%% increased bonuses gained from equipped rings and amulets" => [
            inc("EffectOfBonusesFromRing 1", c.num(1)),
            inc("EffectOfBonusesFromRing 2", c.num(1)),
            inc("EffectOfBonusesFromRing 3", c.num(1)),
            inc("EffectOfBonusesFromAmulet", c.num(1)),
        ],
        "(%d+)%% increased bonuses gained from ([lr][ei][fg][th]t?) equipped ring" => [
            inc(if c.text(2) == "left" { "EffectOfBonusesFromRing 1" } else { "EffectOfBonusesFromRing 2" }, c.num(1)),
        ],
        "(%d+)%% chance for spell skills to fire 2 additional projectiles" => [
            base("TwoAdditionalProjectilesChance", c.num(1)).with_flags(ModFlags::SPELL),
        ],
        "non%-vaal strike skills target (%d+) additional nearby enem[yi]e?s?" => [
            base("AdditionalStrikeTarget", c.num(1))
                .with_tag(skill_type("MeleeSingleTarget"))
                .with_tag(skill_type("Vaal").negated()),
        ],
    }
}
