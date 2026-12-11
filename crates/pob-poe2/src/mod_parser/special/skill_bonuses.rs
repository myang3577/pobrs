//! Modifiers of named skills.

use pob_core::mod_db::{ModFlags, ModTag};

use crate::mod_parser::modifiers::{base, enemy, entry, flag, inc, list, more, skill_mod};
use crate::mod_parser::tags::{
    TagFields, condition, enemy_condition, global_effect, multiplier, per_stat, skill_parts,
};

special_lines! {
    /// Modifiers of named skills.
    pub(in crate::mod_parser) static SKILL_BONUSES |c| {
        "(%d+)%% increased decoy totem life" => [
            inc("TotemLife", c.num(1)).with_tag(ModTag::skill_name(&["Decoy Totem"])),
        ],
        "(%d+)%% increased ice spear critical hit chance in second form" => [
            inc("CritChance", c.num(1))
                .with_tag(ModTag::skill_name(&["Ice Spear"]))
                .with_tag(skill_parts(&[2,4])),
        ],
        "shock nova ring deals (%d+)%% increased damage" => [
            inc("Damage", c.num(1))
                .with_tag(ModTag::skill_name(&["Shock Nova"]))
                .with_tag(skill_parts(&[1])),
        ],
        "enemies affected by bear trap take (%d+)%% increased damage from trap or mine hits" => [
            skill_mod(enemy(inc("TrapMineDamageTaken", c.num(1)).with_tag(global_effect("Debuff", ""))))
                .with_tag(ModTag::skill_name(&["Bear Trap"])),
        ],
        "blade vortex has %+(%d+)%% to critical damage bonus for each blade" => [
            base("CritMultiplier", c.num(1))
                .with_tag(multiplier("BladeVortexBlade"))
                .with_tag(ModTag::skill_name(&["Blade Vortex"])),
        ],
        "burning arrow has (%d+)%% increased debuff effect" => [
            inc("DebuffEffect", c.num(1)).with_tag(ModTag::skill_name(&["Burning Arrow"])),
        ],
        "double strike has a (%d+)%% chance to deal double damage to bleeding enemies" => [
            base("DoubleDamageChance", c.num(1))
                .with_tag(enemy_condition("Bleeding"))
                .with_tag(ModTag::skill_name(&["Double Strike"])),
        ],
        "frost bomb has (%d+)%% increased debuff duration" => [
            inc("SecondaryDuration", c.num(1)).with_tag(ModTag::skill_name(&["Frost Bomb"])),
        ],
        "incinerate has %+(%d+) to maximum stages" => [
            base("Multiplier:IncinerateMaxStages", c.num(1))
                .with_tag(ModTag::skill_name(&["Incinerate"])),
        ],
        "perforate creates %+(%d+) spikes?" => [base("Multiplier:PerforateMaxSpikes", c.num(1))],
        "scourge arrow has (%d+)%% chance to poison per stage" => [
            base("PoisonChance", c.num(1))
                .with_tag(ModTag::skill_name(&["Scourge Arrow"]))
                .with_tag(multiplier("ScourgeArrowStage")),
        ],
        "winter orb has %+(%d+) maximum stages" => [
            base("Multiplier:WinterOrbMaxStages", c.num(1)),
        ],
        "summoned holy relics have (%d+)%% increased buff effect" => [
            inc("BuffEffect", c.num(1)).with_tag(ModTag::skill_name(&["Summon Holy Relic"])),
        ],
        "%+(%d) to maximum virulence" => [base("Multiplier:VirulenceStacksMax", c.num(1))],
        "winter orb has (%d+)%% increased area of effect per stage" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(ModTag::skill_name(&["Winter Orb"]))
                .with_tag(multiplier("WinterOrbStage")),
        ],
        "wintertide brand has %+(%d+) to maximum stages" => [
            base("Multiplier:WintertideBrandMaxStages", c.num(1))
                .with_tag(ModTag::skill_name(&["Wintertide Brand"])),
        ],
        "wave of conviction's exposure applies (%-%d+)%% elemental resistance" => [
            list("ExtraSkillStat", entry(&[("key", "purge_expose_resist_%_matching_highest_element_damage".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Wave of Conviction"])),
        ],
        "wave of conviction's exposure applies an extra (%-%d+)%% to elemental resistance" => [
            list("ExtraSkillStat", entry(&[("key", "purge_expose_resist_%_matching_highest_element_damage".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Wave of Conviction"])),
        ],
        "arcane cloak spends an additional (%d+)%% of current mana" => [
            list("ExtraSkillStat", entry(&[("key", "arcane_cloak_consume_%_of_mana".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Arcane Cloak"])),
        ],
        "arcane cloak grants life regeneration equal to (%d+)%% of mana spent per second" => [
            skill_mod(base("LifeRegen", c.num(1) / 100.0).with_tag(multiplier("ArcaneCloakConsumedMana")).with_tag(global_effect("Buff", "")))
                .with_tag(ModTag::skill_name(&["Arcane Cloak"])),
        ],
        "caustic arrow has (%d+)%% chance to inflict withered on hit for (%d+) seconds base duration" => [
            skill_mod(flag("Condition:CanWither"))
                .with_tag(ModTag::skill_name(&["Caustic Arrow"])),
        ],
        "venom gyre has a (%d+)%% chance to inflict withered for (%d+) seconds on hit" => [
            skill_mod(flag("Condition:CanWither")).with_tag(ModTag::skill_name(&["Venom Gyre"])),
        ],
        "sigil of power's buff also grants (%d+)%% increased critical hit chance per stage" => [
            inc("CritChance", c.num(1))
                .with_tag(multiplier("SigilOfPowerStage").limit(4.0))
                .with_tag(global_effect("Buff", "Sigil of Power")),
        ],
        "cobra lash chains (%d+) additional times" => [
            skill_mod(base("ChainCountMax", c.num(1)))
                .with_tag(ModTag::skill_name(&["Cobra Lash"])),
        ],
        "general's cry has ([%+%-]%d) to maximum number of mirage warriors" => [
            base("GeneralsCryDoubleMaxCount", c.num(1)),
        ],
        "([%+%-]%d) to maximum blade flurry stages" => [
            base("Multiplier:BladeFlurryMaxStages", c.num(1)),
            base("Multiplier:BladeFlurryofIncisionMaxStages", c.num(1)),
        ],
        "steelskin buff can take (%d+)%% increased amount of damage" => [
            list("ExtraSkillStat", entry(&[("key", "steelskin_damage_limit_+%".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Steelskin"])),
        ],
        "hydrosphere has (%d+)%% increased pulse frequency" => [
            inc("HydroSphereFrequency", c.num(1)),
        ],
        "void sphere has (%d+)%% increased pulse frequency" => [
            inc("VoidSphereFrequency", c.num(1)),
        ],
        "shield crush central wave has (%d+)%% more area of effect" => [
            more("AreaOfEffect", c.num(1))
                .with_tag(ModTag::skill_name(&["Shield Crush"]))
                .with_tag(skill_parts(&[2])),
        ],
        "storm rain has (%d+)%% increased beam frequency" => [
            inc("StormRainBeamFrequency", c.num(1)),
        ],
        "voltaxic burst deals (%d+)%% increased damage per ([%d%.]+) seconds of duration" => [
            inc("VoltaxicDurationIncDamage", c.num(1)),
        ],
        "earthquake deals (%d+)%% increased damage per ([%d%.]+) seconds duration" => [
            inc("EarthquakeDurationIncDamage", c.num(1)),
        ],
        "consecrated ground from holy flame totem applies (%d+)%% increased damage taken to enemies" => [
            enemy(inc("DamageTakenConsecratedGround", c.num(1)).with_tag(condition("OnConsecratedGround"))),
        ],
        "consecrated ground from purifying flame applies (%d+)%% increased damage taken to enemies" => [
            list("ExtraSkillStat", entry(&[("key", "consecrated_ground_enemy_damage_taken_+%".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Purifying Flame"])),
        ],
        "enemies drenched by hydrosphere have cold and lightning exposure, applying (%-%d+)%% to resistances" => [
            list("ExtraSkillStat", entry(&[("key", "water_sphere_cold_lightning_exposure_%".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Hydrosphere"])),
        ],
        "frost shield has %+(%d+) to maximum life per stage" => [
            list("ExtraSkillStat", entry(&[("key", "frost_globe_health_per_stage".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Frost Shield"])),
        ],
        "flame wall grants (%d+) to (%d+) added fire damage to projectiles" => [
            list("ExtraSkillStat", entry(&[("key", "flame_wall_minimum_added_fire_damage".into()), ("value", c.text(1).into())]))
                .with_tag(ModTag::skill_name(&["Flame Wall"])),
            list("ExtraSkillStat", entry(&[("key", "flame_wall_maximum_added_fire_damage".into()), ("value", c.text(2).into())]))
                .with_tag(ModTag::skill_name(&["Flame Wall"])),
        ],
        "plague bearer buff grants %+(%d+)%% to poison damage over time multiplier while infecting" => [
            list("ExtraSkillStat", entry(&[("key", "corrosive_shroud_poison_dot_multiplier_+_while_aura_active".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Plague Bearer"])),
        ],
        "(%d+)%% increased lightning trap lightning ailment effect" => [
            list("ExtraSkillStat", entry(&[("key", "shock_effect_+%".into()), ("value", c.num(1).into())]))
                .with_tag(ModTag::skill_name(&["Lightning Trap"])),
        ],
        "wild strike's beam chains an additional (%d+) times" => [
            skill_mod(base("ChainCountMax", c.num(1)))
                .with_tag(ModTag::skill_name(&["Wild Strike"]))
                .with_tag(skill_parts(&[4])),
        ],
        "energy blades have (%d+)%% increased attack speed" => [
            inc("EnergyBladeAttackSpeed", c.num(1)),
        ],
        "ensnaring arrow has (%d+)%% increased debuff effect" => [
            inc("DebuffEffect", c.num(1)).with_tag(ModTag::skill_name(&["Ensnaring Arrow"])),
        ],
        "unearth spawns corpses with ([%+%-]%d) level" => [
            base("CorpseLevel", c.num(1)).with_tag(ModTag::skill_name(&["Unearth"])),
        ],
        "seismic trap releases an additional wave" => [
            base("MaximumWaves", 1.0).with_tag(ModTag::skill_name(&["Seismic Trap"])),
        ],
        "lightning spire trap strikes an additional area" => [
            base("MaximumWaves", 1.0).with_tag(ModTag::skill_name(&["Lightning Spire Trap"])),
        ],
        "explosive trap causes (%d+) additional smaller explosions" => [
            base("SmallExplosions", c.num(1))
                .with_tag(ModTag::skill_name(&["Explosive Trap", "Explosive Trap of Swells"])),
        ],
        "frozen sweep deals (%d+)%% increased damage" => [
            inc("Damage", c.num(1)).with_tag(ModTag::skill_name(&["Frozen Sweep"])),
        ],
        "(%d+)%% increased attack speed with snipe" => [
            inc("Speed", c.num(1))
                .with_flags(ModFlags::ATTACK)
                .with_tag(ModTag::skill_name(&["Snipe"])),
        ],
        "%+(%d+) to maximum snipe stages" => [
            base("Multiplier:SnipeStagesMax", c.num(1))
                .with_tag(global_effect("Buff", ""))
                .with_tag(ModTag::Unscalable),
        ],
        "chain hook has %+([%d%.]+) metres? to radius per (%d+) rage" => [
            base("AreaOfEffect", c.num(1) * 10.0)
                .with_tag(per_stat("Rage").div(c.num(2)))
                .with_tag(ModTag::skill_name(&["Chain Hook"])),
        ],
        "%+([%d%.]+) metres? to discharge radius" => [
            base("AreaOfEffect", c.num(1) * 10.0).with_tag(ModTag::skill_name(&["Discharge"])),
        ],
        "increases and reductions to life regeneration rate also apply to mana regeneration rate" => [
            flag("LifeRegenAppliesToManaRegen"),
        ],
        "increases and reductions to movement speed also apply to energy shield recharge rate" => [
            flag("MovementSpeedAppliesToEnergyShieldRecharge"),
        ],
        "quality does not increase physical damage" => [base("AlternateQualityWeapon", 1.0)],
        "(%d+)%% increased critical hit chance per 4%% quality" => [
            inc("AlternateQualityLocalCritChancePer4Quality", c.num(1)),
        ],
        "grants (%d+)%% increased accuracy per (%d+)%% quality" => [
            inc("Accuracy", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "(%d+)%% increased attack speed per 8%% quality" => [
            inc("AlternateQualityLocalAttackSpeedPer8Quality", c.num(1)),
        ],
        "%+(%d+) weapon range per 10%% quality" => [
            base("AlternateQualityLocalWeaponRangePer10Quality", c.num(1)),
        ],
        "%+([%d%.]+) metres? to weapon range per 10%% quality" => [
            base("AlternateQualityLocalWeaponRangePer10Quality", c.num(1) * 10.0),
        ],
        "grants (%d+)%% increased elemental damage per (%d+)%% quality" => [
            inc("ElementalDamage", c.num(1))
                .with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants (%d+)%% increased area of effect per (%d+)%% quality" => [
            inc("AreaOfEffect", c.num(1))
                .with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "quality does not increase defences" => [base("AlternateQualityArmour", 1.0)],
        "grants %+(%d+) to maximum life per (%d+)%% quality" => [
            base("Life", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+) to maximum mana per (%d+)%% quality" => [
            base("Mana", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+) to strength per (%d+)%% quality" => [
            base("Str", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+) to dexterity per (%d+)%% quality" => [
            base("Dex", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+) to intelligence per (%d+)%% quality" => [
            base("Int", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+)%% to fire resistance per (%d+)%% quality" => [
            base("FireResist", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+)%% to cold resistance per (%d+)%% quality" => [
            base("ColdResist", c.num(1)).with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "grants %+(%d+)%% to lightning resistance per (%d+)%% quality" => [
            base("LightningResist", c.num(1))
                .with_tag(multiplier("QualityOn{SlotName}").div(c.num(2))),
        ],
        "%+(%d+)%% to quality" => [base("Quality", c.num(1))],
        "infernal blow debuff deals an additional (%d+)%% of damage per charge" => [
            base("DebuffEffect", c.num(1)).with_tag(ModTag::skill_name(&["Infernal Blow"])),
        ],
    }
}
