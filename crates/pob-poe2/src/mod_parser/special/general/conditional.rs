//! Conditional modifiers that fit no other topic.

use pob_core::mod_db::{KeywordFlags, ModFlags, ModTag};

use crate::mod_parser::modifiers::{
    aura, base, capitalize, enemy, entry, flag, inc, list, max, minion, more, set, skill_data,
    skill_mod,
};
use crate::mod_parser::special::captured::{facebreaker_damage, hollow_palm, skill_limit};
use crate::mod_parser::tags::{
    TagFields, any_actor_condition, any_condition, any_skill_type, at_least, condition,
    enemy_condition, global_effect, global_limit, multiplier, per_stat, percent_stat, skill_type,
    stat_at_least_stat,
};

special_lines! {
    pub(in crate::mod_parser) static CONDITIONAL |c| {
        "hits with this weapon have %+(%d+)%% to critical damage bonus per enemy power" => [
            base("CritMultiplier", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack"))
                .with_tag(multiplier("EnemyPower")),
        ],
        "maximum critical hit chance is (%d+)%%" => [set("CritChanceCap", c.num(1))],
        "allocates (.+) if you have the matching modifiers? on forbidden (.+)" => [
            list("GrantedAscendancyNode", entry(&[("side", c.text(2).into()), ("name", c.text(1).into())])),
        ],
        "allocates (%d+) sinister jewel sockets?" => [
            list("GrantedPassive", entry(&[("type", "SinisterJewelSockets".into()), ("count", c.num(1).into())])),
        ],
        "allocates (.+)" => [list("GrantedPassive", c.text(1).into())],
        "battlemage" => [flag("Battlemage"), max("MainHandWeaponDamageAppliesToSpells", 100.0)],
        "transfiguration of body" => [flag("TransfigurationOfBody")],
        "transfiguration of mind" => [flag("TransfigurationOfMind")],
        "transfiguration of soul" => [flag("TransfigurationOfSoul")],
        "enemies have %-(%d+)%% to total physical damage reduction against your hits" => [
            base("EnemyPhysicalDamageReduction", -c.num(1)),
        ],
        "enemies you impale have %-(%d+)%% to total physical damage reduction against impale hits" => [
            base("EnemyImpalePhysicalDamageReduction", -c.num(1)),
        ],
        "hits with this weapon overwhelm (%d+)%% physical damage reduction" => [
            base("EnemyPhysicalDamageReduction", -c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "overwhelm (%d+)%% physical damage reduction" => [
            base("EnemyPhysicalDamageReduction", -c.num(1)),
        ],
        "hits have (%d+)%% chance to ignore enemy physical damage reduction" => [
            base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1)),
        ],
        "hits with this weapon have (%d+)%% chance to ignore enemy physical damage reduction" => [
            base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits with this weapon ignore enemy physical damage reduction" => [
            base("ChanceToIgnoreEnemyPhysicalDamageReduction", 100.0)
                .with_flags(ModFlags::HIT)
                .with_tag(condition("{Hand}Attack"))
                .with_tag(skill_type("Attack")),
        ],
        "hits against you overwhelm (%d+)%% of physical damage reduction" => [
            base("EnemyPhysicalOverwhelm", c.num(1)),
        ],
        "impale damage dealt to enemies impaled by you overwhelms (%d+)%% physical damage reduction" => [
            base("EnemyImpalePhysicalDamageReduction", -c.num(1)),
        ],
        "impale damage dealt to enemies impaled by you ignores enemy physical damage reduction" => [
            flag("IgnoreEnemyImpalePhysicalDamageReduction"),
        ],
        "nearby enemies are crushed while you have ?a?t? least (%d+) rage" => [
            enemy(&flag("Condition:Crushed")).with_tag(at_least("RageStack", c.num(1))),
        ],
        "you are crushed" => [flag("Condition:Crushed")],
        "nearby enemies are crushed" => [enemy(&flag("Condition:Crushed"))],
        "crush enemies on hit with maces and sceptres" => [
            enemy(&flag("Condition:Crushed")).with_tag(condition("UsingMace")),
        ],
        "crushes enemies on hit" => [enemy(&flag("Condition:Crushed"))],
        "you have fungal ground around you while stationary" => [
            aura(&base("ChaosResist", 25.0))
                .with_tag(any_condition(&["OnFungalGround", "Stationary"])),
            enemy(&base("ChaosResist", -10.0))
                .with_tag(any_actor_condition("enemy", &["OnFungalGround", "Stationary"])),
            enemy(&base("ElementalResist", -10.0))
                .with_tag(any_actor_condition("enemy", &["OnFungalGround", "Stationary"])),
        ],
        "create fungal ground instead of consecrated ground" => [
            flag("Condition:CreateFungalGround"),
        ],
        "create profane ground instead of consecrated ground" => [
            flag("Condition:CreateProfaneGround"),
        ],
        "(%d+)%% chance to create profane ground on critical hit if intelligence is your highest attribute" => [
            flag("Condition:CreateProfaneGround").with_tag(condition("IntHighestAttribute")),
        ],
        "consecrated path and purifying flame create profane ground instead of consecrated ground" => [
            flag("Condition:CreateProfaneGround"),
        ],
        "you have consecrated ground around you while stationary if strength is your highest attribute" => [
            flag("Condition:OnConsecratedGround")
                .with_tag(condition("StrHighestAttribute"))
                .with_tag(condition("Stationary")),
        ],
        "enemies have no critical damage bonus for %d+ seconds after you blind them" => [
            base("ReduceCritExtraDamage", 100.0).with_tag(enemy_condition("Blinded")),
        ],
        "you count as dual wielding while you are unencumbered" => [
            flag("Condition:DualWielding").with_tag(condition("Unencumbered")),
        ],
        "can attack as though using a quarterstaff while both of your hand slots are empty unarmed attacks that would use your quarterstaff's damage gain: physical damage based on their skill level (%d+)%% more attack speed per (%d+) item evasion rating on equipped armour items %+(%d+%.?%d*)%% to critical hit chance per (%d+) item energy shield on equipped armour items" => {
            hollow_palm(c)
        },
        "can attack as though using a quarterstaff while both of your hand slots are empty unarmed attacks that would use an equipped quarterstaff's damage have: base unarmed physical damage replaced with damage based on their skill level (%d+)%% more attack speed per (%d+) item evasion on equipped armour items %+(%d+%.?%d*)%% to critical hit chance per (%d+) item energy shield on equipped armour items" => {
            hollow_palm(c)
        },
        "has (%d+) to (%d+) (%a+) damage, %+(%d+) to %+(%d+) per boss's face broken" => {
            facebreaker_damage(c)
        },
        "can attack as though using a one handed mace while both of your hand slots are empty" => [
            flag("CanAttackAsOneHandMaceUnarmed"),
        ],
        "unarmed attacks that would use an equipped one hand mace's damage use this item's damage" => [
            flag("UseFacebreakerItemDamage"),
        ],
        "storm and plant spells: deal (%d+)%% more damage cost (%d+)%% less have (%d+)%% less duration" => [
            more("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(any_skill_type(&["Storm", "Plant"])),
            more("Cost", -c.num(2))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(any_skill_type(&["Storm", "Plant"])),
            more("Duration", -c.num(3))
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(any_skill_type(&["Storm", "Plant"])),
        ],
        "dual wielding does not inherently grant chance to block attack damage" => [
            flag("Condition:NoInherentBlock"),
        ],
        "inherent attack speed bonus from dual wielding is doubled while wielding two claws" => [
            flag("Condition:DoubledInherentDualWieldingSpeed")
                .with_tag(condition("DualWieldingClaws")),
        ],
        "inherent bonuses from dual wielding are doubled" => [
            flag("Condition:DoubledInherentDualWieldingSpeed"),
            flag("Condition:DoubledInherentDualWieldingBlock"),
        ],
        "(%d+)%% reduced enemy chance to block sword attacks" => [
            base("reduceEnemyBlock", c.num(1)).with_flags(ModFlags::SWORD),
        ],
        "you do not inherently take less damage for having fortification" => [
            flag("Condition:NoFortificationMitigation"),
        ],
        "skills supported by intensify have %+(%d) to maximum intensity" => [
            base("Multiplier:IntensityLimit", c.num(1)),
        ],
        "spells which can gain intensity have %+(%d) to maximum intensity" => [
            base("Multiplier:IntensityLimit", c.num(1)),
        ],
        "final repeat of spells has (%d+)%% increased area of effect" => [
            inc("RepeatFinalAreaOfEffect", c.num(1))
                .with_flags(ModFlags::SPELL)
                .with_tag(condition("CastOnFrostbolt").negated())
                .with_tag(any_condition(&["averageRepeat", "alwaysFinalRepeat"])),
        ],
        "hexes you inflict have ([%+%-]%d+) to maximum doom" => [base("MaxDoom", c.num(1))],
        "while stationary, gain (%d+)%% increased area of effect every second, up to a maximum of (%d+)%%" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(multiplier("StationarySeconds"))
                .with_tag(global_limit(c.num(2), "ExpansiveMight"))
                .with_tag(condition("Stationary")),
        ],
        "fireball and rolling magma have (%d+)%% more area of effect" => [
            more("AreaOfEffect", c.num(1))
                .with_tag(ModTag::skill_name(&["Fireball", "Rolling Magma"])),
        ],
        "attack skills have added lightning damage equal to (%d+)%% of maximum mana" => [
            base("LightningMin", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("Mana", c.num(1))),
            base("LightningMax", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(percent_stat("Mana", c.num(1))),
        ],
        "arc and crackling lance gains added cold damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend" => [
            base("ColdMin", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                .with_tag(ModTag::skill_name(&["Arc", "Crackling Lance"])),
            base("ColdMax", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                .with_tag(ModTag::skill_name(&["Arc", "Crackling Lance"])),
        ],
        "forbidden rite and dark pact gains added chaos damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend" => [
            base("ChaosMin", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                .with_tag(ModTag::skill_name(&["Forbidden Rite", "Dark Bargain"])),
            base("ChaosMax", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost"))
                .with_tag(ModTag::skill_name(&["Forbidden Rite", "Dark Bargain"])),
        ],
        "skills gain added chaos damage equal to (%d+)%% of mana cost, if mana cost is not higher than the maximum you could spend" => [
            base("ChaosMin", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost")),
            base("ChaosMax", 1.0)
                .with_tag(percent_stat("ManaCost", c.num(1)).floor())
                .with_tag(stat_at_least_stat("ManaCostPayablePool", "ManaCost")),
        ],
        "herald of thunder's storms hit enemies with (%d+)%% increased frequency" => [
            inc("HeraldStormFrequency", c.num(1)),
        ],
        "storms hit enemies with (%d+)%% increased frequency" => [
            inc("HeraldStormFrequency", c.num(1)),
        ],
        "your critical hits have a (%d+)%% chance to deal double damage" => [
            base("DoubleDamageChanceOnCrit", c.num(1)),
        ],
        "elemental skills deal triple damage" => [
            base("TripleDamageChance", 100.0)
                .with_tag(any_skill_type(&["Cold", "Fire", "Lightning"])),
        ],
        "deal triple damage with elemental skills" => [
            base("TripleDamageChance", 100.0)
                .with_tag(any_skill_type(&["Cold", "Fire", "Lightning"])),
        ],
        "skills supported by unleash have %+(%d) to maximum number of seals" => [
            base("SealCount", c.num(1)),
        ],
        "skills supported by unleash have (%d+)%% increased seal gain frequency" => [
            inc("SealGainFrequency", c.num(1)),
        ],
        "(%d+)%% increased critical hit chance with spells which remove the maximum number of seals" => [
            inc("MaxSealCrit", c.num(1)),
        ],
        "gain elusive on critical hit" => [flag("Condition:CanBeElusive")],
        "(%d+)%% chance to gain elusive when you block while dual wielding" => [
            flag("Condition:CanBeElusive").with_tag(condition("DualWielding")),
        ],
        "elusive is removed from you at (%d+)%% effect" => [
            set("ElusiveEffectMinThreshold", c.num(1)),
        ],
        "enemies in your presence have (%a+) resistance equal to yours" => [
            flag(&format!("Enemy{}ResistEqualToYours", capitalize(c.text(1))))
                .with_tag(condition("EnemyInPresence")),
        ],
        "for each nearby corpse, regenerate ([%d%.]+)%% life per second, up to ([%d%.]+)%%" => [
            base("LifeRegenPercent", c.num(1))
                .with_tag(multiplier("NearbyCorpse").limit(c.num(2)).limit_total()),
        ],
        "gain sacrificial zeal when you use a skill, dealing you %d+%% of the skill's mana cost as physical damage per second" => [
            flag("Condition:SacrificialZeal"),
        ],
        "attacks have blood magic" => [flag("CostLifeInsteadOfMana").with_flags(ModFlags::ATTACK)],
        "attacks cost life instead of mana" => [
            flag("CostLifeInsteadOfMana").with_flags(ModFlags::ATTACK),
        ],
        "skills gain a base life cost equal to (%d+)%% of base mana cost" => [
            base("BaseManaCostAsLifeCost", c.num(1)),
        ],
        "skills gain (%d+)%% of mana cost as extra life cost" => [
            base("BaseManaCostAsLifeCost", c.num(1)),
        ],
        "skills gain a base energy shield cost equal to (%d+)%% of base mana cost" => [
            base("ManaCostAsEnergyShieldCost", c.num(1)),
        ],
        "skills cost life instead of (%d+)%% of mana cost" => [
            base("HybridManaAndLifeCost_Life", c.num(1)),
        ],
        "skill mana costs converted to life costs" => [base("HybridManaAndLifeCost_Life", 100.0)],
        "attack skills cost life instead of (%d+)%% of mana cost" => [
            base("HybridManaAndLifeCost_Life", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "skills from corrupted gems have (%d+)%% of mana costs converted to life costs" => [
            base("HybridManaAndLifeCost_Life", c.num(1)).with_tag(condition("GemCorrupted")),
        ],
        "skills from corrupted gems have (%d+)%% increased cost efficiency during any flask effect" => [
            inc("CostEfficiency", c.num(1))
                .with_tag(condition("GemCorrupted"))
                .with_tag(condition("UsingFlask")),
        ],
        "non%-channelling spells cost an additional (%d+)%% of your maximum life" => [
            base("LifeCostBase", 1.0)
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(percent_stat("Life", c.num(1)).floor())
                .with_tag(skill_type("Channel").negated()),
        ],
        "non%-channelling spells cost an additional (%d+)%% of your maximum mana" => [
            base("ManaCostBase", 1.0)
                .with_keyword_flags(KeywordFlags::SPELL)
                .with_tag(percent_stat("Mana", c.num(1)).floor())
                .with_tag(skill_type("Channel").negated()),
        ],
        "skills which throw traps have %+(%d+) cooldown uses?" => [
            base("AdditionalCooldownUses", c.num(1)).with_keyword_flags(KeywordFlags::TRAP),
        ],
        "non%-instant skills with cooldowns have %+(%d+) cooldown uses?" => [
            base("AdditionalCooldownUses", c.num(1))
                .with_tag(skill_type("Cooldown"))
                .with_tag(skill_type("Instant").negated()),
        ],
        "attacks cost an additional (%d+)%% of your maximum mana" => [
            base("ManaCostBase", 1.0)
                .with_keyword_flags(KeywordFlags::ATTACK)
                .with_tag(percent_stat("Mana", c.num(1)).floor()),
        ],
        "(%d+)%% increased cost of arc and crackling lance" => [
            inc("Cost", c.num(1)).with_tag(ModTag::skill_name(&["Arc", "Crackling Lance"])),
        ],
        "hits overwhelm (%d+)%% of physical damage reduction while you have sacrificial zeal" => [
            base("EnemyPhysicalDamageReduction", -c.num(1)).with_tag(condition("SacrificialZeal")),
        ],
        "(%d+)%% chance for hits to ignore enemy physical damage reduction while you have sacrificial zeal" => [
            base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))
                .with_tag(condition("SacrificialZeal")),
        ],
        "minions attacks overwhelm (%d+)%% physical damage reduction" => [
            minion(&base("EnemyPhysicalDamageReduction", -c.num(1)).with_tag(skill_type("Attack"))),
        ],
        "minions hits have (%d+)%% chance to ignore enemy physical damage reduction" => [
            minion(&base("ChanceToIgnoreEnemyPhysicalDamageReduction", c.num(1))),
        ],
        "focus has (%d+)%% increased cooldown recovery rate" => [
            inc("FocusCooldownRecovery", c.num(1)).with_tag(condition("Focused")),
        ],
        "focus has (%d+)%% reduced cooldown recovery rate" => [
            inc("FocusCooldownRecovery", -c.num(1)).with_tag(condition("Focused")),
        ],
        "(%d+)%% more frozen legion and general's cry cooldown recovery rate" => [
            more("CooldownRecovery", c.num(1))
                .with_tag(ModTag::skill_name(&["Frozen Legion", "General's Cry"])),
        ],
        "flamethrower, seismic and lightning spire trap have (%d+)%% increased cooldown recovery rate" => [
            inc("CooldownRecovery", c.num(1))
                .with_tag(ModTag::skill_name(&["Flamethrower Trap", "Seismic Trap", "Lightning Spire Trap"])),
        ],
        "flamethrower, seismic and lightning spire trap have %-(%d+) cooldown uses?" => [
            base("AdditionalCooldownUses", -c.num(1))
                .with_tag(ModTag::skill_name(&["Flamethrower Trap", "Seismic Trap", "Lightning Spire Trap"])),
        ],
        "skills have %+(%d+) to limit" => [base("SkillLimit", c.num(1))],
        "(%a+) skills have %+(%d+) to limit" => { skill_limit(c.text(1), c.num(2)) },
        "flameblast starts with (%d+) additional stages" => [
            base("Multiplier:FlameblastMinimumStage", c.num(1))
                .with_tag(global_effect("Buff", ""))
                .with_tag(ModTag::Unscalable),
        ],
        "incinerate starts with (%d+) additional stages" => [
            base("Multiplier:IncinerateMinimumStage", c.num(1))
                .with_tag(global_effect("Buff", ""))
                .with_tag(ModTag::Unscalable),
        ],
        "%+([%d%.]+) seconds to flameblast and incinerate cooldown" => [
            skill_mod(&skill_data("cooldown", 0.0.into()))
                .with_tag(ModTag::skill_name(&["Incinerate", "Flameblast"])),
            base("CooldownRecovery", c.num(1))
                .with_tag(ModTag::skill_name(&["Incinerate", "Flameblast"])),
        ],
        "(%d+)%% chance to deal double damage with attacks if attack time is longer than 1 second" => [
            base("DoubleDamageChance", c.num(1)).with_tag(condition("OneSecondAttackTime")),
        ],
        "elusive also grants %+(%d+)%% to critical damage bonus for skills supported by nightblade" => [
            base("NightbladeElusiveCritMultiplier", c.num(1)),
        ],
        "skills supported by nightblade have (%d+)%% increased effect of elusive" => [
            inc("NightbladeSupportedElusiveEffect", c.num(1)),
        ],
        "nearby enemies are scorched" => [
            enemy(&flag("Condition:Scorched")),
            base("ScorchBase", 10.0),
        ],
        "hits have (%d+)%% chance to ignore enemy monster physical damage reduction" => [
            base("PartialIgnoreEnemyPhysicalDamageReduction", c.num(1)),
        ],
        "hits ignore non%-negative elemental resistances of frozen enemies" => [
            flag("IgnoreNonNegativeEleRes").with_tag(enemy_condition("Frozen")),
        ],
        "final repeat of attack skills deals (%d+)%% more damage" => [
            more("RepeatFinalDamage", c.num(1)).with_flags(ModFlags::ATTACK),
        ],
        "non%-travel attack skills repeat an additional time" => [
            base("RepeatCount", 1.0)
                .with_flags(ModFlags::ATTACK)
                .with_tag(any_condition(&["averageRepeat", "alwaysFinalRepeat"])),
        ],
        "viper strike and pestilent strike deal (%d+)%% increased attack damage per frenzy charge" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(multiplier("FrenzyCharge"))
                .with_tag(ModTag::skill_name(&["Viper Strike", "Pestilent Strike"])),
        ],
        "shield charge and chain hook have (%d+)%% increased attack speed per (%d+) rampage kills" => [
            inc("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(multiplier("Rampage").div(c.num(2)).limit(1000.0 / c.num(2)).limit_total())
                .with_tag(ModTag::skill_name(&["Shield Charge", "Chain Hook"])),
        ],
        "tectonic slam and infernal blow deal (%d+)%% increased attack damage per (%d+) armour" => [
            inc("Damage", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(per_stat("Armour").div(c.num(2)))
                .with_tag(ModTag::skill_name(&["Tectonic Slam", "Infernal Blow"])),
        ],
        "frozen sweep deals (%d+)%% less damage" => [
            more("Damage", -c.num(1)).with_tag(ModTag::skill_name(&["Frozen Sweep"])),
        ],
        "ice trap and lightning trap damage penetrates (%d+)%% of enemy elemental resistances" => [
            base("LightningPenetration", c.num(1))
                .with_tag(ModTag::skill_name(&["Ice Trap", "Lightning Trap"])),
            base("ColdPenetration", c.num(1))
                .with_tag(ModTag::skill_name(&["Ice Trap", "Lightning Trap"])),
            base("FirePenetration", c.num(1))
                .with_tag(ModTag::skill_name(&["Ice Trap", "Lightning Trap"])),
        ],
        "volatile dead and cremation penetrate (%d+)%% fire resistance per (%d+) dexterity" => [
            base("FirePenetration", c.num(1))
                .with_tag(per_stat("Dex").div(c.num(2)))
                .with_tag(ModTag::skill_name(&["Volatile Dead", "Cremation"])),
        ],
        "regenerate (%d+) mana per second while any enemy is in your righteous fire or scorching ray" => [
            base("ManaRegen", c.num(1)).with_tag(condition("InRFOrScorchingRay")),
        ],
        "%+(%d+)%% to wave of conviction damage over time multiplier per ([%d%.]+) seconds of duration expired" => [
            inc("WaveOfConvictionDurationDotMulti", c.num(1)),
        ],
        "when an enemy hit deals elemental damage to you, their resistance to those elements becomes zero for (%d+) seconds" => [
            flag("Condition:HaveTrickstersSmile"),
        ],
        "skills have a (%d+)%% longer perfect timing window" => [inc("PerfectTiming", c.num(1))],
        "deal (%d+)%% increased damage with hits to rare or unique enemies for each second they've ever been in your presence, up to a maximum of (%d+)%%" => [
            inc("Damage", c.num(1))
                .with_keyword_flags(KeywordFlags::HIT)
                .with_tag(multiplier("EnemyPresenceSeconds").actor("enemy").limit(c.num(2)).limit_total())
                .with_tag(enemy_condition("RareOrUnique")),
        ],
        "attacks have added maximum lightning damage equal to (%d+)%% of maximum mana" => [
            base("LightningMax", 1.0)
                .with_tag(percent_stat("Mana", c.num(1)))
                .with_tag(skill_type("Attack")),
        ],
        "(%d+)%% reduced movement speed penalty from using skills while moving" => [
            inc("MovementSpeedPenalty", -c.num(1)),
        ],
        "(%d+)%% reduced movement speed penalty from using (%D+) skills while moving" => [
            inc("MovementSpeedPenalty", -c.num(1)).with_tag(skill_type(&capitalize(c.text(2)))),
        ],
        "(%d+)%% reduced movement speed penalty while actively blocking" => [
            inc("MovementSpeedPenalty", -c.num(1)).with_tag(skill_type("ActiveBlock")),
        ],
        "(%d+)%% reduced movement speed penalty while blocking" => [
            inc("MovementSpeedPenalty", -c.num(1)).with_tag(skill_type("ActiveBlock")),
        ],
        "(%d+)%% reduced movement speed penalty while readied" => [
            inc("MovementSpeedPenalty", -c.num(1)).with_tag(condition("Readied")),
        ],
        "(%d+)%% less movement speed penalty from using skills while moving" => [
            more("MovementSpeedPenalty", -c.num(1)),
        ],
        "no movement speed penalty while shield is raised" => [
            more("MovementSpeedPenalty", -100.0).with_tag(skill_type("ActiveBlock")),
        ],
        "(%d+)%% increased quantity of items dropped by slain normal enemies" => [
            inc("LootQuantityNormalEnemies", c.num(1)),
        ],
        "(%d+)%% increased rarity of items dropped by slain magic enemies" => [
            inc("LootRarityMagicEnemies", c.num(1)),
        ],
    }
}
