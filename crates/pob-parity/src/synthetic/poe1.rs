//! Synthetic `PoE 1` builds.

use super::SyntheticConfigValue::{Bool, Num, Text};
use super::{SyntheticBuild, SyntheticGem, SyntheticItem, SyntheticSkillGroup};

const BARE: SyntheticBuild = SyntheticBuild::BARE;

const DETERMINATION: SyntheticGem = SyntheticGem {
    name: "Determination",
    gem_id: "Metadata/Items/Gems/SkillGemDetermination",
    variant_id: "Determination",
    skill_id: "Determination",
    level: 20,
};
const PURITY_OF_FIRE: SyntheticGem = SyntheticGem {
    name: "Purity of Fire",
    gem_id: "Metadata/Items/Gems/SkillGemFireResistAura",
    variant_id: "PurityOfFire",
    skill_id: "PurityOfFire",
    level: 20,
};
const HEAVY_STRIKE: SyntheticGem = SyntheticGem {
    name: "Heavy Strike",
    gem_id: "Metadata/Items/Gems/SkillGemHeavyStrike",
    variant_id: "HeavyStrike",
    skill_id: "HeavyStrike",
    level: 20,
};
const SPARK: SyntheticGem = SyntheticGem {
    name: "Spark",
    gem_id: "Metadata/Items/Gems/SkillGemSpark",
    variant_id: "Spark",
    skill_id: "Spark",
    level: 20,
};

const AURAS: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Body Armour",
    gems: &[DETERMINATION, PURITY_OF_FIRE],
}];
const ATTACK: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[HEAVY_STRIKE],
}];
const SPELL: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[SPARK],
}];

const ES_CHEST: &[SyntheticItem] = &[SyntheticItem {
    slot: "Body Armour",
    name: "Synthetic Shell",
    base: "Vaal Regalia",
    lines: &["+120 to maximum Energy Shield", "+40 to maximum Mana"],
}];
const ARMOR_EVASION_CHEST: &[SyntheticItem] = &[SyntheticItem {
    slot: "Body Armour",
    name: "Synthetic Plate",
    base: "Full Wyrmscale",
    lines: &[
        "+300 to Armour",
        "+300 to Evasion Rating",
        "+80 to maximum Life",
    ],
}];
const SHIELD: &[SyntheticItem] = &[SyntheticItem {
    slot: "Weapon 2",
    name: "Synthetic Ward",
    base: "Titanium Spirit Shield",
    lines: &["+30 to maximum Life"],
}];
const SWORD: &[SyntheticItem] = &[SyntheticItem {
    slot: "Weapon 1",
    name: "Synthetic Blade",
    base: "Rusted Sword",
    lines: &["Adds 10 to 20 Physical Damage"],
}];

pub(super) const BUILDS: &[SyntheticBuild] = &[
    SyntheticBuild {
        id: "aura_reservation",
        class_name: "Templar",
        skills: AURAS,
        ..BARE
    },
    SyntheticBuild {
        id: "bandit_alira",
        class_name: "Witch",
        bandit: Some("Alira"),
        config: &[("bandit", Text("Alira"))],
        ..BARE
    },
    SyntheticBuild {
        id: "bandit_kraityn",
        class_name: "Ranger",
        bandit: Some("Kraityn"),
        config: &[("bandit", Text("Kraityn"))],
        ..BARE
    },
    SyntheticBuild {
        id: "bandit_oak",
        class_name: "Marauder",
        bandit: Some("Oak"),
        config: &[("bandit", Text("Oak"))],
        ..BARE
    },
    SyntheticBuild {
        id: "bare_marauder",
        class_name: "Marauder",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_ranger",
        class_name: "Ranger",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_shadow",
        class_name: "Shadow",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_witch",
        class_name: "Witch",
        ..BARE
    },
    SyntheticBuild {
        id: "blood_magic_life",
        class_name: "Marauder",
        items: ARMOR_EVASION_CHEST,
        skills: ATTACK,
        custom_mods: &["Removes all mana. Spend Life instead of Mana for Skills"],
        ..BARE
    },
    SyntheticBuild {
        id: "block_spell_block_suppression",
        class_name: "Templar",
        items: SHIELD,
        custom_mods: &[
            "+40% Chance to Block Attack Damage",
            "+30% Chance to Block Spell Damage",
            "+60% chance to Suppress Spell Damage",
        ],
        ..BARE
    },
    SyntheticBuild {
        id: "charges_power_frenzy_endurance",
        class_name: "Ranger",
        config: &[
            ("usePowerCharges", Bool(true)),
            ("useFrenzyCharges", Bool(true)),
            ("useEnduranceCharges", Bool(true)),
            ("overridePowerCharges", Num(5)),
        ],
        custom_mods: &["+2 to Maximum Power Charges"],
        ..BARE
    },
    SyntheticBuild {
        id: "chaos_inoculation_es",
        class_name: "Witch",
        items: ES_CHEST,
        skills: SPELL,
        custom_mods: &["Maximum Life becomes 1, Immune to Chaos Damage"],
        ..BARE
    },
    SyntheticBuild {
        id: "crit_attack",
        class_name: "Duelist",
        items: SWORD,
        skills: ATTACK,
        custom_mods: &["+300% to Global Critical Strike Chance"],
        ..BARE
    },
    SyntheticBuild {
        id: "iron_reflexes_armour_evasion",
        class_name: "Marauder",
        items: ARMOR_EVASION_CHEST,
        custom_mods: &[
            "Converts all Evasion Rating to Armour. Dexterity provides no bonus to Evasion Rating",
        ],
        ..BARE
    },
    SyntheticBuild {
        id: "resistances_overcap",
        class_name: "Shadow",
        custom_mods: &[
            "+60% to all Elemental Resistances",
            "+30% to Chaos Resistance",
            "+5% to all maximum Resistances",
        ],
        ..BARE
    },
    SyntheticBuild {
        id: "resolute_technique",
        class_name: "Duelist",
        items: SWORD,
        skills: ATTACK,
        custom_mods: &["Never deal Critical Strikes"],
        ..BARE
    },
];
