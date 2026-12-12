//! Triggers of skill and support gems.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::TriggerContext;
use super::super::engine::{RateRule, Rule, Trait, TriggeredBy};
use super::super::sources::{Candidate, Preference, slots_match};
use super::{Handler, is_named};
use crate::calc::modlib::{modifier, skill_data_num};
use crate::calc::offence::timing::duration::raw_duration;
use crate::calc::offence::timing::tick_round;
use crate::calc::output::Poe1CalcOutput;

pub(super) fn handler<'h>(
    ctx: &'h TriggerContext<'_, '_>,
    key: &str,
    out: &mut Poe1CalcOutput,
) -> Option<Handler<'h>> {
    Some(match key {
        "cast while channelling" => Handler::WhileChannelling,
        "focus" => Handler::Focus,
        "snipe" => Handler::Snipe,
        _ => spell_support(ctx, key, out)
            .or_else(|| meta_skill(ctx, key))
            .or_else(|| warcry(ctx, key))
            .or_else(|| curse(ctx, key))
            .or_else(|| attack_support(ctx, key))
            .or_else(|| other_skill(ctx, key))?
            .into(),
    })
}

/// Support gems that trigger spells.
fn spell_support<'h>(
    ctx: &'h TriggerContext<'_, '_>,
    key: &str,
    out: &mut Poe1CalcOutput,
) -> Option<Rule<'h>> {
    let linked = move |c: &Candidate<'_>| slots_match(ctx.skill, &c.skill);
    let shared = move |flag: &'static str| {
        move |c: &Candidate<'_>| c.data_flag(flag) && slots_match(ctx.skill, &c.skill)
    };
    match key {
        "cast on critical strike" => Some(
            Rule::by_skill(move |c| c.has_type("Attack") && linked(c))
                .shared_with(shared("triggeredByCoc")),
        ),
        "kinetic flux" => Some(
            Rule::by_skill(move |c| c.has_type("Attack") && linked(c))
                .shared_with(shared("triggeredByKineticFlux")),
        ),
        "cast on melee kill" if !ctx.has_condition("KilledRecently") => Some(Rule::self_cast()),
        "cast on melee kill" => Some(
            Rule::by_skill(move |c| c.has_type("Attack") && c.has_type("Melee") && linked(c))
                .shared_with(shared("triggeredByMeleeKill")),
        ),
        "cast when damage taken" => {
            let threshold = ctx.data("triggeredByDamageTaken")?;
            let factor = modifier(ctx.db, &EvalConfig::default(), &["CWDTThreshold"]);
            out.set("CWDTThreshold", threshold * factor);
            Some(Rule::global())
        }
        "cast when stunned" => Some(Rule::global().chance(ctx.data("chanceToTriggerOnStun"))),
        "cast on ward break" => Some(Rule::global().chance(ctx.data("chanceToTriggerOnWardBreak"))),
        _ => None,
    }
}

/// Skills that trigger the skills that they support.
fn meta_skill<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    match key {
        "spellslinger" => {
            let mut rule = Rule::by_skill(|c| {
                c.has_type("Attack")
                    && c.has_type("Projectile")
                    && c.has_flags(ModFlags::WAND)
                    && !c.data_flag("triggeredBySpellSlinger")
            });
            rule.traits.push(Trait::OnUse);
            if is_named(ctx.skill, "Spellslinger") {
                rule.traits.push(Trait::NeverTriggered);
            }
            Some(rule)
        }
        "automation" => Some(automatic(ctx, "Automation", false)),
        "autoexertion" => Some(automatic(ctx, "Autoexertion", true)),
        "call to arms" => Some(automatic(ctx, "Call to Arms", true)),
        "arcanist brand" if !is_named(ctx.skill, "Arcanist Brand") => arcanist_brand(ctx),
        "intuitive link" if !is_named(ctx.skill, "Intuitive Link") => {
            let rate = ctx.env.db.sum(
                ModType::Base,
                &["IntuitiveLinkSourceRate"],
                &EvalConfig::default(),
            );
            let rule = Rule::new(TriggeredBy::Named("Intuitive Link", rate));
            Some(rule.shared_with(move |c| {
                c.has_type("Spell")
                    && slots_match(ctx.skill, &c.skill)
                    && !c.is_named("Intuitive Link")
            }))
        }
        _ => None,
    }
}

/// A skill that the meta skill with the name triggers when it is off cooldown. The cooldown is the
/// one of the active skill of the gem.
fn automatic<'h>(ctx: &'h TriggerContext<'_, '_>, name: &str, ignores_tick_rate: bool) -> Rule<'h> {
    let is_meta = is_named(ctx.skill, name);
    let meta = ctx
        .env
        .data
        .skills
        .iter()
        .find(|skill| !skill.is_support && skill.name == name);
    let cooldown = meta.and_then(|skill| {
        let support = ctx.skill.trigger_support()?;
        let level = skill.levels.iter().rfind(|l| l.level <= support.level)?;
        level.cooldown
    });
    let mut rule = Rule::global();
    rule.trigger_cooldown = cooldown.filter(|_| !is_meta);
    if is_meta {
        rule.traits.push(Trait::NeverTriggered);
    }
    if ignores_tick_rate {
        rule.traits.push(Trait::IgnoreTickRate);
    }
    rule
}

fn arcanist_brand<'h>(ctx: &'h TriggerContext<'_, '_>) -> Option<Rule<'h>> {
    let candidates = ctx.candidates();
    let brand = candidates.iter().find(|c| c.is_named("Arcanist Brand"))?;
    let (db, cfg) = (&brand.db, &brand.cfg);
    let repeat = skill_data_num(db, cfg, "repeatFrequency")?;
    let speed = ["Speed", "BrandActivationFrequency"];
    let frequency = (1.0 + db.sum(ModType::Inc, &speed, cfg) / 100.0)
        * db.more(&["BrandActivationFrequency"], cfg);
    let limit = db
        .sum(ModType::Base, &["BrandsAttachedLimit"], cfg)
        .min(db.sum(ModType::Base, &["ActiveBrandLimit"], cfg));
    let attached = ctx
        .env
        .config
        .input_number("BrandsAttachedToEnemy")
        .filter(|count| *count > 0.0)
        .map_or(limit, |count| count.min(limit));
    let rule = Rule::new(TriggeredBy::Named(
        "Arcanist Brand",
        repeat * frequency * attached,
    ));
    Some(Rule {
        trigger_cooldown: Some(repeat / frequency),
        ..rule
            .with(Trait::FixedCooldown)
            .shared_with(|c| c.data_flag("triggeredByBrand") && slots_match(ctx.skill, &c.skill))
    })
}

/// Skills that warcries trigger.
fn warcry<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    match key {
        "battlemage's cry" if !is_named(ctx.skill, "Battlemage's Cry") => Some(Rule {
            preference: Preference::FastestWith("BattlemageUpTimeRatio"),
            limit: ctx
                .data_flag("triggeredByBattleMageCry")
                .then_some(RateRule::Warcry {
                    timing: "BattleMage",
                    exerts: "BattleCry",
                }),
            ..Rule::by_skill(|c| c.has_type("Melee")).shared_with(|c| {
                c.data_flag("triggeredByBattleMageCry") && slots_match(ctx.skill, &c.skill)
            })
        }),
        "combust" => Some(Rule {
            preference: Preference::FastestWith("InfernalUpTimeRatio"),
            limit: Some(RateRule::Warcry {
                timing: "Infernal",
                exerts: "Infernal",
            }),
            ..Rule::by_skill(|c| c.has_type("Melee"))
        }),
        "seize the flesh" => Some(Rule::by_skill(|c| {
            c.has_type("Warcry") && slots_match(ctx.skill, &c.skill)
        })),
        _ => None,
    }
}

/// Curses that hits trigger, and skills that curses trigger.
fn curse<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    match key {
        "mark on hit" => Some(Rule::by_skill(|c| c.has_type("Attack"))),
        "hextouch" => Some(Rule::by_skill(|c| {
            c.has_type("Attack") && slots_match(ctx.skill, &c.skill)
        })),
        "doom blast" => {
            let overlaps = ["Multiplier:CurseOverlaps"];
            let global = EvalConfig::default();
            let count = ctx.env.db.sum(ModType::Base, &overlaps, &global);
            Some(Rule {
                overlaps: Some(count.max(1.0)),
                limit: Some(RateRule::DoomBlast),
                ..Rule::by_skill(|c| c.has_type("Hex") && slots_match(ctx.skill, &c.skill))
                    .with(Trait::IgnoreTickRate)
            })
        }
        "bursting toad" => {
            let interval = ctx
                .candidates()
                .iter()
                .filter_map(|c| c.data("hextoadTriggerInterval"))
                .reduce(f64::min)?;
            Some(Rule {
                rate_cap: Some(1.0 / interval),
                ..Rule::global()
            })
        }
        _ => None,
    }
}

/// Skills that the attack in the same socket group triggers.
fn attack_support<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    let linked = move |kind: &'static str| {
        move |c: &Candidate<'_>| c.has_type(kind) && slots_match(ctx.skill, &c.skill)
    };
    match key {
        "fissure" => Some(Rule::by_skill(linked("Slam")).with(Trait::OnUse)),
        "prismatic burst" => Some(Rule::by_skill(linked("Attack"))),
        "voidstorm" => Some(
            Rule::by_skill(move |c| c.has_type("Rain") && linked("Attack")(c)).with(Trait::OnUse),
        ),
        "shockwave" | "void shockwave" | "falling crystal" => Some(Rule::by_skill(linked("Melee"))),
        "call the pyre" => {
            let ignited = ctx
                .env
                .enemy_db
                .get_condition("Ignited", &EvalConfig::default());
            ignited.then(|| Rule::by_skill(linked("Melee")).chance(Some(50.0)))
        }
        "manaforged arrows" => Some(Rule {
            limit: ctx
                .data_flag("triggeredByManaforged")
                .then_some(RateRule::ManaSpent),
            ..Rule::by_skill(|c| c.has_type("Attack") && c.has_flags(ModFlags::BOW))
                .with(Trait::OnUse)
        }),
        _ => None,
    }
}

/// Other skills that trigger themselves.
fn other_skill<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    match key {
        "tempest shield" => Some(Rule::global()),
        "shattershard" => Some(Rule {
            rate_cap: Some(1.0 / tick_round(raw_duration(ctx.env, ctx.db, ctx.cfg))),
            ..Rule::global()
        }),
        "avenging flame" => Some(Rule {
            preference: Preference::Highest("TotemLife"),
            ..Rule::by_skill(|c| c.skill.has_flag("totem") && slots_match(ctx.skill, &c.skill))
                .with(Trait::IgnoreSourceRate)
        }),
        _ => None,
    }
}
