//! Buffs, charges, and the effects that enemies get from hits.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    allies_aura, aura, base, capitalize, enemy, entry, flag, inc, list, minion, more, pascal_case,
    set, skill_mod,
};
use crate::mod_parser::special::captured::lucky_hits;
use crate::mod_parser::tags::{
    TagFields, any_actor_condition, at_least, condition, enemy_condition, global_effect,
    global_limit, multiplier, own_condition, per_stat, percent_stat, skill_type,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static BUFFS |c| {
        "phasing" => [flag("Condition:Phasing")],
        "onslaught" => [flag("Condition:Onslaught")],
        "rampage" => [flag("Condition:Rampage")],
        "soul eater" => [flag("Condition:CanHaveSoulEater")],
        "unholy might" => [flag("Condition:UnholyMight")],
        "chaotic might" => [flag("Condition:ChaoticMight")],
        "elusive" => [flag("Condition:CanBeElusive")],
        "adrenaline" => [flag("Condition:Adrenaline")],
        "arcane surge" => [flag("Condition:ArcaneSurge")],
        "your aura buffs do not affect allies" => [flag("SelfAurasCannotAffectAllies")],
        "your curses have (%d+)%% increased effect if (%d+)%% of curse duration expired" => [
            inc("CurseEffect", c.num(1))
                .with_tag(at_least("CurseExpired", c.num(2)).actor("enemy"))
                .with_tag(skill_type("AppliesCurse")),
        ],
        "your curses have (%d+)%% increased magnitudes if (%d+)%% of curse duration expired" => [
            inc("Magnitude", c.num(1))
                .with_tag(at_least("CurseExpired", c.num(2)).actor("enemy"))
                .with_tag(skill_type("AppliesCurse")),
        ],
        "non%-aura hexes expire upon reaching (%d+)%% of base effect non%-aura hexes gain (%d+)%% increased effect per second" => [
            inc("CurseEffect", c.num(2))
                .with_tag(multiplier("CurseDurationExpired").actor("enemy").limit(c.num(1)).limit_total())
                .with_tag(skill_type("Aura").negated())
                .with_tag(skill_type("Hex")),
        ],
        "enemies cursed by you have malediction if (%d+)%% of curse duration expired" => [
            enemy(&flag("HasMalediction").with_tag(at_least("CurseExpired", c.num(1))).with_tag(own_condition("Cursed"))),
        ],
        "auras from your skills can only affect you" => [flag("SelfAurasOnlyAffectYou")],
        "aura buffs from skills have (%d+)%% increased effect on you for each herald affecting you" => [
            inc("SkillAuraEffectOnSelf", c.num(1)).with_tag(multiplier("Herald")),
        ],
        "aura buffs from skills have (%d+)%% increased effect on you for each herald affecting you, up to (%d+)%%" => [
            inc("SkillAuraEffectOnSelf", c.num(1))
                .with_tag(multiplier("Herald"))
                .with_tag(global_limit(c.num(2), "PurposefulHarbinger")),
        ],
        "auras from your skills have (%d+)%% increased effect on you for each herald affecting you, up to (%d+)%%" => [
            inc("SkillAuraEffectOnSelf", c.num(1))
                .with_tag(multiplier("Herald"))
                .with_tag(global_limit(c.num(2), "PurposefulHarbinger")),
        ],
        "(%d+)%% increased area of effect per power charge, up to a maximum of (%d+)%%" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(multiplier("PowerCharge"))
                .with_tag(global_limit(c.num(2), "VastPower")),
        ],
        "(%d+)%% increased chaos damage per (%d+) maximum mana, up to a maximum of (%d+)%%" => [
            inc("ChaosDamage", c.num(1))
                .with_tag(per_stat("Mana").div(c.num(2)))
                .with_tag(global_limit(c.num(3), "DarkIdeation")),
        ],
        "minions have %+(%d+)%% to damage over time multiplier per ghastly eye jewel affecting you, up to a maximum of %+(%d+)%%" => [
            minion(&base("DotMultiplier", c.num(1)).with_tag(multiplier("GhastlyEyeJewel").actor("parent")).with_tag(global_limit(c.num(2), "AmanamuGaze"))),
        ],
        "(%d+)%% increased effect of arcane surge on you per hypnotic eye jewel affecting you, up to a maximum of (%d+)%%" => [
            inc("ArcaneSurgeEffect", c.num(1))
                .with_tag(multiplier("HypnoticEyeJewel"))
                .with_tag(global_limit(c.num(2), "KurgalGaze")),
        ],
        "(%d+)%% increased main hand critical hit chance per murderous eye jewel affecting you, up to a maximum of (%d+)%%" => [
            inc("CritChance", c.num(1))
                .with_tag(multiplier("MurderousEyeJewel"))
                .with_tag(global_limit(c.num(2), "TecrodGazeMainHand"))
                .with_tag(condition("MainHandAttack")),
        ],
        "%+(%d+)%% to off hand critical damage bonus per murderous eye jewel affecting you, up to a maximum of %+(%d+)%%" => [
            base("CritMultiplier", c.num(1))
                .with_tag(multiplier("MurderousEyeJewel"))
                .with_tag(global_limit(c.num(2), "TecrodGazeOffHand"))
                .with_tag(condition("OffHandAttack")),
        ],
        "nearby allies' damage with hits is lucky" => [
            allies_aura(&base("LuckyHitsChance", 100.0)),
        ],
        "damage with hits is lucky against heavy stunned enemies" => [
            base("LuckyHitsChance", 100.0).with_tag(enemy_condition("HeavyStunned")),
        ],
        "damage with hits is lucky against enemies that are on low life" => [
            base("LuckyHitsChance", 100.0).with_tag(enemy_condition("LowLife")),
        ],
        "your damage with hits is lucky" => [base("LuckyHitsChance", 100.0)],
        "damage of ambushing hits with this weapon is lucky" => [
            base("LuckyHitsChance", 100.0)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(condition("InStealth"))
                .with_tag(skill_type("Attack")),
        ],
        "ambushing hits with this weapon inflict bleeding" => [
            base("BleedChance", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(condition("InStealth"))
                .with_tag(skill_type("Attack")),
        ],
        "ambushing strikes are lunaris boosted" => [
            base("PhysicalDamageConvertToCold", 100.0)
                .with_tag(condition("InStealth"))
                .with_tag(skill_type("Strike")),
            inc("EnemyFreezeBuildup", 100.0)
                .with_tag(condition("InStealth"))
                .with_tag(skill_type("Strike")),
        ],
        "(%w+) damage with hits is lucky" => { lucky_hits(c.text(1)) },
        "(%d+)%% chance for (%w*) ?damage with hits to be lucky" => [
            base(&format!("{}LuckyHitsChance", capitalize(c.text(2))), c.num(1)),
        ],
        "elemental damage with hits is lucky while you are shocked" => [
            flag("ElementalLuckHits").with_tag(condition("Shocked")),
        ],
        "break (%d+)%% of armour on heavy stunning an enemy" => [
            flag("Condition:CanArmourBreak").with_tag(global_effect("Buff", "ArmourBreak")),
        ],
        "break (%d+)%% increased armour" => [inc("ArmourBreakPerHit", c.num(1))],
        "break (%d+)%% increased armour on enemies affected by ailments" => [
            inc("ArmourBreakPerHit", c.num(1))
                .with_tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Electrocuted", "Ignited", "Poisoned", "Bleeding"])),
        ],
        "hits break (%d+)%% increased armour on targets with ailments" => [
            inc("ArmourBreakPerHit", c.num(1))
                .with_tag(any_actor_condition("enemy", &["Frozen", "Chilled", "Shocked", "Electrocuted", "Ignited", "Poisoned", "Bleeding"])),
        ],
        "allies' aura buffs do not affect you" => [flag("AlliesAurasCannotAffectSelf")],
        "(%d+)%% increased effect of non%-curse auras from your skills on enemies" => [
            inc("DebuffEffect", c.num(1))
                .with_tag(skill_type("Aura"))
                .with_tag(skill_type("AppliesCurse").negated()),
            inc("AuraEffect", c.num(1)).with_tag(ModTag::skill_name(&["Death Aura"])),
        ],
        "enemies can have 1 additional curse" => [base("EnemyCurseLimit", 1.0)],
        "you can apply an additional curse" => [base("EnemyCurseLimit", 1.0)],
        "you can apply an additional curse while affected by malevolence" => [
            base("EnemyCurseLimit", 1.0).with_tag(condition("AffectedByMalevolence")),
        ],
        "you can apply an additional curse while at maximum power charges" => [
            base("EnemyCurseLimit", 1.0)
                .with_tag(stat_at_least_stat("PowerCharges", "PowerChargesMax")),
        ],
        "you can apply one fewer curse" => [base("EnemyCurseLimit", -1.0)],
        "curses you inflict ignore curse limit" => [base("EnemyCurseLimit", 99.0)],
        "magnitudes of curses you inflict are zero" => [more("CurseEffect", -100.0)],
        "you can apply an additional mark" => [base("EnemyMarkLimit", 1.0)],
        "double activation delay of curses" => [more("CurseDelay", 100.0)],
        "curses have no activation delay" => [more("CurseDelay", -100.0)],
        "curses on enemies in your chilling areas have (%d+)%% increased effect" => [
            inc("CurseEffect", c.num(1)).with_tag(enemy_condition("InChillingArea")),
        ],
        "hexes you inflict have their effect increased by twice their doom instead" => [
            more("DoomEffect", 100.0),
        ],
        "nearby enemies have an additional (%d+)%% chance to receive a critical hit" => [
            enemy(&base("SelfExtraCritChance", c.num(1))),
        ],
        "nearby enemies have (%-%d+)%% to all resistances" => [
            enemy(&base("ElementalResist", c.num(1))),
            enemy(&base("ChaosResist", c.num(1))),
        ],
        "enemies ignited or chilled by you have (%-%d+)%% to elemental resistances" => [
            enemy(&base("ElementalResist", c.num(1)))
                .with_tag(any_actor_condition("enemy", &["Ignited", "Chilled"])),
        ],
        "enemies in your presence have at least (%d+)%% of life reserved" => [
            enemy(&base("LifeReservationPercent", c.num(1)).with_tag(enemy_condition("EnemyInPresence"))),
        ],
        "targets cursed by you have at least (%d+)%% of life reserved" => [
            enemy(&base("LifeReservationPercent", c.num(1)).with_tag(condition("Cursed"))),
        ],
        "enemies in your presence count as being on low life" => [
            enemy(&flag("Condition:LowLife")).with_tag(condition("EnemyInPresence")),
        ],
        "enemies in your presence are hindered" => [
            enemy(&flag("Condition:Hindered")).with_tag(condition("EnemyInPresence")),
        ],
        "enemies in your presence have fire exposure" => [
            enemy(&base("FireExposure", 30.0).with_tag(enemy_condition("EnemyInPresence"))),
        ],
        "your hits inflict decay, dealing (%d+) chaos damage per second for %d+ seconds" => [
            list("SkillData", entry(&[("key", "decay".into()), ("value", c.num(1).into()), ("merge", "MAX".into())])),
        ],
        "inflict decay on enemies you curse with hex or mark skills, dealing (%d+) chaos damage per second for %d+ seconds" => [
            list("SkillData", entry(&[("key", "decay".into()), ("value", c.num(1).into()), ("merge", "MAX".into())]))
                .with_tag(enemy_condition("Cursed")),
        ],
        "inflict decay on enemies you curse with hex skills, dealing (%d+) chaos damage per second for %d+ seconds" => [
            list("SkillData", entry(&[("key", "decay".into()), ("value", c.num(1).into()), ("merge", "MAX".into())]))
                .with_tag(enemy_condition("Cursed")),
        ],
        "temporal chains has (%d+)%% reduced effect on you" => [
            inc("CurseEffectOnSelf", -c.num(1)).with_tag(ModTag::skill_name(&["Temporal Chains"])),
        ],
        "unaffected by temporal chains" => [
            more("CurseEffectOnSelf", -100.0)
                .with_tag(ModTag::skill_name(&["Temporal Chains"]))
                .with_tag(ModTag::Unscalable),
        ],
        "([%+%-][%d%.]+) seconds to cat's stealth duration" => [
            base("PrimaryDuration", c.num(1)).with_tag(ModTag::skill_name(&["Aspect of the Cat"])),
        ],
        "([%+%-][%d%.]+) seconds to cat's agility duration" => [
            base("SecondaryDuration", c.num(1))
                .with_tag(ModTag::skill_name(&["Aspect of the Cat"])),
        ],
        "([%+%-][%d%.]+) seconds to avian's might duration" => [
            base("PrimaryDuration", c.num(1))
                .with_tag(ModTag::skill_name(&["Aspect of the Avian"])),
        ],
        "([%+%-][%d%.]+) seconds to avian's flight duration" => [
            base("SecondaryDuration", c.num(1))
                .with_tag(ModTag::skill_name(&["Aspect of the Avian"])),
        ],
        "aspect of the spider can inflict spider's web on enemies an additional time" => [
            skill_mod(&base("Multiplier:SpiderWebApplyStackMax", 1.0))
                .with_tag(ModTag::skill_name(&["Aspect of the Spider"])),
        ],
        "aspect of the avian also grants avian's might and avian's flight to nearby allies" => [
            skill_mod(&flag("BuffAppliesToAllies"))
                .with_tag(ModTag::skill_name(&["Aspect of the Avian"])),
        ],
        "enemies you mark take (%d+)%% increased damage" => [
            enemy(&inc("DamageTaken", c.num(1))).with_tag(enemy_condition("Marked")),
        ],
        "you count as on low life" => [flag("Condition:LowLife")],
        "you count as on low life while you are cursed with vulnerability" => [
            flag("Condition:LowLife").with_tag(condition("AffectedByVulnerability")),
        ],
        "you count as on full life while you are cursed with vulnerability" => [
            flag("Condition:FullLife").with_tag(condition("AffectedByVulnerability")),
        ],
        "if you consumed a corpse recently, you and nearby allies regenerate (%d+)%% of life per second" => [
            aura(&base("LifeRegenPercent", c.num(1)))
                .with_tag(condition("ConsumedCorpseRecently")),
        ],
        "if you have blocked recently, you and nearby allies regenerate (%d+)%% of life per second" => [
            aura(&base("LifeRegenPercent", c.num(1))).with_tag(condition("BlockedRecently")),
        ],
        "you are at maximum chance to block attack damage if you have not blocked recently" => [
            flag("MaxBlockIfNotBlockedRecently").with_tag(condition("BlockedRecently").negated()),
        ],
        "you are at maximum chance to block spell damage if you have not blocked recently" => [
            flag("MaxSpellBlockIfNotBlockedRecently")
                .with_tag(condition("BlockedRecently").negated()),
        ],
        "%+(%d+)%% chance to block attack damage if you have not blocked recently" => [
            base("BlockChance", c.num(1)).with_tag(condition("BlockedRecently").negated()),
        ],
        "chance to block damage is lucky" => [
            flag("BlockChanceIsLucky"),
            flag("ProjectileBlockChanceIsLucky"),
            flag("SpellBlockChanceIsLucky"),
            flag("SpellProjectileBlockChanceIsLucky"),
        ],
        "y?o?u?r? ?chance to block is lucky" => [
            flag("BlockChanceIsLucky"),
            flag("ProjectileBlockChanceIsLucky"),
            flag("SpellBlockChanceIsLucky"),
            flag("SpellProjectileBlockChanceIsLucky"),
        ],
        "y?o?u?r? ?chance to block is unlucky" => [
            flag("BlockChanceIsUnlucky"),
            flag("ProjectileBlockChanceIsUnlucky"),
            flag("SpellBlockChanceIsUnlucky"),
            flag("SpellProjectileBlockChanceIsUnlucky"),
        ],
        "chance to block attack or spell damage is lucky if you've blocked recently" => [
            flag("BlockChanceIsLucky").with_tag(condition("BlockedRecently")),
            flag("ProjectileBlockChanceIsLucky").with_tag(condition("BlockedRecently")),
            flag("SpellBlockChanceIsLucky").with_tag(condition("BlockedRecently")),
            flag("SpellProjectileBlockChanceIsLucky").with_tag(condition("BlockedRecently")),
        ],
        "([%d%.]+)%% of evasion rating is regenerated as life per second while focus?sed" => [
            base("LifeRegen", 1.0)
                .with_tag(percent_stat("Evasion", c.num(1)))
                .with_tag(condition("Focused")),
        ],
        "nearby allies have (%d+)%% increased defences per (%d+) strength you have" => [
            allies_aura(&inc("Defences", c.num(1))).with_tag(per_stat("Str").div(c.num(2))),
        ],
        "nearby allies have %+(%d+)%% to critical damage bonus per (%d+) dexterity you have" => [
            allies_aura(&base("CritMultiplier", c.num(1))).with_tag(per_stat("Dex").div(c.num(2))),
        ],
        "nearby allies have (%d+)%% increased cast speed per (%d+) intelligence you have" => [
            allies_aura(&inc("Speed", c.num(1)).with_flags(ModFlags::CAST))
                .with_tag(per_stat("Int").div(c.num(2))),
        ],
        "quicksilver flasks you use also apply to nearby allies" => [
            flag("QuickSilverAppliesToAllies"),
        ],
        "you gain divinity for %d+ seconds on reaching maximum divine charges" => [
            more("ElementalDamage", 50.0).with_tag(condition("Divinity")),
            more("ElementalDamageTaken", -20.0).with_tag(condition("Divinity")),
        ],
        "your nearby party members maximum endurance charges is equal to yours" => [
            flag("PartyMemberMaximumEnduranceChargesEqualToYours"),
        ],
        "your maximum endurance charges is equal to your maximum frenzy charges" => [
            flag("MaximumEnduranceChargesIsMaximumFrenzyCharges"),
        ],
        "your maximum frenzy charges is equal to your maximum power charges" => [
            flag("MaximumFrenzyChargesIsMaximumPowerCharges"),
        ],
        "your curse limit is equal to your maximum power charges" => [
            flag("CurseLimitIsMaximumPowerCharges"),
        ],
        "consecrated ground you create while affected by zealotry causes enemies to take (%d+)%% increased damage" => [
            enemy(&inc("DamageTakenConsecratedGround", c.num(1)))
                .with_tag(enemy_condition("OnConsecratedGround"))
                .with_tag(condition("AffectedByZealotry")),
        ],
        "if you've warcried recently, you and nearby allies have (%d+)%% increased attack, cast and movement speed" => [
            aura(&inc("Speed", c.num(1))).with_tag(condition("UsedWarcryRecently")),
            aura(&inc("MovementSpeed", c.num(1))).with_tag(condition("UsedWarcryRecently")),
        ],
        "(%d+)%% increased movement speed while on full life" => [
            inc("MovementSpeed", c.num(1)).with_tag(condition("FullLife")),
        ],
        "when you warcry, you and nearby allies gain onslaught for 4 seconds" => [
            aura(&flag("Onslaught")).with_tag(condition("UsedWarcryRecently")),
        ],
        "warcries grant arcane surge to you and allies, with (%d+)%% increased effect per (%d+) power, up to (%d+)%%" => [
            aura(&flag("Condition:ArcaneSurge")).with_tag(condition("UsedWarcryRecently")),
            inc("ArcaneSurgeEffect", c.num(1))
                .with_tag(per_stat("WarcryPower").div(c.num(2)))
                .with_tag(global_limit(c.num(3), "Brinerot Flag"))
                .with_tag(condition("UsedWarcryRecently")),
        ],
        "gain arcane surge after spending a total of (%d+) mana" => [
            aura(&flag("Condition:ArcaneSurge")).with_tag(at_least("ManaSpentRecently", c.num(1))),
        ],
        "gain arcane surge after spending a total of (%d+) life" => [
            aura(&flag("Condition:ArcaneSurge")).with_tag(at_least("LifeSpentRecently", c.num(1))),
        ],
        "gain arcane surge when you use a mana flask" => [
            flag("Condition:ArcaneSurge").with_tag(condition("UsingManaFlask")),
        ],
        "arcane surge grants more life regeneration rate instead of mana regeneration rate" => [
            flag("ArcaneSurgeLifeRegen"),
        ],
        "(%d+)%% chance to gain onslaught on killing hits with this weapon" => [
            flag("Onslaught").with_tag(condition("KilledRecently")),
        ],
        "gain onslaught for (%d+) seconds on hit while at maximum frenzy charges" => [
            flag("Onslaught")
                .with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax"))
                .with_tag(condition("HitRecently")),
        ],
        "enemies in your chilling areas take (%d+)%% increased lightning damage" => [
            enemy(&inc("LightningDamageTaken", c.num(1)))
                .with_tag(enemy_condition("InChillingArea")),
        ],
        "warcries count as having (%d+) additional nearby enemies" => [
            base("Multiplier:WarcryNearbyEnemies", c.num(1)),
        ],
        "enemies taunted by your warcries take (%d+)%% increased damage" => [
            enemy(&inc("DamageTaken", c.num(1)).with_tag(condition("Taunted")))
                .with_tag(condition("UsedWarcryRecently")),
        ],
        "warcries have minimum of (%d+) power" => [flag("CryWolfMinimumPower")],
        "warcries have infinite power" => [flag("WarcryInfinitePower")],
        "your warcries do not grant buffs or charges to you" => [flag("CannotGainWarcryBuffs")],
        "(%d+)%% chance to inflict corrosion on hit with attacks" => [flag("Condition:CanCorrode")],
        "(%d+)%% chance to inflict withered for (%d+) seconds on hit" => [
            flag("Condition:CanWither"),
        ],
        "spells have a (%d+)%% chance to inflict withered for (%d+) seconds on hit" => [
            flag("Condition:CanWither"),
        ],
        "withered you inflict also increase[sd] chaos hit damage taken" => [
            flag("WitheredAddsChaosHitDamageTaken"),
        ],
        "withered you inflict also increase[sd] fire hit damage taken" => [
            flag("WitheredAddsFireHitDamageTaken"),
        ],
        "melee weapon hits inflict (%d+) withered debuffs for (%d+) seconds" => [
            flag("Condition:CanWither"),
        ],
        "inflict withered for (%d+) seconds on hit if you've cast (.-) in the past (%d+) seconds" => [
            flag("Condition:CanWither")
                .with_tag(condition(&format!("SelfCast{}", pascal_case(c.text(2))))),
        ],
        "(%d+)%% chance for attack hits to apply t?e?n? ?incision" => [
            flag("Condition:CanInflictIncision"),
        ],
        "(%d+)%% chance to inflict withered for (%d+) seconds on hit with this weapon" => [
            flag("Condition:CanWither"),
        ],
        "(%d+)%% chance to inflict withered for two seconds on hit if there are (%d+) or fewer withered debuffs on enemy" => [
            flag("Condition:CanWither"),
        ],
        "inflict withered for (%d+) seconds on hit with this weapon" => [
            flag("Condition:CanWither"),
        ],
        "minions have (%d+)%% chance to inflict withered on hit" => [flag("Condition:CanWither")],
        "enemies take (%d+)%% increased elemental damage from your hits for each withered you have inflicted on them" => [
            enemy(&inc("ElementalDamageTaken", c.num(1)).with_tag(multiplier("WitheredStack").limit(15.0))),
        ],
        "enemies you apply incision to take (%d+)%% increased physical damage per incision" => [
            enemy(&inc("PhysicalDamageTaken", c.num(1)).with_tag(multiplier("IncisionStack"))),
        ],
        "your hits cannot penetrate or ignore elemental resistances" => [
            flag("CannotElePenIgnore"),
        ],
        "nearby enemies have malediction" => [enemy(&flag("HasMalediction"))],
        "gain shaper's presence for 10 seconds when you kill a rare or unique enemy" => [
            aura(&flag("HasShapersPresence")).with_tag(condition("KilledUniqueEnemy")),
        ],
        "gain maddening presence for 10 seconds when you kill a rare or unique enemy" => [
            enemy(&flag("HasMaddeningPresence")).with_tag(condition("KilledUniqueEnemy")),
        ],
        "elemental damage you deal with hits is resisted by lowest elemental resistance instead" => [
            flag("ElementalDamageUsesLowestResistance"),
        ],
        "enemies in your presence resist elemental damage based on their lowest resistance" => [
            flag("ElementalDamageUsesLowestResistance").with_tag(condition("EnemyInPresence")),
        ],
        "enemies in your presence have no elemental resistances" => [
            enemy(&set("FireResist", 0.0).with_tag(enemy_condition("EnemyInPresence"))),
            enemy(&set("ColdResist", 0.0).with_tag(enemy_condition("EnemyInPresence"))),
            enemy(&set("LightningResist", 0.0).with_tag(enemy_condition("EnemyInPresence"))),
        ],
        "chaos resistance of enemies in your presence is 0" => [
            enemy(&set("ChaosResist", 0.0).with_tag(enemy_condition("EnemyInPresence"))),
        ],
    }
}
