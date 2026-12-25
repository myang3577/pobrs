//! Lines of the ascendancies from Gladiator to Lich.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    allies_aura, aura, base, capitalize, enemy, entry, flag, inc, list, max, more, nested,
    pascal_case, set, skill_data, skill_mod,
};
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, global_effect, global_limit, multiplier,
    per_stat, percent_stat, skill_type,
};

special_lines! {
    pub(in crate::mod_parser) static GLADIATOR_TO_LICH |c| {
        "fire damage from hits contributes to shock chance instead of flammability and ignite magnitudes" => [
            flag("FireCanShock"),
            flag("FireCannotIgnite"),
        ],
        "cold damage from hits contributes to flammability and ignite magnitudes instead of chill magnitude or freeze buildup" => [
            flag("ColdCanIgnite"),
            flag("ColdCannotChill"),
            flag("ColdCannotFreeze"),
        ],
        "lightning damage from hits contributes to freeze buildup instead of shock chance" => [
            flag("LightningCanFreeze"),
            flag("LightningCannotShock"),
        ],
        "all damage from hits contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(1)))),
        ],
        "all damage from hits with this weapon contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(1))))
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "all damage from hits against (%a+) targets contributes to (%a+) magnitude" => [
            flag(&format!("Can{}", capitalize(c.text(2))))
                .with_tag(enemy_condition(&capitalize(c.text(1)))),
        ],
        "primal aegis can take (%d+) elemental damage per allocated notable passive skill" => [
            max("ElementalAegisValue", c.num(1))
                .with_tag(multiplier("AllocatedNotable"))
                .with_tag(global_effect("Buff", ""))
                .with_tag(ModTag::Unscalable),
        ],
        "chance to block spell damage is equal to chance to block attack damage" => [
            flag("SpellBlockChanceIsBlockChance"),
        ],
        "maximum chance to block spell damage is equal to maximum chance to block attack damage" => [
            flag("SpellBlockChanceMaxIsBlockChanceMax"),
        ],
        "attack damage is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            base("LuckyHitsChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("BlockedRecently")),
        ],
        "attack damage while dual wielding is lucky if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            base("LuckyHitsChance", 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("BlockedRecently"))
                .with_tag(condition("DualWielding")),
        ],
        "hits ignore enemy monster physical damage reduction if you[' ]h?a?ve blocked in the past (%d+) seconds" => [
            flag("IgnoreEnemyPhysicalDamageReduction").with_tag(condition("BlockedRecently")),
        ],
        "(%d+)%% more attack and movement speed per challenger charge" => [
            more("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(multiplier("ChallengerCharge")),
            more("MovementSpeed", c.num(1)).with_tag(multiplier("ChallengerCharge")),
        ],
        "gain (%d+)%% chance to block from equipped shield instead of the shield's value" => [
            set("ReplaceShieldBlock", c.num(1)).with_tag(condition("UsingShield")),
        ],
        "gain (%d+)%% base chance to block from equipped shield instead of the shield's value" => [
            set("ReplaceShieldBlock", c.num(1)).with_tag(condition("UsingShield")),
        ],
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for each second they've ever been in your presence, up to a maximum of (%d+)%%" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(multiplier("EnemyPresenceSeconds").actor("enemy").limit(c.num(2)))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "deal (%d+)%% more damage with hits and ailments to rare and unique enemies for every (%d+) seconds they've ever been in your presence, up to a maximum of (%d+)%%" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(multiplier("EnemyPresenceSeconds").actor("enemy").div(c.num(2)).limit(c.num(3)))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "(%d+)%% more damage with hits and ailments against enemies that are on low life while you are wielding an axe" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("LowLife"))
                .with_tag(condition("UsingAxe")),
        ],
        "retaliation skills have (%d+)%% increased speed" => [
            inc("Speed", c.num(1)).with_tag(skill_type("Retaliation")),
            inc("WarcrySpeed", c.num(1))
                .with_keyword_flags(KeywordFlags::WARCRY)
                .with_tag(skill_type("Retaliation")),
        ],
        "grants armour equal to (%d+)%% of your reserved life to you and nearby allies" => [
            list("GrantReservedLifeAsAura", entry(&[("mod", nested(&base("Armour", c.num(1) / 100.0)))])),
        ],
        "grants armour equal to (%d+)%% of your reserved mana to you and nearby allies" => [
            list("GrantReservedManaAsAura", entry(&[("mod", nested(&base("Armour", c.num(1) / 100.0)))])),
        ],
        "grants maximum energy shield equal to (%d+)%% of your reserved mana to you and nearby allies" => [
            list("GrantReservedManaAsAura", entry(&[("mod", nested(&base("EnergyShield", c.num(1) / 100.0)))])),
        ],
        "warcries cost no mana" => [
            more("ManaCost", -100.0).with_keyword_flags(KeywordFlags::WARCRY),
        ],
        "%+(%d+)%% chance to block attack damage for %d seconds? every %d seconds" => [
            base("BlockChance", c.num(1)).with_tag(condition("BastionOfHopeActive")),
        ],
        "if you've blocked in the past %d+ seconds, you and nearby allies cannot be stunned" => [
            aura(&flag("StunImmune"))
                .with_tag(condition("BlockedRecently"))
                .with_tag(ModTag::Unscalable),
        ],
        "if you've attacked recently, you and nearby allies have %+(%d+)%% chance to block attack damage" => [
            aura(&base("BlockChance", c.num(1))).with_tag(condition("AttackedRecently")),
        ],
        "if you've cast a spell recently, you and nearby allies have %+(%d+)%% chance to block spell damage" => [
            aura(&base("SpellBlockChance", c.num(1))).with_tag(condition("CastSpellRecently")),
        ],
        "while there is at least one nearby ally, you and nearby allies deal (%d+)%% more damage" => [
            aura(&more("Damage", c.num(1))).with_tag(at_least("NearbyAlly", 1.0)),
        ],
        "while there are at least five nearby allies, you and nearby allies have onslaught" => [
            aura(&flag("Onslaught")).with_tag(at_least("NearbyAlly", 5.0)),
        ],
        "linked targets and allies in your link beams have %+(%d+)%% to all maximum elemental resistances" => [
            allies_aura(&base("ElementalResistMax", c.num(1)).with_tag(condition("AffectedByLink").negated()))
                .with_tag(at_least("LinkedTargets", 1.0)),
            list("ExtraLinkEffect", entry(&[("mod", nested(&base("ElementalResistMax", c.num(1)).with_tag(ModTag::Unscalable)))])),
        ],
        "enemies in your link beams cannot apply elemental ailments" => [
            flag("ElementalAilmentImmune").with_tag(enemy_condition("BetweenYouAndLinkedTarget")),
        ],
        "(%d+)%% of damage from hits is taken from your sentinel of radiance's life before you" => [
            base("takenFromRadianceSentinelBeforeYou", c.num(1)),
        ],
        "you and your totems regenerate ([%d%.]+)%% of life per second for each summoned totem" => [
            base("LifeRegenPercent", c.num(1)).with_tag(per_stat("TotemsSummoned")),
        ],
        "enemies take (%d+)%% increased damage for each of your brands attached to them" => [
            enemy(&inc("DamageTaken", c.num(1)).with_tag(multiplier("BrandsAttached"))),
        ],
        "non%-damaging ailments have (%d+)%% reduced effect on you while you have arcane surge" => [
            inc("SelfChillEffect", -c.num(1)).with_tag(condition("AffectedByArcaneSurge")),
            inc("SelfFreezeEffect", -c.num(1)).with_tag(condition("AffectedByArcaneSurge")),
            inc("SelfShockEffect", -c.num(1)).with_tag(condition("AffectedByArcaneSurge")),
        ],
        "immun[ei]t?y? to elemental ailments while you have arcane surge" => [
            flag("ElementalAilmentImmune").with_tag(condition("AffectedByArcaneSurge")),
        ],
        "brands have (%d+)%% more activation frequency if (%d+)%% of attached duration expired" => [
            more("BrandActivationFrequency", c.num(1)).with_tag(condition("BrandLastQuarter")),
        ],
        "arcane surge grants (%d+)%% more spell damage to you" => [
            max("ArcaneSurgeDamage", c.num(1)),
        ],
        "critical hits ignore enemy monster elemental resistances" => [
            flag("IgnoreElementalResistances").with_tag(condition("CriticalStrike")),
        ],
        "non%-critical hits penetrate (%d+)%% of enemy elemental resistances" => [
            base("ElementalPenetration", c.num(1)).with_tag(condition("CriticalStrike").negated()),
        ],
        "consecrated ground you create applies (%d+)%% increased damage taken to enemies" => [
            enemy(&inc("DamageTakenConsecratedGround", c.num(1)).with_tag(condition("OnConsecratedGround"))),
        ],
        "you have consecrated ground around you while stationary" => [
            flag("Condition:OnConsecratedGround").with_tag(condition("Stationary")),
        ],
        "consecrated ground you create grants immun[ei]t?y? to elemental ailments to you and allies" => [
            aura(&flag("ElementalAilmentImmune").with_tag(condition("OnConsecratedGround"))),
        ],
        "gain fanaticism for 4 seconds on reaching maximum fanatic charges" => [
            flag("Condition:CanGainFanaticism"),
        ],
        "(%d+)%% increased critical hit chance per point of strength or intelligence, whichever is lower" => [
            inc("CritChance", c.num(1))
                .with_tag(per_stat("Str"))
                .with_tag(condition("IntHigherThanStr")),
            inc("CritChance", c.num(1))
                .with_tag(per_stat("Int"))
                .with_tag(condition("IntHigherThanStr").negated()),
        ],
        "consecrated ground you create causes life regeneration to also recover energy shield for you and allies" => [
            aura(&flag("LifeRegenerationRecoversEnergyShield").with_tag(condition("OnConsecratedGround"))),
        ],
        "(%d+)%% more attack damage for each non%-instant spell you've cast in the past 8 seconds, up to a maximum of (%d+)%%" => [
            more("Damage", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(multiplier("CastLast8Seconds").limit(c.num(2)).limit_total()),
        ],
        "armour received from body armour is doubled" => [flag("Unbreakable")],
        "armour from equipped body armour is doubled" => [flag("Unbreakable")],
        "action speed cannot be modified to below base value" => [
            max("MinimumActionSpeed", 100.0).with_tag(ModTag::Unscalable),
        ],
        "movement speed cannot be modified to below base value" => [
            flag("MovementSpeedCannotBeBelowBase"),
        ],
        "you cannot be slowed to below base speed" => [
            max("MinimumActionSpeed", 100.0).with_tag(ModTag::Unscalable),
        ],
        "cannot be slowed to below base speed" => [
            max("MinimumActionSpeed", 100.0).with_tag(ModTag::Unscalable),
        ],
        "gain accuracy rating equal to your strength" => [
            base("Accuracy", 1.0).with_tag(per_stat("Str")),
        ],
        "gain accuracy rating equal to twice your strength" => [
            base("Accuracy", 2.0).with_tag(per_stat("Str")),
        ],
        "your life cannot change while you have energy shield" => [flag("EternalLife")],
        "while you are not on low mana, you and allies in your presence have unholy might" => [
            aura(&flag("Condition:UnholyMight")).with_tag(condition("LowMana").negated()),
        ],
        "(%d+)%% increased magnitude of unholy might buffs you grant per (%d+) maximum mana" => [
            aura(&base("Multiplier:UnholyMightMagnitude", c.num(1)).with_tag(per_stat("Mana").actor("parent").div(c.num(2)))),
        ],
        "non%-channelling spells cost an additional (%d+)%% of maximum energy shield" => [
            base("ESCostBase", 1.0)
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(percent_stat("EnergyShield", c.num(1)).floor())
                .with_tag(skill_type("Channel").negated()),
        ],
        "non%-channelling spells consume a power charge if able to deal (%d+)%% more damage" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(skill_type("Channel").negated())
                .with_tag(at_least("RemovablePowerCharge", 1.0)),
        ],
        "spells consume a power charge if able to deal (%d+)%% more damage" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(at_least("RemovablePowerCharge", 1.0)),
        ],
        "no inherent mana regeneration" => [flag("Condition:NoInherentManaRegen")],
        // The keyword text of the client gives the effect. At most one applies.
        "hulking form" => [
            inc("Life", 7.0).with_tag(global_limit(7.0, "HulkingFormLife")),
            base("DamageGainAsPhysical", 10.0).with_tag(global_limit(10.0, "HulkingFormDamage")),
            inc("AreaOfEffect", 10.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(global_limit(10.0, "HulkingFormArea")),
        ],
        "%+1 ring slot" => [flag("AdditionalRingSlot")],
        "you can equip up to 2 prospero's coins" => [flag("EnableProsperosCoins")],
        "regenerate (%D+) equal to ([%d%.]+)%% of maximum (%D+) per second" => [
            base(&format!("{}Regen", pascal_case(c.text(1))), 1.0)
                .with_tag(percent_stat(&pascal_case(c.text(3)), c.num(2))),
        ],
        "can socket a non%-unique basic jewel into the phylactery" => [],
        "spells for which this sacrifice was fully made deal (%d+)%% more damage" => [
            flag("EldritchEmpowerment"),
            more("Damage", c.num(1))
                .with_flags(ModFlags::SPELL)
                .with_tag(condition("EldritchEmpowermentSacrifice")),
        ],
        "skeletal minions you would create instead grant you umbral souls for each minion you would have created" => [
            flag("UmbralWell"),
        ],
        "your offerings affect you instead of your minions" => [
            skill_mod(&skill_data("buffNotPlayer", false.into()))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Pain Offering", "Soul Offering"])),
            skill_mod(&skill_data("buffMinions", false.into()))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Pain Offering", "Soul Offering"])),
        ],
        "offerings created by culling enemies have (%d+)%% increased effect per power of culled enemy" => [
            flag("UnwillingOffering"),
            skill_mod(&inc("BuffEffect", c.num(1)).with_tag(multiplier("UnwillingOfferingPower").limit(20.0)))
                .with_tag(ModTag::skill_name(&["Bone Offering", "Pain Offering", "Soul Offering"])),
        ],
    }
}
