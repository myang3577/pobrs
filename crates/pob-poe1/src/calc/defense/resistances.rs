//! Resistances and resistance conversion (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType, Tabulated};

use super::{cfg, flag};
use crate::calc::breakdown::{DefenseStage, calcs};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const RESIST_TYPES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

fn non_default_base_sum(tabs: &[Tabulated]) -> f64 {
    tabs.iter()
        .filter(|t| t.source_mod.mod_type == ModType::Base)
        .filter(|t| t.source_mod.source.as_deref() != Some("Base"))
        .filter_map(|t| t.value.as_number())
        .sum()
}

struct ResistSource<'a> {
    kind: &'a str,
    max_sum: f64,
    res_base: f64,
    res_tabs: &'a [Tabulated],
}

fn add_converted_resist_mods(
    env: &Env<'_>,
    cfg: &EvalConfig,
    src: &ResistSource<'_>,
    to: &str,
    additions: &mut Vec<Mod>,
) {
    let from = src.kind;
    let max_rate = env
        .db
        .sum(ModType::Base, &[&format!("{from}MaxResConvertTo{to}")], cfg)
        / 100.0;
    if max_rate != 0.0 && src.max_sum != 0.0 {
        additions.push(
            Mod::number(
                &format!("{to}ResistMax"),
                ModType::Base,
                src.max_sum * max_rate,
            )
            .with_source(&format!("{from} To {to} Max Resistance Conversion")),
        );
    }
    let rate = env
        .db
        .sum(ModType::Base, &[&format!("{from}ResConvertTo{to}")], cfg)
        / 100.0;
    if rate == 0.0 {
        return;
    }
    if src.res_base != 0.0 {
        additions.push(
            Mod::number(&format!("{to}Resist"), ModType::Base, src.res_base * rate)
                .with_source(&format!("{from} To {to} Resistance Conversion")),
        );
    }
    for t in src.res_tabs {
        if matches!(t.source_mod.mod_type, ModType::Inc | ModType::More)
            && let Some(val) = t.value.as_number()
        {
            let mut m = Mod::number(&format!("{to}Resist"), t.source_mod.mod_type, val * rate);
            m.source.clone_from(&t.source_mod.source);
            additions.push(m);
        }
    }
}

fn apply_melding_of_the_flesh(env: &mut Env<'_>, cfg: &EvalConfig) {
    if !flag(env, "ElementalResistMaxIsHighestResistMax") {
        return;
    }
    let mut highest = 0.0_f64;
    let mut best = "Fire";
    for elem in ["Fire", "Cold", "Lightning"] {
        let max_val = env
            .db
            .override_val(&[&format!("{elem}ResistMax")], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                env.constants.misc.max_resist_cap.min(env.db.sum(
                    ModType::Base,
                    &[&format!("{elem}ResistMax"), "ElementalResistMax"],
                    cfg,
                ))
            });
        if max_val > highest {
            highest = max_val;
            best = elem;
        }
    }
    for elem in ["Fire", "Cold", "Lightning"] {
        env.db.add_mod(
            Mod::number(&format!("{elem}ResistMax"), ModType::Override, highest)
                .with_source(&format!("{best} Melding of the Flesh")),
        );
    }
}

/// Applies `<From>MaxResConvertTo<To>` and `<From>ResConvertTo<To>` (e.g. Chieftain), plus
/// `ElementalResistMaxIsHighestResistMax` (Melding of the Flesh).
fn convert_resistances(env: &mut Env<'_>) {
    let cfg = cfg();
    let mut additions = Vec::new();
    for from in RESIST_TYPES {
        let max_tabs = env.db.tabulate(None, &[&format!("{from}ResistMax")], &cfg);
        let res_tabs = env.db.tabulate(None, &[&format!("{from}Resist")], &cfg);
        let src = ResistSource {
            kind: from,
            max_sum: non_default_base_sum(&max_tabs),
            res_base: non_default_base_sum(&res_tabs),
            res_tabs: &res_tabs,
        };
        for to in RESIST_TYPES {
            add_converted_resist_mods(env, &cfg, &src, to, &mut additions);
        }
    }
    for m in additions {
        env.db.add_mod(m);
    }
    apply_melding_of_the_flesh(env, &cfg);
}

/// Sets `<Element>ResistOverTime` (damage over time resistance).
fn resist_over_time(env: &Env<'_>, element: &str, total: f64, max: f64, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let dot_cfg = EvalConfig {
        flags: ModFlags::DOT,
        ..EvalConfig::default()
    };
    let names = names_of(element, "Resist");
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let overridden = env
        .db
        .override_val(&[&format!("{element}Resist")], &cfg)
        .and_then(|v| v.as_number())
        .is_some();
    let dot_total = if overridden {
        total
    } else {
        let base = env.db.sum(ModType::Base, &names, &dot_cfg);
        (base * modifier(&env.db, &cfg, &names).max(0.0)).trunc()
    };
    out.set(
        &format!("{element}ResistOverTime"),
        dot_total.min(max).max(env.constants.misc.resist_floor),
    );
}

/// Sets the `Totem<Element>Resist` stats.
fn totem_resist(env: &Env<'_>, element: &str, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let prefixed = |suffix: &str| {
        let mut names = vec![format!("Totem{element}{suffix}")];
        if element != "Chaos" {
            names.push(format!("TotemElemental{suffix}"));
        }
        names
    };
    let number = |name: &str| {
        env.db
            .override_val(&[name], &cfg)
            .and_then(|v| v.as_number())
    };
    let max_names = prefixed("ResistMax");
    let max_names: Vec<&str> = max_names.iter().map(String::as_str).collect();
    let max = number(&format!("Totem{element}ResistMax"))
        .unwrap_or_else(|| {
            env.constants
                .misc
                .max_resist_cap
                .min(env.db.sum(ModType::Base, &max_names, &cfg))
        })
        .trunc();
    let names = prefixed("Resist");
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let total = number(&format!("Totem{element}Resist"))
        .unwrap_or_else(|| {
            env.db.sum(ModType::Base, &names, &cfg) * modifier(&env.db, &cfg, &names).max(0.0)
        })
        .trunc();
    let final_resist = total.min(max).max(env.constants.misc.resist_floor);
    if let Some(b) = out.breakdown() {
        let name = format!("Totem{element}Resist");
        calcs::defense::pools::resist(b, &name, (env.constants.misc.resist_floor, max, total));
    }
    out.set(&format!("Totem{element}Resist"), final_resist);
    out.set(&format!("Totem{element}ResistTotal"), total);
    out.set(
        &format!("Totem{element}ResistOverCap"),
        (total - max).max(0.0),
    );
    out.set(
        &format!("MissingTotem{element}Resist"),
        (max - final_resist).max(0.0),
    );
}

fn names_of(element: &str, suffix: &str) -> Vec<String> {
    let mut names = vec![format!("{element}{suffix}")];
    if element != "Chaos" {
        names.push(format!("Elemental{suffix}"));
    }
    names
}

/// Sets `<Element>Resist`, `ResistTotal`, `ResistOverCap`, `ResistOver75`, and the maximum.
pub(super) fn resistances(
    env: &mut Env<'_>,
    out: &mut Poe1CalcOutput,
    capture: &mut impl FnMut(DefenseStage<'_>, &Env<'_>),
) {
    convert_resistances(env);
    let cfg = cfg();
    out.set("PhysicalResist", 0.0);
    for element in RESIST_TYPES {
        let resist = names_of(element, "Resist");
        let resist: Vec<&str> = resist.iter().map(String::as_str).collect();
        let max_names = names_of(element, "ResistMax");
        let max_names: Vec<&str> = max_names.iter().map(String::as_str).collect();
        capture(DefenseStage::Resistance(&resist, &max_names), env);
        let max = env
            .db
            .override_val(&[&format!("{element}ResistMax")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                env.constants
                    .misc
                    .max_resist_cap
                    .min(env.db.sum(ModType::Base, &max_names, &cfg))
            })
            .trunc();
        let total = env
            .db
            .override_val(&[&format!("{element}Resist")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                let base = env.db.sum(ModType::Base, &resist, &cfg);
                base * modifier(&env.db, &cfg, &resist).max(0.0)
            })
            .trunc();
        let resist_final = total.min(max).max(env.constants.misc.resist_floor);
        if let Some(b) = out.breakdown() {
            let name = format!("{element}Resist");
            calcs::defense::pools::resist(b, &name, (env.constants.misc.resist_floor, max, total));
        }
        out.set(&format!("{element}Resist"), resist_final);
        resist_over_time(env, element, total, max, out);
        totem_resist(env, element, out);
        out.set(&format!("{element}ResistTotal"), total);
        env.db
            .state
            .set_stat(&format!("{element}ResistTotal"), total);
        out.set(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        env.db
            .state
            .set_stat(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{element}ResistOver75"),
            (resist_final - 75.0).max(0.0),
        );
        out.set(&format!("{element}ResistMax"), max);
        let missing = format!("Missing{element}Resist");
        let value = (max - resist_final).max(0.0);
        out.set(&missing, value);
        env.db.state.set_stat(&missing, value);
        env.db
            .state
            .set_stat(&format!("{element}Resist"), resist_final);
    }
}
