//! Small player outputs of `CalcDefence.lua` and `CalcPerform.lua`: attribute and pool
//! comparisons, ailment maximums, thresholds, attribute requirements, and limits.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::{GemDef, SkillDef};

use super::super::buffs::curses;
use super::super::buffs::gems::{slot_in_active_set, use_second_weapon_set};
use super::super::modlib::modifier;
use super::super::offence::skill::MainSkill;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::cfg;

/// `calcLib.getGemStatRequirement`: gem attribute requirement for a given level and weight.
#[must_use]
pub fn gem_stat_requirement(req_level: u32, is_support: bool, multi: u32) -> f64 {
    if multi == 0 {
        return 0.0;
    }
    let stat_type = if is_support { 0.5 } else { 0.7 };
    let req = ((20.0 + (f64::from(req_level) - 3.0) * 3.0)
        * (f64::from(multi) / 100.0).powf(0.9)
        * stat_type)
        .round();
    if req < 14.0 { 0.0 } else { req }
}

fn gem_req_triple(gem: &GemDef, skill: &SkillDef, level: u32) -> [f64; 3] {
    let mut req_level = skill
        .levels
        .first()
        .map_or(1, |entry| entry.level_requirement);
    for entry in &skill.levels {
        if entry.level <= level {
            req_level = entry.level_requirement;
        }
    }
    [
        gem_stat_requirement(req_level, gem.is_support, gem.req_str),
        gem_stat_requirement(req_level, gem.is_support, gem.req_dex),
        gem_stat_requirement(req_level, gem.is_support, gem.req_int),
    ]
}

/// An item or a gem that requires attributes.
struct Requirement<'a> {
    /// The attributes, with the modifiers of the requirements.
    attributes: [f64; 3],
    name: &'a str,
    /// The gem fields of the output hold the name instead of the item fields.
    is_gem: bool,
}

fn collect_requirements<'a>(env: &'a Env<'_>) -> Vec<Requirement<'a>> {
    const REQUIREMENTS: [&str; 1] = ["GlobalAttributeRequirements"];
    let all = modifier(&env.db, &EvalConfig::default(), &REQUIREMENTS);
    let scaled = |req: [f64; 3], multiplier: f64| req.map(|value| (value * multiplier).floor());
    let mut list: Vec<_> = env
        .gear
        .iter()
        .map(|item| Requirement {
            attributes: scaled(item.req, all),
            name: &item.name,
            is_gem: false,
        })
        .collect();
    let use_second = use_second_weapon_set(env.doc);
    let main_idx = usize::try_from(env.doc.meta.main_socket_group)
        .unwrap_or(1)
        .saturating_sub(1);
    let set = env
        .doc
        .skill_sets
        .iter()
        .find(|s| s.id == env.doc.active_skill_set)
        .or_else(|| env.doc.skill_sets.first());
    for (idx, group) in set.into_iter().flat_map(|s| &s.groups).enumerate() {
        if idx != main_idx
            && !(group.enabled && slot_in_active_set(group.slot.as_deref(), use_second))
        {
            continue;
        }
        for spec in group.gems.iter().filter(|g| g.enabled) {
            let Some(gem) = crate::calc::buffs::gems::resolve_gem(env.data, spec) else {
                continue;
            };
            let Some(skill) = env.data.skill_for_gem(gem) else {
                continue;
            };
            // Supports change the requirements of the gems that they support.
            let own = MainSkill::resolve_group_where(env, group, |active| active.id == skill.id)
                .into_iter()
                .map(|(active, _)| active)
                .find(|active| active.is_of_gem(spec))
                .map(|active| modifier(&active.mod_db(env), &active.config(), &REQUIREMENTS));
            let req = gem_req_triple(gem, skill, spec.level.unwrap_or(1));
            list.push(Requirement {
                attributes: scaled(req, own.unwrap_or(all)),
                name: &spec.name_spec,
                is_gem: true,
            });
        }
    }
    list
}

/// The highest requirement of an attribute, and its source.
fn max_req_for_attr<'a>(
    sources: &'a [Requirement<'a>],
    idx: Option<usize>,
    omni_mult: Option<f64>,
) -> Option<(f64, &'a Requirement<'a>)> {
    let i = idx?;
    let mut best: Option<(f64, &Requirement<'_>)> = None;
    for source in sources {
        let mut req = source.attributes[i];
        if let Some(omni) = omni_mult {
            req = (req / (omni - 1.0)).floor();
        }
        if req > best.map_or(0.0, |(highest, _)| highest) {
            best = Some((req, source));
        }
    }
    best
}

fn write_req_output(
    out: &mut Poe1CalcOutput,
    target: &str,
    (best, source): (f64, &Requirement<'_>),
) {
    let item = format!("Req{target}Item");
    let (kind, name) = if source.is_gem {
        ("Gem", "sourceGem.nameSpec")
    } else {
        ("Item", "sourceItem.name")
    };
    out.text.insert(format!("{item}.source"), kind.to_owned());
    out.text
        .insert(format!("{item}.{name}"), source.name.to_owned());
    out.set(&format!("Req{target}"), best);
    let key = format!("Req{target}String");
    if best > out.stat(target) {
        out.stats.remove(&key);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "attribute requirements are non-negative integers"
        )]
        out.text.insert(key, format!("^xDD0022{}", best as u32));
    } else {
        out.text.remove(&key);
        out.set(&key, best);
    }
}

fn attribute_requirements(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = EvalConfig::default();
    let omni_mult = env
        .db
        .flag(&["OmniscienceRequirements"], &cfg)
        .then(|| modifier(&env.db, &cfg, &["OmniAttributeRequirements"]));
    let ignore = env.db.flag(&["IgnoreAttributeRequirements"], &cfg);
    let sources = if ignore {
        Vec::new()
    } else {
        collect_requirements(env)
    };
    let attrs: &[(&str, Option<usize>)] = if omni_mult.is_some() {
        &[
            ("Omni", None),
            ("Str", Some(0)),
            ("Dex", Some(1)),
            ("Int", Some(2)),
        ]
    } else {
        &[("Str", Some(0)), ("Dex", Some(1)), ("Int", Some(2))]
    };
    for &(attr, idx) in attrs {
        let target = if omni_mult.is_some() { "Omni" } else { attr };
        let best = max_req_for_attr(&sources, idx, omni_mult);
        out.set(&format!("Req{attr}String"), 0.0);
        if let Some(best) = best.filter(|(req, _)| *req > out.stat(&format!("Req{target}"))) {
            write_req_output(out, target, best);
        }
    }
}

/// Sets the stats of every actor that only compare or sum earlier stats and modifiers.
pub(super) fn calculate_actor(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let (life, mana) = (out.stat("Life"), out.stat("Mana"));
    out.set(
        "LowestAttribute",
        out.stat("Str").min(out.stat("Dex")).min(out.stat("Int")),
    );
    out.set(
        "LowestOfArmourAndEvasion",
        out.stat("Armour").min(out.stat("Evasion")),
    );
    out.set("LowestOfMaximumLifeAndMaximumMana", life.min(mana));
    out.set("MaximumLifeManaDifference", (life - mana).abs());
    for kind in ["Attack", "Spell"] {
        let dodge = format!("{kind}DodgeChance");
        let over = env.db.sum(ModType::Base, &[&dodge], &cfg) - out.stat(&format!("{dodge}Max"));
        out.set(&format!("{dodge}OverCap"), over.max(0.0));
    }
}

/// Sets the stats of the player that only compare or sum earlier stats and modifiers.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    calculate_actor(env, out);
    let cfg = cfg();
    let db = &env.db;
    let sum = |name: &str| db.sum(ModType::Base, &[name], &cfg);
    out.set("EnemyCurseLimit", curses::curse_limit(db, out));
    out.set("ExtraPoints", sum("ExtraPoints"));
    out.set("TinctureLimit", 1.0 + sum("TinctureLimit"));
    attribute_requirements(env, out);
}
