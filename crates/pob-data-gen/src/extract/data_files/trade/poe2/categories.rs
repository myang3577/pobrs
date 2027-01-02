//! `PoE` 2 trade category definitions, base tag index, and rune slot mappings.

use std::collections::{BTreeSet, HashMap};

use crate::game_data::{BaseItemDef, SHIELD_TYPES};

const DEFENCE_SUBTYPES: &[&str] = &[
    "Armour",
    "Armour/Energy Shield",
    "Armour/Evasion",
    "Armour/Evasion/Energy Shield",
    "Energy Shield",
    "Evasion",
    "Evasion/Energy Shield",
];

const NON_ARMOUR_CATEGORIES: &[(&str, &[&str])] = &[
    ("Ring", &["Ring"]),
    ("Amulet", &["Amulet"]),
    ("Belt", &["Belt"]),
    ("Quiver", &["Quiver"]),
    (
        "Shield",
        &[
            "Targe: Armour/Evasion",
            "Tower Shield: Armour",
            "Crest Shield: Armour/Energy Shield",
            "Buckler: Evasion",
        ],
    ),
    ("Targe", &["Targe: Armour/Evasion"]),
    ("TowerShield", &["Tower Shield: Armour"]),
    ("CrestShield", &["Crest Shield: Armour/Energy Shield"]),
    ("Buckler", &["Buckler: Evasion"]),
    ("Focus", &["Focus"]),
    (
        "1HWeapon",
        &[
            "Wand",
            "Sceptre",
            "One Hand Axe",
            "One Hand Sword",
            "One Hand Mace",
            "Claw",
            "Dagger",
            "Spear",
            "Flail",
        ],
    ),
    (
        "2HWeapon",
        &[
            "Staff",
            "Two Hand Axe",
            "Two Hand Sword",
            "Two Hand Mace",
            "Quarterstaff",
            "Bow",
            "Crossbow",
            "Talisman",
            "Trap",
        ],
    ),
    ("1HAxe", &["One Hand Axe"]),
    ("1HSword", &["One Hand Sword"]),
    ("1HMace", &["One Hand Mace"]),
    ("Sceptre", &["Sceptre"]),
    ("Dagger", &["Dagger"]),
    ("Wand", &["Wand"]),
    ("Claw", &["Claw"]),
    ("Talisman", &["Talisman"]),
    ("Staff", &["Staff"]),
    ("Quarterstaff", &["Quarterstaff"]),
    ("Bow", &["Bow"]),
    ("Crossbow", &["Crossbow"]),
    ("2HAxe", &["Two Hand Axe"]),
    ("2HSword", &["Two Hand Sword"]),
    ("2HMace", &["Two Hand Mace"]),
    ("BaseJewel", &["Jewel"]),
    ("RadiusJewel", &["Jewel: Radius"]),
    ("AnyJewel", &["Jewel", "Jewel: Radius"]),
    ("LifeFlask", &["Flask: Life"]),
    ("ManaFlask", &["Flask: Mana"]),
    ("Charm", &["Charm"]),
    ("Trap", &["Trap"]),
    ("Flail", &["Flail"]),
    ("Spear", &["Spear"]),
];

pub(super) const MARTIAL_WEAPONS: &[&str] = &[
    "1HWeapon",
    "2HWeapon",
    "1HAxe",
    "1HSword",
    "1HMace",
    "Claw",
    "Dagger",
    "Spear",
    "Flail",
    "2HAxe",
    "2HSword",
    "2HMace",
    "Quarterstaff",
    "Bow",
    "Crossbow",
    "Talisman",
    "Trap",
];

pub(super) const ESSENCE_CATEGORIES: &[(&str, &str)] = &[
    ("Warstaff", "Quarterstaff"),
    ("TrapTool", "Trap"),
    ("Body Armour", "Chest"),
    ("One Hand Axe", "1HAxe"),
    ("One Hand Sword", "1HSword"),
    ("One Hand Mace", "1HMace"),
    ("Claw", "Claw"),
    ("Dagger", "Dagger"),
    ("Spear", "Spear"),
    ("Flail", "Flail"),
    ("Two Hand Axe", "2HAxe"),
    ("Two Hand Sword", "2HSword"),
    ("Two Hand Mace", "2HMace"),
    ("Quarterstaff", "Quarterstaff"),
    ("Bow", "Bow"),
    ("Crossbow", "Crossbow"),
    ("Talisman", "Talisman"),
    ("Trap", "Trap"),
];

pub(super) const RUNE_INFLUENCES: &[(&str, &[&str])] = &[
    ("Boots", &["chronomancy"]),
    ("Chest", &["soul"]),
    ("Gloves", &["marksman", "decay"]),
    ("Helmet", &["berserking"]),
    ("Weapon", &["destruction"]),
];

pub(super) const MOD_GROUPS: &[&str] = &[
    "AgainstTheDarkness",
    "AllocatesXEnchant",
    "Corrupted",
    "Enchant",
    "Explicit",
    "HeartOfTheWell",
    "Implicit",
    "PaleSovereignsDemand",
    "Rune",
];

/// Full `PoE` 2 trade category table and deduplicated per-type base tag sets.
pub(super) struct CategoryIndex {
    categories: HashMap<&'static str, Vec<String>>,
    tags_by_type: HashMap<String, Vec<BTreeSet<String>>>,
}

impl CategoryIndex {
    pub(super) fn build(bases: &[BaseItemDef]) -> Self {
        let mut categories: HashMap<&'static str, Vec<String>> = HashMap::new();
        for &(cat, types) in NON_ARMOUR_CATEGORIES {
            categories.insert(cat, types.iter().map(|s| (*s).to_owned()).collect());
        }
        for (cat, item_type, include_plain) in [
            ("Chest", "Body Armour", true),
            ("Helmet", "Helmet", true),
            ("Gloves", "Gloves", false),
            ("Boots", "Boots", true),
        ] {
            let mut list = Vec::with_capacity(DEFENCE_SUBTYPES.len() + usize::from(include_plain));
            if include_plain {
                list.push(item_type.to_owned());
            }
            for sub in DEFENCE_SUBTYPES {
                list.push(format!("{item_type}: {sub}"));
            }
            categories.insert(cat, list);
        }

        let mut tags_by_type: HashMap<String, Vec<BTreeSet<String>>> = HashMap::new();
        for base in bases {
            if base.hidden {
                continue;
            }
            let type_key = base_type_key(base);
            let filtered: BTreeSet<String> = base
                .tags
                .iter()
                .filter(|tag| is_spawn_tag(tag))
                .cloned()
                .collect();
            let list = tags_by_type.entry(type_key).or_default();
            if !list.contains(&filtered) {
                list.push(filtered);
            }
        }
        Self {
            categories,
            tags_by_type,
        }
    }

    pub(super) fn all_category_names(&self) -> BTreeSet<String> {
        self.categories.keys().map(|k| (*k).to_owned()).collect()
    }

    pub(super) fn categories_for_base(&self, base: &BaseItemDef) -> BTreeSet<String> {
        let entry_name = base_type_key(base);
        self.categories
            .iter()
            .filter(|(_, types)| types.iter().any(|t| t == &entry_name))
            .map(|(cat, _)| (*cat).to_owned())
            .collect()
    }

    pub(super) fn categories_for_rune_slot(&self, slot: &str) -> BTreeSet<String> {
        match slot {
            "weapon" => str_set(MARTIAL_WEAPONS),
            "sword" => str_set(&["1HSword", "2HSword", "1HWeapon", "2HWeapon"]),
            "quarterstaff" => str_set(&["Quarterstaff", "2HWeapon"]),
            "martial weapon wand or staff" => {
                let mut set = str_set(MARTIAL_WEAPONS);
                set.insert("Wand".to_owned());
                set.insert("Staff".to_owned());
                set
            }
            "armour" => str_set(&[
                "Shield",
                "Targe",
                "TowerShield",
                "CrestShield",
                "Buckler",
                "Chest",
                "Helmet",
                "Gloves",
                "Boots",
                "Focus",
            ]),
            "caster" => str_set(&["Wand", "Staff"]),
            other => self.match_slot_name(other),
        }
    }

    fn match_slot_name(&self, slot: &str) -> BTreeSet<String> {
        self.categories
            .iter()
            .filter(|(_, opts)| {
                opts.iter().any(|opt| {
                    // A rune names the type of a shield without its defences.
                    let item_type = opt.split_once(": ").map(|(item_type, _)| item_type);
                    let shield_type = item_type.filter(|name| SHIELD_TYPES.contains(name));
                    shield_type.unwrap_or(opt).eq_ignore_ascii_case(slot)
                })
            })
            .map(|(cat, _)| (*cat).to_owned())
            .collect()
    }

    pub(super) fn can_mod_spawn(
        &self,
        weight_key: &[String],
        weight_val: &[i32],
        category: &str,
    ) -> bool {
        let Some(type_names) = self.categories.get(category) else {
            return false;
        };
        type_names.iter().any(|name| {
            self.tags_by_type.get(name).is_some_and(|tag_sets| {
                tag_sets
                    .iter()
                    .any(|tags| first_matching_weight(tags, weight_key, weight_val) > 0)
            })
        })
    }
}

fn first_matching_weight(
    tags: &BTreeSet<String>,
    weight_key: &[String],
    weight_val: &[i32],
) -> i32 {
    for (key, &val) in weight_key.iter().zip(weight_val) {
        if tags.contains(key) {
            return val;
        }
    }
    0
}

fn base_type_key(base: &BaseItemDef) -> String {
    match &base.sub_type {
        Some(sub) => format!("{}: {sub}", base.item_type),
        None => base.item_type.clone(),
    }
}

fn is_spawn_tag(tag: &str) -> bool {
    tag != "default" && tag != "demigods" && !tag.contains("_basetype") && tag != "not_for_sale"
}

pub(super) fn str_set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}
