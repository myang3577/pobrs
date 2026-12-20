//! Field-by-field comparison of extracted vs upstream base items.

use std::collections::BTreeMap;

use pob_core::Game;
use serde::Serialize;

use crate::game_data::{ArmorStats, BaseItemDef, FlaskStats, TinctureStats, WeaponStats};

/// One field difference on a single item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldDiff {
    /// Field path (for example `implicit`, `weapon.phys_min`, `tags`).
    pub field: String,
    /// Value produced by the game-file extractor.
    pub extracted: String,
    /// Value produced by upstream's export.
    pub upstream: String,
}

/// All differences for one item ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemDiff {
    /// Whether the item is missing from extracted, extra in extracted, or changed in fields.
    pub kind: String,
    /// Field-by-field differences (empty for missing/extra items).
    pub fields: Vec<FieldDiff>,
}

/// Ledger entry ID of a base item: `poe2/bases/<base_id>` or `poe1/bases/<name>`.
#[must_use]
pub(super) fn base_entry_id(game: Game, base: &BaseItemDef) -> String {
    let key = match game {
        Game::Poe2 => base.base_id.as_deref().unwrap_or(&base.name),
        Game::Poe1 => &base.name,
    };
    format!("{game}/bases/{key}")
}

/// Compares `extracted` and `upstream` base items field by field, returning differences keyed by
/// ledger entry ID.
#[must_use]
pub fn compare_bases(
    game: Game,
    extracted: &[BaseItemDef],
    upstream: &[BaseItemDef],
) -> BTreeMap<String, ItemDiff> {
    let ext_map: BTreeMap<String, &BaseItemDef> = extracted
        .iter()
        .map(|base| (base_entry_id(game, base), base))
        .collect();
    let up_map: BTreeMap<String, &BaseItemDef> = upstream
        .iter()
        .map(|base| (base_entry_id(game, base), base))
        .collect();

    let mut diffs = BTreeMap::new();
    for (id, up_base) in &up_map {
        match ext_map.get(id) {
            None => {
                diffs.insert(
                    id.clone(),
                    ItemDiff {
                        kind: "missing_in_extracted".to_owned(),
                        fields: Vec::new(),
                    },
                );
            }
            Some(ext_base) => {
                let fields = diff_base_fields(ext_base, up_base);
                if !fields.is_empty() {
                    diffs.insert(
                        id.clone(),
                        ItemDiff {
                            kind: "field_mismatch".to_owned(),
                            fields,
                        },
                    );
                }
            }
        }
    }
    for id in ext_map.keys() {
        if !up_map.contains_key(id) {
            diffs.insert(
                id.clone(),
                ItemDiff {
                    kind: "extra_in_extracted".to_owned(),
                    fields: Vec::new(),
                },
            );
        }
    }
    diffs
}

fn diff_base_fields(ext: &BaseItemDef, up: &BaseItemDef) -> Vec<FieldDiff> {
    let mut diffs = Vec::new();
    cmp_eq(&mut diffs, "name", &ext.name, &up.name);
    cmp_eq(&mut diffs, "base_id", &ext.base_id, &up.base_id);
    cmp_eq(&mut diffs, "item_type", &ext.item_type, &up.item_type);
    cmp_eq(&mut diffs, "sub_type", &ext.sub_type, &up.sub_type);
    cmp_eq(
        &mut diffs,
        "socket_limit",
        &ext.socket_limit,
        &up.socket_limit,
    );
    cmp_eq(&mut diffs, "tags", &ext.tags, &up.tags);
    cmp_eq(
        &mut diffs,
        "influence_tags",
        &ext.influence_tags,
        &up.influence_tags,
    );
    cmp_eq(&mut diffs, "implicit", &ext.implicit, &up.implicit);
    cmp_eq(
        &mut diffs,
        "implicit_mod_types",
        &ext.implicit_mod_types,
        &up.implicit_mod_types,
    );
    cmp_opt_f64(&mut diffs, "spirit", ext.spirit, up.spirit);
    cmp_eq(&mut diffs, "charm_limit", &ext.charm_limit, &up.charm_limit);
    cmp_opt_f64(&mut diffs, "quality", ext.quality, up.quality);
    cmp_eq(&mut diffs, "req_level", &ext.req_level, &up.req_level);
    cmp_eq(&mut diffs, "req_str", &ext.req_str, &up.req_str);
    cmp_eq(&mut diffs, "req_dex", &ext.req_dex, &up.req_dex);
    cmp_eq(&mut diffs, "req_int", &ext.req_int, &up.req_int);
    cmp_eq(&mut diffs, "hidden", &ext.hidden, &up.hidden);
    cmp_eq(
        &mut diffs,
        "granted_skills_have_no_reservation",
        &ext.granted_skills_have_no_reservation,
        &up.granted_skills_have_no_reservation,
    );
    diff_weapon(&mut diffs, ext.weapon.as_ref(), up.weapon.as_ref());
    diff_armor(&mut diffs, ext.armor.as_ref(), up.armor.as_ref());
    diff_flask(&mut diffs, "flask", ext.flask.as_ref(), up.flask.as_ref());
    diff_flask(&mut diffs, "charm", ext.charm.as_ref(), up.charm.as_ref());
    diff_tincture(&mut diffs, ext.tincture.as_ref(), up.tincture.as_ref());
    cmp_eq(
        &mut diffs,
        "flavour_text",
        &ext.flavour_text,
        &up.flavour_text,
    );
    diffs
}

fn diff_weapon(diffs: &mut Vec<FieldDiff>, ext: Option<&WeaponStats>, up: Option<&WeaponStats>) {
    match (ext, up) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            cmp_f64(diffs, "weapon.phys_min", a.phys_min, b.phys_min);
            cmp_f64(diffs, "weapon.phys_max", a.phys_max, b.phys_max);
            cmp_f64(diffs, "weapon.fire_min", a.fire_min, b.fire_min);
            cmp_f64(diffs, "weapon.fire_max", a.fire_max, b.fire_max);
            cmp_f64(diffs, "weapon.cold_min", a.cold_min, b.cold_min);
            cmp_f64(diffs, "weapon.cold_max", a.cold_max, b.cold_max);
            cmp_f64(
                diffs,
                "weapon.lightning_min",
                a.lightning_min,
                b.lightning_min,
            );
            cmp_f64(
                diffs,
                "weapon.lightning_max",
                a.lightning_max,
                b.lightning_max,
            );
            cmp_f64(diffs, "weapon.chaos_min", a.chaos_min, b.chaos_min);
            cmp_f64(diffs, "weapon.chaos_max", a.chaos_max, b.chaos_max);
            cmp_f64(
                diffs,
                "weapon.crit_chance_base",
                a.crit_chance_base,
                b.crit_chance_base,
            );
            cmp_f64(
                diffs,
                "weapon.attack_rate_base",
                a.attack_rate_base,
                b.attack_rate_base,
            );
            cmp_f64(diffs, "weapon.range", a.range, b.range);
            cmp_opt_f64(
                diffs,
                "weapon.reload_time_base",
                a.reload_time_base,
                b.reload_time_base,
            );
        }
        _ => cmp_eq(diffs, "weapon", &ext, &up),
    }
}

fn diff_armor(diffs: &mut Vec<FieldDiff>, ext: Option<&ArmorStats>, up: Option<&ArmorStats>) {
    match (ext, up) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            cmp_f64(diffs, "armour.armour_min", a.armor_min, b.armor_min);
            cmp_f64(diffs, "armour.armour_max", a.armor_max, b.armor_max);
            cmp_f64(diffs, "armour.evasion_min", a.evasion_min, b.evasion_min);
            cmp_f64(diffs, "armour.evasion_max", a.evasion_max, b.evasion_max);
            cmp_f64(
                diffs,
                "armour.energy_shield_min",
                a.energy_shield_min,
                b.energy_shield_min,
            );
            cmp_f64(
                diffs,
                "armour.energy_shield_max",
                a.energy_shield_max,
                b.energy_shield_max,
            );
            cmp_f64(diffs, "armour.ward_min", a.ward_min, b.ward_min);
            cmp_f64(diffs, "armour.ward_max", a.ward_max, b.ward_max);
            cmp_f64(diffs, "armour.block_chance", a.block_chance, b.block_chance);
            cmp_f64(
                diffs,
                "armour.movement_penalty",
                a.movement_penalty,
                b.movement_penalty,
            );
        }
        _ => cmp_eq(diffs, "armour", &ext, &up),
    }
}

fn diff_flask(
    diffs: &mut Vec<FieldDiff>,
    prefix: &str,
    ext: Option<&FlaskStats>,
    up: Option<&FlaskStats>,
) {
    match (ext, up) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            cmp_f64(diffs, &format!("{prefix}.life"), a.life, b.life);
            cmp_f64(diffs, &format!("{prefix}.mana"), a.mana, b.mana);
            cmp_f64(diffs, &format!("{prefix}.duration"), a.duration, b.duration);
            cmp_f64(
                diffs,
                &format!("{prefix}.charges_used"),
                a.charges_used,
                b.charges_used,
            );
            cmp_f64(
                diffs,
                &format!("{prefix}.charges_max"),
                a.charges_max,
                b.charges_max,
            );
            cmp_eq(diffs, &format!("{prefix}.buff"), &a.buff, &b.buff);
        }
        _ => cmp_eq(diffs, prefix, &ext, &up),
    }
}

fn diff_tincture(
    diffs: &mut Vec<FieldDiff>,
    ext: Option<&TinctureStats>,
    up: Option<&TinctureStats>,
) {
    match (ext, up) {
        (None, None) => {}
        (Some(a), Some(b)) => {
            cmp_f64(diffs, "tincture.mana_burn", a.mana_burn, b.mana_burn);
            cmp_f64(diffs, "tincture.cooldown", a.cooldown, b.cooldown);
        }
        _ => cmp_eq(diffs, "tincture", &ext, &up),
    }
}

fn cmp_eq<T: PartialEq + std::fmt::Debug>(
    diffs: &mut Vec<FieldDiff>,
    field: &str,
    ext: &T,
    up: &T,
) {
    if ext != up {
        diffs.push(FieldDiff {
            field: field.to_owned(),
            extracted: format!("{ext:?}"),
            upstream: format!("{up:?}"),
        });
    }
}

fn float_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

fn cmp_f64(diffs: &mut Vec<FieldDiff>, field: &str, ext: f64, up: f64) {
    if !float_eq(ext, up) {
        diffs.push(FieldDiff {
            field: field.to_owned(),
            extracted: ext.to_string(),
            upstream: up.to_string(),
        });
    }
}

fn cmp_opt_f64(diffs: &mut Vec<FieldDiff>, field: &str, ext: Option<f64>, up: Option<f64>) {
    let matches = match (ext, up) {
        (None, None) => true,
        (Some(a), Some(b)) => float_eq(a, b),
        _ => false,
    };
    if !matches {
        diffs.push(FieldDiff {
            field: field.to_owned(),
            extracted: format!("{ext:?}"),
            upstream: format!("{up:?}"),
        });
    }
}

#[cfg(test)]
pub(super) fn test_ring_base(
    id: &str,
    name: &str,
    req_level: u32,
    implicit: Option<&str>,
) -> Result<BaseItemDef, String> {
    serde_json::from_value(serde_json::json!({
        "name": name,
        "base_id": id,
        "item_type": "Ring",
        "sub_type": null,
        "socket_limit": null,
        "tags": ["default", "ring"],
        "implicit": implicit,
        "implicit_mod_types": if implicit.is_some() { vec![vec!["life"]] } else { vec![] },
        "req_level": req_level,
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "hidden": false,
        "granted_skills_have_no_reservation": false,
        "weapon": null,
        "armour": null,
        "flask": null,
        "charm": null,
        "tincture": null
    }))
    .map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_field_missing_and_extra_differences() -> Result<(), String> {
        let up_a = test_ring_base(
            "Metadata/Items/Rings/Ring1",
            "Iron Ring",
            0,
            Some("+10 to Life"),
        )?;
        let up_b = test_ring_base(
            "Metadata/Items/Rings/Ring2",
            "Coral Ring",
            0,
            Some("+20 to Life"),
        )?;
        let ext_a = test_ring_base(
            "Metadata/Items/Rings/Ring1",
            "Iron Ring",
            0,
            Some("+12 to Life"),
        )?;
        let ext_c = test_ring_base(
            "Metadata/Items/Rings/Ring3",
            "Ruby Ring",
            0,
            Some("+30% Fire"),
        )?;

        let diffs = compare_bases(Game::Poe2, &[ext_a, ext_c], &[up_a, up_b]);
        assert_eq!(diffs.len(), 3);
        assert_eq!(
            diffs["poe2/bases/Metadata/Items/Rings/Ring1"].fields[0].field,
            "implicit"
        );
        assert_eq!(
            diffs["poe2/bases/Metadata/Items/Rings/Ring2"].kind,
            "missing_in_extracted"
        );
        assert_eq!(
            diffs["poe2/bases/Metadata/Items/Rings/Ring3"].kind,
            "extra_in_extracted"
        );
        Ok(())
    }
}
