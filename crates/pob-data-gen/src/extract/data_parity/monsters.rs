//! Data parity checks for extracted `minions` and `boss_skills` tables.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde_json::Value;

use super::compare::{compare_json_rows, compare_json_rows_with};
use super::small::encode_keyed_rows;
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;
use crate::game_data::{BossSkillDef, MinionDef};

/// Relative tolerance for `boss_skills` floating-point multipliers, accounting for Lua `%.14g`
/// formatting in upstream `Data/BossSkills.lua`.
const BOSS_SKILL_REL_TOL: f64 = 1e-11;

/// Compares extracted and upstream minions keyed by minion ID.
///
/// # Errors
///
/// Returns an error if serialization, ledger validation, or Git fails.
pub(in crate::extract) fn check_minions_parity(
    game: Game,
    extracted: &BTreeMap<String, MinionDef>,
    upstream: &BTreeMap<String, MinionDef>,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = encode_keyed_rows(game, ExtractedTable::Minions, extracted)?;
    let up_rows = encode_keyed_rows(game, ExtractedTable::Minions, upstream)?;
    let diffs = compare_json_rows(&ext_rows, &up_rows);
    check_table_parity(
        game,
        ExtractedTable::Minions,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}

/// Compares extracted and upstream `PoE` 1 boss skills keyed by skill name.
///
/// # Errors
///
/// Returns an error if serialization, ledger validation, or Git fails.
pub(in crate::extract) fn check_boss_skills_parity(
    game: Game,
    extracted: &BTreeMap<String, BossSkillDef>,
    upstream: &BTreeMap<String, BossSkillDef>,
    ledger_root: &Path,
    repository: Option<&Path>,
) -> Result<DataParityReport, String> {
    let ext_rows = encode_keyed_rows(game, ExtractedTable::BossSkills, extracted)?;
    let up_rows = encode_keyed_rows(game, ExtractedTable::BossSkills, upstream)?;
    let diffs = compare_json_rows_with(&ext_rows, &up_rows, |_field, ext, up| match (ext, up) {
        (Some(a), Some(b)) => json_approx_eq(a, b, BOSS_SKILL_REL_TOL),
        (None, None) => true,
        _ => false,
    });
    check_table_parity(
        game,
        ExtractedTable::BossSkills,
        [extracted.len(), upstream.len()],
        diffs,
        ledger_root,
        repository,
    )
}

fn json_approx_eq(a: &Value, b: &Value, rel_tol: f64) -> bool {
    match (a, b) {
        (Value::Number(na), Value::Number(nb)) => match (na.as_f64(), nb.as_f64()) {
            (Some(fa), Some(fb)) => {
                let scale = fa.abs().max(fb.abs()).max(1.0);
                (fa - fb).abs() <= rel_tol * scale
            }
            _ => na == nb,
        },
        (Value::Array(la), Value::Array(lb)) => {
            la.len() == lb.len()
                && la
                    .iter()
                    .zip(lb)
                    .all(|(xa, xb)| json_approx_eq(xa, xb, rel_tol))
        }
        (Value::Object(ma), Value::Object(mb)) => {
            ma.len() == mb.len()
                && ma.iter().all(|(key, va)| {
                    mb.get(key)
                        .is_some_and(|vb| json_approx_eq(va, vb, rel_tol))
                })
        }
        _ => a == b,
    }
}
