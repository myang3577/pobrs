//! Charges, equipment that cannot be used, and damage types that are not dealt.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, flag, inc, list, more, set, skill_data};
use crate::mod_parser::tags::{
    TagFields, any_skill_type, condition, enemy_condition, per_stat, skill_type, slot_number,
    socketed_in, stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static RESTRICTIONS |c| {
        "fully broken armour effects also apply to fire damage taken from hits" => [
            flag("ArmourBreakFireDamageTaken"),
        ],
        "fully broken armour you inflict also increases fire damage taken from hits" => [
            flag("ArmourBreakFireDamageTaken"),
        ],
        "fully broken armour you inflict also increases cold and lightning damage taken from hits" => [
            flag("ArmourBreakColdDamageTaken"),
            flag("ArmourBreakLightningDamageTaken"),
        ],
        "can't use c?h?e?s?t? ?b?o?d?y? ?armour" => [flag("CanNotUseBody")],
        "can't use helmet" => [flag("CanNotUseHelmet")],
        "can't use other rings" => [
            flag("CanNotUseRightRing").with_tag(slot_number(1)),
            flag("CanNotUseLeftRing").with_tag(slot_number(2)),
        ],
        "uses both hand slots" => [
            flag("CanNotUseRightWeapon").with_tag(slot_number(1)),
            flag("CanNotUseLeftWeapon").with_tag(slot_number(2)),
        ],
        "cannot use charms" => [set("CharmLimit", 0.0)],
        "boneshatter has (%d+)%% chance to grant %+1 trauma" => [
            base("ExtraTrauma", c.num(1)).with_tag(ModTag::skill_name(&["Boneshatter"])),
        ],
        "your minimum frenzy, endurance and power charges are equal to your maximum while you are stationary" => [
            flag("MinimumFrenzyChargesIsMaximumFrenzyCharges").with_tag(condition("Stationary")),
            flag("MinimumEnduranceChargesIsMaximumEnduranceCharges")
                .with_tag(condition("Stationary")),
            flag("MinimumPowerChargesIsMaximumPowerCharges").with_tag(condition("Stationary")),
        ],
        "minimum power charges equal to maximum while stationary" => [
            flag("MinimumPowerChargesIsMaximumPowerCharges").with_tag(condition("Stationary")),
        ],
        "minimum frenzy charges equal to maximum while stationary" => [
            flag("MinimumFrenzyChargesIsMaximumFrenzyCharges").with_tag(condition("Stationary")),
        ],
        "minimum endurance charges equal to maximum while stationary" => [
            flag("MinimumEnduranceChargesIsMaximumEnduranceCharges")
                .with_tag(condition("Stationary")),
        ],
        "count as having maximum number of power charges" => [flag("HaveMaximumPowerCharges")],
        "count as having maximum number of frenzy charges" => [flag("HaveMaximumFrenzyCharges")],
        "count as having maximum number of endurance charges" => [
            flag("HaveMaximumEnduranceCharges"),
        ],
        "quarterstaff skills that consume power charges count as consuming an additional power charge" => [
            base("Multiplier:ExtraConsumablePowerCharges", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(condition("UsingQuarterstaff")),
        ],
        "leftmost (%d+) magic utility flasks constantly apply their flask effects to you" => [
            base("ActiveMagicUtilityFlasks", c.num(1)),
        ],
        "marauder: melee skills have (%d+)%% increased area of effect" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(condition("ConnectedToMarauderStart"))
                .with_tag(skill_type("Melee")),
        ],
        "intelligence provides no bonus to energy shield" => [flag("NoIntBonusToES")],
        "intelligence provides no inherent bonus to energy shield" => [flag("NoIntBonusToES")],
        "gain accuracy rating equal to your intelligence" => [
            base("Accuracy", 1.0).with_tag(per_stat("Int")),
        ],
        "intelligence is added to accuracy rating with wands" => [
            base("Accuracy", 1.0).with_flags(ModFlags::WAND).with_tag(per_stat("Int")),
        ],
        "dexterity's accuracy bonus instead grants %+(%d+) to accuracy rating per dexterity" => [
            set("DexAccBonusOverride", c.num(1)),
        ],
        "(%d+)%% increased accuracy rating against enemies you mark" => [
            inc("AccuracyVsEnemy", c.num(1)).with_tag(enemy_condition("Marked")),
        ],
        "(%d+)%% more accuracy rating against enemies you mark" => [
            more("AccuracyVsEnemy", c.num(1)).with_tag(enemy_condition("Marked")),
        ],
        "%+(%d+) to accuracy against bleeding enemies" => [
            base("AccuracyVsEnemy", c.num(1)).with_tag(enemy_condition("Bleeding")),
        ],
        "y?o?u? ?cannot recover energy shield to above armour" => [flag("ArmourESRecoveryCap")],
        "cannot recover energy shield to above evasion rating" => [flag("EvasionESRecoveryCap")],
        "warcries empower (%d+) additional attacks?" => [base("ExtraEmpoweredAttacks", c.num(1))],
        "warcries empower an additional attack" => [base("ExtraEmpoweredAttacks", 1.0)],
        "warcries have (%d+)%% chance to empower (%d+) additional attacks?" => [
            base("ExtraEmpoweredAttacks", c.num(1) * c.num(2) / 100.0),
        ],
        "skills deal (%d+)%% more damage for each warcry exerting them" => [
            more("EchoesExertAverageIncrease", c.num(1)),
        ],
        "iron reflexes while stationary" => [
            list("Keystone", "Iron Reflexes".into()).with_tag(condition("Stationary")),
        ],
        "you have iron reflexes while at maximum frenzy charges" => [
            list("Keystone", "Iron Reflexes".into())
                .with_tag(stat_at_least_stat("FrenzyCharges", "FrenzyChargesMax")),
        ],
        "you have zealot's oath if you haven't been hit recently" => [
            list("Keystone", "Zealot's Oath".into())
                .with_tag(condition("BeenHitRecently").negated()),
        ],
        "deal no physical damage" => [flag("DealNoPhysical")],
        "deal no cold damage" => [flag("DealNoCold")],
        "deal no fire damage" => [flag("DealNoFire")],
        "deal no lightning damage" => [flag("DealNoLightning")],
        "deal no elemental damage" => [
            flag("DealNoLightning"),
            flag("DealNoCold"),
            flag("DealNoFire"),
        ],
        "deal no chaos damage" => [flag("DealNoChaos")],
        "you deal no damage over time" => [flag("DealNoDamageOverTime")],
        "deal no damage" => [
            flag("DealNoLightning"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoChaos"),
            flag("DealNoPhysical"),
        ],
        "you can't deal damage with skills yourself" => [
            flag("DealNoLightning")
                .with_tag(any_skill_type(&["SummonsTotem", "RemoteMined", "Trapped"]).negated())
                .with_tag(condition("usedByMirage").negated()),
            flag("DealNoCold")
                .with_tag(any_skill_type(&["SummonsTotem", "RemoteMined", "Trapped"]).negated())
                .with_tag(condition("usedByMirage").negated()),
            flag("DealNoFire")
                .with_tag(any_skill_type(&["SummonsTotem", "RemoteMined", "Trapped"]).negated())
                .with_tag(condition("usedByMirage").negated()),
            flag("DealNoChaos")
                .with_tag(any_skill_type(&["SummonsTotem", "RemoteMined", "Trapped"]).negated())
                .with_tag(condition("usedByMirage").negated()),
            flag("DealNoPhysical")
                .with_tag(any_skill_type(&["SummonsTotem", "RemoteMined", "Trapped"]).negated())
                .with_tag(condition("usedByMirage").negated()),
        ],
        "deal no non%-elemental damage" => [flag("DealNoPhysical"), flag("DealNoChaos")],
        "deal no non%-lightning damage" => [
            flag("DealNoPhysical"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoChaos"),
        ],
        "deal no non%-physical damage" => [
            flag("DealNoLightning"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoChaos"),
        ],
        "cannot deal non%-chaos damage" => [
            flag("DealNoPhysical"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoLightning"),
        ],
        "deal no physical or elemental damage" => [
            flag("DealNoPhysical"),
            flag("DealNoCold"),
            flag("DealNoFire"),
            flag("DealNoLightning"),
        ],
        "deal no damage when not on low life" => [
            flag("DealNoLightning").with_tag(condition("LowLife").negated()),
            flag("DealNoCold").with_tag(condition("LowLife").negated()),
            flag("DealNoFire").with_tag(condition("LowLife").negated()),
            flag("DealNoChaos").with_tag(condition("LowLife").negated()),
            flag("DealNoPhysical").with_tag(condition("LowLife").negated()),
        ],
        "your curses can apply to hexproof enemies" => [flag("CursesIgnoreHexproof")],
        "your hexes can affect hexproof enemies" => [flag("CursesIgnoreHexproof")],
        "([%a%s]+) can affect hexproof enemies" => [
            skill_data("ignoreHexproof", true.into()).with_tag(ModTag::skill_name(&[c.text(1)])),
        ],
        "hexes from socketed skills can apply (%d) additional curses" => [
            base("SocketedCursesHexLimitValue", c.num(1)),
            flag("SocketedCursesAdditionalLimit").with_tag(socketed_in("{SlotName}")),
        ],
        "hexes from socketed skills ignore curse limit" => [
            base("SocketedCursesHexLimitValue", 5.0),
            flag("SocketedCursesAdditionalLimit").with_tag(socketed_in("{SlotName}")),
        ],
        "reserves (%d+)%% of life" => [base("ExtraLifeReserved", c.num(1))],
        "(%d+)%% of cold damage taken as lightning" => [
            base("ColdDamageTakenAsLightning", c.num(1)),
        ],
        "(%d+)%% of fire damage taken as lightning" => [
            base("FireDamageTakenAsLightning", c.num(1)),
        ],
        "(%d+)%% of non%-fire damage is taken as fire damage" => [
            base("PhysicalDamageTakenAsFire", c.num(1)),
            base("ColdDamageTakenAsFire", c.num(1)),
            base("LightningDamageTakenAsFire", c.num(1)),
            base("ChaosDamageTakenAsFire", c.num(1)),
        ],
        "(%d+)%% of fire and lightning damage from hits taken as cold damage during effect" => [
            base("FireDamageFromHitsTakenAsCold", c.num(1)).with_tag(condition("UsingFlask")),
            base("LightningDamageFromHitsTakenAsCold", c.num(1)).with_tag(condition("UsingFlask")),
        ],
    }
}
