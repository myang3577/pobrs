//! Elemental ailments and ailments in general.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    base, capitalize, enemy, flag, inc, more, pascal_case, set, skill_data,
};
use crate::mod_parser::special::captured::{damage_taken_per_ailment, elemental_ailment_magnitude};
use crate::mod_parser::tags::{
    TagFields, condition, enemy_condition, multiplier, per_stat, skill_type, stat_at_least,
};

special_lines! {
    pub(in crate::mod_parser) static ELEMENTAL |c, game| {
        "enemies take (%d+)%% increased damage for each type of ailment you have inflicted on them" => {
            damage_taken_per_ailment(c.num(1), &["Frozen", "Chilled", "Ignited", "Shocked", "Scorched", "Brittle", "Sapped", "Bleeding", "Poisoned", "Electrocuted"])
        },
        "non%-channelling spells have (%d+)%% increased magnitude of ailments per (%d+) maximum life" => [
            inc("AilmentMagnitude", c.num(1))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(skill_type("Channel").negated())
                .with_tag(per_stat("Life").div(c.num(2))),
        ],
        "non%-channelling spells have (%d+)%% reduced magnitude of ailments per (%d+) maximum life" => [
            inc("AilmentMagnitude", -c.num(1))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(skill_type("Channel").negated())
                .with_tag(per_stat("Life").div(c.num(2))),
        ],
        "(%d+)%% (%a+) magnitude of elemental ailments you inflict" => {
            elemental_ailment_magnitude(c, KeywordFlags::NONE)
        },
        "(%d+)%% (%a+) magnitude of elemental ailments you inflict with spells" => {
            elemental_ailment_magnitude(c, KeywordFlags::SPELL)
        },
        "enemies take (%d+)%% increased damage for each elemental ailment type among your ailments on them" => {
            damage_taken_per_ailment(c.num(1), &["Frozen", "Chilled", "Ignited", "Shocked", "Scorched", "Brittle", "Sapped", "Electrocuted"])
        },
        "(%d+)%% increased damage for each type of elemental ailment on enemy" => [
            inc("Damage", c.num(1)).with_tag(enemy_condition("Electrocuted")),
            inc("Damage", c.num(1)).with_tag(enemy_condition("Frozen")),
            inc("Damage", c.num(1)).with_tag(enemy_condition("Chilled")),
            inc("Damage", c.num(1)).with_tag(enemy_condition("Ignited")),
            inc("Damage", c.num(1)).with_tag(enemy_condition("Shocked")),
        ],
        "(%d+)%% increased elemental damage with hits and ailments for each type of elemental ailment on enemy" => [
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Frozen")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Chilled")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Ignited")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Shocked")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Scorched")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Brittle")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Sapped")),
            inc("ElementalDamage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
                .with_tag(enemy_condition("Electrocuted")),
        ],
        "your shocks can increase damage taken by up to a maximum of (%d+)%%" => [
            set("ShockMax", c.num(1)),
        ],
        "%+(%d+)%% to maximum effect of shock" => [base("ShockMax", c.num(1))],
        "your elemental damage can shock" => [flag("ColdCanShock"), flag("FireCanShock")],
        "your fire damage can shock" => [flag("FireCanShock")],
        "all y?o?u?r? ?damage can freeze" => [
            flag("PhysicalCanFreeze"),
            flag("LightningCanFreeze"),
            flag("FireCanFreeze"),
            flag("ChaosCanFreeze"),
        ],
        "all damage with maces and sceptres inflicts chill" => [
            flag("PhysicalCanChill").with_tag(condition("UsingMace")),
            flag("LightningCanChill").with_tag(condition("UsingMace")),
            flag("FireCanChill").with_tag(condition("UsingMace")),
            flag("ChaosCanChill").with_tag(condition("UsingMace")),
        ],
        "(%a+) damage from hits ?a?l?s?o? contributes to (%a+%s*%a*) buildup" => [
            flag(&format!("{}Can{}", capitalize(c.text(1)), pascal_case(c.text(2)))),
        ],
        "all damage with this weapon causes (%a+%s*%a*) buildup" => [
            flag(&format!("Can{}", pascal_case(c.text(1)))).with_tag(condition("{Hand}Attack")),
        ],
        "all damage from hits with this weapon contributes to (%a+%s*%a*) buildup" => [
            flag(&format!("Can{}", pascal_case(c.text(1)))).with_tag(condition("{Hand}Attack")),
        ],
        "(%a+) damage is pinning" => [flag(&format!("{}CanPin", capitalize(c.text(1))))],
        "your cold damage can ignite" => [flag("ColdCanIgnite")],
        "your lightning damage can ignite" => [flag("LightningCanIgnite")],
        "all damage from lightning strike and frost blades hits can ignite" => [
            flag("PhysicalCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Strike", "Frost Blades"])),
            flag("ColdCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Strike", "Frost Blades"])),
            flag("LightningCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Strike", "Frost Blades"])),
            flag("ChaosCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Strike", "Frost Blades"])),
        ],
        "all damage from lightning arrow and ice shot hits can ignite" => [
            flag("PhysicalCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Arrow", "Ice Shot"])),
            flag("ColdCanIgnite").with_tag(ModTag::skill_name(&["Lightning Arrow", "Ice Shot"])),
            flag("LightningCanIgnite")
                .with_tag(ModTag::skill_name(&["Lightning Arrow", "Ice Shot"])),
            flag("ChaosCanIgnite").with_tag(ModTag::skill_name(&["Lightning Arrow", "Ice Shot"])),
        ],
        "all damage from shock nova and storm call hits can ignite" => [
            flag("PhysicalCanIgnite").with_tag(ModTag::skill_name(&["Shock Nova", "Storm Call"])),
            flag("ColdCanIgnite").with_tag(ModTag::skill_name(&["Shock Nova", "Storm Call"])),
            flag("LightningCanIgnite").with_tag(ModTag::skill_name(&["Shock Nova", "Storm Call"])),
            flag("ChaosCanIgnite").with_tag(ModTag::skill_name(&["Shock Nova", "Storm Call"])),
        ],
        "your fire damage can shock but not ignite" => [
            flag("FireCanShock"),
            flag("FireCannotIgnite"),
        ],
        "your cold damage can ignite but not freeze or chill" => [
            flag("ColdCanIgnite"),
            flag("ColdCannotFreeze"),
            flag("ColdCannotChill"),
        ],
        "your cold damage cannot freeze" => [flag("ColdCannotFreeze")],
        "your cold damage cannot chill" => [flag("ColdCannotChill")],
        "your lightning damage can freeze but not shock" => [
            flag("LightningCanFreeze"),
            flag("LightningCannotShock"),
        ],
        "your chaos damage can shock" => [flag("ChaosCanShock")],
        "chaos damage from hits also contributes to shock chance" => [flag("ChaosCanShock")],
        "your chaos damage can chill" => [flag("ChaosCanChill")],
        "your chaos damage can ignite" => [flag("ChaosCanIgnite")],
        "chaos damage can ignite, chill and shock" => [
            flag("ChaosCanIgnite"),
            flag("ChaosCanChill"),
            flag("ChaosCanShock"),
        ],
        "your physical damage can chill" => [flag("PhysicalCanChill")],
        "physical damage from hits contributes to chill magnitude and freeze buildup" => [
            flag("PhysicalCanChill"),
            flag("PhysicalCanFreeze"),
        ],
        "your physical damage can shock" => [flag("PhysicalCanShock")],
        "your physical damage can freeze" => [flag("PhysicalCanFreeze")],
        "your lightning damage can freeze" => [flag("LightningCanFreeze")],
        "you always ignite while burning" => [
            base("EnemyIgniteChance", 100.0).with_tag(condition("Burning")),
        ],
        "critical hits do not a?l?w?a?y?s?i?n?h?e?r?e?n?t?l?y? freeze" => [
            flag("CritsDontAlwaysFreeze"),
        ],
        "cannot inflict elemental ailments" => [
            flag("CannotIgnite"),
            flag("CannotChill"),
            flag("CannotFreeze"),
            flag("CannotShock"),
            flag("CannotScorch"),
            flag("CannotBrittle"),
            flag("CannotSap"),
        ],
        "non%-critical hits cannot inflict ailments" => [flag("AilmentsOnlyFromCrit")],
        "flameblast and incinerate cannot inflict elemental ailments" => [
            flag("CannotIgnite").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotChill").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotFreeze").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotShock").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotScorch").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotBrittle").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
            flag("CannotSap").with_tag(ModTag::skill_name(&["Flameblast", "Incinerate"])),
        ],
        "you can inflict up to (%d+) ignites on an enemy" => [
            flag("IgniteCanStack"),
            set("IgniteStacks", c.num(1)),
        ],
        "you can inflict an additional ignite on [ea][an]c?h? enemy" => [
            flag("IgniteCanStack"),
            base("IgniteStacks", 1.0),
        ],
        "targets can be affected by %+(%d+) of your poisons at the same time" => [
            flag("PoisonCanStack"),
            base("PoisonStacks", c.num(1)),
        ],
        "enemies chilled by you take (%d+)%% increased burning damage" => [
            enemy(&inc("FireDamageTakenOverTime", c.num(1))).with_tag(enemy_condition("Chilled")),
        ],
        "damaging ailments deal damage (%d+)%% faster" => [
            inc("IgniteFaster", c.num(1)),
            inc("BleedFaster", c.num(1)),
            inc("PoisonFaster", c.num(1)),
        ],
        "damaging ailments you inflict deal damage (%d+)%% faster while affected by malevolence" => [
            inc("IgniteFaster", c.num(1)).with_tag(condition("AffectedByMalevolence")),
            inc("BleedFaster", c.num(1)).with_tag(condition("AffectedByMalevolence")),
            inc("PoisonFaster", c.num(1)).with_tag(condition("AffectedByMalevolence")),
        ],
        "ignited enemies burn (%d+)%% faster" => [inc("IgniteFaster", c.num(1))],
        "ignited enemies burn (%d+)%% slower" => [inc("IgniteSlower", c.num(1))],
        "enemies ignited by an attack burn (%d+)%% faster" => [
            inc("IgniteFaster", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "ignites you inflict with attacks deal damage (%d+)%% faster" => [
            inc("IgniteFaster", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "ignites you inflict deal damage (%d+)%% faster" => [inc("IgniteFaster", c.num(1))],
        "ignites you inflict deal damage (%d+)%% faster per ignite you have inflicted recently, up to a maximum of (%d+)%%" => [
            inc("IgniteFaster", c.num(1))
                .with_tag(multiplier("IgniteAppliedRecently").limit(c.num(2)).limit_total()),
        ],
        "ignites you inflict on blinded targets deal damage (%d+)%% faster" => [
            inc("IgniteFaster", c.num(1)).with_tag(enemy_condition("Blinded")),
        ],
        "(%d+)%% chance for ignites inflicted with lightning strike or frost blades to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::IGNITE)
                .with_tag(ModTag::skill_name(&["Lightning Strike", "Frost Blades"])),
        ],
        "(%d+)%% chance for ignites inflicted with lightning arrow or ice shot to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::IGNITE)
                .with_tag(ModTag::skill_name(&["Lightning Arrow", "Ice Shot"])),
        ],
        "(%d+)%% chance for ignites inflicted with shock nova or storm call to deal (%d+)%% more damage" => [
            more("Damage", c.num(2) * c.num(1) / 100.0)
                .with_keyword_flags(KeywordFlags::IGNITE)
                .with_tag(ModTag::skill_name(&["Shock Nova", "Storm Call"])),
        ],
        "enemies ignited by you during f?l?a?s?k? ?effect take (%d+)%% increased damage" => [
            enemy(&inc("DamageTaken", c.num(1))).with_tag(enemy_condition("Ignited")),
        ],
        "enemies ignited by you take chaos damage instead of fire damage from ignite" => [
            flag("IgniteToChaos"),
        ],
        "ignite you inflict deals chaos damage instead of fire damage" => [
            flag("IgniteToChaos"),
            skill_data("IgniteToChaos", true.into()),
        ],
        "(%a+) damage from (%a+) spells contributes to flammability and ignite magnitudes" => [
            flag(&format!("{}CanIgnite", capitalize(c.text(1))))
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(2)))),
        ],
        "(%a+) damage from hits also contributes to flammability and ignite magnitudes" => [
            flag(&format!("{}CanIgnite", capitalize(c.text(1)))),
        ],
        "ignite inflicted with (%a+) spells deals chaos damage instead of fire damage" => [
            flag("IgniteToChaos")
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(1)))),
            skill_data("IgniteToChaos", true.into())
                .with_tag(skill_type("Spell"))
                .with_tag(skill_type(&capitalize(c.text(1)))),
        ],
        "enemies chilled by your hits are shocked" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(enemy_condition("ChilledByYourHits")),
            enemy(&flag("Condition:Shocked").with_tag(condition("ChilledByYourHits"))),
        ],
        "cannot inflict ignite" => [flag("CannotIgnite")],
        "cannot inflict freeze or chill" => [flag("CannotFreeze"), flag("CannotChill")],
        "cannot inflict shock" => [flag("CannotShock")],
        "cannot ignite, chill, freeze or shock" => [
            flag("CannotIgnite"),
            flag("CannotChill"),
            flag("CannotFreeze"),
            flag("CannotShock"),
        ],
        "shock enemies as though dealing (%d+)%% more damage" => [
            more("ShockAsThoughDealing", c.num(1)),
        ],
        "chill enemies as though dealing (%d+)%% more damage" => [
            more("ChillAsThoughDealing", c.num(1)),
        ],
        "inflict non%-damaging ailments as though dealing (%d+)%% more damage" => [
            more("ShockAsThoughDealing", c.num(1)),
            more("ChillAsThoughDealing", c.num(1)),
            more("FreezeAsThoughDealing", c.num(1)),
            more("ScorchAsThoughDealing", c.num(1)),
            more("BrittleAsThoughDealing", c.num(1)),
            more("SapAsThoughDealing", c.num(1)),
        ],
        "non%-damaging elemental ailments you inflict have (%d+)%% more effect" => [
            more("EnemyShockMagnitude", c.num(1)),
            more("EnemyChillMagnitude", c.num(1)),
            more("EnemyFreezeBuildup", c.num(1)),
        ],
        "modifiers to stun buildup apply to freeze buildup instead for (%a+)" => [
            flag("FreezeBuildupInsteadOfStunBuildup")
                .with_tag(ModTag::skill_name(&[&capitalize(c.text(1))])),
            flag("CannotStun").with_tag(ModTag::skill_name(&[&capitalize(c.text(1))])),
            flag("CannotHeavyStun").with_tag(ModTag::skill_name(&[&capitalize(c.text(1))])),
        ],
        "immun[ei]t?y? to elemental ailments while on consecrated ground if you have at least (%d+) devotion" => [
            flag("ElementalAilmentImmune")
                .with_tag(condition("OnConsecratedGround"))
                .with_tag(stat_at_least("Devotion", c.num(1))),
        ],
        "freeze enemies as though dealing (%d+)%% more damage" => [
            more("FreezeAsThoughDealing", c.num(1)),
        ],
        "freeze chilled enemies as though dealing (%d+)%% more damage" => [
            more("FreezeAsThoughDealing", c.num(1)).with_tag(enemy_condition("Chilled")),
        ],
        "manabond and stormbind freeze enemies as though dealing (%d+)%% more damage" => [
            more("FreezeAsThoughDealing", c.num(1))
                .with_tag(ModTag::skill_name(&["Manabond", "Stormbind"])),
        ],
        "(%d+)%% chance to inflict brittle on enemies when you block their damage" => [
            base("EnemyBrittleChance", c.num(1)),
        ],
        "(%d+)%% chance to inflict sap on enemies when you block their damage" => [
            base("EnemySapChance", c.num(1)),
        ],
        "(%d+)%% chance to inflict scorch on enemies when you block their damage" => [
            base("EnemyScorchChance", c.num(1)),
        ],
        "scorch enemies in close range when you block" => [base("EnemyScorchChance", 100.0)],
        "(%d+)%% chance to shock attackers for (%d+) seconds on block" => [base("ShockBase", game?.base_shock_magnitude)],
        "shock attackers for (%d+) seconds on block" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(condition("BlockedRecently")),
            enemy(&flag("Condition:Shocked")).with_tag(condition("BlockedRecently")),
        ],
        "shock nearby enemies for (%d+) seconds when you focus" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(condition("Focused")),
            enemy(&flag("Condition:Shocked")).with_tag(condition("Focused")),
        ],
        "shock yourself for (%d+) seconds when you focus" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(condition("Focused")),
            flag("Condition:Shocked").with_tag(condition("Focused")),
        ],
        "drops shocked ground while moving, lasting (%d+) seconds" => [
            base("ShockBase", game?.base_shock_magnitude).with_tag(enemy_condition("OnShockedGround")),
        ],
        "while a unique enemy is in your presence, drops shocked ground while moving, lasting (%d+) seconds" => [
            base("ShockBase", game?.base_shock_magnitude)
                .with_tag(enemy_condition("OnShockedGround"))
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "while a pinnacle atlas boss is in your presence, drops shocked ground while moving, lasting (%d+) seconds" => [
            base("ShockBase", game?.base_shock_magnitude)
                .with_tag(enemy_condition("OnShockedGround"))
                .with_tag(enemy_condition("PinnacleBoss")),
        ],
        "%+(%d+)%% chance to ignite, freeze, shock, and poison cursed enemies" => [
            base("EnemyIgniteChance", c.num(1)).with_tag(enemy_condition("Cursed")),
            base("EnemyFreezeChance", c.num(1)).with_tag(enemy_condition("Cursed")),
            base("EnemyShockChance", c.num(1)).with_tag(enemy_condition("Cursed")),
            base("PoisonChance", c.num(1)).with_tag(enemy_condition("Cursed")),
        ],
        "you have scorching conflux, brittle conflux and sapping conflux while your two highest attributes are equal" => [
            base("EnemyScorchChance", 100.0).with_tag(condition("TwoHighestAttributesEqual")),
            base("EnemyBrittleChance", 100.0).with_tag(condition("TwoHighestAttributesEqual")),
            base("EnemySapChance", 100.0).with_tag(condition("TwoHighestAttributesEqual")),
            flag("PhysicalCanScorch").with_tag(condition("TwoHighestAttributesEqual")),
            flag("LightningCanScorch").with_tag(condition("TwoHighestAttributesEqual")),
            flag("ColdCanScorch").with_tag(condition("TwoHighestAttributesEqual")),
            flag("ChaosCanScorch").with_tag(condition("TwoHighestAttributesEqual")),
            flag("PhysicalCanBrittle").with_tag(condition("TwoHighestAttributesEqual")),
            flag("LightningCanBrittle").with_tag(condition("TwoHighestAttributesEqual")),
            flag("FireCanBrittle").with_tag(condition("TwoHighestAttributesEqual")),
            flag("ChaosCanBrittle").with_tag(condition("TwoHighestAttributesEqual")),
            flag("PhysicalCanSap").with_tag(condition("TwoHighestAttributesEqual")),
            flag("ColdCanSap").with_tag(condition("TwoHighestAttributesEqual")),
            flag("FireCanSap").with_tag(condition("TwoHighestAttributesEqual")),
            flag("ChaosCanSap").with_tag(condition("TwoHighestAttributesEqual")),
        ],
        "all damage from cold snap and creeping frost can sap" => [
            flag("PhysicalCanSap").with_tag(ModTag::skill_name(&["Cold Snap", "Creeping Frost"])),
            flag("ColdCanSap").with_tag(ModTag::skill_name(&["Cold Snap", "Creeping Frost"])),
            flag("FireCanSap").with_tag(ModTag::skill_name(&["Cold Snap", "Creeping Frost"])),
            flag("ChaosCanSap").with_tag(ModTag::skill_name(&["Cold Snap", "Creeping Frost"])),
        ],
        "always inflict scorch, brittle and sapped with elemental hit and wild strike hits" => [
            base("EnemyScorchChance", 100.0)
                .with_tag(ModTag::skill_name(&["Elemental Hit", "Wild Strike"])),
            base("EnemyBrittleChance", 100.0)
                .with_tag(ModTag::skill_name(&["Elemental Hit", "Wild Strike"])),
            base("EnemySapChance", 100.0)
                .with_tag(ModTag::skill_name(&["Elemental Hit", "Wild Strike"])),
        ],
        "critical hits do not inherently apply non%-damaging ailments" => [
            flag("CritsDontAlwaysChill"),
            flag("CritsDontAlwaysFreeze"),
            flag("CritsDontAlwaysShock"),
        ],
        "critical hits do not inherently ignite" => [flag("CritsDontAlwaysIgnite")],
        "always scorch while affected by anger" => [
            base("EnemyScorchChance", 100.0).with_tag(condition("AffectedByAnger")),
        ],
        "always inflict brittle while affected by hatred" => [
            base("EnemyBrittleChance", 100.0).with_tag(condition("AffectedByHatred")),
        ],
        "always sap while affected by wrath" => [
            base("EnemySapChance", 100.0).with_tag(condition("AffectedByWrath")),
        ],
        "(%d+)%% chance to sap enemies in chilling areas" => [
            base("EnemySapChance", c.num(1)).with_tag(enemy_condition("InChillingArea")),
        ],
        "(%d+)%% chance for cold snap and creeping frost to sap enemies in chilling areas" => [
            base("EnemySapChance", c.num(1))
                .with_tag(ModTag::skill_name(&["Cold Snap", "Creeping Frost"]))
                .with_tag(enemy_condition("InChillingArea")),
        ],
        "drops burning ground while moving, dealing (%d+) fire damage per second for %d+ seconds" => [
            base("DropsBurningGround", c.num(1)),
        ],
        "take (%d+) fire damage per second while flame%-touched" => [
            base("FireDegen", c.num(1)).with_tag(condition("AffectedByApproachingFlames")),
        ],
        "gain adrenaline when you become flame%-touched" => [
            flag("Condition:Adrenaline").with_tag(condition("AffectedByApproachingFlames")),
        ],
        "lose adrenaline when you cease to be flame%-touched" => [],
        "modifiers to ignite duration on you apply to all elemental ailments" => [
            flag("IgniteDurationAppliesToElementalAilments"),
        ],
        "chance to avoid being shocked applies to all elemental ailments" => [
            flag("ShockAvoidAppliesToElementalAilments"),
        ],
        "modifiers to chance to avoid being shocked apply to all elemental ailments" => [
            flag("ShockAvoidAppliesToElementalAilments"),
        ],
        "enemies permanently take (%d+)%% increased damage for each second they've ever been frozen by you, up to a maximum of (%d+)%%" => [
            enemy(&inc("DamageTaken", c.num(1)).with_tag(condition("FrozenByYou")).with_tag(multiplier("FrozenByYouSeconds").limit(c.num(2) / c.num(1)))),
        ],
        "enemies permanently take (%d+)%% increased damage for each second they've ever been chilled by you, up to a maximum of (%d+)%%" => [
            enemy(&inc("DamageTaken", c.num(1)).with_tag(condition("ChilledByYou")).with_tag(multiplier("ChilledByYouSeconds").limit(c.num(2) / c.num(1)))),
        ],
        "modifiers to chance to suppress spell damage also apply to chance to avoid elemental ailments at (%d+)%% of their value" => [
            base("SpellSuppressionAppliesToAilmentAvoidancePercent", c.num(1)),
            flag("SpellSuppressionAppliesToAilmentAvoidance"),
        ],
        "enemies chilled by your hits have damage taken increased by chill effect" => [
            flag("ChillEffectIncDamageTaken"),
        ],
        "enemies chilled by your hits increase damage taken by chill magnitude" => [
            flag("ChillEffectIncDamageTaken"),
        ],
        "elemental damage from hits contributes to flammability, ignite, and chill magnitudes, freeze buildup, and shock chance" => [
            flag("FireCanChill"),
            flag("FireCanFreeze"),
            flag("FireCanShock"),
            flag("ColdCanIgnite"),
            flag("ColdCanShock"),
            flag("LightningCanIgnite"),
            flag("LightningCanChill"),
            flag("LightningCanFreeze"),
        ],
    }
}
