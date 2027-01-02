//! Flasks and charms.

use pob_core::mod_db::ModTag;

use crate::mod_parser::modifiers::{base, enemy, flag, inc, list, max, more};
use crate::mod_parser::tags::{
    TagFields, condition, enemy_condition, multiplier, on_actor, per_stat, percent_stat,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static FLASKS |c| {
        "flasks do not apply to you" => [flag("FlasksDoNotApplyToPlayer")],
        "maximum amount of guard is based on maximum energy shield instead" => [
            flag("GuardMaximumBasedOnEnergyShield"),
        ],
        "using a mana flask grants guard equal to (%d+)%% of flask's recovery amount for 4 seconds" => [
            base("GuardFromManaFlaskRecovery", c.num(1)),
        ],
        "life flasks applied to you grant guard for 4 seconds equal to (%d+)%% of the life recovery they apply" => [
            base("GuardFromLifeFlaskRecovery", c.num(1)),
        ],
        "also grants (%d+) guard" => [
            base("GuardAbsorbRate", 100.0),
            max("GuardAbsorbLimit", c.num(1)),
        ],
        "flasks apply to your zombies and spectres" => [
            flag("FlasksApplyToMinion")
                .with_tag(ModTag::skill_name(&["Raise Zombie", "Raise Spectre"])),
        ],
        "flasks apply to your raised zombies and spectres" => [
            flag("FlasksApplyToMinion")
                .with_tag(ModTag::skill_name(&["Raise Zombie", "Raise Spectre"])),
        ],
        "flasks you use apply to your raised zombies and spectres" => [
            flag("FlasksApplyToMinion")
                .with_tag(ModTag::skill_name(&["Raise Zombie", "Raise Spectre"])),
        ],
        "your minions use your flasks when summoned" => [flag("FlasksApplyToMinion")],
        "recover an additional (%d+)%% of flask's life recovery amount over 10 seconds if used while not on full life" => [
            base("FlaskAdditionalLifeRecovery", c.num(1)),
        ],
        "no mana recovery" => [more("FlaskRecovery", -100.0)],
        "requires no charge to use" => [],
        "consumes all charges when used to grant bloodwell for (%d+) seconds" => [
            flag("Bloodwell"),
        ],
        "grants up to your maximum rage on use" => [flag("Condition:CanGainRage")],
        "creates a smoke cloud on use" => [],
        "creates chilled ground on use" => [],
        "creates consecrated ground on use" => [],
        "removes bleeding on use" => [],
        "removes burning on use" => [],
        "removes all burning when used" => [],
        "removes curses on use" => [],
        "removes freeze and chill on use" => [],
        "removes poison on use" => [],
        "removes shock on use" => [],
        "g?a?i?n? ?unholy might during f?l?a?s?k? ?effect" => [
            flag("Condition:UnholyMight").with_tag(condition("UsingFlask")),
        ],
        "zealot's oath during f?l?a?s?k? ?effect" => [
            flag("ZealotsOath").with_tag(condition("UsingFlask")),
        ],
        "shocks nearby enemies during f?l?a?s?k? ?effect, causing (%d+)%% increased damage taken" => [
            base("ShockOverride", c.num(1)).with_tag(condition("UsingFlask")),
        ],
        "during f?l?a?s?k? ?effect, (%d+)%% reduced damage taken of each element for which your uncapped elemental resistance is lowest" => [
            inc("LightningDamageTaken", -c.num(1))
                .with_tag(stat_at_least_stat("LightningResistTotal", "ColdResistTotal").upper())
                .with_tag(stat_at_least_stat("LightningResistTotal", "FireResistTotal").upper()),
            inc("ColdDamageTaken", -c.num(1))
                .with_tag(stat_at_least_stat("ColdResistTotal", "LightningResistTotal").upper())
                .with_tag(stat_at_least_stat("ColdResistTotal", "FireResistTotal").upper()),
            inc("FireDamageTaken", -c.num(1))
                .with_tag(stat_at_least_stat("FireResistTotal", "LightningResistTotal").upper())
                .with_tag(stat_at_least_stat("FireResistTotal", "ColdResistTotal").upper()),
        ],
        "during f?l?a?s?k? ?effect, damage penetrates (%d+)%% o?f? ?resistance of each element for which your uncapped elemental resistance is highest" => [
            base("LightningPenetration", c.num(1))
                .with_tag(stat_at_least_stat("LightningResistTotal", "ColdResistTotal"))
                .with_tag(stat_at_least_stat("LightningResistTotal", "FireResistTotal")),
            base("ColdPenetration", c.num(1))
                .with_tag(stat_at_least_stat("ColdResistTotal", "LightningResistTotal"))
                .with_tag(stat_at_least_stat("ColdResistTotal", "FireResistTotal")),
            base("FirePenetration", c.num(1))
                .with_tag(stat_at_least_stat("FireResistTotal", "LightningResistTotal"))
                .with_tag(stat_at_least_stat("FireResistTotal", "ColdResistTotal")),
        ],
        "recover (%d+)%% of life when you kill an enemy during f?l?a?s?k? ?effect" => [
            base("LifeOnKill", 1.0)
                .with_tag(percent_stat("Life", c.num(1)))
                .with_tag(condition("UsingFlask")),
        ],
        "recover (%d+)%% of mana when you kill an enemy during f?l?a?s?k? ?effect" => [
            base("ManaOnKill", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(condition("UsingFlask")),
        ],
        "recover (%d+)%% of energy shield when you kill an enemy during f?l?a?s?k? ?effect" => [
            base("EnergyShieldOnKill", 1.0)
                .with_tag(percent_stat("EnergyShield", c.num(1)))
                .with_tag(condition("UsingFlask")),
        ],
        "(%d+)%% of maximum life taken as chaos damage per second" => [
            base("ChaosDegen", 1.0).with_tag(percent_stat("Life", c.num(1))),
        ],
        "your critical hits do not deal extra damage during f?l?a?s?k? ?effect" => [
            flag("NoCritMultiplier").with_tag(condition("UsingFlask")),
        ],
        "grants perfect agony during f?l?a?s?k? ?effect" => [
            list("Keystone", "Perfect Agony".into()).with_tag(condition("UsingFlask")),
        ],
        "grants eldritch battery during f?l?a?s?k? ?effect" => [
            list("Keystone", "Eldritch Battery".into()).with_tag(condition("UsingFlask")),
        ],
        "eldritch battery during f?l?a?s?k? ?effect" => [
            list("Keystone", "Eldritch Battery".into()).with_tag(condition("UsingFlask")),
        ],
        "chaos damage t?a?k?e?n? ?does not bypass energy shield during effect" => [
            flag("ChaosNotBypassEnergyShield"),
        ],
        "when hit during effect, (%d+)%% of life loss from damage taken occurs over 4 seconds instead" => [
            base("LifeLossPrevented", c.num(1)).with_tag(condition("UsingFlask")),
        ],
        "when taking damage from hits, (%d+)%% of life loss is prevented, then (%d+)%% of life loss prevented this way is lost over 4 seconds" => [
            base("LifeLossPrevented", c.num(1)),
            base("LifeLossLost", c.num(2)),
        ],
        "y?o?u?r? ?skills [ch][oa][sv][te] no mana c?o?s?t? ?during f?l?a?s?k? ?effect" => [
            more("ManaCost", -100.0).with_tag(condition("UsingFlask")),
        ],
        "life recovery from flasks also applies to energy shield during f?l?a?s?k? ?effect" => [
            flag("LifeFlaskAppliesToEnergyShield").with_tag(condition("UsingFlask")),
        ],
        "consecrated ground created during effect applies (%d+)%% increased damage taken to enemies" => [
            enemy(&inc("DamageTakenConsecratedGround", c.num(1)).with_tag(condition("OnConsecratedGround")))
                .with_tag(condition("UsingFlask")),
        ],
        "gain alchemist's genius when you use a flask" => [
            flag("Condition:CanHaveAlchemistGenius"),
        ],
        "(%d+)%% chance to gain alchemist's genius when you use a flask" => [
            flag("Condition:CanHaveAlchemistGenius"),
        ],
        "(%d+)%% less flask charges gained from kills" => [more("FlaskChargesGained", -c.num(1))],
        "flasks gain (%d+) charges? every (%d+) seconds" => [
            base("FlaskChargesGenerated", c.num(1) / c.num(2)),
        ],
        "flasks gain a charge every (%d+) seconds" => [
            base("FlaskChargesGenerated", 1.0 / c.num(1)),
        ],
        "while a unique enemy is in your presence, flasks gain a charge every (%d+) seconds" => [
            base("FlaskChargesGenerated", 1.0 / c.num(1))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "while a pinnacle atlas boss is in your presence, flasks gain a charge every (%d+) seconds" => [
            base("FlaskChargesGenerated", 1.0 / c.num(1))
                .with_tag(enemy_condition("PinnacleBoss")),
        ],
        "utility flasks gain (%d+) charges? every (%d+) seconds" => [
            base("UtilityFlaskChargesGenerated", c.num(1) / c.num(2)),
        ],
        "life flasks gain (%d+) charges? every (%d+) seconds" => [
            base("LifeFlaskChargesGenerated", c.num(1) / c.num(2)),
        ],
        "mana flasks gain (%d+) charges? every (%d+) seconds" => [
            base("ManaFlaskChargesGenerated", c.num(1) / c.num(2)),
        ],
        "flasks gain (%d+) charges? per second if you've hit a unique enemy recently" => [
            base("FlaskChargesGenerated", c.num(1))
                .with_tag(condition("HitRecently"))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "effect is not removed when unreserved mana is filled" => [
            flag("ManaFlaskEffectNotRemoved"),
        ],
        "life flask effects are not removed when unreserved life is filled" => [
            flag("LifeFlaskEffectNotRemoved"),
        ],
        "flasks gain (%d*%.?%d+) charges? per second" => [base("FlaskChargesGenerated", c.num(1))],
        "life flasks gain (%d*%.?%d+) charges? per second" => [
            base("LifeFlaskChargesGenerated", c.num(1)),
        ],
        "mana flasks gain (%d*%.?%d+) charges? per second" => [
            base("ManaFlaskChargesGenerated", c.num(1)),
        ],
        "charms gain (%d*%.?%d+) charges? per second" => [base("CharmChargesGenerated", c.num(1))],
        "h?a?s? ?+?(%d+) charm slots?" => [base("CharmLimit", c.num(1))],
        "charms use no charges" => [flag("CharmsUseNoCharges")],
        "charms cannot be used" => [flag("CannotUseCharms")],
        "(%d+)%% of charges used by charms granted to your life flasks" => [
            more("FlaskChargesGained", c.num(1) / 100.0)
                .with_tag(multiplier("AvgCharmChargesUsed")),
        ],
        "charms applied to you have (%d+)%% increased effect" => [
            inc("CharmEffect", c.num(1)).with_tag(on_actor("player")),
        ],
        "charms applied to you have (%d+)%% increased effect per empty charm slot" => [
            inc("CharmEffect", c.num(1))
                .with_tag(on_actor("player"))
                .with_tag(per_stat("EmptyCharms")),
        ],
    }
}
