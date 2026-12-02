//! Mageblood `Legacy of <Flask>` charm/belt effects (`CalcPerform.lua:67-143, 1551-1578`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::setup::Env;

type LegacyEffect = (&'static str, ModType, f64);
type LegacyDef = (&'static str, &'static [LegacyEffect]);

const LEGACIES: &[LegacyDef] = &[
    ("LegacyOfAmethyst", &[("ChaosResist", ModType::Base, 45.0)]),
    ("LegacyOfBasalt", &[("Armour", ModType::Inc, 150.0)]),
    (
        "LegacyOfBismuth",
        &[("ElementalResist", ModType::Base, 45.0)],
    ),
    ("LegacyOfDiamond", &[("CritChance", ModType::Inc, 75.0)]),
    ("LegacyOfGold", &[("LootRarity", ModType::Inc, 45.0)]),
    ("LegacyOfGranite", &[("Armour", ModType::Base, 2000.0)]),
    ("LegacyOfJade", &[("Evasion", ModType::Base, 2000.0)]),
    (
        "LegacyOfQuicksilver",
        &[("MovementSpeed", ModType::Inc, 30.0)],
    ),
    (
        "LegacyOfRuby",
        &[
            ("FireResist", ModType::Base, 60.0),
            ("FireResistMax", ModType::Base, 5.0),
        ],
    ),
    (
        "LegacyOfSapphire",
        &[
            ("ColdResist", ModType::Base, 60.0),
            ("ColdResistMax", ModType::Base, 5.0),
        ],
    ),
    (
        "LegacyOfSilver",
        &[
            ("Speed", ModType::Inc, 30.0),
            ("WarcrySpeed", ModType::Inc, 30.0),
            ("TotemPlacementSpeed", ModType::Inc, 30.0),
        ],
    ),
    ("LegacyOfStibnite", &[("Evasion", ModType::Inc, 150.0)]),
    ("LegacyOfSulphur", &[("Damage", ModType::Inc, 60.0)]),
    (
        "LegacyOfTopaz",
        &[
            ("LightningResist", ModType::Base, 60.0),
            ("LightningResistMax", ModType::Base, 5.0),
        ],
    ),
];

/// Grants active Mageblood Legacy flask modifiers scaled by duplicate legacy counts.
pub(super) fn apply_mageblood(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !env.db.flag(&["MagebloodEquipped"], &cfg) {
        return;
    }
    let mut active = Vec::new();
    let mut total_dupes = 0.0;
    for &(name, effects) in LEGACIES {
        let stacks = env.db.sum(ModType::Base, &[name], &cfg);
        if stacks > 0.0 {
            active.push(effects);
            if stacks > 1.0 {
                total_dupes += stacks - 1.0;
            }
        }
    }
    if active.is_empty() {
        return;
    }
    let effect_per_dupe = env.db.sum(ModType::Inc, &["MagesLegacyEffect"], &cfg);
    let global_effect = 1.0 + total_dupes * (effect_per_dupe / 100.0);
    for effects in active {
        for &(stat, kind, value) in effects {
            let scaled = (global_effect * value).floor();
            let m = Mod::number(stat, kind, scaled).with_source("Mageblood");
            env.db.add_mod(m);
        }
    }
}
