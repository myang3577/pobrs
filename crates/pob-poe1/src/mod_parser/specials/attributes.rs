//! Whole-line specials for attribute bonuses, Intensity limits, support effects, Malediction,
//! damage taken as another type, and enemy debuffs from ailments (`ModParser.lua:3806, 4430-4436`).

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType, MultiplierTag, PerStatTag};

use super::super::extra::title;
use super::super::pipeline::wrap_aura_mod;
use super::super::scan::Captures;
use super::super::special::num;
use super::super::tables::damage_type;

type Build = fn(&Captures) -> Vec<Mod>;

fn intensity_limit(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "Multiplier:IntensityLimit",
        ModType::Base,
        num(c),
    )]
}

fn nightblade_elusive_effect(c: &Captures) -> Vec<Mod> {
    vec![Mod::number(
        "NightbladeSupportedElusiveEffect",
        ModType::Inc,
        num(c),
    )]
}

/// Gives enemies Malediction when `condition` holds on them (`EnemyModifier` of `HasMalediction`).
fn malediction(condition: Option<&str>) -> Vec<Mod> {
    let mut inner = Mod::flag("HasMalediction");
    if let Some(var) = condition {
        inner = inner.with_tag(ModTag::condition(var));
    }
    vec![wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())]
}

fn enemy_condition(var: &str) -> ModTag {
    ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some(var.to_owned()),
        neg: false,
    }
}

/// Each active mine applies increased damage taken or reduced damage dealt to nearby enemies
/// (`ModParser.lua:4481-4482`, plus 3.30 `within # metres` wording).
fn mine_nearby_enemy_mod(c: &Captures, stat: &str, sign: f64, limit_idx: usize) -> Vec<Mod> {
    let per_mine = num(c);
    let cap = c.nums.get(limit_idx).copied().unwrap_or(0.0);
    let tag = ModTag::Multiplier(MultiplierTag {
        var: "ActiveMineCount".to_owned(),
        limit: (per_mine > 0.0).then_some(cap / per_mine),
        ..MultiplierTag::default()
    });
    let inner = Mod::number(stat, ModType::Inc, sign * per_mine).with_tag(tag);
    vec![wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())]
}

/// Enemies that you ignite take increased damage (`EnemyModifier` of `DamageTaken`).
fn ignited_enemies_take_damage(c: &Captures) -> Vec<Mod> {
    let inner = Mod::number("DamageTaken", ModType::Inc, num(c));
    vec![wrap_aura_mod(
        inner,
        "EnemyModifier",
        false,
        vec![enemy_condition("Ignited")],
    )]
}

/// The enemy evaluates `condition` itself, so skill-applied ailments also enable the conversion.
fn enemy_physical_conversion(c: &Captures, damage_type: &str, condition: &str) -> Vec<Mod> {
    let inner = Mod::number(
        &format!("PhysicalDamageConvertTo{damage_type}"),
        ModType::Base,
        num(c),
    )
    .with_tag(ModTag::condition(condition));
    vec![wrap_aura_mod(inner, "EnemyModifier", false, Vec::new())]
}

/// Covers enemies in ash or frost (`CoveredInAshEffect`, `CoveredInFrostEffect`). The effect is a
/// fixed 20 and ignores the duration of the line.
fn covered_in(effect: &str, tags: Vec<ModTag>) -> Vec<Mod> {
    let mut m = Mod::number(effect, ModType::Base, 20.0);
    m.tags = tags;
    vec![m]
}

/// `#% of <type> and <type> damage from hits taken as <type> damage` (`ModParser.lua:5487`).
fn two_types_from_hits_taken_as(c: &Captures) -> Vec<Mod> {
    let (Some(to), Some(sources)) = (c.texts.get(2), c.texts.get(..2)) else {
        return Vec::new();
    };
    let name = |from: &String| format!("{}DamageFromHitsTakenAs{}", title(from), title(to));
    sources
        .iter()
        .map(|from| Mod::number(&name(from), ModType::Base, num(c)))
        .collect()
}

pub(in crate::mod_parser) static ATTRIBUTE_SPECIALS: &[(&str, Build)] = &[
    ("channelling skills deal #% increased damage", |c| {
        vec![
            Mod::number("Damage", ModType::Inc, num(c)).with_tag(ModTag::SkillType {
                skill_type: super::super::spec::skill_type::CHANNEL,
                neg: false,
            }),
        ]
    }),
    ("nearby enemies have @ resistance equal to yours", |c| {
        c.texts
            .first()
            .and_then(|kind| damage_type(kind))
            .map_or_default(|kind| vec![Mod::flag(&format!("Enemy{kind}ResistEqualToYours"))])
    }),
    ("elemental resistances cannot be penetrated", |_| {
        ["Fire", "Cold", "Lightning"]
            .map(|kind| Mod::flag(&format!("EnemyCannotPen{kind}Resistance")))
            .to_vec()
    }),
    ("@ resistance cannot be penetrated", |c| {
        c.texts.first().map_or_default(|res| {
            vec![Mod::flag(&format!(
                "EnemyCannotPen{}Resistance",
                title(res)
            ))]
        })
    }),
    (
        "#% increased elemental damage per #% missing fire, cold, or lightning resistance, up to a maximum of #%",
        |c| {
            let [damage, div, limit] = c.nums.as_slice() else {
                return Vec::new();
            };
            // Replica Nebulis sceptres share one cap (`ModParser.lua:1544`).
            vec![
                Mod::number("ElementalDamage", ModType::Inc, *damage)
                    .with_tag(ModTag::PerStat(PerStatTag {
                        stat_list: [
                            "MissingFireResist",
                            "MissingColdResist",
                            "MissingLightningResist",
                        ]
                        .map(str::to_owned)
                        .to_vec(),
                        div: Some(*div),
                        ..PerStatTag::default()
                    }))
                    .with_tag(ModTag::GlobalLimit {
                        limit: *limit,
                        key: "ReplicaNebulisCold".to_owned(),
                    }),
            ]
        },
    ),
    ("transfiguration of body", |_| {
        vec![Mod::flag("TransfigurationOfBody")]
    }),
    ("transfiguration of mind", |_| {
        vec![Mod::flag("TransfigurationOfMind")]
    }),
    ("transfiguration of soul", |_| {
        vec![Mod::flag("TransfigurationOfSoul")]
    }),
    ("all elemental damage converted to chaos damage", |_| {
        ["Fire", "Cold", "Lightning"]
            .map(|kind| Mod::number(&format!("{kind}DamageConvertToChaos"), ModType::Base, 100.0))
            .to_vec()
    }),
    ("nearby enemies' chaos resistance is #", |c| {
        let resistance = Mod::number("ChaosResist", ModType::Override, num(c));
        vec![wrap_aura_mod(
            resistance,
            "EnemyModifier",
            false,
            Vec::new(),
        )]
    }),
    ("attacks have #% arcane might", |c| {
        vec![
            Mod::flag("SpellDamageAppliesToAttacks"),
            Mod::number("ImprovedSpellDamageAppliesToAttacks", ModType::Max, num(c)),
        ]
    }),
    (
        "warcries grant # rage per # power if you have less than # rage",
        |_| vec![Mod::flag("Condition:CanGainRage")],
    ),
    (
        "arcane surge also grants #% more spell damage to you",
        |c| vec![Mod::number("ArcaneSurgeDamage", ModType::Max, num(c))],
    ),
    (
        "hits have #% chance to treat enemy monster elemental resistance values as inverted",
        |c| {
            vec![Mod::number(
                "HitsInvertEleResChance",
                ModType::Base,
                num(c) / 100.0,
            )]
        },
    ),
    (
        "hits have #% chance to ignore enemy physical damage reduction",
        |c| {
            vec![Mod::number(
                "ChanceToIgnoreEnemyPhysicalDamageReduction",
                ModType::Base,
                num(c),
            )]
        },
    ),
    ("hits ignore enemy physical damage reduction", |_| {
        vec![Mod::flag("IgnoreEnemyPhysicalDamageReduction")]
    }),
    ("cannot take reflected physical damage", |_| {
        cannot_take_reflected("PhysicalReflectedDamageTaken")
    }),
    ("cannot take reflected elemental damage", |_| {
        cannot_take_reflected("ElementalReflectedDamageTaken")
    }),
    (
        "your hits treat cold resistance as #% higher than actual value",
        |c| {
            vec![
                Mod::number("ColdPenetration", ModType::Base, -num(c))
                    .with_keyword_flags(KeywordFlags::HIT),
            ]
        },
    ),
    (
        "each totem applies #% increased damage taken to enemies within # metres",
        |c| {
            let mod_ = Mod::number("DamageTaken", ModType::Inc, num(c))
                .with_tag(ModTag::multiplier("TotemsSummoned"));
            vec![wrap_aura_mod(mod_, "EnemyModifier", false, Vec::new())]
        },
    ),
    (
        "you and your totems regenerate #% of life per second for each summoned totem",
        |c| {
            let regen = Mod::number("LifeRegenPercent", ModType::Base, num(c)).with_tag(
                ModTag::PerStat(PerStatTag {
                    stat: "TotemsSummoned".to_owned(),
                    ..PerStatTag::default()
                }),
            );
            let totem = regen.clone().with_keyword_flags(KeywordFlags::TOTEM);
            vec![regen, totem]
        },
    ),
    ("warcries have infinite power", |_| {
        vec![Mod::flag("WarcryInfinitePower")]
    }),
    (
        "enemies ignited by you have #% of physical damage they deal converted to fire",
        |c| enemy_physical_conversion(c, "Fire", "Ignited"),
    ),
    (
        "enemies shocked by you have #% of physical damage they deal converted to lightning",
        |c| enemy_physical_conversion(c, "Lightning", "Shocked"),
    ),
    ("gain no inherent bonuses from attributes", |_| {
        vec![Mod::flag("NoAttributeBonuses")]
    }),
    ("gain no inherent bonuses from strength", |_| {
        vec![Mod::flag("NoStrengthAttributeBonuses")]
    }),
    ("gain no inherent bonuses from dexterity", |_| {
        vec![Mod::flag("NoDexterityAttributeBonuses")]
    }),
    ("gain no inherent bonuses from intelligence", |_| {
        vec![Mod::flag("NoIntelligenceAttributeBonuses")]
    }),
    (
        "skills supported by intensify have +# to maximum intensity",
        intensity_limit,
    ),
    (
        "skills supported by nightblade have #% increased effect of elusive",
        nightblade_elusive_effect,
    ),
    ("nearby enemies have malediction", |_| malediction(None)),
    ("enemies blinded by you have malediction", |_| {
        malediction(Some("Blinded"))
    }),
    (
        "enemies ignited by you during effect have malediction",
        |_| malediction(Some("Ignited")),
    ),
    (
        "enemies ignited by you during effect take #% increased damage",
        ignited_enemies_take_damage,
    ),
    (
        "enemies ignited by you during flask effect take #% increased damage",
        ignited_enemies_take_damage,
    ),
    (
        "left ring slot: cover enemies in ash for # seconds when you ignite them",
        |_| {
            covered_in(
                "CoveredInAshEffect",
                vec![ModTag::SlotNumber { num: 1 }, enemy_condition("Ignited")],
            )
        },
    ),
    (
        "right ring slot: cover enemies in frost for # seconds when you freeze them",
        |_| {
            covered_in(
                "CoveredInFrostEffect",
                vec![ModTag::SlotNumber { num: 2 }, enemy_condition("Frozen")],
            )
        },
    ),
    (
        "cover enemies in ash for # seconds when you ignite them",
        |_| covered_in("CoveredInAshEffect", vec![enemy_condition("Ignited")]),
    ),
    (
        "cover enemies in frost for # seconds when you freeze them",
        |_| covered_in("CoveredInFrostEffect", vec![enemy_condition("Frozen")]),
    ),
    ("nearby enemies are covered in ash", |_| {
        covered_in("CoveredInAshEffect", Vec::new())
    }),
    ("your warcries cover enemies in ash for # seconds", |_| {
        covered_in(
            "CoveredInAshEffect",
            vec![ModTag::condition("UsedWarcryRecently")],
        )
    }),
    (
        "#% of @ and @ damage from hits taken as @ damage",
        two_types_from_hits_taken_as,
    ),
    (
        "profane ground you create inflicts malediction on enemies",
        |_| malediction(Some("OnProfaneGround")),
    ),
    (
        "spells which can gain intensity have +# to maximum intensity",
        intensity_limit,
    ),
    (
        "each mine applies #% increased damage taken to enemies near it, up to #%",
        |c| mine_nearby_enemy_mod(c, "DamageTaken", 1.0, 1),
    ),
    (
        "each mine applies #% increased damage taken to enemies within # metres, up to #%",
        |c| mine_nearby_enemy_mod(c, "DamageTaken", 1.0, 2),
    ),
    (
        "each mine applies #% reduced damage dealt to enemies near it, up to #%",
        |c| mine_nearby_enemy_mod(c, "Damage", -1.0, 1),
    ),
    (
        "each mine applies #% reduced damage dealt to enemies within # metres, up to #%",
        |c| mine_nearby_enemy_mod(c, "Damage", -1.0, 2),
    ),
    ("strength provides no bonus to maximum life", |_| {
        vec![Mod::flag("NoStrBonusToLife")]
    }),
];

/// `MORE -100` reflected damage taken as an unscalable global effect (`ModParser.lua:2720,3060`).
fn cannot_take_reflected(name: &str) -> Vec<Mod> {
    vec![
        Mod::number(name, ModType::More, -100.0)
            .with_tag(ModTag::GlobalEffect {
                effect_type: "Global".to_owned(),
                effect_name: String::new(),
            })
            .with_tag(ModTag::Unscalable),
    ]
}
