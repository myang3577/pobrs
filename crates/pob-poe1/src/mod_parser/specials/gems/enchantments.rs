//! Enchantments of single skills.

use pob_core::mod_db::{ModFlags as MF, ModValue};

use crate::mod_parser::modifier::{ModFields, base, enemy, flag, inc, more, skill_data, skill_mod};
use crate::mod_parser::specials::Special;
use crate::mod_parser::specials::effects::skill_stat;
use crate::mod_parser::tag::{
    TagFields, buff_unscalable, cond, enemy_cond, global_effect, mult, per_stat, skill,
    skill_exact, skill_parts, skills, skills_exact, slot_number,
};

pub(super) static ENCHANTMENTS: &[Special] = &[
    // Skill-specific enchantment modifiers
    ("(%d+)%% increased decoy totem life", |c| {
        vec![inc("TotemLife", c.num(1)).tag(skill_exact("Decoy Totem"))]
    }),
    (
        "(%d+)%% increased ice spear critical strike chance in second form",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag(skill("Ice Spear"))
                    .tag(skill_parts(&[2, 4])),
            ]
        },
    ),
    ("shock nova ring deals (%d+)%% increased damage", |c| {
        vec![
            inc("Damage", c.num(1))
                .tag(skill("Shock Nova"))
                .tag(skill_parts(&[1])),
        ]
    }),
    (
        "enemies affected by bear trap take (%d+)%% increased damage from trap or mine hits",
        |c| {
            vec![
                skill_mod(enemy(
                    inc("TrapMineDamageTaken", c.num(1)).tag(global_effect("Debuff", "")),
                ))
                .tag(skill("Bear Trap")),
            ]
        },
    ),
    (
        "blade vortex has %+(%d+)%% to critical strike multiplier for each blade",
        |c| {
            vec![
                base("CritMultiplier", c.num(1))
                    .tag(mult("BladeVortexBlade"))
                    .tag(skill("Blade Vortex")),
            ]
        },
    ),
    ("burning arrow has (%d+)%% increased debuff effect", |c| {
        vec![inc("DebuffEffect", c.num(1)).tag(skill_exact("Burning Arrow"))]
    }),
    (
        "double strike has a (%d+)%% chance to deal double damage to bleeding enemies",
        |c| {
            vec![
                base("DoubleDamageChance", c.num(1))
                    .tag(enemy_cond("Bleeding"))
                    .tag(skill("Double Strike")),
            ]
        },
    ),
    ("frost bomb has (%d+)%% increased debuff duration", |c| {
        vec![inc("SecondaryDuration", c.num(1)).tag(skill_exact("Frost Bomb"))]
    }),
    ("incinerate has %+(%d+) to maximum stages", |c| {
        vec![base("Multiplier:IncinerateMaxStages", c.num(1)).tag(skill_exact("Incinerate"))]
    }),
    ("perforate creates %+(%d+) spikes?", |c| {
        vec![base("Multiplier:PerforateMaxSpikes", c.num(1))]
    }),
    (
        "scourge arrow has (%d+)%% chance to poison per stage",
        |c| {
            vec![
                base("PoisonChance", c.num(1))
                    .tag(skill("Scourge Arrow"))
                    .tag(mult("ScourgeArrowStage")),
            ]
        },
    ),
    ("winter orb has %+(%d+) maximum stages", |c| {
        vec![base("Multiplier:WinterOrbMaxStages", c.num(1))]
    }),
    (
        "summoned holy relics have (%d+)%% increased buff effect",
        |c| vec![inc("BuffEffect", c.num(1)).tag(skill("Summon Holy Relic"))],
    ),
    ("%+(%d+) to maximum virulence", |c| {
        vec![base("Multiplier:VirulenceStacksMax", c.num(1))]
    }),
    (
        "winter orb has (%d+)%% increased area of effect per stage",
        |c| {
            vec![
                inc("AreaOfEffect", c.num(1))
                    .tag(skill_exact("Winter Orb"))
                    .tag(mult("WinterOrbStage")),
            ]
        },
    ),
    ("wintertide brand has %+(%d+) to maximum stages", |c| {
        vec![
            base("Multiplier:WintertideBrandMaxStages", c.num(1))
                .tag(skill_exact("Wintertide Brand")),
        ]
    }),
    (
        "wave of conviction's exposure applies (%-%d+)%% elemental resistance",
        |c| {
            vec![
                skill_stat(
                    "purge_expose_resist_%_matching_highest_element_damage",
                    c.num(1),
                )
                .tag(skill_exact("Wave of Conviction")),
            ]
        },
    ),
    (
        "wave of conviction's exposure applies an extra (%-%d+)%% to elemental resistance",
        |c| {
            vec![
                skill_stat(
                    "purge_expose_resist_%_matching_highest_element_damage",
                    c.num(1),
                )
                .tag(skill_exact("Wave of Conviction")),
            ]
        },
    ),
    (
        "arcane cloak spends an additional (%d+)%% of current mana",
        |c| {
            vec![
                skill_stat("arcane_cloak_consume_%_of_mana", c.num(1))
                    .tag(skill_exact("Arcane Cloak")),
            ]
        },
    ),
    (
        "arcane cloak grants life regeneration equal to (%d+)%% of mana spent per second",
        |c| {
            vec![
                skill_mod(
                    base("LifeRegen", c.num(1) / 100.0)
                        .tag(mult("ArcaneCloakConsumedMana"))
                        .tag(global_effect("Buff", "")),
                )
                .tag(skill_exact("Arcane Cloak")),
            ]
        },
    ),
    (
        "caustic arrow has (%d+)%% chance to inflict withered on hit for (%d+) seconds base duration",
        |_| vec![skill_mod(flag("Condition:CanWither")).tag(skill("Caustic Arrow"))],
    ),
    (
        "venom gyre has a (%d+)%% chance to inflict withered for (%d+) seconds on hit",
        |_| vec![skill_mod(flag("Condition:CanWither")).tag(skill_exact("Venom Gyre"))],
    ),
    (
        "sigil of power's buff also grants (%d+)%% increased critical strike chance per stage",
        |c| {
            vec![
                inc("CritChance", c.num(1))
                    .tag(mult("SigilOfPowerStage").limit(4.0))
                    .tag(global_effect("Buff", "Sigil of Power")),
            ]
        },
    ),
    ("cobra lash chains (%d+) additional times", |c| {
        vec![skill_mod(base("ChainCountMax", c.num(1))).tag(skill_exact("Cobra Lash"))]
    }),
    (
        "general's cry has ([%+%-]%d) to maximum number of mirage warriors",
        |c| vec![base("GeneralsCryDoubleMaxCount", c.num(1))],
    ),
    ("([%+%-]%d) to maximum blade flurry stages", |c| {
        vec![
            base("Multiplier:BladeFlurryMaxStages", c.num(1)),
            base("Multiplier:BladeFlurryofIncisionMaxStages", c.num(1)),
        ]
    }),
    (
        "steelskin buff can take (%d+)%% increased amount of damage",
        |c| vec![skill_stat("steelskin_damage_limit_+%", c.num(1)).tag(skill_exact("Steelskin"))],
    ),
    ("hydrosphere has (%d+)%% increased pulse frequency", |c| {
        vec![inc("HydroSphereFrequency", c.num(1))]
    }),
    ("void sphere has (%d+)%% increased pulse frequency", |c| {
        vec![inc("VoidSphereFrequency", c.num(1))]
    }),
    (
        "shield crush central wave has (%d+)%% more area of effect",
        |c| {
            vec![
                more("AreaOfEffect", c.num(1))
                    .tag(skill("Shield Crush"))
                    .tag(skill_parts(&[2])),
            ]
        },
    ),
    ("storm rain has (%d+)%% increased beam frequency", |c| {
        vec![inc("StormRainBeamFrequency", c.num(1))]
    }),
    (
        "voltaxic burst deals (%d+)%% increased damage per ([%d%.]+) seconds of duration",
        |c| vec![inc("VoltaxicDurationIncDamage", c.num(1))],
    ),
    (
        "earthquake deals (%d+)%% increased damage per ([%d%.]+) seconds duration",
        |c| vec![inc("EarthquakeDurationIncDamage", c.num(1))],
    ),
    (
        "consecrated ground from holy flame totem applies (%d+)%% increased damage taken to enemies",
        |c| {
            vec![enemy(
                inc("DamageTakenConsecratedGround", c.num(1)).tag(cond("OnConsecratedGround")),
            )]
        },
    ),
    (
        "consecrated ground from purifying flame applies (%d+)%% increased damage taken to enemies",
        |c| {
            vec![
                skill_stat("consecrated_ground_enemy_damage_taken_+%", c.num(1))
                    .tag(skill("Purifying Flame")),
            ]
        },
    ),
    (
        "enemies drenched by hydrosphere have cold and lightning exposure, applying (%-%d+)%% to resistances",
        |c| {
            vec![
                skill_stat("water_sphere_cold_lightning_exposure_%", c.num(1))
                    .tag(skill_exact("Hydrosphere")),
            ]
        },
    ),
    ("frost shield has %+(%d+) to maximum life per stage", |c| {
        vec![skill_stat("frost_globe_health_per_stage", c.num(1)).tag(skill_exact("Frost Shield"))]
    }),
    (
        "flame wall grants (%d+) to (%d+) added fire damage to projectiles",
        |c| {
            vec![
                skill_stat("flame_wall_minimum_added_fire_damage", c.num(1))
                    .tag(skill_exact("Flame Wall")),
                skill_stat("flame_wall_maximum_added_fire_damage", c.num(2))
                    .tag(skill_exact("Flame Wall")),
            ]
        },
    ),
    (
        "plague bearer buff grants %+(%d+)%% to poison damage over time multiplier while infecting",
        |c| {
            vec![
                skill_stat(
                    "corrosive_shroud_poison_dot_multiplier_+_while_aura_active",
                    c.num(1),
                )
                .tag(skill_exact("Plague Bearer")),
            ]
        },
    ),
    (
        "(%d+)%% increased lightning trap lightning ailment effect",
        |c| vec![skill_stat("shock_effect_+%", c.num(1)).tag(skill("Lightning Trap"))],
    ),
    ("wild strike's beam chains an additional (%d+) times", |c| {
        vec![
            skill_mod(base("ChainCountMax", c.num(1)))
                .tag(skill("Wild Strike"))
                .tag(skill_parts(&[4])),
        ]
    }),
    ("energy blades have (%d+)%% increased attack speed", |c| {
        vec![inc("EnergyBladeAttackSpeed", c.num(1))]
    }),
    ("ensnaring arrow has (%d+)%% increased debuff effect", |c| {
        vec![inc("DebuffEffect", c.num(1)).tag(skill_exact("Ensnaring Arrow"))]
    }),
    ("unearth spawns corpses with ([%+%-]%d) level", |c| {
        vec![base("CorpseLevel", c.num(1)).tag(skill_exact("Unearth"))]
    }),
    ("seismic trap releases an additional wave", |_| {
        vec![base("MaximumWaves", 1.0).tag(skill("Seismic Trap"))]
    }),
    ("lightning spire trap strikes an additional area", |_| {
        vec![base("MaximumWaves", 1.0).tag(skill("Lightning Spire Trap"))]
    }),
    (
        "explosive trap causes (%d+) additional smaller explosions",
        |c| {
            vec![base("SmallExplosions", c.num(1)).tag(skills_exact(&[
                "Explosive Trap",
                "Explosive Trap of Swells",
            ]))]
        },
    ),
    ("frozen sweep deals (%d+)%% increased damage", |c| {
        vec![inc("Damage", c.num(1)).tag(skill("Frozen Sweep"))]
    }),
    ("(%d+)%% increased attack speed with snipe", |c| {
        vec![
            inc("Speed", c.num(1))
                .flags(MF::ATTACK)
                .tag(skill_exact("Snipe")),
        ]
    }),
    ("%+(%d+) to maximum snipe stages", |c| {
        vec![base("Multiplier:SnipeStagesMax", c.num(1)).tag(buff_unscalable())]
    }),
    (
        "chain hook has %+([%d%.]+) metres? to radius per (%d+) rage",
        |c| {
            vec![
                base("AreaOfEffect", c.num(1) * 10.0)
                    .tag(per_stat("Rage").div(c.num(2)))
                    .tag(skill("Chain Hook")),
            ]
        },
    ),
    ("%+([%d%.]+) metres? to discharge radius", |c| {
        vec![base("AreaOfEffect", c.num(1) * 10.0).tag(skill("Discharge"))]
    }),
    (
        "right ring slot: shockwave has %+(%d+) to cooldown uses?",
        |c| {
            vec![
                base("AdditionalCooldownUses", c.num(1))
                    .tag(skill_exact("Shockwave"))
                    .tag(slot_number(2)),
            ]
        },
    ),
    ("flameblast starts with (%d+) additional stages", |c| {
        vec![base("Multiplier:FlameblastMinimumStage", c.num(1)).tag(buff_unscalable())]
    }),
    ("incinerate starts with (%d+) additional stages", |c| {
        vec![base("Multiplier:IncinerateMinimumStage", c.num(1)).tag(buff_unscalable())]
    }),
    (
        "%+([%d%.]+) seconds to flameblast and incinerate cooldown",
        |c| {
            vec![
                skill_mod(skill_data("cooldown", ModValue::Number(0.0)))
                    .tag(skills(&["Incinerate", "Flameblast"])),
                base("CooldownRecovery", c.num(1)).tag(skills(&["Incinerate", "Flameblast"])),
            ]
        },
    ),
];
