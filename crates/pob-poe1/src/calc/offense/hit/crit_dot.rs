//! Critical strike multiplier that applies to ailments (Perfect Agony, `CalcOffence.lua:4222`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType, ModValue};

use crate::calc::setup::Env;

/// Adds the multipliers of the ailments of critical strikes of one hand.
pub(super) fn apply(env: &Env<'_>, db: &mut ModDB<'_>, cfg: &EvalConfig) {
    let global = EvalConfig::default();
    let mut mods = Vec::new();
    if db.sum(ModType::Base, &["CritMultiplierAppliesToDegen"], &global) > 0.0 {
        // The multiplier of the character itself does not apply.
        for entry in db.tabulate(Some(ModType::Base), &["CritMultiplier"], cfg) {
            let mut m = entry.source_mod;
            if let (Some(value), true) = (m.value.as_number(), m.source.as_deref() != Some("Base"))
            {
                m.value = ModValue::Number((value / 2.0).floor());
                "DotMultiplier".clone_into(&mut m.name);
                mods.push(m);
            }
        }
    }
    if db.flag(&["DotMultiplierIsCritMultiplier"], &global) {
        let own = db
            .override_val(&["CritMultiplier"], cfg)
            .and_then(|value| value.as_number())
            .map_or_else(
                || db.sum(ModType::Base, &["CritMultiplier"], cfg),
                |value| value - 100.0,
            );
        let enemy = env
            .enemy_db
            .sum(ModType::Base, &["SelfCritMultiplier"], cfg);
        mods.push(
            Mod::number("DotMultiplier", ModType::Override, own + enemy)
                .with_source("Perfect Agony"),
        );
    }
    for mut m in mods {
        m.flags = ModFlags::AILMENT;
        db.add_mod(m.with_tag(ModTag::condition("CriticalStrike")));
    }
}
