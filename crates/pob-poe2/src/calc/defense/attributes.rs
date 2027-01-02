//! Strength, dexterity, and intelligence (`calculateAttributes`).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};

use super::{cfg, round, val};
use crate::calc::breakdown::calcs::defense as calcs;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

/// Life per strength.
const LIFE_PER_STR: f64 = 2.0;
/// Mana per intelligence.
const MANA_PER_INT: f64 = 2.0;

fn attribute(env: &Env, name: &str) -> f64 {
    round(val(env, &[name])).max(0.0)
}

/// Sets the conditions that compare the attributes. The attributes can depend on the conditions
/// (`calculateAttributes`).
fn set_attribute_conditions(env: &mut Env) {
    let names = ["Str", "Dex", "Int"];
    for _ in 0..2 {
        let values = names.map(|name| attribute(env, name));
        let state = &mut env.db.state;
        for (name, value) in names.iter().zip(values) {
            state.set_stat(name, value);
            let others = || names.iter().zip(values).filter(|(other, _)| *other != name);
            for (other, other_value) in others() {
                state.set_condition(&format!("{name}HigherThan{other}"), value > other_value);
            }
            let highest = others().all(|(_, other)| value >= other);
            let only = others().all(|(_, other)| value > other);
            state.set_condition(&format!("{name}HighestAttribute"), highest);
            state.set_condition(&format!("{name}SingleHighestAttribute"), only);
        }
        let mut sorted = values;
        sorted.sort_by(f64::total_cmp);
        state.set_stat("LowestAttribute", sorted[0]);
        let equal = (sorted[1] - sorted[2]).abs() < f64::EPSILON;
        state.set_condition("TwoHighestAttributesEqual", equal);
    }
}

/// Stats that modifiers scale with, like the attributes.
const DEVOTION_AND_TRIBUTE: [&str; 2] = ["Devotion", "Tribute"];

/// Sets Devotion and Tribute for the buffs, warcries, and charges, which come before the defenses
/// (`CalcPerform.lua:694-696`).
pub(in crate::calc) fn set_devotion_and_tribute(env: &mut Env) {
    for stat in DEVOTION_AND_TRIBUTE {
        let value = env.db.sum(ModType::Base, &[stat], &cfg());
        env.db.state.set_stat(stat, value);
    }
}

/// Sets the attributes and their bonuses.
pub(super) fn attributes(
    env: &mut Env,
    out: &mut CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) {
    // Upstream sums the attributes first, so `+2 to Strength per 25 Tribute` gives no Strength.
    let early = DEVOTION_AND_TRIBUTE.map(|stat| env.db.state.stats.remove(stat));
    set_attribute_conditions(env);
    for stat in ["Str", "Dex", "Int"] {
        if let Some(b) = breakdown.as_deref_mut().filter(|b| b.stat_key == stat) {
            b.add_scaled(&env.db, &[stat], &cfg());
            b.add_query(&env.db, ModType::Override, &[stat], &cfg());
        }
        let value = attribute(env, stat);
        if let Some(b) = out.breakdown() {
            calcs::attributes::attribute(b, &env.db, stat, value);
        }
        out.set(stat, value);
        env.db.state.set_stat(stat, value);
    }
    out.set(
        "TotalAttr",
        out.number("Str").unwrap_or(0.0)
            + out.number("Dex").unwrap_or(0.0)
            + out.number("Int").unwrap_or(0.0),
    );
    for (stat, early) in DEVOTION_AND_TRIBUTE.into_iter().zip(early) {
        let value = early.unwrap_or_else(|| env.db.sum(ModType::Base, &[stat], &cfg()));
        out.set(stat, value);
        env.db.state.set_stat(stat, value);
    }
    let bonuses = attribute_bonuses(env, out);
    env.db.add_list(&bonuses);
}

/// Life, accuracy, and mana that the attributes in `out` give.
fn attribute_bonuses(env: &Env, out: &CalcOutput) -> Vec<Mod> {
    if env.db.flag(&["NoAttributeBonuses"], &cfg()) {
        return Vec::new();
    }
    let doubled = if env.db.flag(&["DoubledInherentAttributeBonuses"], &cfg()) {
        2.0
    } else {
        1.0
    };
    let strength = out.number("Str").unwrap_or(0.0) * doubled;
    let dexterity = out.number("Dex").unwrap_or(0.0) * doubled;
    let intelligence = out.number("Int").unwrap_or(0.0) * doubled;
    let life_per_str = if env.db.flag(&["HalvesLifeFromStrength"], &cfg()) {
        1.0
    } else {
        LIFE_PER_STR
    };
    let accuracy_per_dex = env
        .db
        .override_val(&["DexAccBonusOverride"], &cfg())
        .and_then(|value| value.as_number())
        .unwrap_or(env.misc.accuracy_per_dex_base);
    let bonuses = [
        (
            "NoStrengthAttributeBonuses",
            "NoStrBonusToLife",
            "Life",
            strength * life_per_str,
            "Strength",
        ),
        (
            "NoDexterityAttributeBonuses",
            "NoDexBonusToAccuracy",
            "Accuracy",
            dexterity * accuracy_per_dex,
            "Dexterity",
        ),
        (
            "NoIntelligenceAttributeBonuses",
            "NoIntBonusToMana",
            "Mana",
            intelligence * MANA_PER_INT,
            "Intelligence",
        ),
    ];
    bonuses
        .into_iter()
        .filter(|(all, one, ..)| !env.db.flag(&[all], &cfg()) && !env.db.flag(&[one], &cfg()))
        .map(|(_, _, stat, value, source)| {
            Mod::number(stat, ModType::Base, value).with_source(source)
        })
        .collect()
}

/// Maximum life before the buffs that depend on it.
pub(super) fn early_life(env: &mut Env) -> f64 {
    let mut out = CalcOutput::default();
    set_attribute_conditions(env);
    for stat in ["Str", "Dex", "Int"] {
        out.set(stat, attribute(env, stat));
    }
    let mut db = ModDB::with_parent(&env.db);
    db.add_list(&attribute_bonuses(env, &out));
    super::pool(&db, "Life", false).value
}

#[cfg(test)]
mod tests {
    use pob_core::build_xml::BuildDocument;
    use pob_core::mod_db::{Mod, ModStore, ModType};
    use serde_json::json;

    use super::{CalcOutput, Env, attribute_bonuses};

    use crate::calc::calculate_build;
    use crate::calc::tests::{game_data, ranger_tree};

    #[test]
    fn dexterity_accuracy_reads_the_override() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|e| e.to_string())?;
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&constants, &parser);
        let mut out = CalcOutput::default();
        out.set("Dex", 10.0);
        let accuracy = |env: &Env| {
            attribute_bonuses(env, &out)
                .iter()
                .find(|m| m.name == "Accuracy")
                .and_then(|m| m.value.as_number())
        };
        assert_eq!(accuracy(&env), Some(10.0 * env.misc.accuracy_per_dex_base));
        env.db
            .add_mod(Mod::number("DexAccBonusOverride", ModType::Override, 2.0));
        assert_eq!(accuracy(&env), Some(20.0));
        Ok(())
    }

    #[test]
    fn exported_mana_per_level_sets_the_player_pool() -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding2><Build level="10" className="Ranger"/><Tree><Spec classId="5" nodes="5"/></Tree></PathOfBuilding2>"#,
        )?;
        let tree = ranger_tree(&[])?;
        let data = game_data(r#"{"game":"poe2","upstream_commit":"test"}"#)?;
        let constants = pob_fixtures::poe2_constants_with(json!({
            "character_constants": {"mana_per_level": 7}
        }))?;
        let parser = crate::mod_parser::ModParser::from_tree(&data, &tree, &constants);
        let result = calculate_build(&doc, &tree, &data, &constants, &parser)?;
        let baseline = pob_fixtures::poe2_constants()?;
        let original = calculate_build(&doc, &tree, &data, &baseline, &parser)?;
        let mana = original
            .output
            .number("Mana")
            .ok_or("missing baseline Mana")?;
        assert_eq!(result.output.number("Mana"), Some(mana + 30.0));
        Ok(())
    }
}
