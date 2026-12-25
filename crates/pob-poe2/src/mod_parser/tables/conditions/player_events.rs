//! Conditions of what the player did.

use pob_core::mod_db::ModFlags;

use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, any_condition, at_least, condition, enemy_condition, multiplier, stat_at_least,
};

phrases! {
    pub(in crate::mod_parser) static PLAYER_EVENTS |c| {
        "if you[' ]h?a?ve dealt a critical hit with this weapon recently" =>
            Scope::default().tag(condition("CritRecently")),
        "if you[' ]h?a?ve crit in the past 8 seconds" =>
            Scope::default().tag(condition("CritInPast8Sec")),
        "if you[' ]h?a?ve dealt a crit in the past 8 seconds" =>
            Scope::default().tag(condition("CritInPast8Sec")),
        "if you[' ]h?a?ve dealt a critical hit in the past 8 seconds" =>
            Scope::default().tag(condition("CritInPast8Sec")),
        "if you haven't crit recently" => Scope::default().tag(condition("CritRecently").negated()),
        "if you haven't dealt a critical hit recently" =>
            Scope::default().tag(condition("CritRecently").negated()),
        "if you[' ]h?a?ve dealt a non%-critical hit recently" =>
            Scope::default().tag(condition("NonCritRecently")),
        "if your skills have dealt a critical hit recently" =>
            Scope::default().tag(condition("SkillCritRecently")),
        "if you dealt a critical hit with a herald skill recently" =>
            Scope::default().tag(condition("CritWithHeraldSkillRecently")),
        "if you[' ]h?a?ve dealt a critical hit with a two handed melee weapon recently" =>
            Scope::default()
                .flags(ModFlags::POE2_WEAPON_2H | ModFlags::POE2_WEAPON_MELEE)
                .tag(condition("CritRecently")),
        "if you[' ]h?a?ve killed recently" => Scope::default().tag(condition("KilledRecently")),
        "on killing taunted enemies" =>
            Scope::default().tag(condition("KilledTauntedEnemyRecently")),
        "on kill" => Scope::default().tag(condition("KilledRecently")),
        "on melee kill" =>
            Scope::default().flags(ModFlags::POE2_WEAPON_MELEE).tag(condition("KilledRecently")),
        "when you kill an enemy" => Scope::default().tag(condition("KilledRecently")),
        "if you[' ]h?a?ve killed an enemy recently" =>
            Scope::default().tag(condition("KilledRecently")),
        "if you[' ]h?a?ve killed at least (%d) enemies recently" =>
            Scope::default().tag(at_least("EnemyKilledRecently", c.num(1))),
        "if you haven't killed recently" =>
            Scope::default().tag(condition("KilledRecently").negated()),
        "if you or your totems have killed recently" =>
            Scope::default().tag(any_condition(&["KilledRecently", "TotemsKilledRecently"])),
        "if you[' ]h?a?ve thrown a trap or mine recently" =>
            Scope::default().tag(condition("TrapOrMineThrownRecently")),
        "on throwing a trap" => Scope::default().tag(condition("TrapOrMineThrownRecently")),
        "if you[' ]h?a?ve killed a maimed enemy recently" =>
            Scope::default().tag(condition("KilledRecently")).tag(enemy_condition("Maimed")),
        "if you[' ]h?a?ve killed a cursed enemy recently" =>
            Scope::default().tag(condition("KilledRecently")).tag(enemy_condition("Cursed")),
        "if you[' ]h?a?ve killed a bleeding enemy recently" =>
            Scope::default().tag(condition("KilledRecently")).tag(enemy_condition("Bleeding")),
        "if you[' ]h?a?ve killed an enemy affected by your damage over time recently" =>
            Scope::default().tag(condition("KilledAffectedByDotRecently")),
        "if you[' ]h?a?ve frozen an enemy recently" =>
            Scope::default().tag(condition("FrozenEnemyRecently")),
        "if you[' ]h?a?ve chilled an enemy recently" =>
            Scope::default().tag(condition("ChilledEnemyRecently")),
        "if you[' ]h?a?ve ignited an enemy recently" =>
            Scope::default().tag(condition("IgnitedEnemyRecently")),
        "if you[' ]h?a?ve shocked an enemy recently" =>
            Scope::default().tag(condition("ShockedEnemyRecently")),
        "if you[' ]h?a?ve stunned an enemy recently" =>
            Scope::default().tag(condition("StunnedEnemyRecently")),
        "if you[' ]h?a?ve pinned an enemy recently" =>
            Scope::default().tag(condition("PinnedEnemyRecently")),
        "if you[' ]h?a?ve stunned an enemy with a two handed melee weapon recently" =>
            Scope::default()
                .tag(condition("UsingTwoHandedWeapon"))
                .tag(condition("UsingMeleeWeapon"))
                .tag(condition("StunnedEnemyRecently")),
        "for 8 seconds when you are hit by an enemy when on low life" =>
            Scope::default().tag(condition("LowLife")).tag(condition("BeenHitRecently")),
        "if you[' ]h?a?ve been hit recently" => Scope::default().tag(condition("BeenHitRecently")),
        "if you[' ]h?a?ve been hit by an attack recently" =>
            Scope::default().tag(condition("BeenHitByAttackRecently")),
        "if you were hit recently" => Scope::default().tag(condition("BeenHitRecently")),
        "if you were damaged by a hit recently" =>
            Scope::default().tag(condition("BeenHitRecently")),
        "if you[' ]h?a?ve taken a critical hit recently" =>
            Scope::default().tag(condition("BeenCritRecently")),
        "if you[' ]h?a?ve taken a savage hit recently" =>
            Scope::default().tag(condition("BeenSavageHitRecently")),
        "if you have ?n[o']t been hit recently" =>
            Scope::default().tag(condition("BeenHitRecently").negated()),
        "if you have ?n[o']t been hit by an attack recently" =>
            Scope::default().tag(condition("BeenHitByAttackRecently").negated()),
        "if you[' ]h?a?ve taken no damage from hits recently" =>
            Scope::default().tag(condition("BeenHitRecently").negated()),
        "if you[' ]h?a?ve taken fire damage from a hit recently" =>
            Scope::default().tag(condition("HitByFireDamageRecently")),
        "if you[' ]h?a?ve taken fire damage from an enemy hit recently" =>
            Scope::default().tag(condition("TakenFireDamageFromEnemyHitRecently")),
        "if you[' ]h?a?ve taken spell damage recently" =>
            Scope::default().tag(condition("HitBySpellDamageRecently")),
        "if you haven't taken damage recently" =>
            Scope::default().tag(condition("BeenHitRecently").negated()),
        "if you[' ]h?a?ve blocked recently" => Scope::default().tag(condition("BlockedRecently")),
        "if you[' ]h?a?ve successfully parried recently" =>
            Scope::default().tag(condition("ParriedRecently")),
        "if you[' ]h?a?ve blocked with active block recently" =>
            Scope::default().tag(condition("ActiveBlockedRecently")),
        "if you haven't blocked recently" =>
            Scope::default().tag(condition("BlockedRecently").negated()),
        "if you[' ]h?a?ve blocked an attack recently" =>
            Scope::default().tag(condition("BlockedAttackRecently")),
        "if you[' ]h?a?ve blocked attack damage recently" =>
            Scope::default().tag(condition("BlockedAttackRecently")),
        "if you[' ]h?a?ve blocked a spell recently" =>
            Scope::default().tag(condition("BlockedSpellRecently")),
        "if you[' ]h?a?ve blocked spell damage recently" =>
            Scope::default().tag(condition("BlockedSpellRecently")),
        "if you[' ]h?a?ve blocked damage from a unique enemy in the past 10 seconds" =>
            Scope::default().tag(condition("BlockedHitFromUniqueEnemyInPast10Sec")),
        "if you[' ]h?a?ve attacked recently" => Scope::default().tag(condition("AttackedRecently")),
        "if you have ?n[o']t attacked recently" =>
            Scope::default().tag(condition("AttackedRecently").negated()),
        "if you[' ]h?a?ve cast a spell recently" =>
            Scope::default().tag(condition("CastSpellRecently")),
        "if you[' ]h?a?ve been stunned while casting recently" =>
            Scope::default().tag(condition("StunnedWhileCastingRecently")),
        "if you[' ]h?a?ve consumed a corpse recently" =>
            Scope::default().tag(condition("ConsumedCorpseRecently")),
        "if you[' ]h?a?ve cursed an enemy recently" =>
            Scope::default().tag(condition("CursedEnemyRecently")),
        "if you[' ]h?a?ve cast a mark spell recently" =>
            Scope::default().tag(condition("CastMarkRecently")),
        "if you[' ]h?a?ve used a mark recently" =>
            Scope::default().tag(condition("CastMarkRecently")),
        "if you have ?n[o']t consumed a corpse recently" =>
            Scope::default().tag(condition("ConsumedCorpseRecently").negated()),
        "for each corpse consumed recently" =>
            Scope::default().tag(multiplier("CorpseConsumedRecently")),
        "if you[' ]h?a?ve taunted an enemy recently" =>
            Scope::default().tag(condition("TauntedEnemyRecently")),
        "if you[' ]h?a?ve used a skill recently" =>
            Scope::default().tag(condition("UsedSkillRecently")),
        "if you[' ]h?a?ve used a skill from ready stance recently" =>
            Scope::default().tag(condition("UsedSkillFromReadyStanceRecently")),
        "if you[' ]h?a?ve used a travel skill recently" =>
            Scope::default().tag(condition("UsedTravelSkillRecently")),
        "if you[' ]h?a?ve reloaded recently" => Scope::default().tag(condition("ReloadedRecently")),
        "on skill use" => Scope::default(),
        "for each skill you've used recently, up to (%d+)%%" =>
            Scope::default().tag(multiplier("SkillUsedRecently").limit(c.num(1)).limit_total()),
        "for each different non%-instant spell you[' ]h?a?ve cast recently" =>
            Scope::default().tag(multiplier("NonInstantSpellCastRecently")),
        "if you[' ]h?a?ve used a warcry recently" =>
            Scope::default().tag(condition("UsedWarcryRecently")),
        "if you[' ]h?a?ve warcried recently" =>
            Scope::default().tag(condition("UsedWarcryRecently")),
        "for each time you[' ]h?a?ve warcried recently" =>
            Scope::default().tag(multiplier("WarcryUsedRecently")),
        "for each time you[' ]h?a?ve been stunned recently" =>
            Scope::default().tag(multiplier("StunnedRecently")),
        "when you warcry" => Scope::default().tag(condition("UsedWarcryRecently")),
        "if you[' ]h?a?ve warcried in the past 8 seconds" =>
            Scope::default().tag(condition("UsedWarcryInPast8Seconds")),
        "for each second you've been affected by a warcry buff, up to a maximum of (%d+)%%" =>
            Scope::default()
                .tag(multiplier("AffectedByWarcryBuffDuration").limit(c.num(1)).limit_total()),
        "for each of your mines detonated recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("MineDetonatedRecently").limit(c.num(1)).limit_total()),
        "[fp][oe]r ?e?a?c?h? mine detonated recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("MineDetonatedRecently").limit(c.num(1)).limit_total()),
        "[fp][oe]r ?e?a?c?h? mine detonated recently, up to (%d+)%% per second" => Scope::default()
            .tag(multiplier("MineDetonatedRecently").limit(c.num(1)).limit_total()),
        "[fp][oe]r ?e?a?c?h? mine detonated recently" =>
            Scope::default().tag(multiplier("MineDetonatedRecently")),
        "for each of your traps triggered recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("TrapTriggeredRecently").limit(c.num(1)).limit_total()),
        "for each trap triggered recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("TrapTriggeredRecently").limit(c.num(1)).limit_total()),
        "for each trap triggered recently, up to (%d+)%% per second" => Scope::default()
            .tag(multiplier("TrapTriggeredRecently").limit(c.num(1)).limit_total()),
        "if you[' ]h?a?ve used a fire skill recently" =>
            Scope::default().tag(condition("UsedFireSkillRecently")),
        "if you[' ]h?a?ve used a cold skill recently" =>
            Scope::default().tag(condition("UsedColdSkillRecently")),
        "if you[' ]h?a?ve used a fire skill in the past 10 seconds" =>
            Scope::default().tag(condition("UsedFireSkillInPast10Sec")),
        "if you[' ]h?a?ve used a cold skill in the past 10 seconds" =>
            Scope::default().tag(condition("UsedColdSkillInPast10Sec")),
        "if you[' ]h?a?ve used a lightning skill in the past 10 seconds" =>
            Scope::default().tag(condition("UsedLightningSkillInPast10Sec")),
        "if you[' ]h?a?ve used a skill that requires glory in the past 20 seconds" =>
            Scope::default().tag(condition("UsedGlorySkillInPast20Sec")),
        "if you[' ]h?a?ve summoned a totem recently" =>
            Scope::default().tag(condition("SummonedTotemRecently")),
        "when you summon a totem" => Scope::default().tag(condition("SummonedTotemRecently")),
        "if you summoned a golem in the past 8 seconds" =>
            Scope::default().tag(condition("SummonedGolemInPast8Sec")),
        "if you haven't summoned a totem in the past 2 seconds" =>
            Scope::default().tag(condition("NoSummonedTotemsInPastTwoSeconds")),
        "if you[' ]h?a?ve used a minion skill recently" =>
            Scope::default().tag(condition("UsedMinionSkillRecently")),
        "if you[' ]h?a?ve used a movement skill recently" =>
            Scope::default().tag(condition("UsedMovementSkillRecently")),
        "if you haven't cast dash recently" =>
            Scope::default().tag(condition("CastDashRecently").negated()),
        "if you[' ]h?a?ve cast dash recently" =>
            Scope::default().tag(condition("CastDashRecently")),
        "if you[' ]h?a?ve used a vaal skill recently" =>
            Scope::default().tag(condition("UsedVaalSkillRecently")),
        "if you[' ]h?a?ve used a socketed vaal skill recently" =>
            Scope::default().tag(condition("UsedVaalSkillRecently")),
        "when you use a vaal skill" => Scope::default().tag(condition("UsedVaalSkillRecently")),
        "if you haven't used a brand skill recently" =>
            Scope::default().tag(condition("UsedBrandRecently").negated()),
        "if you[' ]h?a?ve used a brand skill recently" =>
            Scope::default().tag(condition("UsedBrandRecently")),
        "if you[' ]h?a?ve used a retaliation skill recently" =>
            Scope::default().tag(condition("UsedRetaliationRecently")),
        "if you[' ]h?a?ve spent (%d+) total mana recently" =>
            Scope::default().tag(at_least("ManaSpentRecently", c.num(1))),
        "if you[' ]h?a?ve spent life recently" =>
            Scope::default().tag(at_least("LifeSpentRecently", 1.0)),
        "for %d+ seconds after spending a total of (%d+) mana" =>
            Scope::default().tag(at_least("ManaSpentRecently", c.num(1))),
        "if you've impaled an enemy recently" => Scope::default().tag(condition("ImpaledRecently")),
        "if you've changed stance recently" =>
            Scope::default().tag(condition("ChangedStanceRecently")),
        "if you've gained a power charge recently" =>
            Scope::default().tag(condition("GainedPowerChargeRecently")),
        "if you haven't gained a power charge recently" =>
            Scope::default().tag(condition("GainedPowerChargeRecently").negated()),
        "if you haven't gained a frenzy charge recently" =>
            Scope::default().tag(condition("GainedFrenzyChargeRecently").negated()),
        "if you've stopped taking damage over time recently" =>
            Scope::default().tag(condition("StoppedTakingDamageOverTimeRecently")),
        "during soul gain prevention" => Scope::default().tag(condition("SoulGainPrevention")),
        "if you detonated mines recently" =>
            Scope::default().tag(condition("DetonatedMinesRecently")),
        "if you detonated a mine recently" =>
            Scope::default().tag(condition("DetonatedMinesRecently")),
        "if you[' ]h?a?ve detonated a mine recently" =>
            Scope::default().tag(condition("DetonatedMinesRecently")),
        "when your mine is detonated targeting an enemy" =>
            Scope::default().tag(condition("DetonatedMinesRecently")),
        "when your trap is triggered by an enemy" =>
            Scope::default().tag(condition("TriggeredTrapsRecently")),
        "if energy shield recharge has started recently" =>
            Scope::default().tag(condition("EnergyShieldRechargeRecently")),
        "if energy shield recharge has started in the past 2 seconds" =>
            Scope::default().tag(condition("EnergyShieldRechargePastTwoSec")),
        "when cast on frostbolt" => Scope::default().tag(condition("CastOnFrostbolt")),
        "branded enemy's" => Scope::default().tag(at_least("BrandsAttachedToEnemy", 1.0)),
        "to enemies they're attached to" =>
            Scope::default().tag(at_least("BrandsAttachedToEnemy", 1.0)),
        "for each hit you've taken recently up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("BeenHitRecently").limit(c.num(1)).limit_total()),
        "for each time you've been hit by an enemy recently, up to (%d+)%%" =>
            Scope::default().tag(multiplier("BeenHitRecently").limit(c.num(1)).limit_total()),
        "for each nearby enemy, up to (%d+)%%" =>
            Scope::default().tag(multiplier("NearbyEnemies").limit(c.num(1)).limit_total()),
        "while you have iron reflexes" => Scope::default().tag(condition("HaveIronReflexes")),
        "while you do not have iron reflexes" =>
            Scope::default().tag(condition("HaveIronReflexes").negated()),
        "while you have elemental overload" =>
            Scope::default().tag(condition("HaveElementalOverload")),
        "while you do not have elemental overload" =>
            Scope::default().tag(condition("HaveElementalOverload").negated()),
        "while you have resolute technique" =>
            Scope::default().tag(condition("HaveResoluteTechnique")),
        "while you do not have resolute technique" =>
            Scope::default().tag(condition("HaveResoluteTechnique").negated()),
        "while you have avatar of fire" => Scope::default().tag(condition("HaveAvatarOfFire")),
        "while you do not have avatar of fire" =>
            Scope::default().tag(condition("HaveAvatarOfFire").negated()),
        "if you have a summoned golem" => Scope::default()
            .tag(any_condition(&["HavePhysicalGolem", "HaveLightningGolem", "HaveColdGolem", "HaveFireGolem", "HaveChaosGolem", "HaveCarrionGolem"])),
        "while you have a summoned golem" => Scope::default()
            .tag(any_condition(&["HavePhysicalGolem", "HaveLightningGolem", "HaveColdGolem", "HaveFireGolem", "HaveChaosGolem", "HaveCarrionGolem"])),
        "if a minion has died recently" => Scope::default().tag(condition("MinionsDiedRecently")),
        "if one of your minions has died recently" =>
            Scope::default().tag(condition("MinionsDiedRecently")),
        "if a minion has been killed recently" =>
            Scope::default().tag(condition("MinionsDiedRecently")),
        "while you have sacrificial zeal" => Scope::default().tag(condition("SacrificialZeal")),
        "while sane" => Scope::default().tag(condition("Insane").negated()),
        "while insane" => Scope::default().tag(condition("Insane")),
        "while you have defiance" => Scope::default().tag(at_least("Defiance", 1.0)),
        "while affected by glorious madness" =>
            Scope::default().tag(condition("AffectedByGloriousMadness")),
        "if you have reserved life and mana" => Scope::default()
            .tag(stat_at_least("LifeReserved", 1.0))
            .tag(stat_at_least("ManaReserved", 1.0)),
        "if you've shattered an enemy recently" =>
            Scope::default().tag(condition("ShatteredEnemyRecently")),
        "if you've dodge rolled recently" => Scope::default().tag(condition("DodgeRolledRecently")),
        "if you haven't dodge rolled recently" =>
            Scope::default().tag(condition("DodgeRolledRecently").negated()),
    }
}
