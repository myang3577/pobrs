//! Phrases that scale a modifier with a multiplier.

use crate::mod_parser::modifiers::capitalize;
use crate::mod_parser::scope::Scope;
use crate::mod_parser::tags::{
    TagFields, at_least, condition, enemy_condition, global_limit, multiplier, multipliers,
    skill_type,
};

phrases! {
    pub(in crate::mod_parser) static MULTIPLIERS |c| {
        "on enemies" => Scope::default(),
        "while active" => Scope::default(),
        "for (%d+) seconds" => Scope::default(),
        "when you hit a unique enemy" => Scope::default().tag(enemy_condition("RareOrUnique")),
        " on critical hit" => Scope::default().tag(condition("CriticalStrike")),
        "from critical hits" => Scope::default().tag(condition("CriticalStrike")),
        "with critical hits" => Scope::default().tag(condition("CriticalStrike")),
        "while affected by auras you cast" => Scope::default().tag(condition("AffectedByAura")),
        "for you and nearby allies" => Scope::default().for_aura(),
        "per power charge" => Scope::default().tag(multiplier("PowerCharge")),
        "if you've consumed an? (%D+) charge recently" => Scope::default()
            .tag(multiplier(&format!("Removable{}Charge", capitalize(c.text(1)))).limit(1.0)),
        "if you[' ]h?a?ve consumed an? (%a+) charge in the past %d+ seconds?" => Scope::default()
            .tag(multiplier(&format!("Removable{}Charge", capitalize(c.text(1)))).limit(1.0)),
        "per frenzy charge" => Scope::default().tag(multiplier("FrenzyCharge")),
        "per endurance charge" => Scope::default().tag(multiplier("EnduranceCharge")),
        "per siphoning charge" => Scope::default().tag(multiplier("SiphoningCharge")),
        "per spirit charge" => Scope::default().tag(multiplier("SpiritCharge")),
        "per challenger charge" => Scope::default().tag(multiplier("ChallengerCharge")),
        "per intensity" => Scope::default().tag(multiplier("Intensity")),
        "per brand" => Scope::default().tag(multiplier("ActiveBrand")),
        "per brand, up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("ActiveBrand").limit(c.num(1)).limit_total()),
        "per blitz charge" => Scope::default().tag(multiplier("BlitzCharge")),
        "per ghost shroud" => Scope::default().tag(multiplier("GhostShroud")),
        "per crab barrier" => Scope::default().tag(multiplier("CrabBarrier")),
        "per rage" => Scope::default().tag(multiplier("Rage")),
        "per rage while you are not losing rage" => Scope::default().tag(multiplier("Rage")),
        "per combo consumed, up to (%d+)%%" => Scope::default()
            .tag(multiplier("ComboStacks").limit(c.num(1)).limit_total())
            .tag(skill_type("ComboStacking")),
        "per (%d+) rage" => Scope::default().tag(multiplier("Rage").div(c.num(1))),
        "per mana burn" => Scope::default().tag(multiplier("ManaBurnStacks")),
        "per mana burn on you" => Scope::default().tag(multiplier("ManaBurnStacks")),
        "per mana burn, up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("ManaBurnStacks").limit(c.num(1)).limit_total()),
        "per level" => Scope::default().tag(multiplier("Level")),
        "per player level" => Scope::default().tag(multiplier("Level")),
        "per (%d+) player levels" => Scope::default().tag(multiplier("Level").div(c.num(1))),
        "per (%d+) levels" => Scope::default().tag(multiplier("Level").div(c.num(1))),
        "per defiance" => Scope::default().tag(multiplier("Defiance")),
        "per sacrificial flame" => Scope::default().tag(multiplier("SacrificialFlame")),
        "per (%d+)%% (%a+) effect on enemy" => Scope::default()
            .tag(multiplier(&format!("{}Effect", capitalize(c.text(2)))).actor("enemy").div(c.num(1))),
        "per socketed rune or soul core" =>
            Scope::default().tag(multiplier("RunesSocketedIn{SlotName}")),
        "per socket filled" => Scope::default().tag(multiplier("RunesSocketedIn{SlotName}")),
        "per idol socketed in your equipment" =>
            Scope::default().tag(multiplier("IdolsInEquipment").actor("player")),
        "per idol in your equipment" =>
            Scope::default().tag(multiplier("IdolsInEquipment").actor("player")),
        "per non%-idol augment in your equipment" =>
            Scope::default().tag(multiplier("NonIdolAugmentsInEquipment").actor("player")),
        "per (%d+) (%a+) support gems socketed" => Scope::default()
            .tag(multiplier(&format!("{}SupportGems", capitalize(c.text(2)))).div(c.num(1))),
        "per socketed (%a+) support gem" =>
            Scope::default().tag(multiplier(&format!("{}SupportGems", capitalize(c.text(1))))),
        "for each equipped normal item" => Scope::default().tag(multiplier("NormalItem")),
        "for each normal item equipped" => Scope::default().tag(multiplier("NormalItem")),
        "for each normal item you have equipped" => Scope::default().tag(multiplier("NormalItem")),
        "for each equipped magic item" => Scope::default().tag(multiplier("MagicItem")),
        "for each magic item equipped" => Scope::default().tag(multiplier("MagicItem")),
        "for each magic item you have equipped" => Scope::default().tag(multiplier("MagicItem")),
        "for each equipped rare item" => Scope::default().tag(multiplier("RareItem")),
        "for each rare item equipped" => Scope::default().tag(multiplier("RareItem")),
        "for each rare item you have equipped" => Scope::default().tag(multiplier("RareItem")),
        "for each equipped unique item" => Scope::default().tag(multiplier("UniqueItem")),
        "for each unique item equipped" => Scope::default().tag(multiplier("UniqueItem")),
        "for each unique item you have equipped" => Scope::default().tag(multiplier("UniqueItem")),
        "for each corrupted item equipped" => Scope::default().tag(multiplier("CorruptedItem")),
        "for each equipped corrupted item" => Scope::default().tag(multiplier("CorruptedItem")),
        "for each uncorrupted item equipped" =>
            Scope::default().tag(multiplier("NonCorruptedItem")),
        "per equipped claw" => Scope::default().tag(multiplier("ClawItem")),
        "per equipped dagger" => Scope::default().tag(multiplier("DaggerItem")),
        "per equipped axe" => Scope::default().tag(multiplier("AxeItem")),
        "per equipped ring" => Scope::default().tag(multiplier("RingItem")),
        "per equipped flask" => Scope::default().tag(multiplier("FlaskItem")),
        "per equipped sword" => Scope::default().tag(multiplier("SwordItem")),
        "per equipped jewel" => Scope::default().tag(multiplier("JewelItem")),
        "per equipped mace" => Scope::default().tag(multiplier("MaceItem")),
        "per equipped sceptre" => Scope::default().tag(multiplier("SceptreItem")),
        "per equipped wand" => Scope::default().tag(multiplier("WandItem")),
        "per equipped item with a (%a+) resistance modifier" =>
            Scope::default().tag(multiplier(&format!("{}ResistModItem", capitalize(c.text(1))))),
        "per claw" => Scope::default().tag(multiplier("ClawItem")),
        "per dagger" => Scope::default().tag(multiplier("DaggerItem")),
        "per axe" => Scope::default().tag(multiplier("AxeItem")),
        "per ring" => Scope::default().tag(multiplier("RingItem")),
        "per flask" => Scope::default().tag(multiplier("FlaskItem")),
        "per sword" => Scope::default().tag(multiplier("SwordItem")),
        "per jewel" => Scope::default().tag(multiplier("JewelItem")),
        "per mace" => Scope::default().tag(multiplier("MaceItem")),
        "per sceptre" => Scope::default().tag(multiplier("SceptreItem")),
        "per wand" => Scope::default().tag(multiplier("WandItem")),
        "per abyssa?l? jewel affecting you" => Scope::default().tag(multiplier("AbyssJewel")),
        "for each herald b?u?f?f?s?k?i?l?l? ?affecting you" =>
            Scope::default().tag(multiplier("Herald")),
        "for each of your aura or herald skills affecting you" =>
            Scope::default().tag(multipliers(&["Herald", "AuraAffectingSelf"])),
        "for each type of abyssa?l? jewel affecting you" =>
            Scope::default().tag(multiplier("AbyssJewelType")),
        "per (.+) eye jewel affecting you, up to a maximum of %+?(%d+)%%" => Scope::default()
            .tag(multiplier(&format!("{}EyeJewel", capitalize(c.text(1)))).limit(c.num(2)).limit_total()),
        "per sextant affecting the area" => Scope::default().tag(multiplier("Sextant")),
        "per buff on you" => Scope::default().tag(multiplier("BuffOnSelf")),
        "per hit suppressed recently" => Scope::default().tag(multiplier("HitsSuppressedRecently")),
        "per curse on enemy" => Scope::default().tag(multiplier("CurseOnEnemy")),
        "per curse on target" => Scope::default().tag(multiplier("CurseOnEnemy")),
        "for each curse on enemy" => Scope::default().tag(multiplier("CurseOnEnemy")),
        "for each curse on the enemy" => Scope::default().tag(multiplier("CurseOnEnemy")),
        "per curse on you" => Scope::default().tag(multiplier("CurseOnSelf")),
        "per poison on you" => Scope::default().tag(multiplier("PoisonStacks")),
        "for each poison on you" => Scope::default().tag(multiplier("PoisonStacks")),
        "for each poison on you up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("PoisonStacks").limit(c.num(1)).limit_total()),
        "per poison on you, up to (%d+) per second" =>
            Scope::default().tag(multiplier("PoisonStacks").limit(c.num(1)).limit_total()),
        "for each poison you have inflicted recently" =>
            Scope::default().tag(multiplier("PoisonAppliedRecently")),
        "per withered debuff on enemy" =>
            Scope::default().tag(multiplier("WitheredStack").actor("enemy").limit(15.0)),
        "for each poison you have inflicted recently, up to a maximum of (%d+)%%" =>
            Scope::default()
                .tag(multiplier("PoisonAppliedRecently"))
                .tag(global_limit(c.num(1), "NoxiousStrike")),
        "for each time you have shocked a non%-shocked enemy recently, up to a maximum of (%d+)%%" =>
            Scope::default()
                .tag(multiplier("ShockedNonShockedEnemyRecently").limit(c.num(1)).limit_total()),
        "for each shocked enemy you've killed recently" =>
            Scope::default().tag(multiplier("ShockedEnemyKilledRecently")),
        "per enemy killed recently, up to (%d+)%%" =>
            Scope::default().tag(multiplier("EnemyKilledRecently").limit(c.num(1)).limit_total()),
        "per enemy killed recently, up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("EnemyKilledRecently").limit(c.num(1)).limit_total()),
        "per (%d+) rampage kills" => Scope::default()
            .tag(multiplier("Rampage").div(c.num(1)).limit(1000.0 / c.num(1)).limit_total()),
        "per minion, up to (%d+)%%" =>
            Scope::default().tag(multiplier("SummonedMinion").limit(c.num(1)).limit_total()),
        "per minion" => Scope::default().tag(multiplier("SummonedMinion")),
        "for each different type of persistent minion in your presence" =>
            Scope::default().tag(multiplier("PersistentMinionTypes")),
        "for each minion in your presence, up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("MinionPresenceCount").limit(c.num(1)).limit_total()),
        "for each type of ammunition fired in the past (%d+) seconds" =>
            Scope::default().tag(multiplier("DifferentAmmoFired").limit_var("AmmoTypes")),
        "for every different grenade fired in the past (%d+) seconds" =>
            Scope::default().tag(multiplier("DifferentGrenadeFired").limit_var("GrenadeTypes")),
        "for each enemy you or your minions have killed recently, up to (%d+)%%" => Scope::default()
            .tag(multipliers(&["EnemyKilledRecently", "EnemyKilledByMinionsRecently"]).limit(c.num(1)).limit_total()),
        "for each enemy you or your minions have killed recently, up to (%d+)%% per second" =>
            Scope::default()
                .tag(multipliers(&["EnemyKilledRecently", "EnemyKilledByMinionsRecently"]).limit(c.num(1)).limit_total()),
        "for each (%d+) total mana y?o?u? ?h?a?v?e? ?spent recently" =>
            Scope::default().tag(multiplier("ManaSpentRecently").div(c.num(1))),
        "for each (%d+) total mana you have spent recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("ManaSpentRecently").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) mana spent recently, up to (%d+)%%" => Scope::default()
            .tag(multiplier("ManaSpentRecently").div(c.num(1)).limit(c.num(2)).limit_total()),
        "per (%d+) life spent in the past 8 seconds" =>
            Scope::default().tag(multiplier("LifeSpentPast8s").div(c.num(1))),
        "per (%d+) life spent in the past 4 seconds" =>
            Scope::default().tag(multiplier("LifeSpentRecently").div(c.num(1))),
        "for each hazard triggered in the [lp]ast 8 seconds, up to (%d+)%%" => Scope::default()
            .tag(multiplier("HazardsTriggeredPast8s").limit(c.num(1)).limit_total()),
        "per hazard triggered in the [lp]ast 8 seconds, up to (%d+)%%" => Scope::default()
            .tag(multiplier("HazardsTriggeredPast8s").limit(c.num(1)).limit_total()),
        "per enemy you've frozen in the [lp]ast 8 seconds, up to (%d+)%%" => Scope::default()
            .tag(multiplier("EnemyFrozenPast8s").limit(c.num(1)).limit_total()),
        "for each time you've blocked in the past 10 seconds" =>
            Scope::default().tag(multiplier("BlockedPast10Sec")),
        "per enemy killed by you or your totems recently" => Scope::default()
            .tag(multipliers(&["EnemyKilledRecently", "EnemyKilledByTotemsRecently"])),
        "per nearby enemy, up to %+?(%d+)%%" =>
            Scope::default().tag(multiplier("NearbyEnemies").limit(c.num(1)).limit_total()),
        "per enemy in close range" =>
            Scope::default().tag(condition("AtCloseRange")).tag(multiplier("NearbyEnemies")),
        "per enemy within (%d+) ?me?t?r?e?s?" => Scope::default()
            .tag(at_least("enemyDistance", c.num(1) * 10.0).upper())
            .tag(multiplier("NearbyEnemies")),
        "to you and allies" => Scope::default(),
        "for affected targets" => Scope::default(),
        "to affected targets" => Scope::default(),
        "for each impale on enemy" =>
            Scope::default().tag(multiplier("ImpaleStacks").actor("enemy")),
        "per impale on enemy" => Scope::default().tag(multiplier("ImpaleStacks").actor("enemy")),
        "per animated weapon" => Scope::default().tag(multiplier("AnimatedWeapon").actor("parent")),
        "per grasping vine" => Scope::default().tag(multiplier("GraspingVinesCount")),
        "per fragile regrowth" => Scope::default().tag(multiplier("FragileRegrowthCount")),
        "per allocated mastery passive skill" =>
            Scope::default().tag(multiplier("AllocatedMastery")),
        "per allocated notable passive skill" =>
            Scope::default().tag(multiplier("AllocatedNotable")),
        "for each connected notable passive skill allocated" =>
            Scope::default().tag(multiplier("AllocatedConnectedNotable")),
        "for each different type of mastery you have allocated" =>
            Scope::default().tag(multiplier("AllocatedMasteryType")),
        "per s?o?c?k?e?t?e?d? ?grand spectrum" => Scope::default().tag(multiplier("GrandSpectrum")),
        "per second you've been stationary, up to a maximum of (%d+)%%" =>
            Scope::default().tag(multiplier("StationarySeconds").limit(c.num(1)).limit_total()),
        "per elemental ailment you've inflicted recently" =>
            Scope::default().tag(multiplier("AppliedAilmentsRecently")),
        "per tailwind" => Scope::default().tag(multiplier("Tailwind")),
    }
}
