//! Query algorithms shared by every store (`PoB` `ModDB` and `ModList` `*Internal` methods).
//!
//! Each query reads one store, then recurses into its parent. Tags evaluate against the
//! store that was queried (`ctx`), not against the store that holds the modifier.

use std::iter;

use super::config::EvalConfig;
use super::eval::{GlobalLimits, eval_mod};
use super::flags::KeywordFlags;
use super::scale::{floor_places, round_places};
use super::store::ModStore;
use super::types::{Mod, ModType, ModValue};

/// A matching value together with the modifier that produced it.
#[derive(Debug, Clone, PartialEq)]
pub struct Tabulated {
    /// Evaluated value.
    pub value: ModValue,
    /// Source modifier.
    pub source_mod: Mod,
}

/// Returns the text before the first `:`, which is what source filters compare.
fn source_key(source: &str) -> Option<&str> {
    source.split(':').find(|part| !part.is_empty())
}

/// Returns `true` when `m` passes the type, flag, keyword, and source filters of `cfg`.
fn matches_filters(
    m: &Mod,
    mod_type: Option<ModType>,
    cfg: &EvalConfig,
    check_source: bool,
) -> bool {
    mod_type.is_none_or(|t| m.mod_type == t)
        && cfg.flags.contains(m.flags)
        && KeywordFlags::matches(cfg.keyword_flags, m.keyword_flags)
        && (!check_source
            || cfg
                .source
                .as_deref()
                .is_none_or(|wanted| m.source.as_deref().and_then(source_key) == Some(wanted)))
}

/// Calls `f` for each modifier named `name` in `level` that passes the filters.
fn visit(
    level: &dyn ModStore,
    name: &str,
    mod_type: Option<ModType>,
    cfg: &EvalConfig,
    f: &mut dyn FnMut(&Mod),
) {
    visit_with_source_check(level, name, mod_type, cfg, true, f);
}

fn visit_with_source_check(
    level: &dyn ModStore,
    name: &str,
    mod_type: Option<ModType>,
    cfg: &EvalConfig,
    check_source: bool,
    f: &mut dyn FnMut(&Mod),
) {
    level.visit_mods(name, &mut |m| {
        if matches_filters(m, mod_type, cfg, check_source) {
            f(m);
        }
    });
}

/// Evaluates `m`, skipping evaluation for untagged modifiers.
fn value_of(
    ctx: &dyn ModStore,
    m: &Mod,
    cfg: &EvalConfig,
    limits: Option<&mut GlobalLimits>,
) -> Option<ModValue> {
    if m.tags.is_empty() {
        Some(m.value.clone())
    } else {
        eval_mod(ctx, m, cfg, limits)
    }
}

/// Creates the global-limit tracker for one level, if the store tracks limits.
fn new_limits(level: &dyn ModStore) -> Option<GlobalLimits> {
    level.uses_global_limits().then(GlobalLimits::new)
}

/// Sums `mod_type` values over `names` (`PoB` `SumInternal`).
pub(crate) fn sum(
    level: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> f64 {
    sum_level(level, level, mod_type, names, cfg)
}

fn sum_level(
    ctx: &dyn ModStore,
    level: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> f64 {
    let mut limits = new_limits(level);
    let mut result = 0.0;
    for name in names {
        visit(level, name, Some(mod_type), cfg, &mut |m| {
            let value = value_of(ctx, m, cfg, limits.as_mut());
            result += value.and_then(|v| v.as_number()).unwrap_or(0.0);
        });
    }
    let parent = level.state().parent;
    result + parent.map_or(0.0, |p| sum_level(ctx, p, mod_type, names, cfg))
}

/// Multiplies `More` modifiers (`PoB` `MoreInternal`).
pub(crate) fn more(level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> f64 {
    more_level(level, level, names, cfg)
}

fn more_level(ctx: &dyn ModStore, level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> f64 {
    let mut limits = new_limits(level);
    let mut result = 1.0;
    // As upstream, the precision carries over to the names after the first high-precision one.
    let mut precision: Option<i32> = None;
    for name in names {
        let mut name_result = 1.0;
        visit(level, name, Some(ModType::More), cfg, &mut |m| {
            let value = value_of(ctx, m, cfg, limits.as_mut());
            let percent = value.and_then(|v| v.as_number()).unwrap_or(0.0);
            name_result *= 1.0 + percent / 100.0;
            precision = precision.max(high_precision(ctx, &m.name, m.mod_type));
        });
        result = match precision {
            Some(places) => floor_places(result * name_result, places),
            None => result * round_places(name_result, 2),
        };
    }
    result
        * level
            .state()
            .parent
            .map_or(1.0, |p| more_level(ctx, p, names, cfg))
}

/// Returns the high-precision places for a modifier from the first store in the chain of `ctx`
/// that has an entry (`data.highPrecisionMods`).
pub(crate) fn high_precision(ctx: &dyn ModStore, name: &str, mod_type: ModType) -> Option<i32> {
    iter::successors(Some(ctx), |s| s.state().parent).find_map(|s| {
        s.state()
            .high_precision
            .get(name)
            .and_then(|by_type| by_type.get(&mod_type))
            .copied()
    })
}

/// Returns `true` when any `Flag` modifier is set (`PoB` `FlagInternal`).
pub(crate) fn flag(level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> bool {
    flag_level(level, level, names, cfg)
}

fn flag_level(ctx: &dyn ModStore, level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> bool {
    let check_source = !cfg.ignore_source_in_check_conditions;
    let mut found = false;
    for name in names {
        visit_with_source_check(
            level,
            name,
            Some(ModType::Flag),
            cfg,
            check_source,
            &mut |m| {
                found = found || value_of(ctx, m, cfg, None).is_some_and(|v| v.is_truthy());
            },
        );
        if found {
            return true;
        }
    }
    level
        .state()
        .parent
        .is_some_and(|p| flag_level(ctx, p, names, cfg))
}

/// Returns the first truthy `Override` value (`PoB` `OverrideInternal`).
pub(crate) fn override_val(
    level: &dyn ModStore,
    names: &[&str],
    cfg: &EvalConfig,
) -> Option<ModValue> {
    first_override(level, level, names, cfg, |value, _| value)
}

fn first_override<T>(
    ctx: &dyn ModStore,
    level: &dyn ModStore,
    names: &[&str],
    cfg: &EvalConfig,
    result: impl Fn(ModValue, &Mod) -> T + Copy,
) -> Option<T> {
    let mut found = None;
    for name in names {
        visit(level, name, Some(ModType::Override), cfg, &mut |m| {
            if found.is_none()
                && let Some(value) = value_of(ctx, m, cfg, None).filter(ModValue::is_truthy)
            {
                found = Some(result(value, m));
            }
        });
        if found.is_some() {
            return found;
        }
    }
    level
        .state()
        .parent
        .and_then(|p| first_override(ctx, p, names, cfg, result))
}

/// Reads the contributors using the aggregation semantics for one numeric modifier type.
pub(crate) fn tabulate_numeric(
    level: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> Vec<Tabulated> {
    if mod_type == ModType::Override {
        return first_override(level, level, names, cfg, |value, m| Tabulated {
            value,
            source_mod: m.clone(),
        })
        .filter(|entry| entry.value.as_number().is_some())
        .into_iter()
        .collect();
    }
    if matches!(mod_type, ModType::Flag | ModType::List) {
        return Vec::new();
    }
    tabulate(level, Some(mod_type), names, cfg)
        .into_iter()
        .filter_map(|mut entry| {
            if matches!(mod_type, ModType::Min | ModType::Max) {
                entry.value = eval_mod(level, &entry.source_mod, cfg, None)?;
            }
            let value = entry.value.as_number()?;
            (mod_type != ModType::Max || value > 0.0).then_some(entry)
        })
        .collect()
}

/// Collects `List` values (`PoB` `ListInternal`).
pub(crate) fn list(level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> Vec<ModValue> {
    let mut result = Vec::new();
    list_level(level, level, names, cfg, &|_| true, &mut result);
    result
}

/// Collects the entries of the `List` values of `name` whose `key` field is `key`. It evaluates
/// only these entries.
pub(crate) fn list_entries(
    level: &dyn ModStore,
    name: &str,
    key: &str,
    cfg: &EvalConfig,
) -> Vec<ModValue> {
    let has_key = |value: &ModValue| match value {
        ModValue::ListEntry(entry) => {
            matches!(entry.get("key"), Some(ModValue::Text(text)) if text == key)
        }
        _ => false,
    };
    let mut result = Vec::new();
    list_level(level, level, &[name], cfg, &has_key, &mut result);
    result
}

/// Adds the values that `accepts` selects before their evaluation.
fn list_level(
    ctx: &dyn ModStore,
    level: &dyn ModStore,
    names: &[&str],
    cfg: &EvalConfig,
    accepts: &dyn Fn(&ModValue) -> bool,
    out: &mut Vec<ModValue>,
) {
    for name in names {
        visit(level, name, Some(ModType::List), cfg, &mut |m| {
            if accepts(&m.value) {
                out.extend(value_of(ctx, m, cfg, None).filter(ModValue::is_truthy));
            }
        });
    }
    if let Some(parent) = level.state().parent {
        list_level(ctx, parent, names, cfg, accepts, out);
    }
}

/// Collects non-zero values with their modifiers (`PoB` `TabulateInternal`).
pub(crate) fn tabulate(
    level: &dyn ModStore,
    mod_type: Option<ModType>,
    names: &[&str],
    cfg: &EvalConfig,
) -> Vec<Tabulated> {
    let mut result = Vec::new();
    tabulate_level(level, level, mod_type, names, cfg, &mut result);
    result
}

fn tabulate_level(
    ctx: &dyn ModStore,
    level: &dyn ModStore,
    mod_type: Option<ModType>,
    names: &[&str],
    cfg: &EvalConfig,
    out: &mut Vec<Tabulated>,
) {
    let mut limits = new_limits(level);
    for name in names {
        visit(level, name, mod_type, cfg, &mut |m| {
            let Some(value) = value_of(ctx, m, cfg, limits.as_mut()) else {
                return;
            };
            let is_zero = value.as_number() == Some(0.0);
            if value.is_truthy() && (!is_zero || m.mod_type == ModType::Override) {
                out.push(Tabulated {
                    value,
                    source_mod: m.clone(),
                });
            }
        });
    }
    if let Some(parent) = level.state().parent {
        tabulate_level(ctx, parent, mod_type, names, cfg, out);
    }
}

/// Re-evaluates each tabulated modifier, as `PoB` `Max` and `Min` do.
fn tabulated_numbers(
    level: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> Vec<f64> {
    tabulate(level, Some(mod_type), names, cfg)
        .iter()
        .filter_map(|t| eval_mod(level, &t.source_mod, cfg, None))
        .filter_map(|v| v.as_number())
        .collect()
}

/// Returns the largest `Max` value above 0 (`PoB` `Max`).
pub(crate) fn max_val(level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> Option<f64> {
    let mut max: Option<f64> = None;
    for value in tabulated_numbers(level, ModType::Max, names, cfg) {
        if value > max.unwrap_or(0.0) {
            max = Some(value);
        }
    }
    max
}

/// Returns the smallest `Min` value (`PoB` `Min`).
pub(crate) fn min_val(level: &dyn ModStore, names: &[&str], cfg: &EvalConfig) -> Option<f64> {
    tabulated_numbers(level, ModType::Min, names, cfg)
        .into_iter()
        .reduce(f64::min)
}

/// Returns `true` when a modifier of `mod_type` passes the filters (`PoB` `HasMod`).
pub(crate) fn has_mod(
    level: &dyn ModStore,
    mod_type: ModType,
    names: &[&str],
    cfg: &EvalConfig,
) -> bool {
    let mut found = false;
    for name in names {
        visit(level, name, Some(mod_type), cfg, &mut |_| found = true);
    }
    found
        || level
            .state()
            .parent
            .is_some_and(|p| has_mod(p, mod_type, names, cfg))
}

/// Finds an actor store by name in `store` or its parents.
pub(crate) fn find_actor<'a>(store: &'a dyn ModStore, name: &str) -> Option<&'a dyn ModStore> {
    iter::successors(Some(store), |s| s.state().parent)
        .find_map(|s| s.state().actors.get(name).copied())
}

/// Looks up an actor store. `None` names `store` itself.
pub(crate) fn resolve_actor<'a>(
    store: &'a dyn ModStore,
    actor: Option<&str>,
) -> Option<&'a dyn ModStore> {
    match actor {
        None => Some(store),
        Some(name) => find_actor(store, name),
    }
}

/// Reads a condition (`PoB` `GetCondition`). `no_mod` skips `Condition:` flag modifiers.
pub(crate) fn get_condition(
    store: &dyn ModStore,
    var: &str,
    cfg: &EvalConfig,
    no_mod: bool,
) -> bool {
    if let Some(value) = cfg.override_conditions.get(var) {
        return *value;
    }
    let state = store.state();
    state.conditions.get(var) == Some(&true)
        || state
            .parent
            .is_some_and(|p| get_condition(p, var, cfg, true))
        || (!no_mod && flag(store, &[&format!("Condition:{var}")], cfg))
}

/// Reads a multiplier (`PoB` `GetMultiplier`). `no_mod` skips `Multiplier:` modifiers.
pub(crate) fn get_multiplier(
    store: &dyn ModStore,
    var: &str,
    cfg: &EvalConfig,
    no_mod: bool,
) -> f64 {
    let mod_name = format!("Multiplier:{var}");
    if !no_mod && let Some(ModValue::Number(n)) = override_val(store, &[&mod_name], cfg) {
        return n;
    }
    let state = store.state();
    let own = state.multipliers.get(var).copied().unwrap_or(0.0);
    let parent = state
        .parent
        .map_or(0.0, |p| get_multiplier(p, var, cfg, true));
    if no_mod {
        return own + parent;
    }
    let extra = cfg.multipliers.get(var).copied().unwrap_or(0.0);
    own + parent + extra + sum(store, ModType::Base, &[&mod_name], cfg)
}

/// Sums the multipliers in `var_list`, or reads `var` when the list is empty.
pub(crate) fn multiplier_sum(
    store: &dyn ModStore,
    var: &str,
    var_list: &[String],
    cfg: &EvalConfig,
) -> f64 {
    if var_list.is_empty() {
        return get_multiplier(store, var, cfg, false);
    }
    var_list
        .iter()
        .map(|var| get_multiplier(store, var, cfg, false))
        .sum()
}

/// Reads a stat from the store chain, then `cfg.stats`, else 0 (`PoB` `GetStat`).
pub(crate) fn get_stat(store: &dyn ModStore, stat: &str, cfg: &EvalConfig) -> f64 {
    iter::successors(Some(store), |s| s.state().parent)
        .find_map(|s| s.state().stats.get(stat).copied())
        .or_else(|| cfg.stats.get(stat).copied())
        .unwrap_or(0.0)
}
