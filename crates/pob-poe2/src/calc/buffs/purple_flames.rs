//! Chaos damage from the Purple Flames of Chayula (`buildPurpleFlameBuff`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};
use pob_data_gen::constants::StatTag;
use pob_data_gen::game_data::SkillDef;
use serde_json::Value;

use crate::calc::skill::{EffectScope, GlobalMod};

/// Chaos damage gained from each flame, in percent (`calcs.purpleFlameChaosGainPerFlame`).
pub(in crate::calc) fn chaos_gain_per_flame(db: &ModDB<'_>, cfg: &EvalConfig) -> f64 {
    let base = db.sum(ModType::Base, &["BreachFlameChaosGain"], cfg);
    let effect = (1.0 + db.sum(ModType::Inc, &["RemnantEffect"], cfg) / 100.0)
        * db.more(&["RemnantEffect"], cfg);
    let doubled =
        db.flag(&["BreachFlameEffectDoubled"], cfg) && !db.flag(&["RemnantsAffectAllies"], cfg);
    (base * effect * if doubled { 2.0 } else { 1.0 }).floor()
}

/// The buff that the collected flames of `skill` give.
pub(super) fn buff(
    skill: &SkillDef,
    types: &BTreeSet<String>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> Option<GlobalMod> {
    if !types.contains("GeneratesRemnants")
        || db.flag(&["BreachFlameOnlyRed", "BreachFlameOnlyBlue"], cfg)
    {
        return None;
    }
    let flames = db.sum(ModType::Base, &["Multiplier:PurpleFlamesCount"], cfg);
    let gain = chaos_gain_per_flame(db, cfg) * flames.max(0.0);
    (gain > 0.0).then(|| GlobalMod {
        effect_type: "Buff".to_owned(),
        effect_name: skill.name.clone(),
        effect_cond: None,
        scope: EffectScope {
            not_player: false,
            minions: false,
        },
        remnant: true,
        from_active_skill: true,
        modifier: Mod::number("DamageGainAsChaos", ModType::Base, gain)
            .with_source(&format!("Skill:{}", skill.id))
            .with_tag(ModTag::Unscalable),
        scalar: None,
        raw_tags: vec![StatTag {
            tag_type: "GlobalEffect".to_owned(),
            fields: BTreeMap::from([
                ("effectType".to_owned(), Value::from("Buff")),
                ("effectName".to_owned(), Value::from(skill.name.as_str())),
                ("remnant".to_owned(), Value::Bool(true)),
                ("unscalable".to_owned(), Value::Bool(true)),
            ]),
        }],
        flag_number: None,
    })
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

    use super::chaos_gain_per_flame;

    #[test]
    fn remnant_effect_and_doubled_flames_increase_the_chaos_damage() {
        let cfg = EvalConfig::default();
        let mut db = ModDB::new();
        db.add_mod(Mod::number("BreachFlameChaosGain", ModType::Base, 3.0));
        assert_eq!(chaos_gain_per_flame(&db, &cfg), 3.0);
        db.add_mod(Mod::number("RemnantEffect", ModType::Inc, 50.0));
        assert_eq!(chaos_gain_per_flame(&db, &cfg), 4.0);
        db.add_mod(Mod::flag("BreachFlameEffectDoubled"));
        assert_eq!(chaos_gain_per_flame(&db, &cfg), 9.0);
        db.add_mod(Mod::flag("RemnantsAffectAllies"));
        assert_eq!(chaos_gain_per_flame(&db, &cfg), 4.0);
    }
}
