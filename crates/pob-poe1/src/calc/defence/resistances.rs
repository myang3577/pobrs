//! Resistances and resistance conversion (`CalcDefence`).

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, Tabulated};

use super::{cfg, flag};
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const MAX_RESIST_CAP: f64 = 90.0;
const RESIST_FLOOR: f64 = -200.0;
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
                MAX_RESIST_CAP.min(env.db.sum(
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

/// Sets `<Element>Resist`, `ResistTotal`, `ResistOverCap`, `ResistOver75`, and the maximum.
pub(super) fn resistances(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    convert_resistances(env);
    let cfg = cfg();
    for element in RESIST_TYPES {
        let names_of = |suffix: &str| {
            let mut names = vec![format!("{element}{suffix}")];
            if element != "Chaos" {
                names.push(format!("Elemental{suffix}"));
            }
            names
        };
        let resist = names_of("Resist");
        let resist: Vec<&str> = resist.iter().map(String::as_str).collect();
        let max_names = names_of("ResistMax");
        let max_names: Vec<&str> = max_names.iter().map(String::as_str).collect();
        let max = env
            .db
            .override_val(&[&format!("{element}ResistMax")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| MAX_RESIST_CAP.min(env.db.sum(ModType::Base, &max_names, &cfg)))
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
        out.set(
            &format!("{element}Resist"),
            total.min(max).max(RESIST_FLOOR),
        );
        out.set(&format!("{element}ResistTotal"), total);
        out.set(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        env.db
            .state
            .set_stat(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{element}ResistOver75"),
            (total.min(max) - 75.0).max(0.0),
        );
        out.set(&format!("{element}ResistMax"), max);
        out.set(
            &format!("Missing{element}Resist"),
            (max - total.min(max)).max(0.0),
        );
        env.db.state.set_stat(
            &format!("{element}Resist"),
            out.stat(&format!("{element}Resist")),
        );
    }
}
