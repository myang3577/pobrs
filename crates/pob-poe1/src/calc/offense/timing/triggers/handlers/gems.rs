//! Triggers of skill and support gems.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::super::TriggerContext;
use super::super::engine::{RateRule, Rule, Trait, TriggeredBy};
use super::super::sources::{Candidate, Preference, slots_match};
use super::{Handler, is_named};
use crate::calc::breakdown::calcs::triggers::{self as breakdown, BrandActivation};
use crate::calc::modlib::{modifier, skill_data_num};
use crate::calc::offense::timing::duration::raw_duration;
use crate::calc::offense::timing::tick_round;
use crate::calc::output::Poe1CalcOutput;

pub(super) fn handler<'h>(
    ctx: &'h TriggerContext<'_, '_>,
    key: &str,
    out: &mut Poe1CalcOutput,
) -> Option<Handler<'h>> {
    Some(match key {
        "cast while channelling" => Handler::WhileChanneling,
        "focus" => Handler::Focus,
        "snipe" => Handler::Snipe,
        "call the pyre" if !enemy_ignited(ctx) => {
            Handler::Untriggered("Call the Pyre requires Ignited enemies")
        }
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
        "cast on melee kill" if !ctx.has_condition("KilledRecently") => {
            Some(Rule::self_cast("Cast on Melee Kill requires recent kills"))
        }
        "cast on melee kill" => Some(
            Rule::by_skill(move |c| c.has_type("Attack") && c.has_type("Melee") && linked(c))
                .shared_with(shared("triggeredByMeleeKill"))
                .every_hit_kills(),
        ),
        "cast when damage taken" => {
            let threshold = ctx.data("triggeredByDamageTaken")?;
            let factor = modifier(ctx.db, &EvalConfig::default(), &["CWDTThreshold"]);
            out.set("CWDTThreshold", threshold * factor);
            if let Some(b) = out.breakdown() {
                breakdown::cwdt_threshold(b, threshold, factor);
            }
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
            Some(rule.trigger_named("Spellslinger").final_source_rate())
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
            let mut rule = Rule::new(TriggeredBy::Named("Intuitive Link", rate)).cast_rate();
            rule.text.source_name = Some("Custom source");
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
    let mut rule = Rule::global().cast_rate();
    rule.trigger_cooldown = cooldown.filter(|_| !is_meta);
    if is_meta {
        rule.traits.push(Trait::NeverTriggered);
    }
    if ignores_tick_rate {
        rule.traits.push(Trait::IgnoreTickRate);
        // Upstream marks the source rate of Autoexertion and Call to Arms as final.
        rule.text.final_source_rate = true;
    }
    rule
}

fn arcanist_brand<'h>(ctx: &'h TriggerContext<'_, '_>) -> Option<Rule<'h>> {
    let candidates = ctx.candidates();
    let brand = candidates.iter().find(|c| c.is_named("Arcanist Brand"))?;
    let (db, cfg) = (&brand.db, &brand.cfg);
    let repeat = skill_data_num(db, cfg, "repeatFrequency")?;
    let speed = ["Speed", "BrandActivationFrequency"];
    let inc = 1.0 + db.sum(ModType::Inc, &speed, cfg) / 100.0;
    let more = db.more(&["BrandActivationFrequency"], cfg);
    let frequency = inc * more;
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
    let mut rule = Rule {
        trigger_cooldown: Some(repeat / frequency),
        ..rule
            .with(Trait::FixedCooldown)
            .shared_with(|c| c.data_flag("triggeredByBrand") && slots_match(ctx.skill, &c.skill))
            .final_source_rate()
    };
    rule.text.brand = Some(BrandActivation {
        repeat_frequency: repeat,
        more,
        inc,
        attached,
    });
    Some(rule)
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
        "hextouch" => Some(
            Rule::by_skill(|c| c.has_type("Attack") && slots_match(ctx.skill, &c.skill))
                .final_source_rate(),
        ),
        "doom blast" => {
            let overlaps = ["Multiplier:CurseOverlaps"];
            let global = EvalConfig::default();
            let count = ctx.env.db.sum(ModType::Base, &overlaps, &global);
            let mut rule = Rule {
                overlaps: Some(count.max(1.0)),
                limit: Some(RateRule::DoomBlast),
                ..Rule::by_skill(|c| c.has_type("Hex") && slots_match(ctx.skill, &c.skill))
                    .with(Trait::IgnoreTickRate)
                    .cast_rate()
            };
            rule.text.custom_trigger_name = Some("Doom Blast triggering Hex: ");
            Some(rule)
        }
        "bursting toad" => {
            let interval = ctx
                .candidates()
                .iter()
                .filter_map(|c| c.data("hextoadTriggerInterval"))
                .reduce(f64::min)?;
            let mut rule = Rule {
                rate_cap: Some(1.0 / interval),
                ..Rule::global()
            };
            rule.text.rate_cap = Some(breakdown::hextoad(interval));
            Some(rule)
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
        "call the pyre" => Some(Rule::by_skill(linked("Melee")).chance(Some(50.0))),
        "manaforged arrows" => Some(Rule {
            limit: ctx
                .data_flag("triggeredByManaforged")
                .then_some(RateRule::ManaSpent),
            ..Rule::by_skill(|c| c.has_type("Attack") && c.has_flags(ModFlags::BOW))
                .with(Trait::OnUse)
                .trigger_named("Manaforged Arrows")
        }),
        _ => None,
    }
}

/// Other skills that trigger themselves.
fn other_skill<'h>(ctx: &'h TriggerContext<'_, '_>, key: &str) -> Option<Rule<'h>> {
    match key {
        "tempest shield" => Some(Rule::global()),
        "shattershard" => {
            let duration = tick_round(
                raw_duration(ctx.env, ctx.db, ctx.cfg),
                ctx.env.constants.misc.server_tick_rate,
            );
            let mut rule = Rule {
                rate_cap: Some(1.0 / duration),
                ..Rule::global()
            };
            rule.text.skill_rate = Some(breakdown::shattershard(duration, 1.0 / duration));
            Some(rule)
        }
        "avenging flame" => Some(Rule {
            preference: Preference::Highest("TotemLife"),
            ..Rule::by_skill(|c| c.skill.has_flag("totem") && slots_match(ctx.skill, &c.skill))
                .with(Trait::IgnoreSourceRate)
        }),
        _ => None,
    }
}

fn enemy_ignited(ctx: &TriggerContext<'_, '_>) -> bool {
    ctx.env
        .enemy_db
        .get_condition("Ignited", &EvalConfig::default())
}
