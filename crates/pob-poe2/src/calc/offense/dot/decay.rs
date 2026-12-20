//! Decay inflicted and removed by all of the player's active skills.

use pob_core::breakdown::lua_format::{d, f};
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::ailments::mod_mult;
use super::super::hands::PassContext;
use super::super::{
    main_group_slot, prepare_skill_setup, resolve_main_skill, skill_cfg, skill_disable_reason,
    unarmed_weapon,
};
use crate::calc::Poe2GameData;
use crate::calc::buffs::visit_skills;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::MainSkill;
use crate::calc::skill::decay::{Rates, has_rates};

const INFLICTED: &str = "DecayInflicted";
const BONUS_UPTIME: &str = "DecayBonusUptime";

struct Source {
    id: String,
    name: String,
    rates: Rates,
}

pub(in crate::calc) fn calculate(
    env: &mut Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &mut CalcOutput,
) {
    let cfg = EvalConfig::default();
    let extra = env
        .db
        .sum(ModType::Base, &["DecayInflictedPerSecond"], &cfg);
    let always = env.db.flag(&["EnemyAlwaysDecayed"], &cfg);
    let sources = collect_sources(env, doc, game);
    let totals = sources.iter().fold(
        Rates {
            inflicted: extra,
            removed: 0.0,
        },
        |mut total, s| {
            total.inflicted += s.rates.inflicted;
            total.removed += s.rates.removed;
            total
        },
    );
    if totals.inflicted == 0.0 && totals.removed == 0.0 && !always {
        return;
    }
    let uptime = if always {
        1.0
    } else if totals.removed > 0.0 {
        (totals.inflicted / totals.removed).min(1.0)
    } else if totals.inflicted > 0.0 {
        1.0
    } else {
        0.0
    };
    if let Some(main) = resolve_main_skill(doc, game.data)
        && let Some(rates) = skill_rates(env, &main, main_group_slot(doc, &main), game)
    {
        out.set(INFLICTED, rates.inflicted);
    }
    env.decay_uptime = Some(uptime);
    if uptime > 0.0 {
        env.enemy_db.state.set_condition("Decayed", true);
    }
    env.db
        .add_mod(Mod::flag("DecayInteraction").with_source("Decay"));
    record_totals(out, &sources, totals, extra, uptime, always);
}

fn skill_rates(
    env: &Env,
    main: &MainSkill<'_>,
    slot: Option<&str>,
    game: Poe2GameData<'_>,
) -> Option<Rates> {
    if !has_rates(main.skill) {
        return None;
    }
    let Poe2GameData {
        data, constants, ..
    } = game;
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (db, setup, _) = prepare_skill_setup(env, main, weapon, slot, data, constants);
    if skill_disable_reason(main.skill, &setup, env).is_some() {
        return None;
    }
    let cfg = skill_cfg(
        env,
        main.skill,
        &setup,
        Some(weapon),
        None,
        slot.map(str::to_owned),
    );
    let mut rates = Rates::of(&setup);
    rates.inflicted *= mod_mult(&db, &cfg, &[INFLICTED]);
    Some(rates)
}

fn collect_sources(env: &Env, doc: &BuildDocument, game: Poe2GameData<'_>) -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    visit_skills(env, doc, game.data, &mut |env, group, main| {
        let Some(rates) = skill_rates(env, main, group.slot.as_deref(), game) else {
            return;
        };
        let id = main.skill.id.as_str();
        if let Some(source) = sources.iter_mut().find(|s| s.id == id) {
            source.rates.inflicted = source.rates.inflicted.max(rates.inflicted);
            source.rates.removed = source.rates.removed.max(rates.removed);
        } else {
            sources.push(Source {
                id: id.to_owned(),
                name: main.skill.name.clone(),
                rates: Rates {
                    inflicted: rates.inflicted.max(0.0),
                    removed: rates.removed.max(0.0),
                },
            });
        }
    });
    sources
}

fn record_totals(
    out: &mut CalcOutput,
    sources: &[Source],
    totals: Rates,
    extra: f64,
    uptime: f64,
    always: bool,
) {
    let percent = uptime * 100.0;
    out.set("DecayInflictedTotal", totals.inflicted);
    out.set("DecayRemovedTotal", totals.removed);
    out.set("DecayUptimeRatio", percent);
    let Some(b) = out.breakdown() else {
        return;
    };
    let mut inflicted = breakdown_sources(sources, |rates| rates.inflicted);
    if extra > 0.0 {
        inflicted.push(format!("{} ^8(from other sources)", f(extra, 1)));
    }
    inflicted.push(format!("= {} ^8per second", f(totals.inflicted, 1)));
    b.set("DecayInflictedTotal", inflicted);
    let mut removed = breakdown_sources(sources, |rates| rates.removed);
    removed.push(format!("= {} ^8per second", f(totals.removed, 1)));
    b.set("DecayRemovedTotal", removed);
    if always {
        b.set(
            "DecayUptimeRatio",
            vec!["100% ^8(enemy is always Decayed)".to_owned()],
        );
    } else if totals.removed > 0.0 {
        b.set(
            "DecayUptimeRatio",
            vec![
                format!("{} ^8(Decay inflicted per second)", f(totals.inflicted, 1)),
                format!("/ {} ^8(Decay removed per second)", f(totals.removed, 1)),
                format!("= {}% ^8(capped at 100%)", d(percent)),
            ],
        );
    }
}

fn breakdown_sources(sources: &[Source], rate: impl Fn(Rates) -> f64) -> Vec<String> {
    sources
        .iter()
        .filter(|source| rate(source.rates) > 0.0)
        .map(|source| format!("{} ^8({})", f(rate(source.rates), 1), source.name))
        .collect()
}

pub(in crate::calc::offense) fn record_skill(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    out: &mut CalcOutput,
) {
    if ctx
        .setup
        .data
        .keys()
        .filter_map(|key| key.strip_suffix("DotIfDecay"))
        .any(|kind| !ctx.db.flag(&[&format!("DealNo{kind}")], cfg))
    {
        out.set(BONUS_UPTIME, ctx.env.decay_uptime.unwrap_or_default());
    }
}
