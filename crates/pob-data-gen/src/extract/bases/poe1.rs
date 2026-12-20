//! `PoE` 1 base item extraction rules, ported from upstream `PathOfBuilding`
//! `src/Export/Scripts/bases.lua`.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::csd::StatDescriptorTable;
use super::csd_format::{StatRange, describe_stats, lua_round};
use super::poe1_granted::Poe1ExtraLookups;
use super::shared::{
    BaseEmitter, CommonTables, PreparedBase, RuleState, base_def_shell, read_mod_implicit_tags,
    read_mod_stats,
};
use crate::extract::tables::{
    col_int, col_int_list, col_key, col_key_list, col_str, index_by_key, index_by_str,
    read_optional_table, read_table,
};
use crate::game_data::{ArmorStats, BaseItemDef, FlaskStats, TinctureStats, WeaponStats};

const INFLUENCE_SUFFIXES: [&str; 8] = [
    "shaper",
    "elder",
    "adjudicator",
    "basilisk",
    "crusader",
    "eyrie",
    "cleansing",
    "tangle",
];

struct Poe1Tables {
    common: CommonTables,
    tinctures: Option<DatTable>,
    tincture_by_base: HashMap<usize, usize>,
    attr_reqs: DatTable,
    attr_by_base_id: HashMap<String, usize>,
    flavour_text: Option<DatTable>,
    extra: Poe1ExtraLookups,
}

impl Poe1Tables {
    fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let common = CommonTables::load(files, schema, Game::Poe1)?;
        let tinctures = read_optional_table(files, schema, Game::Poe1, "Tinctures")?;
        let tincture_by_base = match &tinctures {
            Some(table) => index_by_key(table, "BaseItemType")?,
            None => HashMap::new(),
        };
        let attr_reqs = read_table(files, schema, Game::Poe1, "ComponentAttributeRequirements")?;
        let attr_by_base_id = index_by_str(&attr_reqs, "BaseItemType")?;
        let flavour_text = read_optional_table(files, schema, Game::Poe1, "FlavourText")?;
        let extra = Poe1ExtraLookups::load(files, schema, &common.base_items)?;
        Ok(Self {
            common,
            tinctures,
            tincture_by_base,
            attr_reqs,
            attr_by_base_id,
            flavour_text,
            extra,
        })
    }
}

pub(super) struct Poe1Emitter<'a> {
    tables: Poe1Tables,
    stat_desc: &'a StatDescriptorTable,
}

impl<'a> Poe1Emitter<'a> {
    pub(super) fn load(
        files: &GameFiles,
        schema: &SpecSchema,
        stat_desc: &'a StatDescriptorTable,
    ) -> Result<Self, String> {
        Ok(Self {
            tables: Poe1Tables::load(files, schema)?,
            stat_desc,
        })
    }
}

impl BaseEmitter for Poe1Emitter<'_> {
    fn common(&self) -> &CommonTables {
        &self.tables.common
    }

    fn one_hand_sword_type(&self) -> &'static str {
        "One Handed Sword"
    }

    fn should_skip_match(&self, id: &str) -> bool {
        id.contains("Royale")
    }

    fn build_base(
        &mut self,
        state: &RuleState,
        prepared: PreparedBase,
    ) -> Result<Option<(String, BaseItemDef)>, String> {
        let tables = &self.tables;
        let Some(row) = tables.common.base_items.row(prepared.row_idx) else {
            return Ok(None);
        };
        let tags: Vec<String> = tables
            .common
            .base_and_it_tags(row, &prepared.it_data.tags)?
            .into_iter()
            .collect();
        let (implicit, implicit_mod_types) =
            build_implicits(tables, self.stat_desc, &prepared.implicit_mod_keys)?;
        let weapon = build_weapon(tables, prepared.row_idx)?;
        let armor = build_armor(tables, prepared.row_idx)?;
        let flask = build_flask(tables, self.stat_desc, prepared.row_idx, &prepared.base_id)?;
        let tincture = build_tincture(tables, prepared.row_idx)?;
        let req_level = tables.common.compute_req_level(
            row,
            &prepared.implicit_mod_keys,
            weapon.is_some() || armor.is_some(),
            flask.is_some() || tincture.is_some(),
        )?;
        let (req_str, req_dex, req_int) = read_attr_reqs(tables, &prepared.base_id)?;
        let hidden =
            state.force_hide && !prepared.base_id.contains("Talisman") && !state.force_show;

        // PoE 1 keys bases by display name; later entries overwrite earlier ones.
        let key = prepared.name.clone();
        let mut base = base_def_shell(
            state,
            &prepared.base_id,
            prepared.name,
            tags,
            (req_level, req_str, req_dex, req_int),
            hidden,
        );
        base.influence_tags = state
            .influence_base_tag
            .as_deref()
            .map_or_else(BTreeMap::new, build_influence_tags);
        base.implicit = implicit;
        base.implicit_mod_types = implicit_mod_types;
        base.weapon = weapon;
        base.armor = armor;
        base.flask = flask;
        base.tincture = tincture;
        base.flavour_text = read_flavour_text(tables, row)?;
        Ok(Some((key, base)))
    }
}

fn build_influence_tags(prefix: &str) -> BTreeMap<String, String> {
    INFLUENCE_SUFFIXES
        .iter()
        .map(|&suffix| (suffix.to_owned(), format!("{prefix}_{suffix}")))
        .collect()
}

fn build_implicits(
    tables: &Poe1Tables,
    stat_desc: &StatDescriptorTable,
    implicit_mod_keys: &[usize],
) -> Result<(Option<String>, Vec<Vec<String>>), String> {
    let mut implicit_lines = Vec::new();
    let mut implicit_mod_types = Vec::new();
    for &mod_key in implicit_mod_keys {
        let Some(mod_row) = tables.common.mods.row(mod_key) else {
            continue;
        };
        let buff_skip = tables
            .extra
            .buff_template_stats(mod_row, &tables.common.stats)?;
        let mod_stats = read_mod_stats(mod_row, &tables.common.stats, &buff_skip)?;
        let mut described = describe_stats(stat_desc, &mod_stats, &tables.extra.formatters);
        let granted = tables.extra.describe_granted_effects(
            stat_desc,
            &tables.common.stats,
            mod_row,
            &mod_stats,
        )?;
        for (line, order) in granted {
            let pos = described
                .orders
                .iter()
                .position(|&existing| existing > order)
                .unwrap_or(described.orders.len());
            described.lines.insert(pos, line);
            described.orders.insert(pos, order);
        }
        let mod_tags = read_mod_implicit_tags(mod_row, &tables.common.tags)?;
        for line in described.lines {
            implicit_lines.push(line);
            implicit_mod_types.push(mod_tags.clone());
        }
    }
    Ok((
        (!implicit_lines.is_empty()).then(|| implicit_lines.join("\n")),
        implicit_mod_types,
    ))
}

fn build_weapon(tables: &Poe1Tables, row_idx: usize) -> Result<Option<WeaponStats>, String> {
    let Some(row) = tables.common.weapon_row(row_idx) else {
        return Ok(None);
    };
    let speed = f64::from(col_int(row, "Speed")?);
    Ok(Some(WeaponStats {
        phys_min: f64::from(col_int(row, "DamageMin")?),
        phys_max: f64::from(col_int(row, "DamageMax")?),
        fire_min: 0.0,
        fire_max: 0.0,
        cold_min: 0.0,
        cold_max: 0.0,
        lightning_min: 0.0,
        lightning_max: 0.0,
        chaos_min: 0.0,
        chaos_max: 0.0,
        crit_chance_base: f64::from(col_int(row, "CritChance")?) / 100.0,
        attack_rate_base: lua_round(1000.0 / speed, Some(2)),
        range: f64::from(col_int(row, "Range")?),
        reload_time_base: None,
    }))
}

fn build_armor(tables: &Poe1Tables, row_idx: usize) -> Result<Option<ArmorStats>, String> {
    let Some(row) = tables.common.armor_row(row_idx) else {
        return Ok(None);
    };
    let min_max = |min_col: &str, max_col: &str| -> Result<(f64, f64), String> {
        let lo = col_int(row, min_col)?;
        if lo > 0 {
            Ok((f64::from(lo), f64::from(col_int(row, max_col)?)))
        } else {
            Ok((0.0, 0.0))
        }
    };
    let (armor_min, armor_max) = min_max("ArmourMin", "ArmourMax")?;
    let (evasion_min, evasion_max) = min_max("EvasionMin", "EvasionMax")?;
    let (energy_shield_min, energy_shield_max) = min_max("EnergyShieldMin", "EnergyShieldMax")?;
    let (ward_min, ward_max) = min_max("WardMin", "WardMax")?;
    let raw_penalty = col_int(row, "MovementPenalty")?;
    Ok(Some(ArmorStats {
        armor_min,
        armor_max,
        evasion_min,
        evasion_max,
        energy_shield_min,
        energy_shield_max,
        ward_min,
        ward_max,
        block_chance: tables.common.shield_block(row_idx)?,
        movement_penalty: if raw_penalty == 0 {
            0.0
        } else {
            -f64::from(raw_penalty)
        },
    }))
}

fn build_flask(
    tables: &Poe1Tables,
    stat_desc: &StatDescriptorTable,
    row_idx: usize,
    base_id: &str,
) -> Result<Option<FlaskStats>, String> {
    let Some(flask_row) = tables
        .common
        .flask_by_base
        .get(&row_idx)
        .and_then(|&idx| tables.common.flasks.row(idx))
    else {
        return Ok(None);
    };
    let (life, mana, duration, charges_used, charges_max) =
        tables.common.flask_vitals(flask_row, base_id)?;
    let buff = match col_key(flask_row, "Buff")?.and_then(|k| tables.common.buff_defs.row(k)) {
        Some(buff_row) => {
            let mut buff_stats = HashMap::new();
            let mags = col_int_list(flask_row, "BuffMagnitudes")?;
            for (i, stat_key) in col_key_list(buff_row, "Stats")?.into_iter().enumerate() {
                if let Some(stat_row) = tables.common.stats.row(stat_key)
                    && let Some(&mag) = mags.get(i)
                {
                    let v = f64::from(mag);
                    buff_stats.insert(col_str(stat_row, "Id")?, StatRange { min: v, max: v });
                }
            }
            for stat_key in col_key_list(buff_row, "GrantedFlags")? {
                if let Some(stat_row) = tables.common.stats.row(stat_key) {
                    buff_stats.insert(col_str(stat_row, "Id")?, StatRange { min: 1.0, max: 1.0 });
                }
            }
            describe_stats(stat_desc, &buff_stats, &tables.extra.formatters).lines
        }
        None => Vec::new(),
    };
    Ok(Some(FlaskStats {
        life,
        mana,
        duration,
        charges_used,
        charges_max,
        buff,
    }))
}

fn build_tincture(tables: &Poe1Tables, row_idx: usize) -> Result<Option<TinctureStats>, String> {
    let Some(row) = tables.tinctures.as_ref().and_then(|table| {
        tables
            .tincture_by_base
            .get(&row_idx)
            .and_then(|&i| table.row(i))
    }) else {
        return Ok(None);
    };
    Ok(Some(TinctureStats {
        mana_burn: f64::from(col_int(row, "ManaBurn")?) / 1000.0,
        cooldown: f64::from(col_int(row, "CoolDown")?) / 1000.0,
    }))
}

fn read_attr_reqs(tables: &Poe1Tables, base_id: &str) -> Result<(u32, u32, u32), String> {
    let Some(attr) = tables
        .attr_by_base_id
        .get(base_id)
        .and_then(|&idx| tables.attr_reqs.row(idx))
    else {
        return Ok((0, 0, 0));
    };
    Ok((
        u32::try_from(col_int(attr, "Str")?.max(0)).unwrap_or(0),
        u32::try_from(col_int(attr, "Dex")?.max(0)).unwrap_or(0),
        u32::try_from(col_int(attr, "Int")?.max(0)).unwrap_or(0),
    ))
}

fn read_flavour_text(tables: &Poe1Tables, row: DatRow<'_>) -> Result<Vec<String>, String> {
    let Some(flavour_table) = tables.flavour_text.as_ref() else {
        return Ok(Vec::new());
    };
    let Some(flavour_row) = col_key(row, "FlavourTextKey")?.and_then(|key| flavour_table.row(key))
    else {
        return Ok(Vec::new());
    };
    let raw = col_str(flavour_row, "Text")?;
    Ok(clean_and_split_flavour_text(&raw))
}

/// Ports upstream `bases.lua` `cleanAndSplit` for `FlavourText.Text`.
fn clean_and_split_flavour_text(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n").replace("<default>", "\n^8");
    let mut lines: Vec<String> = Vec::new();
    for part in normalized.split('\n') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = strip_angle_tags(&unwrap_braces(trimmed));
        let line = cleaned.trim();
        if line.starts_with("^8") && lines.last().is_none_or(|prev| !prev.is_empty()) {
            lines.push(String::new());
        }
        if !line.is_empty() {
            lines.push(line.to_owned());
        }
    }
    lines
}

fn unwrap_braces(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            out.push_str(&after_open[..close]);
            rest = &after_open[close + 1..];
        } else {
            out.push('{');
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

fn strip_angle_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find("<<") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        if let Some(close) = after_open.find(">>") {
            rest = &after_open[close + 2..];
        } else {
            out.push_str("<<");
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_and_splits_flavour_text_like_upstream() {
        let raw = "  {First} <<skip>> line \r\n\r\n<default>Note line\n  <<only>>  ";
        assert_eq!(
            clean_and_split_flavour_text(raw),
            vec!["First  line", "", "^8Note line"]
        );
    }
}
