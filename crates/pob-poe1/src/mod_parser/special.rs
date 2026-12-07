//! Whole-line special modifiers, including keystone stat lines (`specialModList`).

use std::sync::LazyLock;

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType};

use super::extra::EXTRA;
use super::real_mods::REAL_SPECIALS;
use super::scan::TemplateIndex;
use super::scan::{Captures, match_template};
use super::spec::skill_type;
use super::specials::SPECIAL_TABLES;
use super::tables::{DAMAGE_TYPES, damage_type};

pub(super) type Build = fn(&Captures) -> Vec<Mod>;

fn flags(names: &[&str]) -> Vec<Mod> {
    names.iter().map(|n| Mod::flag(n)).collect()
}

pub(super) fn num(caps: &Captures) -> f64 {
    caps.nums.first().copied().unwrap_or_default()
}

/// Keeps only the damage type captured by an `@` placeholder.
pub(super) fn deals_only(c: &Captures) -> Vec<Mod> {
    let kept = c.texts.first().and_then(|word| damage_type(word));
    kept.map_or_default(|kind| deal_no_non(&[kind]))
}

pub(super) fn deal_no_non(kept: &[&str]) -> Vec<Mod> {
    DAMAGE_TYPES
        .iter()
        .filter(|(_, prefix)| !kept.contains(prefix))
        .map(|(_, prefix)| Mod::flag(&format!("DealNo{prefix}")))
        .collect()
}

fn deal_no_damage() -> Vec<Mod> {
    let flag = [
        skill_type::SUMMONS_TOTEM,
        skill_type::REMOTE_MINED,
        skill_type::TRAPPED,
    ]
    .into_iter()
    .fold(Mod::flag("DealNoDamage"), |m, skill_type| {
        m.with_tag(ModTag::SkillType {
            skill_type,
            neg: true,
        })
    });
    vec![flag.with_tag(ModTag::not_condition("usedByMirage"))]
}

fn convert_to_fire(caps: &Captures) -> Vec<Mod> {
    ["Physical", "Lightning", "Cold"]
        .iter()
        .map(|t| Mod::number(&format!("{t}DamageConvertToFire"), ModType::Base, num(caps)))
        .collect()
}

fn acrobatics_suppression() -> Vec<Mod> {
    vec![
        Mod::flag("ConvertSpellSuppressionToSpellDodge"),
        Mod::number("SpellSuppressionChance", ModType::Override, 0.0).with_source("Acrobatics"),
    ]
}

fn instant_leech() -> Vec<Mod> {
    vec![Mod::number("InstantLifeLeech", ModType::Base, 100.0).with_flags(ModFlags::MELEE)]
}

fn bleed_stacks(caps: &Captures) -> Vec<Mod> {
    vec![
        Mod::number("BleedStacksMax", ModType::Override, num(caps)),
        Mod::flag("Condition:HaveCrimsonDance"),
    ]
}

fn mana_removed() -> Vec<Mod> {
    vec![Mod::number("Mana", ModType::More, -100.0)]
}

/// Flask bonus that ignores triggered and channelling skills, active with a flask condition.
fn flask_bonus(name: &str, mod_type: ModType, value: f64, condition: &str) -> Vec<Mod> {
    let m = Mod::number(name, mod_type, value)
        .with_tag(ModTag::SkillType {
            skill_type: skill_type::TRIGGERED,
            neg: true,
        })
        .with_tag(ModTag::SkillType {
            skill_type: skill_type::CHANNEL,
            neg: true,
        })
        .with_tag(ModTag::condition(condition));
    vec![m]
}

/// `Add<Type>RecoupToEnergyShieldRecoup` for the recoup type in the first text capture.
fn recoup_also_energy_shield(caps: &Captures) -> Vec<Mod> {
    let Some(kind) = caps.texts.first() else {
        return Vec::new();
    };
    let mut chars = kind.chars();
    let name = chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    });
    vec![Mod::flag(&format!("Add{name}RecoupToEnergyShieldRecoup"))]
}

/// Life that the player leeches from the damage of their totems or mines.
fn leech_to_player(caps: &Captures, kind: KeywordFlags) -> Vec<Mod> {
    vec![Mod::number("DamageLifeLeechToPlayer", ModType::Base, num(caps)).with_keyword_flags(kind)]
}

/// Number of additional targets that projectiles pierce.
fn pierce_count(caps: &Captures) -> Vec<Mod> {
    vec![Mod::number("PierceCount", ModType::Base, num(caps))]
}

/// Maximum-value modifier that makes a stat also apply to another stat.
fn applies_to(name: &str, caps: &Captures) -> Vec<Mod> {
    vec![Mod::number(name, ModType::Max, num(caps))]
}

/// Template and builder pairs. A template must match the whole normalized line.
static SPECIALS: &[(&str, Build)] = &[
    ("projectiles pierce an additional target", |_| {
        vec![Mod::number("PierceCount", ModType::Base, 1.0)]
    }),
    ("projectiles pierce # additional targets", pierce_count),
    ("projectiles pierce # additional target", pierce_count),
    ("projectiles pierce # targets", pierce_count),
    ("projectiles pierce # target", pierce_count),
    ("$ to maximum number of eaten souls", |c| {
        vec![Mod::number("SoulEaterMax", ModType::Base, num(c))]
    }),
    ("maximum # eaten souls", |c| {
        vec![Mod::number("SoulEaterMax", ModType::Override, num(c))]
    }),
    (
        "if diamond flask charges are consumed, #% increased critical strike chance",
        |c| flask_bonus("CritChance", ModType::Inc, num(c), "HaveDiamondFlask"),
    ),
    (
        "if diamond flask charges are consumed, $% to critical strike multiplier",
        |c| flask_bonus("CritMultiplier", ModType::Base, num(c), "HaveDiamondFlask"),
    ),
    (
        "if bismuth flask charges are consumed, penetrate #% elemental resistances",
        |c| {
            flask_bonus(
                "ElementalPenetration",
                ModType::Base,
                num(c),
                "HaveBismuthFlask",
            )
        },
    ),
    (
        "if amethyst flask charges are consumed, #% of physical damage as extra chaos damage",
        |c| {
            flask_bonus(
                "PhysicalDamageGainAsChaos",
                ModType::Base,
                num(c),
                "HaveAmethystFlask",
            )
        },
    ),
    ("maximum life becomes 1, immune to chaos damage", |_| {
        let mut mods = flags(&["ChaosInoculation"]);
        mods.push(Mod::number("ChaosDamageTaken", ModType::More, -100.0));
        mods
    }),
    ("your hits can't be evaded", |_| flags(&["CannotBeEvaded"])),
    ("never deal critical strikes", |_| {
        flags(&["NeverCrit", "Condition:NeverCrit"])
    }),
    ("your critical strikes do not deal extra damage", |_| {
        flags(&["NoCritMultiplier"])
    }),
    ("critical strikes do not deal extra damage", |_| {
        flags(&["NoCritMultiplier"])
    }),
    (
        "ailments never count as being from critical strikes",
        |_| flags(&["AilmentsAreNeverFromCrit"]),
    ),
    ("non-critical strikes cannot inflict ailments", |_| {
        flags(&["AilmentsOnlyFromCrit"])
    }),
    (
        "spend energy shield before mana for skill mana costs",
        |_| Vec::new(),
    ),
    ("spend energy shield before mana for skill costs", |_| {
        Vec::new()
    }),
    (
        "converts all evasion rating to armour. dexterity provides no bonus to evasion rating",
        |_| flags(&["NoDexBonusToEvasion", "IronReflexes"]),
    ),
    (
        "modifiers to chance to suppress spell damage instead apply to chance to dodge spell hits \
         at 50% of their value",
        |_| acrobatics_suppression(),
    ),
    ("maximum chance to dodge spell hits is #%", |c| {
        vec![
            Mod::number("SpellDodgeChanceMax", ModType::Override, num(c)).with_source("Acrobatics"),
        ]
    }),
    (
        "projectile attack hits deal up to #% more damage to targets at the start of their \
         movement, dealing less damage to targets as the projectile travels farther",
        |_| flags(&["PointBlank"]),
    ),
    (
        "gain maximum life instead of maximum energy shield from equipped armour items",
        |_| flags(&["ConvertArmourESToLife"]),
    ),
    (
        "kill enemies that have #% or lower life when hit by your skills",
        |c| vec![Mod::number("CullPercent", ModType::Max, num(c))],
    ),
    ("you can't deal damage with skills yourself", |_| {
        deal_no_damage()
    }),
    (
        "#% of physical, cold and lightning damage converted to fire damage",
        convert_to_fire,
    ),
    ("deal no non-elemental damage", |_| {
        deal_no_non(&["Lightning", "Cold", "Fire"])
    }),
    ("deal no non-@ damage", deals_only),
    ("removes all mana", |_| mana_removed()),
    (
        "removes all mana. spend life instead of mana for skills",
        |_| {
            let mut mods = mana_removed();
            mods.extend(flags(&["CostLifeInsteadOfMana"]));
            mods
        },
    ),
    ("skills cost life instead of mana", |_| {
        flags(&["CostLifeInsteadOfMana"])
    }),
    ("skills reserve life instead of mana", |_| {
        flags(&["BloodMagicReserved"])
    }),
    ("energy shield protects mana instead of life", |_| {
        flags(&["EnergyShieldProtectsMana"])
    }),
    ("energy shield recharge instead applies to life", |_| {
        flags(&["EnergyShieldRechargeAppliesToLife"])
    }),
    (
        "maximum total energy shield recovery per second from leech is doubled",
        |_| {
            vec![Mod::number(
                "MaxEnergyShieldLeechRate",
                ModType::More,
                100.0,
            )]
        },
    ),
    (
        "#% of damage dealt by totems is leeched to you as life",
        |c| leech_to_player(c, KeywordFlags::TOTEM),
    ),
    (
        "#% of damage dealt by your totems is leeched to you as life",
        |c| leech_to_player(c, KeywordFlags::TOTEM),
    ),
    (
        "#% of damage dealt by mines is leeched to you as life",
        |c| leech_to_player(c, KeywordFlags::MINE),
    ),
    (
        "#% of damage dealt by your mines is leeched to you as life",
        |c| leech_to_player(c, KeywordFlags::MINE),
    ),
    ("counts as all one handed melee weapon types", |_| {
        flags(&["CountAsAllOneHandedMeleeWeapons"])
    }),
    (
        "damage taken recouped as @ is also recouped as energy shield",
        recoup_also_energy_shield,
    ),
    (
        "increases and reductions to light radius also apply to life regeneration rate at #% \
         value",
        |c| applies_to("LightRadiusAppliesToLifeRegen", c),
    ),
    (
        "increases and reductions to mana regeneration rate also apply to energy shield \
         recharge rate at #% of their value",
        |c| applies_to("ManaRegenAppliesToEnergyShieldRecharge", c),
    ),
    (
        "increases and reductions to armour also apply to energy shield recharge rate at #% of \
         their value",
        |c| {
            let mut mods = flags(&["ArmourAppliesToEnergyShieldRecharge"]);
            mods.extend(applies_to("ImprovedArmourAppliesToEnergyShieldRecharge", c));
            mods
        },
    ),
    (
        "life regeneration is applied to energy shield instead",
        |_| flags(&["ZealotsOath"]),
    ),
    ("leech energy shield instead of life", |_| {
        flags(&["GhostReaver"])
    }),
    ("cannot recharge energy shield", |_| {
        flags(&["NoEnergyShieldRecharge"])
    }),
    ("you cannot recharge energy shield", |_| {
        flags(&["NoEnergyShieldRecharge"])
    }),
    ("life leech from melee damage is instant", |_| {
        instant_leech()
    }),
    ("cannot recover life other than from leech", |_| {
        flags(&["CannotRecoverLifeOutsideLeech", "NoLifeRegen"])
    }),
    ("you cannot regenerate or recoup life", |_| {
        flags(&["NoLifeRegen", "CannotRecoupLife"])
    }),
    ("recoup effects instead occur over 3 seconds", |_| {
        flags(&["3SecondRecoup"])
    }),
    ("life recoup effects instead occur over 3 seconds", |_| {
        flags(&["3SecondLifeRecoup"])
    }),
    ("recoup energy shield instead of life", |_| {
        flags(&["EnergyShieldRecoupInsteadOfLife"])
    }),
    ("life recoup also recovers mana", |_| {
        flags(&["AddLifeRecoupToManaRecoup"])
    }),
    ("cannot evade enemy attacks", |_| flags(&["CannotEvade"])),
    ("cannot be stunned", |_| flags(&["StunImmune"])),
    ("cannot recover energy shield to above armour", |_| {
        flags(&["ArmourESRecoveryCap"])
    }),
    (
        "#% of physical damage prevented from hits recently is regenerated as energy shield per \
         second",
        |c| {
            let value = num(c) * 4.0;
            vec![Mod::number(
                "PhysicalDamageMitigatedEnergyShieldPseudoRecoup",
                ModType::Base,
                value,
            )]
        },
    ),
    (
        "strength's damage bonus applies to all spell damage as well",
        |_| flags(&["IronWill"]),
    ),
    (
        "you can inflict bleeding on an enemy up to # time",
        bleed_stacks,
    ),
    (
        "you can inflict bleeding on an enemy up to # times",
        bleed_stacks,
    ),
    (
        "your bleeding does not deal extra damage while the enemy is moving and cannot be \
         aggravated",
        |_| {
            flags(&[
                "Condition:NoExtraBleedDamageToMovingEnemy",
                "Condition:CannotAggravate",
            ])
        },
    ),
];

/// Every special table, in lookup order.
static INDEX: LazyLock<TemplateIndex<Build>> = LazyLock::new(|| {
    let mut tables = vec![SPECIALS, EXTRA, REAL_SPECIALS];
    tables.extend(SPECIAL_TABLES);
    TemplateIndex::new(&tables)
});

/// Parses `line` as a special modifier when a template matches the whole line.
pub(super) fn lookup(line: &str) -> Option<Vec<Mod>> {
    INDEX
        .at_start(line)
        .find_map(|(template, build)| {
            let (caps, used) = match_template(line, template)?;
            (used == line.len()).then(|| build(&caps))
        })
        .or_else(|| super::specials::lookup_trigger(line))
}

/// Stat lines of the core keystones, as in the `PoE 1` `3_30` passive tree.
pub static KEYSTONE_STATS: &[(&str, &[&str])] = &[
    (
        "Chaos Inoculation",
        &["Maximum Life becomes 1, Immune to Chaos Damage"],
    ),
    (
        "Resolute Technique",
        &["Your Hits can't be Evaded", "Never deal Critical Strikes"],
    ),
    (
        "Mind Over Matter",
        &["40% of Damage is taken from Mana before Life"],
    ),
    (
        "Eldritch Battery",
        &[
            "Spend Energy Shield before Mana for Skill Mana Costs",
            "Energy Shield protects Mana instead of Life",
            "50% less Energy Shield Recharge Rate",
        ],
    ),
    (
        "Iron Reflexes",
        &["Converts all Evasion Rating to Armour. Dexterity provides no bonus to Evasion Rating"],
    ),
    (
        "Acrobatics",
        &[
            "Modifiers to Chance to Suppress Spell Damage instead apply to Chance to Dodge Spell \
             Hits at 50% of their value",
            "Maximum Chance to Dodge Spell Hits is 75%",
        ],
    ),
    (
        "Point Blank",
        &[
            "Projectile Attack Hits deal up to 30% more Damage to targets at the start of their \
             movement, dealing less Damage to targets as the projectile travels farther",
        ],
    ),
    (
        "Elemental Overload",
        &[
            "Skills that have dealt a Critical Strike in the past 8 seconds deal 40% more \
             Elemental Damage with Hits and Ailments",
            "Your Critical Strikes do not deal extra Damage",
            "Ailments never count as being from Critical Strikes",
        ],
    ),
    (
        "Ancestral Bond",
        &[
            "You can't deal Damage with Skills yourself",
            "+1 to maximum number of Summoned Totems",
        ],
    ),
    (
        "Avatar of Fire",
        &[
            "50% of Physical, Cold and Lightning Damage Converted to Fire Damage",
            "Deal no Non-Fire Damage",
        ],
    ),
    (
        "Blood Magic",
        &[
            "Removes all mana",
            "10% more maximum Life",
            "Skills Cost Life instead of Mana",
            "Skills Reserve Life instead of Mana",
        ],
    ),
    (
        "Zealot's Oath",
        &["Life Regeneration is applied to Energy Shield instead"],
    ),
    (
        "Ghost Reaver",
        &[
            "Leech Energy Shield instead of Life",
            "Maximum total Energy Shield Recovery per second from Leech is doubled",
            "Cannot Recharge Energy Shield",
        ],
    ),
    (
        "Eternal Youth",
        &[
            "50% less Life Regeneration Rate",
            "50% less maximum Total Life Recovery per Second from Leech",
            "Energy Shield Recharge instead applies to Life",
        ],
    ),
    (
        "Vaal Pact",
        &[
            "Life Leech from Melee Damage is Instant",
            "Cannot Recover Life other than from Leech",
        ],
    ),
    (
        "Pain Attunement",
        &["30% more Spell Damage when on Low Life"],
    ),
    (
        "Unwavering Stance",
        &["Cannot Evade enemy Attacks", "Cannot be Stunned"],
    ),
    (
        "Divine Shield",
        &[
            "Cannot Recover Energy Shield to above Armour",
            "3% of Physical Damage prevented from Hits Recently is Regenerated as Energy Shield \
             per second",
        ],
    ),
    ("Lethe Shade", &["100% more Duration of Ailments on you"]),
    (
        "Iron Will",
        &["Strength's Damage bonus applies to all Spell Damage as well"],
    ),
    (
        "Crimson Dance",
        &[
            "You can inflict Bleeding on an Enemy up to 8 times",
            "Your Bleeding does not deal extra Damage while the Enemy is moving and cannot be \
             Aggravated",
            "50% less Damage with Bleeding",
        ],
    ),
];
