//! Miscellaneous character, flask, charm, spec, requirement, and ailment cap outputs
//! (`CalcPerform.lua`, `CalcDefence.lua`, and `Calcs.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModStore, ModTag, ModType, ModValue};

use super::{cfg, modifier};
use crate::calc::breakdown::calcs::defense as calcs;
use crate::calc::breakdown::calcs::defense::attributes::RequirementRow as Row;
use crate::calc::config::{has_condition, shock_stack_count};
use crate::calc::items::ItemRequirement;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

fn sum(env: &Env, name: &str) -> f64 {
    env.db.sum(ModType::Base, &[name], &cfg())
}

fn inc(env: &Env, name: &str) -> f64 {
    env.db.sum(ModType::Inc, &[name], &cfg())
}

fn flag(env: &Env, name: &str) -> bool {
    env.db.flag(&[name], &cfg())
}

fn on_block_and_suppress(env: &Env, out: &mut CalcOutput) {
    let cannot_life = flag(env, "CannotRecoverLifeOutsideLeech");
    out.set(
        "LifeOnBlock",
        if cannot_life {
            0.0
        } else {
            sum(env, "LifeOnBlock")
        },
    );
    out.set(
        "LifeOnSuppress",
        if cannot_life {
            0.0
        } else {
            sum(env, "LifeOnSuppress")
        },
    );
    for name in [
        "ManaOnBlock",
        "WardOnBlock",
        "EnergyShieldOnBlock",
        "EnergyShieldOnSpellBlock",
        "EnergyShieldOnSuppress",
    ] {
        out.set(name, sum(env, name));
    }
}

fn nightguard_and_tribute(env: &Env, out: &mut CalcOutput) {
    let nightguard = sum(env, "Nightguard") * (1.0 + inc(env, "Nightguard") / 100.0);
    let reserved = sum(env, "ReservedNightguard").min(nightguard);
    out.set("Nightguard", nightguard);
    out.set("ReservedNightguard", reserved);
    out.set("UnreservedNightguard", nightguard - reserved);

    out.set("Devotion", sum(env, "Devotion"));
    out.set("Tribute", sum(env, "Tribute"));
}

fn passive_spec(env: &Env, out: &mut CalcOutput) {
    out.set("ExtraPoints", sum(env, "ExtraPoints"));
    out.set("WeaponSetPassivePoints", sum(env, "WeaponSetPassivePoints"));
    out.set(
        "PassivePointsToWeaponSetPoints",
        sum(env, "PassivePointsToWeaponSetPoints"),
    );

    // Upstream `Calcs.lua:583` uses nil cfg for `Spec:LifeInc` and `source = "Tree"` for the rest.
    out.set("Spec:LifeInc", inc(env, "Life"));
    // The config conditions are `Condition:<Name>` flags of source `Config`. A query with a source
    // filter does not see them, but it still sees the runtime conditions.
    let tree_cfg = EvalConfig {
        source: Some("Tree".to_owned()),
        ..EvalConfig::default()
    };
    for (out_key, names) in [
        ("Spec:ManaInc", &["Mana"][..]),
        ("Spec:ArmourInc", &["Armour", "ArmourAndEvasion"]),
        ("Spec:EvasionInc", &["Evasion", "ArmourAndEvasion"]),
        ("Spec:EnergyShieldInc", &["EnergyShield"]),
    ] {
        out.set(out_key, env.db.sum(ModType::Inc, names, &tree_cfg));
    }
}

/// Sum without the modifiers of skill buffs and auras. Upstream reads the flask charge generation
/// (`CalcPerform.lua:1593`) before it applies the global effects of the skills.
fn sum_before_global_effects(env: &Env, name: &str) -> f64 {
    env.db
        .tabulate(Some(ModType::Base), &[name], &cfg())
        .iter()
        .filter(|entry| {
            !entry
                .source_mod
                .tags
                .iter()
                .any(|tag| matches!(tag, ModTag::GlobalEffect { .. }))
        })
        .filter_map(|entry| entry.value.as_number())
        .sum()
}

/// Increases of a stat, with the modifiers of flasks and charms that apply to the player.
fn inc_on_player(env: &Env, name: &str) -> f64 {
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    env.db.sum(ModType::Inc, &[name], &player_cfg)
}

fn flasks_charms_and_loot(env: &Env, out: &mut CalcOutput) {
    let base_charges = sum_before_global_effects(env, "FlaskChargesGenerated");
    out.set("FlaskEffect", inc_on_player(env, "FlaskEffect"));
    out.set("FlaskChargeGen", base_charges);
    out.set(
        "LifeFlaskChargeGen",
        base_charges + sum_before_global_effects(env, "LifeFlaskChargesGenerated"),
    );
    out.set(
        "ManaFlaskChargeGen",
        base_charges + sum_before_global_effects(env, "ManaFlaskChargesGenerated"),
    );
    out.set(
        "UtilityFlaskChargeGen",
        base_charges + sum_before_global_effects(env, "UtilityFlaskChargesGenerated"),
    );

    let (charm_limit, empty_charms) = super::super::defense::charm_limits(env);
    out.set("CharmEffect", inc_on_player(env, "CharmEffect"));
    out.set("CharmLimit", charm_limit);
    out.set("EmptyCharms", empty_charms);
    let norm_qty = inc(env, "LootQuantityNormalEnemies");
    out.set(
        "LootQuantityNormalEnemies",
        if norm_qty > 0.0 {
            norm_qty + inc(env, "LootQuantity")
        } else {
            0.0
        },
    );
    let magic_rar = inc(env, "LootRarityMagicEnemies");
    out.set(
        "LootRarityMagicEnemies",
        if magic_rar > 0.0 {
            magic_rar + env.loot_rarity_inc
        } else {
            0.0
        },
    );
    out.set(
        "EffectiveLootRarityMod",
        (1.0 + env.loot_rarity_inc / 100.0) * env.db.more(&["LootRarity"], &cfg()),
    );
}

fn reqs_warcry_and_ailment_state(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    out.set("WarcryPower", super::super::defense::warcry_power(env));

    let max_chill = match env.db.override_val(&["ChillMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.game_constants.chill_max_effect + sum(env, "ChillMax"),
    };
    let max_shock = match env.db.override_val(&["ShockMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => 100.0 + sum(env, "ShockMax"),
    };
    out.set("MaximumChill", max_chill);
    out.set("MaximumShock", max_shock);
    out.set("CurrentChill", env.current_ailments.chill);
    out.set("CurrentShock", env.current_ailments.shock);
    if flag(env, "ShockCanStack") {
        out.set("ShockStackCount", shock_stack_count(env, &cfg()));
    }
}

/// Emits weapon base stats and item/gem attribute requirements before defense calculation. A minion
/// has base stats only for a weapon that is an item.
pub(in crate::calc) fn emit_pre_defense_gear(env: &mut Env, out: &mut CalcOutput) {
    if env.is_minion {
        if has_condition(env, "UsingMartialWeapon", &EvalConfig::default()) {
            emit_weapon_base_stats(env, out);
        }
        return;
    }
    emit_weapon_base_stats(env, out);
    if let Some(recovery) = env.gear.life_flask_recovery {
        env.db.state.set_stat("LifeFlaskRecovery", recovery);
    }
    emit_requirements(env, out);
}

fn emit_weapon_base_stats(env: &mut Env, out: &mut CalcOutput) {
    use crate::calc::items::WEAPON_DAMAGE;
    let weapons = [(1, env.gear.weapon.clone()), (2, env.gear.offhand.clone())];
    for (slot_num, maybe_weapon) in weapons {
        let Some(weapon) = maybe_weapon else {
            continue;
        };
        for (idx, kind) in WEAPON_DAMAGE.iter().enumerate() {
            let Some(&(min, max)) = weapon.damage.get(idx) else {
                continue;
            };
            if idx == 0 || min > 0.0 || max > 0.0 {
                let min_key = format!("{kind}MinOnWeapon {slot_num}");
                let max_key = format!("{kind}MaxOnWeapon {slot_num}");
                out.set(&min_key, min);
                out.set(&max_key, max);
                env.db.state.set_stat(&min_key, min);
                env.db.state.set_stat(&max_key, max);
            }
        }
        let acc_key = format!("AccuracyOnWeapon {slot_num}");
        out.set(&acc_key, weapon.accuracy);
        env.db.state.set_stat(&acc_key, weapon.accuracy);
    }
}

fn emit_requirements(env: &mut Env, out: &mut CalcOutput) {
    let req_mult_item = modifier(
        env,
        &[
            "GlobalAttributeRequirements",
            "GlobalItemAttributeRequirements",
        ],
    );
    let req_mult_gem = modifier(
        env,
        &[
            "GlobalAttributeRequirements",
            "GlobalGemAttributeRequirements",
        ],
    );
    let req_mult_weapon = modifier(
        env,
        &[
            "GlobalAttributeRequirements",
            "GlobalItemAttributeRequirements",
            "GlobalWeaponAttributeRequirements",
        ],
    );
    out.set("GlobalItemAttributeRequirements", req_mult_item);
    out.set("GlobalGemAttributeRequirements", req_mult_gem);
    out.set("GlobalWeaponAttributeRequirements", req_mult_weapon);

    let ctx = ReqCtx {
        item_mult: req_mult_item,
        gem_mult: req_mult_gem,
        weapon_mult: req_mult_weapon,
        player_str: out.number("Str").unwrap_or(0.0),
        highest_gem_attr: flag(env, "GemAttributeRequirementsSatisfiedByHighestAttribute").then(
            || {
                ["Str", "Dex", "Int"]
                    .into_iter()
                    .filter_map(|a| out.number(a))
                    .fold(0.0_f64, f64::max)
            },
        ),
        strength_melee: flag(env, "StrengthSatisfiesMeleeWeaponsAndSkills"),
        ignore_req: flag(env, "IgnoreAttributeRequirements"),
        ignore_main_hand_str: flag(env, "IgnoreMainHandStrRequirement"),
    };
    for (idx, attr) in ["Str", "Dex", "Int"].into_iter().enumerate() {
        resolve_attr_req(env, out, idx, attr, &ctx);
    }
}

struct ReqCtx {
    item_mult: f64,
    gem_mult: f64,
    weapon_mult: f64,
    player_str: f64,
    highest_gem_attr: Option<f64>,
    strength_melee: bool,
    ignore_req: bool,
    ignore_main_hand_str: bool,
}

fn item_attr_req(item: &ItemRequirement, raw: f64, attr: &str, ctx: &ReqCtx) -> f64 {
    if item.is_weapon {
        if ctx.ignore_main_hand_str && attr == "Str" && item.slot == "Weapon 1" {
            0.0
        } else {
            (raw * ctx.weapon_mult).floor()
        }
    } else {
        (raw * ctx.item_mult).floor()
    }
}

/// The highest requirement of an attribute, and the source of it: an item, a gem, or all of the
/// support gems.
#[derive(Default)]
struct MaxRequirement {
    value: f64,
    source: &'static str,
    name: String,
}

fn max_item_req(
    env: &mut Env,
    out: &mut CalcOutput,
    idx: usize,
    attr: &str,
    ctx: &ReqCtx,
) -> MaxRequirement {
    let mut max_req = MaxRequirement::default();
    for item in &env.gear.item_reqs {
        let raw = [item.str_req, item.dex_req, item.int_req][idx];
        if raw <= 0.0 {
            continue;
        }
        let req = item_attr_req(item, raw, attr, ctx);
        let slot_key = format!("{attr}RequirementsOn{}", item.slot);
        out.set(&slot_key, req);
        env.db.state.set_stat(&slot_key, req);
        let thresh = req_threshold(max_req.value, ctx, item.is_melee_weapon, attr);
        if req > thresh {
            max_req = MaxRequirement {
                value: req,
                source: "Item",
                name: item.name.clone(),
            };
        }
    }
    max_req
}

fn max_gem_req(
    env: &Env,
    mut max_req: MaxRequirement,
    idx: usize,
    attr: &str,
    ctx: &ReqCtx,
) -> MaxRequirement {
    for gem in &env.gem_reqs {
        let raw = [gem.str_req, gem.dex_req, gem.int_req][idx];
        if raw <= 0.0 {
            continue;
        }
        let req = (raw * ctx.gem_mult).floor();
        let base_thresh = ctx.highest_gem_attr.unwrap_or(max_req.value);
        let thresh = req_threshold(base_thresh, ctx, gem.is_melee, attr);
        if req > thresh {
            max_req = MaxRequirement {
                value: req,
                source: "Gem",
                name: gem.name.clone(),
            };
        }
    }
    max_req
}

fn req_threshold(base: f64, ctx: &ReqCtx, is_melee: bool, attr: &str) -> f64 {
    if ctx.strength_melee && is_melee && attr != "Str" {
        base.max(ctx.player_str)
    } else {
        base
    }
}

/// The rows of `breakdown["Req"..attr]`: every item, gem, and the support gems that require the
/// attribute (`CalcPerform.lua:2005-2023`).
fn requirement_rows(env: &Env, out: &CalcOutput, idx: usize, attr: &str, ctx: &ReqCtx) -> Vec<Row> {
    let value = out.number(attr).unwrap_or(0.0);
    let unmet =
        |req: f64, base: f64, is_melee: bool| req > req_threshold(base, ctx, is_melee, attr);
    let items = env.gear.item_reqs.iter().filter_map(|item| {
        let raw = [item.str_req, item.dex_req, item.int_req][idx];
        let req = item_attr_req(item, raw, attr, ctx);
        (raw > 0.0).then(|| Row {
            req,
            unmet: unmet(req, value, item.is_melee_weapon),
            source: "Item",
            name: item.label.clone(),
        })
    });
    let gem_value = ctx.highest_gem_attr.unwrap_or(value);
    let gems = env.gem_reqs.iter().filter_map(|gem| {
        let raw = [gem.str_req, gem.dex_req, gem.int_req][idx];
        let req = (raw * ctx.gem_mult).floor();
        (raw > 0.0).then(|| Row {
            req,
            unmet: unmet(req, gem_value, gem.is_melee),
            source: "Gem",
            name: gem.label.clone(),
        })
    });
    let supports = env.support_gem_reqs[idx].floor();
    let supports =
        (supports > 0.0).then(|| Row::support_gems(attr, supports, unmet(supports, value, false)));
    items.chain(gems).chain(supports).collect()
}

fn resolve_attr_req(env: &mut Env, out: &mut CalcOutput, idx: usize, attr: &str, ctx: &ReqCtx) {
    if out.breakdowns.is_some() {
        let rows = requirement_rows(env, out, idx, attr, ctx);
        if let Some(b) = out.breakdown() {
            calcs::attributes::requirements(b, attr, rows);
        }
    }
    let item_max = max_item_req(env, out, idx, attr, ctx);
    let mut max_req = max_gem_req(env, item_max, idx, attr, ctx);
    let supports = env.support_gem_reqs[idx].floor();
    if supports > max_req.value {
        max_req = MaxRequirement {
            value: supports,
            source: "Support Gems",
            name: String::new(),
        };
    }
    let final_req = if ctx.ignore_req { 0.0 } else { max_req.value };
    let str_key = format!("Req{attr}String");
    if final_req <= 0.0 {
        out.set(&str_key, 0.0);
        return;
    }
    out.set(&format!("Req{attr}"), final_req);
    out.set_text(&format!("Req{attr}Item.source"), max_req.source);
    let name_key = match max_req.source {
        "Item" => Some("sourceItem.name"),
        "Gem" => Some("sourceGem.nameSpec"),
        _ => None,
    };
    if let Some(key) = name_key {
        out.set_text(&format!("Req{attr}Item.{key}"), &max_req.name);
    }
    if final_req > out.number(attr).unwrap_or(0.0) {
        out.set_text(&str_key, &format!("^xDD0022{final_req}"));
    } else {
        out.set(&str_key, final_req);
    }
}

/// Emits extra defensive, spec, charm/flask, requirement, warcry, and ailment cap stats.
pub(super) fn emit_extra(env: &Env, out: &mut CalcOutput) {
    on_block_and_suppress(env, out);
    nightguard_and_tribute(env, out);
    if env.is_minion {
        return;
    }
    passive_spec(env, out);
    flasks_charms_and_loot(env, out);
    reqs_warcry_and_ailment_state(env, out);
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModStore};

    use super::{CalcOutput, Env, ItemRequirement, emit_pre_defense_gear};

    #[test]
    fn ignore_main_hand_str_requirement_zeroes_only_weapon_1_strength() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        env.db.add_mod(Mod::flag("IgnoreMainHandStrRequirement"));
        let mace = |slot: &str, name: &str, str_req: f64, dex_req: f64| ItemRequirement {
            name: name.to_owned(),
            label: name.to_owned(),
            slot: slot.to_owned(),
            is_weapon: true,
            is_melee_weapon: true,
            str_req,
            dex_req,
            int_req: 0.0,
        };
        env.gear.item_reqs = vec![
            mace("Weapon 1", "Main Mace", 120.0, 40.0),
            mace("Weapon 2", "Off Mace", 80.0, 20.0),
        ];
        let mut out = CalcOutput::default();
        out.set("Str", 100.0);
        out.set("Dex", 100.0);
        out.set("Int", 100.0);
        emit_pre_defense_gear(&mut env, &mut out);
        assert_eq!(out.number("StrRequirementsOnWeapon 1"), Some(0.0));
        assert_eq!(out.number("StrRequirementsOnWeapon 2"), Some(80.0));
        assert_eq!(out.number("DexRequirementsOnWeapon 1"), Some(40.0));
        assert_eq!(out.number("ReqStr"), Some(80.0));
        assert_eq!(
            out.strings
                .get("ReqStrItem.sourceItem.name")
                .map(String::as_str),
            Some("Off Mace")
        );
        Ok(())
    }
}
