//! Synthetic `PoE 2` builds.

use super::SyntheticConfigValue::{Bool, Num};
use super::{SyntheticBuild, SyntheticGem, SyntheticItem, SyntheticSkillGroup};

const BARE: SyntheticBuild = SyntheticBuild::BARE;

const fn skill(
    name: &'static str,
    gem_id: &'static str,
    variant_id: &'static str,
    skill_id: &'static str,
) -> SyntheticGem {
    SyntheticGem {
        name,
        gem_id,
        variant_id,
        skill_id,
        level: 20,
    }
}

const FIREBALL: SyntheticGem = skill(
    "Fireball",
    "Metadata/Items/Gem/SkillGemFireball",
    "Fireball",
    "FireballPlayer",
);
const HERALD: SyntheticGem = skill(
    "Herald of Thunder",
    "Metadata/Items/Gems/SkillGemHeraldOfThunder",
    "HeraldOfThunder",
    "HeraldOfThunderPlayer",
);
const LIGHTNING_ARROW: SyntheticGem = skill(
    "Lightning Arrow",
    "Metadata/Items/Gems/SkillGemLightningArrow",
    "LightningArrow",
    "LightningArrowPlayer",
);
const FLASH_GRENADE: SyntheticGem = skill(
    "Flash Grenade",
    "Metadata/Items/Gem/SkillGemFlashGrenade",
    "FlashGrenade",
    "FlashGrenadePlayer",
);

const SPELL: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[FIREBALL],
}];
const SPIRIT_BUFF: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[HERALD],
}];
const BOW_SKILL: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[LIGHTNING_ARROW],
}];
const CROSSBOW_SKILL: &[SyntheticSkillGroup] = &[SyntheticSkillGroup {
    slot: "Weapon 1",
    gems: &[FLASH_GRENADE],
}];

const fn weapon(base: &'static str, lines: &'static [&'static str]) -> [SyntheticItem; 1] {
    [SyntheticItem {
        slot: "Weapon 1",
        name: "Synthetic Weapon",
        base,
        lines,
    }]
}

const SCEPTER: &[SyntheticItem] = &weapon("Rattling Sceptre", &["+30 to Spirit"]);
const BOW: &[SyntheticItem] = &weapon("Crude Bow", &["Adds 5 to 9 Physical Damage"]);
const CROSSBOW: &[SyntheticItem] = &weapon("Makeshift Crossbow", &["+10% increased Attack Speed"]);
const SHIELD: &[SyntheticItem] = &[SyntheticItem {
    slot: "Weapon 2",
    name: "Synthetic Bulwark",
    base: "Splintered Tower Shield",
    lines: &["+20% to Block chance"],
}];
const MIXED_CHEST: &[SyntheticItem] = &[SyntheticItem {
    slot: "Body Armour",
    name: "Synthetic Plate",
    base: "Full Plate",
    lines: &[
        "+200 to Armour",
        "+200 to Evasion Rating",
        "+100 to maximum Energy Shield",
    ],
}];

pub(super) const BUILDS: &[SyntheticBuild] = &[
    SyntheticBuild {
        id: "armour_evasion_es",
        class_name: "Warrior",
        items: MIXED_CHEST,
        ..BARE
    },
    SyntheticBuild {
        id: "attack_bow",
        class_name: "Ranger",
        items: BOW,
        skills: BOW_SKILL,
        ..BARE
    },
    SyntheticBuild {
        id: "attack_crossbow",
        class_name: "Mercenary",
        items: CROSSBOW,
        skills: CROSSBOW_SKILL,
        ..BARE
    },
    SyntheticBuild {
        id: "attribute_override",
        class_name: "Monk",
        spec_extra: "\t\t\t<Overrides>\n\t\t\t\t<AttributeOverride strNodes=\"\" dexNodes=\"\" \
                     intNodes=\"\"/>\n\t\t\t</Overrides>\n",
        custom_mods: &["+20 to Strength", "+20 to Dexterity", "+20 to Intelligence"],
        ..BARE
    },
    SyntheticBuild {
        id: "bare_mercenary",
        class_name: "Mercenary",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_monk",
        class_name: "Monk",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_ranger",
        class_name: "Ranger",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_sorceress",
        class_name: "Sorceress",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_warrior",
        class_name: "Warrior",
        ..BARE
    },
    SyntheticBuild {
        id: "bare_witch",
        class_name: "Witch",
        ..BARE
    },
    SyntheticBuild {
        id: "blood_magic_no_mana",
        class_name: "Witch",
        skills: SPELL,
        custom_mods: &["Removes all mana. Spend Life instead of Mana for Skills"],
        ..BARE
    },
    SyntheticBuild {
        id: "block_shield",
        class_name: "Warrior",
        items: SHIELD,
        custom_mods: &["+30% Chance to Block Spell Damage"],
        ..BARE
    },
    SyntheticBuild {
        id: "chaos_inoculation_es",
        class_name: "Sorceress",
        items: MIXED_CHEST,
        custom_mods: &["Maximum Life becomes 1, Immune to Chaos Damage"],
        ..BARE
    },
    SyntheticBuild {
        id: "resistances_overcap",
        class_name: "Mercenary",
        custom_mods: &[
            "+60% to all Elemental Resistances",
            "+30% to Chaos Resistance",
        ],
        ..BARE
    },
    SyntheticBuild {
        id: "spell_skill_stat_map",
        class_name: "Sorceress",
        skills: SPELL,
        config: &[("enemyLevel", Num(84))],
        ..BARE
    },
    SyntheticBuild {
        id: "spirit_quests_sceptre_buff",
        class_name: "Witch",
        items: SCEPTER,
        skills: SPIRIT_BUFF,
        config: &[("conditionFullLife", Bool(true))],
        custom_mods: &["+60 to Spirit"],
        ..BARE
    },
];
