//! Ward that replaces evasion rating and armour (Black Scythe Training).

use pob_core::mod_db::ModStore;

use super::super::{cfg, flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Share of ward that `name` gives, when the flag `name` is set.
fn share(env: &Env<'_>, name: &str, out: &Poe1CalcOutput) -> Option<f64> {
    if !flag(env, name) {
        return None;
    }
    let percent = env
        .db
        .override_val(&[&format!("{name}Percent")], &cfg())
        .and_then(|value| value.as_number())
        .unwrap_or(0.0);
    Some(out.stat("Ward") * percent / 100.0)
}

/// Evasion rating that ward gives instead of the evasion rating of the character.
pub(super) fn evasion(env: &Env<'_>, out: &Poe1CalcOutput) -> Option<f64> {
    share(env, "EvadeChanceBasedOnWard", out)
}

/// Armour that ward gives against hits of one type instead of the armour of the character.
pub(super) fn armour(env: &Env<'_>, kind: &str, out: &Poe1CalcOutput) -> Option<f64> {
    if kind != "Physical" {
        return None;
    }
    share(env, "PhysicalReductionBasedOnWard", out)
}
