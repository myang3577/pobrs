//! The warcry buffs of the player (`CalcPerform.lua:2261-2310`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

use super::{BuffCollector, merge_mod};
use crate::calc::setup::Env;
use crate::calc::skill::GlobalMod;

/// Adds the `Warcry` effect `gm` of a warcry to the buffs of the player, and makes the player
/// affected by the warcry. The `Warcry` effects of the data are flags, which the effect, the
/// power, and the uptime of the warcry do not scale.
pub(super) fn apply(env: &Env, skill_db: &ModDB<'_>, gm: GlobalMod, collector: &mut BuffCollector) {
    let global = EvalConfig::default();
    if skill_db.flag(&["CannotShareWarcryBuffs"], &global)
        || env.db.flag(&["CannotGainWarcryBuffs"], &global)
        || gm.scope.not_player
    {
        return;
    }
    collector.affected.insert(affected_name(&gm.effect_name));
    let entry = collector.by_name.entry(gm.effect_name).or_default();
    merge_mod(entry, gm.modifier);
}

/// The name of the `AffectedBy` condition of a warcry: `Infernal` for Infernal Cry.
fn affected_name(warcry: &str) -> String {
    warcry
        .replace(" Cry", "")
        .replace("'s", "")
        .replace(' ', "")
}
