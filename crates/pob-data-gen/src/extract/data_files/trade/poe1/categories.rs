//! `PoE` 1 trade category definitions and item spawn-weight checks.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::game_data::BaseItemDef;

/// All `PoE` 1 trade categories and the base item `type` / `type: subType` names they include.
pub(in crate::extract::data_files::trade) const TRADE_CATEGORY_NAMES: &[(&str, &[&str])] = &[
    ("Ring", &["Ring"]),
    ("Amulet", &["Amulet"]),
    ("Belt", &["Belt"]),
    (
        "Chest",
        &[
            "Body Armour",
            "Body Armour: Armour",
            "Body Armour: Armour/Energy Shield",
            "Body Armour: Armour/Evasion",
            "Body Armour: Armour/Evasion/Energy Shield",
            "Body Armour: Energy Shield",
            "Body Armour: Evasion",
            "Body Armour: Evasion/Energy Shield",
        ],
    ),
    (
        "Helmet",
        &[
            "Helmet",
            "Helmet: Armour",
            "Helmet: Armour/Energy Shield",
            "Helmet: Armour/Evasion",
            "Helmet: Energy Shield",
            "Helmet: Evasion",
            "Helmet: Evasion/Energy Shield",
            "Helmet: Ward",
        ],
    ),
    (
        "Gloves",
        &[
            "Gloves: Armour",
            "Gloves: Armour/Energy Shield",
            "Gloves: Armour/Evasion",
            "Gloves: Energy Shield",
            "Gloves: Evasion",
            "Gloves: Evasion/Energy Shield",
            "Gloves: Ward",
        ],
    ),
    (
        "Boots",
        &[
            "Boots",
            "Boots: Armour",
            "Boots: Armour/Energy Shield",
            "Boots: Armour/Evasion",
            "Boots: Energy Shield",
            "Boots: Evasion",
            "Boots: Evasion/Energy Shield",
            "Boots: Ward",
        ],
    ),
    ("Quiver", &["Quiver"]),
    (
        "Shield",
        &[
            "Shield",
            "Shield: Armour",
            "Shield: Armour/Energy Shield",
            "Shield: Armour/Evasion",
            "Shield: Energy Shield",
            "Shield: Evasion",
            "Shield: Evasion/Energy Shield",
        ],
    ),
    (
        "1HWeapon",
        &[
            "Claw",
            "Dagger",
            "One Handed Axe",
            "One Handed Mace",
            "Wand",
            "Sceptre",
            "One Handed Sword",
            "One Handed Sword: Thrusting",
        ],
    ),
    (
        "2HWeapon",
        &[
            "Staff",
            "Staff: Warstaff",
            "Two Handed Axe",
            "Two Handed Mace",
            "Two Handed Sword",
            "Bow",
        ],
    ),
    ("1HAxe", &["One Handed Axe"]),
    (
        "1HSword",
        &["One Handed Sword", "One Handed Sword: Thrusting"],
    ),
    ("1HMace", &["One Handed Mace"]),
    ("Sceptre", &["Sceptre"]),
    ("Dagger", &["Dagger", "Dagger: Rune Dagger"]),
    ("Wand", &["Wand"]),
    ("Claw", &["Claw"]),
    ("Staff", &["Staff", "Staff: Warstaff"]),
    ("Bow", &["Bow"]),
    ("2HAxe", &["Two Handed Axe"]),
    ("2HSword", &["Two Handed Sword"]),
    ("2HMace", &["Two Handed Mace"]),
    ("FishingRod", &["Fishing Rod"]),
    ("BaseJewel", &["Jewel"]),
    ("AbyssJewel", &["Jewel: Abyss"]),
    ("AnyJewel", &["Jewel", "Jewel: Abyss"]),
    ("LifeFlask", &["Flask: Life"]),
    ("ManaFlask", &["Flask: Mana"]),
    ("Flask", &["Flask: Utility"]),
];

/// All groups initialized in `QueryMods.lua` for `PoE` 1.
pub(super) const MOD_GROUPS: &[&str] = &[
    "Corrupted",
    "Eater",
    "Enchant",
    "Exarch",
    "Explicit",
    "Implicit",
    "PassiveNode",
    "Scourge",
    "WatchersEye",
];

/// A base item's tag and influence-tag sets for spawn-weight evaluation.
pub(super) struct BaseTagSets {
    tags: HashSet<String>,
    influence_tags: HashSet<String>,
}

/// Tag index of all visible `PoE` 1 base items by `type` and `type: subType`.
pub(super) struct BaseIndex {
    bases_for_type: HashMap<String, Vec<BaseTagSets>>,
}

impl BaseIndex {
    /// Indexes visible `bases`, failing when a `TRADE_CATEGORY_NAMES` type has no base, as
    /// upstream's `canModSpawnForItemCategory` does.
    pub(super) fn build(bases: &[BaseItemDef]) -> Result<Self, String> {
        let mut bases_for_type: HashMap<String, Vec<BaseTagSets>> = HashMap::new();
        for base in bases {
            if base.hidden || base.item_type.is_empty() {
                continue;
            }
            let tags: HashSet<String> = base.tags.iter().cloned().collect();
            let influence_tags: HashSet<String> = base.influence_tags.values().cloned().collect();
            bases_for_type
                .entry(base.item_type.clone())
                .or_default()
                .push(BaseTagSets {
                    tags: tags.clone(),
                    influence_tags: influence_tags.clone(),
                });
            if let Some(sub) = &base.sub_type {
                bases_for_type
                    .entry(format!("{}: {sub}", base.item_type))
                    .or_default()
                    .push(BaseTagSets {
                        tags,
                        influence_tags,
                    });
            }
        }
        for &(category, type_names) in TRADE_CATEGORY_NAMES {
            if let Some(missing) = type_names
                .iter()
                .find(|name| !bases_for_type.contains_key(**name))
            {
                return Err(format!(
                    "trade category {category} type '{missing}' has no visible base"
                ));
            }
        }
        Ok(Self { bases_for_type })
    }

    pub(super) fn can_mod_spawn(&self, m: &super::ModInput<'_>, category: &str) -> bool {
        let Some(&(_, type_names)) = TRADE_CATEGORY_NAMES
            .iter()
            .find(|(cat, _)| *cat == category)
        else {
            return false;
        };
        type_names
            .iter()
            .any(|&item_type| self.can_spawn_on_type(m, item_type))
    }

    fn can_spawn_on_type(&self, m: &super::ModInput<'_>, item_type: &str) -> bool {
        if let Some(crafted) = m.crafted_types {
            return crafted.get(item_type).copied().unwrap_or(false);
        }
        if m.weight_key.is_empty() {
            return false;
        }
        self.bases_for_type
            .get(item_type)
            .is_some_and(|bases| bases.iter().any(|base| spawn_weight(base, m) > 0.0))
    }
}

/// Evaluates `ItemClass:GetModSpawnWeight` with all influences enabled.
fn spawn_weight(base: &BaseTagSets, m: &super::ModInput<'_>) -> f64 {
    let mut weight = 0.0;
    let is_elevated = m.affix.contains("Elevated");
    for (key, &val) in m.weight_key.iter().zip(m.weight_val) {
        let has_inf = base.influence_tags.contains(key);
        if base.tags.contains(key) || has_inf {
            weight = if has_inf && is_elevated {
                1000.0
            } else {
                f64::from(val)
            };
            break;
        }
    }
    for (key, &mult) in m.weight_multiplier_key.iter().zip(m.weight_multiplier_val) {
        if base.tags.contains(key) || base.influence_tags.contains(key) {
            weight = weight * f64::from(mult) / 100.0;
            break;
        }
    }
    weight
}

pub(super) fn regular_item_mask() -> BTreeSet<&'static str> {
    TRADE_CATEGORY_NAMES
        .iter()
        .map(|(cat, _)| *cat)
        .filter(|cat| !matches!(*cat, "Flask" | "AbyssJewel" | "BaseJewel" | "AnyJewel"))
        .collect()
}

pub(super) fn collect_trade_categories_for_type(mask: &mut BTreeSet<&'static str>, cat: &str) {
    for &(trade_name, type_names) in TRADE_CATEGORY_NAMES {
        if trade_name == cat || type_names.contains(&cat) {
            mask.insert(trade_name);
        }
    }
}

pub(super) fn base_trade_categories(
    base: &BaseItemDef,
    include_subtype: bool,
) -> BTreeSet<&'static str> {
    let entry_name = match (include_subtype, &base.sub_type) {
        (true, Some(sub)) => format!("{}: {sub}", base.item_type),
        _ => base.item_type.clone(),
    };
    let mut mask = BTreeSet::new();
    for &(trade_name, type_names) in TRADE_CATEGORY_NAMES {
        if type_names.contains(&entry_name.as_str()) {
            mask.insert(trade_name);
        }
    }
    mask
}

/// Maps `PoE` 1 crafting bench item types (`BTreeMap`) to whether a base type can be crafted.
pub(super) type CraftedTypes = BTreeMap<&'static str, bool>;
